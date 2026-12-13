use super::{check_schema, Diagnostic, UNSUPPORTED_SHAPE};
use agent_ix_semantic_ir::{diag::child, json::Json};
use ix_trace_rs::implements;
use serde_json::{json, Value};
use std::collections::BTreeSet;

mod property;
use property::Property;

const SOURCE: &str = "ix://agent-ix/semantic-core";
const UNTAGGED: &str = "ix://agent-ix/semantic-core/extension/untagged-union-wire-form";
const SOURCE_DIRECTORY: &str = "packages/semantic-core/generated/json-schema";
const ANNOTATION: &str = "x-agent-ix-semantic-id";

fn text<'a>(document: &'a Json, key: &str) -> Option<&'a str> {
    document.get(key).and_then(Json::as_str)
}

fn elements<'a>(document: &'a Json, key: &str) -> Option<&'a [Json]> {
    document.get(key).and_then(Json::as_array)
}

fn identity(name: &str) -> String {
    format!("{SOURCE}/{name}")
}

fn name_from_url(url: &str) -> &str {
    let last = url.rsplit('/').next().unwrap_or_default();
    last.strip_suffix(".json").unwrap_or(last)
}

fn source_version(document: &Json) -> Option<&str> {
    let url = text(document, "$id")?;
    let (base, _) = url.rsplit_once('/')?;
    let candidate = base.rsplit('/').next()?;
    let mut components = candidate.splitn(3, '.');
    let numeric = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !numeric(components.next()?) || !numeric(components.next()?) {
        return None;
    }
    components
        .next()
        .and_then(|patch| patch.as_bytes().first())
        .filter(|byte| byte.is_ascii_digit())
        .map(|_| candidate)
}

fn mint(owner: &str, position: &str) -> String {
    let mut characters = position.chars();
    let Some(first) = characters.next() else {
        return owner.to_owned();
    };
    format!("{owner}{}{}", first.to_uppercase(), characters.as_str())
}

fn origin(file: &str) -> Value {
    json!({"source":{
        "sourceIdentity":SOURCE,
        "path":format!("{SOURCE_DIRECTORY}/{file}"),
        "startLine":1,
        "startColumn":1
    }})
}

fn typed_def(file: &str, name: &str, kind: &str, member: &str, payload: Value) -> Value {
    let mut definition = json!({
        "identity":identity(name),
        "displayName":name,
        "kind":kind,
        "roles":[],
        "origin":origin(file),
        "constraints":[],
        "extensions":[],
        "unknownPolicy":"reject"
    });
    definition[member] = payload;
    definition
}

fn scalar(file: &str, name: &str, kind: &str, constraints: Vec<Value>) -> Value {
    let mut definition = typed_def(file, name, "scalar", "scalar", json!(kind));
    definition["constraints"] = Value::Array(constraints);
    definition
}

fn union(file: &str, name: &str, variants: Vec<Value>, untagged: bool) -> Value {
    let mut definition = typed_def(file, name, "union", "variants", Value::Array(variants));
    if untagged {
        definition["extensions"] = json!([{
            "identity":UNTAGGED,"version":"1.0.0","required":false,"payload":{"wireForm":"untagged"}
        }]);
    }
    definition
}

fn variant(file: &str, owner: &str, name: &str, payload: Option<String>) -> Value {
    let mut definition = json!({
        "identity":format!("{}/variant/{name}",identity(owner)),
        "name":name,
        "origin":origin(file),
    });
    if let Some(target) = payload {
        definition["payloadType"] = Value::String(target);
    }
    definition
}

fn constraint(file: &str, owner: &str, keyword: &str, operands: Value) -> Value {
    let applies_to = identity(owner);
    json!({
        "identity":format!("{applies_to}/constraint/{keyword}"),
        "appliesTo":applies_to,"keyword":keyword,"operands":operands,
        "diagnosticCode":format!("agent-ix.semantic-core.{}",keyword.to_ascii_uppercase()),
        "origin":origin(file)
    })
}

fn string_constraints(file: &str, name: &str, schema: &Json) -> Vec<Value> {
    let mut constraints = Vec::new();
    if let Some(value) = schema.get("minLength").and_then(Json::as_i64) {
        constraints.push(constraint(file, name, "minLength", json!({"value":value})));
    }
    if let Some(regex) = text(schema, "pattern") {
        constraints.push(constraint(
            file,
            name,
            "pattern",
            json!({"regex":regex,"dialect":"ecma-262"}),
        ));
    }
    constraints
}

