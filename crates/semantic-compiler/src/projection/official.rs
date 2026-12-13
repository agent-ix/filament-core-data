use super::{invalid, sdk, text, Output, Request, Result};
use ix_trace_rs::implements;
use serde_json::{json, Map, Value};
use std::{collections::BTreeSet, fs, path::Path};

fn object<'a>(value: &'a Value, name: &str) -> Result<&'a Map<String, Value>> {
    value[name]
        .as_object()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| invalid(format!("expected nonempty {name}")))
}

#[implements("FR-151-AC-3")]
pub(super) fn emit(req: &Request<'_>) -> Result<Output> {
    let source = &req.raw["source"];
    let model = text(source, "model")?;
    let package = text(&source["package"], "identity")?;
    text(&source["package"], "version")?;
    if req.export != format!("ix://{package}/{model}") || !model.split('.').all(identifier) {
        return Err(invalid("TypeSpec export does not match package and model"));
    }
    let files = object(source, "files")?;
    if !files.contains_key("main.tsp")
        || files.iter().any(|(name, body)| {
            !body.is_string()
                || !name.ends_with(".tsp")
                || name.split('/').any(|part| {
                    part.is_empty()
                        || part.starts_with('.')
                        || part == "node_modules"
                        || !part
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
                })
        })
    {
        return Err(invalid(
            "expected a closed set of relative TypeSpec files including main.tsp",
        ));
    }
    let mut pins = json!({"@typespec/compiler":"1.15.0","@typespec/json-schema":"1.15.0","@typespec/protobuf":"0.85.0","@typespec/versioning":"0.85.0"});
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let declaration = sdk::invoke(
        root,
        "emit",
        &json!({"source":source,"format":req.format,"pins":pins,"schemaId":req.fixture["schemaId"]}),
    )?;
    let names = declaration["names"]
        .as_array()
        .ok_or_else(|| invalid("missing compiler field list"))?;
    if names.len() != req.fields.len()
        || !names.iter().all(|n| {
            n.as_str().is_some_and(|name| {
                req.fields.get(format!("{}/{name}", req.export).as_str()) == Some(&name)
            })
        })
    {
        return Err(invalid(
            "official emitters require a complete name-preserving field map",
        ));
    }
    if req.format == "json" {
        pins["ajv"] = json!("8.20.0");
        pins["ajv-formats"] = json!("3.0.1");
        schema(req, root, pins)
    } else {
        pins["protobufjs"] = json!("8.8.0");
        wire(req, root, pins, &declaration)
    }
}

fn identifier(name: &str) -> bool {
    name.as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

const BASES: [&str; 2] = [
    "https://schemas.agent-ix.org/semantic-core/0.1.0/",
    "https://schemas.agent-ix.org/assurance/0.1.0/",
];
#[implements("FR-151-AC-4")]
fn references_helper(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            value["$ref"] == "RecordString.json" || map.values().any(references_helper)
        }
        Value::Array(items) => items.iter().any(references_helper),
        _ => false,
    }
}

#[implements("FR-151-AC-4")]
fn definitions(bundle: &Value, version: &Value) -> Result<(Vec<Value>, Vec<String>)> {
    let mut schema = Vec::new();
    let mut helper = None;
    let mut ids = BTreeSet::new();
    for value in object(bundle, "$defs")?.values() {
        let id = text(value, "$id")?;
        if !ids.insert(id) || value["$schema"] != "https://json-schema.org/draft/2020-12/schema" {
            return Err(invalid("duplicate schema id or unexpected draft"));
        }
        if id == "RecordString.json" {
            helper = Some(value);
        } else {
            schema.push(value.clone());
        }
    }
    let mut aliases = vec![];
    if helper.is_none() && schema.iter().any(references_helper) {
        return Err(invalid("missing RecordString helper"));
    }
    if let Some(record) = helper {
        if version != "0.1.0"
            || record["unevaluatedProperties"]["type"] != "string"
            || !BASES
                .iter()
                .all(|base| ids.iter().any(|id| id.starts_with(base)))
        {
            return Err(invalid("RecordString helper outside pinned bundle"));
        }
        for base in BASES {
            let alias = format!("{base}RecordString.json");
            if ids.contains(alias.as_str()) {
                return Err(invalid("conflicting RecordString alias"));
            }
            let mut copy = record.clone();
            copy["$id"] = json!(alias);
            aliases.push(alias);
            schema.push(copy);
        }
    }
    Ok((schema, aliases))
}

