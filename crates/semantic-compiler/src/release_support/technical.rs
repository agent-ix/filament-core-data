//! Verify the affirmative observations recorded by archive qualification.

use std::fs;
use std::io;
use std::path::Path;

use ix_trace_rs::implements;
use serde_json::Value;

use super::{bundle_subject, invalid, Artifact, Run, HOSTS};

const TARGETS: [(&str, &str); 3] = [
    ("rust", "Rust"),
    ("typescript", "TypeScript"),
    ("python-pydantic-v2", "Python"),
];

/// The targets that the bundled Python packages generate.
pub const PYTHON_TARGETS: [&str; 2] = ["python-pydantic-v2", "python-dataclass"];

/// Require the bundled Python packages to give the result of the complete locked
/// environment for every document, and each target to generate from one.
///
/// # Errors
///
/// Names each document and target with another result and the message of its
/// bundled run, or the target without a generated document.
#[implements("FR-190-AC-16")]
pub fn check_python_route(record: &Value) -> io::Result<()> {
    let rows: &[Value] = record.as_array().map_or(&[], Vec::as_slice);
    let different = rows
        .iter()
        .filter(|row| row["equal"] != true)
        .map(|row| {
            let field = |name: &str| row[name].as_str().unwrap_or_default();
            format!(
                "{} from {}: {}",
                field("target"),
                field("document"),
                field("message")
            )
        })
        .collect::<Vec<_>>();
    if !different.is_empty() {
        return Err(invalid(format!(
            "the bundled Python packages gave another result for {}",
            different.join("; ")
        )));
    }
    for target in PYTHON_TARGETS {
        require(
            rows.iter()
                .any(|row| row["target"] == target && row["status"] == 0),
            &format!("bundled Python generation of {target}"),
        )?;
    }
    Ok(())
}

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
    #[implements("FR-158-AC-7", "FR-190-AC-11")]
    pub(super) fn author_workflow_holds(&self) -> Vec<String> {
        HOSTS
            .into_iter()
            .filter_map(|host| {
                let bundle = self.receipt.subjects.get(&bundle_subject(host));
                let reason = match (bundle, self.receipt.author_workflows.get(host)) {
                    (None, _) => "no bundle was staged",
                    (_, None) => "no outcome was recorded",
                    (Some(bundle), Some(run)) if run.bundle_sha256 != bundle.sha256 => {
                        "the recorded outcome is for a different bundle"
                    }
                    (_, Some(run)) => run.failure.as_deref()?,
                };
                Some(format!("author workflow on {host}: {reason}"))
            })
            .collect()
    }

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
        "FR-007-CON-1",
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
        let provenance = self.observation("provenance")?;
        require(
            provenance["candidate"]["revision"] == self.receipt.source_revision
                && provenance["candidate"]["compilerVersion"] == self.receipt.compiler_version
                && provenance["candidate"]["archive"]["sha256"] == compiler.sha256
                && provenance["candidate"]["binary"]["sha256"] == executable.sha256
                && provenance["irContract"] == "2.0.0",
            "candidate provenance",
        )?;
        for host in HOSTS {
            let name = bundle_subject(host);
            require(
                provenance["candidate"]["bundle"]["archive"]["sha256"]
                    == self.receipt.subject(&name)?.sha256,
                &format!("{name} provenance"),
            )?;
        }
        let inventory = self.observation("dependencies")?;
        require(
            inventory["bundleComponents"]
                .as_array()
                .is_some_and(|rows| {
                    !rows.is_empty()
                        && rows
                            .iter()
                            .all(|row| row["name"].is_string() && row["version"].is_string())
                }),
            "bundle component inventory",
        )?;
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
        check_python_route(&self.observation("python-route")?)?;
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
        let names = ["compiler", "rust", "typescript", "python-pydantic-v2"]
            .map(str::to_owned)
            .into_iter()
            .chain(HOSTS.map(bundle_subject))
            .collect::<Vec<_>>();
        let pairs = repeatability
            .as_array()
            .filter(|rows| rows.len() == names.len())
            .ok_or_else(|| invalid("missing archive reproducibility observations"))?;
        for name in &names {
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

#[implements("FR-007-CON-1", "FR-007-AC-4", "FR-158-AC-7", "FR-158-AC-10")]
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
    // Vitest's summary-only reporter omits the filename. Bind its counts to
    // the single-file, single-case command that the archived Make target runs.
    let filtered_pass = log
        .split_once("\npnpm exec vitest run test/conformance-corpus.test.ts -t TC-298 --no-color\n")
        .and_then(|(_, tail)| tail.split_once("\ncargo test "))
        .is_some_and(|(report, _)| {
            let lines: Vec<_> = report
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .collect();
            let (run, files, tests, start, duration, file_result) = match lines.as_slice() {
                [run, files, tests, start, duration] => {
                    (*run, *files, *tests, *start, *duration, None)
                }
                [run, file_result, files, tests, start, duration] => {
                    (*run, *files, *tests, *start, *duration, Some(*file_result))
                }
                _ => return false,
            };
            let tests = tests.split_whitespace().collect::<Vec<_>>();
            let selected_counts = match tests.as_slice() {
                ["Tests", "1", "passed", "|", skipped, "skipped", total] => {
                    skipped.parse::<usize>().ok().and_then(|skipped| {
                        total
                            .strip_prefix('(')
                            .and_then(|total| total.strip_suffix(')'))
                            .and_then(|total| total.parse::<usize>().ok())
                            .filter(|total| skipped.checked_add(1) == Some(*total))
                            .map(|total| (skipped, total))
                    })
                }
                _ => None,
            };
            let Some((skipped, total)) = selected_counts else {
                return false;
            };
            let valid_file_result =
                file_result.is_none_or(|line| valid_conformance_file_result(line, skipped, total));
            run.starts_with("RUN  v")
                && files
                    .split_whitespace()
                    .eq(["Test", "Files", "1", "passed", "(1)"])
                && valid_file_result
                && start.starts_with("Start at ")
                && duration.starts_with("Duration ")
        });
    require(filtered_pass, "conformance-corpus")
}

