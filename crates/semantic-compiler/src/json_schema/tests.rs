use agent_ix_semantic_ir::json::parse;
use ix_trace_rs::trace;
use serde_json::Value;

use super::{
    keywords::{portable_pattern, unspellable_class},
    project,
};

#[trace("TC-1864", "FR-100-AC-17")]
#[test]
fn adjacent_union_schema_matches_the_native_wire_form() {
    use serde_json::json;
    let mut input: Value = serde_json::from_str(CONFIG).unwrap();
    input["types"] = json!([{
        "identity":"ix://agent-ix/config-service/Choice",
        "displayName":"Choice","kind":"union","unknownPolicy":"reject",
        "variants":[{"name":"a","payloadType":"ix://filament/native/String"},{"name":"b"}]
    }]);
    let projected = project(&parse(&input.to_string()).unwrap());
    let file = projected
        .files
        .iter()
        .find(|f| f.path == "Choice.json")
        .unwrap();
    let schema: Value = serde_json::from_str(&file.text).unwrap();
    let validator = jsonschema::draft202012::new(&schema).unwrap();
    for value in [json!({"kind":"a","value":"x"}), json!({"kind":"b"})] {
        validator.validate(&value).unwrap();
    }
    for value in [
        json!({}),
        json!({"kind":"c"}),
        json!({"kind":"a"}),
        json!({"kind":"a","value":1}),
        json!({"kind":"b","value":"x"}),
        json!({"kind":"b","value":null}),
        json!({"a":"x"}),
        json!({"kind":"b","extra":1}),
        json!({"tag":"a","payload":"x"}),
    ] {
        assert!(!validator.is_valid(&value), "{value}");
    }
}

#[trace("FR-155-AC-11")]
#[test]
fn untagged_union_projection_preserves_any_of_reference_wire_shape() {
    use serde_json::json;
    let mut input: Value = serde_json::from_str(CONFIG).unwrap();
    input["types"] = json!([
        {"identity":"ix://agent-ix/config-service/First","displayName":"First","kind":"record","fields":[],"unknownPolicy":"reject"},
        {"identity":"ix://agent-ix/config-service/Second","displayName":"Second","kind":"record","fields":[],"unknownPolicy":"reject"},
        {"identity":"ix://agent-ix/config-service/Choice","displayName":"Choice","kind":"union","representation":"untagged","unknownPolicy":"reject",
         "variants":[{"name":"First","payloadType":"ix://agent-ix/config-service/First"},{"name":"Second","payloadType":"ix://agent-ix/config-service/Second"}]}
    ]);
    let projected = project(&parse(&input.to_string()).unwrap());
    let file = projected
        .files
        .iter()
        .find(|file| file.path == "Choice.json")
        .unwrap();
    let schema: Value = serde_json::from_str(&file.text).unwrap();
    assert_eq!(schema["anyOf"].as_array().unwrap().len(), 2);
    assert!(schema["anyOf"]
        .as_array()
        .unwrap()
        .iter()
        .all(|branch| branch["$ref"].is_string()));
    assert!(schema.get("oneOf").is_none());
}

#[trace("FR-155-AC-15")]
#[test]
fn record_validation_extension_projects_the_original_presence_schema() {
    use serde_json::json;
    let mut input: Value = serde_json::from_str(CONFIG).unwrap();
    input["types"] = json!([{
        "identity":"ix://agent-ix/config-service/Choice",
        "displayName":"Choice",
        "kind":"record",
        "fields":[],
        "unknownPolicy":"reject",
        "extensions":[{
            "identity":"ix://agent-ix/semantic-core/extension/json-schema-record-validation",
            "version":"1.0.0",
            "required":false,
            "payload":{"schema":{
                "oneOf":[{"required":["left"]},{"required":["right"]}],
                "not":{"required":["left","right"]}
            }}
        }]
    }]);
    let projected = project(&parse(&input.to_string()).unwrap());
    let file = projected
        .files
        .iter()
        .find(|file| file.path == "Choice.json")
        .unwrap();
    let schema: Value = serde_json::from_str(&file.text).unwrap();
    assert_eq!(
        schema["oneOf"],
        input["types"][0]["extensions"][0]["payload"]["schema"]["oneOf"]
    );
    assert_eq!(
        schema["not"],
        input["types"][0]["extensions"][0]["payload"]["schema"]["not"]
    );
}

