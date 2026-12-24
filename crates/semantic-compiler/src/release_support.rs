//! Authority, subjects and evidence shared by the two release qualification routes.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use agent_ix_semantic_ir::json::to_document_string;
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::compatibility::{
    compare_with_missing_families, CompatibilityReport, Disposition, Family,
};
use crate::{read_ir, ImportedExports};

/// Bound FR-088 declaration-profile observations for archive qualification.
pub mod declaration_profile;
#[cfg(test)]
#[path = "../tests/release_routes/fixtures.rs"]
mod qualification_fixtures;
mod technical;
pub use technical::{check_python_route, PYTHON_TARGETS};

const REPOSITORY: &str = "https://github.com/agent-ix/filament-core-data.git";
const CATALOG: &str = "docs/semantic-data-system/support-catalog.json";
const EXCLUDED_REVISION: &str = "aa03bc4cfb19773e037df979a43161fd8fa5491d";
const HISTORY: &str =
    include_str!("../../../docs/semantic-data-system/evidence/plat-293-baseline-admission.json");
const EXCLUDED_IR: &str = "84796a9081440b74226c2282c609719bd27cde2afccbfacffb8e9dacbd24cd0e";
const RECEIPT: &str = "qualification-inputs.json";

/// The hosts for which a release carries a command line bundle.
pub const HOSTS: [&str; 1] = ["x86_64-linux"];

/// The receipt's subject name for the bundle archive of one host.
#[must_use]
pub fn bundle_subject(host: &str) -> String {
    format!("bundle-{host}")
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn file_digest(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}

/// One external archived or retained evidence subject, relative to its run root.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Artifact {
    path: PathBuf,
    sha256: String,
}

impl Artifact {
    /// Record the bytes at a subject path inside a run.
    pub fn record(root: &Path, file: &Path) -> io::Result<Self> {
        let path = file
            .strip_prefix(root)
            .map_err(|_| invalid("evidence subject is outside its run directory"))?
            .to_owned();
        let artifact = Self {
            path,
            sha256: file_digest(file)?,
        };
        artifact.verify(root)?;
        Ok(artifact)
    }

    /// The recorded path, relative to the run directory.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Locate the subject inside a run and compare its bytes. An absent file
    /// is reported as `NotFound`.
    pub fn verify(&self, root: &Path) -> io::Result<PathBuf> {
        if self.path.as_os_str().is_empty()
            || self
                .path
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err(invalid(
                "evidence subject path must stay in its run directory",
            ));
        }
        let root = root.canonicalize()?;
        let file = root.join(&self.path).canonicalize()?;
        if !file.starts_with(&root) || file_digest(&file)? != self.sha256 {
            return Err(invalid(format!(
                "evidence subject mismatch at {}",
                self.path.display()
            )));
        }
        Ok(file)
    }
}

/// The outcome of the author workflow on the staged bundle of one host.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AuthorWorkflow {
    /// SHA-256 of the bundle archive that the workflow ran on.
    pub bundle_sha256: String,
    /// The first step that failed. Absent when every step passed.
    pub failure: Option<String>,
}

/// The named subjects of a completed archive rehearsal, independent of approval.
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Receipt {
    /// Source commit from which the compiler was built.
    pub source_revision: String,
    /// Compiler version in the archived workspace.
    pub compiler_version: String,
    /// Git-tracked paths relative to the archived source.
    pub tracked_inputs: Vec<PathBuf>,
    /// External produced artifact and observation subjects.
    pub subjects: BTreeMap<String, Artifact>,
    /// The author workflow outcome for each host that has a staged bundle.
    /// A host without an entry holds the technical result.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub author_workflows: BTreeMap<String, AuthorWorkflow>,
    /// Failed local checks, independent of authority and program qualification.
    pub technical_holds: Vec<String>,
}

impl Receipt {
    /// Persist the staging receipt for later catalog review and assessment.
    pub fn write(&self, root: &Path) -> io::Result<()> {
        write_json(&root.join(RECEIPT), self)
    }

    fn subject(&self, name: &str) -> io::Result<&Artifact> {
        self.subjects
            .get(name)
            .ok_or_else(|| invalid(format!("missing run subject {name}")))
    }
}

struct Run {
    root: PathBuf,
    receipt: Receipt,
    receipt_sha256: String,
}

