//! The native compiler conformance adapter reads materialized inputs only.

use std::io::Write;
use std::path::Path;

use agent_ix_semantic_compiler::{
    compatibility, package_files::PackageFiles, read_ir, ImportedExports, MAX_IR_BYTES,
};
use agent_ix_semantic_ir::json::{parse, to_document_string, write_string, Json};
use agent_ix_semantic_ir::normalize;
use serde_json::{json, Value};

static NULL: Json = Json::Null;

fn input_file(files: &PackageFiles, path: &str) -> Result<Json, String> {
    let text = files
        .read_text(Path::new(path))
        .map_err(|error| format!("{error:?}"))?;
    parse(&text).map_err(|error| error.to_string())
}

pub(crate) fn run(directory: &Path, output: &mut impl Write) -> Result<u8, (u8, String)> {
    run_with(directory, output, answer)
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
    answer: fn(&str, &Json, &mut String) -> Result<(), String>,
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

fn answer(id: &str, case: &Json, out: &mut String) -> Result<(), String> {
    let input = case
        .get("input")
        .ok_or("materialized input bundle is missing")?;
    let document = input.get("ir").unwrap_or(&NULL);
    let admitted = read_ir(
        to_document_string(document).as_bytes(),
        ImportedExports::Unknown,
    )
    .map_err(|error| error.to_string())?;
    let blocked = admitted
        .diagnostics()
        .iter()
        .any(|finding| finding.blocking);
    out.push_str("{\"adapter\":\"compiler-frontend\",\"adapterVersion\":\"1.0.0\",\"caseId\":");
    write_string(out, id);
    out.push_str(",\"support\":\"supported\",\"resultState\":");
    write_string(out, if blocked { "invalid" } else { "success" });
    out.push_str(",\"diagnostics\":[");
    for (index, finding) in admitted.diagnostics().iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        finding.write_json(out);
    }
    out.push_str("],\"normalized\":");
    // FR-059 expects comparison bytes even when the compiler refused the document.
    write_string(out, &normalize::normalized(input));
    if let Some(before) = case.get("before").and_then(|before| before.get("ir")) {
        out.push_str(",\"classification\":");
        let before = read_ir(
            to_document_string(before).as_bytes(),
            ImportedExports::Unknown,
        )
        .map_err(|error| error.to_string())?;
        if blocked || before.diagnostics().iter().any(|finding| finding.blocking) {
            write_string(out, "invalid");
        } else {
            let policy = input.get("consumerPolicy").map(serde_value).transpose()?;
            let evidence = json!({"consumerPolicies":policy.into_iter().collect::<Vec<_>>()});
            let report = compatibility::diff(
                &serde_value(before.document())?,
                &serde_value(document)?,
                &evidence,
            )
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
