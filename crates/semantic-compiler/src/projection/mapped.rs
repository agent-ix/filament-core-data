use super::{invalid, text, Output, Request, Result};
use ix_trace_rs::implements;
use serde_json::{json, Value};

#[implements("FR-151-AC-7")]
pub(super) fn markdown(req: &Request<'_>) -> Result<Output> {
    let doc = quire_rs::parser::parse_document(text(req.fixture, "document")?);
    let sections = quire_rs::query::sections(&doc, None);
    let mut rows = vec![];
    for (id, locus) in &req.fields {
        let value = if let Some(key) = locus.strip_prefix("frontmatter.") {
            doc.frontmatter
                .as_ref()
                .and_then(|map| map.get(key))
                .cloned()
        } else if let Some(relation) = locus.strip_prefix("relationship:") {
            let matches = doc
                .frontmatter
                .as_ref()
                .and_then(|map| map.get("relationships"))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|r| r["type"] == relation)
                .collect::<Vec<_>>();
            match matches.as_slice() {
                [entry] => entry.get("target").cloned(),
                _ => None,
            }
        } else if let Some(path) = locus.strip_prefix("heading:") {
            let (title, part) = path.split_once('/').unwrap_or((path, "heading"));
            let matches = sections
                .iter()
                .filter(|s| s.heading == title)
                .collect::<Vec<_>>();
            match matches.as_slice() {
                [section] => match part {
                    "heading" => Some(json!(section.heading)),
                    "body" if !section.content.trim().is_empty() => {
                        Some(json!(section.content.trim()))
                    }
                    _ => {
                        let column = part
                            .strip_prefix("column:")
                            .ok_or_else(|| invalid(format!("unknown locus {locus}")))?;
                        let mut columns = vec![];
                        for table in quire_rs::query::parse_tables(&section.content) {
                            for (index, header) in table.headers.iter().enumerate() {
                                if header == column {
                                    let cells = table
                                        .rows
                                        .iter()
                                        .map(|r| r.get(index))
                                        .collect::<Option<Vec<_>>>()
                                        .ok_or_else(|| invalid("incomplete table column"))?;
                                    columns.push(json!(cells));
                                }
                            }
                        }
                        if columns.len() == 1 {
                            columns.pop()
                        } else {
                            None
                        }
                    }
                },
                _ => None,
            }
        } else {
            None
        };
        let value = value
            .filter(|v| !v.is_null())
            .ok_or_else(|| invalid(format!("missing or ambiguous locus {locus}")))?;
        rows.push(json!({"identity":id,"locus":locus,"value":value}));
    }
    Ok(Output::new(
        "loci.json",
        serde_json::to_vec_pretty(&rows)?,
        json!({"quire-rs":"0.67.1"}),
    ))
}

use super::{list, Failure};
use std::collections::{BTreeMap, BTreeSet};

/// Track the live path separately from completed descendants so diamonds are legal.
#[implements("FR-151-AC-6")]
fn check_graph<'a>(root: &'a str, types: &BTreeMap<&'a str, &'a Value>) -> Result<()> {
    let mut active = BTreeSet::new();
    let mut done = BTreeSet::new();
    let mut stack = vec![(root, false)];
    while let Some((id, exit)) = stack.pop() {
        if exit {
            active.remove(id);
            done.insert(id);
            continue;
        }
        if done.contains(id) {
            continue;
        }
        if !active.insert(id) {
            return Err(invalid(format!("recursive field graph at {id}")));
        }
        let node = types
            .get(id)
            .ok_or_else(|| invalid(format!("unresolved reference {id}")))?;
        stack.push((id, true));
        match text(node, "kind")? {
            "record" => {
                for field in list(node, "fields")? {
                    stack.push((text(field, "typeRef")?, false));
                }
            }
            "scalar" => {}
            other => {
                return Err(Failure::Unsupported(format!(
                    "unsupported columnar type {other}"
                )))
            }
        }
    }
    Ok(())
}