fn valid_conformance_file_result(
    line: &str,
    expected_skipped: usize,
    expected_total: usize,
) -> bool {
    let Some(line) = line.strip_prefix("✓ test/conformance-corpus.test.ts (") else {
        return false;
    };
    let Some((counts, elapsed)) = line.split_once(") ") else {
        return false;
    };
    let Some(elapsed) = elapsed.strip_suffix("ms") else {
        return false;
    };
    let Some((tests, skipped)) = counts.split_once(" tests | ") else {
        return false;
    };
    tests
        .parse::<usize>()
        .is_ok_and(|tests| tests == expected_total)
        && skipped
            .strip_suffix(" skipped")
            .and_then(|skipped| skipped.parse::<usize>().ok())
            == Some(expected_skipped)
        && elapsed.parse::<u64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;
    use serde_json::json;

    #[test]
    #[trace("FR-190-AC-16", "TC-2605")]
    fn a_python_target_without_a_generated_document_is_named() {
        let [first, second] = PYTHON_TARGETS;
        let row = |target: &str, status: i32| json!({"document": "model.json", "target": target, "status": status, "equal": true, "message": ""});
        check_python_route(&json!([row(first, 0), row(second, 0), row(second, 1)])).unwrap();
        for record in [
            json!([]),
            json!([row(first, 0)]),
            json!([row(first, 0), row(second, 1)]),
        ] {
            assert!(check_python_route(&record).is_err(), "{record}");
        }
    }

    #[test]
    #[trace("FR-007-AC-4", "FR-158-AC-7", "FR-171-CON-2")]
    fn echoed_make_command_or_completion_without_passes_never_qualifies() {
        for log in [
            "echo 'Archived compatibility checks completed'\n",
            "Archived compatibility checks completed\n",
            "test compatibility_gate_requires_full_package_agreement ... FAILED\nArchived compatibility checks completed\n",
        ] {
            assert!(verify_compatibility_log(log).is_err());
        }
    }

    #[test]
    #[trace("FR-007-AC-4", "FR-158-AC-7", "FR-158-AC-10")]
    fn summary_only_vitest_requires_the_expected_filtered_pass() {
        let log = concat!(
            "1/1 documents agree; 0 divergence rows, 0 unadjudicated\n",
            "pnpm exec vitest run test/conformance-corpus.test.ts -t TC-298 --no-color\n",
            " RUN  v5.1.2 /archive/source\n",
            " Test Files  1 passed (1)\n",
            "      Tests  1 passed | 108 skipped (109)\n",
            "   Start at  22:39:53\n",
            "   Duration  4.46s (import 91%, transform 8%, tests 1%)\n",
            "cargo test --offline --locked\n",
            "test compatibility_gate_requires_full_package_agreement ... ok\n",
            "test the_generated_json_schema_decides_every_row ... ok\n",
            "test the_generated_typescript_validators_decide_every_row ... ok\n",
            "test the_generated_dataclass_models_decide_every_row ... ok\n",
            "test the_generated_pydantic_models_decide_every_row ... ok\n",
            "test the_generated_rust_crate_decides_every_row ... ok\n",
            "Archived compatibility checks completed\n",
        );
        assert!(verify_compatibility_log(log).is_ok());
        let actual_vitest_file_result = log.replace(
            " RUN  v5.1.2 /archive/source\n",
            " RUN  v5.1.2 /archive/source\n ✓ test/conformance-corpus.test.ts (109 tests | 108 skipped) 30ms\n",
        );
        assert!(verify_compatibility_log(&actual_vitest_file_result).is_ok());
        for invalid in [
            log.replace("TC-298", "TC-299"),
            log.replace(" --no-color", ""),
            log.replace("1 passed | 108 skipped", "109 skipped"),
            log.replace("1 passed | 108 skipped", "1 passed garbage | 108 skipped"),
            log.replace("1 passed | 108 skipped", "1 passed | 2 passed"),
            log.replace(
                "      Tests  1 passed | 108 skipped (109)\n",
                "      Tests  1 passed | 108 skipped (109)\n      Tests  1 passed | 108 skipped (109)\n",
            ),
            log.replace("Tests  1 passed", "Tests  1 passed | 1 failed"),
            log.replace(
                "108 skipped (109)",
                &format!("{} skipped ({})", usize::MAX, usize::MAX),
            ),
            log.replace(
                " Test Files",
                "pnpm exec vitest run other.test.ts\n Test Files",
            ),
            actual_vitest_file_result.replace(
                "✓ test/conformance-corpus.test.ts (109 tests | 108 skipped) 30ms",
                "✓ test/other.test.ts (109 tests | 108 skipped) 30ms",
            ),
            actual_vitest_file_result.replace(
                "✓ test/conformance-corpus.test.ts (109 tests | 108 skipped) 30ms",
                "✓ test/conformance-corpus.test.ts (109 tests | 108 skipped) 30ms\nextra output",
            ),
            actual_vitest_file_result.replace(
                "✓ test/conformance-corpus.test.ts (109 tests | 108 skipped) 30ms",
                "✓ test/conformance-corpus.test.ts (109 tests | 108 skipped) 30ms\n✓ test/conformance-corpus.test.ts (109 tests | 108 skipped) 30ms",
            ),
            actual_vitest_file_result.replace(
                "109 tests | 108 skipped",
                "109 tests | 0 skipped",
            ),
            actual_vitest_file_result.replace(
                "109 tests | 108 skipped",
                "110 tests | 108 skipped",
            ),
            log.replace("      Tests", "      Tests  1 failed (1)\n      Tests"),
        ] {
            assert!(verify_compatibility_log(&invalid).is_err());
        }
        let colored = log.replace("RUN  v", "\u{1b}[32mRUN  v");
        assert!(verify_compatibility_log(&colored).is_err());
    }
}