const CONFIG: &str =
    include_str!("../../../../fixtures/semantic/v1/positive/config-version-v2.json");
const LIFTED: &str =
    include_str!("../../../extraction-frontend/fixtures/snapshot-table/expected/semantic-ir.json");
const CONSTRUCTS: &str =
    include_str!("../../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json");

#[trace("FR-100-AC-2", "FR-100-AC-5", "FR-100-AC-7", "FR-100-AC-8")]
#[test]
fn lifted_record_uses_declared_filename_and_preserves_field_identity() {
    let ir = parse(LIFTED).expect("lifted IR");
    let generated = project(&ir);
    assert!(generated.diagnostics.iter().all(|entry| !entry.blocking));
    let file = generated
        .files
        .iter()
        .find(|file| file.path == "Snapshot.json")
        .expect("Snapshot");
    assert_eq!(
        file.semantic_identities,
        ["ix://agent-ix/docs-service/FR-006"]
    );
    assert_eq!(file.media_type, "application/schema+json");
    let value: Value = serde_json::from_str(&file.text).expect("schema");
    assert_eq!(value["type"], "object");
    assert_eq!(value["x-agent-ix-kind"], "entity");
    assert!(value["$id"].as_str().unwrap().ends_with("/Snapshot.json"));
    assert_eq!(
        value["x-agent-ix-identity-fields"],
        serde_json::json!(["id"])
    );
    assert_eq!(value["properties"].as_object().unwrap().len(), 7);
    assert_eq!(value["required"].as_array().unwrap().len(), 6);
    let index = generated.files.last().expect("index");
    assert_eq!(index.path, "index.json");
    assert_eq!(index.semantic_identities, ["ix://agent-ix/docs-service"]);
    assert_eq!(index.media_type, "application/json");
}

#[trace("FR-100-AC-1", "FR-100-AC-10")]
#[test]
fn existing_manifest_and_construct_fixture_projects_deterministically() {
    for text in [CONFIG, CONSTRUCTS] {
        let ir = parse(text).expect("fixture IR");
        let generated = project(&ir);
        assert!(generated.diagnostics.iter().all(|entry| !entry.blocking));
        let repeated = project(&ir);
        let file_text = |projection: &super::JsonSchemaProjection| {
            projection
                .files
                .iter()
                .map(|file| (file.path.to_owned(), file.text.to_owned()))
                .collect::<Vec<_>>()
        };
        assert_eq!(file_text(&generated), file_text(&repeated));
        let index: Value = serde_json::from_str(&generated.files.last().unwrap().text).unwrap();
        for (file, entry) in generated
            .files
            .iter()
            .zip(index["schemas"].as_array().unwrap())
        {
            let schema: Value = serde_json::from_str(&file.text).unwrap();
            assert!(file.text.ends_with("\n"));
            assert!(
                jsonschema::draft202012::meta::is_valid(&schema),
                "{}",
                file.path
            );
            assert_eq!(entry["path"], file.path);
            assert_eq!(entry["identity"], file.semantic_identities[0]);
            assert_eq!(entry["$id"], schema["$id"]);
            assert_eq!(
                schema["x-agent-ix-semantic-id"],
                file.semantic_identities[0]
            );
        }
        assert_eq!(
            generated.files.len(),
            ir.get("types").unwrap().as_array().unwrap().len() + 1
        );
    }
}

#[trace("FR-100-AC-9")]
#[test]
fn case_insensitive_and_reserved_file_names_block_projection() {
    for (first, second, expected) in [
        ("Status", "status", "compared case-insensitively"),
        ("index", "Status", "collides with the backend's index.json"),
    ] {
        let document = serde_json::json!({
            "package": {"identity": "agent-ix/fixture"},
            "types": [
                {"identity": "ix://agent-ix/fixture/type/A", "displayName": first, "kind": "scalar", "scalar": "string"},
                {"identity": "ix://agent-ix/fixture/type/B", "displayName": second, "kind": "scalar", "scalar": "string"}
            ]
        });
        let generated = project(&parse(&document.to_string()).unwrap());
        assert!(generated.files.is_empty());
        assert_eq!(generated.diagnostics.len(), 1);
        assert!(generated.diagnostics[0].blocking);
        assert!(generated.diagnostics[0].message.contains(expected));
        assert!(generated.diagnostics[0]
            .message
            .contains("ix://agent-ix/fixture/type/A"));
    }
}

