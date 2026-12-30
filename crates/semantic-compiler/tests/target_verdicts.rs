//! Decides every row of the cross-target verdict fixture from generated output.
//!
//! The fixture carries its own IR. Each target generates that IR through the
//! native compiler's `generate` command, and the generated Rust crate, the
//! generated TypeScript validators, the generated JSON Schema documents and the
//! two generated Python packages each decide the row values. The Python
//! targets are driven by a Rust consumer crate that embeds the interpreter.

use ix_trace_rs::trace;
use jsonschema::{Draft, Registry};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const FIXTURE: &str = include_str!("../../../fixtures/semantic/v1/target-verdicts.json");
const ROWS_FOR_RUST_AND_TYPESCRIPT: &str =
    include_str!("../../../fixtures/semantic/v1/rust-typescript-verdicts.json");
const DAY_BOUND_ROWS: &str = include_str!("../../../fixtures/semantic/v1/day-bound-verdicts.json");
const REGISTRIES: [(&str, &str); 2] = [
    (
        "conformance/diagnostic-codes.json",
        include_str!("../../../conformance/diagnostic-codes.json"),
    ),
    (
        "conformance/instance-codes.json",
        include_str!("../../../conformance/instance-codes.json"),
    ),
];
const NOT_DECIDED: &str = "not-decided";
const DRIVEN_TARGETS: [&str; 5] = [
    "json-schema",
    "rust",
    "typescript",
    "python-pydantic-v2",
    "python-dataclass",
];

/// A Rust consumer that decides each row with the generated Python models.
const PYTHON_DRIVER: &str = r#"//! Decides the fixture rows against one generated Python package.

use pyo3::exceptions::PyModuleNotFoundError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use serde_json::{json, Value};

fn main() {
    let mut args = std::env::args().skip(1);
    let rows_path = args.next().expect("the rows path");
    let package = args.next().expect("the package name");
    let rows: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(rows_path).expect("rows")).expect("rows json");
    let answers: Vec<Value> = Python::attach(|py| {
        let adapter = py.import("pydantic").unwrap().getattr("TypeAdapter").unwrap();
        rows.iter()
            .map(|row| {
                let name = row["type"].as_str().expect("row type");
                let mut code = Value::Null;
                let verdict = match py.import(format!("{package}.{name}")) {
                    Err(error)
                        if error.is_instance_of::<PyModuleNotFoundError>(py)
                            && error
                                .value(py)
                                .getattr("name")
                                .and_then(|missing| missing.extract::<String>())
                                .is_ok_and(|missing| missing == format!("{package}.{name}")) =>
                    {
                        "not-decided"
                    }
                    Err(error) => panic!("{name}: {error}"),
                    Ok(module) => {
                        let depth = PyDict::new(py);
                        depth.set_item("_parent_depth", 0).unwrap();
                        let model = adapter
                            .call((module.getattr(name).unwrap(),), Some(&depth))
                            .unwrap();
                        match model.call_method1("validate_json", (row["value"].to_string(),)) {
                            Ok(_) => "accept",
                            Err(error) if error.get_type(py).name().unwrap() == "ValidationError" => {
                                let first = error
                                    .value(py)
                                    .call_method0("errors")
                                    .unwrap()
                                    .get_item(0)
                                    .unwrap();
                                code = json!(first.get_item("type").unwrap().extract::<String>().unwrap());
                                "reject"
                            }
                            Err(error) => panic!("{name}: {error}"),
                        }
                    }
                };
                json!({ "id": row["id"], "verdict": verdict, "code": code })
            })
            .collect()
    });
    println!("{}", serde_json::to_string(&answers).expect("answers"));
}
"#;

/// Decides each row for the TypeScript validators the package exports.
const TYPESCRIPT_DRIVER: &str = r#"
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
const [rowsPath, modulePath] = process.argv.slice(1);
const validators = await import(pathToFileURL(modulePath).href);
const rows = JSON.parse(readFileSync(rowsPath, "utf8"));
const decide = ({ id, type, value }) => {
	const validate = validators[`validate${type}`];
	if (typeof validate !== "function") return { id, verdict: "not-decided" };
	const result = validate(value);
	return result.ok
		? { id, verdict: "accept" }
		: { id, verdict: "reject", code: result.errors[0].code };
};
process.stdout.write(JSON.stringify(rows.map(decide)));
"#;

/// The Rust program that decides each row against the generated crate.
const RUST_DRIVER: &str = r#"//! Decides the fixture rows against this crate.

use serde_json::{json, Value};

fn typed<T: serde::de::DeserializeOwned + serde::Serialize>(value: &Value) -> Value {
    match serde_json::from_value::<T>(value.clone()) {
        Ok(decoded) => json!({
            "verdict": "accept",
            "roundTrip": serde_json::to_value(&decoded).expect("a decoded value encodes"),
        }),
        Err(error) => json!({ "verdict": "reject", "code": registered(&error.to_string()) }),
    }
}

