//! What the tests of the typed exports share.

use std::{
    io::Read,
    net::TcpListener,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    thread,
};

use agent_ix_semantic_ir::json::parse;
use serde_json::{json, Value};

/// Rows that are `(id, type, json text)`.
pub type Rows = Vec<(String, String, String)>;

pub const VERDICTS: &str = include_str!("../../../../fixtures/semantic/v1/target-verdicts.json");
pub const SHARED_ROWS: &str =
    include_str!("../../../../fixtures/semantic/v1/rust-typescript-verdicts.json");
#[allow(dead_code)]
pub const DAY_BOUND_ROWS: &str =
    include_str!("../../../../fixtures/semantic/v1/day-bound-verdicts.json");
pub const INSTANCES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test/fixtures/backends/typescript/instances"
);

/// A number's value as sign, digits and exponent, so that `1.50` equals `1.5`.
pub fn number(text: &str) -> String {
    let (sign, text) = text
        .strip_prefix('-')
        .map_or(("", text), |rest| ("-", rest));
    let (mantissa, exponent) = text.split_once(['e', 'E']).unwrap_or((text, "0"));
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = format!("{whole}{fraction}");
    let digits = digits.trim_start_matches('0');
    let significant = digits.trim_end_matches('0');
    if significant.is_empty() {
        return "0".to_owned();
    }
    let exponent = exponent.parse::<i64>().unwrap() - fraction.len() as i64
        + (digits.len() - significant.len()) as i64;
    format!("{sign}{significant}e{exponent}")
}

/// Canonical JSON: members sorted and numbers by value.
pub fn canonical(value: &Value) -> String {
    match value {
        Value::Number(found) => number(&found.to_string()),
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(canonical).collect::<Vec<_>>().join(",")
        ),
        Value::Object(members) => {
            let mut members: Vec<_> = members
                .iter()
                .map(|(name, value)| format!("{}:{}", json!(name), canonical(value)))
                .collect();
            members.sort();
            format!("{{{}}}", members.join(","))
        }
        other => other.to_string(),
    }
}

/// Every row whose answer is not canonically its input.
pub fn differences(report: &Value, rows: &[(String, String, String)]) -> Vec<String> {
    let answers = report["answers"].as_array().unwrap();
    assert_eq!(answers.len(), rows.len());
    rows.iter()
        .zip(answers)
        .filter_map(|((id, class, input), answer)| {
            let expected = canonical(&serde_json::from_str(input).unwrap());
            match answer["json"].as_str() {
                Some(output) => (canonical(&serde_json::from_str(output).unwrap()) != expected)
                    .then(|| format!("{id} ({class}): {input} became {output}")),
                None => Some(format!("{id} ({class}): {input}: {}", answer["error"])),
            }
        })
        .collect()
}

pub fn accept_rows(fixture: &Value) -> Vec<(String, String, String)> {
    fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| {
            case["verdicts"]
                .as_object()
                .unwrap()
                .values()
                .any(|verdict| verdict == "accept")
        })
        .map(|case| {
            (
                case["id"].as_str().unwrap().to_owned(),
                case["type"].as_str().unwrap().to_owned(),
                case["value"].to_string(),
            )
        })
        .collect()
}

pub fn document(name: &str, schema: Value) -> (String, String, agent_ix_semantic_ir::json::Json) {
    (
        name.to_owned(),
        format!("ix://acme/probe/{name}"),
        parse(&schema.to_string()).unwrap(),
    )
}

/// One schema per construct, in the shapes the JSON Schema projection writes.
pub fn probe_documents() -> Vec<(String, String, agent_ix_semantic_ir::json::Json)> {
    let reference = |name: &str| json!({"$ref": format!("./{name}.json")});
    let nullable = |schema: Value| json!({"anyOf": [schema, {"type": "null"}]});
    let variant = |tag: &str, payload: Value| {
        json!({"type": "object", "additionalProperties": false, "required": ["kind", "value"],
            "properties": {"kind": {"const": tag}, "value": payload}})
    };
    let text = json!({"type": "string"});
    vec![
        document("Text", text.clone()),
        document("Many", json!({"type": "array", "items": reference("Text")})),
        document(
            "Lookup",
            json!({"type": "object", "additionalProperties": reference("Text")}),
        ),
        document(
            "Colour",
            json!({"type": "string", "enum": ["red", "Red", "a-b", "a_b", ""]}),
        ),
        document(
            "Choice",
            json!({"oneOf": [
                variant("text", reference("Text")),
                variant("node", reference("Node")),
                {"type": "object", "additionalProperties": false, "required": ["kind"],
                    "properties": {"kind": {"const": "none"}}},
            ]}),
        ),
        document("Open", json!({"type": "object", "properties": {"a": text}})),
        document(
            "Node",
            json!({"type": "object", "additionalProperties": false, "properties": {
                "next": reference("Node"),
                "maybe": nullable(reference("Text")),
                "anything": {},
                "maybe-anything": nullable(json!({})),
                "choice": reference("Choice"),
                "maybeChoice": nullable(reference("Choice")),
                "choices": {"type": "array", "items": reference("Choice")},
                "colour": reference("Colour"),
                "integer": {"type": "integer"},
                "wide": {"type": "string", "pattern": "^-?[0-9]+$"},
                "decimal": {"type": "string"},
                "number": {"type": "number"},
                "at": {"type": "string", "format": "date-time"},
                "bytes": {"type": "string", "contentEncoding": "base64"},
                "many": reference("Many"),
                "lookup": reference("Lookup"),
                "open": reference("Open"),
                "restricted": {"allOf": [reference("Text"), {"minLength": 1}]},
                "class": text,
                "additionalProperties": text,
                "a-b": text,
                "aB": text,
            }}),
        ),
    ]
}