#[implements("FR-151-AC-6")]
pub(super) fn tabular(
    req: &Request<'_>,
    definitions: &[Value],
    selected: &Value,
) -> Result<Output> {
    let types = definitions
        .iter()
        .map(|v| Ok((text(v, "identity")?, v)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    check_graph(req.export, &types)?;
    if req.format != "arrow" {
        return Err(Failure::Unsupported(format!(
            "{} writer unavailable",
            req.format
        )));
    }
    let mut fields = vec![];
    for field in list(selected, "fields")? {
        let identity = text(field, "identity")?;
        let Some(name) = req.fields.get(identity) else {
            continue;
        };
        if field["multiplicity"]["upper"] != 1 || field["presence"] != "required" {
            return Err(Failure::Unsupported(
                "only singular required columns have a flat mapping".into(),
            ));
        }
        let scalar = &types
            .get(text(field, "typeRef")?)
            .ok_or_else(|| invalid("unresolved column type"))?["scalar"];
        let kind = match scalar.as_str() {
            Some("string") => "Utf8",
            Some("boolean") => "Bool",
            Some("float64") => "Float64",
            Some("float32") => "Float32",
            _ => {
                return Err(Failure::Unsupported(format!(
                    "no exact Arrow column for {identity}"
                )))
            }
        };
        fields.push(
            json!({"name":name,"type":kind,"nullable":field["nullable"],"identity":identity}),
        );
    }
    let expected = json!({"fields":fields,"export":req.export});
    if req.fixture["schema"] != expected {
        return Err(invalid("Arrow compatibility fixture differs from source"));
    }
    let scratch = tempfile::tempdir()?;
    let evidence = super::sdk::invoke(scratch.path(), "arrow", &expected)?;
    if evidence != expected {
        return Err(invalid("Arrow read-back differs from source"));
    }
    let mut out = Output::new(
        "schema.arrow",
        std::fs::read(scratch.path().join("schema.arrow"))?,
        json!({"apache-arrow":"21.2.0"}),
    );
    out.evidence = evidence;
    Ok(out)
}

#[implements("FR-151-AC-8")]
pub(super) fn avro(
    req: &Request<'_>,
    selected: &Value,
    definitions: &[Value],
    ir: &agent_ix_semantic_ir::json::Json,
) -> Result<Output> {
    use apache_avro::{schema_compatibility::SchemaCompatibility, types::Value as Datum, Schema};
    if req.raw["profile"]["authority"] != "compatibility-bridge" {
        return Err(invalid("Avro requires compatibility-bridge authority"));
    }
    let fixture = req.fixture;
    let record = fixture["record"]
        .as_object()
        .ok_or_else(|| invalid("expected an Avro source record"))?;
    let source_fields = list(selected, "fields")?;
    if record
        .keys()
        .any(|key| !source_fields.iter().any(|f| f["name"] == *key))
    {
        return Err(invalid("unmapped extra field in Avro source record"));
    }
    // Check the whole source, including fields explicitly omitted from this view.
    let schemas = crate::json_schema::project(ir);
    let schema = schemas
        .files
        .iter()
        .find(|f| f.semantic_identities == [req.export])
        .ok_or_else(|| invalid("no validating schema for Avro source"))?;
    let siblings = schemas
        .files
        .iter()
        .filter(|f| f.media_type == "application/schema+json" && f.path != schema.path)
        .map(|f| f.text.as_str())
        .collect::<Vec<_>>();
    let validator = crate::embedded_schema::validator(&schema.text, &siblings).map_err(invalid)?;
    validator.validate(&fixture["record"]).map_err(|e| {
        invalid(format!(
            "invalid Avro source record at {}: {e}",
            e.instance_path()
        ))
    })?;
    let writer = Schema::parse(&fixture["writer"]).map_err(|e| invalid(e.to_string()))?;
    let reader = Schema::parse(&fixture["reader"]).map_err(|e| invalid(e.to_string()))?;
    SchemaCompatibility::can_read(&writer, &reader).map_err(|e| invalid(e.to_string()))?;
    let mut fields = Vec::new();
    let mut preserved = Vec::new();
    for field in source_fields {
        let Some(name) = req.fields.get(text(field, "identity")?) else {
            continue;
        };
        if field["multiplicity"]["upper"] != 1 || field["presence"] != "required" {
            return Err(invalid("Avro mapping requires singular required fields"));
        }
        let value = &fixture["record"][text(field, "name")?];
        let definition = definitions
            .iter()
            .find(|d| d["identity"] == field["typeRef"])
            .ok_or_else(|| invalid("unresolved field"))?;
        let datum = match text(definition, "scalar")? {
            "string" if value.is_string() => Datum::from(value.clone()),
            "boolean" if value.is_boolean() => Datum::from(value.clone()),
            "integer" if value.is_i64() => Datum::from(value.clone()),
            _ => return Err(invalid(format!("unsupported Avro value for {name}"))),
        };
        fields.push((name.to_string(), datum));
        preserved.push((*name, value));
    }
    let datum = Datum::Record(fields)
        .resolve(&writer)
        .map_err(|e| invalid(e.to_string()))?;
    let encoded = apache_avro::to_avro_datum(&writer, datum).map_err(|e| invalid(e.to_string()))?;
    let decoded = apache_avro::from_avro_datum(&writer, &mut encoded.as_slice(), Some(&reader))
        .map_err(|e| invalid(e.to_string()))?;
    let actual = Value::try_from(decoded).map_err(|e| invalid(e.to_string()))?;
    if preserved
        .iter()
        .any(|(name, value)| actual.get(*name) != Some(*value))
    {
        return Err(invalid("Avro codec dropped or changed mapped data"));
    }
    if actual != fixture["expected"] {
        return Err(invalid(
            "Avro reader result differs from compatibility fixture",
        ));
    }
    let mut out = Output::new("record.datum", encoded, json!({"apache-avro":"0.20.0"}));
    out.evidence = json!({"writer":fixture["writer"],"reader":fixture["reader"],"decoded":actual});
    Ok(out)
}