#[implements("FR-151-AC-3", "FR-151-AC-4")]
fn schema(req: &Request<'_>, root: &Path, pins: Value) -> Result<Output> {
    let raw = fs::read(root.join("output/@typespec/json-schema/semantic"))?;
    let bundle: Value = serde_json::from_slice(&raw)?;
    let (definitions, aliases) = definitions(&bundle, &req.raw["source"]["package"]["version"])?;
    let id = text(req.fixture, "schemaId")?;
    let selected = definitions
        .iter()
        .find(|v| v["$id"] == id)
        .ok_or_else(|| invalid("unknown schema id"))?;
    if !req
        .fields
        .values()
        .copied()
        .eq(object(selected, "properties")?.keys().map(String::as_str))
        || req.fixture.get("valid").is_none()
        || req.fixture.get("invalid").is_none()
    {
        return Err(invalid("schema fields or compatibility cases missing"));
    }
    let result = sdk::invoke(
        root,
        "json",
        &json!({"definitions":definitions,"fixture":req.fixture,"pins":pins}),
    )?;
    if result != json!({"positive":true,"negative":false}) {
        return Err(invalid("JSON Schema compatibility probe failed"));
    }
    let mut output = Output::new(
        "schemas.json",
        serde_json::to_vec_pretty(&definitions)?,
        pins.clone(),
    );
    output.files.insert("raw-schema.json", raw);
    output.evidence = json!({"schemaId":id,"validation":result});
    if !aliases.is_empty() {
        let record = &req.fixture["workaround"];
        for key in ["upstream", "owner", "regression", "removal"] {
            text(record, key)?;
        }
        if record["pins"] != pins
            || record["upstream"] != "https://github.com/agent-ix/filament-core-data/issues/31"
        {
            return Err(invalid("unqualified RecordString workaround"));
        }
        output.evidence["workaround"] = record.clone();
        output.evidence["workaround"]["aliases"] = json!(aliases);
        output.evidence["workaround"]["artifacts"] = json!(["raw-schema.json", "schemas.json"]);
    }
    Ok(output)
}

#[implements("FR-151-AC-3", "FR-151-AC-5")]
fn wire(req: &Request<'_>, root: &Path, pins: Value, declaration: &Value) -> Result<Output> {
    let package = text(req.fixture, "package")?;
    let message = text(req.fixture, "message")?;
    if !package.split('.').all(identifier)
        || declaration["packageName"] != package
        || declaration["message"] != message
    {
        return Err(invalid("invalid wire package or message"));
    }
    let raw = fs::read_to_string(
        root.join("output/@typespec/protobuf")
            .join(package.replace('.', "/"))
            .with_extension("proto"),
    )?;
    let current = sdk::invoke(root, "protobuf", &json!({"proto":raw,"pins":pins}))?;
    let definitions = object(&current, "definitions")?;
    let fields = object(&current["definitions"][message], "fields")?;
    for (name, source) in object(declaration, "fields")? {
        let field = fields
            .get(name)
            .ok_or_else(|| invalid(format!("missing field {name}")))?;
        let wire_type = match text(source, "type")? {
            "TypeSpec.boolean" => "bool",
            "TypeSpec.float32" => "float",
            "TypeSpec.float64" => "double",
            "TypeSpec.string"
            | "TypeSpec.int32"
            | "TypeSpec.uint32"
            | "TypeSpec.int64"
            | "TypeSpec.uint64"
            | "TypeSpec.bytes"
            | "TypeSpec.Protobuf.sfixed32"
            | "TypeSpec.Protobuf.sfixed64"
            | "TypeSpec.Protobuf.fixed32"
            | "TypeSpec.Protobuf.fixed64"
            | "TypeSpec.Protobuf.sint32"
            | "TypeSpec.Protobuf.sint64" => {
                text(source, "type")?.rsplit('.').next().unwrap_or_default()
            }
            other => return Err(invalid(format!("unsupported wire source type {other}"))),
        };
        if field["type"] != wire_type
            || field["id"] != source["id"]
            || field["rule"] == "repeated"
            || source["optional"] != (field["options"]["proto3_optional"] == true)
        {
            return Err(invalid(format!(
                "emitted descriptor disagrees with selected field {name}"
            )));
        }
    }
    if current["package"] != package
        || req.fixture["expected"] != current
        || fields.len() != req.fields.len()
        || !req.fields.values().all(|n| fields.contains_key(*n))
    {
        return Err(invalid("descriptor differs from mapped contract"));
    }
    let prior = &req.fixture["previous"];
    if prior["package"] != package {
        return Err(invalid("missing prior package or renamed package"));
    }
    for (name, old) in object(prior, "definitions")? {
        let new = definitions
            .get(name)
            .ok_or_else(|| invalid(format!("removed type {name}")))?;
        compatible(old, new)?;
    }
    let mut out = Output::new(
        "descriptor.json",
        serde_json::to_vec_pretty(&current)?,
        pins,
    );
    out.files.insert("raw-wire.proto", raw.into_bytes());
    out.evidence = json!({"package":package,"message":message,"previous":prior});
    Ok(out)
}

