//! Verify the affirmative observations recorded by archive qualification.

use std::fs;
use std::io;
use std::path::Path;

use ix_trace_rs::implements;
use serde_json::Value;

use super::{invalid, Artifact, Run};

const TARGETS: [(&str, &str); 3] = [
    ("rust", "Rust"),
    ("typescript", "TypeScript"),
    ("python-pydantic-v2", "Python"),
];

fn require(predicate: bool, subject: &str) -> io::Result<()> {
    if predicate {
        Ok(())
    } else {
        Err(invalid(format!(
            "missing passing observation for {subject}"
        )))
    }
}

impl Run {
    pub(super) fn observation(&self, name: &str) -> io::Result<Value> {
        let path = self.receipt.subject(name)?.verify(&self.root)?;
        serde_json::from_slice(&fs::read(path)?)
            .map_err(|error| invalid(format!("{name}: {error}")))
    }

    fn recorded_file(&self, item: &Value) -> io::Result<()> {
        let path = item["path"]
            .as_str()
            .map(Path::new)
            .and_then(|path| path.strip_prefix(&self.root).ok())
            .ok_or_else(|| invalid("recorded evidence path is outside the retained run"))?;
        let digest = item["sha256"]
            .as_str()
            .ok_or_else(|| invalid("recorded evidence has no verified digest"))?;
        Artifact {
            path: path.to_owned(),
            sha256: digest.into(),
        }
        .verify(&self.root)?;
        Ok(())
    }

    #[implements(
        "FR-158-AC-3",
        "FR-158-AC-4",
        "FR-158-AC-6",
        "FR-158-AC-7",
        "FR-171-AC-7",
        "NFR-040-AC-3"
    )]
    pub(super) fn verify_technical(&self) -> io::Result<()> {
        let compiler = self.receipt.subject("compiler")?;
        let executable = self.receipt.subject("executable")?;
        self.receipt.subject("ir")?;
        self.receipt.subject("codec")?;
        let provenance = self.observation("provenance")?;
        require(
            provenance["candidate"]["revision"] == self.receipt.source_revision
                && provenance["candidate"]["compilerVersion"] == self.receipt.compiler_version
                && provenance["candidate"]["archive"]["sha256"] == compiler.sha256
                && provenance["candidate"]["binary"]["sha256"] == executable.sha256
                && provenance["irContract"] == "2.0.0",
            "candidate provenance",
        )?;
        let inventory = self.observation("dependencies")?;
        let installs = inventory["installedCanaryDependencies"]
            .as_array()
            .filter(|rows| rows.len() == TARGETS.len())
            .ok_or_else(|| invalid("missing native installed dependency inventory"))?;
        for compiler in ["candidateCompilerBuild", "baselineCompilerBuild"] {
            require(
                inventory[compiler]["packages"]
                    .as_array()
                    .is_some_and(|rows| {
                        rows.iter().any(|item| {
                            item["name"] == "agent-ix-semantic-compiler"
                                && item["version"].is_string()
                        })
                    }),
                compiler,
            )?;
        }
        let canaries = provenance["canaries"]
            .as_array()
            .filter(|rows| rows.len() == TARGETS.len())
            .ok_or_else(|| invalid("missing native canary provenance"))?;
        for (target, name) in TARGETS {
            let subject = self.receipt.subject(target)?;
            let install = self
                .receipt
                .subject(&format!("{target}-install"))?
                .verify(&self.root)?;
            require(
                fs::read_to_string(install)?
                    .lines()
                    .any(|line| line == format!("{name} admitted Note and refused an empty id")),
                &format!("{target} installed native canary"),
            )?;
            let row = canaries
                .iter()
                .find(|row| row["target"] == target)
                .ok_or_else(|| invalid(format!("missing {target} canary provenance")))?;
            require(
                row["compilerArchiveSha256"] == compiler.sha256
                    && row["compilerSha256"] == executable.sha256
                    && row["subject"]["sha256"] == subject.sha256
                    && row["installedDependencies"].is_string()
                    && installs.iter().any(|inventory| {
                        inventory["language"] == row["language"]
                            && (inventory["dependencies"].is_array()
                                || inventory["dependencies"].is_object())
                    }),
                &format!("{target} canary provenance and dependencies"),
            )?;
        }
        let corpus = self.observation("corpus")?;
        let bindings = self.observation("corpus-bindings")?;
        let cases = corpus["cases"]
            .as_u64()
            .filter(|count| *count > 0)
            .ok_or_else(|| invalid("registered corpus has no passing cases"))?;
        let adapters = corpus["adapters"]
            .as_array()
            .filter(|rows| rows.len() == 3)
            .ok_or_else(|| invalid("registered corpus is missing an adapter"))?;
        require(corpus["exitCode"] == 0, "registered corpus exit")?;
        for adapter in ["compiler-frontend", "rust-backend", "typescript-backend"] {
            require(
                adapters.iter().any(|row| {
                    row["adapter"] == adapter
                        && row["matched"] == cases
                        && row["failed"] == 0
                        && row["unmet"] == 0
                }) && bindings.as_array().is_some_and(|rows| {
                    rows.iter().any(|row| {
                        row["adapter"] == adapter
                            && row["compilerArchiveSha256"] == compiler.sha256
                            && (adapter == "rust-backend"
                                || row["executableSha256"] == executable.sha256)
                    })
                }),
                adapter,
            )?;
        }
        let sites = self.observation("schema-sites")?;
        let bundles = sites["bundles"]
            .as_u64()
            .filter(|count| *count > 0)
            .ok_or_else(|| invalid("schema-site comparison has no bundles"))?;
        for route in ["compiler-frontend", "typescript-backend"] {
            require(
                sites["adapters"][route]["agree"] == bundles
                    && sites["adapters"][route]["differ"] == 0,
                "schema-site agreement",
            )?;
        }
        self.verify_recovery(&provenance)?;
        verify_compatibility_log(&fs::read_to_string(
            self.receipt.subject("parity")?.verify(&self.root)?,
        )?)
    }

    fn verify_recovery(&self, provenance: &Value) -> io::Result<()> {
        self.recorded_file(&provenance["baseline"]["archive"])?;
        let rollback = self.observation("rollback")?;
        for (check, candidate_passed, restored) in [
            ("qualification", true, true),
            ("failedCandidateControl", false, true),
            ("substitutedBaselineControl", true, false),
        ] {
            let row = &rollback[check];
            require(
                row["candidatePassed"] == candidate_passed
                    && row["baselineRestored"] == restored
                    && row["rollbackDigestRefused"] == !restored
                    && row["candidateWithdrawn"] == true
                    && row["originalArchivesRetrievable"] == true
                    && row["baselineCompilerSha256"] == provenance["baseline"]["binary"]["sha256"],
                check,
            )?;
        }
        let repeatability = self.observation("reproducibility")?;
        let pairs = repeatability
            .as_array()
            .filter(|rows| rows.len() == 4)
            .ok_or_else(|| invalid("missing archive reproducibility observations"))?;
        for name in ["compiler", "rust", "typescript", "python-pydantic-v2"] {
            let subject = self.receipt.subject(name)?;
            let original = self.root.join(&subject.path);
            let row = pairs
                .iter()
                .find(|row| {
                    row["first"]["path"].as_str().map(Path::new) == Some(original.as_path())
                })
                .ok_or_else(|| invalid(format!("missing repeated {name} archive")))?;
            require(
                row["equal"] == true
                    && row["first"]["sha256"] == subject.sha256
                    && row["second"]["sha256"] == subject.sha256
                    && row["second"]["path"] != row["first"]["path"],
                name,
            )?;
            self.recorded_file(&row["second"])?;
        }
        Ok(())
    }
}

