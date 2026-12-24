//! Reads numbers into `any` members of a generated crate, built against real
//! `serde_json` without and with its `arbitrary_precision` feature, with
//! `float_roundtrip` on in both builds.

use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const CORE: &str = include_str!("../../../conformance/bases/core-2-0.json");
const PLAIN: &str = r#"serde_json = { version = "=1.0.157", features = ["float_roundtrip"] }"#;
const ARBITRARY_PRECISION: &str = r#"serde_json = { version = "=1.0.157", features = ["arbitrary_precision", "float_roundtrip"] }"#;

/// The program that reads each case with the generated types and reports the
/// value it holds and the bytes it writes.
const DRIVER: &str = r#"//! Reads each case with the generated types.

use agent_ix_conformance::{Carrier, Reading};
use serde::{de::DeserializeOwned, Serialize};
use serde_json::{json, Value};

fn read<T: DeserializeOwned + Serialize + std::fmt::Debug>(route: &str, text: &str) -> Value {
    let decoded = match route {
        "text" => serde_json::from_str::<T>(text),
        "value" => serde_json::from_str::<Value>(text).and_then(serde_json::from_value::<T>),
        other => panic!("no route {other}"),
    };
    match decoded {
        Ok(decoded) => json!({
            "held": format!("{decoded:?}"),
            "written": serde_json::to_string(&decoded).expect("a decoded value encodes"),
        }),
        Err(error) => json!({ "refused": error.to_string() }),
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("the cases path");
    let cases = std::fs::read_to_string(path).expect("the cases");
    let cases: Vec<[String; 3]> = serde_json::from_str(&cases).expect("the cases are JSON");
    let answers: Vec<Value> = cases
        .iter()
        .map(|[ty, route, text]| match ty.as_str() {
            "Carrier" => read::<Carrier>(route, text),
            "Reading" => read::<Reading>(route, text),
            other => panic!("no type {other}"),
        })
        .collect();
    println!("{}", serde_json::to_string(&answers).expect("the answers"));
}
"#;

fn identity(name: &str) -> Value {
    json!(format!("ix://agent-ix/conformance/{name}"))
}

/// The core document with an `any` and a `float64` scalar, a record that holds
/// an `any` member and keeps unknown members, and a union with both payloads
/// and a map payload.
fn document() -> Value {
    let mut ir = serde_json::from_str::<Value>(CORE).expect("the core document")["ir"].take();
    let named = |from: &str, name: &str| {
        let mut node = ir["types"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["displayName"] == from)
            .unwrap_or_else(|| panic!("no type {from}"))
            .clone();
        node["identity"] = identity(name);
        node["displayName"] = json!(name);
        node["constraints"] = json!([]);
        node
    };
    let mut anything = named("Text", "Anything");
    anything["scalar"] = json!("any");
    let mut measure = named("Text", "Measure");
    measure["scalar"] = json!("float64");
    let mut carrier = named("Root", "Carrier");
    for member in ["relationships", "operations", "clauses"] {
        carrier[member] = json!([]);
    }
    carrier["unknownPolicy"] = json!("preserve");
    carrier["fields"].as_array_mut().unwrap().truncate(1);
    carrier["fields"][0]["identity"] = identity("Carrier/value");
    carrier["fields"][0]["name"] = json!("value");
    carrier["fields"][0]["typeRef"] = identity("Anything");
    let mut reading = named("Payload", "Reading");
    let variant = reading["variants"][0].clone();
    reading["variants"].as_array_mut().unwrap().push(variant);
    for (at, name, payload) in [
        (0, "free", "Anything"),
        (1, "measured", "Measure"),
        (2, "mapped", "TextMap"),
    ] {
        reading["variants"][at]["identity"] = identity(&format!("variant/reading-{name}"));
        reading["variants"][at]["name"] = json!(name);
        reading["variants"][at]["payloadType"] = identity(payload);
    }
    ir["types"]
        .as_array_mut()
        .unwrap()
        .extend([anything, measure, carrier, reading]);
    ir
}

/// A generated crate and the scratch directory that holds it.
struct Generated {
    scratch: tempfile::TempDir,
    root: PathBuf,
    manifest: String,
}

impl Generated {
    fn new() -> Self {
        let scratch = tempfile::tempdir().unwrap();
        let ir = scratch.path().join("ir.json");
        fs::write(&ir, document().to_string()).unwrap();
        let root = scratch.path().join("generated");
        let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .args(["generate", "--target", "rust", "--ir"])
            .arg(&ir)
            .arg("--out-root")
            .arg(&root)
            .output()
            .expect("native compiler invocation");
        assert!(result.status.success(), "{result:?}");
        let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
        let lock = include_str!("target_verdicts/rust-crate.Cargo.lock.in")
            .replace("agent-ix-verdicts", "agent-ix-conformance");
        fs::write(root.join("Cargo.lock"), lock).unwrap();
        fs::create_dir(root.join("examples")).unwrap();
        fs::write(root.join("examples/read.rs"), DRIVER).unwrap();
        Self {
            scratch,
            root,
            manifest,
        }
    }

    /// Builds the crate with the given `serde_json` dependency and returns its
    /// answer to each `(type, route, text)` case.
    fn read(&self, serde_json: &str, cases: &[(&str, &str, String)]) -> Vec<Value> {
        fs::write(
            self.root.join("Cargo.toml"),
            format!("{}\n[dev-dependencies]\n{serde_json}\n", self.manifest),
        )
        .unwrap();
        let path = self.scratch.path().join("cases.json");
        fs::write(&path, json!(cases).to_string()).unwrap();
        let run = Command::new(env!("CARGO"))
            .args(["run", "--offline", "--locked", "--quiet", "-j", "4"])
            .args(["--example", "read", "--"])
            .arg(&path)
            .current_dir(&self.root)
            .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc"))
            .env("CARGO_TARGET_DIR", self.scratch.path().join("target"))
            .output()
            .expect("cargo run");
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stderr)
        );
        serde_json::from_slice(&run.stdout).expect("the driver's answers")
    }

    /// Checks each case in both builds, reporting every difference at once.
    fn check(&self, rows: &[Row]) {
        let cases: Vec<_> = rows
            .iter()
            .map(|row| (row.ty, row.route, row.text.clone()))
            .collect();
        let mut problems = Vec::new();
        for build in [PLAIN, ARBITRARY_PRECISION] {
            for (row, answer) in rows.iter().zip(self.read(build, &cases)) {
                let met = match &row.expect {
                    Expect::Held { value, written } => {
                        answer["held"] == *value && answer["written"] == *written
                    }
                    Expect::Refused(reason) => answer["refused"]
                        .as_str()
                        .is_some_and(|message| message.contains(reason)),
                };
                if !met {
                    problems.push(format!("{build}: {row:?} returned {answer}"));
                }
            }
        }
        assert!(problems.is_empty(), "{problems:#?}");
    }
}

