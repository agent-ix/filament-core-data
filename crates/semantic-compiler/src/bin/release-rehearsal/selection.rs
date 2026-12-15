//! Local selection and recovery. The store points to immutable staged releases.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};

use crate::artifacts::{invalid, sha256, Result, Runner, Subject};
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
        .restore(&baseline.archive, &baseline.archive.path)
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
    let withdrawn =
        !store.read()?.candidate_available && store.choose_candidate(&candidate.archive).is_err();
    let retained = baseline.archive.verify(&baseline.archive.path).is_ok()
        && candidate.archive.verify(&candidate.archive.path).is_ok();
    let recovery = Recovery {
        selected_compiler: candidate.binary.path.clone(),
        baseline_compiler_sha256: baseline.binary.sha256.clone(),
        candidate_passed: result.is_ok(),
        candidate_failure: result.as_ref().err().map(ToString::to_string),
        baseline_restored: restored.is_ok(),
        rollback_failure: restored.err().map(|error| error.to_string()),
        candidate_withdrawn: withdrawn,
        original_archives_retrievable: retained,
    };
    Ok((result, recovery))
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
}