fn verify_compatibility_log(log: &str) -> io::Result<()> {
    require(
        log.lines().last() == Some("Archived compatibility checks completed"),
        "archived compatibility execution",
    )?;
    require(
        log.lines().any(|line| {
            line.strip_suffix(" documents agree; 0 divergence rows, 0 unadjudicated")
                .and_then(|counts| counts.split_once('/'))
                .is_some_and(|(matched, total)| {
                    matched == total && total.parse::<usize>().is_ok_and(|n| n > 0)
                })
        }),
        "archived kernel parity",
    )?;
    for name in [
        "projection_avro_compatibility",
        "compatibility_gate_requires_full_package_agreement",
        "the_generated_json_schema_decides_every_row",
        "the_generated_typescript_validators_decide_every_row",
        "the_generated_dataclass_models_decide_every_row",
        "the_generated_pydantic_models_decide_every_row",
        "the_generated_rust_crate_decides_every_row",
    ] {
        require(
            log.lines()
                .any(|line| line == format!("test {name} ... ok")),
            name,
        )?;
    }
    for name in ["legacy-avro-retirement", "conformance-corpus"] {
        require(
            log.lines().any(|line| {
                line.trim_start()
                    .starts_with(&format!("✓ test/{name}.test.ts "))
            }),
            name,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-007-AC-4", "FR-158-AC-7", "FR-171-CON-2")]
    fn echoed_make_command_or_completion_without_passes_never_qualifies() {
        for log in ["echo 'Archived compatibility checks completed'\n",
            "Archived compatibility checks completed\n",
            "test projection_avro_compatibility ... FAILED\nArchived compatibility checks completed\n"] {
            assert!(verify_compatibility_log(log).is_err());
        }
    }
}
