//! The native compiler conformance adapter reads materialized inputs only.

use std::io::Write;
use std::path::Path;

use agent_ix_semantic_compiler::{compatibility, package_files::PackageFiles, MAX_IR_BYTES};
use agent_ix_semantic_ir::json::{parse, to_document_string, write_string, Json};
use agent_ix_semantic_ir::rules::RuleLimits;
use agent_ix_semantic_ir::{decide_with, ResultState};
use ix_trace_rs::implements;
use serde_json::{json, Value};

fn input_file(files: &PackageFiles, path: &str) -> Result<Json, String> {
    let text = files
        .read_text(Path::new(path))
        .map_err(|error| format!("{error:?}"))?;
    parse(&text).map_err(|error| error.to_string())
}

/// Answers the materialized corpus under the alias-depth bound its index declares.
#[implements("FR-140-AC-9")]
pub(crate) fn run(directory: &Path, output: &mut impl Write) -> Result<u8, (u8, String)> {
    let files =
        PackageFiles::new(directory, MAX_IR_BYTES).map_err(|error| (1, format!("{error:?}")))?;
    let index = input_file(&files, "index.json").map_err(|error| (1, error))?;
    let limits = RuleLimits {
        alias_depth: index
            .get("depthLimit")
            .and_then(Json::as_i64)
            .and_then(|limit| usize::try_from(limit).ok()),
    };
    run_with(directory, output, |id, case, out| {
        answer(id, case, limits, out)
    })
}

pub(crate) fn run_typescript(
    directory: &Path,
    output: &mut impl Write,
) -> Result<u8, (u8, String)> {
    run_with(
        directory,
        output,
        agent_ix_semantic_compiler::typescript::conformance_answer,
    )
}

fn run_with(
    directory: &Path,
    output: &mut impl Write,
    answer: impl Fn(&str, &Json, &mut String) -> Result<(), String>,
) -> Result<u8, (u8, String)> {
    let files =
        PackageFiles::new(directory, MAX_IR_BYTES).map_err(|error| (1, format!("{error:?}")))?;
    let index = input_file(&files, "index.json").map_err(|error| (1, error))?;
    let cases = index
        .get("cases")
        .and_then(Json::as_array)
        .ok_or((1, "missing materialized cases".to_owned()))?;
    let mut payload = String::from("[");
    for (position, row) in cases.iter().enumerate() {
        let id = row
            .get("caseId")
            .and_then(Json::as_str)
            .ok_or((1, "case lacks an ID".to_owned()))?;
        let path = row
            .get("path")
            .and_then(Json::as_str)
            .ok_or((1, format!("{id}: case lacks a path")))?;
        let case = input_file(&files, path).map_err(|error| (1, format!("{id}: {error}")))?;
        if case.get("caseId").and_then(Json::as_str) != Some(id) {
            return Err((
                1,
                format!("{path}: materialized case ID differs from the index"),
            ));
        }
        if position > 0 {
            payload.push(',');
        }
        answer(id, &case, &mut payload).map_err(|error| (1, format!("{id}: {error}")))?;
    }
    payload.push_str("]\n");
    output
        .write_all(payload.as_bytes())
        .map_err(|error| (1, error.to_string()))?;
    Ok(0)
}

/// Admits the case's whole input bundle through the strict bundle reader and
/// classifies it against `before` with the compiler's own FR-051 diff.
#[implements("FR-140-AC-8")]
fn answer(id: &str, case: &Json, limits: RuleLimits, out: &mut String) -> Result<(), String> {
    let input = case
        .get("input")
        .ok_or("materialized input bundle is missing")?;
    let verdict = decide_with(input, limits);
    out.push_str("{\"adapter\":\"compiler-frontend\",\"adapterVersion\":\"1.0.0\",\"caseId\":");
    write_string(out, id);
    out.push_str(",\"support\":\"supported\",\"resultState\":");
    write_string(out, verdict.result_state.as_str());
    out.push_str(",\"diagnostics\":[");
    for (index, finding) in verdict.diagnostics.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        finding.write_json(out);
    }
    out.push_str("],\"normalized\":");
    // FR-059 expects comparison bytes even when the bundle was refused.
    write_string(out, &verdict.normalized);
    if let Some(before) = case.get("before") {
        out.push_str(",\"classification\":");
        let before_verdict = decide_with(before, limits);
        if verdict.result_state == ResultState::Invalid
            || before_verdict.result_state == ResultState::Invalid
        {
            write_string(out, "invalid");
        } else {
            let policy = input.get("consumerPolicy").map(serde_value).transpose()?;
            let evidence = json!({"consumerPolicies":policy.into_iter().collect::<Vec<_>>()});
            let before_ir = before.get("ir").ok_or("the before bundle carries no ir")?;
            let after_ir = input.get("ir").ok_or("the input bundle carries no ir")?;
            let report =
                compatibility::diff(&serde_value(before_ir)?, &serde_value(after_ir)?, &evidence)
                    .map_err(|error| error.to_string())?;
            let classification = serde_json::to_value(report.aggregate_disposition)
                .map_err(|error| error.to_string())?;
            write_string(
                out,
                classification
                    .as_str()
                    .ok_or("invalid disposition serialization")?,
            );
        }
    }
    out.push('}');
    Ok(())
}

fn serde_value(value: &Json) -> Result<Value, String> {
    serde_json::from_str(&to_document_string(value)).map_err(|error| error.to_string())
}
