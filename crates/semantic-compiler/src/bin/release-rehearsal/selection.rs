//! Local selection and recovery. The store points to immutable staged releases.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};

use crate::artifacts::{invalid, sha256, DigestMismatch, Result, Runner, Subject};
use crate::compiler::Compiler;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Slot {
    Baseline,
    Candidate,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Selection {
    active: Option<Slot>,
    candidate_available: bool,
}

struct Store {
    path: PathBuf,
}

impl Store {
    fn write(&self, active: Option<Slot>, candidate_available: bool) -> Result<()> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| invalid("selection store has no parent"))?;
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(
            &mut file,
            &Selection {
                active,
                candidate_available,
            },
        )?;
        file.write_all(b"\n")?;
        file.persist(&self.path)?;
        Ok(())
    }

    fn read(&self) -> Result<Selection> {
        Ok(serde_json::from_slice(&fs::read(&self.path)?)?)
    }

    fn choose_candidate(&self, archive: &Subject) -> Result<()> {
        if !self.read()?.candidate_available {
            return Err(invalid("candidate withdrawn from local selection").into());
        }
        archive.verify(&archive.path)?;
        self.write(Some(Slot::Candidate), true)
    }

    #[implements("FR-158-AC-5", "FR-158-AC-6")]
    fn restore(&self, baseline: &Subject, input: &Path) -> Result<()> {
        self.write(None, false)?;
        baseline.verify(input)?;
        self.write(Some(Slot::Baseline), false)
    }

    fn active(&self) -> Result<Slot> {
        self.read()?
            .active
            .ok_or_else(|| invalid("no staged release is selected").into())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Recovery {
    pub(super) selected_compiler: PathBuf,
    pub(super) baseline_compiler_sha256: String,
    pub(super) candidate_passed: bool,
    pub(super) candidate_failure: Option<String>,
    pub(super) baseline_restored: bool,
    pub(super) rollback_failure: Option<String>,
    pub(super) rollback_digest_refused: bool,
    pub(super) candidate_withdrawn: bool,
    pub(super) original_archives_retrievable: bool,
}

#[implements("FR-158-AC-6", "FR-158-CON-2", "NFR-040-AC-4")]
pub(super) fn exercise<T>(
    runner: &Runner,
    root: &Path,
    baseline: &Compiler,
    candidate: &Compiler,
    name: &str,
    restore_input: Option<&Path>,
    check: impl FnOnce(&Compiler) -> Result<T>,
) -> Result<(Result<T>, Recovery)> {
    let store = Store {
        path: root.join(format!("selection-{name}.json")),
    };
    store.restore(&baseline.archive, &baseline.archive.path)?;
    let before = baseline.compile_probe(runner, &format!("{name}-before"))?;
    store.write(Some(Slot::Baseline), true)?;
    candidate.binary.verify(&candidate.binary.path)?;
    store.choose_candidate(&candidate.archive)?;
    let result = store.active().and_then(|slot| {
        if slot != Slot::Candidate {
            return Err(invalid("local selection did not activate the candidate").into());
        }
        check(candidate)
    });

    let restored = store
        .restore(
            &baseline.archive,
            restore_input.unwrap_or(&baseline.archive.path),
        )
        .and_then(|()| {
            if store.active()? != Slot::Baseline {
                return Err(invalid("rollback did not select the original baseline").into());
            }
            let after = baseline.compile_probe(runner, &format!("{name}-after"))?;
            if sha256(&before)? != sha256(&after)? {
                return Err(invalid("restored baseline emitted different IR").into());
            }
            Ok(())
        });
    let withdrawn = store.read().is_ok_and(|state| !state.candidate_available)
        && store.choose_candidate(&candidate.archive).is_err();
    let retained = baseline.archive.verify(&baseline.archive.path).is_ok()
        && candidate.archive.verify(&candidate.archive.path).is_ok();
    let recovery = Recovery {
        selected_compiler: candidate.binary.path.clone(),
        baseline_compiler_sha256: baseline.binary.sha256.clone(),
        candidate_passed: result.is_ok(),
        candidate_failure: result.as_ref().err().map(ToString::to_string),
        baseline_restored: restored.is_ok(),
        rollback_digest_refused: restored
            .as_ref()
            .err()
            .is_some_and(|error| error.is::<DigestMismatch>()),
        rollback_failure: restored.err().map(|error| error.to_string()),
        candidate_withdrawn: withdrawn,
        original_archives_retrievable: retained,
    };
    Ok((result, recovery))
}

#[implements("FR-158-AC-6")]
pub(super) fn record_control(root: &Path, name: &str, control: &Result<Recovery>) -> Result<()> {
    let path = root.join("rollback.json");
    let mut records: serde_json::Map<String, serde_json::Value> = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => serde_json::Map::new(),
        Err(error) => return Err(error.into()),
    };
    let record = match control {
        Ok(recovery) => serde_json::to_value(recovery)?,
        Err(error) => serde_json::json!({"controlStartFailure": error.to_string()}),
    };
    records.insert(name.into(), record);
    let mut file = tempfile::NamedTempFile::new_in(root)?;
    serde_json::to_writer_pretty(&mut file, &records)?;
    file.write_all(b"\n")?;
    file.persist(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-158-AC-5", "FR-158-AC-6", "TC-1424")]
    fn swapped_baseline_after_candidate_selection_leaves_candidate_inactive() -> Result<()> {
        let root = tempfile::tempdir()?;
        let baseline = root.path().join("baseline");
        let candidate = root.path().join("candidate");
        fs::write(&baseline, "baseline archive")?;
        fs::write(&candidate, "candidate archive")?;
        let baseline = Subject::new(baseline)?;
        let candidate = Subject::new(candidate)?;
        let store = Store {
            path: root.path().join("selection.json"),
        };
        store.write(Some(Slot::Baseline), true)?;
        store.choose_candidate(&candidate)?;
        assert_eq!(store.active()?, Slot::Candidate);
        assert!(store.restore(&baseline, &candidate.path).is_err());
        assert!(store.active().is_err());
        assert!(store.choose_candidate(&candidate).is_err());
        baseline.verify(&baseline.path)?;
        candidate.verify(&candidate.path)?;
        store.restore(&baseline, &baseline.path)?;
        assert_eq!(store.active()?, Slot::Baseline);
        Ok(())
    }

    #[test]
    #[trace("FR-158-AC-6", "TC-1424")]
    fn failed_restore_record_survives_a_later_control_that_cannot_start() -> Result<()> {
        let root = tempfile::tempdir()?;
        let qualification = Ok(Recovery {
            selected_compiler: root.path().join("compiler"),
            baseline_compiler_sha256: "original".into(),
            candidate_passed: true,
            candidate_failure: None,
            baseline_restored: false,
            rollback_failure: Some("baseline archive missing during restore".into()),
            rollback_digest_refused: false,
            candidate_withdrawn: true,
            original_archives_retrievable: false,
        });
        record_control(root.path(), "qualification", &qualification)?;
        record_control(
            root.path(),
            "failedCandidateControl",
            &Err(invalid("baseline archive missing before selection").into()),
        )?;
        let records: serde_json::Value =
            serde_json::from_slice(&fs::read(root.path().join("rollback.json"))?)?;
        assert_eq!(records["qualification"]["candidatePassed"], true);
        assert_eq!(
            records["qualification"]["rollbackFailure"],
            "baseline archive missing during restore"
        );
        assert_eq!(
            records["failedCandidateControl"]["controlStartFailure"],
            "baseline archive missing before selection"
        );
        Ok(())
    }
}