/// The `agent-ix.instance.` code a refusal message carries.
fn registered(message: &str) -> Value {
    message
        .find("agent-ix.instance.")
        .map(|start| {
            let rest = &message[start..];
            let end = rest
                .find(|character: char| !(character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-')))
                .unwrap_or(rest.len());
            json!(&rest[..end])
        })
        .unwrap_or(Value::Null)
}

fn extension(value: &Value) -> Value {
    let Ok(decoded) = serde_json::from_value::<@CRATE@::support::Extension>(value.clone()) else {
        return json!({ "verdict": "reject" });
    };
    let blocking: Vec<_> = @CRATE@::decide_extension(&decoded)
        .into_iter()
        .filter(|diagnostic| diagnostic.blocking())
        .collect();
    match blocking.first() {
        None => json!({
            "verdict": "accept",
            "roundTrip": serde_json::to_value(&decoded).expect("a decoded value encodes"),
        }),
        Some(diagnostic) => json!({ "verdict": "reject", "code": diagnostic.code() }),
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("the rows path");
    let rows: Vec<Value> =
        serde_json::from_str(&std::fs::read_to_string(path).expect("rows")).expect("rows json");
    let decided: Vec<Value> = rows
        .iter()
        .map(|row| {
            let value = &row["value"];
            let mut answer = match row["type"].as_str().expect("row type") {
@ARMS@
                "Extension" => extension(value),
                _ => json!({ "verdict": "not-decided" }),
            };
            answer["id"] = row["id"].clone();
            answer
        })
        .collect();
    println!("{}", serde_json::to_string(&decided).expect("answers"));
}
"#;

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).expect("the fixture is JSON")
}

/// The rows of the bounds on a day, which JSON Schema refuses at generation.
fn day_bounds() -> Value {
    serde_json::from_str(DAY_BOUND_ROWS).expect("the rows are JSON")
}

fn cases(fixture: &Value) -> &Vec<Value> {
    fixture["cases"].as_array().expect("fixture cases")
}

/// The rows the drivers read: the identity, type and value of each case.
fn rows(fixture: &Value) -> Value {
    Value::Array(
        cases(fixture)
            .iter()
            .map(|case| json!({ "id": case["id"], "type": case["type"], "value": case["value"] }))
            .collect(),
    )
}

fn generate(fixture: &Value, target: &str, scratch: &Path) -> PathBuf {
    generate_with_manifest(fixture, target, scratch).0
}

/// Generates the fixture's document and returns the output directory and the
/// manifest the compiler printed.
fn generate_with_manifest(fixture: &Value, target: &str, scratch: &Path) -> (PathBuf, Value) {
    let ir = scratch.join("ir.json");
    fs::write(&ir, serde_json::to_vec(&fixture["ir"]).unwrap()).unwrap();
    let out = scratch.join(target);
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", target, "--ir"])
        .arg(&ir)
        .arg("--out-root")
        .arg(&out)
        .output()
        .expect("native compiler invocation");
    assert!(
        result.status.success(),
        "{target}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let manifest = serde_json::from_slice(&result.stdout).expect("generation manifest");
    (out, manifest)
}

fn verdicts(answers: &Value) -> BTreeMap<String, String> {
    answers
        .as_array()
        .expect("one answer list")
        .iter()
        .map(|answer| {
            (
                answer["id"].as_str().expect("answer id").to_owned(),
                answer["verdict"].as_str().expect("verdict").to_owned(),
            )
        })
        .collect()
}

/// Checks that every target whose contract verdict for a row is reject returns
/// the code the row names.
fn assert_codes(fixture: &Value, target: &str, answers: &Value) {
    let answers = answers.as_array().expect("one answer list");
    for case in cases(fixture) {
        let Some(code) = case.get("diagnosticCode") else {
            continue;
        };
        if case["verdicts"][target] != "reject" {
            continue;
        }
        let answer = answers
            .iter()
            .find(|answer| answer["id"] == case["id"])
            .expect("an answer for the row");
        assert_eq!(&answer["code"], code, "{target}: {}", case["id"]);
    }
}

/// Compares what a target returned with the fixture's contract verdicts and
/// with its divergence register, in both directions.
fn assert_target(fixture: &Value, target: &str, actual: &BTreeMap<String, String>) {
    for entry in fixture["knownDivergences"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        let named = entry["target"].as_str().unwrap_or_default();
        assert!(
            DRIVEN_TARGETS.contains(&named),
            "a divergence names the target {named:?}, which no test drives"
        );
    }
    let register: BTreeMap<_, _> = fixture["knownDivergences"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|entry| entry["target"] == target)
        .map(|entry| {
            (
                entry["row"].as_str().expect("divergence row"),
                entry["returned"].as_str().expect("returned verdict"),
            )
        })
        .collect();
    let mut problems = Vec::new();
    for case in cases(fixture) {
        let id = case["id"].as_str().expect("case id");
        let contract = case["verdicts"][target].as_str().expect("target verdict");
        let returned = actual.get(id).map(String::as_str).unwrap_or("missing");
        match register.get(id) {
            Some(registered) => {
                if *registered == contract || returned != *registered {
                    problems.push(format!(
                        "{id}: register says {registered}, contract {contract}, returned {returned}"
                    ));
                }
            }
            None if returned != contract => {
                problems.push(format!("{id}: contract {contract}, returned {returned}"));
            }
            None => {}
        }
    }
    let known: BTreeSet<_> = cases(fixture)
        .iter()
        .filter_map(|case| case["id"].as_str())
        .collect();
    for row in register.keys() {
        if !known.contains(row) {
            problems.push(format!("{row}: registered for no row"));
        }
    }
    assert!(problems.is_empty(), "{target}: {problems:#?}");
}

#[trace("TC-707", "FR-059-AC-10")]
#[trace("TC-2005", "FR-156-AC-20")]
#[test]
fn every_diagnostic_code_the_fixture_names_is_registered() {
    let fixture = fixture();
    let registries: Vec<Value> = REGISTRIES
        .iter()
        .map(|(_, text)| serde_json::from_str(text).expect("a diagnostic registry"))
        .collect();
    let registered: BTreeSet<_> = registries
        .iter()
        .flat_map(|registry| registry["codes"].as_array().expect("registry codes"))
        .filter_map(|entry| entry["code"].as_str())
        .collect();
    let mut named = 0;
    for case in cases(&fixture) {
        if let Some(code) = case.get("diagnosticCode").and_then(Value::as_str) {
            named += 1;
            assert!(registered.contains(code), "{}: {code}", case["id"]);
        }
    }
    assert!(named > 0, "the fixture names no registry code");
    let named: Vec<_> = REGISTRIES.iter().map(|(path, _)| json!(path)).collect();
    assert_eq!(fixture["diagnosticRegistries"], Value::Array(named));
    assert!(fixture.get("diagnosticRegistry").is_none());
}

#[trace("TC-707", "TC-1972", "FR-059-AC-10", "FR-090-AC-23")]
#[trace("TC-2070", "FR-054-AC-25", "FR-066-AC-38")]
#[trace("TC-2071", "FR-100-AC-18")]
#[trace("TC-2100", "FR-100-AC-19")]
#[trace("TC-2133", "FR-054-AC-27")]
#[trace(
    "TC-2201",
    "FR-100-AC-37",
    "FR-100-AC-38",
    "FR-100-AC-45",
    "FR-100-AC-47"
)]
#[trace("TC-2134", "FR-156-AC-39", "FR-100-AC-26")]
#[trace(
    "TC-2000",
    "FR-156-AC-1",
    "FR-156-AC-2",
    "FR-156-AC-3",
    "FR-156-AC-4",
    "FR-156-AC-5",
    "FR-156-AC-6",
    "FR-156-AC-23",
    "TC-2051",
    "FR-066-AC-37",
    "FR-156-AC-31",
    "FR-054-AC-24"
)]
#[trace(
    "TC-2200",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[trace(
    "TC-2211",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[trace("TC-2212", "FR-100-AC-49", "FR-100-AC-50")]
#[trace("TC-2200", "FR-054-AC-31")]
#[trace("TC-2240", "FR-054-AC-32", "FR-100-AC-55")]
#[trace("TC-2242", "FR-100-AC-53")]
#[trace("TC-2243", "FR-100-AC-54")]
#[trace("TC-2244", "FR-100-AC-56", "FR-156-AC-43")]
#[trace("TC-2245", "FR-156-AC-44")]
#[trace(
    "TC-2251",
    "TC-2256",
    "FR-100-AC-59",
    "FR-100-AC-60",
    "FR-100-AC-61",
    "FR-100-AC-64",
    "FR-100-AC-66"
)]
#[trace("TC-2254", "FR-156-AC-45")]
#[test]
fn the_generated_rust_crate_decides_every_row() {
    decide_with_rust(fixture());
}

