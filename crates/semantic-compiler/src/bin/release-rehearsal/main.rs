//! Local source release qualification for the semantic compiler.
#![forbid(unsafe_code)]

mod artifacts;
mod assessment;
mod canaries;
mod compiler;
mod selection;

use std::env;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use ix_trace_rs::implements;
use serde_json::{json, Value};

use artifacts::{git_checkout, invalid, json_file, revision, text, Result, Runner, Subject};
use assessment::AssessmentInputs;
use canaries::{Canaries, Canary};
use compiler::Compiler;
use selection::Recovery;

const USAGE: &str = "release-rehearsal CANDIDATE ROLLBACK_BASELINE PUBLISHED_PREDECESSOR NEW_OUTPUT_DIR [--program-evidence FILE] [--publication-review FILE]";

struct Options {
    candidate: OsString,
    baseline: OsString,
    predecessor: OsString,
    output: PathBuf,
    program: Option<PathBuf>,
    publication: Option<PathBuf>,
}

impl Options {
    fn parse() -> Result<Self> {
        let mut arguments = env::args_os().skip(1);
        let mut position = || arguments.next().ok_or_else(|| invalid(USAGE));
        let mut options = Self {
            candidate: position()?,
            baseline: position()?,
            predecessor: position()?,
            output: position()?.into(),
            program: None,
            publication: None,
        };
        while let Some(flag) = arguments.next() {
            let slot = match flag.to_str() {
                Some("--program-evidence") if options.program.is_none() => &mut options.program,
                Some("--publication-review") if options.publication.is_none() => {
                    &mut options.publication
                }
                _ => return Err(invalid(USAGE).into()),
            };
            let path = PathBuf::from(arguments.next().ok_or_else(|| invalid(USAGE))?);
            *slot = Some(path.canonicalize()?);
        }
        Ok(options)
    }
}

fn output_root(path: &Path, checkout: &Path) -> Result<PathBuf> {
    let parent = path
        .parent()
        .filter(|directory| !directory.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()?;
    let root = parent.join(
        path.file_name()
            .ok_or_else(|| invalid("output directory has no name"))?,
    );
    if root.starts_with(checkout) {
        return Err(invalid("the rehearsal output must be outside the source checkout").into());
    }
    fs::DirBuilder::new().mode(0o700).create(&root)?;
    Ok(root)
}

struct Rehearsal<'a> {
    checkout: &'a Path,
    output: &'a Path,
    runner: Runner,
    substitute: PathBuf,
}

