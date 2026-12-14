//! The Python targets: the schema bundle handed to the qualified producer and
//! the passes over the package it returns.

use std::collections::BTreeMap;

use agent_ix_semantic_ir::{
    diag::{is_relative_wire_path, Located},
    json::{parse, Json},
};

mod enforce;
mod failures;
mod naming;
mod structure;

pub use structure::bind_structure;

use super::{diagnostic, json_schema, result, File, Generation, State, Target};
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
    "FR-136-AC-6"
)]
pub(super) fn render(
    target: Target,
    profile: &str,
    ir: &Json,
    mut findings: Vec<Located>,
    producer: Option<&mut Producer<'_>>,
    mut format: impl FnMut(&str, &str) -> String,
) -> Result<Generation, String> {
    let projected = json_schema::project(ir);
    if projected.diagnostics.iter().any(|finding| finding.blocking) {
        findings.extend(projected.diagnostics);
        return Ok(result(target, State::Unsupported, Vec::new(), findings));
    }
    let Some(producer) = producer else {
        let name = target.registration().0;
        findings.push(failure(format!(
            "the {name} backend needs an injected producer and received none"
        )));
        return Ok(result(target, State::Unavailable, Vec::new(), findings));
    };
    let input = producer_input(projected.files, profile)?;
    let mut files = match producer(&input) {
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
            let text = format(&text, &path);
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

/// The producer projects `format: email` and `format: uri` to types that need a
/// library the package does not depend on. Those names are enforced by their
/// `pattern` on a plain `str`, so the hint is dropped before projection.
fn drop_string_format_hints(schema: &mut Json) {
    match schema {
        Json::Object(members) => {
            members.retain(|(key, value)| {
                !(key == "format" && matches!(value.as_str(), Some("email" | "uri")))
            });
            for (_, value) in members {
                drop_string_format_hints(value);
            }
        }
        Json::Array(items) => items.iter_mut().for_each(drop_string_format_hints),
        _ => {}
    }
}

fn producer_input(files: Vec<json_schema::JsonSchemaFile>, profile: &str) -> Result<Json, String> {
    let mut members = vec![("profileId".to_owned(), Json::Str(profile.to_owned()))];
    let mut documents = Vec::new();
    for file in files {
        let mut schema = parse(&file.text).map_err(|error| error.to_string())?;
        drop_string_format_hints(&mut schema);
        if file.path == "index.json" {
            members.push(("index".to_owned(), schema));
        } else {
            documents.push((file.path, schema));
        }
    }
    members.push(("documents".to_owned(), Json::Object(documents)));
    Ok(Json::Object(members))
}
