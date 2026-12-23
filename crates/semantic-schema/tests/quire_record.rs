//! FR-150. Exercise the contracts through the same offline API as Quire.
#![cfg(feature = "release-tools")]

use agent_ix_semantic_schema::{
    CORE_RECORD, CORE_RECORD_V1_0, ENTERPRISE_PROFILE, ENTERPRISE_PROFILE_V2, MODULE_MANIFEST,
};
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
#[trace("TC-1922", "FR-150-AC-1")]
fn tc_1922_quire_record_asserts_formats_and_keeps_local_fields_open() {
    let validate = validator(CORE_RECORD);
    assert!(validate.is_valid(&json!({"type":"Decision"})));
    let valid = json!({
        "type":"Decision", "id":"D-1", "title":"Choice", "status":"draft",
        "classification":"domain-defined", "uuid":"d10f5228-56e9-4c87-9376-dfa9d7cfbe88",
        "updated":"2024-02-29", "domain":{"count":3}
    });
    assert!(validate.is_valid(&valid));
    for invalid in [json!({}), json!({"type":""}), json!([])] {
        assert!(!validate.is_valid(&invalid), "{invalid}");
    }
    for key in [
        "type",
        "id",
        "title",
        "classification",
        "status",
        "uuid",
        "updated",
    ] {
        for value in [json!(false), json!(null), json!(42), json!(["a"])] {
            let mut invalid = valid.clone();
            invalid[key] = value;
            assert!(!validate.is_valid(&invalid), "{invalid}");
        }
    }
    for (key, value) in [
        ("uuid", "bad"),
        ("updated", "2023-02-29"),
        ("updated", "2024-03-15T00:00:00Z"),
    ] {
        let mut invalid = valid.clone();
        invalid[key] = json!(value);
        assert!(!validate.is_valid(&invalid), "{invalid}");
    }
}

#[test]
#[trace("TC-1923", "FR-150-AC-2")]
fn tc_1923_edges_distinguish_an_omitted_verb_from_an_invalid_one() {
    let validate = validator(CORE_RECORD);
    let accepts =
        |edges: Value| validate.is_valid(&json!({"type":"Decision","relationships":edges}));
    assert!(accepts(json!([])));
    assert!(accepts(
        json!([{"target":"D-1"},{"target":"D-2","type":"refines","note":"local"}])
    ));
    for invalid in [
        json!(null),
        json!({}),
        json!([42]),
        json!([{}]),
        json!([{"type":"refines"}]),
    ] {
        assert!(!accepts(invalid.clone()), "{invalid}");
    }
    for key in ["type", "target"] {
        for invalid in [json!(""), json!(false), json!(null), json!(42)] {
            let mut edge = json!({"target":"D-1"});
            edge[key] = invalid;
            assert!(!accepts(json!([edge])), "{edge}");
        }
    }
}

#[test]
#[trace("TC-2630", "FR-150-AC-6")]
fn tc_2630_owner_is_a_name_a_reference_or_an_owner_with_a_steward() {
    let validate = validator(CORE_RECORD);
    let accepts = |owner: &Value| validate.is_valid(&json!({"type":"Decision","owner":owner}));
    for owner in [
        json!("ada"),
        json!("Ada Example, platform team"),
        json!("TEAM-1"),
        json!("ix://example/records/TEAM-1"),
        json!({"owner":"TEAM-1"}),
        json!({"owner":"TEAM-1","steward":"ada"}),
        json!({"owner":"TEAM-1","steward":"ada","since":"2024-02-29"}),
    ] {
        assert!(accepts(&owner), "{owner}");
    }
    for owner in [
        json!(""),
        json!(null),
        json!(false),
        json!(42),
        json!([]),
        json!(["ada"]),
        json!({}),
        json!({"steward":"ada"}),
    ] {
        assert!(!accepts(&owner), "{owner}");
    }
    for key in ["owner", "steward"] {
        for invalid in [json!(""), json!(null), json!(42), json!(["ada"]), json!({})] {
            let mut owner = json!({"owner":"TEAM-1","steward":"ada"});
            owner[key] = invalid;
            assert!(!accepts(&owner), "{owner}");
        }
    }
}

