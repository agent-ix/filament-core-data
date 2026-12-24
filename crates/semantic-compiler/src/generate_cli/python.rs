//! Rust projection for the qualified Python producer's declaration surfaces.
use agent_ix_semantic_ir::json::{to_document_string, Json};
use ix_trace_rs::implements;
use serde_json::{json, Value};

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
    let mut input: Value = agent_ix_extraction_frontend::json_input::from_str(&text)
        .map_err(|error| error.to_string())?;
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
