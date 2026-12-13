//! The located carrier selects new schemas without changing Quire's legacy resolution.

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use agent_ix_semantic_schema::{RELATION_CARRIER_SCHEMAS, SEMANTIC_CORE_SCHEMAS};
use ix_trace_rs::trace;
use quire_rs::semantic::{
    compile_documents, compile_module_schema, extract_semantic, RequiredSections, SemanticContext,
};
use serde_json::{json, Value};

const LOCATED_ID: &str = "https://schemas.agent-ix.org/semantic-core/0.5.0/RelationDecl.json";

fn carrier_documents() -> BTreeMap<String, Value> {
    SEMANTIC_CORE_SCHEMAS
        .iter()
        .chain(RELATION_CARRIER_SCHEMAS)
        .map(|(_, source)| {
            let schema: Value = serde_json::from_str(source).expect("embedded schema");
            (
                schema["$id"].as_str().expect("schema id").to_owned(),
                schema,
            )
        })
        .collect()
}

fn legacy_relation() -> Value {
    let module = serde_json::from_value(json!({
        "contract_version": "1.0.0",
        "package": "agent-ix/spec-objects-business",
        "exports": ["aggregate_root", "entity"],
        "imports": {},
        "targets": [],
        "compatibility_posture": "explicit",
        "legacy_forms": "refuse",
        "mappings": ["relationships"]
    }))
    .expect("semantic module");
    let index = serde_json::from_value(json!({
        "package": "agent-ix/orders",
        "artifacts": [{"id": "FR-001", "object": "entity", "operations": []}]
    }))
    .expect("bundle index");
    let vocabulary = serde_json::from_value(json!({
        "objectType": "aggregate_root",
        "edgeTypes": {"aggregates": {"category": "structural", "composite": true}},
        "allowedLinks": {"aggregate_root": {"aggregates": ["entity"]}}
    }))
    .expect("relationship vocabulary");
    let context = SemanticContext::new(module, "spec/functional/AR_001-order-aggregate.md", index)
        .with_source_identity("ix://agent-ix/orders/spec")
        .with_relation_vocabulary(vocabulary);
    let record = extract_semantic(
        "## Relationships\n\n| Name | Verb | Target | Multiplicity |\n\
         | --- | --- | --- | --- |\n| order | aggregates | FR-001 | 1 |\n",
        &context,
        &RequiredSections::default(),
    );
    let relations = record.relations.expect("legacy relations");
    let [relation] = relations.as_slice() else {
        panic!("expected one legacy relation: {relations:?}");
    };
    serde_json::to_value(relation).expect("serialized extracted carrier")
}

#[test]
#[trace("TC-1933", "FR-031-AC-10", "FR-031-AC-11")]
fn tc_1933_selected_relation_carrier_requires_the_name_both_bounds_and_full_span() {
    let documents = carrier_documents();
    let validator = compile_documents(&documents[LOCATED_ID], &documents).expect("carrier closure");
    let mut located = legacy_relation();
    assert!(!validator.is_valid(&located));
    located["name"] = json!("_");
    located["sourceMultiplicity"] = json!({"lower": 0, "ordered": false, "unique": false});
    located["sourceSpan"] = json!({
        "sourceIdentity": "ix://agent-ix/orders/spec",
        "path": "spec/functional/AR_001-order-aggregate.md",
        "startLine": 28,
        "startColumn": 1,
        "endLine": 28,
        "endColumn": 38
    });
    assert!(validator.is_valid(&located), "{located}");

    for key in ["name", "sourceMultiplicity", "multiplicity", "sourceSpan"] {
        let mut missing = located.clone();
        missing.as_object_mut().expect("relation").remove(key);
        assert!(!validator.is_valid(&missing), "accepted absent {key}");
    }
    for key in [
        "sourceIdentity",
        "path",
        "startLine",
        "startColumn",
        "endLine",
        "endColumn",
    ] {
        let mut missing = located.clone();
        missing["sourceSpan"]
            .as_object_mut()
            .expect("span")
            .remove(key);
        assert!(!validator.is_valid(&missing), "accepted absent {key}");
    }
    for key in ["sourceMultiplicity", "multiplicity"] {
        let mut invalid = located.clone();
        invalid[key]["lower"] = json!(-1);
        assert!(!validator.is_valid(&invalid), "accepted negative {key}");
        invalid[key] = json!({"lower": 0, "upper": "one", "ordered": false, "unique": false});
        assert!(!validator.is_valid(&invalid), "accepted nonnumeric {key}");
    }
    located["sourceMultiplicity"]["upper"] = json!(2);
    located["multiplicity"]
        .as_object_mut()
        .expect("bound")
        .remove("upper");
    assert!(validator.is_valid(&located), "{located}");
}

#[test]
#[trace("TC-1933", "FR-031-AC-11")]
fn tc_1933_quire_default_schemas_resolve_legacy_relations_and_aggregate_members() {
    let module = std::env::var_os("FCD_BUSINESS_MODULE_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(common::business_module);
    let schemas = module.join("schemas");
    let aggregate: Value = serde_json::from_slice(
        &fs::read(schemas.join("AggregateRoot.json")).expect("aggregate schema"),
    )
    .expect("aggregate JSON");
    let (base, _) = aggregate["$id"]
        .as_str()
        .expect("schema id")
        .rsplit_once('/')
        .expect("schema base");
    let siblings = |name: &str| {
        let path = schemas.join(name);
        path.is_file().then(|| {
            let bytes = fs::read(path).map_err(|e| e.to_string())?;
            serde_json::from_slice(&bytes).map_err(|e| e.to_string())
        })
    };
    let validator = compile_module_schema(&aggregate, &siblings, &format!("{base}/"))
        .expect("old Quire resolves the module schema and its embedded references");
    let relation = legacy_relation();
    let record = json!({
        "fields": [{
            "name": "id",
            "identity": true,
            "type": {
                "target": {"kind": "KernelScalar", "value": "UUID"},
                "multiplicity": {"lower": 1, "upper": 1, "ordered": false, "unique": false}
            }
        }],
        "clauses": [{"language": "ocl", "clauseId": "single_root"}],
        "relations": [relation],
        "members": [relation]
    });
    let errors: Vec<_> = validator
        .iter_errors(&record)
        .map(|error| error.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?}");
}