#[implements("FR-151-AC-5")]
fn compatible(previous: &Value, current: &Value) -> Result<()> {
    if previous.get("nested").is_some() || current.get("nested").is_some() {
        return Err(invalid(
            "nested Protobuf descriptors require a nested compatibility check",
        ));
    }
    let old = previous.get("reserved").and_then(Value::as_array);
    if previous.get("reserved").is_some() && old.is_none() {
        return Err(invalid("malformed reservation history"));
    }
    let reserved = current.get("reserved").and_then(Value::as_array);
    let contains = |v: &Value| reserved.is_some_and(|items| items.contains(v));
    if old.into_iter().flatten().any(|v| !contains(v)) {
        return Err(invalid("dropped historical reservation"));
    }
    let key = if previous.get("values").is_some() {
        "values"
    } else {
        "fields"
    };
    let number = |v: &Value| {
        v.get("id")
            .unwrap_or(v)
            .as_i64()
            .ok_or_else(|| invalid("invalid descriptor number"))
    };
    let before = object(previous, key)?;
    let after = object(current, key)?;
    for (name, item) in before {
        if let Some(new) = after.get(name) {
            let groups = |descriptor: &Value| {
                descriptor["oneofs"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(_, entry)| {
                        entry["oneof"]
                            .as_array()
                            .is_some_and(|v| v.contains(&json!(name)))
                    })
                    .map(|(group, _)| group.clone())
                    .collect::<BTreeSet<_>>()
            };
            if item != new || groups(previous) != groups(current) {
                return Err(invalid(format!("incompatible descriptor for {name}")));
            }
        } else {
            let id = number(item)?;
            if !contains(&json!(name)) || !reserved.into_iter().flatten().any(|r| in_range(id, r)) {
                return Err(invalid(format!(
                    "removed {name} requires name and number reservations"
                )));
            }
        }
    }
    for (name, item) in after {
        let id = number(item)?;
        if reserved
            .into_iter()
            .flatten()
            .any(|r| r == name || in_range(id, r))
        {
            return Err(invalid(format!("reserved wire identity reused by {name}")));
        }
    }
    Ok(())
}

#[implements("FR-151-AC-5")]
fn in_range(id: i64, r: &Value) -> bool {
    matches!((r[0].as_i64(),r[1].as_i64()),(Some(a),Some(b)) if a<=id&&id<=b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[trace("FR-151-AC-5")]
    #[test]
    fn projection_wire_never_recycles_history() {
        let old = json!({"fields":{"keep":{"id":1,"type":"bool"},"gone":{"id":2,"type":"string"}},"reserved":["older",[3,8]]});
        let new = json!({"fields":{"keep":{"id":1,"type":"bool"},"add":{"id":9,"type":"string"}},"reserved":["older",[3,8],"gone",[2,2]]});
        compatible(&old, &new).unwrap();
        for index in 0..4 {
            let mut dropped = new.clone();
            dropped["reserved"].as_array_mut().unwrap().remove(index);
            assert!(compatible(&old, &dropped).is_err());
        }
        for (name, id) in [("older", 10), ("gone", 10), ("reuse", 2), ("reuse", 5)] {
            let mut reused = new.clone();
            reused["fields"][name] = json!({"type":"string","id":id});
            assert!(compatible(&old, &reused).is_err());
        }
        let mut changed = new.clone();
        changed["fields"]["keep"]["type"] = json!("string");
        assert!(compatible(&old, &changed).is_err());
        let previous = json!({"values":{"YES":0,"NO":1}});
        let renamed = json!({"values":{"YES":0,"OTHER":1}});
        assert!(compatible(&previous, &renamed).is_err());
    }

    #[trace("FR-151-AC-4")]
    #[test]
    fn projection_alias_conflict_and_namespace() {
        let mut bundle: Value = serde_json::from_str(include_str!(
            "../../../../spikes/typespec-feasibility/generated/official/json-schema/semantic.json"
        ))
        .unwrap();
        assert!(definitions(&bundle, &json!("0.2.0")).is_err());
        let mut missing = bundle.clone();
        missing["$defs"]
            .as_object_mut()
            .unwrap()
            .remove("RecordString");
        assert!(definitions(&missing, &json!("0.1.0")).is_err());
        bundle["$defs"]["collision"] = json!({"$id":format!("{}RecordString.json",BASES[0]),"$schema":"https://json-schema.org/draft/2020-12/schema"});
        assert!(definitions(&bundle, &json!("0.1.0")).is_err());
    }
}