/// Rows only Rust and TypeScript decide: a bound over a date or timestamp and
/// uniqueness over members that hold decimals and float32 numbers, which JSON
/// Schema refuses at generation, as the Python targets do but for a date.
#[trace("TC-2166", "FR-100-AC-28")]
#[trace("TC-2167", "FR-100-AC-35")]
#[trace("TC-2202", "FR-100-AC-39", "FR-054-AC-30")]
#[trace("TC-2200", "FR-100-AC-51")]
#[trace("TC-2699", "FR-032-AC-11")]
#[test]
fn the_generated_rust_crate_decides_the_rows_only_rust_and_typescript_decide() {
    decide_with_rust(
        serde_json::from_str(ROWS_FOR_RUST_AND_TYPESCRIPT).expect("the rows are JSON"),
    );
}

#[trace("TC-2688", "FR-032-AC-12")]
#[test]
fn the_generated_rust_crate_decides_the_bounds_on_a_day() {
    decide_with_rust(day_bounds());
}

fn decide_with_rust(fixture: Value) {
    let scratch = tempfile::tempdir().unwrap();
    let crate_root = generate(&fixture, "rust", scratch.path());
    let manifest = fs::read_to_string(crate_root.join("Cargo.toml")).unwrap();
    let name = manifest
        .lines()
        .find_map(|line| line.strip_prefix("name = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .expect("the crate name")
        .replace('-', "_");
    fs::write(
        crate_root.join("Cargo.toml"),
        format!("{manifest}\n[dev-dependencies]\nserde_json = \"=1.0.157\"\n"),
    )
    .unwrap();
    let types: BTreeSet<_> = cases(&fixture)
        .iter()
        .filter_map(|case| case["type"].as_str())
        .filter(|name| *name != "Extension")
        .collect();
    let arms = types
        .iter()
        .map(|ty| format!("                \"{ty}\" => typed::<{name}::{ty}>(value),"))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(
        crate_root.join("Cargo.lock"),
        include_str!("target_verdicts/rust-crate.Cargo.lock.in"),
    )
    .unwrap();
    fs::create_dir(crate_root.join("examples")).unwrap();
    fs::write(
        crate_root.join("examples/decide.rs"),
        RUST_DRIVER
            .replace("@CRATE@", &name)
            .replace("@ARMS@", &arms),
    )
    .unwrap();
    let rows_path = scratch.path().join("rows.json");
    fs::write(&rows_path, rows(&fixture).to_string()).unwrap();
    let run = Command::new(env!("CARGO"))
        .args([
            "run",
            "--offline",
            "--locked",
            "--quiet",
            "-j",
            "4",
            "--example",
            "decide",
            "--",
        ])
        .arg(&rows_path)
        .current_dir(&crate_root)
        .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc"))
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TARGET_DIR", scratch.path().join("target"))
        .output()
        .expect("cargo run");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let answers: Value = serde_json::from_slice(&run.stdout).expect("driver answers");
    assert_target(&fixture, "rust", &verdicts(&answers));

    for (case, answer) in cases(&fixture).iter().zip(answers.as_array().unwrap()) {
        if answer["verdict"] == "accept" {
            assert_eq!(
                answer["roundTrip"], case["canonicalSemanticValue"],
                "{}: the accepted value did not round-trip",
                case["id"]
            );
        }
    }
    assert_codes(&fixture, "rust", &answers);
}

#[trace("TC-1972", "FR-090-AC-23", "FR-066-AC-20")]
#[trace("TC-2699", "FR-032-AC-11")]
#[trace("TC-2000", "FR-156-AC-1", "FR-156-AC-3", "FR-156-AC-23")]
#[trace("TC-2051", "FR-066-AC-37", "FR-156-AC-31")]
#[trace(
    "TC-2164",
    "FR-066-AC-41",
    "FR-066-AC-42",
    "FR-100-AC-30",
    "FR-100-AC-33",
    "FR-100-AC-34"
)]
#[trace("TC-2071", "FR-100-AC-18")]
#[trace("TC-2100", "FR-100-AC-19")]
#[trace("TC-2133", "FR-054-AC-27")]
#[trace(
    "TC-2201",
    "FR-100-AC-37",
    "FR-100-AC-38",
    "FR-100-AC-45",
    "FR-100-AC-47"
)]
#[trace("TC-2134", "FR-156-AC-39", "FR-100-AC-26")]
#[trace("TC-2070", "FR-066-AC-38")]
#[trace(
    "TC-2200",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[trace(
    "TC-2211",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[trace("TC-2212", "FR-100-AC-49", "FR-100-AC-50")]
#[trace("TC-2246", "FR-066-AC-45")]
#[trace("TC-2240", "FR-054-AC-32", "FR-100-AC-55")]
#[trace("TC-2242", "FR-100-AC-53")]
#[trace("TC-2243", "FR-100-AC-54")]
#[trace("TC-2244", "FR-100-AC-56", "FR-156-AC-43")]
#[trace("TC-2245", "FR-156-AC-44")]
#[trace(
    "TC-2251",
    "TC-2256",
    "FR-100-AC-59",
    "FR-100-AC-60",
    "FR-100-AC-61",
    "FR-100-AC-64",
    "FR-100-AC-66"
)]
#[trace("TC-2254", "FR-156-AC-45")]
#[trace("TC-2259", "FR-100-AC-67")]
#[test]
fn the_generated_typescript_validators_decide_every_row() {
    decide_with_typescript(fixture());
    every_schema_pattern_compiles_with_the_unicode_flag(&fixture());
}

