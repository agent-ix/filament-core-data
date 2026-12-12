//! FR-150. Exercise the contracts through the same offline API as Quire.
#![cfg(feature = "release-tools")]

use agent_ix_semantic_schema::MODULE_MANIFEST;
use ix_trace_rs::trace;
use serde_json::{json, Value};

fn validator(schema: &str) -> jsonschema::Validator {
    let schema: Value = serde_json::from_str(schema).unwrap();
    jsonschema::draft202012::options()
        .should_validate_formats(true)
        .build(&schema)
        .unwrap()
}

#[test]
#[trace("TC-1924", "FR-150-AC-3")]
fn tc_1924_manifest_accepts_optional_exact_pins_only() {
    let validate = validator(MODULE_MANIFEST);
    let mut module = json!({"manifest_version":"1.0.0", "name":"sample", "version":"2.0.0"});
    assert!(validate.is_valid(&module));
    module["core_record"] = json!({
        "version":"1.0.0",
        "profile":{"owner":"agent-ix/spec-objects-enterprise", "id":"enterprise", "version":"1.0.0"}
    });
    validate
        .validate(&module)
        .expect("manifest accepts the exact record and profile pin");
    for path in ["/core_record", "/core_record/profile"] {
        let object = module.pointer(path).unwrap().as_object().unwrap();
        for key in object.keys() {
            let mut missing = module.clone();
            missing
                .pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key);
            assert!(!validate.is_valid(&missing), "missing {path}/{key}");
            for invalid in [json!(" "), json!(null), json!(123)] {
                let mut changed = module.clone();
                changed.pointer_mut(path).unwrap()[key] = invalid;
                assert!(!validate.is_valid(&changed), "{changed}");
            }
        }
        let mut changed = module.clone();
        changed.pointer_mut(path).unwrap()["extra"] = json!(true);
        assert!(!validate.is_valid(&changed), "{changed}");
        for version in ["^1.0.0", "1.x", "01.0.0", "latest", "1.0.0-beta"] {
            let mut changed = module.clone();
            changed.pointer_mut(path).unwrap()["version"] = json!(version);
            assert!(!validate.is_valid(&changed), "{changed}");
        }
    }
}