#[derive(Debug)]
enum Expect {
    /// The `Debug` text of the decoded value and the bytes it writes.
    Held { value: String, written: String },
    /// A part of the error text.
    Refused(&'static str),
}

#[derive(Debug)]
struct Row {
    ty: &'static str,
    route: &'static str,
    text: String,
    expect: Expect,
}

fn number(lexeme: &str) -> String {
    format!("Number(NumberLexeme({lexeme:?}))")
}

/// A `Carrier` whose `any` member is written `text`.
fn member(route: &'static str, text: &str, held: &str, written: &str) -> Row {
    Row {
        ty: "Carrier",
        route,
        text: format!(r#"{{"value":{text}}}"#),
        expect: Expect::Held {
            value: format!(
                "Carrier {{ value: Anything({held}), unknown_members: UnknownMembers({{}}) }}"
            ),
            written: format!(r#"{{"value":{written}}}"#),
        },
    }
}

fn out_of_range(route: &'static str, text: &str) -> Row {
    Row {
        ty: "Carrier",
        route,
        text: format!(r#"{{"value":{text}}}"#),
        expect: Expect::Refused("number out of range"),
    }
}

#[trace("TC-2397", "FR-054-AC-33", "FR-054-AC-15")]
#[test]
fn an_any_member_reads_the_same_numbers_with_and_without_arbitrary_precision() {
    let mut rows = Vec::new();
    for route in ["text", "value"] {
        for (text, lexeme, written) in [
            ("1.5", "1.5", "1.5"),
            ("-0", "0", "0"),
            ("-0.0", "0", "0"),
            ("1.0", "1", "1"),
            ("1e3", "1000", "1000"),
            ("25E-1", "2.5", "2.5"),
            ("1e-7", "1e-7", "1e-7"),
            ("2.5e+30", "2.5e+30", "2.5e+30"),
            ("1e-400", "0", "0"),
            ("1.4e-22", "1.4e-22", "1.4e-22"),
            ("2.634813613e-15", "2.634813613e-15", "2.634813613e-15"),
            (
                "1.7976931348623158e308",
                "1.7976931348623157e+308",
                "1.7976931348623157e+308",
            ),
            ("9007199254740993", "9007199254740993", "9007199254740993"),
            (
                "9223372036854775807",
                "9223372036854775807",
                "9223372036854775807",
            ),
            (
                "18446744073709551615",
                "18446744073709551615",
                "18446744073709551615",
            ),
            (
                "-9223372036854775808",
                "-9223372036854775808",
                "-9223372036854775808",
            ),
            (
                "18446744073709551616",
                "18446744073709552000",
                "1.8446744073709552e+19",
            ),
            (
                "-9223372036854775809",
                "-9223372036854776000",
                "-9.223372036854776e+18",
            ),
            ("1000000000000000000000000000000000000001", "1e+39", "1e+39"),
        ] {
            rows.push(member(route, text, &number(lexeme), written));
        }
        for text in ["1e400", "-1e400", r#"{"nested":[1e400]}"#] {
            rows.push(out_of_range(route, text));
        }
        rows.push(member(
            route,
            r#"[1.5,{"a":-0}]"#,
            &format!(
                r#"Array([{}, Object([("a", {})])])"#,
                number("1.5"),
                number("0")
            ),
            r#"[1.5,{"a":0}]"#,
        ));
    }
    rows.push(Row {
        ty: "Carrier",
        route: "text",
        text: r#"{"value":null,"extra":1.5}"#.to_owned(),
        expect: Expect::Held {
            value: format!(
                "Carrier {{ value: Anything(Null), unknown_members: UnknownMembers({{\"extra\": {}}}) }}",
                number("1.5")
            ),
            written: r#"{"value":null,"extra":1.5}"#.to_owned(),
        },
    });
    for (text, held, written) in [
        (
            r#"{"value":1.5,"kind":"measured"}"#,
            "Measured(Measure(1.5))".to_owned(),
            r#"{"kind":"measured","value":1.5}"#,
        ),
        (
            r#"{"value":1e3,"kind":"free"}"#,
            format!("Free(Anything({}))", number("1000")),
            r#"{"kind":"free","value":1000}"#,
        ),
        (
            r#"{"kind":"free","value":1.5}"#,
            format!("Free(Anything({}))", number("1.5")),
            r#"{"kind":"free","value":1.5}"#,
        ),
        (
            r#"{"kind":"other","value":1.5}"#,
            format!("Unknown(Tagged(\"other\", {}))", number("1.5")),
            r#"{"kind":"other","value":1.5}"#,
        ),
    ] {
        rows.push(Row {
            ty: "Reading",
            route: "text",
            text: text.to_owned(),
            expect: Expect::Held {
                value: held,
                written: written.to_owned(),
            },
        });
    }
    Generated::new().check(&rows);
}

#[trace("TC-2398", "FR-054-AC-34")]
#[test]
fn an_object_spelling_the_number_form_read_from_text_stays_an_object() {
    let key = "$serde_json::private::Number";
    let mut rows = Vec::new();
    for text in [
        "1.5", "-0", "1E3", "7", "1e400", "", "-", "+1", "01", "1.", ".5", "1e", "1e+", " 1", "1 ",
        "0x1", "1_0", "NaN", "inf", "one",
    ] {
        rows.push(member(
            "text",
            &format!(r#"{{"{key}":"{text}"}}"#),
            &format!(r#"Object([("{key}", String("{text}"))])"#),
            &format!(r#"{{"{key}":"{text}"}}"#),
        ));
    }
    // An escape in the name or the text changes how `serde_json` hands it over.
    for object in [
        r#"{"\u0024serde_json::private::Number":"1.5"}"#,
        r#"{"$serde_json::private::Number":"1\u002e5"}"#,
    ] {
        rows.push(member(
            "text",
            object,
            &format!(r#"Object([("{key}", String("1.5"))])"#),
            &format!(r#"{{"{key}":"1.5"}}"#),
        ));
    }
    let entry = |held: &str| format!(r#"("{key}", {held})"#);
    let text = entry(r#"String("1.5")"#);
    for (object, held) in [
        (
            format!(r#"{{"{key}":1.5}}"#),
            format!("Object([{}])", entry(&number("1.5"))),
        ),
        (
            format!(r#"{{"{key}":null}}"#),
            format!("Object([{}])", entry("Null")),
        ),
        (
            format!(r#"{{"{key}":"1.5","other":true}}"#),
            format!(r#"Object([{text}, ("other", Bool(true))])"#),
        ),
        (
            format!(r#"{{"other":true,"{key}":"1.5"}}"#),
            format!(r#"Object([("other", Bool(true)), {text}])"#),
        ),
        (
            format!(r#"{{"{key}":"1.5","{key}":"1.5"}}"#),
            format!("Object([{text}, {text}])"),
        ),
        (
            r#"{"$serde_json::private::RawValue":"1.5"}"#.to_owned(),
            r#"Object([("$serde_json::private::RawValue", String("1.5"))])"#.to_owned(),
        ),
        ("{}".to_owned(), "Object([])".to_owned()),
    ] {
        rows.push(member("text", &object, &held, &object));
    }
    rows.push(member(
        "value",
        &format!(r#"{{"other":true,"{key}":"1.5"}}"#),
        &format!(r#"Object([{text}, ("other", Bool(true))])"#),
        &format!(r#"{{"{key}":"1.5","other":true}}"#),
    ));
    // A map payload reads the same whichever of `kind` and `value` comes first.
    let payload = format!(r#"{{"{key}":"1.5"}}"#);
    let kind_first = format!(r#"{{"kind":"mapped","value":{payload}}}"#);
    for text in [
        kind_first.clone(),
        format!(r#"{{"value":{payload},"kind":"mapped"}}"#),
    ] {
        rows.push(Row {
            ty: "Reading",
            route: "text",
            text,
            expect: Expect::Held {
                value: format!(r#"Mapped(TextMap({{"{key}": Text("1.5")}}))"#),
                written: kind_first.clone(),
            },
        });
    }
    Generated::new().check(&rows);
}

/// With `arbitrary_precision`, `serde_json` takes the private name at the head
/// of an object for a number while it parses a `Value`, before the generated
/// crate is called.
#[trace("TC-2398", "FR-054-AC-34")]
#[test]
fn a_value_parsed_from_the_number_form_differs_only_with_arbitrary_precision() {
    let key = "$serde_json::private::Number";
    let document = |rest: &str| format!(r#"{{"value":{{"{key}":{rest}}}}}"#);
    let documents: Vec<_> = [
        r#""1.5""#,
        r#""1e400""#,
        r#""one""#,
        "1.5",
        "null",
        r#""1.5","other":true"#,
    ]
    .iter()
    .map(|rest| document(rest))
    .collect();
    let cases: Vec<_> = documents
        .iter()
        .map(|text| ("Carrier", "value", text.clone()))
        .collect();
    let generated = Generated::new();
    for (text, answer) in documents.iter().zip(generated.read(PLAIN, &cases)) {
        assert_eq!(answer["written"], *text, "{answer}");
    }
    let precise = generated.read(ARBITRARY_PRECISION, &cases);
    assert_eq!(precise[0]["written"], r#"{"value":1.5}"#, "{precise:?}");
    for (text, answer) in documents.iter().zip(&precise).skip(1) {
        assert!(answer["refused"].is_string(), "{text}: {answer}");
    }
}

#[trace("TC-2397", "FR-054-AC-33")]
#[test]
fn a_kept_member_and_an_early_payload_hold_128_bit_integers_in_both_builds() {
    let mut rows = Vec::new();
    for route in ["text", "value"] {
        rows.push(Row {
            ty: "Carrier",
            route,
            text: r#"{"value":null,"extra":18446744073709551616}"#.to_owned(),
            expect: Expect::Held {
                value: format!(
                    "Carrier {{ value: Anything(Null), unknown_members: UnknownMembers({{\"extra\": {}}}) }}",
                    number("18446744073709552000")
                ),
                written: r#"{"value":null,"extra":1.8446744073709552e+19}"#.to_owned(),
            },
        });
        rows.push(Row {
            ty: "Reading",
            route,
            text: r#"{"value":18446744073709551616,"kind":"free"}"#.to_owned(),
            expect: Expect::Held {
                value: format!("Free(Anything({}))", number("18446744073709552000")),
                written: r#"{"kind":"free","value":1.8446744073709552e+19}"#.to_owned(),
            },
        });
    }
    Generated::new().check(&rows);
}