fn primitive(schema: &Json) -> Option<(&str, &'static str)> {
    if !has_only(schema, &["type", ANNOTATION]) {
        return None;
    }
    let kind = text(schema, "type")?;
    let scalar = match kind {
        "string" => "string",
        "number" => "float64",
        "integer" => "integer",
        "boolean" => "boolean",
        _ => return None,
    };
    Some((kind, scalar))
}

fn has_only(schema: &Json, keys: &[&str]) -> bool {
    schema
        .as_object()
        .is_some_and(|members| members.iter().all(|(key, _)| keys.contains(&key.as_str())))
}

fn sealed(schema: &Json) -> bool {
    schema.get("unevaluatedProperties").is_some_and(|seal| {
        has_only(seal, &["not"])
            && seal
                .get("not")
                .and_then(Json::as_object)
                .is_some_and(<[_]>::is_empty)
    })
}

fn enum_variants(file: &str, name: &str, items: &[Json]) -> Option<Vec<Value>> {
    items
        .iter()
        .map(|item| item.as_str().map(|tag| variant(file, name, tag, None)))
        .collect()
}

fn reference_variants(file: &str, name: &str, branches: &[Json]) -> Option<Vec<Value>> {
    branches
        .iter()
        .map(|branch| {
            let target = name_from_url(text(branch, "$ref")?);
            Some(variant(file, name, target, Some(identity(target))))
        })
        .collect()
}

#[implements("FR-082-AC-3")]
pub(in crate::frontend) fn adjacent_branch(branch: &Json) -> Option<(&str, Option<&Json>)> {
    let properties = branch.get("properties")?;
    let tag = properties.get("kind")?;
    let required = elements(branch, "required")?;
    let payload = properties.get("value");
    let name = text(tag, "const")?;
    if text(branch, "type") != Some("object")
        || !sealed(branch)
        || !has_only(
            branch,
            &[
                "type",
                "properties",
                "required",
                "unevaluatedProperties",
                "description",
            ],
        )
        || !has_only(properties, &["kind", "value"])
        || !has_only(tag, &["const", "type"])
        || tag
            .get("type")
            .is_some_and(|kind| kind.as_str() != Some("string"))
        || required.len() != 1 + usize::from(payload.is_some())
        || !required.iter().any(|name| name.as_str() == Some("kind"))
        || (payload.is_some() && !required.iter().any(|name| name.as_str() == Some("value")))
    {
        return None;
    }
    Some((name, payload))
}

fn adjacent_variants(
    file: &str,
    owner: &str,
    branches: &[Json],
    minted: &mut Vec<Value>,
) -> Option<Vec<Value>> {
    if branches.len() < 2 {
        return None;
    }
    let mut names = BTreeSet::new();
    let mut variants = Vec::with_capacity(branches.len());
    for branch in branches {
        let (name, payload) = adjacent_branch(branch)?;
        if !names.insert(name) {
            return None;
        }
        let target = match payload {
            Some(schema) if has_only(schema, &["$ref", ANNOTATION]) => {
                Some(identity(name_from_url(text(schema, "$ref")?)))
            }
            Some(schema) => {
                let (_, kind) = primitive(schema)?;
                let type_name = mint(owner, name);
                minted.push(scalar(file, &type_name, kind, Vec::new()));
                Some(identity(&type_name))
            }
            None => None,
        };
        variants.push(variant(file, owner, name, target));
    }
    Some(variants)
}

fn shape(locus: String, message: String) -> Diagnostic {
    Diagnostic {
        code: UNSUPPORTED_SHAPE,
        locus,
        message,
    }
}

