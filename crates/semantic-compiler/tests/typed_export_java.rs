//! The Java export, compiled and run with the pinned toolchain
//! (`make export-toolchain`).

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    net::TcpListener,
    path::{Path, PathBuf},
    process::Command,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

use agent_ix_export_toolchain::{Lock, LOCK};
use agent_ix_semantic_compiler::targets::typed_export::{
    java::{self, Plan},
    runner::{self, java_toolchain, JavaToolchain, Limits, CLOSED_PORT},
};
use agent_ix_semantic_ir::json::parse;
use ix_trace_rs::trace;
use serde_json::{json, Value};

const HARNESS: &str = include_str!("typed_export/Harness.java");
const VERDICTS: &str = include_str!("../../../fixtures/semantic/v1/target-verdicts.json");
const SHARED_ROWS: &str =
    include_str!("../../../fixtures/semantic/v1/rust-typescript-verdicts.json");
const GOLDEN_MANIFEST: &str = include_str!("typed_export/presence-manifest.json");
const INSTANCES: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../test/fixtures/backends/typescript/instances"
);

fn toolchain() -> JavaToolchain {
    java_toolchain().expect("the pinned toolchain; run `make export-toolchain`")
}

/// Runs `generate --target java` and returns the exit success and manifest.
fn generate(ir: &Value, out: &Path) -> (bool, Value, String) {
    let input = out.with_extension("ir.json");
    fs::write(&input, serde_json::to_vec(ir).unwrap()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", "java", "--ir"])
        .arg(&input)
        .arg("--out-root")
        .arg(out)
        .output()
        .expect("native compiler invocation");
    let text = String::from_utf8(result.stdout).unwrap();
    let manifest = serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&result.stderr)));
    (result.status.success(), manifest, text)
}

fn java_files(root: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            java_files(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "java")
        {
            found.push(path);
        }
    }
}

/// The package under `root`: its name and mapper class.
fn package_of(root: &Path) -> (String, String) {
    let mut files = Vec::new();
    java_files(root, &mut files);
    let nullable = files
        .iter()
        .find(|path| path.ends_with("Nullable.java"))
        .expect("the package has Nullable");
    let package = fs::read_to_string(nullable)
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("package ")?.strip_suffix(';'))
        .unwrap()
        .to_owned();
    let mapper = files
        .iter()
        .filter_map(|path| path.file_stem()?.to_str())
        .find(|name| name.ends_with("Json"))
        .expect("the package has a mapper")
        .to_owned();
    (package, mapper)
}

/// Compiles the package under `root` with the harness and round-trips `rows`,
/// each `(id, class, json text)`.
fn run(root: &Path, rows: &[(String, String, String)]) -> Value {
    let toolchain = toolchain();
    let work = tempfile::tempdir().unwrap();
    let classes = work.path().join("classes");
    let harness = work.path().join("Harness.java");
    fs::write(&harness, HARNESS).unwrap();
    let class_path = std::env::join_paths(&toolchain.runtime).unwrap();
    let mut sources = vec![harness];
    java_files(root, &mut sources);
    let compiled = Command::new(&toolchain.javac)
        .args(["-encoding", "utf8", "--release", "17", "-nowarn", "-d"])
        .arg(&classes)
        .arg("-cp")
        .arg(&class_path)
        .args(&sources)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let rows: Vec<_> = rows
        .iter()
        .map(|(id, class, text)| json!({"id": id, "type": class, "json": text}))
        .collect();
    let (input, output) = (work.path().join("rows.json"), work.path().join("out.json"));
    fs::write(&input, serde_json::to_vec(&rows).unwrap()).unwrap();
    let mut run_path = toolchain.runtime.clone();
    run_path.push(classes.clone());
    let (package, mapper) = package_of(root);
    let ran = Command::new(&toolchain.java)
        .arg("-cp")
        .arg(std::env::join_paths(run_path).unwrap())
        .arg("Harness")
        .args([&package, &mapper])
        .args([&input, &output, &classes])
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    serde_json::from_slice(&fs::read(output).unwrap()).unwrap()
}