/// A schema `pattern` is read with the `u` flag, so each one the schema backend
/// writes for the fixture compiles under it.
fn every_schema_pattern_compiles_with_the_unicode_flag(fixture: &Value) {
    fn collect(value: &Value, patterns: &mut Vec<String>) {
        match value {
            Value::Object(entries) => {
                for (key, inner) in entries {
                    match (key.as_str(), inner) {
                        ("pattern", Value::String(text)) => patterns.push(text.clone()),
                        _ => collect(inner, patterns),
                    }
                }
            }
            Value::Array(items) => items.iter().for_each(|item| collect(item, patterns)),
            _ => {}
        }
    }
    let scratch = tempfile::tempdir().unwrap();
    let out = generate(fixture, "json-schema", scratch.path());
    let mut patterns = Vec::new();
    for entry in fs::read_dir(&out).unwrap() {
        let document: Value =
            serde_json::from_slice(&fs::read(entry.unwrap().path()).unwrap()).unwrap();
        collect(&document, &mut patterns);
    }
    assert!(patterns.len() > 100, "{} patterns", patterns.len());
    let listed = scratch.path().join("patterns.json");
    fs::write(&listed, serde_json::to_string(&patterns).unwrap()).unwrap();
    let run = Command::new("node")
        .args(["--input-type=module", "-e", UNICODE_PATTERN_DRIVER])
        .arg(&listed)
        .output()
        .expect("node");
    assert!(
        run.status.success(),
        "a schema pattern does not compile with the u flag: {}",
        String::from_utf8_lossy(&run.stderr)
    );
}

