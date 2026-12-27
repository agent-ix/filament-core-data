//! Offline module declaration binding and native consumer qualification.
use agent_ix_semantic_compiler::frontend::module::Module;
use agent_ix_semantic_schema::{
    SEMANTIC_CORE_SCHEMAS_0_4_1, SEMANTIC_CORE_SCHEMAS_0_4_4, SEMANTIC_CORE_SCHEMAS_0_4_5,
    SEMANTIC_CORE_SCHEMAS_0_4_6,
};
use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

fn lower(entries: Value, docs: &BTreeMap<String, Value>) -> Result<Value, String> {
    let manifest =
        json!({"semantic":{"package":"example/widget"},"version":"1.0.0","object_types":entries})
            .to_string();
    Module {
        manifest: &manifest,
        release: "1.0.0",
        documents: docs,
        imports: &[],
    }
    .lower()
    .map(|d| d.ir)
}

fn write_schema_set(root: &Path, schemas: &[(&str, &str)]) {
    fs::create_dir_all(root).unwrap();
    for (name, source) in schemas {
        fs::write(root.join(name), source).unwrap();
    }
}

fn write_module(root: &Path, reference: &str) {
    fs::create_dir_all(root.join("schemas")).unwrap();
    fs::write(
        root.join("manifest.yaml"),
        json!({
            "semantic": {"package": "example/widget"},
            "version": "1.0.0",
            "object_types": [{"name": "item", "data_schema": {"schema": "schemas/item.json"}}]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        root.join("schemas/item.json"),
        json!({
            "$id": "https://example.invalid/Item.json",
            "type": "object",
            "properties": {"constraint": {"$ref": reference}},
            "required": []
        })
        .to_string(),
    )
    .unwrap();
}

fn run_declarations(module: &Path, provider: &Path) -> std::process::Output {
    std::process::Command::new(env!("CARGO_BIN_EXE_module-declarations"))
        .arg(module)
        .args(["--release-version", "1.0.0"])
        .arg(provider)
        .output()
        .unwrap()
}

#[trace("FR-190-AC-18")]
#[test]
fn module_declarations_resolves_versioned_core_documents_offline() {
    const CORE: &str = "https://schemas.agent-ix.org/semantic-core/";
    let scratch = tempfile::tempdir().unwrap();
    let candidate = scratch.path().join("candidate-0.4.6");
    write_schema_set(&candidate, SEMANTIC_CORE_SCHEMAS_0_4_6);
    let legacy = scratch.path().join("published-0.4.5");
    write_schema_set(&legacy, SEMANTIC_CORE_SCHEMAS_0_4_5);
    let previous = scratch.path().join("published-0.4.4");
    write_schema_set(&previous, SEMANTIC_CORE_SCHEMAS_0_4_4);
    let oldest = scratch.path().join("published-0.4.1");
    write_schema_set(&oldest, SEMANTIC_CORE_SCHEMAS_0_4_1);

    let current_module = scratch.path().join("current-module");
    let current_reference = format!("{CORE}0.4.6/NotEnumValuesConstraint.json");
    write_module(&current_module, &current_reference);
    let current = run_declarations(&current_module, &candidate);
    assert!(
        current.status.success(),
        "{}",
        String::from_utf8_lossy(&current.stderr)
    );
    let current_ir: Value = serde_json::from_slice(&current.stdout).unwrap();
    assert!(current_ir["providers"]
        .as_object()
        .expect("resolved provider map")
        .values()
        .any(|provider| provider.as_str() == Some(&current_reference)));

    let absent_module = scratch.path().join("absent-module");
    let absent_reference = format!("{CORE}0.4.5/NotEnumValuesConstraint.json");
    write_module(&absent_module, &absent_reference);
    let absent = run_declarations(&absent_module, &legacy);
    let absent_error = String::from_utf8_lossy(&absent.stderr);
    assert!(
        !absent.status.success() && absent.stdout.is_empty(),
        "unexpected output: {}",
        String::from_utf8_lossy(&absent.stdout)
    );
    assert!(
        absent_error.contains(&format!("unresolved schema {absent_reference}")),
        "{absent_error}"
    );

    let legacy_module = scratch.path().join("legacy-module");
    let legacy_reference = format!("{CORE}0.4.5/FieldDecl.json");
    write_module(&legacy_module, &legacy_reference);
    let released = run_declarations(&legacy_module, &legacy);
    assert!(
        released.status.success(),
        "{}",
        String::from_utf8_lossy(&released.stderr)
    );
    let legacy_ir: Value = serde_json::from_slice(&released.stdout).unwrap();
    assert!(legacy_ir["providers"]
        .as_object()
        .expect("resolved legacy provider map")
        .values()
        .any(|provider| provider.as_str() == Some(&legacy_reference)));

    let previous_module = scratch.path().join("previous-module");
    let previous_reference = format!("{CORE}0.4.4/ClauseRef.json");
    write_module(&previous_module, &previous_reference);
    let released_previous = run_declarations(&previous_module, &previous);
    assert!(
        released_previous.status.success(),
        "{}",
        String::from_utf8_lossy(&released_previous.stderr)
    );
    let previous_ir: Value = serde_json::from_slice(&released_previous.stdout).unwrap();
    assert!(previous_ir["providers"]
        .as_object()
        .expect("resolved 0.4.4 provider map")
        .values()
        .any(|provider| provider.as_str() == Some(&previous_reference)));

    let previous_absent_module = scratch.path().join("previous-absent-module");
    let previous_absent_reference = format!("{CORE}0.4.4/NotEnumValuesConstraint.json");
    write_module(&previous_absent_module, &previous_absent_reference);
    let previous_absent = run_declarations(&previous_absent_module, &previous);
    let previous_absent_error = String::from_utf8_lossy(&previous_absent.stderr);
    assert!(
        !previous_absent.status.success() && previous_absent.stdout.is_empty(),
        "unexpected output: {}",
        String::from_utf8_lossy(&previous_absent.stdout)
    );
    assert!(
        previous_absent_error.contains(&format!("unresolved schema {previous_absent_reference}")),
        "{previous_absent_error}"
    );

    let oldest_module = scratch.path().join("oldest-module");
    let oldest_reference = format!("{CORE}0.4.1/FieldDecl.json");
    write_module(&oldest_module, &oldest_reference);
    let released_oldest = run_declarations(&oldest_module, &oldest);
    assert!(
        released_oldest.status.success(),
        "{}",
        String::from_utf8_lossy(&released_oldest.stderr)
    );
    let oldest_ir: Value = serde_json::from_slice(&released_oldest.stdout).unwrap();
    assert!(oldest_ir["providers"]
        .as_object()
        .expect("resolved 0.4.1 provider map")
        .values()
        .any(|provider| provider.as_str() == Some(&oldest_reference)));

    let oldest_absent_module = scratch.path().join("oldest-absent-module");
    let oldest_absent_reference = format!("{CORE}0.4.1/NotEnumValuesConstraint.json");
    write_module(&oldest_absent_module, &oldest_absent_reference);
    let oldest_absent = run_declarations(&oldest_absent_module, &oldest);
    let oldest_absent_error = String::from_utf8_lossy(&oldest_absent.stderr);
    assert!(
        !oldest_absent.status.success() && oldest_absent.stdout.is_empty(),
        "unexpected output: {}",
        String::from_utf8_lossy(&oldest_absent.stdout)
    );
    assert!(
        oldest_absent_error.contains(&format!("unresolved schema {oldest_absent_reference}")),
        "{oldest_absent_error}"
    );

    let crossed_module = scratch.path().join("crossed-module");
    write_module(&crossed_module, &legacy_reference);
    let crossed = run_declarations(&crossed_module, &candidate);
    let crossed_error = String::from_utf8_lossy(&crossed.stderr);
    assert!(
        !crossed.status.success() && crossed_error.contains(&legacy_reference),
        "{crossed_error}"
    );

    let crossed_oldest_module = scratch.path().join("crossed-oldest-module");
    write_module(&crossed_oldest_module, &oldest_reference);
    let crossed_oldest = run_declarations(&crossed_oldest_module, &legacy);
    let crossed_oldest_error = String::from_utf8_lossy(&crossed_oldest.stderr);
    assert!(
        !crossed_oldest.status.success() && crossed_oldest_error.contains(&oldest_reference),
        "{crossed_oldest_error}"
    );

    let crossed_previous_module = scratch.path().join("crossed-previous-module");
    write_module(&crossed_previous_module, &previous_reference);
    let crossed_previous = run_declarations(&crossed_previous_module, &oldest);
    let crossed_previous_error = String::from_utf8_lossy(&crossed_previous.stderr);
    assert!(
        !crossed_previous.status.success() && crossed_previous_error.contains(&previous_reference),
        "{crossed_previous_error}"
    );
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
    let error = lower(json!([valid]), &docs).unwrap_err();
    assert!(
        error.contains("duplicate schema identifier https://invalid.example/dup.json")
            && error.contains("a.json/$id")
            && error.contains("b.json/$id"),
        "{error}"
    );
}

#[trace("TC-1960", "TC-1961", "FR-155-AC-3")]
#[test]
fn inline_and_provider_fields_preserve_bounds_and_reject_competing_shapes() {
    let url = "https://invalid.example/Value.json";
    let field = |shape: Value, via_ref: bool| {
        let mut provider = shape.clone();
        provider["$id"] = json!(url);
        let docs = BTreeMap::from([("schemas/Value.json".into(), provider)]);
        let property = if via_ref { json!({"$ref":url}) } else { shape };
        lower(
            json!([{"name":"item","data_schema":{"type":"object","properties":{"amount":property}}}]),
            &docs,
        )
    };
    for via_ref in [false, true] {
        let ir = field(
            json!({"type":"number","minimum":1.5,"maximum":8.75}),
            via_ref,
        )
        .unwrap();
        let types = ir["types"].as_array().unwrap();
        let reference = &types
            .iter()
            .find(|t| t["displayName"] == "ObjectItem")
            .unwrap()["fields"][0]["typeRef"];
        let scalar = types.iter().find(|t| t["identity"] == *reference).unwrap();
        assert_eq!(scalar["scalar"], "float64");
        let constraints = &scalar["constraints"];
        assert_eq!(constraints[0]["keyword"], "min");
        assert_eq!(constraints[0]["operands"]["value"], 1.5);
        assert_eq!(constraints[1]["keyword"], "max");
        assert_eq!(constraints[1]["operands"]["value"], 8.75);
        for kind in ["string", "number", "boolean", "object", "array"] {
            let error = field(
                json!({"type":kind,"oneOf":[{"type":"boolean"},{"type":"string"}]}),
                via_ref,
            )
            .unwrap_err();
            assert!(
                error.contains("ambiguous schema")
                    && error.contains("oneOf")
                    && error.contains("amount"),
                "{error}"
            );
        }
    }
    let error = field(json!({"$ref":url,"type":"number"}), false).unwrap_err();
    assert!(
        error.contains("ambiguous schema") && error.contains("$ref"),
        "{error}"
    );
    let error=lower(json!([{"name":"item","data_schema":{"type":"object","properties":{"amount":{"type":"number"}},"oneOf":[{},{}]}}]),&BTreeMap::new()).unwrap_err();
    assert!(
        error.contains("ambiguous schema") && error.contains("oneOf") && error.contains("item"),
        "{error}"
    );
}

#[trace("TC-2610", "FR-155-AC-10")]
#[test]
fn the_release_version_is_the_package_version() {
    let module = tempfile::tempdir().unwrap();
    std::fs::create_dir(module.path().join("schemas")).unwrap();
    std::fs::write(
        module.path().join("manifest.yaml"),
        json!({"semantic":{"package":"example/widget"},"version":"0.12.0","object_types":[
            {"name":"item","data_schema":{"type":"object","properties":{"label":{"type":"string"}}}}
        ]})
        .to_string(),
    )
    .unwrap();
    let run = |arguments: &[&str]| {
        std::process::Command::new(env!("CARGO_BIN_EXE_module-declarations"))
            .arg(module.path())
            .args(arguments)
            .output()
            .unwrap()
    };
    let released = run(&["--release-version", "0.15.0"]);
    assert!(
        released.status.success(),
        "{}",
        String::from_utf8_lossy(&released.stderr)
    );
    let declarations: Value = serde_json::from_slice(&released.stdout).unwrap();
    assert_eq!(declarations["ir"]["package"]["version"], "0.15.0");
    assert_eq!(declarations["ir"]["source"]["version"], "0.12.0");
    for (arguments, message) in [
        (vec![], "expected --release-version"),
        (vec!["--release-version"], "expected a release version"),
        (vec!["--release-version", "0.15"], "release version"),
        (vec!["--release-version", "v0.15.0"], "release version"),
        (vec!["--release-version", "0.15.0-rc.1"], "release version"),
        (vec!["--release-version", "0.15.0+1"], "release version"),
        (vec!["--release-version", "0.015.0"], "release version"),
    ] {
        let refused = run(&arguments);
        assert!(
            !refused.status.success()
                && refused.stdout.is_empty()
                && String::from_utf8_lossy(&refused.stderr).contains(message),
            "{arguments:?}: {refused:?}"
        );
    }
}

#[trace("TC-2443", "FR-155-AC-9")]
#[test]
fn iso_property_choices_preserve_labels_and_reference_presence() {
    let url = "https://example.org/NonEmptyText.json";
    let docs = BTreeMap::from([(
        "schemas/NonEmptyText.json".into(),
        json!({"$id":url,"type":"string","minLength":1}),
    )]);
    let ir = lower(
        json!([{"name":"item","data_schema":{
            "type":"object","properties":{
                "criticality":{"description":"human decision","examples":[{"$ref":false}],
                    "x-meta":{"$ref":"offline metadata"},"anyOf":[
                    {"type":"string","const":"low"},{"type":"string","const":"medium"},
                    {"type":"string","const":"high"}]},
                "language":{"anyOf":[{"$ref":url},{"type":"null"}]},
                "other":{"anyOf":[{"type":"null"},{"$ref":url}]},
                "plain":{"$ref":url}
            },"required":["language"]
        }}]),
        &docs,
    )
    .unwrap();
    let types = ir["types"].as_array().unwrap();
    let record = types
        .iter()
        .find(|t| t["displayName"] == "ObjectItem")
        .unwrap();
    let field = |key: &str| {
        record["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["name"] == key)
            .unwrap()
    };
    let choice = types
        .iter()
        .find(|t| t["identity"] == field("criticality")["typeRef"])
        .unwrap();
    assert_eq!(choice["constraints"][0]["keyword"], "enumValues");
    assert_eq!(
        choice["constraints"][0]["operands"]["values"],
        json!(["low", "medium", "high"])
    );
    for (key, presence) in [("language", "required"), ("other", "optional")] {
        assert_eq!(field(key)["typeRef"], field("plain")["typeRef"]);
        assert_eq!(field(key)["nullable"], true);
        assert_eq!(field(key)["presence"], presence);
    }
    assert_eq!(field("plain")["nullable"], false);
    let error = lower(
        json!([{"name":"item","data_schema":{"type":"object","properties":{
            "title":{"type":"string","allOf":[{"$ref":"https://example.org/absent.json"}]}
        }}}]),
        &docs,
    )
    .unwrap_err();
    assert!(
        error.contains("unresolved schema https://example.org/absent.json"),
        "{error}"
    );
}

#[trace("TC-2443", "FR-155-AC-9")]
#[test]
fn unsupported_property_alternatives_fail_at_the_property() {
    let low = json!({"type":"string","const":"low"});
    for shape in [
        json!({"anyOf":[]}),
        json!({"anyOf":false}),
        json!({"anyOf":[low,low]}),
        json!({"anyOf":[low,{"type":"null"}]}),
        json!({"anyOf":[{"type":"string","const":"low","minLength":4}]}),
        json!({"anyOf":[{"type":"string","const":1}]}),
        json!({"anyOf":[low],"enum":["high"]}),
        json!({"anyOf":[{"$ref":false},{"type":"null"}]}),
        json!({"anyOf":[{"$ref":"https://example.org/X.json","type":"number"},{"type":"null"}]}),
        json!({"type":"array","items":{"anyOf":[low]}}),
    ] {
        let error = lower(
            json!([{"name":"item","data_schema":{
                "type":"object","properties":{"choice":shape}
            }}]),
            &BTreeMap::new(),
        )
        .unwrap_err();
        assert!(
            error.contains("/properties/choice") && error.contains("anyOf"),
            "{shape}: {error}"
        );
    }
    // The TypeSpec emitter writes `string | null` as one list of types.
    let listed = json!({"type":["string","null"]});
    for shape in [listed.clone(), json!({"type":"array","items":listed})] {
        let error = lower(
            json!([{"name":"item","data_schema":{
                "type":"object","properties":{"choice":shape}
            }}]),
            &BTreeMap::new(),
        )
        .unwrap_err();
        assert!(
            error.contains("/properties/choice") && error.contains("unsupported type"),
            "{shape}: {error}"
        );
    }
    let missing = lower(
        json!([{"name":"item","data_schema":{"type":"object","properties":{
            "language":{"anyOf":[{"$ref":"https://example.org/X.json"},{"type":"null"}]}
        }}}]),
        &BTreeMap::new(),
    )
    .unwrap_err();
    assert!(
        missing.contains("/properties/language") && missing.contains("unresolved schema"),
        "{missing}"
    );
}

#[trace("TC-2468", "FR-155-AC-9")]
#[test]
fn referenced_property_unions_and_typed_maps_lower() {
    let first = json!({
        "$id":"https://example.org/First.json",
        "type":"string",
        "enum":["first"]
    });
    let second = json!({
        "$id":"https://example.org/Second.json",
        "type":"string",
        "enum":["second"]
    });
    let map_value = json!({
        "$id":"https://example.org/MapValue.json",
        "type":"string",
        "minLength":1
    });
    let estimate_level = json!({
        "$id":"https://example.org/EstimateLevelText.json",
        "type":"string",
        "minLength":1,
        "not":{"enum":["unknown","not_assessed","not_applicable"]}
    });
    let epistemic = json!({
        "$id":"https://example.org/EpistemicState.json",
        "type":"string",
        "enum":["unknown","not_assessed","not_applicable"]
    });
    let docs = BTreeMap::from([
        ("schemas/first.json".into(), first),
        ("schemas/second.json".into(), second),
        ("schemas/map-value.json".into(), map_value),
        ("schemas/estimate-level.json".into(), estimate_level),
        ("schemas/epistemic-state.json".into(), epistemic),
    ]);
    let ir = lower(
        json!([{"name":"item","data_schema":{"type":"object","properties":{
            "choice":{"anyOf":[
                {"$ref":"https://example.org/First.json"},
                {"$ref":"https://example.org/Second.json"}
            ]},
            "estimate_level":{"anyOf":[
                {"$ref":"https://example.org/EstimateLevelText.json"},
                {"$ref":"https://example.org/EpistemicState.json"}
            ]},
            "labels":{"type":"object","propertyNames":{"pattern":"^[a-z]+$"},
                "additionalProperties":{"$ref":"https://example.org/MapValue.json"}}
        }}}]),
        &docs,
    )
    .unwrap();
    let union = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["kind"] == "union")
        .expect("referenced anyOf union");
    assert_eq!(union["variants"].as_array().unwrap().len(), 2);
    assert_eq!(union["representation"], "untagged");
    assert_eq!(
        union["extensions"][0]["identity"],
        "ix://agent-ix/semantic-core/extension/untagged-union-wire-form"
    );
    assert!(ir["types"].as_array().unwrap().iter().any(|ty| {
        ty["identity"] == "ix://example/widget/SchemaEstimateLevelText"
            && ty["constraints"]
                .as_array()
                .unwrap()
                .iter()
                .any(|constraint| {
                    constraint["keyword"] == "notEnumValues"
                        && constraint["operands"]["values"].as_array().unwrap().len() == 3
                })
    }));
    let map = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["kind"] == "map")
        .expect("typed map");
    assert_eq!(map["values"], "ix://example/widget/SchemaMapValue");
    assert_eq!(map["keys"], "ix://example/widget/ObjectItemLabelsKey");
}

#[trace("FR-155-AC-12")]
#[test]
fn typed_boolean_const_lowers_to_a_boolean_scalar_constraint() {
    let ir = lower(
        json!([{"name":"item","data_schema":{"type":"object","properties":{
            "no_regulated_categories":{"type":"boolean","const":true}
        },"required":["no_regulated_categories"]}}]),
        &BTreeMap::new(),
    )
    .unwrap();
    assert!(ir["types"].as_array().unwrap().iter().any(|ty| {
        ty["kind"] == "scalar"
            && ty["scalar"] == "boolean"
            && ty["constraints"][0]["keyword"] == "enumValues"
            && ty["constraints"][0]["operands"]["values"] == json!([true])
    }));
}

#[trace("FR-155-AC-13")]
#[test]
fn referenced_field_constraints_remain_on_the_field() {
    let provider = json!({
        "$id":"https://example.org/NonBlankText.json",
        "type":"string",
        "minLength":1
    });
    let ir = lower(
        json!([{"name":"item","data_schema":{"type":"object","properties":{
            "name":{"$ref":"https://example.org/NonBlankText.json","pattern":"\\S"}
        },"required":["name"]}}]),
        &BTreeMap::from([("schemas/NonBlankText.json".into(), provider)]),
    )
    .unwrap();
    let field = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["kind"] == "record")
        .unwrap()["fields"][0]
        .clone();
    assert_eq!(field["typeRef"], "ix://example/widget/SchemaNonBlankText");
    assert_eq!(field["constraints"][0]["keyword"], "pattern");
    assert_eq!(field["constraints"][0]["operands"]["regex"], "\\S");
}

