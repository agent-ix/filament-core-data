//! The C99 export, compiled with the strict flags of the contract and run under
//! the address and undefined-behaviour sanitizers.

use agent_ix_semantic_ir::json::{parse, to_canonical_string};
use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

const VERDICTS: &str = include_str!("../../../fixtures/semantic/v1/target-verdicts.json");
const SHARED: &str = include_str!("../../../fixtures/semantic/v1/rust-typescript-verdicts.json");
const DAY_BOUNDS: &str = include_str!("../../../fixtures/semantic/v1/day-bound-verdicts.json");
const STRICT: [&str; 5] = ["-std=c99", "-pedantic", "-Wall", "-Wextra", "-Werror"];

fn bounds() -> Value {
    json!({ "stringBytes": 512, "bytes": 256, "items": 16, "mapEntries": 16,
        "depth": 32, "nodes": 16, "rawJsonBytes": 1024 })
}

fn run(ir: &Value, bounds: Option<&Value>, scratch: &Path) -> Output {
    fs::write(scratch.join("ir.json"), serde_json::to_vec(ir).unwrap()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"));
    command.args(["generate", "--target", "c99", "--ir"]);
    command.arg(scratch.join("ir.json"));
    command.arg("--out-root").arg(scratch.join("c99"));
    if let Some(bounds) = bounds {
        let path = scratch.join("bounds.json");
        fs::write(&path, serde_json::to_vec(bounds).unwrap()).unwrap();
        command.arg("--c99-bounds").arg(path);
    }
    command.output().expect("native compiler invocation")
}

fn generated(ir: &Value, bounds: &Value) -> TempDir {
    let scratch = tempfile::tempdir().unwrap();
    let output = run(ir, Some(bounds), scratch.path());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    scratch
}

fn succeeded(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn package(scratch: &TempDir) -> String {
    fs::read_dir(scratch.path().join("c99"))
        .unwrap()
        .filter_map(|entry| entry.unwrap().file_name().into_string().ok())
        .find_map(|name| {
            name.strip_suffix(".h")
                .filter(|name| *name != "agx_runtime")
                .map(str::to_owned)
        })
        .expect("a package header")
}

/// Compiles a driver that decodes one JSON text a line, after the name of its type.
fn driver(scratch: &TempDir, types: &[&str]) -> PathBuf {
    let root = scratch.path().join("c99");
    let package = package(scratch);
    let header = fs::read_to_string(root.join(format!("{package}.h"))).unwrap();
    let pooled = header.contains(&format!("}} {package}_pools;"));
    let (state, pools) = if pooled {
        (format!("static {package}_pools pools;\n"), " &pools,")
    } else {
        (String::new(), "")
    };
    let mut rows = String::new();
    let mut values = String::new();
    for name in types {
        let own = format!("{package}_{name}");
        // The verdict of an envelope is that of its decision, with nothing admitted.
        let decided = if *name == "Extension" {
            format!(" && {own}_decide(&value_{name}, NULL, 0, &error)")
        } else {
            String::new()
        };
        let clear = if pooled {
            "memset(&pools, 0, sizeof pools); "
        } else {
            ""
        };
        let _ = writeln!(values, "static {own} value_{name};");
        let _ = writeln!(
            rows,
            "    if (strcmp(line, \"{name}\") == 0) {{ {clear}known = true; ok = {own}_decode(json, strlen(json), &value_{name},{pools} &error){decided} && {own}_encode(&value_{name},{pools} out, sizeof out, &size, &error); }}"
        );
    }
    let text = format!(
        "#include \"{package}.h\"\n#include <stdio.h>\n#include <string.h>\nstatic char line[1 << 20], out[1 << 20];\n{state}{values}int main(void) {{\n  agx_error error;\n  size_t size;\n  while (fgets(line, sizeof line, stdin) != NULL) {{\n    char *json = strchr(line, '\\t');\n    bool ok = false, known = false;\n    line[strcspn(line, \"\\n\")] = 0;\n    *json++ = 0;\n{rows}    if (!known) return 2;\n    if (ok) printf(\"accept\\t%s\\n\", out);\n    else printf(\"reject\\t%s\\t%d\\t%s\\t%s\\n\", error.code ? error.code : \"-\", (int)error.status, error.path, error.reason);\n  }}\n  return 0;\n}}\n"
    );
    fs::write(root.join("driver.c"), text).unwrap();
    let binary = scratch.path().join("driver");
    let output = Command::new("cc")
        .args(STRICT)
        .args([
            "-g",
            "-O1",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=all",
        ])
        .current_dir(&root)
        .args(["driver.c", "agx_runtime.c", &format!("{package}.c"), "-o"])
        .arg(&binary)
        .output()
        .expect("a C compiler");
    succeeded(&output);
    binary
}

/// Runs a driver over the text and returns what it prints.
fn piped(binary: &Path, input: String) -> String {
    let mut child = Command::new(binary)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    succeeded(&output);
    String::from_utf8(output.stdout).unwrap()
}

fn answers(binary: &Path, rows: &[(String, String)]) -> Vec<Vec<String>> {
    let mut input = String::new();
    for (name, json) in rows {
        let _ = writeln!(input, "{name}\t{json}");
    }
    let lines: Vec<Vec<String>> = piped(binary, input)
        .lines()
        .map(|line| line.split('\t').map(str::to_owned).collect())
        .collect();
    assert_eq!(lines.len(), rows.len());
    lines
}

fn decide(fixture: &str) {
    let fixture: Value = serde_json::from_str(fixture).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let scratch = generated(&fixture["ir"], &bounds());
    let mut types: Vec<_> = cases
        .iter()
        .map(|case| case["type"].as_str().unwrap())
        .collect();
    types.sort_unstable();
    types.dedup();
    let binary = driver(&scratch, &types);
    let rows: Vec<_> = cases
        .iter()
        .map(|case| {
            (
                case["type"].as_str().unwrap().to_owned(),
                case["value"].to_string(),
            )
        })
        .collect();
    let mut problems = Vec::new();
    for (case, answer) in cases.iter().zip(answers(&binary, &rows)) {
        // The rows Rust and TypeScript decide alone have no column of their own.
        let column = case["verdicts"]
            .get("c99")
            .unwrap_or(&case["verdicts"]["rust"]);
        let wanted = column.as_str().unwrap();
        let code = case.get("diagnosticCode").and_then(Value::as_str);
        if answer[0] != wanted || (wanted == "reject" && code.is_some_and(|code| code != answer[1]))
        {
            problems.push(format!(
                "{}: {wanted} {code:?}, returned {answer:?}",
                case["id"]
            ));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[trace("TC-2680", "FR-198-AC-1")]
#[test]
fn the_generated_c_decides_every_row_of_the_target_verdicts() {
    decide(VERDICTS);
}

#[trace("TC-2680", "FR-198-AC-1")]
#[test]
fn the_generated_c_decides_the_rows_of_rust_and_typescript() {
    decide(SHARED);
}

#[trace("TC-2688", "FR-032-AC-12", "FR-198-AC-1")]
#[test]
fn the_generated_c_decides_the_bounds_on_a_day() {
    decide(DAY_BOUNDS);
}

const CORE: &str = include_str!("../../../conformance/bases/core-2-0.json");
const INSTANCES: [(&str, &str); 4] = [
    (
        include_str!("../../../test/fixtures/backends/typescript/instances/ir/constraints.ir.json"),
        include_str!("../../../test/fixtures/backends/typescript/instances/constraints.cases.json"),
    ),
    (
        include_str!("../../../test/fixtures/backends/typescript/instances/ir/domain.ir.json"),
        include_str!("../../../test/fixtures/backends/typescript/instances/domain.cases.json"),
    ),
    (
        include_str!("../../../test/fixtures/backends/typescript/instances/ir/presence.ir.json"),
        include_str!("../../../test/fixtures/backends/typescript/instances/presence.cases.json"),
    ),
    (
        include_str!("../../../test/fixtures/backends/typescript/instances/ir/unknown.ir.json"),
        include_str!("../../../test/fixtures/backends/typescript/instances/unknown.cases.json"),
    ),
];
const PROVED: &str = include_str!("../data/rust-serde/proved-validators.json");
const CAPACITY: &str = "agent-ix.instance.CAPACITY_EXCEEDED";

// ---- documents ----

fn identity(name: &str) -> String {
    format!("ix://agent-ix/conformance/{name}")
}

/// The node of the core document of this display name, under another name.
fn node(from: &str, name: &str) -> Value {
    let core: Value = serde_json::from_str(CORE).unwrap();
    let mut node = core["ir"]["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["displayName"] == from)
        .unwrap()
        .clone();
    node["identity"] = json!(identity(name));
    node["displayName"] = json!(name);
    node["constraints"] = json!([]);
    node
}

fn scalar(name: &str, kind: &str, constraints: &[(&str, Value)]) -> Value {
    let mut scalar = node("Text", name);
    scalar["scalar"] = json!(kind);
    let origin = scalar["origin"].clone();
    scalar["constraints"] = constraints
        .iter()
        .enumerate()
        .map(|(at, (keyword, operand))| {
            let operands = match *keyword {
                "enumValues" => json!({ "values": operand }),
                "pattern" => json!({ "regex": operand, "dialect": "ecma-262" }),
                "unique" => json!({}),
                _ => json!({ "value": operand }),
            };
            json!({ "identity": identity(&format!("constraint/{name}-{at}")), "keyword": keyword,
                "diagnosticCode": "agent-ix.conformance.TEXT_MIN_LENGTH",
                "operands": operands, "appliesTo": identity(name), "origin": origin })
        })
        .collect();
    scalar
}

/// A member of `record`, of the type named `of`. `upper` is the most items, or
/// none for an unbounded list.
fn field(record: &str, name: &str, of: &str, upper: Option<u64>, optional: bool) -> Value {
    let root = node("Root", record);
    let mut field = root["fields"][0].clone();
    field["identity"] = json!(identity(&format!("{record}/{name}")));
    field["name"] = json!(name);
    field["typeRef"] = json!(identity(of));
    field["presence"] = json!(if optional { "optional" } else { "required" });
    field["multiplicity"] = json!({ "lower": u64::from(!optional && upper == Some(1)),
        "ordered": upper != Some(1), "unique": false });
    if let Some(upper) = upper {
        field["multiplicity"]["upper"] = json!(upper);
    }
    field
}

fn record(name: &str, fields: Vec<Value>) -> Value {
    let mut record = node("Root", name);
    for member in ["relationships", "operations", "clauses"] {
        record[member] = json!([]);
    }
    record["fields"] = Value::Array(fields);
    record
}

fn union(name: &str, payloads: &[(&str, Option<&str>)]) -> Value {
    let mut union = node("Payload", name);
    let variant = union["variants"][0].clone();
    union["unknownPolicy"] = json!("reject");
    union["variants"] = payloads
        .iter()
        .map(|(wire, payload)| {
            let mut variant = variant.clone();
            variant["identity"] = json!(identity(&format!("variant/{name}-{wire}")));
            variant["name"] = json!(wire);
            match payload {
                Some(payload) => variant["payloadType"] = json!(identity(payload)),
                None => {
                    variant.as_object_mut().unwrap().remove("payloadType");
                }
            }
            variant
        })
        .collect();
    union
}

fn document(types: Vec<Value>) -> Value {
    let mut ir = serde_json::from_str::<Value>(CORE).unwrap()["ir"].take();
    ir["types"] = Value::Array(types);
    ir["occurrences"] = json!([]);
    ir["extensions"] = json!([]);
    ir
}

/// The compiler's refusal: the lines of standard error, with nothing written.
fn refusal(ir: &Value, bounds: Option<&Value>) -> String {
    let scratch = tempfile::tempdir().unwrap();
    let output = run(ir, bounds, scratch.path());
    assert!(!output.status.success(), "accepted: {bounds:?}");
    assert!(
        !scratch.path().join("c99").exists(),
        "a refusal wrote files"
    );
    String::from_utf8(output.stderr).unwrap()
}

fn header(scratch: &TempDir) -> String {
    let name = package(scratch);
    fs::read_to_string(scratch.path().join("c99").join(format!("{name}.h"))).unwrap()
}

// ---- generated Rust ----

const RUST_DRIVER: &str = r#"//! Decides each line, a type name and a JSON text.

use serde_json::{json, Value};

fn typed<T: serde::de::DeserializeOwned + serde::Serialize>(text: &str) -> Value {
    match serde_json::from_str::<T>(text) {
        Ok(decoded) => json!({ "verdict": "accept",
            "written": serde_json::to_string(&decoded).expect("a decoded value encodes") }),
        Err(error) => json!({ "verdict": "reject", "code": registered(&error.to_string()) }),
    }
}

fn registered(message: &str) -> Value {
    message.find("agent-ix.instance.").map_or(Value::Null, |start| {
        let rest = &message[start..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')))
            .unwrap_or(rest.len());
        json!(&rest[..end])
    })
}
@EXTENSION@
fn main() {
    for line in std::io::stdin().lines() {
        let line = line.expect("a line");
        let (name, text) = line.split_once('\t').expect("a type and a text");
        let answer = match name {
@ARMS@
            other => panic!("no type {other}"),
        };
        println!("{answer}");
    }
}
"#;

const RUST_EXTENSION: &str = r#"
fn extension(text: &str) -> Value {
    let Ok(decoded) = serde_json::from_str::<@CRATE@::support::Extension>(text) else {
        return json!({ "verdict": "reject", "code": Value::Null });
    };
    match @CRATE@::decide_extension(&decoded).into_iter().find(|entry| entry.blocking()) {
        None => json!({ "verdict": "accept",
            "written": serde_json::to_string(&decoded).expect("a decoded value encodes") }),
        Some(entry) => json!({ "verdict": "reject", "code": entry.code() }),
    }
}
"#;

/// What generated Rust answers to each `(type, JSON text)` row.
fn rust_answers(ir: &Value, rows: &[(String, String)]) -> Vec<Value> {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("ir.json");
    fs::write(&path, ir.to_string()).unwrap();
    let root = scratch.path().join("rust");
    let generated = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", "rust", "--ir"])
        .arg(&path)
        .arg("--out-root")
        .arg(&root)
        .output()
        .unwrap();
    succeeded(&generated);
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let name = manifest
        .lines()
        .find_map(|line| line.strip_prefix("name = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap()
        .to_owned();
    let lock = include_str!("target_verdicts/rust-crate.Cargo.lock.in")
        .replace("agent-ix-verdicts", &name);
    fs::write(root.join("Cargo.lock"), lock).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        format!("{manifest}\n[dev-dependencies]\nserde_json = {{ version = \"=1.0.157\", features = [\"float_roundtrip\"] }}\n"),
    )
    .unwrap();
    let crate_name = name.replace('-', "_");
    let mut types: Vec<_> = rows.iter().map(|(name, _)| name.as_str()).collect();
    types.sort_unstable();
    types.dedup();
    let extension = if types.contains(&"Extension") {
        RUST_EXTENSION.replace("@CRATE@", &crate_name)
    } else {
        String::new()
    };
    let arms: String = types
        .iter()
        .map(|ty| match *ty {
            "Extension" => "            \"Extension\" => extension(text),\n".to_owned(),
            ty => format!("            \"{ty}\" => typed::<{crate_name}::{ty}>(text),\n"),
        })
        .collect();
    fs::create_dir(root.join("examples")).unwrap();
    fs::write(
        root.join("examples/decide.rs"),
        RUST_DRIVER
            .replace("@EXTENSION@", &extension)
            .replace("@ARMS@", &arms),
    )
    .unwrap();
    let mut build = Command::new(env!("CARGO"));
    build
        .args(["build", "--offline", "--locked", "--quiet", "-j", "4"])
        .args(["--example", "decide"])
        .current_dir(&root)
        .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc"))
        .env("CARGO_TARGET_DIR", scratch.path().join("target"));
    succeeded(&build.output().unwrap());
    let binary = scratch.path().join("target/debug/examples/decide");
    let mut input = String::new();
    for (name, json) in rows {
        let _ = writeln!(input, "{name}\t{json}");
    }
    let output = piped(&binary, input);
    let answers: Vec<Value> = output
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(answers.len(), rows.len());
    answers
}

fn canonical(text: &str) -> String {
    to_canonical_string(&parse(text).unwrap_or_else(|error| panic!("{error:?}: {text}")))
}

/// Decides each row with generated C and generated Rust, and returns every row
/// where the verdict, the registered code or the bytes written differ, with the
/// verdicts of generated Rust.
fn differences(ir: &Value, bounds: &Value, rows: &[(String, String)]) -> (Vec<String>, Vec<Value>) {
    let scratch = generated(ir, bounds);
    let mut types: Vec<_> = rows.iter().map(|(name, _)| name.as_str()).collect();
    types.sort_unstable();
    types.dedup();
    let binary = driver(&scratch, &types);
    let rust = rust_answers(ir, rows);
    let mut problems = Vec::new();
    for ((row, c), wanted) in rows.iter().zip(answers(&binary, rows)).zip(&rust) {
        let code = wanted["code"].as_str();
        let met = wanted["verdict"] == c[0]
            && if c[0] == "accept" {
                canonical(wanted["written"].as_str().unwrap()) == canonical(&c[1])
            } else {
                code.is_none_or(|code| code == c[1])
            };
        if !met {
            problems.push(format!("{row:?}: rust {wanted}, c {c:?}"));
        }
    }
    (problems, rust)
}

fn assert_no_differences(ir: &Value, bounds: &Value, rows: &[(String, String)]) -> Vec<Value> {
    let (problems, rust) = differences(ir, bounds, rows);
    let shown: Vec<_> = problems.iter().take(30).collect();
    assert!(problems.is_empty(), "{} differ: {shown:#?}", problems.len());
    rust
}

fn row(name: &str, json: &str) -> (String, String) {
    (name.to_owned(), json.to_owned())
}

fn fixture_rows(fixture: &Value) -> Vec<(String, String)> {
    fixture["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|case| row(case["type"].as_str().unwrap(), &case["value"].to_string()))
        .collect()
}

// ---- agreement with generated Rust ----

#[trace("TC-2680", "FR-197-AC-2", "FR-198-AC-1")]
#[test]
fn the_generated_c_reads_and_writes_the_verdict_rows_as_generated_rust_does() {
    for fixture in [VERDICTS, SHARED, DAY_BOUNDS] {
        let fixture: Value = serde_json::from_str(fixture).unwrap();
        let rust = assert_no_differences(&fixture["ir"], &bounds(), &fixture_rows(&fixture));
        assert!(rust.iter().any(|answer| answer["verdict"] == "accept"));
    }
}

#[trace("TC-2680", "FR-197-AC-2", "FR-198-AC-1")]
#[test]
fn the_generated_c_decides_the_json_instance_cases_as_generated_rust_does() {
    for (ir, cases) in INSTANCES {
        let ir: Value = serde_json::from_str(ir).unwrap();
        let cases: Value = serde_json::from_str(cases).unwrap();
        let rows: Vec<_> = cases["cases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|case| {
                let node = ir["types"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|node| node["identity"] == case["type"])
                    .unwrap();
                row(
                    node["displayName"].as_str().unwrap(),
                    &case["payload"].to_string(),
                )
            })
            .collect();
        assert_no_differences(&ir, &bounds(), &rows);
    }
}

/// A repeated member inside unrestricted JSON, a number past `float`, and an
/// integer no double holds, in a member the model leaves unbounded.
#[trace("TC-2680", "FR-198-AC-1", "FR-198-AC-4")]
#[test]
fn the_generated_c_and_rust_agree_on_repeated_members_wide_floats_and_wide_integers() {
    let mut open = record("Open", vec![field("Open", "v", "Text", Some(1), false)]);
    open["unknownPolicy"] = json!("preserve");
    let mut set = node("TextList", "Anythings");
    set["items"] = json!(identity("Anything"));
    set["constraints"] =
        scalar("Anythings", "string", &[("unique", json!(true))])["constraints"].clone();
    let ir = document(vec![
        scalar("Anything", "any", &[]),
        scalar("Narrow", "float32", &[]),
        scalar("Whole", "integer", &[]),
        record("Raw", vec![field("Raw", "v", "Anything", Some(1), false)]),
        record("Float", vec![field("Float", "v", "Narrow", Some(1), false)]),
        record("Int", vec![field("Int", "v", "Whole", Some(1), false)]),
        open,
        scalar("Text", "string", &[]),
        set,
        record("Set", vec![field("Set", "v", "Anythings", Some(1), false)]),
    ]);
    let mut rows = vec![
        row("Raw", r#"{"v":{"a":1,"a":2}}"#),
        row("Raw", r#"{"v":[{"b":{"a":1,"a":1}}]}"#),
        row("Raw", r#"{"v":{"a":1,"b":{"a":1}}}"#),
        row("Raw", r#"{"v":[1e400]}"#),
        row(
            "Raw",
            r#"{"v":{"big":18446744073709551616,"one":1.0,"small":1e-400}}"#,
        ),
        row("Open", r#"{"v":"a","x":1,"y":2,"x":3}"#),
        row("Open", r#"{"v":"a","x":1,"x":3}"#),
        row("Open", r#"{"y":[{"k":1,"k":2}],"v":"a","x":1,"x":{}}"#),
        row("Open", r#"{"v":"a","x":1e400}"#),
        row("Open", r#"{"v":"a","v":"b"}"#),
    ];
    for value in [
        "3.4028234e38",
        "3.4028235e38",
        "3.4028236e38",
        "1e39",
        "-1e39",
        "1e400",
        "1e-60",
    ] {
        rows.push(row("Float", &format!(r#"{{"v":{value}}}"#)));
    }
    for value in [
        "9007199254740991",
        "9007199254740992",
        "-9007199254740991",
        "-9007199254740992",
        "9223372036854775807",
        "9223372036854775808",
    ] {
        rows.push(row("Int", &format!(r#"{{"v":{value}}}"#)));
    }
    for value in [
        r#"[1,1.0]"#,
        r#"[1,2]"#,
        r#"[{"a":1,"b":2},{"b":2,"a":1}]"#,
        r#"[{"a":1,"b":2},{"a":1,"b":2}]"#,
        r#"[{"a":1,"a":1},{"a":1}]"#,
        r#"[9007199254740993,9007199254740992.0]"#,
        r#"[[0],[-0]]"#,
        r#"[100,1e2]"#,
    ] {
        rows.push(row("Set", &format!(r#"{{"v":{value}}}"#)));
    }
    assert_no_differences(&ir, &bounds(), &rows);
}

#[trace("TC-2684", "FR-198-AC-4")]
#[test]
fn integers_are_decided_exactly_at_their_bounds() {
    let ranges: [(&str, &str, &str); 4] = [
        ("Small", "-5", "5"),
        ("Edge", "-9223372036854775808", "9223372036854775807"),
        ("Wide", "-100000000000000000000", "100000000000000000000"),
        ("Past", "9007199254740993", "9007199254740995"),
    ];
    let mut types = Vec::new();
    let mut rows = Vec::new();
    let mut wanted = Vec::new();
    for (name, low, high) in ranges {
        types.push(scalar(
            &format!("{name}Int"),
            "integer",
            &[("min", json!(low)), ("max", json!(high))],
        ));
        types.push(record(
            name,
            vec![field(name, "v", &format!("{name}Int"), Some(1), false)],
        ));
        let (low, high): (i128, i128) = (low.parse().unwrap(), high.parse().unwrap());
        for (value, inside) in [
            (low - 1, false),
            (low, true),
            (low + 1, true),
            (high - 1, true),
            (high, true),
            (high + 1, false),
        ] {
            // A range beyond the safe integers is written as decimal text.
            let text = if name == "Small" {
                format!(r#"{{"v":{value}}}"#)
            } else {
                format!(r#"{{"v":"{value}"}}"#)
            };
            rows.push(row(name, &text));
            wanted.push(if inside { "accept" } else { "reject" });
        }
    }
    let rust = assert_no_differences(&document(types), &bounds(), &rows);
    for ((row, answer), wanted) in rows.iter().zip(rust).zip(wanted) {
        assert_eq!(answer["verdict"], wanted, "{row:?}");
    }
}

/// Decides each row with both targets, which have to agree with `wanted`.
fn assert_decided(ir: &Value, rows: &[(String, String)], wanted: &[&str]) {
    let rust = assert_no_differences(ir, &bounds(), rows);
    assert_eq!(rows.len(), wanted.len());
    for ((row, answer), wanted) in rows.iter().zip(rust).zip(wanted) {
        assert_eq!(answer["verdict"], *wanted, "{row:?}");
    }
}

#[trace("TC-2684", "FR-198-AC-4")]
#[test]
fn instants_are_decided_exactly_at_fraction_bounds() {
    let bound = "2024-01-01T00:00:00.1Z";
    let mut types = Vec::new();
    let mut rows = Vec::new();
    let mut wanted = Vec::new();
    for (name, keyword, at_bound) in [
        ("Least", "min", "accept"),
        ("Above", "exclusiveMin", "reject"),
    ] {
        let of = format!("{name}Time");
        types.push(scalar(&of, "datetime", &[(keyword, json!(bound))]));
        types.push(record(name, vec![field(name, "v", &of, Some(1), false)]));
        for (fraction, verdict) in [
            (".09", "reject"),
            (".1", at_bound),
            (".2", "accept"),
            (".9", "accept"),
        ] {
            rows.push(row(
                name,
                &format!(r#"{{"v":"2024-01-01T00:00:00{fraction}Z"}}"#),
            ));
            wanted.push(verdict);
        }
    }
    assert_decided(&document(types), &rows, &wanted);
}

/// A member of `record` with bounds of its own.
fn bounded_field(record: &str, name: &str, of: &str, limits: &[(&str, Value)]) -> Value {
    let mut member = field(record, name, of, None, false);
    let owner = member["identity"].clone();
    member["constraints"] =
        scalar(&format!("{record}-{name}"), "integer", limits)["constraints"].clone();
    for constraint in member["constraints"].as_array_mut().unwrap() {
        constraint["appliesTo"] = owner.clone();
    }
    member
}

/// The members of a subsets pair store their integers each by its own bounds.
#[trace("TC-2684", "FR-198-AC-4")]
#[test]
fn subsets_compare_integers_across_their_storage() {
    let narrow = [("min", json!("0")), ("max", json!("10"))];
    let wide = [("min", json!("0")), ("max", json!("100000000000000000000"))];
    let pair = |name: &str, part: Value, whole: Value| {
        let mut part = part;
        part["subsets"] = json!([identity(&format!("{name}/w"))]);
        record(name, vec![part, whole])
    };
    let ir = document(vec![
        scalar("Whole", "integer", &[]),
        pair(
            "Narrow",
            bounded_field("Narrow", "p", "Whole", &narrow),
            bounded_field("Narrow", "w", "Whole", &wide),
        ),
        pair(
            "Wider",
            bounded_field("Wider", "p", "Whole", &wide),
            bounded_field("Wider", "w", "Whole", &narrow),
        ),
        // The member without bounds keeps the integer type of its declaration.
        pair(
            "Plain",
            bounded_field("Plain", "p", "Whole", &wide),
            field("Plain", "w", "Whole", None, false),
        ),
    ]);
    let rows = [
        row("Narrow", r#"{"p":[1],"w":["1","2"]}"#),
        row("Narrow", r#"{"p":[3],"w":["1","2"]}"#),
        row("Wider", r#"{"p":["2"],"w":[1,2]}"#),
        row("Wider", r#"{"p":["3"],"w":[1,2]}"#),
        row("Plain", r#"{"p":["2"],"w":[1,2]}"#),
        row("Plain", r#"{"p":["3"],"w":[1,2]}"#),
    ];
    assert_decided(
        &ir,
        &rows,
        &["accept", "reject", "accept", "reject", "accept", "reject"],
    );
}

/// Every string over `alphabet` of up to `length` letters.
fn words(alphabet: &[String], length: usize) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut last = 0;
    for _ in 0..length {
        let end = words.len();
        for at in last..end {
            for letter in alphabet {
                let word = format!("{}{letter}", words[at]);
                words.push(word);
            }
        }
        last = end;
    }
    words
}

fn pattern_document(patterns: &[String]) -> Value {
    let mut types = Vec::new();
    for (at, pattern) in patterns.iter().enumerate() {
        types.push(scalar(
            &format!("P{at}Text"),
            "string",
            &[("pattern", json!(pattern))],
        ));
        types.push(record(
            &format!("P{at}"),
            vec![field(
                &format!("P{at}"),
                "v",
                &format!("P{at}Text"),
                Some(1),
                false,
            )],
        ));
    }
    document(types)
}

#[trace("TC-2683", "FR-198-AC-3")]
#[test]
fn the_c_matcher_agrees_with_the_rust_matcher_on_each_pattern() {
    let mut patterns: Vec<String> = [
        "^a.c$",
        "a|b.",
        "^(ab)*$",
        "^[^a-c]+$",
        "^[a-c]{2,3}$",
        "^a?b+c*$",
        "[\\u00e9\\u4e2d]",
        "^\\d+\\s\\w*$",
        "$^",
        "(a|ab)(c|bcd)(d*)$",
    ]
    .iter()
    .map(|pattern| (*pattern).to_owned())
    .collect();
    for fixture in [VERDICTS, SHARED] {
        let fixture: Value = serde_json::from_str(fixture).unwrap();
        for node in fixture["ir"]["types"].as_array().unwrap() {
            let fields = node["fields"].as_array().into_iter().flatten();
            let owners = std::iter::once(node).chain(fields);
            for constraint in
                owners.flat_map(|owner| owner["constraints"].as_array().into_iter().flatten())
            {
                if constraint["keyword"] == "pattern" {
                    let pattern = constraint["operands"]["regex"].as_str().unwrap().to_owned();
                    if !patterns.contains(&pattern) && !pattern.starts_with("^(?!") {
                        patterns.push(pattern);
                    }
                }
            }
        }
    }
    let alphabet: Vec<String> = [
        "a",
        "b",
        "c",
        "d",
        "0",
        "1",
        " ",
        "-",
        "@",
        ".",
        "\n",
        "\u{e9}",
        "\u{1f600}",
    ]
    .iter()
    .map(|letter| (*letter).to_owned())
    .collect();
    let mut probes = words(&alphabet, 3);
    probes.extend(
        [
            "abcd",
            "abcabc",
            "aaaaab",
            "abababab",
            "2024-01-02",
            "a@b.cd",
            "ab-01",
            "AB12",
        ]
        .map(str::to_owned),
    );
    let rows: Vec<_> = (0..patterns.len())
        .flat_map(|at| {
            probes
                .iter()
                .map(move |probe| (format!("P{at}"), json!({ "v": probe }).to_string()))
        })
        .collect();
    assert_no_differences(&pattern_document(&patterns), &bounds(), &rows);
}

#[trace("TC-2683", "FR-198-AC-3")]
#[test]
fn the_port_of_the_locus_path_validator_agrees_with_its_constructor() {
    let registry: Value = serde_json::from_str(PROVED).unwrap();
    let (pattern, entry) = registry["entries"]
        .as_object()
        .unwrap()
        .iter()
        .next()
        .unwrap();
    let alphabet: Vec<String> = entry["probeAlphabet"]
        .as_array()
        .unwrap()
        .iter()
        .map(|letter| serde_json::from_str(&format!("\"{}\"", letter.as_str().unwrap())).unwrap())
        .collect();
    let rows: Vec<_> = words(&alphabet, 5)
        .iter()
        .map(|word| row("P0", &json!({ "v": word }).to_string()))
        .collect();
    let rust = assert_no_differences(
        &pattern_document(std::slice::from_ref(pattern)),
        &bounds(),
        &rows,
    );
    assert!(rust.iter().any(|answer| answer["verdict"] == "accept"));
}

// ---- capacities ----

fn verdicts(ir: &Value, bounds: &Value, rows: &[(&str, &str, Option<&str>)]) {
    let scratch = generated(ir, bounds);
    let mut types: Vec<_> = rows.iter().map(|(name, ..)| *name).collect();
    types.sort_unstable();
    types.dedup();
    let binary = driver(&scratch, &types);
    let input: Vec<_> = rows.iter().map(|(name, json, _)| row(name, json)).collect();
    for ((name, json, code), answer) in rows.iter().zip(answers(&binary, &input)) {
        match code {
            None => assert_eq!(answer[0], "accept", "{name} {json}: {answer:?}"),
            Some(code) => assert_eq!(&answer[..2], ["reject", *code], "{name} {json}: {answer:?}"),
        }
    }
}

#[trace("TC-2673", "FR-198-AC-2")]
#[test]
fn a_value_at_each_capacity_is_accepted_and_one_past_it_is_refused() {
    let ir = document(vec![
        scalar("Text", "string", &[]),
        scalar("Blob", "bytes", &[]),
        scalar("Anything", "any", &[]),
        node("TextList", "TextList"),
        node("TextMap", "TextMap"),
        record("Str", vec![field("Str", "v", "Text", Some(1), false)]),
        record("Bytes", vec![field("Bytes", "v", "Blob", Some(1), false)]),
        record("List", vec![field("List", "v", "Text", None, false)]),
        record("Map", vec![field("Map", "v", "TextMap", Some(1), false)]),
        record("Raw", vec![field("Raw", "v", "Anything", Some(1), false)]),
        record("Tree", vec![field("Tree", "kids", "Tree", None, true)]),
    ]);
    let small = json!({ "stringBytes": 4, "bytes": 3, "items": 2, "mapEntries": 2,
        "depth": 32, "nodes": 2, "rawJsonBytes": 7 });
    let past = Some(CAPACITY);
    verdicts(
        &ir,
        &small,
        &[
            ("Str", r#"{"v":"abcd"}"#, None),
            ("Str", r#"{"v":"abcde"}"#, past),
            ("Str", r#"{"v":"\u00e9\u00e9"}"#, None),
            ("Str", r#"{"v":"abc\u00e9"}"#, past),
            ("Bytes", r#"{"v":"AAAA"}"#, None),
            ("Bytes", r#"{"v":"AAAAAA=="}"#, past),
            ("List", r#"{"v":["a","b"]}"#, None),
            ("List", r#"{"v":["a","b","c"]}"#, past),
            ("Map", r#"{"v":{"a":"","b":""}}"#, None),
            ("Map", r#"{"v":{"a":"","b":"","c":""}}"#, past),
            ("Raw", r#"{"v":[1,2,3]}"#, None),
            ("Raw", r#"{"v":[1,2,30]}"#, past),
            ("Tree", r#"{"kids":[{},{}]}"#, None),
            ("Tree", r#"{"kids":[{"kids":[{}]}]}"#, None),
            ("Tree", r#"{"kids":[{},{"kids":[{}]}]}"#, past),
        ],
    );
    // An object and its array are a level each.
    let shallow = json!({ "stringBytes": 4, "bytes": 3, "items": 2, "mapEntries": 2,
        "depth": 4, "nodes": 8, "rawJsonBytes": 64 });
    verdicts(
        &ir,
        &shallow,
        &[
            ("Raw", r#"{"v":[[[1]]]}"#, None),
            ("Raw", r#"{"v":[[[[1]]]]}"#, past),
            ("Tree", r#"{"kids":[{"kids":[]}]}"#, None),
            ("Tree", r#"{"kids":[{"kids":[{}]}]}"#, past),
        ],
    );
}

fn bounded_document() -> Value {
    let letters = "x".repeat(4100);
    let mut defaulted = field("Rec", "defaulted", "Plain", Some(1), false);
    defaulted["defaultKind"] = json!("semantic");
    defaulted["defaultValue"] = json!("d".repeat(5000));
    document(vec![
        scalar("Plain", "string", &[]),
        scalar("Sized", "string", &[("maxLength", json!(3))]),
        scalar("Over", "string", &[("maxLength", json!(100))]),
        scalar("Long", "string", &[("enumValues", json!([letters, "y"]))]),
        scalar(
            "Fixed",
            "string",
            &[("pattern", json!("^[a-z]{2}\\u00e9$"))],
        ),
        scalar("Looped", "string", &[("pattern", json!("^a+$"))]),
        scalar("Id", "uuid", &[]),
        scalar("Day", "date", &[]),
        record(
            "Rec",
            vec![
                field("Rec", "plain", "Plain", Some(1), false),
                field("Rec", "sized", "Sized", Some(1), false),
                field("Rec", "over", "Over", Some(1), false),
                field("Rec", "long", "Long", Some(1), false),
                field("Rec", "fixed", "Fixed", Some(1), false),
                field("Rec", "looped", "Looped", Some(1), false),
                field("Rec", "id", "Id", Some(1), false),
                field("Rec", "day", "Day", Some(1), false),
                field("Rec", "upper", "Sized", Some(3), false),
                field("Rec", "open", "Sized", None, false),
                defaulted,
            ],
        ),
    ])
}

#[trace("TC-2668", "FR-196-AC-1")]
#[test]
fn each_source_of_a_capacity_gives_the_capacity_it_states() {
    let ir = bounded_document();
    let mut given = bounds();
    given["stringBytes"] = json!(6000);
    given["overrides"] = json!({
        identity("Over"): { "stringBytes": 9 },
        identity("Rec/open"): { "items": 5 },
    });
    let scratch = generated(&ir, &given);
    let header = header(&scratch);
    for (of, text) in [
        ("Plain", "6000 bytes, a default of the request"),
        ("Sized", "12 bytes, from the model"),
        ("Over", "9 bytes, set by an override of the request"),
        ("Long", "4100 bytes, from the model"),
        ("Fixed", "4 bytes, from the model"),
        ("Looped", "6000 bytes, a default of the request"),
        ("Id", "36 bytes, from the model"),
        ("Day", "10 bytes, from the model"),
        ("Rec/upper", "3 items, from the model"),
        ("Rec/open", "5 items, set by an override of the request"),
    ] {
        let line = format!("/* {}: {text}. */", identity(of));
        assert!(header.contains(&line), "no {line}\n{header}");
    }
    // The long enumerated value and the long default are read back.
    let long = "x".repeat(4100);
    let whole = json!({ "plain": "p", "sized": "s", "over": "o", "long": long, "fixed": "ab\u{e9}",
        "looped": "aaa", "id": "00000000-0000-0000-0000-000000000000", "day": "2024-01-02",
        "upper": ["a"], "open": [] });
    let mut wrong = whole.clone();
    wrong["long"] = json!("x".repeat(4099));
    given["stringBytes"] = json!(6000);
    assert_no_differences(
        &ir,
        &given,
        &[
            row("Rec", &whole.to_string()),
            row("Rec", &wrong.to_string()),
        ],
    );
}

#[trace("TC-2669", "FR-196-AC-2")]
#[test]
fn a_document_with_unbounded_members_is_refused_and_each_is_named() {
    let ir = document(vec![
        scalar("Text", "string", &[]),
        scalar("Blob", "bytes", &[]),
        scalar("Anything", "any", &[]),
        node("TextMap", "TextMap"),
        record(
            "Rec",
            vec![
                field("Rec", "text", "Text", Some(1), false),
                field("Rec", "blob", "Blob", Some(1), false),
                field("Rec", "list", "Text", None, false),
                field("Rec", "map", "TextMap", Some(1), false),
                field("Rec", "raw", "Anything", Some(1), false),
                field("Rec", "again", "Rec", None, true),
            ],
        ),
    ]);
    let report = refusal(&ir, None);
    let lines: Vec<_> = report
        .lines()
        .filter(|line| line.starts_with("agent-ix.c99.UNBOUNDED_MEMBER"))
        .collect();
    for (member, key) in [
        ("Text", "stringBytes"),
        ("Blob", "bytes"),
        ("Rec/list", "items"),
        ("TextMap", "mapEntries"),
        ("Anything", "rawJsonBytes"),
        ("Rec", "nodes"),
        ("Rec", "depth"),
    ] {
        let wanted = format!(
            "{} has no bound in the model; set {key} in c99Bounds",
            identity(member)
        );
        assert!(
            lines.iter().any(|line| line.contains(&wanted)),
            "no {wanted}:\n{report}"
        );
    }
}

#[trace("TC-2670", "FR-196-AC-3")]
#[test]
fn an_override_above_the_model_an_unknown_key_and_a_large_type_are_refused() {
    let ir = bounded_document();
    let with = |key: &str, value: Value| {
        let mut bounds = bounds();
        bounds[key] = value;
        bounds
    };
    for (given, code, text) in [
        (
            with(
                "overrides",
                json!({ identity("Sized"): { "stringBytes": 13 } }),
            ),
            "BOUND_ABOVE_MODEL",
            "is 13, above the model's bound 12",
        ),
        (
            with(
                "overrides",
                json!({ identity("Rec/upper"): { "items": 4 } }),
            ),
            "BOUND_ABOVE_MODEL",
            "is 4, above the model's bound 3",
        ),
        (
            with("strings", json!(1)),
            "INVALID_BOUNDS",
            "no key strings",
        ),
        (
            with("overrides", json!({ identity("Absent"): { "items": 1 } })),
            "INVALID_BOUNDS",
            "names no type, field or variant",
        ),
        (
            with("overrides", json!({ identity("Rec"): { "depth": 1 } })),
            "INVALID_BOUNDS",
            "has no key depth",
        ),
        (
            with("items", json!(0)),
            "INVALID_BOUNDS",
            "items is not an integer",
        ),
        (
            with("maxStructBytes", json!(1000)),
            "STRUCT_TOO_LARGE",
            "above maxStructBytes 1000; its size comes from",
        ),
    ] {
        let report = refusal(&ir, Some(&given));
        assert!(
            report.contains(&format!("agent-ix.c99.{code} ")) && report.contains(text),
            "{code} {text}:\n{report}"
        );
    }
    // The member that leads to the size is named.
    let report = refusal(&ir, Some(&with("maxStructBytes", json!(1000))));
    assert!(
        report.contains(&identity("Rec/defaulted")) || report.contains(&identity("Long")),
        "{report}"
    );
}

#[trace("TC-2671", "FR-196-AC-4")]
#[test]
fn a_model_with_a_plain_string_needs_the_bounds_from_the_command_line() {
    let ir = document(vec![
        scalar("Text", "string", &[]),
        record("Rec", vec![field("Rec", "v", "Text", Some(1), false)]),
    ]);
    let report = refusal(&ir, None);
    assert!(report.contains("agent-ix.c99.UNBOUNDED_MEMBER"), "{report}");
    let scratch = generated(&ir, &json!({ "stringBytes": 8 }));
    assert!(header(&scratch).contains("char data[9]"));
    let other = tempfile::tempdir().unwrap();
    fs::write(other.path().join("ir.json"), ir.to_string()).unwrap();
    fs::write(other.path().join("bounds.json"), r#"{"stringBytes":8}"#).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", "rust", "--ir"])
        .arg(other.path().join("ir.json"))
        .arg("--out-root")
        .arg(other.path().join("out"))
        .arg("--c99-bounds")
        .arg(other.path().join("bounds.json"))
        .output()
        .unwrap();
    assert!(!output.status.success() && !other.path().join("out").exists());
}

// ---- the package ----

/// Compiles the package as C99, its header as C++, and lists what its objects
/// take from the C library.
fn compiles(scratch: &TempDir) {
    let root = scratch.path().join("c99");
    let package = package(scratch);
    for source in ["agx_runtime", package.as_str()] {
        let output = Command::new("cc")
            .args(STRICT)
            .args(["-c", "-o"])
            .arg(scratch.path().join(format!("{source}.o")))
            .arg(format!("{source}.c"))
            .current_dir(&root)
            .output()
            .unwrap();
        succeeded(&output);
        let names = Command::new("nm")
            .arg("-u")
            .arg(scratch.path().join(format!("{source}.o")))
            .output()
            .unwrap();
        succeeded(&names);
        for line in String::from_utf8(names.stdout).unwrap().lines() {
            let name = line.split_whitespace().last().unwrap_or_default();
            let name = name.trim_start_matches('_');
            assert!(
                ![
                    "malloc",
                    "calloc",
                    "realloc",
                    "free",
                    "aligned_alloc",
                    "strdup"
                ]
                .contains(&name),
                "{source}.o takes {name}"
            );
        }
    }
    fs::write(
        root.join("header.cpp"),
        format!("#include \"{package}.h\"\nint main() {{ return 0; }}\n"),
    )
    .unwrap();
    let output = Command::new("c++")
        .args([
            "-std=c++11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-fsyntax-only",
            "header.cpp",
        ])
        .current_dir(&root)
        .output()
        .unwrap();
    succeeded(&output);
}

#[trace("TC-2672", "FR-197-AC-1")]
#[test]
fn the_package_compiles_as_c99_and_cpp_and_takes_no_allocator() {
    let fixture: Value = serde_json::from_str(VERDICTS).unwrap();
    compiles(&generated(&fixture["ir"], &bounds()));
    let mut long = bounds();
    long["stringBytes"] = json!(6000);
    compiles(&generated(&bounded_document(), &long));
    // Recursion through a member and a variant, and an empty record.
    let recursive = document(vec![
        scalar("Text", "string", &[]),
        union(
            "Choice",
            &[
                ("leaf", Some("Text")),
                ("branch", Some("Branch")),
                ("none", None),
            ],
        ),
        record(
            "Branch",
            vec![
                field("Branch", "left", "Choice", Some(1), true),
                field("Branch", "next", "Branch", Some(1), true),
            ],
        ),
        record("Empty", Vec::new()),
    ]);
    compiles(&generated(&recursive, &bounds()));
}

#[trace("TC-2681", "FR-197-AC-3")]
#[test]
fn two_generations_are_identical_and_the_manifest_lists_each_file() {
    let ir = bounded_document();
    let mut given = bounds();
    given["stringBytes"] = json!(6000);
    let generations: Vec<_> = (0..2)
        .map(|_| {
            let scratch = tempfile::tempdir().unwrap();
            let output = run(&ir, Some(&given), scratch.path());
            succeeded(&output);
            let files: std::collections::BTreeMap<_, _> = fs::read_dir(scratch.path().join("c99"))
                .unwrap()
                .map(|entry| entry.unwrap())
                .map(|entry| (entry.file_name(), fs::read(entry.path()).unwrap()))
                .collect();
            (files, output.stdout)
        })
        .collect();
    assert_eq!(generations[0], generations[1]);
    let manifest: Value = serde_json::from_slice(&generations[0].1).unwrap();
    let listed = manifest["files"].as_array().unwrap();
    let package: Vec<_> = generations[0]
        .0
        .keys()
        .map(|name| name.to_str().unwrap().to_owned())
        .filter(|name| name.ends_with(".h") || name.ends_with(".c"))
        .collect();
    assert_eq!(package.len(), 4, "{package:?}");
    for name in package {
        let entry = listed
            .iter()
            .find(|entry| entry["path"] == name)
            .unwrap_or_else(|| panic!("{name} is not listed: {manifest}"));
        let identities = entry["semanticIdentities"].as_array().unwrap();
        assert!(!identities.is_empty(), "{name}");
        if !name.starts_with("agx_") {
            assert!(identities.contains(&json!(identity("Rec"))), "{name}");
        }
    }
}

#[trace("TC-2682", "FR-197-AC-4")]
#[test]
fn hostile_names_stay_inside_comments_and_literals() {
    // Text the model carries freely: it reaches comments and string literals.
    const HOSTILE: &str = "a */ int x; /* \" \\ ??/ // \n #error no\r\n end \\";
    // Member names the language of the model admits and C or C++ does not.
    const KEYWORDS: [&str; 20] = [
        "int", "register", "restrict", "_Alignas", "inline", "class", "new", "delete", "template",
        "bool", "true", "NULL", "offsetof", "and", "not", "this", "asm", "errno", "assert", "EOF",
    ];
    let text = scalar("Text", "string", &[("enumValues", json!([HOSTILE]))]);
    let mut member = field("Rec", "v", "Text", Some(1), false);
    member["unit"] = json!("*/int/*\"\\??/\\");
    member["defaultKind"] = json!("semantic");
    member["defaultValue"] = json!(HOSTILE);
    let mut members = vec![member];
    for name in KEYWORDS {
        members.push(field("Rec", name, "Text", Some(1), true));
    }
    let ir = document(vec![text, record("Rec", members)]);
    let scratch = generated(&ir, &bounds());
    compiles(&scratch);
    let binary = driver(&scratch, &["Rec"]);
    let answer = answers(&binary, &[row("Rec", r#"{"int":"x"}"#), row("Rec", "{}")]);
    assert_eq!(answer[0][0], "reject", "{answer:?}");
    assert_eq!(answer[1][0], "accept", "{answer:?}");
    assert_eq!(
        parse(&answer[1][1]).unwrap(),
        parse(&json!({ "v": HOSTILE }).to_string()).unwrap()
    );

    // Member types named as the functions and the node table of their record.
    let bounded = scalar("Short", "string", &[("maxLength", json!(3))]);
    let own = |name: &str, upper: Option<u64>| {
        let mut member = field("Tree", name, "Text", upper, true);
        member["constraints"] = bounded["constraints"].clone();
        member["constraints"][0]["identity"] = json!(identity(&format!("constraint/{name}")));
        member["constraints"][0]["appliesTo"] = member["identity"].clone();
        member
    };
    let tree = record(
        "Tree",
        vec![
            own("decode", Some(1)),
            own("validate", Some(1)),
            own("encode", None),
            own("node", None),
            field("Tree", "kids", "Tree", None, true),
        ],
    );
    compiles(&generated(
        &document(vec![scalar("Text", "string", &[]), tree]),
        &bounds(),
    ));
}