impl Run {
    fn open(path: &Path) -> io::Result<Self> {
        let receipt_path = path.join(RECEIPT);
        let at_receipt = |error| {
            invalid(format!(
                "retained receipt {}: {error}",
                receipt_path.display()
            ))
        };
        let root = path.canonicalize().map_err(at_receipt)?;
        let bytes = fs::read(root.join(RECEIPT)).map_err(at_receipt)?;
        let receipt: Receipt = serde_json::from_slice(&bytes).map_err(|error| {
            invalid(format!(
                "invalid retained receipt {}: {error}",
                receipt_path.display()
            ))
        })?;
        Ok(Self {
            root,
            receipt,
            receipt_sha256: sha256(&bytes),
        })
    }

    fn verify_subject(&self, name: &str, artifact: &Artifact) -> io::Result<PathBuf> {
        artifact.verify(&self.root).map_err(|error| {
            invalid(format!(
                "retained subject {name} at {}: {error}",
                artifact.path.display()
            ))
        })
    }

    fn technical_holds(&self) -> Vec<String> {
        let mut holds = self.receipt.technical_holds.clone();
        let verified = self
            .receipt
            .subjects
            .iter()
            .try_for_each(|(name, artifact)| self.verify_subject(name, artifact).map(|_| ()));
        if let Err(error) = verified.and_then(|()| self.verify_technical()) {
            holds.push(error.to_string());
        }
        if let Err(error) = self.verify_declaration_profile() {
            holds.push(error.to_string());
        }
        holds.extend(self.author_workflow_holds());
        holds
    }

