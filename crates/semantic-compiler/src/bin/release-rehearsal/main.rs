//! Local source release qualification for the semantic compiler.
#![forbid(unsafe_code)]

mod artifacts;
mod assessment;
mod author;
mod bundle;
mod canaries;
mod compiler;
mod guide;
mod notices;
mod python_route;
mod selection;

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use agent_ix_semantic_compiler::release_support::{
    bundle_subject, declaration_profile, Artifact, AuthorWorkflow, Authority, EvidenceOptions,
    Receipt,
};
use ix_trace_rs::implements;
use serde_json::{json, Value};

use artifacts::{
    git_checkout, invalid, json_file, logged, revision, text, Result, Runner, Subject,
};
use canaries::{Canaries, Canary};
use compiler::{Compiler, Delivery};
use selection::Recovery;

const USAGE: &str = "release-rehearsal CANDIDATE ROLLBACK_BASELINE NEW_OUTPUT_DIR [--declaration-validator-observation FILE] [evidence options]\nrelease-rehearsal --assess RETAINED_RUN_DIR NEW_OUTPUT_DIR [evidence options]\nrelease-rehearsal --verify-publication-draft RELEASE_METADATA_JSON RESOLVED_TAG_COMMIT_FILE RELEASE_ASSET_DIRECTORY\nEvidence options: --predecessor-run DIR --program-evidence FILE --publication-review FILE --historical";

enum Action {
    Stage {
        candidate: OsString,
        baseline: OsString,
    },
    Assess(PathBuf),
    VerifyPublicationDraft {
        metadata: PathBuf,
        resolved_tag_commit: PathBuf,
        assets: PathBuf,
    },
}

struct Options {
    action: Action,
    output: PathBuf,
    evidence: EvidenceOptions,
    declaration_validator_observation: Option<PathBuf>,
}