fn lower_document(
    file: &str,
    schema: &Json,
    types: &mut Vec<Value>,
    findings: &mut Vec<Diagnostic>,
) -> Result<(), Diagnostic> {
    let name = name_from_url(text(schema, "$id").unwrap_or(file));
    if text(schema, ANNOTATION) != Some(identity(name).as_str()) {
        return Err(shape(
            format!("{file}/{ANNOTATION}"),
            format!("{file} carries no matching {ANNOTATION}"),
        ));
    }
    let mut minted = Vec::new();
    let definition = if schema.get("oneOf").is_some() {
        let variants = elements(schema, "oneOf")
            .filter(|_| {
                has_only(
                    schema,
                    &["$schema", "$id", "description", "oneOf", ANNOTATION],
                )
            })
            .and_then(|branches| adjacent_variants(file, name, branches, &mut minted))
            .ok_or_else(|| {
                shape(
                    format!("{file}/oneOf"),
                    format!("{file} oneOf branches are not closed adjacent variants"),
                )
            })?;
        union(file, name, variants, false)
    } else {
        match text(schema, "type") {
            Some("object") => {
                if !sealed(schema) {
                    return Err(shape(
                        format!("{file}/unevaluatedProperties"),
                        format!(r#"{file} requires unevaluatedProperties: {{"not": {{}}}}"#),
                    ));
                }
                let required = elements(schema, "required").unwrap_or_default();
                let mut fields = Vec::new();
                for (property, subschema) in schema
                    .get("properties")
                    .and_then(Json::as_object)
                    .unwrap_or_default()
                {
                    let context = Property::new(file, name, property);
                    let required = required
                        .iter()
                        .any(|entry| entry.as_str() == Some(property));
                    match context.lower(subschema, required, &mut minted) {
                        Ok(field) => fields.push(field),
                        Err(diagnostic) => findings.push(diagnostic),
                    }
                }
                typed_def(file, name, "record", "fields", Value::Array(fields))
            }
            Some("string") => {
                if let Some(members) = elements(schema, "enum") {
                    let variants = enum_variants(file, name, members).ok_or_else(|| {
                        shape(
                            format!("{file}/enum"),
                            format!("{file} enum names are not all strings"),
                        )
                    })?;
                    typed_def(file, name, "enum", "variants", Value::Array(variants))
                } else {
                    scalar(file, name, "string", string_constraints(file, name, schema))
                }
            }
            _ => {
                let variants = elements(schema, "anyOf")
                    .and_then(|branches| reference_variants(file, name, branches))
                    .ok_or_else(|| {
                        shape(
                            format!("{file}/anyOf"),
                            format!("{file} has no covered kind-assignment row"),
                        )
                    })?;
                union(file, name, variants, true)
            }
        }
    };
    types.push(definition);
    types.extend(minted);
    Ok(())
}

/// Lower already bounded, enumerated kernel JSON Schema documents as a single IR.
///
/// An authored shape error prevents returning any document.
#[implements("FR-082-AC-1", "FR-082-AC-5", "FR-082-AC-12", "FR-082-AC-22")]
pub fn lower_bundle(documents: &[(&str, &Json)]) -> Result<Value, Vec<Diagnostic>> {
    let mut documents = documents.to_vec();
    documents.sort_by_key(|(file, _)| *file);
    let mut findings: Vec<_> = documents
        .iter()
        .flat_map(|(file, schema)| check_schema(file, schema))
        .collect();
    if !findings.is_empty() {
        return Err(findings);
    }
    let mut types = Vec::new();
    for (file, schema) in &documents {
        if let Err(diagnostic) = lower_document(file, schema, &mut types, &mut findings) {
            findings.push(diagnostic);
        }
    }
    if !findings.is_empty() {
        return Err(findings);
    }
    let version = documents
        .first()
        .and_then(|(_, schema)| source_version(schema))
        .ok_or_else(|| {
            vec![shape(
                "/documents".to_owned(),
                "the bundle's own `$id` carries no version segment to name it by".to_owned(),
            )]
        })?;
    let document = json!({
        "contractVersion":"2.0.0",
        "canonicalization":{"algorithm":"rfc8785-v1"},
        "source":{"identity":SOURCE,"version":version,"dialect":"spec-bundle"},
        "package":{"identity":"agent-ix/semantic-kernel","version":"0.3.1","mappingVersions":[],"profileVersions":[]},
        "occurrences":[],"extensions":[],"constructs":[],"types":types
    });
    let bytes = document.to_string();
    let checked = crate::read_ir(bytes.as_bytes(), crate::ImportedExports::Unknown)
        .map_err(|error| vec![shape("/".to_owned(), error.to_string())])?;
    let diagnostics: Vec<_> = checked
        .diagnostics()
        .iter()
        .filter(|finding| finding.blocking)
        .map(|finding| Diagnostic {
            code: finding.code,
            message: finding.message.clone(),
            locus: finding.pointer.clone(),
        })
        .collect();
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    Ok(document)
}