const UNICODE_PATTERN_DRIVER: &str = r#"
import { readFileSync } from "node:fs";
const bad = JSON.parse(readFileSync(process.argv[1], "utf8")).filter((text) => {
  try {
    new RegExp(text, "u");
    return false;
  } catch {
    return true;
  }
});
if (bad.length > 0) {
  console.error(JSON.stringify(bad));
  process.exit(1);
}
"#;

#[trace("TC-2166", "FR-100-AC-28", "FR-066-AC-42")]
#[trace("TC-2167", "FR-100-AC-35")]
#[trace("TC-2202", "FR-100-AC-39", "FR-066-AC-44")]
#[trace("TC-2200", "FR-100-AC-51")]
#[trace("TC-2699", "FR-032-AC-11")]
#[test]
fn the_generated_typescript_validators_decide_the_rows_only_rust_and_typescript_decide() {
    decide_with_typescript(
        serde_json::from_str(ROWS_FOR_RUST_AND_TYPESCRIPT).expect("the rows are JSON"),
    );
}

#[trace("TC-2688", "FR-032-AC-12")]
#[test]
fn the_generated_typescript_validators_decide_the_bounds_on_a_day() {
    decide_with_typescript(day_bounds());
}

fn decide_with_typescript(fixture: Value) {
    let scratch = tempfile::tempdir().unwrap();
    let package = generate(&fixture, "typescript", scratch.path());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let compiled = scratch.path().join("compiled");
    let tsc = Command::new(root.join("node_modules/.bin/tsc"))
        .args([
            "--ignoreConfig",
            "--module",
            "NodeNext",
            "--moduleResolution",
            "NodeNext",
            "--target",
            "ES2022",
            "--declaration",
            "false",
            "--skipLibCheck",
            "--outDir",
        ])
        .arg(&compiled)
        .arg(package.join("validators.ts"))
        .output()
        .expect("the pinned TypeScript compiler");
    assert!(
        tsc.status.success(),
        "{}",
        String::from_utf8_lossy(&tsc.stdout)
    );
    fs::write(compiled.join("package.json"), r#"{"type":"module"}"#).unwrap();
    let rows_path = scratch.path().join("rows.json");
    fs::write(&rows_path, rows(&fixture).to_string()).unwrap();
    let run = Command::new("node")
        .args(["--input-type=module", "-e", TYPESCRIPT_DRIVER])
        .arg(&rows_path)
        .arg(compiled.join("validators.js"))
        .output()
        .expect("node");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let answers: Value = serde_json::from_slice(&run.stdout).expect("driver answers");
    assert_target(&fixture, "typescript", &verdicts(&answers));
    assert_codes(&fixture, "typescript", &answers);
}

#[trace("TC-2070", "FR-066-AC-38")]
#[trace("TC-2071", "FR-100-AC-18")]
#[trace("TC-2100", "FR-100-AC-19")]
#[trace("TC-2133", "FR-054-AC-27")]
#[trace(
    "TC-2201",
    "FR-100-AC-37",
    "FR-100-AC-38",
    "FR-100-AC-45",
    "FR-100-AC-47"
)]
#[trace("TC-2134", "FR-156-AC-39", "FR-100-AC-26")]
#[trace("TC-2051", "FR-066-AC-37")]
#[trace(
    "TC-2164",
    "FR-066-AC-41",
    "FR-066-AC-42",
    "FR-100-AC-30",
    "FR-100-AC-33",
    "FR-100-AC-34"
)]
#[trace("TC-1972", "FR-090-AC-23", "FR-100-AC-16", "FR-100-AC-17")]
#[trace("TC-2699", "FR-032-AC-11")]
#[trace(
    "TC-2200",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[trace(
    "TC-2211",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[trace("TC-2212", "FR-100-AC-49", "FR-100-AC-50")]
#[trace("TC-2240", "FR-054-AC-32", "FR-100-AC-55")]
#[trace("TC-2242", "FR-100-AC-53")]
#[trace("TC-2243", "FR-100-AC-54")]
#[trace("TC-2244", "FR-100-AC-56", "FR-156-AC-43")]
#[trace("TC-2245", "FR-156-AC-44")]
#[trace(
    "TC-2251",
    "TC-2256",
    "FR-100-AC-59",
    "FR-100-AC-60",
    "FR-100-AC-61",
    "FR-100-AC-64",
    "FR-100-AC-66",
    "FR-100-AC-67"
)]
#[trace("TC-2254", "FR-156-AC-45")]
#[test]
fn the_generated_json_schema_decides_every_row() {
    let fixture = fixture();
    let scratch = tempfile::tempdir().unwrap();
    let (out, manifest) = generate_with_manifest(&fixture, "json-schema", scratch.path());
    let advisories: Vec<&str> = manifest["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["code"] == "agent-ix.compiler.CONSTRUCT_MEMBER_UNENFORCED")
        .filter_map(|entry| entry["message"].as_str())
        .collect();
    let mut documents = BTreeMap::new();
    let mut registry = Registry::new();
    for entry in fs::read_dir(&out).unwrap() {
        let path = entry.unwrap().path();
        let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
        let document: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        if let Some(id) = document["$id"].as_str() {
            registry = registry
                .add(id, Draft::Draft202012.create_resource(document.clone()))
                .expect("a schema resource");
            documents.insert(stem, document);
        }
    }
    let registry = registry.prepare().expect("the schema registry");
    let actual: BTreeMap<_, _> = cases(&fixture)
        .iter()
        .map(|case| {
            let id = case["id"].as_str().unwrap().to_owned();
            let verdict = match documents.get(case["type"].as_str().unwrap()) {
                None => NOT_DECIDED,
                Some(schema) => {
                    let validator = jsonschema::draft202012::options()
                        .should_validate_formats(true)
                        .with_registry(&registry)
                        .build(schema)
                        .expect("a generated schema compiles");
                    let declared = case["exercises"].as_str().is_some_and(|member| {
                        let carried = format!("carries {member} as data and enforces none");
                        advisories.iter().any(|message| message.contains(&carried))
                    });
                    if !validator.is_valid(&case["value"]) {
                        "reject"
                    } else if declared {
                        NOT_DECIDED
                    } else {
                        "accept"
                    }
                }
            };
            (id, verdict.to_owned())
        })
        .collect();
    assert_target(&fixture, "json-schema", &actual);
}

fn python_site_packages(root: &Path) -> PathBuf {
    let environment = std::env::var_os("VIRTUAL_ENV")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(".venv"));
    fs::read_dir(environment.join("lib"))
        .expect("the Python environment: run `poetry install`")
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("site-packages"))
        .find(|path| path.is_dir())
        .expect("a site-packages directory")
}

