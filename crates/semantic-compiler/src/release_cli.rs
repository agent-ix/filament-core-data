use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use agent_ix_semantic_compiler::release_support::{qualify, Authority, EvidenceOptions};
use ix_trace_rs::implements;
use serde::Deserialize;

use crate::value;

pub(crate) struct CompatibilityArgs {
    candidate_run: PathBuf,
    output: PathBuf,
    evidence: EvidenceOptions,
}

pub(crate) fn parse_args(
    mut args: impl Iterator<Item = OsString>,
) -> Result<CompatibilityArgs, String> {
    let mut candidate_run = None;
    let mut output = None;
    let mut evidence = EvidenceOptions::default();
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--candidate-run") if candidate_run.is_none() => {
                candidate_run = Some(value(&mut args, "--candidate-run")?.into());
            }
            Some("--out-dir") if output.is_none() => {
                output = Some(value(&mut args, "--out-dir")?.into());
            }
            _ => evidence
                .parse(flag, &mut args)
                .map_err(|error| error.to_string())?,
        }
    }
    Ok(CompatibilityArgs {
        candidate_run: candidate_run.ok_or("--candidate-run is required")?,
        output: output.ok_or("--out-dir is required")?,
        evidence,
    })
}

#[implements("FR-007-AC-4", "FR-170-AC-1", "FR-171-AC-2", "FR-171-AC-3")]
pub(crate) fn run(options: CompatibilityArgs) -> Result<u8, (u8, String)> {
    let fail = |error: std::io::Error| (1, error.to_string());
    fs::create_dir(&options.output).map_err(fail)?;
    let candidate_run = options.candidate_run.canonicalize().map_err(fail)?;
    let authority = Authority::resolve();
    let qualification = qualify(&authority, &candidate_run, &options.evidence).map_err(fail)?;
    qualification.write(&options.output).map_err(fail)?;
    println!("{}", options.output.join("qualification.json").display());
    Ok(u8::from(
        !qualification.program_passed() || !qualification.technical_passed(),
    ))
}

const OWNER_DECISION: &str = "separate owner decision";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PublicationRecord {
    #[serde(rename = "$comment")]
    _comment: Vec<String>,
    blocking_issue: String,
    historical_gate: HistoricalGate,
    packages: Vec<PackagePublication>,
    #[serde(rename = "recordedCommands")]
    _recorded_commands: Vec<serde_json::Value>,
    publication_commands_run: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoricalGate {
    reference: String,
    state: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PackagePublication {
    package: String,
    #[serde(rename = "artifact")]
    _artifact: String,
    #[serde(rename = "manifest")]
    _manifest: String,
    #[serde(rename = "nonPublishableMarker")]
    _non_publishable_marker: String,
    step: String,
    blocked_by: String,
}

#[implements("FR-090-AC-19")]
fn validate_publication_record(record: PublicationRecord) -> Result<(), String> {
    if record.blocking_issue != OWNER_DECISION
        || record.historical_gate.reference != "agent-ix/quoin#290"
        || record.historical_gate.state != "canceled"
        || !record.publication_commands_run.is_empty()
    {
        return Err(
            "publication requires a separate owner decision and the prior gate is historical"
                .into(),
        );
    }
    let mut targets = BTreeSet::from(["rust", "typescript", "python", "json-schema"]);
    for package in &record.packages {
        if !targets.remove(package.package.as_str())
            || package.step != "blocked"
            || package.blocked_by != OWNER_DECISION
        {
            return Err(format!("invalid publication step for {}", package.package));
        }
    }
    if !targets.is_empty() {
        return Err(format!("missing blocked publication steps for {targets:?}"));
    }
    Ok(())
}

pub(crate) fn check_publication_record(path: PathBuf) -> Result<u8, (u8, String)> {
    let raw = fs::read(path).map_err(|error| (1, error.to_string()))?;
    let record = serde_json::from_slice(&raw).map_err(|error| (1, error.to_string()))?;
    validate_publication_record(record).map_err(|message| (1, message))?;
    println!("Kernel package publication is blocked pending a separate owner decision");
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-090-AC-19", "TC-2497")]
    fn refuses_changed_publication_status_and_historical_authority() {
        let valid: serde_json::Value = serde_json::from_str(include_str!(
            "../../../packages/semantic-kernel/parity/publication-gate.json"
        ))
        .unwrap();
        let check = |value| {
            serde_json::from_value(value)
                .map_err(|error| error.to_string())
                .and_then(validate_publication_record)
        };
        check(valid.clone()).unwrap();
        for index in 0..4 {
            let mut missing = valid.clone();
            missing["packages"].as_array_mut().unwrap().remove(index);
            assert!(check(missing).is_err());
            for forbidden in ["complete", "skipped", "not-applicable", "out-of-scope"] {
                let mut changed = valid.clone();
                changed["packages"][index]["step"] = forbidden.into();
                assert!(check(changed).is_err());
            }
        }
        let mut changed = valid.clone();
        changed["historicalGate"]["state"] = "approved".into();
        assert!(check(changed).is_err());
    }
}
