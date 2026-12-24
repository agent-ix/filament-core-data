use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use agent_ix_extraction_frontend::write::write_atomic;
use agent_ix_semantic_compiler::compatibility::{
    diff, ConsumerEvidence, DiffError, Disposition, TargetResult,
};
use agent_ix_semantic_compiler::{read_ir, ImportedExports};
use agent_ix_semantic_ir::json::to_document_string;
use ix_trace_rs::implements;
use serde::Serialize;
use serde_json::{json, Value};

use crate::{read_file, read_json_flag, value};

pub(crate) struct DiffArgs {
    old: PathBuf,
    new: PathBuf,
    output: PathBuf,
    consumer_policies: Vec<PathBuf>,
    evidence: ConsumerEvidence,
    target_results: Vec<TargetResult>,
    require_compatible: bool,
}

#[implements("FR-052-AC-10", "FR-007-AC-4")]
pub(crate) fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<DiffArgs, String> {
    let mut old = None;
    let mut new = None;
    let mut output = None;
    let mut consumer_policies = Vec::new();
    let mut evidence = ConsumerEvidence::default();
    let mut target_results = Vec::new();
    let mut require_compatible = false;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--old") => old = Some(value(&mut args, "--old")?.into()),
            Some("--new") => new = Some(value(&mut args, "--new")?.into()),
            Some("--out") => output = Some(value(&mut args, "--out")?.into()),
            Some("--require-compatible") => require_compatible = true,
            Some("--consumer-policy") => {
                consumer_policies.push(value(&mut args, "--consumer-policy")?.into())
            }
            Some("--consumer-evidence") => {
                let status = value(&mut args, "--consumer-evidence")?;
                evidence =
                    serde_json::from_value(Value::String(status.to_string_lossy().into_owned()))
                        .map_err(|_| {
                            "--consumer-evidence must be current, stale, or unknown".to_owned()
                        })?;
            }
            Some("--target-result") => {
                let requested = value(&mut args, "--target-result")?;
                let requested = requested.to_string_lossy();
                let (target, disposition) = requested
                    .split_once('=')
                    .filter(|(target, _)| !target.is_empty())
                    .ok_or("--target-result takes <target>=<disposition>")?;
                let disposition = serde_json::from_value(Value::String(disposition.to_owned()))
                    .map_err(|_| format!("unknown --target-result disposition {disposition}"))?;
                target_results.push(TargetResult {
                    target: target.to_owned(),
                    disposition,
                });
            }
            _ => return Err(format!("unknown flag: {}", flag.to_string_lossy())),
        }
    }
    Ok(DiffArgs {
        old: old.ok_or("--old is required")?,
        new: new.ok_or("--new is required")?,
        output: output.ok_or("--out is required")?,
        consumer_policies,
        evidence,
        target_results,
        require_compatible,
    })
}

#[implements("FR-052-AC-10", "FR-007-AC-4")]
pub(crate) fn run(arguments: DiffArgs) -> Result<u8, (u8, String)> {
    let read_input = if arguments.require_compatible {
        match fs::symlink_metadata(&arguments.output) {
            Ok(_) => {
                return Err((
                    2,
                    format!(
                        "--out {} already exists; strict diff requires a fresh report path",
                        arguments.output.display()
                    ),
                ));
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err((2, format!("--out {}: {error}", arguments.output.display())))
            }
        }
        read_admitted_ir
    } else {
        read_json_flag
    };
    let old = read_input(&arguments.old, "--old")?;
    let new = read_input(&arguments.new, "--new")?;
    let policies = arguments
        .consumer_policies
        .iter()
        .map(|path| read_json_flag(path, "--consumer-policy"))
        .collect::<Result<Vec<_>, _>>()?;
    let targets = if arguments.target_results.is_empty() {
        json!({})
    } else {
        json!({"*": arguments.target_results})
    };
    let evidence = json!({"consumerPolicies": policies, "consumerEvidenceStatus": arguments.evidence,
        "targetResults": targets});
    let report = diff(&old, &new, &evidence).map_err(|error| {
        let message = match error {
            DiffError::UnsupportedContract { .. } => {
                format!("agent-ix.compiler.UNKNOWN_CONTRACT_VERSION {error}")
            }
            DiffError::Invalid(_) => error.to_string(),
        };
        (1, message)
    })?;
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    report
        .serialize(&mut serde_json::Serializer::with_formatter(
            &mut bytes, formatter,
        ))
        .map_err(|error| (1, error.to_string()))?;
    bytes.push(b'\n');
    let parent = arguments
        .output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|error| (1, format!("{}: {error}", parent.display())))?;
    if arguments.require_compatible {
        write_new_report(&arguments.output, parent, &bytes)
    } else {
        write_atomic(&arguments.output, &bytes)
    }
    .map_err(|error| (1, format!("{}: {error}", arguments.output.display())))?;
    let hold = match report.aggregate_disposition {
        Disposition::Patch | Disposition::Additive => false,
        Disposition::Conditional | Disposition::Unknown => arguments.require_compatible,
        Disposition::Breaking | Disposition::Invalid => true,
    };
    Ok(u8::from(hold))
}

#[implements("FR-007-AC-4")]
fn read_admitted_ir(path: &Path, label: &str) -> Result<Value, (u8, String)> {
    let path_label = format!("{label} {}", path.display());
    let bytes = read_file(path).map_err(|error| (2, format!("{path_label}: {error}")))?;
    let document = read_ir(&bytes, ImportedExports::Unknown)
        .map_err(|error| (2, format!("{path_label}: {error}")))?;
    let diagnostics: Vec<_> = document
        .diagnostics()
        .iter()
        .filter(|finding| finding.blocking)
        .map(|finding| {
            format!(
                "{path_label}: {} {}: {}",
                finding.code, finding.pointer, finding.message
            )
        })
        .collect();
    if !diagnostics.is_empty() {
        return Err((1, diagnostics.join("\n")));
    }
    agent_ix_extraction_frontend::json_input::from_str(&to_document_string(document.document()))
        .map_err(|error| (2, format!("{path_label}: {error}")))
}

fn write_new_report(path: &Path, parent: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(bytes)?;
    temporary.flush()?;
    temporary
        .persist_noclobber(path)
        .map_err(|error| error.error)?;
    Ok(())
}