#[trace("TC-2688", "FR-032-AC-12", "FR-156-AC-52")]
#[test]
fn the_generated_python_models_decide_the_bounds_on_a_day() {
    for target in ["python-pydantic-v2", "python-dataclass"] {
        decide_with_python(&day_bounds(), target);
    }
}

fn decide_with_python(fixture: &Value, target: &str) {
    let scratch = tempfile::tempdir().unwrap();
    let generated = generate(fixture, target, scratch.path());
    let package = "generated_models";
    let site_root = scratch.path().join("site");
    fs::create_dir(&site_root).unwrap();
    fs::rename(&generated, site_root.join(package)).unwrap();
    let consumer = scratch.path().join("consumer");
    fs::create_dir_all(consumer.join("src")).unwrap();
    fs::write(consumer.join("src/main.rs"), PYTHON_DRIVER).unwrap();
    fs::write(
        consumer.join("Cargo.toml"),
        include_str!("target_verdicts/python-consumer.Cargo.toml.in"),
    )
    .unwrap();
    fs::write(
        consumer.join("Cargo.lock"),
        include_str!("target_verdicts/python-consumer.Cargo.lock.in"),
    )
    .unwrap();
    let rows_path = scratch.path().join("rows.json");
    fs::write(&rows_path, rows(fixture).to_string()).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let site = python_site_packages(&root);
    let python = site.ancestors().nth(3).unwrap().join("bin/python");
    let run = Command::new(env!("CARGO"))
        .args(["run", "--offline", "--locked", "-j", "4", "--quiet", "--"])
        .arg(&rows_path)
        .arg(package)
        .current_dir(&consumer)
        .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc"))
        .env("CARGO_TARGET_DIR", scratch.path().join("target"))
        .env("PYO3_PYTHON", python)
        .env(
            "PYTHONPATH",
            std::env::join_paths([site, site_root]).unwrap(),
        )
        .output()
        .expect("cargo run");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let answers: Value = serde_json::from_slice(&run.stdout).expect("driver answers");
    assert_target(fixture, target, &verdicts(&answers));
    assert_codes(fixture, target, &answers);
}