impl Options {
    fn parse() -> Result<Self> {
        let arguments: Vec<_> = env::args_os().skip(1).collect();
        if arguments
            .first()
            .is_some_and(|argument| argument == "--verify-publication-draft")
        {
            let [_, metadata, resolved_tag_commit, assets] = arguments.as_slice() else {
                return Err(invalid(USAGE).into());
            };
            return Ok(Self {
                action: Action::VerifyPublicationDraft {
                    metadata: PathBuf::from(metadata.as_os_str()),
                    resolved_tag_commit: PathBuf::from(resolved_tag_commit.as_os_str()),
                    assets: PathBuf::from(assets.as_os_str()),
                },
                output: PathBuf::new(),
                evidence: EvidenceOptions::default(),
                declaration_validator_observation: None,
            });
        }
        let mut arguments = arguments.into_iter();
        let mut position = || arguments.next().ok_or_else(|| invalid(USAGE));
        let first = position()?;
        let action = if first == "--assess" {
            Action::Assess(position()?.into())
        } else {
            Action::Stage {
                candidate: first,
                baseline: position()?,
            }
        };
        let mut options = Self {
            action,
            output: position()?.into(),
            evidence: EvidenceOptions::default(),
            declaration_validator_observation: None,
        };
        while let Some(flag) = arguments.next() {
            if flag == "--declaration-validator-observation" {
                if !matches!(options.action, Action::Stage { .. })
                    || options.declaration_validator_observation.is_some()
                {
                    return Err(invalid(USAGE).into());
                }
                options.declaration_validator_observation =
                    Some(arguments.next().ok_or_else(|| invalid(USAGE))?.into());
            } else {
                options.evidence.parse(flag, &mut arguments)?;
            }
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
    fn install(&self, revision: &str, directory: &str, delivery: Delivery) -> Result<Compiler> {
        eprintln!("Staging and installing {directory} from {revision}");
        Compiler::install(
            &self.runner,
            self.checkout,
            revision,
            self.output.join(directory),
            &self.substitute,
            delivery,
        )
    }

    fn stage_canaries(&self, compiler: &Compiler) -> Result<Vec<Canary>> {
        eprintln!(
            "Generating native packages with {}",
            compiler.binary.path.display()
        );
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
        if let Some(bundle) = &compiler.bundle {
            if let Err(error) = python_route::compare(&self.runner, compiler, bundle) {
                failures.push(error.to_string());
            }
        }
        let second = repeated_compiler.insert(self.install(
            &compiler.revision,
            "repeat",
            Delivery::Bundle,
        )?);
        *repeated = self.stage_canaries(second)?;
        let original_canary_ir = Subject::new(compiler.root.join("canary-ir.json"))?;
        let repeated_canary_ir = Subject::new(second.root.join("canary-ir.json"))?;
        original_canary_ir.verify(&repeated_canary_ir.path)?;
        let mut comparisons = Vec::new();
        same_artifact(&compiler.archive, &second.archive, &mut comparisons)?;
        if let (Some(first), Some(second)) = (&compiler.bundle, &second.bundle) {
            same_artifact(&first.archive, &second.archive, &mut comparisons)?;
        }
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
        if comparisons.len() != 5 || comparisons.iter().any(|row| row["equal"] != true) {
            failures
                .push("Independent stages did not produce all five byte-identical archives".into());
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

    fn run(
        &self,
        candidate: &OsString,
        baseline: &OsString,
        validator: Option<&Path>,
    ) -> Result<()> {
        let baseline_revision = revision(self.checkout, baseline)?;
        let candidate_revision = revision(self.checkout, candidate)?;
        if baseline_revision == candidate_revision {
            return Err(
                invalid("candidate and rollback baseline must be separate revisions").into(),
            );
        }
        let baseline = self.install(&baseline_revision, "baseline", Delivery::Source)?;
        let candidate = self.install(&candidate_revision, "candidate", Delivery::Bundle)?;
        let corpus = [
            "conformance/corpus.json",
            "conformance/divergences.json",
            "conformance/thresholds.json",
            "conformance/adapters/registry.json",
        ]
        .into_iter()
        .map(|path| Subject::new(candidate.source.join(path)))
        .collect::<Result<Vec<_>>>()?;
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
        let compatibility = self.output.join("compatibility-checks.log");
        if failures.is_empty() {
            let checks = self
                .runner
                .offline_checks(&candidate.source)
                .and_then(|mut command| logged(&mut command, &compatibility));
            if let Err(error) = checks {
                failures.push(format!("Archived compatibility checks: {error}"));
            }
        }
        if let Err(error) = self.declaration_profile(&candidate, validator) {
            failures.push(format!("Archived declaration profile: {error}"));
        }
        for subject in &corpus {
            if let Err(error) = subject.verify(&subject.path) {
                failures.push(format!(
                    "Registered corpus input changed during qualification: {error}"
                ));
            }
        }
        let author_workflows = candidate
            .bundle
            .iter()
            .map(|bundle| {
                eprintln!("Running the author workflow on {}", bundle.host);
                let outcome =
                    author::workflow(&self.runner, self.checkout, self.output, &candidate, bundle);
                (bundle.host.to_owned(), outcome)
            })
            .collect();
        self.record_receipt(
            &candidate,
            &canaries,
            author_workflows,
            failures,
            &compatibility,
        )
    }

    #[implements("FR-088-AC-18", "FR-088-AC-19", "FR-088-AC-20", "FR-171-AC-8")]
    fn declaration_profile(&self, candidate: &Compiler, validator: Option<&Path>) -> Result<()> {
        let archive = Artifact::record(self.output, &candidate.archive.path)?;
        if !declaration_profile::selected_for_staging(
            self.output,
            &candidate.source,
            &candidate.revision,
            &archive,
        )? {
            if validator.is_some() {
                return Err(invalid("validator evidence supplied for an archive outside the FR-088 declaration-profile boundary").into());
            }
            return Ok(());
        }
        let validator = validator.ok_or_else(|| {
            invalid(
                "FR-088 needs --declaration-validator-observation from the exact candidate archive",
            )
        })?;
        let producer = self.output.join("declaration-producer.log");
        logged(
            self.runner
                .offline_node(&candidate.source)?
                .args([declaration_profile::PRODUCER, "--check"]),
            &producer,
        )?;
        let node = candidate.tools["node"]
            .as_str()
            .ok_or_else(|| invalid("archived Node version is missing"))?;
        declaration_profile::record(
            self.output,
            &candidate.source,
            &candidate.revision,
            &archive,
            node,
            &fs::read_to_string(producer)?,
            validator,
        )?;
        Ok(())
    }

    #[implements("FR-170-AC-3", "FR-171-AC-7", "NFR-040-AC-2")]
    fn record_receipt(
        &self,
        candidate: &Compiler,
        canaries: &[Canary],
        author_workflows: BTreeMap<String, AuthorWorkflow>,
        failures: Vec<String>,
        compatibility: &Path,
    ) -> Result<()> {
        let ir = candidate
            .source
            .join("packages/semantic-kernel/semantic-ir.json");
        let mut subjects = BTreeMap::new();
        for (name, path) in [
            ("compiler", candidate.archive.path.clone()),
            ("executable", candidate.binary.path.clone()),
            ("ir", ir),
            ("provenance", self.output.join("provenance.json")),
            ("dependencies", self.output.join("bill-of-materials.json")),
            ("rollback", self.output.join("rollback.json")),
            ("reproducibility", self.output.join("reproducibility.json")),
            ("parity", compatibility.to_owned()),
            (
                declaration_profile::SUBJECT,
                self.output.join(declaration_profile::REPORT),
            ),
            ("corpus", candidate.root.join("differential.json")),
            (
                "corpus-bindings",
                candidate.root.join("corpus-bindings.json"),
            ),
            ("schema-sites", candidate.root.join("schema-sites.json")),
            ("python-route", candidate.root.join("python-route.json")),
        ] {
            if path.is_file()
                || matches!(
                    name,
                    "compiler" | "ir" | "provenance" | "dependencies" | "rollback"
                )
            {
                subjects.insert(name.to_owned(), Artifact::record(self.output, &path)?);
            }
        }
        for canary in canaries {
            subjects.insert(
                canary.target.to_owned(),
                Artifact::record(self.output, &canary.subject.path)?,
            );
            if let Some(dependencies) = &canary.installed_dependencies {
                subjects.insert(
                    format!("{}-install", canary.target),
                    Artifact::record(self.output, &dependencies.with_file_name("run.log"))?,
                );
            }
        }
        if let Some(bundle) = &candidate.bundle {
            subjects.insert(
                bundle_subject(bundle.host),
                Artifact::record(self.output, &bundle.archive.path)?,
            );
        }
        let mut tracked_inputs = candidate
            .build_inputs
            .iter()
            .chain(&candidate.schema_subjects)
            .map(|subject| {
                subject
                    .path
                    .strip_prefix(&candidate.source)
                    .map(Path::to_owned)
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        if subjects.contains_key(declaration_profile::SUBJECT) {
            tracked_inputs.push(PathBuf::from(declaration_profile::PROFILE));
        }
        Receipt {
            source_revision: candidate.revision.clone(),
            compiler_version: candidate.compiler_version.clone(),
            tracked_inputs,
            subjects,
            author_workflows,
            technical_holds: failures,
        }
        .write(self.output)?;
        Ok(())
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
                "bundleComponents": candidate.bundle.as_ref().map(|bundle| &bundle.components),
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
    if let Action::VerifyPublicationDraft {
        metadata,
        resolved_tag_commit,
        assets,
    } = &options.action
    {
        assessment::verify_publication_draft(metadata, resolved_tag_commit, assets)?;
        println!("Verified the staged semantic compiler release draft");
        return Ok(true);
    }
    let checkout = git_checkout()?;
    let output = output_root(&options.output, &checkout)?;
    let authority = Authority::resolve();
    let (candidate, baseline) = match options.action {
        Action::Stage {
            candidate,
            baseline,
        } => (candidate, baseline),
        Action::Assess(retained) => {
            return assessment::report(&authority, &retained, &output, &options.evidence);
        }
        Action::VerifyPublicationDraft { .. } => {
            return Err(invalid("unexpected publication verification action").into());
        }
    };
    let substitute = output.join("substituted-archive");
    fs::write(&substitute, "deliberate artifact substitution control")?;
    let runner = Runner::new(checkout.clone(), output.join("build-cache"))?;
    let rehearsal = Rehearsal {
        checkout: &checkout,
        output: &output,
        runner,
        substitute,
    };
    match rehearsal.run(
        &candidate,
        &baseline,
        options.declaration_validator_observation.as_deref(),
    ) {
        Ok(()) => {
            let passed = assessment::report(&authority, &output, &output, &options.evidence)?;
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
