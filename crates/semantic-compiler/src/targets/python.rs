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
    let projected = json_schema::project(ir);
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
    let mut files = match producer(&without_member_unions(input.clone())) {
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
        if let Err(message) = contracts::apply(ir, &input, &mut files) {
            findings.push(failure(message));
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

/// The bundle as the producer reads it. A member written as an `allOf` of its
/// type's `$ref` and a branch of its own restrictions is read as its type
/// alone, except that the producer builds an empty model of its own when the
/// type is a union (a `float32` enumeration), so the member is given the
/// `$ref` alone; the checks of this module read the whole bundle.
fn without_member_unions(mut bundle: Json) -> Json {
    fn member(property: &mut Json) {
        let Json::Object(entries) = property else {
            return;
        };
        let reference = entries
            .iter()
            .find(|(key, _)| key == "allOf")
            .and_then(|(_, value)| match value.as_array()? {
                [reference, _] => reference.get("$ref").cloned(),
                _ => None,
            });
        if let Some(reference) = reference {
            entries.retain(|(key, _)| key != "allOf");
            entries.push(("$ref".to_owned(), reference));
        }
        for (key, value) in entries.iter_mut() {
            match (key.as_str(), value) {
                ("items", value) => member(value),
                ("anyOf", Json::Array(branches)) => branches.iter_mut().for_each(member),
                _ => {}
            }
        }
    }
    let Json::Object(members) = &mut bundle else {
        return bundle;
    };
    for (key, documents) in members.iter_mut() {
        let (true, Json::Object(documents)) = (key == "documents", documents) else {
            continue;
        };
        for (_, document) in documents.iter_mut() {
            let Json::Object(entries) = document else {
                continue;
            };
            for (key, properties) in entries.iter_mut() {
                let (true, Json::Object(properties)) = (key == "properties", properties) else {
                    continue;
                };
                properties
                    .iter_mut()
                    .for_each(|(_, property)| member(property));
            }
        }
    }
    bundle
}
