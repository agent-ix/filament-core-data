//! Offline module declaration binding and native consumer qualification.
use agent_ix_semantic_compiler::frontend::module::Module;
use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[cfg(feature = "module-qualification")]
#[path = "module_records/qualification.rs"]
mod qualification;

fn lower(entries: Value, docs: &BTreeMap<String, Value>) -> Result<Value, String> {
    let manifest =
        json!({"semantic":{"package":"example/widget"},"version":"1.0.0","object_types":entries})
            .to_string();
    Module {
        manifest: &manifest,
        documents: docs,
        imports: &[],
    }
    .lower()
    .map(|d| d.ir)
}

#[trace("TC-1960", "FR-155-AC-3")]
#[test]
fn inline_and_relative_bindings_match() {
    let schema =
        json!({"type":"object","properties":{"label":{"type":"string"}},"required":["label"]});
    let docs = BTreeMap::from([("schemas/item.json".to_string(), schema.clone())]);
    let shape = |source: Value| {
        let ir = lower(json!([{"name":"item","data_schema":source}]), &docs).unwrap();
        let mut field = ir["types"][0]["fields"][0].clone();
        field.as_object_mut().unwrap().remove("origin");
        field
    };
    let field = shape(schema);
    assert_eq!(field["presence"], "required");
    assert_eq!(field["typeRef"], "ix://filament/native/String");
    assert_eq!(field, shape(json!({"schema":"schemas/item.json"})));
}

#[trace("TC-1961", "FR-155-AC-3")]
#[test]
fn ambiguous_or_missing_binding_is_a_located_error() {
    let valid = json!({"name":"item","data_schema":{"type":"object","properties":{"label":{"type":"string"}}}});
    for (entries, message) in [
        (
            json!([{"name":"item","data_schema":{"schema":"../secret.json"}}]),
            "invalid module-relative",
        ),
        (
            json!([{"name":"item","data_schema":{"schema":"missing.json"}}]),
            "missing schema",
        ),
        (
            json!([{"name":"item","data_schema":{"type":"object","properties":{"label":{"$ref":"https://invalid.example/foo.json"}}}}]),
            "unresolved schema",
        ),
        (json!([{"name":"item"}]), "missing data schema"),
        (json!([valid, valid]), "duplicate native name"),
        (
            json!([{"name":"item","data_schema":{"type":"object","properties":{"label":{"type":"string"}},"allOf":[{"$ref":"https://invalid.example/extra.json"}]}}]),
            "unresolved schema",
        ),
        (
            json!([{"name":"item","data_schema":{"type":"object","properties":{"label":{"oneOf":[{"type":"string"},{"type":"integer"}]}}}}]),
            "expected closed adjacent union",
        ),
        (
            json!([{"name":"item","data_schema":{}}]),
            "expected a record",
        ),
    ] {
        let error = lower(entries, &BTreeMap::new()).unwrap_err();
        assert!(
            error.contains("manifest.yaml/object_types/")
                && error.contains("item")
                && error.contains(message),
            "{error}"
        );
    }
    let schema = json!({"$id":"https://invalid.example/dup.json"});
    let docs = BTreeMap::from([("a.json".into(), schema.clone()), ("b.json".into(), schema)]);
    assert!(lower(json!([valid]), &docs)
        .unwrap_err()
        .contains("duplicate schema identifier https://invalid.example/dup.json"));
}
