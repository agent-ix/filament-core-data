// SPDX-License-Identifier: AGPL-3.0-or-later
//! Bind the analytical request to authoritative source contracts and raw bytes.

use super::{digest, hex, invalid, relative, unsupported, Error, ErrorCode, Result};
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The reviewed Quoin stored wire contract revision.
pub const QUOIN_CONTRACT: &str = "82cb52b6ca83e7d1feab8db4b68acf1c4471b321";
const CONTROL_CONTRACT: &str = "qa-fixed-decimal-v1";
const VALIDATOR_VERSION: &str = "0.25.0";

/// Published Quoin executable implementing the registered historical wire contract.
pub struct Validator {
    executable: PathBuf,
    pub(super) digest: String,
}

impl Validator {
    /// Bind a local published Quoin binary to the admitted contract version.
    pub fn open(executable: &Path, expected_digest: &str) -> Result<Self> {
        let executable = executable.canonicalize()?;
        let digest = digest(&fs::read(&executable)?);
        if digest != expected_digest {
            return Err(invalid(
                "Quoin executable digest differs from the trusted release pin",
            ));
        }
        let output = Command::new(&executable).arg("--version").output()?;
        if !output.status.success()
            || String::from_utf8_lossy(&output.stdout).trim() != VALIDATOR_VERSION
        {
            return Err(unsupported(
                "historical QA source admission requires Quoin 0.25.0",
            ));
        }
        Ok(Self { executable, digest })
    }

    pub(super) fn version(&self) -> &'static str {
        VALIDATOR_VERSION
    }

    #[implements("FR-165-AC-1", "FR-165-AC-2")]
    fn admit(&self, kind: SourceKind, raw: &[u8], record: &Map<String, Value>) -> Result<()> {
        let store = tempfile::tempdir()?;
        let mut command = Command::new(&self.executable);
        let mut sentinel = None;
        match kind {
            SourceKind::Measurement => {
                let metric = record
                    .get("observations")
                    .and_then(Value::as_array)
                    .and_then(|rows| rows.first())
                    .and_then(|row| row["metric"].as_str())
                    .ok_or_else(|| invalid("source has no first observation metric"))?;
                let directory = store.path().join("spec/evidence/measurements");
                fs::create_dir_all(&directory)?;
                fs::write(directory.join("collection.json"), raw)?;
                command
                    .args(["report", "--format", "json"])
                    .arg(format!("--series={metric}"));
            }
            SourceKind::Run | SourceKind::Finding => {
                let family = if kind == SourceKind::Run {
                    "runs"
                } else {
                    "scans"
                };
                let suite = text(record, "suite")?;
                let path = Path::new(suite);
                if !relative(path) || path.components().count() != 1 {
                    return Err(invalid("suite must be one relative path component"));
                }
                let commit = text(record, "commit")?;
                let short = commit
                    .get(..12)
                    .ok_or_else(|| invalid("invalid full commit"))?;
                let directory = store.path().join("spec/evidence").join(family).join(suite);
                fs::create_dir_all(&directory)?;
                fs::write(directory.join(format!("{short}.json")), raw)?;
                let probe = if short == "000000000000" {
                    "ffffffffffff"
                } else {
                    "000000000000"
                };
                let probe = directory.join(format!("{probe}.json"));
                fs::write(&probe, b"{}")?;
                sentinel = Some(probe);
                command.args(["evidence", "gc", "--dry-run", "--json"]);
            }
            SourceKind::DecimalControl => return Ok(()),
        }
        let response = command
            .arg("--repo")
            .arg(store.path())
            .arg("--no-project-config")
            .arg("--config-root")
            .arg(store.path().join("config"))
            .output()?;
        if !response.status.success() {
            return Err(invalid(format!(
                "Quoin source admission: {}",
                String::from_utf8_lossy(&response.stderr).trim()
            )));
        }
        let answer: Value = serde_json::from_slice(&response.stdout)?;
        match kind {
            SourceKind::Measurement => {
                let points = answer
                    .as_array()
                    .ok_or_else(|| invalid("Quoin returned no measurement series"))?;
                if points.is_empty()
                    || points.iter().any(|point| {
                        [
                            "timestamp",
                            "sourceRevision",
                            "toolIdentity",
                            "toolVersion",
                            "configDigest",
                        ]
                        .iter()
                        .any(|key| point.get(key) != record.get(*key))
                    })
                {
                    return Err(invalid("Quoin did not confirm the staged measurement"));
                }
            }
            SourceKind::Run | SourceKind::Finding => {
                let files = answer["deleted"].as_array();
                if answer["dryRun"] != true
                    || !files.is_some_and(|paths| {
                        paths.len() == 1
                            && paths.first().and_then(Value::as_str).map(Path::new)
                                == sentinel.as_deref()
                    })
                {
                    return Err(invalid(
                        "Quoin did not retain the staged run or finding as readable",
                    ));
                }
            }
            SourceKind::DecimalControl => {}
        }
        Ok(())
    }
}