#[trace("FR-155-AC-14")]
#[test]
fn mixed_reference_and_array_union_lowers_as_untagged() {
    let provider = json!({
        "$id":"https://example.org/NonBlankText.json",
        "type":"string",
        "minLength":1
    });
    let ir = lower(
        json!([{"name":"item","data_schema":{"type":"object","properties":{
            "controller":{"anyOf":[
                {"$ref":"https://example.org/NonBlankText.json"},
                {"type":"array","items":{"$ref":"https://example.org/NonBlankText.json"},"minItems":1}
            ]}
        },"required":["controller"]}}]),
        &BTreeMap::from([("schemas/NonBlankText.json".into(), provider)]),
    )
    .unwrap();
    let union = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["kind"] == "union")
        .expect("mixed reference and array union");
    assert_eq!(union["representation"], "untagged");
    assert_eq!(union["variants"].as_array().unwrap().len(), 2);
    assert!(ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .any(|ty| ty["kind"] == "sequence"));
}

#[trace("FR-155-AC-14")]
#[test]
fn mixed_union_refuses_constrained_array_item_references() {
    let provider = json!({
        "$id":"https://example.org/NonBlankText.json",
        "type":"string"
    });
    let result = lower(
        json!([{"name":"item","data_schema":{"type":"object","properties":{
            "controller":{"anyOf":[
                {"$ref":"https://example.org/NonBlankText.json"},
                {"type":"array","items":{"$ref":"https://example.org/NonBlankText.json","pattern":"^allowed$"},"minItems":1}
            ]}
        }}}]),
        &BTreeMap::from([("schemas/NonBlankText.json".into(), provider)]),
    );
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("unsupported anyOf schema"));
}

