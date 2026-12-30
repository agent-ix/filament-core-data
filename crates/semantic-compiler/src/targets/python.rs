//! The Python targets: the schema bundle handed to the qualified producer and
//! the passes over the package it returns.

use std::collections::BTreeMap;

use agent_ix_semantic_ir::{
    diag::{is_relative_wire_path, Located},
    json::{parse, Json},
};

mod contracts;
mod enforce;
mod failures;
mod naming;
mod structure;

pub use structure::bind_structure;

use super::typed_export::prepare::without_member_unions;
use super::{diagnostic, json_schema, result, File, Generation, State, Target};
use crate::record_presence::RecordPresence;
use ix_trace_rs::implements;

pub(super) const IDENTITY: &str = "ix://agent-ix/filament-core-data/backend/python";
const PRODUCER_FAILURE: &str = "agent-ix.compiler.BACKEND_CONTRACT_VIOLATION";

/// The qualified producer effect accepts a JSON Schema bundle and returns text files.
pub type Producer<'a> = dyn FnMut(&Json) -> Result<BTreeMap<String, String>, String> + 'a;

#[implements(
    "FR-136-AC-2",
    "FR-136-AC-3",
    "FR-136-AC-4",
    "FR-136-AC-5",
    "FR-136-AC-6",
    "NFR-010-AC-2"
)]
pub(super) fn render(
    target: Target,
    profile: &str,
    ir: &Json,
    mut findings: Vec<Located>,
    producer: Option<&mut Producer<'_>>,
    mut format: impl FnMut(&str, &str) -> String,
    include_contracts: bool,
) -> Result<Generation, String> {
    let projected = json_schema::project_beside_day_bounds(ir);
    if projected.diagnostics.iter().any(|finding| finding.blocking) {
        findings.extend(projected.diagnostics);
        return Ok(result(target, State::Unsupported, Vec::new(), findings));
    }
    if let Some(refusal) =
        super::overlong_file_name(projected.files.iter().map(|file| file.path.as_str()))
    {
        findings.push(refusal);
        return Ok(result(target, State::Invalid, Vec::new(), findings));
    }
    let Some(producer) = producer else {
        let name = target.registration().0;
        findings.push(failure(format!(
            "the {name} backend needs an injected producer and received none"
        )));
        return Ok(result(target, State::Unavailable, Vec::new(), findings));
    };
    let input = producer_input(projected.files, profile)?;
    let producer_bundle = without_record_presence_clauses(input.clone(), ir);
    let mut files = match producer(&without_member_unions(producer_bundle)) {
        Ok(files) if !files.is_empty() => files,
        other => {
            let message = other
                .err()
                .unwrap_or_else(|| "the producer returned no files".to_owned());
            findings.push(failure(format!(
                "the Python producer failed for profile {profile}: {message}"
            )));
            return Ok(result(target, State::Invalid, Vec::new(), findings));
        }
    };
    if let Some(path) = files.keys().find(|path| !is_relative_wire_path(path)) {
        findings.push(failure(format!(
            "the Python producer returned an invalid output path {path:?}"
        )));
        return Ok(result(target, State::Invalid, Vec::new(), findings));
    }
    if let Err(message) = failures::apply(ir, &input, &mut files) {
        findings.push(failure(format!(
            "the Python operation failures cannot be generated: {message}"
        )));
        return Ok(result(target, State::Invalid, Vec::new(), findings));
    }
    let generated = match enforce::apply(ir, &input, &mut files) {
        Ok(generated) => generated,
        Err(message) => {
            findings.push(failure(format!(
                "the Python structural checks cannot be generated: {message}"
            )));
            return Ok(result(target, State::Invalid, Vec::new(), findings));
        }
    };
    if include_contracts {
        if let Err(finding) = contracts::apply(ir, &input, &mut files) {
            findings.push(*finding);
            return Ok(result(target, State::Unsupported, Vec::new(), findings));
        }
    }
    let package_identity = ir
        .get("package")
        .and_then(|package| package.get("identity"))
        .and_then(Json::as_str)
        .map(|identity| format!("ix://{identity}"))
        .into_iter()
        .collect::<Vec<_>>();
    let files = files
        .into_iter()
        .map(|(path, text)| {
            let media_type = match path.rsplit_once('.').map(|(_, extension)| extension) {
                Some("py") => "text/x-python",
                Some("json") => "application/json",
                Some("md") => "text/markdown",
                _ => "text/plain",
            };
            let text = if path == super::contracts::DESCRIPTOR {
                text
            } else {
                format(&text, &path)
            };
            File {
                path,
                media_type,
                semantic_identities: package_identity.clone(),
                text,
            }
        })
        .collect();
    findings.extend(json_schema::advisories(
        ir,
        target.registration().0,
        &generated,
    ));
    Ok(result(target, State::Success, files, findings))
}