impl Rehearsal<'_> {
    fn install(&self, revision: &str, directory: &str) -> Result<Compiler> {
        eprintln!("Staging and installing {directory} from {revision}");
        Compiler::install(
            &self.runner,
            self.checkout,
            revision,
            self.output.join(directory),
            &self.substitute,
        )
    }

    fn stage_canaries(&self, compiler: &Compiler) -> Result<Vec<Canary>> {
        eprintln!(
            "Generating native packages with {}",
            compiler.binary.path.display()
        );
        compiler.prepare_generators(&self.runner)?;
        let ir = compiler.compile_probe(&self.runner, "canary-ir")?;
        let epoch = compiler::repository_epoch(self.checkout, &compiler.revision)?;
        Canaries {
            runner: &self.runner,
            compiler,
            epoch: &epoch,
        }
        .package(&ir)
    }

    #[implements("FR-158-AC-3", "FR-158-AC-4", "NFR-040-AC-3")]
    fn qualify(
        &self,
        compiler: &Compiler,
        canaries: &mut Vec<Canary>,
        repeated: &mut Vec<Canary>,
        repeated_compiler: &mut Option<Compiler>,
        failures: &mut Vec<String>,
    ) -> Result<()> {
        let ir = compiler.compile_probe(&self.runner, "admitted")?;
        for outcome in [
            compiler.retired_versions(&self.runner, &ir),
            self.stage_canaries(compiler)
                .map(|staged| *canaries = staged),
        ] {
            if let Err(error) = outcome {
                failures.push(error.to_string());
            }
        }
        let epoch = compiler::repository_epoch(self.checkout, &compiler.revision)?;
        let installer = Canaries {
            runner: &self.runner,
            compiler,
            epoch: &epoch,
        };
        let mut rejected_archives = Vec::new();
        for canary in canaries.iter_mut() {
            let result = artifacts::substitution_refusal(installer.install(canary, &self.substitute))
                .and_then(|refusal| {
                    rejected_archives.push(json!({"language": canary.language, "subject": canary.subject, "refusal": refusal}));
                    installer.install(canary, &canary.subject.path)
                });
            match result {
                Ok(dependencies) => canary.installed_dependencies = Some(dependencies),
                Err(error) => failures.push(error.to_string()),
            }
        }
        json_file(
            &compiler.root.join("canary-substitution.json"),
            &rejected_archives,
        )?;
        if let Err(error) = compiler.corpus(&self.runner) {
            failures.push(error.to_string());
        }
        let second = repeated_compiler.insert(self.install(&compiler.revision, "repeat")?);
        *repeated = self.stage_canaries(second)?;
        let original_canary_ir = Subject::new(compiler.root.join("canary-ir.json"))?;
        let repeated_canary_ir = Subject::new(second.root.join("canary-ir.json"))?;
        original_canary_ir.verify(&repeated_canary_ir.path)?;
        let mut comparisons = Vec::new();
        same_artifact(&compiler.archive, &second.archive, &mut comparisons)?;
        let stage_inputs_match = compiler.tools == second.tools
            && compiler
                .build_inputs
                .iter()
                .map(|input| &input.sha256)
                .eq(second.build_inputs.iter().map(|input| &input.sha256));
        let packaging_inputs_match = canaries.len() == 3
            && repeated.len() == 3
            && canaries.iter().zip(repeated.iter()).all(|(first, second)| {
                first.target == second.target
                    && first.backend == second.backend
                    && first.packaging_inputs == second.packaging_inputs
            });
        json_file(
            &self.output.join("repeatability-inputs.json"),
            &json!({
                "stageToolsAndLocksMatch": stage_inputs_match,
                "canaryPackagingInputsMatch": packaging_inputs_match,
            }),
        )?;
        if stage_inputs_match && packaging_inputs_match {
            for (original, another) in canaries.iter().zip(repeated.iter()) {
                same_artifact(&original.subject, &another.subject, &mut comparisons)?;
            }
        } else {
            failures.push("Repeat stages used different resolved packaging inputs or tools".into());
        }
        json_file(&self.output.join("reproducibility.json"), &comparisons)?;
        json_file(
            &self.output.join("repeated-canary-input.json"),
            &[original_canary_ir, repeated_canary_ir],
        )?;
        if comparisons.len() != 4 || comparisons.iter().any(|row| row["equal"] != true) {
            failures
                .push("Independent stages did not produce all four byte-identical archives".into());
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(invalid("one or more local candidate checks failed").into())
        }
    }

    fn rollback_controls(&self, baseline: &Compiler, candidate: &Compiler) -> Result<Recovery> {
        let (_, record) = selection::exercise(
            &self.runner,
            self.output,
            baseline,
            candidate,
            "failure-control",
            None,
            |selected| {
                let mut compiler =
                    self.runner
                        .command(&selected.source, &selected.binary.path, &[])?;
                let result = compiler
                    .args(["compile", "--package"])
                    .arg(selected.source.join("missing-package-control"))
                    .arg("--out")
                    .arg(self.output.join("unexpected-control.ir.json"))
                    .output()?;
                fs::write(
                    self.output.join("failed-candidate-observation.stderr"),
                    &result.stderr,
                )?;
                if result.status.success() {
                    return Ok(());
                }
                Err(invalid(format!("candidate command returned {}", result.status)).into())
            },
        )?;
        Ok(record)
    }

    fn run(&self, options: &Options) -> Result<bool> {
        let baseline_revision = revision(self.checkout, &options.baseline)?;
        let candidate_revision = revision(self.checkout, &options.candidate)?;
        let published_predecessor = revision(self.checkout, &options.predecessor)?;
        if baseline_revision == candidate_revision {
            return Err(
                invalid("candidate and rollback baseline must be separate revisions").into(),
            );
        }
        let baseline = self.install(&baseline_revision, "baseline")?;
        let candidate = self.install(&candidate_revision, "candidate")?;
        let mut canaries = Vec::new();
        let mut repeated = Vec::new();
        let mut repeated_compiler = None;
        let mut failures = Vec::new();
        log_range(self.checkout, self.output, &baseline, &candidate)?;
        let regular = selection::exercise(
            &self.runner,
            self.output,
            &baseline,
            &candidate,
            "qualification",
            None,
            |selected| {
                self.qualify(
                    selected,
                    &mut canaries,
                    &mut repeated,
                    &mut repeated_compiler,
                    &mut failures,
                )
            },
        )
        .map(|(outcome, record)| {
            if let Err(error) = outcome {
                failures.push(error.to_string());
            }
            record
        });
        selection::record_control(self.output, "qualification", &regular)?;
        let negative = self.rollback_controls(&baseline, &candidate);
        selection::record_control(self.output, "failedCandidateControl", &negative)?;
        if negative
            .as_ref()
            .is_ok_and(|record| record.candidate_passed)
        {
            failures.push("The post-selection candidate failure control did not fail".into());
        }
        for record in [&regular, &negative] {
            match record {
                Ok(record)
                    if record.baseline_restored
                        && record.candidate_withdrawn
                        && record.original_archives_retrievable => {}
                Ok(_) => failures
                    .push("Local rollback did not restore a runnable retained baseline".into()),
                Err(error) => {
                    failures.push(format!("Rollback control could not complete: {error}"))
                }
            }
        }
        let substituted = selection::exercise(
            &self.runner,
            self.output,
            &baseline,
            &candidate,
            "substituted-baseline",
            Some(&self.substitute),
            |selected| selected.compile_probe(&self.runner, "substitution-control"),
        )
        .map(|(_, record)| record);
        selection::record_control(self.output, "substitutedBaselineControl", &substituted)?;
        if !substituted.is_ok_and(|record| {
            record.candidate_passed
                && !record.baseline_restored
                && record.rollback_digest_refused
                && record.candidate_withdrawn
                && record.original_archives_retrievable
        }) {
            failures.push(
                "Recovery did not refuse the substituted baseline and withdraw the candidate"
                    .into(),
            );
        }
        self.record_material(
            &baseline,
            &candidate,
            &canaries,
            &repeated,
            repeated_compiler.as_ref(),
        )?;
        assessment::report(AssessmentInputs {
            runner: &self.runner,
            checkout: self.checkout,
            output: self.output,
            candidate: &candidate,
            published_predecessor: &published_predecessor,
            program: options.program.as_deref(),
            publication: options.publication.as_deref(),
            technical_failures: &failures,
        })?;
        Ok(failures.is_empty())
    }

    #[implements("FR-158-AC-9", "NFR-040-AC-1")]
    fn record_material(
        &self,
        baseline: &Compiler,
        candidate: &Compiler,
        canaries: &[Canary],
        repeated: &[Canary],
        repeated_compiler: Option<&Compiler>,
    ) -> Result<()> {
        json_file(
            &self.output.join("provenance.json"),
            &json!({
                "candidate": candidate, "baseline": baseline,
                "canaries": canaries, "repeatedCanaries": repeated,
                "repeatCompiler": repeated_compiler, "irContract": "2.0.0",
            }),
        )?;
        let installs = canaries
            .iter()
            .map(|canary| {
                let dependencies = canary
                    .installed_dependencies
                    .as_ref()
                    .map(|path| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(path)?)?) })
                    .transpose()?;
                Ok(json!({"language": canary.language, "dependencies": dependencies}))
            })
            .collect::<Result<Vec<_>>>()?;
        json_file(
            &self.output.join("bill-of-materials.json"),
            &json!({
                "candidateCompilerBuild": serde_json::from_slice::<Value>(&fs::read(&candidate.workspace_dependencies)?)?,
                "baselineCompilerBuild": serde_json::from_slice::<Value>(&fs::read(&baseline.workspace_dependencies)?)?,
                "installedCanaryDependencies": installs,
            }),
        )
    }
}