#[trace("FR-155-AC-15")]
#[test]
fn record_presence_choice_is_preserved_as_a_native_extension() {
    let choice = json!({
        "$id":"https://example.org/Choice.json",
        "type":"object",
        "properties":{"left":{"type":"string"},"right":{"type":"string"}},
        "required":[],
        "oneOf":[{"required":["left"]},{"required":["right"]}],
        "not":{"required":["left","right"]}
    });
    let ir = lower(
        json!([{"name":"item","data_schema":choice.clone()}]),
        &BTreeMap::new(),
    )
    .unwrap();
    let record = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["kind"] == "record")
        .expect("record type");
    let extension = record["extensions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|extension| {
            extension["identity"]
                == "ix://agent-ix/semantic-core/extension/json-schema-record-validation"
        })
        .expect("record validation extension");
    assert_eq!(extension["required"], true);
    assert_eq!(extension["payload"]["schema"]["oneOf"], choice["oneOf"]);
    assert_eq!(extension["payload"]["schema"]["not"], choice["not"]);
}

#[trace("FR-155-AC-15")]
#[test]
fn record_any_of_and_standalone_not_are_preserved_as_native_extensions() {
    let record = json!({
        "type":"object",
        "properties":{"left":{"type":"string"},"right":{"type":"string"}},
        "anyOf":[{"required":["left"]},{"required":["right"]}],
        "not":{"required":["left","right"]}
    });
    let ir = lower(
        json!([{"name":"item","data_schema":record.clone()}]),
        &BTreeMap::new(),
    )
    .unwrap();
    let definition = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["kind"] == "record")
        .unwrap();
    let extension = &definition["extensions"][0]["payload"]["schema"];
    assert_eq!(definition["extensions"][0]["required"], true);
    assert_eq!(extension["anyOf"], record["anyOf"]);
    assert_eq!(extension["not"], record["not"]);
}

#[trace("TC-2052", "FR-155-AC-8")]
#[test]
fn an_untyped_element_does_not_make_the_collection_nullable() {
    let ir = lower(
        json!([{"name":"item","data_schema":{
            "type":"object",
            "properties":{"anything":{},"many":{"type":"array","items":{}}},
            "required":["anything","many"]
        }}]),
        &BTreeMap::new(),
    )
    .unwrap();
    let fields = ir["types"][0]["fields"].as_array().unwrap();
    let nullable = |name: &str| {
        fields
            .iter()
            .find(|field| field["name"] == name)
            .unwrap_or_else(|| panic!("{name}: {fields:?}"))["nullable"]
            .clone()
    };
    assert_eq!(nullable("anything"), json!(true));
    assert_eq!(nullable("many"), json!(false));
}