/// A local proxy that counts the connections made to it and closes each.
pub fn trap() -> (u16, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            seen.fetch_add(1, Ordering::SeqCst);
            let _ = (&stream).take(1024).read(&mut [0; 1024]);
        }
    });
    (port, count)
}

/// The instance cases generated Rust accepts, by set name: those TypeScript
/// accepts, and DOM-003, an integer beyond the safe range that only TypeScript
/// refuses. Each set comes with its IR document.
pub fn instance_sets() -> Vec<(&'static str, Value, Rows)> {
    let read = |path: String| -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    ["constraints", "domain", "presence", "unknown"]
        .into_iter()
        .map(|name| {
            let cases = read(format!("{INSTANCES}/{name}.cases.json"));
            let rows: Rows = cases["cases"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|case| case["expect"] == "accept" || case["id"] == "DOM-003")
                .filter(|case| !case["payload"].is_null())
                .map(|case| {
                    let class = case["type"].as_str().unwrap().rsplit('/').next().unwrap();
                    (
                        case["id"].as_str().unwrap().to_owned(),
                        class.to_owned(),
                        case["payload"].to_string(),
                    )
                })
                .collect();
            assert!(!rows.is_empty(), "{name}");
            (name, read(format!("{INSTANCES}/ir/{name}.ir.json")), rows)
        })
        .collect()
}

/// One row per construct of [`probe_documents`], all of which round-trip.
pub fn probe_rows() -> Rows {
    [
        ("root-scalar", "Text", r#""a""#),
        ("root-sequence", "Many", r#"["a","b"]"#),
        ("root-map", "Lookup", r#"{"b":"1","a":"2"}"#),
        ("enum", "Colour", r#""a_b""#),
        ("enum-empty", "Colour", r#""""#),
        ("union", "Choice", r#"{"kind":"text","value":"a"}"#),
        ("union-record", "Choice", r#"{"kind":"node","value":{"integer":1}}"#),
        ("union-unit", "Choice", r#"{"kind":"none"}"#),
        ("absent", "Node", "{}"),
        ("null", "Node", r#"{"maybe":null,"maybe-anything":null,"maybeChoice":null}"#),
        ("present", "Node", r#"{"maybe":"x","maybe-anything":{"a":[1.5,null]},"maybeChoice":{"kind":"none"}}"#),
        ("any-null", "Node", r#"{"anything":null}"#),
        ("recursion", "Node", r#"{"next":{"next":{"choice":{"kind":"node","value":{}}}}}"#),
        ("union-list", "Node", r#"{"choices":[{"kind":"none"},{"kind":"text","value":"b"}]}"#),
        ("int64", "Node", r#"{"integer":9223372036854775807}"#),
        ("beyond-int64", "Node", r#"{"integer":-170141183460469231731687303715884105728,"wide":"18446744073709551616"}"#),
        ("exact", "Node", r#"{"decimal":"1.50","number":0.1000000000000000000001,"at":"2024-01-01T00:00:00.000001+02:00","bytes":"AAE="}"#),
        ("containers", "Node", r#"{"many":[],"lookup":{},"open":{"a":"x","extra":1.25},"restricted":"r","colour":"Red"}"#),
        ("names", "Node", r#"{"class":"c","additionalProperties":"p","a-b":"1","aB":"2"}"#),
    ]
    .iter()
    .map(|(id, class, text)| ((*id).to_owned(), (*class).to_owned(), (*text).to_owned()))
    .collect()
}