#[test]
#[trace("TC-2631", "FR-150-AC-7")]
fn tc_2631_sourcing_closes_the_state_and_requires_a_source_when_sourced() {
    let validate = validator(CORE_RECORD);
    let accepts =
        |sourcing: &Value| validate.is_valid(&json!({"type":"Decision","sourcing":sourcing}));
    assert!(!accepts(&json!({"state":"sourced"})));
    for state in ["proposed", "confirmed"] {
        assert!(accepts(&json!({"state":state})), "{state}");
    }
    for state in ["sourced", "proposed", "confirmed"] {
        for source in ["DOC-1", "https://example.org/policy", "Example Act, s. 4"] {
            let sourcing = json!({"state":state,"source":source,"note":"local"});
            assert!(accepts(&sourcing), "{sourcing}");
        }
        for source in [json!(""), json!(null), json!(42), json!(["DOC-1"])] {
            let sourcing = json!({"state":state,"source":source});
            assert!(!accepts(&sourcing), "{sourcing}");
        }
    }
    for invalid in [
        json!({}),
        json!({"source":"DOC-1"}),
        json!({"state":"Sourced","source":"DOC-1"}),
        json!({"state":"assumed","source":"DOC-1"}),
        json!({"state":null,"source":"DOC-1"}),
        json!({"state":["sourced"],"source":"DOC-1"}),
        json!("confirmed"),
        json!(["confirmed"]),
        json!(null),
        json!(true),
    ] {
        assert!(!accepts(&invalid), "{invalid}");
    }
}

#[test]
#[trace("TC-2632", "FR-150-AC-8")]
fn tc_2632_the_retained_contract_differs_only_by_the_new_members() {
    let old: Value = serde_json::from_str(CORE_RECORD_V1_0).unwrap();
    let mut current: Value = serde_json::from_str(CORE_RECORD).unwrap();
    let members = current["properties"].as_object_mut().unwrap();
    for added in ["owner", "sourcing"] {
        assert!(old["properties"].get(added).is_none(), "{added}");
        assert!(members.remove(added).is_some(), "{added}");
    }
    assert_eq!(current["properties"], old["properties"]);
    for keyword in [
        "type",
        "required",
        "additionalProperties",
        "unevaluatedProperties",
    ] {
        assert_eq!(current.get(keyword), old.get(keyword), "{keyword}");
    }
    let record = json!({"type":"Decision","owner":["ada"],"sourcing":"confirmed"});
    assert!(validator(CORE_RECORD_V1_0).is_valid(&record));
    assert!(!validator(CORE_RECORD).is_valid(&record));
}

#[test]
#[trace("TC-1924", "FR-150-AC-3")]
fn tc_1924_enterprise_profile_is_domain_owned_and_exact() {
    let profile: Value = serde_json::from_str(ENTERPRISE_PROFILE).unwrap();
    assert_eq!(
        profile,
        json!({
            "owner":"agent-ix/spec-objects-enterprise", "id":"enterprise", "version":"1.0.0",
            "classification":["staff", "leadership"]
        })
    );
    let profile: Value = serde_json::from_str(ENTERPRISE_PROFILE_V2).unwrap();
    assert_eq!(
        profile,
        json!({
            "owner":"agent-ix/spec-objects-enterprise", "id":"enterprise", "version":"2.0.0",
            "classification":["public", "internal", "confidential", "restricted"]
        })
    );
}

#[test]
#[trace("TC-1902", "FR-149-AC-5", "FR-150-AC-3")]
fn tc_1902_offline_manifest_accepts_a_profile_and_python_implements_together() {
    let validate = validator(MODULE_MANIFEST);
    let mut module = json!({
        "manifest_version":"1.0.0", "name":"product-strategy", "version":"0.2.0",
        "core_record":{
            "version":"1.0.0",
            "profile":{"owner":"agent-ix/spec-objects-enterprise","id":"enterprise","version":"1.0.0"}
        },
        "traceability":{"trace_tags":{"implements":[{
            "name":"python-implements-decorator", "language":"python",
            "syntax":"python_decorator", "pattern":"(x)"
        }]}}
    });
    validate
        .validate(&module)
        .expect("profile and matching decorator");
    module["traceability"]["trace_tags"]["implements"][0]["language"] = json!("rust");
    assert!(
        !validate.is_valid(&module),
        "Rust cannot use a Python decorator"
    );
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
