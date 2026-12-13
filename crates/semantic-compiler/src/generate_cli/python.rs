//! Rust projection for the qualified Python producer's declaration surfaces.
use agent_ix_semantic_ir::json::{to_document_string, Json};
use ix_trace_rs::implements;
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The qualified renderer already maps operation returns to typed Protocol
/// methods. Give it read accessors only in its private input, so the published
/// operation list still describes exactly what the author declared.
#[implements("FR-142-AC-20")]
pub(super) fn protocol_input(request: &Json) -> Result<String, String> {
    let text = to_document_string(request);
    if !request
        .get("documents")
        .and_then(Json::as_object)
        .unwrap_or_default()
        .iter()
        .any(|(_, doc)| doc.get("x-agent-ix-interface-fields").is_some())
    {
        return Ok(text);
    }
    let mut input: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    for document in input["documents"]
        .as_object_mut()
        .into_iter()
        .flat_map(|docs| docs.values_mut())
    {
        let Some(Value::Array(fields)) = document
            .as_object_mut()
            .and_then(|doc| doc.remove("x-agent-ix-interface-fields"))
        else {
            continue;
        };
        let methods = document["x-agent-ix-operations"]
            .as_array_mut()
            .ok_or("missing interface operation list")?;
        for field in fields {
            methods.push(json!({"name": field["name"], "returns": field}));
        }
    }
    Ok(input.to_string())
}

/// Structural declarations belong to the type, never its wire instances.
/// Like the Rust constants, scalar references are plain strings and compound
/// values are lossless JSON strings. Only serialized string data enters source.
#[implements("FR-142-AC-20")]
pub(super) fn bind_structure(
    request: &Json,
    files: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    for (path, document) in request
        .get("documents")
        .and_then(Json::as_object)
        .unwrap_or_default()
    {
        // The producer emits a Protocol even without optional featureOrder.
        // Its normalized accessor names must still be checked for collisions.
        let protocol = document
            .get("not")
            .and_then(Json::as_object)
            .is_some_and(<[_]>::is_empty)
            && document.get("x-agent-ix-operations").is_some();
        let members = document
            .get("x-agent-ix-structure")
            .and_then(Json::as_object)
            .unwrap_or_default();
        if !protocol && members.is_empty() {
            continue;
        }
        // Match the qualified renderer's title and document naming rules.
        let words = |c: char| !c.is_ascii_alphanumeric();
        let title = document
            .get("title")
            .and_then(Json::as_str)
            .ok_or("missing schema title")?;
        let class: String = title
            .split(words)
            .filter(|s| !s.is_empty())
            .map(|word| format!("{}{}", word[..1].to_ascii_uppercase(), &word[1..]))
            .collect();
        let module = if protocol {
            "constructs.py".to_owned()
        } else {
            let stem = path
                .trim_end_matches(".json")
                .split(words)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("_");
            format!("{stem}.py")
        };
        let source = files
            .get_mut(&module)
            .ok_or_else(|| format!("missing model module {module}"))?;
        let import = "from typing import ClassVar as _SemanticClassVar";
        let owner = document
            .get("x-agent-ix-owner")
            .map(|value| ("owner", value));
        let has_constants = !members.is_empty() || owner.is_some();
        if has_constants && !source.lines().any(|line| line == import) {
            let future = "from __future__ import annotations";
            let start = source.find(future).ok_or("missing annotations import")? + future.len();
            source.insert_str(start, &format!("\n\n{import}"));
        }
        let classes = source.match_indices("\nclass ").filter_map(|(at, _)| {
            let header = source[at + 1..].lines().next()?;
            let name = header.strip_prefix("class ")?.split(['(', ':']).next()?;
            Some((name, at + 1 + header.len()))
        });
        // Only a concrete module can rename its class to avoid an import.
        // Protocols share constructs.py, where FooModel can be a sibling.
        let expected = if protocol || classes.clone().any(|(name, _)| name == class) {
            class.clone()
        } else {
            format!("{class}Model")
        };
        let mut matches = classes.filter_map(|(name, at)| (name == expected).then_some(at));
        let mut at = matches
            .next()
            .ok_or_else(|| format!("missing model class {class}"))?;
        if matches.next().is_some() {
            return Err(format!("ambiguous model class {class}"));
        }
        if source[at..].starts_with("\n    \"\"\"") {
            let start = at + "\n    \"\"\"".len();
            let end = start
                + source[start..]
                    .find("\"\"\"")
                    .ok_or("unterminated model docs")?
                + 3;
            let docs = source[at..end].replace("Persists ; an interface", "An interface");
            source.replace_range(at..end, &docs);
            at += docs.len();
        }
        if has_constants && source[at..].starts_with("\n    pass\n") {
            source.replace_range(at..at + "\n    pass".len(), "");
        }
        let mut names = std::collections::BTreeSet::new();
        for line in source[at..]
            .lines()
            .take_while(|line| line.is_empty() || line.starts_with(' '))
        {
            let name = line
                .strip_prefix("    def ")
                .and_then(|s| s.split_once('(').map(|p| p.0))
                .or_else(|| {
                    line.strip_prefix("    ")
                        .and_then(|s| s.split_once(':').map(|p| p.0))
                        .filter(|s| !s.contains(' '))
                });
            if let Some(name) = name {
                if !names.insert(name) {
                    return Err(format!("duplicate model member {class}.{name}"));
                }
            }
        }
        let mut declarations = String::new();
        for (key, value) in members.iter().map(|(k, v)| (k.as_str(), v)).chain(owner) {
            if !names.insert(key)
                || document
                    .get("properties")
                    .and_then(|props| props.get(key))
                    .is_some()
            {
                return Err(format!("structural member collides with {class}.{key}"));
            }
            let text = value
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| to_document_string(value));
            let literal = serde_json::to_string(&text).map_err(|error| error.to_string())?;
            declarations.push_str(&format!("\n    {key}: _SemanticClassVar[str] = {literal}"));
        }
        source.insert_str(at, &declarations);
    }
    Ok(())
}