/// An admitted upstream export, plus the local exact-decimal control.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// Quoin MeasurementCollection.
    Measurement,
    /// Quoin RunRecord.
    Run,
    /// Quoin FindingRecord.
    Finding,
    /// Local profile control, never producer evidence.
    DecimalControl,
}

impl SourceKind {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Measurement => "measurement",
            Self::Run => "run",
            Self::Finding => "finding",
            Self::DecimalControl => "decimal_control",
        }
    }

    pub(super) fn export(self) -> &'static str {
        match self {
            Self::Measurement => "agent-ix/quoin/MeasurementCollection",
            Self::Run => "agent-ix/quoin/RunRecord",
            Self::Finding => "agent-ix/quoin/FindingRecord",
            Self::DecimalControl => "agent-ix/filament-core-data/QaFixedDecimalControl",
        }
    }

    pub(super) fn contract(self) -> &'static str {
        match self {
            Self::DecimalControl => CONTROL_CONTRACT,
            _ => QUOIN_CONTRACT,
        }
    }
}

/// The qualified preservation level.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    /// Preserve all selected source values.
    Full,
    /// Omit only MeasurementCollection.rawEvidence and record the omission.
    MeasurementReport,
}

/// A file in one immutable source checkout.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Input {
    /// Relative source path.
    pub path: PathBuf,
    /// Raw source bytes, with the sha256 prefix.
    pub digest: String,
    /// Selected source export.
    pub kind: SourceKind,
    /// Independent target schema revision.
    pub schema_revision: u8,
    /// Independent partition specification revision.
    pub partition_spec: u8,
    /// Optional source URI admitted by target schema revision 2.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_uri: Option<String>,
}