#[trace("TC-1972", "FR-090-AC-23", "FR-100-AC-16", "FR-100-AC-17")]
#[trace("TC-2699", "FR-032-AC-11")]
#[trace("TC-2000", "FR-156-AC-1", "FR-156-AC-3", "FR-156-AC-23")]
#[trace("TC-2051", "FR-066-AC-37", "FR-156-AC-31")]
#[trace(
    "TC-2164",
    "FR-066-AC-41",
    "FR-066-AC-42",
    "FR-100-AC-30",
    "FR-100-AC-33",
    "FR-100-AC-34"
)]
#[trace("TC-2071", "FR-100-AC-18")]
#[trace("TC-2100", "FR-100-AC-19")]
#[trace("TC-2133", "FR-054-AC-27")]
#[trace(
    "TC-2201",
    "FR-100-AC-37",
    "FR-100-AC-38",
    "FR-100-AC-45",
    "FR-100-AC-47"
)]
#[trace("TC-2134", "FR-156-AC-39", "FR-100-AC-26")]
#[trace("TC-2070", "FR-066-AC-38")]
#[trace(
    "TC-2200",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[trace(
    "TC-2211",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[trace("TC-2212", "FR-100-AC-49", "FR-100-AC-50")]
#[trace("TC-2210", "FR-156-AC-40")]
#[trace("TC-2240", "FR-054-AC-32", "FR-100-AC-55")]
#[trace("TC-2242", "FR-100-AC-53")]
#[trace("TC-2243", "FR-100-AC-54")]
#[trace("TC-2244", "FR-100-AC-56", "FR-156-AC-43")]
#[trace("TC-2245", "FR-156-AC-44")]
#[trace(
    "TC-2251",
    "TC-2256",
    "FR-100-AC-59",
    "FR-100-AC-60",
    "FR-100-AC-61",
    "FR-100-AC-64",
    "FR-100-AC-66"
)]
#[trace("TC-2254", "FR-156-AC-45")]
#[test]
fn the_generated_pydantic_models_decide_every_row() {
    decide_with_python(&fixture(), "python-pydantic-v2");
}

#[trace("TC-1972", "FR-090-AC-23", "FR-100-AC-16", "FR-100-AC-17")]
#[trace("TC-2699", "FR-032-AC-11")]
#[trace("TC-2000", "FR-156-AC-1", "FR-156-AC-3", "FR-156-AC-23")]
#[trace("TC-2051", "FR-066-AC-37", "FR-156-AC-31")]
#[trace(
    "TC-2164",
    "FR-066-AC-41",
    "FR-066-AC-42",
    "FR-100-AC-30",
    "FR-100-AC-33",
    "FR-100-AC-34"
)]
#[trace("TC-2071", "FR-100-AC-18")]
#[trace("TC-2100", "FR-100-AC-19")]
#[trace("TC-2133", "FR-054-AC-27")]
#[trace(
    "TC-2201",
    "FR-100-AC-37",
    "FR-100-AC-38",
    "FR-100-AC-45",
    "FR-100-AC-47"
)]
#[trace("TC-2134", "FR-156-AC-39", "FR-100-AC-26")]
#[trace("TC-2070", "FR-066-AC-38")]
#[trace(
    "TC-2200",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[trace(
    "TC-2211",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[trace("TC-2212", "FR-100-AC-49", "FR-100-AC-50")]
#[trace("TC-2210", "FR-156-AC-40")]
#[trace("TC-2240", "FR-054-AC-32", "FR-100-AC-55")]
#[trace("TC-2242", "FR-100-AC-53")]
#[trace("TC-2243", "FR-100-AC-54")]
#[trace("TC-2244", "FR-100-AC-56", "FR-156-AC-43")]
#[trace("TC-2245", "FR-156-AC-44")]
#[trace(
    "TC-2251",
    "TC-2256",
    "FR-100-AC-59",
    "FR-100-AC-60",
    "FR-100-AC-61",
    "FR-100-AC-64",
    "FR-100-AC-66"
)]
#[trace("TC-2254", "FR-156-AC-45")]
#[test]
fn the_generated_dataclass_models_decide_every_row() {
    decide_with_python(&fixture(), "python-dataclass");
}