    fn ir(&self) -> io::Result<Vec<u8>> {
        let subject = self.receipt.subject("ir")?;
        let file = self.verify_subject("ir", subject)?;
        let mut bytes = Vec::new();
        fs::File::open(file)?
            .take(crate::MAX_IR_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        if sha256(&bytes) != subject.sha256 {
            return Err(invalid("retained IR changed before admission"));
        }
        Ok(bytes)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Catalog {
    generation: String,
    initial_release: String,
    qualified: Vec<ReviewedRelease>,
    target: Option<ReviewedRelease>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReviewedRelease {
    id: String,
    source_revision: String,
    compiler_version: String,
    archive_sha256: String,
    receipt_sha256: String,
    review_record: String,
    program_sha256: Option<String>,
    publication_sha256: Option<String>,
    required_gates: Vec<GateRequirement>,
    required_matrix: Vec<MatrixObservation>,
}

fn valid_oid(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

impl ReviewedRelease {
    fn matches(&self, run: &Run) -> bool {
        self.source_revision == run.receipt.source_revision
            && self.compiler_version == run.receipt.compiler_version
            && self.receipt_sha256 == run.receipt_sha256
            && run
                .receipt
                .subject("compiler")
                .is_ok_and(|subject| self.archive_sha256 == subject.sha256)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GateKey {
    family: Family,
    target: String,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GateRequirement {
    key: GateKey,
    applicable: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum GateDisposition {
    Pass,
    NotApplicable,
    Pending,
    Conditional,
    Unknown,
    Breaking,
    Invalid,
    Stale,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GateObservation {
    key: GateKey,
    disposition: GateDisposition,
    review_record: String,
    evidence: Artifact,
    reason: String,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MatrixKey {
    row: String,
    direction: String,
    fixture: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MatrixObservation {
    key: MatrixKey,
    source_format: String,
    compiler: String,
    frontend: String,
    ir_contract: String,
    backend: String,
    profile: String,
    runtime: String,
    packager: String,
    package_version: String,
    artifact: Artifact,
    locks: Vec<PathBuf>,
    outcome: String,
    diagnostic: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProgramEvidence {
    generation: String,
    candidate_receipt: String,
    predecessor_receipt: Option<String>,
    gates: Vec<GateObservation>,
    matrix: Vec<MatrixObservation>,
    diff_inputs: Value,
}

/// A snapshot obtained from the canonical upstream by the trusted launcher.
pub struct Authority {
    commit: String,
    catalog: Catalog,
}

fn git_output(command: &mut Command) -> io::Result<Vec<u8>> {
    let output = command.output()?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(invalid(format!(
            "canonical catalog Git lookup failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

impl Authority {
    /// Resolve canonical authority before starting the archive or parity child.
    #[implements("FR-170-AC-1", "FR-170-AC-2", "FR-170-CON-1")]
    pub fn resolve() -> io::Result<Self> {
        let repository = tempfile::tempdir()?;
        let git = || {
            let mut command = Command::new("git");
            command
                .current_dir(repository.path())
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_COMMON_DIR")
                .env_remove("GIT_OBJECT_DIRECTORY")
                .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
                .env_remove("GIT_CONFIG_PARAMETERS")
                .env_remove("GIT_CONFIG_COUNT")
                .env_remove("GIT_SSL_NO_VERIFY")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_TERMINAL_PROMPT", "0")
                .args([
                    "-c",
                    "http.sslVerify=true",
                    "-c",
                    "protocol.file.allow=never",
                ]);
            command
        };
        git_output(git().args(["init", "--bare", "--quiet", "--template="]))?;
        git_output(git().args(["remote", "add", "canonical", REPOSITORY]))?;
        git_output(git().args([
            "fetch",
            "--quiet",
            "--no-tags",
            "--depth=1",
            "--filter=tree:0",
            "canonical",
            "refs/heads/main",
        ]))?;
        let commit = String::from_utf8(git_output(
            git().args(["rev-parse", "FETCH_HEAD^{commit}"]),
        )?)
        .map_err(|_| invalid("invalid upstream commit"))?;
        let commit = commit.trim();
        if !valid_oid(commit, 40) {
            return Err(invalid("invalid upstream commit"));
        }
        let tree = format!("{commit}:{CATALOG}");
        let bytes = git_output(git().args(["show", &tree]))?;
        Self::from_snapshot(commit, &bytes)
    }

    fn from_snapshot(commit: &str, bytes: &[u8]) -> io::Result<Self> {
        let catalog: Catalog = serde_json::from_slice(bytes)?;
        catalog.validate()?;
        Ok(Self {
            commit: commit.to_owned(),
            catalog,
        })
    }
}

impl Catalog {
    #[implements("FR-170-AC-2", "FR-170-CON-3")]
    fn validate(&self) -> io::Result<()> {
        let mut ids = BTreeSet::new();
        let mut archives = BTreeSet::new();
        let mut receipts = BTreeSet::new();
        let mut revisions = BTreeSet::new();
        if self.generation.trim().is_empty()
            || self.initial_release.trim().is_empty()
            || self
                .qualified
                .first()
                .or(self.target.as_ref())
                .is_some_and(|first| first.id != self.initial_release)
        {
            return Err(invalid(
                "invalid support catalog generation or initial release",
            ));
        }
        for release in self.qualified.iter().chain(&self.target) {
            if release.id.trim().is_empty()
                || release.review_record.trim().is_empty()
                || release.compiler_version.trim().is_empty()
                || !valid_oid(&release.source_revision, 40)
                || release.source_revision == EXCLUDED_REVISION
                || !valid_oid(&release.archive_sha256, 64)
                || !valid_oid(&release.receipt_sha256, 64)
                || !ids.insert(&release.id)
                || !archives.insert(&release.archive_sha256)
                || !receipts.insert(&release.receipt_sha256)
                || !revisions.insert(&release.source_revision)
            {
                return Err(invalid(format!(
                    "invalid support catalog release {}",
                    release.id
                )));
            }
            let gates = release
                .required_gates
                .iter()
                .map(|entry| &entry.key)
                .collect::<BTreeSet<_>>();
            let rows = release
                .required_matrix
                .iter()
                .map(|observation| &observation.key)
                .collect::<BTreeSet<_>>();
            if gates.len() != release.required_gates.len()
                || rows.len() != release.required_matrix.len()
                || !Family::ALL
                    .iter()
                    .all(|family| gates.iter().any(|key| key.family == *family))
                || rows.is_empty()
            {
                return Err(invalid(format!(
                    "incomplete or ambiguous catalog evidence for {}",
                    release.id
                )));
            }
        }
        Ok(())
    }

    #[implements("FR-170-AC-1", "FR-170-AC-3", "FR-170-AC-4", "FR-170-AC-5")]
    fn select(
        &self,
        run: &Run,
        historical: bool,
    ) -> io::Result<(&ReviewedRelease, Option<&ReviewedRelease>)> {
        if historical {
            let index = self
                .qualified
                .iter()
                .position(|release| release.matches(run))
                .ok_or_else(|| {
                    invalid("the retained run is not a historically qualified release")
                })?;
            let predecessor = index.checked_sub(1).map(|index| &self.qualified[index]);
            return Ok((&self.qualified[index], predecessor));
        }
        let target = self
            .target
            .as_ref()
            .ok_or_else(|| invalid("no reviewed qualification target"))?;
        if !target.matches(run) {
            return Err(invalid(
                "candidate does not match the current catalog target",
            ));
        }
        Ok((target, self.qualified.last()))
    }
}

/// Evidence arguments shared by compatibility and release assessment.
#[derive(Default)]
pub struct EvidenceOptions {
    /// Retained rehearsal for the immediate predecessor when there is one.
    pub predecessor_run: Option<PathBuf>,
    /// Reviewed program evidence file.
    pub program_evidence: Option<PathBuf>,
    /// Reviewed compiler publication evidence file.
    pub publication_review: Option<PathBuf>,
    /// Request a historical reproduction without credit for the current target.
    pub historical: bool,
}

impl EvidenceOptions {
    /// Consume an evidence flag and its value. Reject duplicated or unknown options.
    pub fn parse(
        &mut self,
        flag: OsString,
        args: &mut impl Iterator<Item = OsString>,
    ) -> io::Result<()> {
        let slot = match flag.to_str() {
            Some("--predecessor-run") => &mut self.predecessor_run,
            Some("--program-evidence") => &mut self.program_evidence,
            Some("--publication-review") => &mut self.publication_review,
            Some("--historical") if !self.historical => {
                self.historical = true;
                return Ok(());
            }
            _ => {
                return Err(invalid(format!(
                    "unknown or repeated evidence flag {}",
                    flag.to_string_lossy()
                )))
            }
        };
        if slot.is_some() {
            return Err(invalid(format!(
                "repeated evidence flag {}",
                flag.to_string_lossy()
            )));
        }
        *slot = Some(
            args.next()
                .ok_or_else(|| invalid("missing evidence path"))?
                .into(),
        );
        Ok(())
    }
}

/// The shared decision and evidence retained by the two commands.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Qualification {
    authority_commit: Option<String>,
    generation: Option<String>,
    candidate_revision: String,
    candidate: Option<String>,
    predecessor: Option<String>,
    historical: bool,
    technical_holds: Vec<String>,
    program_holds: Vec<String>,
    structural: &'static str,
    matrix: Vec<MatrixObservation>,
    gates: Vec<GateObservation>,
    #[serde(skip)]
    structural_report: Option<CompatibilityReport>,
    #[serde(skip)]
    publication_sha256: Option<String>,
}

impl Qualification {
    /// Whether the local technical observations passed.
    pub fn technical_passed(&self) -> bool {
        self.technical_holds.is_empty()
    }

    /// Whether the current program gate passed against catalog authority.
    pub fn program_passed(&self) -> bool {
        !self.historical && self.program_holds.is_empty()
    }

    /// Reasons why promotion remains held at the program boundary.
    pub fn program_holds(&self) -> &[String] {
        &self.program_holds
    }

    /// Source revision evaluated by this report.
    pub fn candidate_revision(&self) -> &str {
        &self.candidate_revision
    }

    /// Catalog's approved external publication-review subject, if present.
    pub fn publication_review_matches(&self, bytes: &[u8]) -> bool {
        self.publication_sha256
            .as_ref()
            .is_some_and(|expected| *expected == sha256(bytes))
    }

    /// Write the program decision, strict comparison if one exists, and historical evidence.
    pub fn write(&self, output: &Path) -> io::Result<()> {
        write_json(&output.join("qualification.json"), self)?;
        if let Some(report) = &self.structural_report {
            write_json(&output.join("strict-comparison.json"), report)?;
        }
        let diagnostics: Value = serde_json::from_str(HISTORY)?;
        write_json(
            &output.join("excluded-generation.json"),
            &json!({
                "role": "historical",
                "tag": "semantic-kernel-v0.3.1",
                "revision": EXCLUDED_REVISION,
                "irSha256": EXCLUDED_IR,
                "strictExit": 1,
                "strictReportProduced": false,
                "retainedAdmission": diagnostics
            }),
        )
    }
}

/// Write one local JSON evidence record.
pub fn write_json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    fs::write(path, bytes)
}

fn admitted(run: &Run, side: &str) -> io::Result<Value> {
    // Only the exact cataloged archive and IR may enter a strict comparison.
    let bytes = run
        .receipt
        .subject("compiler")
        .and_then(|subject| run.verify_subject("compiler", subject))
        .and_then(|_| run.ir())
        .map_err(|error| invalid(format!("{side}: {error}")))?;
    let ir =
        read_ir(&bytes, ImportedExports::Unknown).map_err(|error| invalid(error.to_string()))?;
    let findings = ir
        .diagnostics()
        .iter()
        .filter(|finding| finding.blocking)
        .map(|finding| {
            format!(
                "{side}: {} {}: {}",
                finding.code, finding.pointer, finding.message
            )
        })
        .collect::<Vec<_>>();
    if !findings.is_empty() {
        return Err(invalid(findings.join("\n")));
    }
    Ok(agent_ix_extraction_frontend::json_input::from_str(
        &to_document_string(ir.document()),
    )?)
}

fn approved_evidence(
    path: Option<&Path>,
    target: &ReviewedRelease,
    predecessor: Option<&ReviewedRelease>,
    generation: &str,
) -> io::Result<(ProgramEvidence, PathBuf)> {
    let path = path
        .ok_or_else(|| invalid("PLAT-293 program evidence is pending"))?
        .canonicalize()?;
    let bytes = fs::read(&path)?;
    if !target
        .program_sha256
        .as_ref()
        .is_some_and(|expected| *expected == sha256(&bytes))
    {
        return Err(invalid(
            "the reviewed PLAT-293 program evidence subject does not match",
        ));
    }
    let report: ProgramEvidence = serde_json::from_slice(&bytes)?;
    if report.generation != generation
        || report.candidate_receipt != target.receipt_sha256
        || report.predecessor_receipt.as_deref()
            != predecessor.map(|old| old.receipt_sha256.as_str())
    {
        return Err(invalid(
            "PLAT-293 evidence names a different release boundary",
        ));
    }
    let root = path
        .parent()
        .ok_or_else(|| invalid("program evidence has no directory"))?;
    Ok((report, root.to_owned()))
}

#[implements("FR-171-AC-3", "FR-171-AC-4", "FR-171-AC-5", "FR-171-AC-7")]
fn assess_evidence(
    candidate: &Run,
    target: &ReviewedRelease,
    evidence: &ProgramEvidence,
    root: &Path,
    missing: &[Family],
    holds: &mut Vec<String>,
) {
    let mut seen = BTreeMap::new();
    for finding in &evidence.gates {
        if seen.insert(&finding.key, finding).is_some() {
            holds.push(format!(
                "ambiguous dispositions for {:?}/{}",
                finding.key.family, finding.key.target
            ));
        }
    }
    for required in &target.required_gates {
        let key = &required.key;
        let expected = if required.applicable {
            GateDisposition::Pass
        } else {
            GateDisposition::NotApplicable
        };
        let record = seen.remove(key);
        let verified = record.map(|record| {
            if key.family == Family::ProfileAuthority {
                candidate.verify_profile_gate(&record.evidence, root)
            } else {
                record.evidence.verify(root).map(|_| ())
            }
        });
        let resolved = record.is_some_and(|record| {
            record.disposition == expected
                && !record.review_record.trim().is_empty()
                && !record.reason.trim().is_empty()
                && verified.as_ref().is_some_and(|result| result.is_ok())
        });
        if !resolved || (required.applicable && missing.contains(&key.family)) {
            holds.push(format!(
                "unresolved {:?}/{}: {}",
                key.family,
                key.target,
                verified.and_then(Result::err).map_or_else(
                    || record
                        .map_or("missing reviewed evidence", |record| &record.reason)
                        .to_owned(),
                    |error| error.to_string(),
                )
            ));
        }
    }
    for key in seen.keys() {
        holds.push(format!(
            "unexpected disposition for {:?}/{}",
            key.family, key.target
        ));
    }
    let mut matrix = BTreeMap::new();
    for row in &evidence.matrix {
        if matrix.insert(&row.key, row).is_some() {
            holds.push(format!(
                "duplicate matrix observation {} / {} / {}",
                row.key.row, row.key.direction, row.key.fixture
            ));
        }
    }
    for required in &target.required_matrix {
        let key = &required.key;
        if !matrix
            .remove(key)
            .is_some_and(|row| row == required && row.artifact.verify(root).is_ok())
        {
            holds.push(format!(
                "missing or mismatched matrix observation {} / {} / {}",
                key.row, key.direction, key.fixture
            ));
        }
    }
    for key in matrix.keys() {
        holds.push(format!(
            "unexpected matrix observation {} / {} / {}",
            key.row, key.direction, key.fixture
        ));
    }
}

/// Evaluate retained observations against the verified authority and exact evidence.
#[implements(
    "FR-170-CON-2",
    "FR-170-CON-4",
    "FR-171-AC-1",
    "FR-171-AC-2",
    "FR-171-AC-6"
)]
pub fn qualify(
    authority: &io::Result<Authority>,
    candidate_path: &Path,
    options: &EvidenceOptions,
) -> Qualification {
    let mut qualification = Qualification {
        authority_commit: authority
            .as_ref()
            .ok()
            .map(|authority| authority.commit.clone()),
        generation: authority
            .as_ref()
            .ok()
            .map(|authority| authority.catalog.generation.clone()),
        candidate_revision: String::new(),
        candidate: None,
        predecessor: None,
        historical: options.historical,
        technical_holds: Vec::new(),
        program_holds: Vec::new(),
        structural: "pending",
        matrix: Vec::new(),
        gates: Vec::new(),
        structural_report: None,
        publication_sha256: None,
    };
    let candidate = match Run::open(candidate_path) {
        Ok(candidate) => candidate,
        Err(error) => {
            qualification.technical_holds.push(error.to_string());
            qualification
                .program_holds
                .push("retained candidate subjects are unavailable or invalid".into());
            return qualification;
        }
    };
    qualification.candidate_revision = candidate.receipt.source_revision.clone();
    qualification.technical_holds = candidate.technical_holds();
    if let Err(error) = evaluate(authority, &candidate, options, &mut qualification) {
        qualification.program_holds.push(error.to_string());
    }
    if !qualification.technical_passed() {
        qualification
            .program_holds
            .push("local technical qualification is incomplete".into());
    }
    qualification
}

fn evaluate(
    authority: &io::Result<Authority>,
    candidate: &Run,
    options: &EvidenceOptions,
    qualification: &mut Qualification,
) -> io::Result<()> {
    let authority = authority
        .as_ref()
        .map_err(|error| invalid(format!("support authority is pending: {error}")))?;
    let (target, predecessor) = authority.catalog.select(candidate, options.historical)?;
    qualification.candidate = Some(target.id.clone());
    qualification.predecessor = predecessor.map(|prior| prior.id.clone());
    qualification.publication_sha256 = target.publication_sha256.clone();
    let program = approved_evidence(
        options.program_evidence.as_deref(),
        target,
        predecessor,
        &authority.catalog.generation,
    );
    qualification.structural = "refused";
    let new = admitted(candidate, "candidate")?;
    let mut missing = Vec::new();
    match (predecessor, &options.predecessor_run) {
        (None, None) => qualification.structural = "initial",
        (Some(predecessor), Some(path)) => {
            let previous = Run::open(path).inspect_err(|error| {
                qualification
                    .technical_holds
                    .push(format!("predecessor: {error}"));
            })?;
            if !predecessor.matches(&previous) {
                return Err(invalid(
                    "supplied predecessor is not the immediate catalog predecessor",
                ));
            }
            qualification.technical_holds.extend(
                previous
                    .technical_holds()
                    .into_iter()
                    .map(|hold| format!("predecessor: {hold}")),
            );
            let old = admitted(&previous, "predecessor")?;
            let empty = json!({"consumerEvidenceStatus":"unknown"});
            let input = program
                .as_ref()
                .map_or(&empty, |(report, _)| &report.diff_inputs);
            let (report, families) = compare_with_missing_families(&old, &new, input)
                .map_err(|error| invalid(error.to_string()))?;
            qualification.structural = if matches!(
                report.aggregate_disposition,
                Disposition::Patch | Disposition::Additive
            ) {
                "pass"
            } else {
                qualification.program_holds.push(format!(
                    "strict comparison holds: {:?}",
                    report.aggregate_disposition
                ));
                "hold"
            };
            missing = families;
            qualification.structural_report = Some(report);
        }
        _ => {
            return Err(invalid(
                "predecessor evidence does not match the cataloged boundary",
            ))
        }
    }
    let (program, root) = program?;
    assess_evidence(
        candidate,
        target,
        &program,
        &root,
        &missing,
        &mut qualification.program_holds,
    );
    qualification.gates = program.gates;
    qualification.matrix = program.matrix;
    if options.historical {
        qualification
            .program_holds
            .push("historical reproduction does not qualify the current target".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::qualification_fixtures::fixture;
    use super::*;
    use ix_trace_rs::trace;

    const ADMITTED_IR: &[u8] = include_bytes!("../../../packages/semantic-kernel/semantic-ir.json");

    fn release(run: &Run, id: &str) -> ReviewedRelease {
        ReviewedRelease {
            id: id.into(),
            source_revision: run.receipt.source_revision.clone(),
            compiler_version: run.receipt.compiler_version.clone(),
            archive_sha256: run.receipt.subject("compiler").unwrap().sha256.clone(),
            receipt_sha256: run.receipt_sha256.clone(),
            review_record: "fixture review".into(),
            program_sha256: None,
            publication_sha256: None,
            required_gates: Family::ALL
                .into_iter()
                .map(|family| GateRequirement {
                    key: GateKey {
                        family,
                        target: "fixture".into(),
                    },
                    applicable: family == Family::DeployedConsumers,
                })
                .collect(),
            required_matrix: vec![MatrixObservation {
                key: MatrixKey {
                    row: "rust".into(),
                    direction: "candidate".into(),
                    fixture: "acceptance".into(),
                },
                source_format: "TypeSpec".into(),
                compiler: run.receipt.compiler_version.clone(),
                frontend: "fixture".into(),
                ir_contract: "2.0.0".into(),
                backend: "rust".into(),
                profile: "fixture".into(),
                runtime: "fixture".into(),
                packager: "cargo".into(),
                package_version: "1.0.0".into(),
                artifact: run.receipt.subject("compiler").unwrap().clone(),
                locks: vec!["Cargo.lock".into()],
                outcome: "accept".into(),
                diagnostic: None,
            }],
        }
    }

    fn mock_authority(catalog: &Catalog) -> io::Result<Authority> {
        Authority::from_snapshot(&"a".repeat(40), &serde_json::to_vec(catalog)?)
    }

    fn evidence(target: &ReviewedRelease, prior: Option<&ReviewedRelease>) -> ProgramEvidence {
        ProgramEvidence {
            generation: "fixture".into(),
            candidate_receipt: target.receipt_sha256.clone(),
            predecessor_receipt: prior.map(|prior| prior.receipt_sha256.clone()),
            gates: target
                .required_gates
                .iter()
                .map(|gate| GateObservation {
                    key: gate.key.clone(),
                    disposition: if gate.applicable {
                        GateDisposition::Pass
                    } else {
                        GateDisposition::NotApplicable
                    },
                    review_record: "fixture finding".into(),
                    evidence: target.required_matrix[0].artifact.clone(),
                    reason: "fixture evidence".into(),
                })
                .collect(),
            matrix: target.required_matrix.clone(),
            diff_inputs: json!({}),
        }
    }

    #[test]
    #[trace("FR-171-AC-9", "TC-2489", "TC-2490")]
    fn initial_catalog_lists_only_active_consumers_and_excludes_mapping() -> io::Result<()> {
        let catalog = include_bytes!("../../../docs/semantic-data-system/support-catalog.json");
        let authority = Authority::from_snapshot(&"a".repeat(40), catalog)?;
        let initial = authority
            .catalog
            .qualified
            .first()
            .or(authority.catalog.target.as_ref())
            .expect("reviewed initial release");
        let consumers: BTreeMap<_, _> = initial
            .required_gates
            .iter()
            .filter(|gate| gate.key.family == Family::DeployedConsumers)
            .map(|gate| (gate.key.target.as_str(), gate.applicable))
            .collect();
        assert_eq!(
            consumers,
            BTreeMap::from([
                ("filament-contract-codegen", true),
                ("quire-rs", true),
                ("quoin", true),
                ("spec-objects-business", true),
            ])
        );
        let mapping: Vec<_> = initial
            .required_gates
            .iter()
            .filter(|gate| gate.key.family == Family::MappingLoss)
            .map(|gate| (gate.key.target.as_str(), gate.applicable))
            .collect();
        assert_eq!(
            mapping,
            [("declared initial release target inventory", false)]
        );
        Ok(())
    }

    #[test]
    #[trace(
        "FR-170-AC-1",
        "FR-170-AC-2",
        "FR-170-AC-3",
        "FR-170-AC-4",
        "FR-170-AC-5",
        "TC-2482",
        "TC-2483",
        "TC-2484",
        "TC-2485"
    )]
    fn catalog_distinguishes_initial_adjacent_and_historical_boundaries() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let first_path = scratch.path().join("first");
        let next_path = scratch.path().join("next");
        fixture(&first_path, 1, ADMITTED_IR)?;
        fixture(&next_path, 2, ADMITTED_IR)?;
        let first = Run::open(&first_path)?;
        let next = Run::open(&next_path)?;
        let mut catalog = Catalog {
            generation: "fixture".into(),
            initial_release: "first".into(),
            qualified: Vec::new(),
            target: None,
        };
        let empty = qualify(
            &mock_authority(&catalog),
            &first_path,
            &EvidenceOptions::default(),
        );
        assert!(empty.technical_passed());
        assert!(!empty.program_passed());
        catalog.target = Some(release(&first, "first"));
        assert!(mock_authority(&catalog)?
            .catalog
            .select(&first, false)?
            .1
            .is_none());
        assert!(mock_authority(&catalog)?
            .catalog
            .select(&next, false)
            .is_err());
        catalog.qualified.extend(catalog.target.take());
        catalog.target = Some(release(&next, "next"));
        let authority = mock_authority(&catalog)?;
        assert_eq!(
            authority.catalog.select(&next, false)?.1.unwrap().id,
            "first"
        );
        assert!(authority.catalog.select(&first, true)?.1.is_none());
        assert!(authority.catalog.select(&first, false).is_err());
        assert!(authority.catalog.select(&next, true).is_err());
        assert!(qualify(
            &Ok(authority),
            &next_path,
            &EvidenceOptions {
                predecessor_run: Some(next_path.clone()),
                ..EvidenceOptions::default()
            }
        )
        .program_holds()[0]
            .contains("immediate"));
        catalog.target = Some(release(&first, "dup"));
        assert!(mock_authority(&catalog).is_err());
        catalog.target = None;
        catalog.initial_release = "not-first".into();
        assert!(mock_authority(&catalog).is_err());
        Ok(())
    }

    #[test]
    #[trace(
        "FR-171-AC-1",
        "FR-171-AC-2",
        "FR-171-AC-3",
        "FR-171-AC-4",
        "FR-171-AC-5",
        "FR-171-AC-7",
        "TC-2487",
        "TC-2488",
        "TC-2489",
        "TC-2490",
        "TC-2492"
    )]
    fn program_hold_retains_structural_verdict_and_names_missing_evidence() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let root = scratch.path().join("candidate");
        let prior = scratch.path().join("prior");
        fixture(&prior, 1, ADMITTED_IR)?;
        fixture(&root, 2, ADMITTED_IR)?;
        let target = release(&Run::open(&root)?, "second");
        let before = release(&Run::open(&prior)?, "first");
        let mut report = evidence(&target, Some(&before));
        let mut catalog = Catalog {
            generation: "fixture".into(),
            initial_release: "first".into(),
            qualified: vec![before],
            target: Some(target),
        };
        let path = root.join("program.json");
        let options = EvidenceOptions {
            predecessor_run: Some(prior),
            program_evidence: Some(path.clone()),
            ..EvidenceOptions::default()
        };
        let assess =
            |catalog: &mut Catalog, report: &ProgramEvidence| -> io::Result<Qualification> {
                write_json(&path, report)?;
                catalog.target.as_mut().unwrap().program_sha256 = Some(file_digest(&path)?);
                Ok(qualify(&mock_authority(catalog), &root, &options))
            };
        let complete = assess(&mut catalog, &report)?;
        assert!(complete.program_passed());
        assert_eq!(
            complete.structural_report.unwrap().aggregate_disposition,
            Disposition::Patch
        );
        let missing = report.gates.remove(0);
        assert!(!assess(&mut catalog, &report)?.program_passed());
        report.gates.push(missing);
        let target_row = report.matrix.pop().unwrap();
        assert!(assess(&mut catalog, &report)?.program_holds[0].contains("matrix observation rust"));
        report.matrix.push(target_row);
        let consumer = report
            .gates
            .iter_mut()
            .find(|gate| gate.key.family == Family::DeployedConsumers)
            .unwrap();
        consumer.disposition = GateDisposition::Pending;
        consumer.reason = "deployment review pending".into();
        let held = assess(&mut catalog, &report)?;
        assert!(held.program_holds[0].contains("deployment review pending"));
        assert_eq!(
            held.structural_report.unwrap().aggregate_disposition,
            Disposition::Patch
        );
        let redo = GateObservation {
            key: report.gates[0].key.clone(),
            disposition: GateDisposition::Pass,
            review_record: "another review".into(),
            evidence: report.gates[0].evidence.clone(),
            reason: "conflict".into(),
        };
        report.gates.push(redo);
        assert!(assess(&mut catalog, &report)?.program_holds[0].contains("ambiguous"));
        report.predecessor_receipt = None;
        assert!(assess(&mut catalog, &report)?
            .program_holds
            .iter()
            .any(|hold| hold.contains("different release boundary")));
        Ok(())
    }

    #[test]
    #[trace("FR-171-AC-1", "FR-171-AC-6", "TC-2486", "TC-2491")]
    fn inadmissible_initial_candidate_has_diagnostics_and_no_strict_report() -> io::Result<()> {
        let scratch = tempfile::tempdir()?;
        let root = scratch.path().join("candidate");
        let mut document: Value = serde_json::from_slice(ADMITTED_IR)?;
        document["contractVersion"] = "1.1.0".into();
        fixture(&root, 1, &serde_json::to_vec(&document)?)?;
        let catalog = Catalog {
            generation: "fixture".into(),
            initial_release: "first".into(),
            qualified: Vec::new(),
            target: Some(release(&Run::open(&root)?, "first")),
        };
        let held = qualify(
            &mock_authority(&catalog),
            &root,
            &EvidenceOptions::default(),
        );
        assert!(held.program_holds[0].contains("SCHEMA_VIOLATION"));
        assert!(held.program_holds[0].contains("contractVersion"));
        held.write(scratch.path())?;
        assert!(!scratch.path().join("strict-comparison.json").exists());
        let history: Value =
            serde_json::from_slice(&fs::read(scratch.path().join("excluded-generation.json"))?)?;
        assert_eq!(history["strictExit"], 1);
        assert_eq!(
            history["retainedAdmission"]["diagnostics"]
                .as_array()
                .unwrap()
                .len(),
            7
        );
        Ok(())
    }
}