/// Immutable qualification parameters.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Request {
    /// Named QA workload.
    pub workload: String,
    /// Repository identity for the source checkout.
    pub repository: String,
    /// Exact checkout revision for the raw input bytes.
    pub revision: String,
    /// Revision of the registered upstream wire contract.
    pub contract_revision: String,
    /// Caller-supplied RFC 3339 materialization time.
    pub materialized_at: String,
    /// Approved profile.
    pub profile: Profile,
    /// The exact governed source inputs.
    pub inputs: Vec<Input>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Lineage {
    repository: String,
    revision: String,
    pub(super) relative_path: PathBuf,
    pub(super) source_digest: String,
    source_export: String,
    contract_revision: String,
    pub(super) record_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_uri: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Row {
    pub(super) provenance: Lineage,
    pub(super) record: Value,
}

impl Row {
    pub(super) fn key(&self, kind: SourceKind) -> (&str, SourceKind, &str) {
        (
            &self.provenance.repository,
            kind,
            &self.provenance.record_id,
        )
    }
}

impl Request {
    pub(super) fn check(&self) -> Result<()> {
        if self.workload.trim().is_empty()
            || self.repository.trim().is_empty()
            || !hex(&self.revision, 40)
            || self.inputs.is_empty()
            || chrono::DateTime::parse_from_rfc3339(&self.materialized_at).is_err()
        {
            return Err(invalid(
                "workload, repository, full revision, timestamp and inputs are required",
            ));
        }
        let mut paths = BTreeSet::new();
        for input in &self.inputs {
            if !relative(&input.path) || !paths.insert(&input.path) {
                return Err(invalid("invalid or duplicate input path"));
            }
            if self.contract_revision != input.kind.contract()
                || !matches!(input.schema_revision, 1 | 2)
                || !matches!(input.partition_spec, 1 | 2)
                || self.profile == Profile::MeasurementReport
                    && input.kind != SourceKind::Measurement
            {
                return Err(unsupported(
                    "source contract, export, profile or target revision",
                ));
            }
            if input
                .source_uri
                .as_ref()
                .is_some_and(|uri| input.schema_revision == 1 || uri.trim().is_empty())
            {
                return Err(invalid(
                    "source URI requires target schema revision 2 and a value",
                ));
            }
        }
        Ok(())
    }
}

pub(super) fn path_in(root: &Path, path: &Path) -> Result<PathBuf> {
    if !relative(path) {
        return Err(invalid("path must be relative"));
    }
    let path = root.join(path).canonicalize()?;
    if !path.starts_with(root) || !path.is_file() {
        return Err(invalid("file escapes its root or is not a regular file"));
    }
    Ok(path)
}

#[implements("FR-165-AC-1", "FR-165-AC-2", "FR-167-AC-1")]
pub(super) fn read_input(
    request: &Request,
    root: &Path,
    input: &Input,
    validator: Option<&Validator>,
) -> Result<Row> {
    let source = path_in(root, &input.path)?;
    if fs::metadata(&source)?.len() > crate::MAX_IR_BYTES as u64 {
        return Err(invalid("source file exceeds the qualification size limit"));
    }
    let raw = fs::read(source)?;
    if digest(&raw) != input.digest {
        return Err(invalid(format!(
            "source digest differs for {}",
            input.path.display()
        )));
    }
    let text_input = std::str::from_utf8(&raw).map_err(|error| invalid(error.to_string()))?;
    agent_ix_semantic_ir::json::parse_rejecting_duplicates(text_input)
        .map_err(|error| invalid(error.to_string()))?;
    let record: Value = serde_json::from_slice(&raw)?;
    let object = record
        .as_object()
        .ok_or_else(|| invalid("source must be an object"))?;
    let wire_revision = object.get("schemaVersion").and_then(Value::as_u64);
    let record_id = match input.kind {
        SourceKind::Measurement => {
            if !matches!(wire_revision, Some(1 | 2)) {
                return Err(unsupported("MeasurementCollection wire revision"));
            }
            text(object, "collectionId")?.to_owned()
        }
        SourceKind::Run | SourceKind::Finding => {
            if wire_revision != Some(1) {
                return Err(unsupported("Quoin run/finding wire revision"));
            }
            let commit = text(object, "commit")?;
            if !hex(commit, 40) {
                return Err(invalid("run or finding commit must be a full revision"));
            }
            format!("{}/{commit}", text(object, "suite")?)
        }
        SourceKind::DecimalControl => {
            if wire_revision != Some(1) {
                return Err(unsupported("decimal control revision"));
            }
            text(object, "id")?.to_owned()
        }
    };
    if input.kind != SourceKind::DecimalControl {
        validator
            .ok_or_else(|| Error {
                code: ErrorCode::Unavailable,
                message: "provide the published Quoin 0.25.0 executable for source admission"
                    .to_owned(),
            })?
            .admit(input.kind, &raw, object)?;
    }
    Ok(Row {
        provenance: Lineage {
            repository: request.repository.clone(),
            revision: request.revision.clone(),
            relative_path: input.path.clone(),
            source_digest: input.digest.clone(),
            source_export: input.kind.export().to_owned(),
            contract_revision: request.contract_revision.clone(),
            record_id,
            source_uri: input.source_uri.clone(),
        },
        record,
    })
}

fn text<'a>(object: &'a Map<String, Value>, key: &str) -> Result<&'a str> {
    object
        .get(key)
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty())
        .ok_or_else(|| invalid(format!("{key} requires a non-empty string")))
}

/// Inventory the committed measurement-file directory for a qualification request.
pub fn inventory(root: &Path) -> Result<Vec<Input>> {
    let root = root.canonicalize()?;
    let dir = Path::new("spec/evidence/measurements");
    let mut files = Vec::new();
    for item in fs::read_dir(root.join(dir))? {
        let item = item?;
        if item.path().extension().is_some_and(|ext| ext == "json") && item.file_type()?.is_file() {
            let path = dir.join(item.file_name());
            let bytes = fs::read(path_in(&root, &path)?)?;
            files.push(Input {
                digest: digest(&bytes),
                path,
                kind: SourceKind::Measurement,
                schema_revision: 2,
                partition_spec: 1,
                source_uri: None,
            });
        }
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}
