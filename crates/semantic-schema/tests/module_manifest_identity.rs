//! V2 module manifest package identity schema coverage.

use agent_ix_semantic_schema::{COMMON, MODULE_MANIFEST};
use ix_trace_rs::trace;
use jsonschema::{Draft, Registry};
use serde_json::{json, Value};

const BASE: &str = "https://schemas.agent-ix.org/filament-core-data/v2/";

fn validator() -> jsonschema::Validator {
    let common: Value = serde_json::from_str(COMMON).expect("common schema JSON");
    let module: Value = serde_json::from_str(MODULE_MANIFEST).expect("module schema JSON");
    let registry = Registry::new()
        .add(
            format!("{BASE}common.schema.json"),
            Draft::Draft202012.create_resource(common),
        )
        .expect("common schema registration")
        .add(
            format!("{BASE}module-manifest.schema.json"),
            Draft::Draft202012.create_resource(module.clone()),
        )
        .expect("module schema registration")
        .prepare()
        .expect("schema registry preparation");
    jsonschema::draft202012::options()
        .with_registry(&registry)
        .build(&module)
        .expect("module manifest validator")
}

fn manifest(import: &str, import_type: &str) -> Value {
    json!({
        "manifest_version": "1.0.0",
        "name": "identity-test",
        "version": "1.0.0",
        "semantic": {
            "contract_version": "1.0.0",
            "package": "example/qsl-5114/hanoi",
            "imports": {import: "1.0.0"},
            "import_types": {import_type: ["State"]}
        }
    })
}

#[test]
#[trace("TC-2693", "FR-021-AC-8")]
fn embedded_manifest_accepts_hierarchical_import_keys() {
    assert!(validator().is_valid(&manifest(
        "example/qsl-5114/other",
        "example/qsl-5114/types"
    )));
}

#[test]
#[trace("TC-2694", "FR-021-AC-8")]
fn embedded_manifest_rejects_malformed_import_and_import_type_keys() {
    let validator = validator();
    let bad_import = manifest("example//other", "example/qsl-5114/types");
    let errors: Vec<_> = validator.iter_errors(&bad_import).collect();
    assert!(errors.iter().any(|error| {
        error.instance_path().to_string() == "/semantic/imports"
    }));
    let bad_import_type = manifest("example/qsl-5114/other", "example//types");
    let errors: Vec<_> = validator.iter_errors(&bad_import_type).collect();
    assert!(errors.iter().any(|error| {
        error.instance_path().to_string() == "/semantic/import_types"
    }));
}