/// Every target refuses each pattern once, where it is declared: on a type
/// and on a member.
fn assert_refused_by_every_target_once(regexes: &[&str], named: &str) {
    let fixture = fixture();
    let scratch = tempfile::tempdir().unwrap();
    for &regex in regexes {
        for (type_name, field) in [("PrefA", None), ("Pinned", Some("code"))] {
            let mut ir = fixture["ir"].clone();
            let node = ir["types"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|node| node["displayName"] == type_name)
                .expect("a type with a pattern");
            let constraints = match field {
                None => &mut node["constraints"],
                Some(name) => {
                    let member = node["fields"]
                        .as_array_mut()
                        .unwrap()
                        .iter_mut()
                        .find(|member| member["name"] == name)
                        .expect("a member with a pattern");
                    &mut member["constraints"]
                }
            };
            for constraint in constraints.as_array_mut().unwrap() {
                if constraint["keyword"] == "pattern" {
                    constraint["operands"]["regex"] = json!(regex);
                }
            }
            let path = scratch.path().join("refused.ir.json");
            fs::write(&path, serde_json::to_vec(&ir).unwrap()).unwrap();
            for target in DRIVEN_TARGETS {
                let out = scratch.path().join(format!("refused-{target}"));
                let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
                    .args(["generate", "--target", target, "--ir"])
                    .arg(&path)
                    .arg("--out-root")
                    .arg(&out)
                    .output()
                    .expect("native compiler invocation");
                assert!(!result.status.success(), "{target} {regex} {type_name}");
                let manifest: Value = serde_json::from_slice(&result.stdout).expect("manifest");
                let codes: Vec<_> = manifest["diagnostics"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|diagnostic| diagnostic["code"].as_str().unwrap().to_owned())
                    .collect();
                assert_eq!(
                    codes,
                    ["agent-ix.rust-backend.UNSUPPORTED_PATTERN"],
                    "{target} {regex} {type_name}"
                );
                let message = manifest["diagnostics"][0]["message"].as_str().unwrap();
                assert!(
                    message.contains(named),
                    "{target} {regex} {type_name}: {message}"
                );
            }
        }
    }
}

/// Every target refuses a pattern the Rust matcher cannot lower, once, where
/// it is declared: on a type and on a member.
#[trace("TC-2247", "FR-100-AC-57")]
#[test]
fn a_pattern_the_rust_matcher_refuses_is_refused_by_every_target_once() {
    assert_refused_by_every_target_once(
        &[
            r"^a\b",
            r"^(?=a)a$",
            r"^(a)\1$",
            r"^\p{L}$",
            r"^\u{41}$",
            r"^(?<n>a)$",
            r"^[^\S x]$",
            r"^[]$",
            r"^[]a]$",
        ],
        "",
    );
}

#[trace("TC-2250", "FR-100-AC-58")]
#[test]
fn a_quantifier_with_no_atom_is_refused_by_every_target_once() {
    assert_refused_by_every_target_once(
        &[
            r"^a{1,2}{3}$",
            r"^a{2}{3}$",
            r"^a+{2}$",
            r"^a?{2}$",
            r"^{3}$",
            r"^(?:{3})$",
            r"^a|{3}$",
            r"^(?:ab){2}{3}$",
        ],
        "a quantifier with no atom",
    );
}

#[trace("TC-2252", "FR-100-AC-62")]
#[test]
fn a_wide_atom_that_counts_astral_characters_differently_is_refused_by_every_target_once() {
    assert_refused_by_every_target_once(
        &[
            r"^.{2}$",
            r"^.+.+$",
            r"^[\s\S]{3}$",
            r"^.?.?$",
            r"^.{0,5}$",
            r"^(?:a|.)*$",
            r"^(?:.*a)+$",
            r"^.*a.$",
            r"^.$|^.*$",
            r"^.(?:,|$)",
            r"(?:^|a).$",
            r"(?:^|,)[^,](?:,|$)",
            r"(?:^|\s)\S(?:\s|$)",
        ],
        "outside the Basic Multilingual Plane",
    );
}

#[trace("TC-2253", "FR-100-AC-63")]
#[test]
fn a_surrogate_or_a_split_astral_character_is_refused_by_every_target_once() {
    assert_refused_by_every_target_once(
        &[
            "^\u{1F600}+$",
            "^[\u{1F600}]$",
            r"^\ud83d$",
            r"^[\ud83d]$",
            r"^[\ud800-\udfff]$",
            r"^😀+$",
        ],
        "outside the Basic Multilingual Plane",
    );
}

#[trace("TC-2257", "FR-100-AC-65")]
#[test]
fn an_identity_escape_of_a_letter_or_digit_is_refused_by_every_target_once() {
    assert_refused_by_every_target_once(
        &[
            r"^\A$", r"^a\Z", r"^\e$", r"^\i$", r"^\y$", r"^[\i]$", r"^[\Q]$",
        ],
        "an identity escape of a letter",
    );
    assert_refused_by_every_target_once(&[r"^[\1]$"], "");
}