/// A number's value as sign, digits and exponent, so that `1.50` equals `1.5`.
fn number(text: &str) -> String {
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
fn canonical(value: &Value) -> String {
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
fn differences(report: &Value, rows: &[(String, String, String)]) -> Vec<String> {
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

fn accept_rows(fixture: &Value) -> Vec<(String, String, String)> {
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

fn round_trip(ir: &Value, rows: &[(String, String, String)]) -> Value {
    let scratch = tempfile::tempdir().unwrap();
    let out = scratch.path().join("java");
    let (success, manifest, _) = generate(ir, &out);
    assert!(success, "{}", manifest["diagnostics"]);
    let report = run(&out, rows);
    let failed = differences(&report, rows);
    assert!(failed.is_empty(), "{} rows: {failed:#?}", failed.len());
    // Only the extra members of an open record are held as `Object`.
    for field in report["untyped"].as_array().unwrap() {
        assert!(
            field.as_str().unwrap().ends_with(".additionalProperties"),
            "{field} is untyped"
        );
    }
    report
}

#[trace("TC-2666", "TC-2678", "FR-194-AC-3", "FR-194-AC-8")]
#[test]
fn every_accepted_verdict_row_round_trips() {
    for text in [VERDICTS, SHARED_ROWS] {
        let fixture: Value = serde_json::from_str(text).unwrap();
        let rows = accept_rows(&fixture);
        assert!(!rows.is_empty());
        round_trip(&fixture["ir"], &rows);
    }
}

/// The instance cases generated Rust accepts: those TypeScript accepts, and
/// DOM-003, an integer beyond the safe range that only TypeScript refuses.
#[trace("TC-2666", "FR-194-AC-3")]
#[test]
fn every_accepted_instance_case_round_trips() {
    for name in ["constraints", "domain", "presence", "unknown"] {
        let read = |path: String| -> Value {
            serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
        };
        let cases = read(format!("{INSTANCES}/{name}.cases.json"));
        let rows: Vec<_> = cases["cases"]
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
        round_trip(&read(format!("{INSTANCES}/ir/{name}.ir.json")), &rows);
    }
}

fn document(name: &str, schema: Value) -> (String, String, agent_ix_semantic_ir::json::Json) {
    (
        name.to_owned(),
        format!("ix://acme/probe/{name}"),
        parse(&schema.to_string()).unwrap(),
    )
}

/// One schema per construct, in the shapes the JSON Schema projection writes.
fn probe_documents() -> Vec<(String, String, agent_ix_semantic_ir::json::Json)> {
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

fn compile_probes(plan: &Plan, root: &Path) {
    for source in java::write(plan, "1.0.0", &toolchain(), Limits::default()).unwrap() {
        let path = root.join(&source.path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source.text).unwrap();
    }
}

#[trace("TC-2664", "FR-194-AC-2", "FR-194-AC-3")]
#[test]
fn each_construct_round_trips() {
    let scratch = tempfile::tempdir().unwrap();
    let plan = java::plan("acme/probe", &probe_documents()).unwrap();
    compile_probes(&plan, scratch.path());
    let rows: Vec<_> = [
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
    .collect();
    let report = run(scratch.path(), &rows);
    let failed = differences(&report, &rows);
    assert!(failed.is_empty(), "{failed:#?}");
    assert_eq!(report["untyped"], json!(["Open.additionalProperties"]));

    // What a lenient mapper would take, and a value the types cannot hold.
    let refused: Vec<_> = [
        ("fraction", "Node", r#"{"integer":1.5}"#),
        ("number-as-text", "Node", r#"{"decimal":1}"#),
        ("unknown-member", "Node", r#"{"nope":1}"#),
        ("duplicate", "Node", r#"{"class":"a","class":"b"}"#),
        ("trailing", "Node", "{} {}"),
        ("tag", "Choice", r#"{"kind":"other"}"#),
        ("enum", "Colour", r#""blue""#),
    ]
    .iter()
    .map(|(id, class, text)| ((*id).to_owned(), (*class).to_owned(), (*text).to_owned()))
    .collect();
    for answer in run(scratch.path(), &refused)["answers"].as_array().unwrap() {
        assert!(answer["error"].is_string(), "{answer} was read");
    }
}

#[trace("TC-2666", "FR-194-AC-3")]
#[test]
fn a_value_with_a_member_removed_compares_unequal() {
    let rows = vec![(
        "row".to_owned(),
        "T".to_owned(),
        r#"{"a":1,"b":2}"#.to_owned(),
    )];
    let report = json!({"answers": [{"id": "row", "json": r#"{"a":1.0}"#}]});
    assert_eq!(differences(&report, &rows).len(), 1);
    let report = json!({"answers": [{"id": "row", "json": r#"{"b":2e0,"a":1.0}"#}]});
    assert!(differences(&report, &rows).is_empty());
}

#[trace("TC-2661", "NFR-045-AC-2", "FR-194-AC-5")]
#[test]
fn two_generations_are_byte_identical_and_match_the_golden_manifest() {
    let ir: Value = serde_json::from_str(
        &fs::read_to_string(format!("{INSTANCES}/ir/presence.ir.json")).unwrap(),
    )
    .unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let outputs: Vec<_> = ["first", "second"]
        .iter()
        .map(|name| {
            let out = scratch.path().join(name);
            let (success, _, manifest) = generate(&ir, &out);
            assert!(success, "{manifest}");
            let mut files = Vec::new();
            java_files(&out, &mut files);
            let mut files: BTreeMap<_, _> = files
                .iter()
                .map(|path| {
                    let relative = path.strip_prefix(&out).unwrap().to_owned();
                    (relative, fs::read(path).unwrap())
                })
                .collect();
            files.insert("pom.xml".into(), fs::read(out.join("pom.xml")).unwrap());
            (manifest, files)
        })
        .collect();
    assert_eq!(outputs[0], outputs[1]);
    assert_eq!(outputs[0].0, GOLDEN_MANIFEST);
}

#[trace("TC-2662", "FR-194-AC-6")]
#[test]
fn hostile_text_stays_inside_its_comment_or_literal() {
    let hostile = "*/ \\u002a\\u002f } class X {} /* \\u000a \" \n\r";
    // A member name reaches the generator's own comments, so it may hold no
    // unicode escape.
    let member_name = "*/ } class X {} /* \\ \" \n\r";
    let documents = vec![
        document(
            "Kind",
            json!({"type": "string", "enum": [hostile], "description": hostile}),
        ),
        document(
            "Choice",
            json!({"oneOf": [{"type": "object", "properties": {"kind": {"const": hostile}}}]}),
        ),
        document(
            "Holder",
            json!({"type": "object", "additionalProperties": false, "description": hostile,
                "properties": {member_name: {"type": "string", "description": hostile}}}),
        ),
    ];
    let scratch = tempfile::tempdir().unwrap();
    let plan = java::plan("acme/probe", &documents).unwrap();
    compile_probes(&plan, scratch.path());
    let member = json!({ member_name: "v" }).to_string();
    let rows = vec![
        (
            "literal".to_owned(),
            "Kind".to_owned(),
            json!(hostile).to_string(),
        ),
        ("member".to_owned(), "Holder".to_owned(), member),
    ];
    let failed = differences(&run(scratch.path(), &rows), &rows);
    assert!(failed.is_empty(), "{failed:#?}");
}

#[trace("TC-2662", "FR-194-AC-6")]
#[test]
fn a_name_no_class_can_take_is_refused() {
    for name in [
        "String",
        "Nullable",
        "ProbeJson",
        "int",
        "a b",
        "../x",
        "Ünit",
        "",
    ] {
        let refused = java::plan("acme/probe", &[document(name, json!({"type": "string"}))]);
        assert!(refused.is_err(), "{name:?}");
    }
    let twins = [
        document("Name", json!({"type": "string"})),
        document("NAME", json!({"type": "string"})),
    ];
    assert!(java::plan("acme/probe", &twins).is_err());
    let escaping = json!({"type": "object", "properties": {"\\u002a": {"type": "string"}}});
    assert!(java::plan("acme/probe", &[document("Holder", escaping)]).is_err());

    let mut ir: Value = serde_json::from_str(
        &fs::read_to_string(format!("{INSTANCES}/ir/presence.ir.json")).unwrap(),
    )
    .unwrap();
    ir["types"][0]["displayName"] = "String".into();
    let scratch = tempfile::tempdir().unwrap();
    let out = scratch.path().join("java");
    let (success, manifest, _) = generate(&ir, &out);
    assert!(!success);
    assert_eq!(manifest["state"], "unsupported", "{manifest}");
    assert_eq!(manifest["files"], json!([]));
    assert!(!out.exists());
}

/// A local proxy that counts the connections made to it and closes each.
fn trap() -> (u16, Arc<AtomicUsize>) {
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

fn generate_schema(schema: &Value, port: u16, limits: Limits) -> (Result<(), String>, usize) {
    let scratch = tempfile::tempdir().unwrap();
    let (input, out) = (scratch.path().join("in"), scratch.path().join("out"));
    fs::create_dir_all(&input).unwrap();
    fs::create_dir_all(&out).unwrap();
    fs::write(input.join("Holder.json"), schema.to_string()).unwrap();
    let result = runner::jsonschema2pojo(&toolchain(), &input, &out, "ix.probe", port, limits);
    let mut written = Vec::new();
    java_files(&out, &mut written);
    (result, written.len())
}

#[trace("TC-2675", "NFR-045-AC-1")]
#[test]
fn an_outside_reference_is_refused_and_never_fetched() {
    let outside = json!({"type": "object",
        "properties": {"a": {"$ref": "https://agent-ix.dev/schema/x/Other.json"}}});
    let refused = java::plan("acme/probe", &[document("Holder", outside.clone())]);
    assert!(refused.unwrap_err().contains("names no document"));

    // Handed straight to the generator, its request reaches only the proxy.
    let (port, count) = trap();
    let (result, written) = generate_schema(&outside, port, Limits::default());
    assert!(result.is_err());
    assert_eq!(written, 0);
    assert!(count.load(Ordering::SeqCst) > 0, "the proxy was bypassed");

    let (port, count) = trap();
    let inside = json!({"type": "object", "properties": {"a": {"type": "string"}}});
    let (result, written) = generate_schema(&inside, port, Limits::default());
    result.unwrap();
    assert_eq!((written, count.load(Ordering::SeqCst)), (1, 0));
}

#[trace("TC-2677", "NFR-045-AC-4")]
#[test]
fn a_run_past_its_time_or_size_limit_is_refused() {
    let schema = json!({"type": "object", "properties": {"a": {"type": "string"}}});
    for (limits, named) in [
        (
            Limits {
                timeout: Duration::from_millis(1),
                ..Limits::default()
            },
            "ran longer",
        ),
        (
            Limits {
                max_output_bytes: 1,
                ..Limits::default()
            },
            "wrote more",
        ),
    ] {
        let (result, _) = generate_schema(&schema, CLOSED_PORT, limits);
        let refused = result.unwrap_err();
        assert!(refused.contains(named), "{refused}");
    }
}

#[trace("TC-2676", "FR-194-AC-7")]
#[test]
fn each_tool_reports_the_locked_version() {
    let toolchain = toolchain();
    let lock = Lock::parse(LOCK).unwrap();
    let locked: BTreeMap<_, BTreeSet<_>> =
        lock.artifacts
            .iter()
            .fold(BTreeMap::new(), |mut found, artifact| {
                found
                    .entry(artifact.name.as_str())
                    .or_default()
                    .insert(artifact.version.as_str());
                found
            });
    let version = |name: &str| (*locked[name].first().unwrap()).to_owned();
    let jdk = version("jdk");
    let release = jdk.split('+').next().unwrap();
    let says = |command: &mut Command| {
        let out = command.output().unwrap();
        String::from_utf8(out.stdout).unwrap() + &String::from_utf8(out.stderr).unwrap()
    };
    assert!(says(Command::new(&toolchain.java).arg("-version")).contains(&format!("\"{release}\"")));
    assert_eq!(
        says(Command::new(&toolchain.javac).arg("-version")).trim(),
        format!("javac {release}")
    );
    let generator = says(
        Command::new(&toolchain.java)
            .arg("-cp")
            .arg(std::env::join_paths(&toolchain.generator).unwrap())
            .args(["org.jsonschema2pojo.cli.Jsonschema2PojoCLI", "--version"]),
    );
    assert_eq!(
        generator.trim(),
        format!("jsonschema2pojo version {}", version("jsonschema2pojo-cli"))
    );
}