fn same_artifact(first: &Subject, second: &Subject, results: &mut Vec<Value>) -> Result<()> {
    first.verify(&first.path)?;
    second.verify(&second.path)?;
    results.push(json!({"first": first, "second": second, "equal": first.sha256 == second.sha256}));
    Ok(())
}

fn log_range(
    checkout: &Path,
    output: &Path,
    baseline: &Compiler,
    candidate: &Compiler,
) -> Result<()> {
    let range = format!("{}..{}", baseline.revision, candidate.revision);
    let changes = text(
        Command::new("git")
            .current_dir(checkout)
            .args(["log", "--format=%H %s", &range])
            .output()?,
        "source release change range",
    )?;
    fs::write(output.join("changes.txt"), format!("{range}\n{changes}\n"))?;
    Ok(())
}

fn execute() -> Result<bool> {
    let options = Options::parse()?;
    let checkout = git_checkout()?;
    let output = output_root(&options.output, &checkout)?;
    let substitute = output.join("substituted-archive");
    fs::write(&substitute, "deliberate artifact substitution control")?;
    let runner = Runner::new(checkout.clone(), output.join("build-cache"))?;
    let rehearsal = Rehearsal {
        checkout: &checkout,
        output: &output,
        runner,
        substitute,
    };
    match rehearsal.run(&options) {
        Ok(passed) => {
            println!("{}", output.join("assessment.json").display());
            Ok(passed)
        }
        Err(error) => {
            assessment::write_technical_failure(&output, &[error.to_string()])?;
            Err(error)
        }
    }
}

fn main() -> ExitCode {
    match execute() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