fn failure(message: String) -> Located {
    diagnostic(String::new(), PRODUCER_FAILURE, message)
}

/// Bind the qualified kernel BaseModel file map to the kernel IR's nullability rules.
#[implements("FR-087-AC-20")]
pub fn bind_kernel_nullability(
    ir: &Json,
    files: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let projected = json_schema::project(ir);
    if let Some(finding) = projected
        .diagnostics
        .iter()
        .find(|finding| finding.blocking)
    {
        return Err(format!("{}: {}", finding.pointer, finding.message));
    }
    let request = producer_input(projected.files, "pydantic_v2_basemodel")?;
    enforce::bind_nullability(ir, &request, files)
}

fn producer_input(files: Vec<json_schema::JsonSchemaFile>, profile: &str) -> Result<Json, String> {
    let mut members = vec![("profileId".to_owned(), Json::Str(profile.to_owned()))];
    let mut documents = Vec::new();
    for file in files {
        let schema = parse(&file.text).map_err(|error| error.to_string())?;
        if file.path == "index.json" {
            members.push(("index".to_owned(), schema));
        } else {
            documents.push((file.path, schema));
        }
    }
    members.push(("documents".to_owned(), Json::Object(documents)));
    Ok(Json::Object(members))
}

/// Let the qualified producer build one record class; the Python enforcement
/// pass applies these clauses itself after model generation.
fn without_record_presence_clauses(mut bundle: Json, ir: &Json) -> Json {
    let identities: std::collections::BTreeSet<&str> = ir
        .get("types")
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter(|node| matches!(RecordPresence::from_type(node), Ok(Some(_))))
        .filter_map(|node| node.get("identity").and_then(Json::as_str))
        .collect();
    let Json::Object(members) = &mut bundle else {
        return bundle;
    };
    let Some((_, Json::Object(documents))) = members.iter_mut().find(|(key, _)| key == "documents")
    else {
        return bundle;
    };
    for (_, document) in documents {
        if !document
            .get("x-agent-ix-semantic-id")
            .and_then(Json::as_str)
            .is_some_and(|identity| identities.contains(identity))
        {
            continue;
        }
        if let Json::Object(entries) = document {
            entries.retain(|(key, _)| !matches!(key.as_str(), "anyOf" | "oneOf" | "not"));
        }
    }
    bundle
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_ix_semantic_ir::json::parse;
    use ix_trace_rs::trace;

    #[trace("TC-2308", "FR-155-AC-16")]
    #[test]
    fn producer_drops_only_supported_record_presence_keywords() {
        let ir = parse(
            r#"{"types":[{"identity":"ix://t/Record","kind":"record","fields":[{"name":"left"},{"name":"right"}],"extensions":[{"identity":"ix://agent-ix/semantic-core/extension/json-schema-record-validation","required":true,"payload":{"schema":{"anyOf":[{"required":["left"]},{"required":["right"]}],"not":{"required":["left","right"]}}}}]}]}"#,
        )
        .expect("IR");
        let bundle = parse(
            r#"{"documents":{"Record.json":{"x-agent-ix-semantic-id":"ix://t/Record","anyOf":[{"required":["left"]},{"required":["right"]}],"not":{"required":["left","right"]}},"Other.json":{"x-agent-ix-semantic-id":"ix://t/Other","oneOf":[{"required":["value"]}]}}}"#,
        )
        .expect("producer input");
        let input = without_record_presence_clauses(bundle, &ir);
        let record = input.get("documents").unwrap().get("Record.json").unwrap();
        assert!(record.get("anyOf").is_none());
        assert!(record.get("not").is_none());
        let other = input.get("documents").unwrap().get("Other.json").unwrap();
        assert!(other.get("oneOf").is_some());
    }
}