#[trace("FR-100-AC-12")]
#[test]
fn exact_numeric_keyword_forms_keep_wide_strings_and_decimal_aliases() {
    let constraint = |keyword: &str, value: &str| {
        parse(&serde_json::json!({"keyword": keyword, "operands": {"value": value}}).to_string())
            .unwrap()
    };
    let bounds = [
        constraint("min", "0"),
        constraint("max", "18446744073709551615"),
    ];
    let integer = super::keywords::integer(bounds.iter()).into_json();
    let schema: Value = serde_json::from_str(&super::pretty(&integer)).unwrap();
    assert_eq!(schema["type"], "string");
    assert!(schema.get("maximum").is_none());
    let validator = jsonschema::draft202012::new(&schema).expect("wide integer schema");
    assert!(validator.is_valid(&serde_json::json!("18446744073709551615")));
    assert!(!validator.is_valid(&serde_json::json!("18446744073709551616")));
    assert!(!validator.is_valid(&serde_json::json!("-1")));
    let bound = constraint("exclusiveMax", "100");
    let safe = super::keywords::integer([&bound].into_iter()).into_json();
    let schema: Value = serde_json::from_str(&super::pretty(&safe)).unwrap();
    assert_eq!(schema["maximum"], 99);

    let policy = parse(r#"{"precision":5,"scale":2}"#).unwrap();
    let mut decimal = super::keywords::decimal(&policy);
    let entry = parse(r#"{"keyword":"enumValues","operands":{"values":["1.1"]}}"#).unwrap();
    super::keywords::constraint(&mut decimal, &entry, "scalar", Some("decimal"), &policy);
    let schema: Value = serde_json::from_str(&super::pretty(&decimal.into_json())).unwrap();
    let validator = jsonschema::draft202012::new(&schema).expect("decimal enum pattern");
    assert!(validator.is_valid(&serde_json::json!("1.10")));
    assert!(validator.is_valid(&serde_json::json!("1.1")));
    assert!(!validator.is_valid(&serde_json::json!("1.2")));
}

#[trace("FR-100-AC-16")]
#[test]
fn octet_bounds_render_as_one_pattern_over_octet_counts() {
    use super::Object;
    use agent_ix_semantic_ir::json::Json;
    let canonical = |octets: usize| {
        let tail = match octets % 3 {
            0 => "",
            1 => "AA==",
            _ => "AAA=",
        };
        format!("{}{tail}", "AAAA".repeat(octets / 3))
    };
    let cases: [(Option<usize>, Option<usize>); 10] = [
        (None, Some(0)),
        (None, Some(1)),
        (None, Some(2)),
        (None, Some(3)),
        (None, Some(4)),
        (None, Some(7)),
        (Some(1), None),
        (Some(4), None),
        (Some(2), Some(7)),
        (Some(5), Some(4)),
    ];
    for (lower, upper) in cases {
        let mut schema = Object::new([
            ("type", super::string("string")),
            ("contentEncoding", super::string("base64")),
        ]);
        for (key, bound) in [("minLength", lower), ("maxLength", upper)] {
            if let Some(bound) = bound {
                schema.set(key, Json::Number(bound.to_string()));
            }
        }
        let rendered: Value = serde_json::from_str(&super::pretty(&schema.into_json())).unwrap();
        assert!(rendered.get("minLength").is_none() && rendered.get("maxLength").is_none());
        let validator = jsonschema::draft202012::new(&rendered).unwrap();
        for octets in 0..=10 {
            let expected = lower.is_none_or(|lower| octets >= lower)
                && upper.is_none_or(|upper| octets <= upper);
            assert_eq!(
                validator.is_valid(&Value::String(canonical(octets))),
                expected,
                "{lower:?}..{upper:?} over {octets} octets"
            );
        }
        assert!(!validator.is_valid(&Value::String("AB==".into())));
    }
}

#[trace("TC-2241", "FR-100-AC-52")]
#[test]
fn a_pattern_spells_its_classes_as_the_characters_ecmascript_gives_them() {
    for (written, spelled) in [
        (r"^\d$", r"^[0-9]$"),
        (r"^\w+$", r"^[A-Za-z0-9_]+$"),
        (r"^\D$", "^[^0-9§]$"),
        (r"^\W$", "^[^A-Za-z0-9_§]$"),
        (r"^[\d.]$", r"^[0-9.]$"),
        (r"^[\w-]$", r"^[A-Za-z0-9_-]$"),
        (r"^a.b$", "^a[^\\n\\r\\u2028\\u2029§]b$"),
        (r"^a\.b$", r"^a\.b$"),
        (r"^[.]$", r"^[.]$"),
        (r"^[\D]$", "^(?:[^0-9§])$"),
        (r"^[\s\S]$", "^(?:[\\t\\n\\v\\f\\r \\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff]|[^\\t\\n\\v\\f\\r \\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff§])$"),
        (r"^[a\W]$", "^(?:[a]|[^A-Za-z0-9_§])$"),
        (r"^[\w-x]$", r"^[A-Za-z0-9_\-x]$"),
        (r"^[\w-]$", r"^[A-Za-z0-9_-]$"),
        (r"^[^\D]$", r"^[0-9]$"),
        (r"^[^\D x]$", r"^[^\D x]$"),
        (r"^[\S^x]$", r"^(?:[\^x]|[^\t\n\v\f\r \u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000\ufeff§])$"),
        (r"^[\b]$", r"^[\x08]$"),
        (r"^[[\d]$", r"^[\[0-9]$"),
        (r"^\\d$", r"^\\d$"),
        (r"^[\x20-\uffff]*$", "^[\\x20-\\uffff§]*$"),
        (r"^[a\x00-\uffff]$", r"^[a\x00-\uffff]$"),
        (r"^a{,3}$", r"^a\{,3\}$"),
        (r"^x{$", r"^x\{$"),
        (r"^x{a}$", r"^x\{a\}$"),
        (r"^a{2,}$", r"^a{2,}$"),
        (r"^a{2,3}$", r"^a{2,3}$"),
        (r"^[{]$", r"^[{]$"),
        (r"^\0$", r"^\x00$"),
        (r"^[\0]$", r"^[\x00]$"),
        (r"^\cJ$", r"^\x0A$"),
        (r"^[\cj]$", r"^[\x0A]$"),
        (r"^[a&&b]$", r"^[a\x26\x26b]$"),
        (r"^[a~~b]$", r"^[a\x7e\x7eb]$"),
        (r"^\<a\>$", "^<a>$"),
        (r"^\_\@\-$", "^_@-$"),
        (r"^a\-b$", "^a-b$"),
        (r"^[\[:alpha:]]$", r"^[\[:alpha:]\]$"),
        (r"^[\<\>\.\\\-]$", r"^[<>.\\\-]$"),
        (r"^[a\&b]$", r"^[a\x26b]$"),
        (r"^[^\u0000-\uffff]*$", "^[^\\u0000-\\uffff§]*$"),
        (r"^[^\x20-\uffff]$", "^[^\\x20-\\uffff§]$"),
    ] {
        assert_eq!(
            portable_pattern(written),
            spelled.replace('§', "\u{10000}-\u{10FFFF}"),
            "{written}"
        );
    }
    assert_eq!(
        portable_pattern(r"^\s$"),
        "^[\\t\\n\\v\\f\\r \\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff]$"
    );
    assert!(portable_pattern(r"^\S$").starts_with("^[^"));
    assert!(unspellable_class(r"^[^\D x]$").is_some());
    assert!(unspellable_class(r"^[]$").is_some());
    assert!(unspellable_class(r"^[]a]$").is_some());
    assert!(unspellable_class(r"^[^]$").is_none());
    assert!(unspellable_class(r"^[^\D]$").is_none());
    assert!(unspellable_class(r"^[\D x]$").is_none());
}
