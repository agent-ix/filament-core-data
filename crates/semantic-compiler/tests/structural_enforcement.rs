//! Compiles and runs the structural checks generated for subsets,
//! transitions, guards and frames in every target, and reads the generated
//! text where a check must be absent.
//!
//! Each case generates a document through the native compiler's `generate`
//! command, builds the output (a Rust crate, a compiled TypeScript package, a
//! Python package driven by an embedded interpreter) and calls the generated
//! functions with a value they accept and a value they refuse.

use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const BUSINESS: &str = "../extraction-frontend/fixtures/business/expected/semantic-ir.json";
const CONSTRUCTS: &str = "../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json";
const TRANSITION: &str = "agent-ix.instance.TRANSITION_NOT_DECLARED";
const FRAME: &str = "agent-ix.instance.FRAME_VIOLATION";

fn document(relative: &str) -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
    serde_json::from_slice(&fs::read(&path).unwrap_or_else(|error| panic!("{path:?}: {error}")))
        .expect("an IR document")
}

fn node_mut<'a>(ir: &'a mut Value, identity: &str) -> &'a mut Value {
    ir["types"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|node| node["identity"] == identity)
        .unwrap_or_else(|| panic!("{identity}"))
}

/// The constructs fixture with a field the frame of the state machine's
/// operation does not grant, and a machine that inherits it, adds a state and
/// a transition behind a guard of the same clause id, and declares an
/// operation without a frame.
fn constructs_with_inheritance() -> Value {
    let mut ir = document(CONSTRUCTS);
    let machine = node_mut(&mut ir, "ix://agent-ix/orders/SM-001");
    let origin = machine["origin"].clone();
    machine["fields"].as_array_mut().unwrap().push(json!({
        "identity": "ix://agent-ix/orders/SM-001/note",
        "name": "note",
        "typeRef": "ix://agent-ix/orders/String",
        "presence": "optional",
        "nullable": false,
        "defaultKind": "none",
        "extensions": [],
        "origin": origin,
        "multiplicity": {"lower": 0, "upper": 1, "ordered": false, "unique": false}
    }));
    let machine = machine.clone();
    let child = "ix://agent-ix/orders/SM-002";
    let mut cancel = machine["operations"][0].clone();
    let text = cancel
        .to_string()
        .replace("SM-001/advance", "SM-002/cancel");
    cancel = serde_json::from_str(&text).unwrap();
    cancel["name"] = json!("cancel");
    cancel.as_object_mut().unwrap().remove("frame");
    let mut clause = machine["clauses"][0].clone();
    clause["identity"] = json!(format!("{child}/can_ship"));
    ir["types"].as_array_mut().unwrap().push(json!({
        "identity": child,
        "displayName": "ChildLifecycle",
        "kind": machine["kind"],
        "roles": machine["roles"],
        "origin": origin,
        "extensions": [],
        "constraints": [],
        "unknownPolicy": "reject",
        "abstract": false,
        "supertypes": [machine["identity"]],
        "fields": [],
        "operations": [cancel],
        "relationships": [],
        "clauses": [clause],
        "states": [{"identity": format!("{child}/cancelled"), "name": "cancelled", "origin": origin}],
        "transitions": [{
            "identity": format!("{child}/transition0"),
            "from": "ix://agent-ix/orders/SM-001/placed",
            "to": format!("{child}/cancelled"),
            "trigger": "ix://agent-ix/orders/SM-001/advance",
            "guard": "can_ship",
            "emits": [],
            "origin": origin
        }]
    }));
    ir
}

fn generate(ir: &Value, target: &str, scratch: &Path) -> (PathBuf, Value) {
    fs::create_dir_all(scratch).unwrap();
    let input = scratch.join(format!("{target}.ir.json"));
    fs::write(&input, serde_json::to_vec(ir).unwrap()).unwrap();
    let out = scratch.join(target);
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", target, "--ir"])
        .arg(&input)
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

fn lines(output: &[u8]) -> Vec<String> {
    String::from_utf8_lossy(output)
        .lines()
        .map(str::to_owned)
        .collect()
}

fn answer<'a>(lines: &'a [String], name: &str) -> &'a str {
    lines
        .iter()
        .find_map(|line| line.strip_prefix(&format!("{name} ")))
        .unwrap_or_else(|| panic!("no answer for {name}: {lines:#?}"))
}

fn accepted(lines: &[String], name: &str) {
    assert_eq!(answer(lines, name), "ok", "{name}");
}

fn refused(lines: &[String], name: &str, code: &str) {
    let got = answer(lines, name);
    assert!(got.contains(code), "{name}: {got}");
}

/// One optional string field of an owner.
fn string_field(owner: &str, name: &str, origin: &Value, collection: bool) -> Value {
    let multiplicity = if collection {
        json!({"lower": 0, "ordered": false, "unique": false})
    } else {
        json!({"lower": 0, "upper": 1, "ordered": false, "unique": false})
    };
    json!({
        "identity": format!("{owner}/{name}"),
        "name": name,
        "typeRef": "ix://agent-ix/orders/String",
        "presence": "optional",
        "nullable": false,
        "defaultKind": "none",
        "extensions": [],
        "origin": origin,
        "multiplicity": multiplicity
    })
}

/// The constructs fixture whose state machine declares fields named by
/// Python reserved words and soft keywords: `from` and `match` are scalars
/// the frame of its operation does not grant, and `in` is a collection that
/// subsets the collection `class`.
fn keyword_document() -> Value {
    let mut ir = document(CONSTRUCTS);
    let long = "ix://agent-ix/orders/ALongScalarNameThatMakesTheProducerWrapTheDeclarationOfAnAliasedField";
    let mut scalar = node_mut(&mut ir, "ix://agent-ix/orders/String").clone();
    scalar["identity"] = json!(long);
    scalar["displayName"] =
        json!("ALongScalarNameThatMakesTheProducerWrapTheDeclarationOfAnAliasedField");
    scalar["extensions"] = json!([]);
    ir["types"].as_array_mut().unwrap().push(scalar);
    let machine = node_mut(&mut ir, "ix://agent-ix/orders/SM-001");
    let owner = "ix://agent-ix/orders/SM-001";
    let origin = machine["origin"].clone();
    let fields = machine["fields"].as_array_mut().unwrap();
    fields.push(string_field(owner, "from", &origin, false));
    fields.push(string_field(owner, "match", &origin, false));
    let mut class = string_field(owner, "class", &origin, true);
    class["typeRef"] = json!(long);
    fields.push(class);
    let mut subsetting = string_field(owner, "in", &origin, true);
    subsetting["subsets"] = json!([format!("{owner}/class")]);
    subsetting["typeRef"] = json!(long);
    fields.push(subsetting);
    ir
}

/// An abstract machine `MachineA`, a machine `MachineC` that extends it and
/// a machine `MachineB` that extends both, so that `MachineA` is reached
/// twice. Each concrete machine adds a state, and `MachineC` and `MachineB`
/// add a transition; `MachineA` and `MachineC` guard theirs under one clause
/// id.
fn machines_document() -> Value {
    let mut ir = document(CONSTRUCTS);
    let template = node_mut(&mut ir, "ix://agent-ix/orders/SM-001").clone();
    let origin = template["origin"].clone();
    let prefix = "ix://agent-ix/orders/";
    let operation = |owner: &str, name: &str, frame: Value| {
        let mut one = json!({
            "identity": format!("{prefix}{owner}/{name}"),
            "name": name,
            "origin": origin,
            "params": [],
            "pre": [],
            "post": []
        });
        if !frame.is_null() {
            one["frame"] = frame;
        }
        one
    };
    let transition =
        |owner: &str, index: usize, from: &str, to: &str, trigger: &str, guard: Option<&str>| {
            let mut one = json!({
                "identity": format!("{prefix}{owner}/t{index}"),
                "from": format!("{prefix}{from}"),
                "to": format!("{prefix}{to}"),
                "trigger": format!("{prefix}{trigger}"),
                "emits": [],
                "origin": origin
            });
            if let Some(guard) = guard {
                one["guard"] = json!(guard);
            }
            one
        };
    let state = |owner: &str, name: &str| json!({"identity": format!("{prefix}{owner}/{name}"), "name": name, "origin": origin});
    let clause = |owner: &str| {
        let mut one = template["clauses"][0].clone();
        one["clauseId"] = json!("ok");
        one["identity"] = json!(format!("{prefix}{owner}/ok"));
        one
    };
    let machine = |owner: &str,
                   name: &str,
                   is_abstract: bool,
                   supertypes: &[&str],
                   states: Vec<Value>,
                   transitions: Vec<Value>,
                   clauses: Vec<Value>,
                   operations: Vec<Value>| {
        let mut one = template.clone();
        let object = one.as_object_mut().unwrap();
        object.insert("identity".into(), json!(format!("{prefix}{owner}")));
        object.insert("displayName".into(), json!(name));
        object.insert("abstract".into(), json!(is_abstract));
        object.insert(
            "supertypes".into(),
            json!(supertypes
                .iter()
                .map(|one| format!("{prefix}{one}"))
                .collect::<Vec<_>>()),
        );
        let fields = if supertypes.is_empty() {
            vec![string_field(
                &format!("{prefix}{owner}"),
                "level",
                &origin,
                false,
            )]
        } else {
            Vec::new()
        };
        object.insert("fields".into(), json!(fields));
        object.insert("states".into(), json!(states));
        object.insert("transitions".into(), json!(transitions));
        object.insert("clauses".into(), json!(clauses));
        object.insert("operations".into(), json!(operations));
        object.insert("relationships".into(), json!([]));
        one
    };
    let types = ir["types"].as_array_mut().unwrap();
    types.push(machine(
        "SM-A",
        "MachineA",
        true,
        &[],
        vec![state("SM-A", "a1"), state("SM-A", "a2")],
        vec![transition(
            "SM-A",
            0,
            "SM-A/a1",
            "SM-A/a2",
            "SM-A/go",
            Some("ok"),
        )],
        vec![clause("SM-A")],
        vec![operation("SM-A", "go", Value::Null)],
    ));
    types.push(machine(
        "SM-C",
        "MachineC",
        false,
        &["SM-A"],
        vec![state("SM-C", "in")],
        vec![transition(
            "SM-C",
            0,
            "SM-A/a2",
            "SM-C/in",
            "SM-A/go",
            Some("ok"),
        )],
        vec![clause("SM-C")],
        vec![operation("SM-C", "poke", Value::Null)],
    ));
    types.push(machine(
        "SM-B",
        "MachineB",
        false,
        &["SM-A", "SM-C"],
        vec![state("SM-B", "b1")],
        vec![
            transition("SM-B", 0, "SM-C/in", "SM-B/b1", "SM-B/back", None),
            transition("SM-B", 1, "SM-A/a1", "SM-B/b1", "SM-A/go", None),
        ],
        vec![],
        vec![operation("SM-B", "back", Value::Null)],
    ));
    ir
}

const RUST_MACHINES: &str = r#"//! Calls the generated checks of an inherited machine.

use agent_ix_orders::types::machine_b::{
    MachineB as B, MachineBGuard as G, MachineBState as S, MachineBTrigger as T,
};

fn show(result: Result<(), agent_ix_orders::support::ValidationError>) -> String {
    match result {
        Ok(()) => "ok".to_owned(),
        Err(error) => error.to_string(),
    }
}

fn main() {
    let ok = |key: G| move |given: G| given == key;
    println!("a1-a2 {}", show(B::check_transition(S::A1, T::Go, S::A2, ok(G::MachineAOk))));
    println!("a1-b1 {}", show(B::check_transition(S::A1, T::Go, S::B1, |_| false)));
    println!("a2-in-own {}", show(B::check_transition(S::A2, T::Go, S::In, ok(G::MachineCOk))));
    println!("a2-in-wrong-key {}", show(B::check_transition(S::A2, T::Go, S::In, ok(G::MachineAOk))));
    println!("in-b1 {}", show(B::check_transition(S::In, T::Back, S::B1, |_| false)));
    println!("b1-a1 {}", show(B::check_transition(S::B1, T::Go, S::A1, |_| true)));
    println!("a1-targets {}", B::transitions_from(S::A1, T::Go).len());
    println!("states {}", [S::A1 as u8, S::A2 as u8, S::B1 as u8, S::In as u8].map(|one| one.to_string()).join(","));
}
"#;

const RUST_KEYWORDS: &str = r#"//! Calls the generated checks of a machine whose fields are Python keywords.

use agent_ix_orders::types::order_lifecycle::OrderLifecycle as L;
use serde_json::{json, Value};

fn parse(document: Value) -> Result<L, String> {
    serde_json::from_value(document).map_err(|error| error.to_string())
}

fn show<T>(result: Result<T, impl ToString>) -> String {
    match result {
        Ok(_) => "ok".to_owned(),
        Err(error) => error.to_string(),
    }
}

fn model(from: &str, matched: &str, class: &[&str]) -> L {
    parse(json!({"current": "draft", "from": from, "match": matched, "class": class, "in": ["a"]}))
        .expect("a lifecycle")
}

fn main() {
    println!("subsets-ok {}", show(parse(json!({"current": "draft", "class": ["a"], "in": ["a"]}))));
    println!("subsets-bad {}", show(parse(json!({"current": "draft", "class": ["a"], "in": ["z"]}))));
    let before = model("a", "a", &["a"]);
    let frame = |after: L| show(L::check_advance_frame(&before, &after));
    println!("frame-same {}", frame(model("a", "a", &["a"])));
    println!("frame-from {}", frame(model("b", "a", &["a"])));
    println!("frame-match {}", frame(model("a", "b", &["a"])));
    println!("frame-class {}", frame(model("a", "a", &["a", "b"])));
}
"#;

const RUST_BUSINESS: &str = r#"//! Calls the generated transition check.

use agent_ix_orders::types::order_lifecycle::{
    OrderLifecycle as L, OrderLifecycleState as S, OrderLifecycleTrigger as T,
};

fn show(result: Result<(), agent_ix_orders::support::ValidationError>) -> String {
    match result {
        Ok(()) => "ok".to_owned(),
        Err(error) => error.to_string(),
    }
}

fn main() {
    println!("draft-placed {}", show(L::check_transition(S::Draft, T::Advance, S::Placed)));
    println!("placed-shipped {}", show(L::check_transition(S::Placed, T::Advance, S::Shipped)));
    println!("placed-cancelled {}", show(L::check_transition(S::Placed, T::Advance, S::Cancelled)));
    println!("draft-shipped {}", show(L::check_transition(S::Draft, T::Advance, S::Shipped)));
    println!("targets {}", L::transitions_from(S::Placed, T::Advance).len());
}
"#;

const RUST_INHERITED: &str = r#"//! Calls the generated transition and frame checks.

use agent_ix_orders::types::child_lifecycle::{
    ChildLifecycle as C, ChildLifecycleGuard as CG, ChildLifecycleState as CS,
    ChildLifecycleTrigger as CT,
};
use agent_ix_orders::types::order_lifecycle::{
    OrderLifecycle as L, OrderLifecycleState as S, OrderLifecycleTrigger as T,
};
use serde_json::json;

fn show(result: Result<(), agent_ix_orders::support::ValidationError>) -> String {
    match result {
        Ok(()) => "ok".to_owned(),
        Err(error) => error.to_string(),
    }
}

fn model(note: &str, current: &str) -> L {
    serde_json::from_value(json!({"current": current, "note": note})).expect("a lifecycle")
}

fn main() {
    println!("guard-true {}", show(L::check_transition(S::Placed, T::Advance, S::Shipped, |_| true)));
    println!("guard-false {}", show(L::check_transition(S::Placed, T::Advance, S::Shipped, |_| false)));
    println!("undeclared {}", show(L::check_transition(S::Shipped, T::Advance, S::Placed, |_| true)));
    println!("frame-same {}", show(L::check_advance_frame(&model("a", "draft"), &model("a", "placed"))));
    println!("frame-changed {}", show(L::check_advance_frame(&model("a", "draft"), &model("b", "draft"))));
    println!("child-states {}", C::transitions_from(CS::Placed, CT::Advance).len());
    println!(
        "child-own {}",
        show(C::check_transition(CS::Placed, CT::Advance, CS::Cancelled, |key| key == CG::ChildLifecycleCanShip))
    );
    println!(
        "child-own-wrong-key {}",
        show(C::check_transition(CS::Placed, CT::Advance, CS::Cancelled, |key| key == CG::OrderLifecycleCanShip))
    );
    println!(
        "child-inherited {}",
        show(C::check_transition(CS::Placed, CT::Advance, CS::Shipped, |key| key == CG::OrderLifecycleCanShip))
    );
}
"#;

fn run_rust(ir: &Value, driver: &str, scratch: &Path) -> Vec<String> {
    let (crate_root, _) = generate(ir, "rust", scratch);
    let manifest = fs::read_to_string(crate_root.join("Cargo.toml")).unwrap();
    fs::write(
        crate_root.join("Cargo.toml"),
        format!("{manifest}\n[dev-dependencies]\nserde_json = \"=1.0.157\"\n"),
    )
    .unwrap();
    fs::create_dir(crate_root.join("examples")).unwrap();
    fs::write(crate_root.join("examples/probe.rs"), driver).unwrap();
    let run = Command::new(env!("CARGO"))
        .args([
            "run",
            "--offline",
            "--quiet",
            "-j",
            "4",
            "--example",
            "probe",
        ])
        .current_dir(&crate_root)
        .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc"))
        .env("CARGO_NET_OFFLINE", "true")
        .env("CARGO_TARGET_DIR", scratch.join("target"))
        .output()
        .expect("cargo run");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    lines(&run.stdout)
}

const TYPESCRIPT_DRIVER: &str = r#"
import { pathToFileURL } from "node:url";
const v = await import(pathToFileURL(process.argv[1]).href);
const show = (result) => (result.ok ? "ok" : result.errors.map((error) => error.code).join(","));
const out = [];
const say = (name, value) => out.push(`${name} ${value}`);
if (process.argv[2] === "business") {
	const t = (from, to) => show(v.checkOrderLifecycleTransition(from, "advance", to));
	say("draft-placed", t("draft", "placed"));
	say("placed-shipped", t("placed", "shipped"));
	say("placed-cancelled", t("placed", "cancelled"));
	say("draft-shipped", t("draft", "shipped"));
	say("targets", v.transitionsFromOrderLifecycle("placed", "advance").length);
} else if (process.argv[2] === "machines") {
	const check = (from, on, to, key) => show(v.checkMachineBTransition(from, on, to, (given) => given === key));
	say("a1-a2", check("a1", "go", "a2", "MachineA.ok"));
	say("a1-b1", check("a1", "go", "b1", "none"));
	say("a2-in-own", check("a2", "go", "in", "MachineC.ok"));
	say("a2-in-wrong-key", check("a2", "go", "in", "MachineA.ok"));
	say("in-b1", check("in", "back", "b1", "none"));
	say("b1-a1", check("b1", "go", "a1", "none"));
	say("a1-targets", v.transitionsFromMachineB("a1", "go").length);
} else if (process.argv[2] === "states") {
	for (const one of JSON.parse(String.raw`__CASES__`)) {
		const read = (document) => {
		const result = v.validateOrderLifecycle(document);
		return result.ok ? result.value : document;
	};
		say(one.name, show(v.checkOrderLifecycleAdvanceFrame(read(one.before), read(one.after))));
	}
} else if (process.argv[2] === "defaults") {
	const result = v.validateDefaulted({});
	const sorted = (value) => Array.isArray(value) ? value.map(sorted) : value && typeof value === "object" ? Object.fromEntries(Object.keys(value).sort().map((key) => [key, sorted(value[key])])) : value;
	say("read", JSON.stringify(result.ok ? sorted(result.value) : { error: show(result) }));
} else if (process.argv[2] === "bound-snapshot") {
	for (const [name, current] of Object.entries({nonterminal: "draft", terminal: "shipped", absent: undefined, null: null, unknown: "lost"})) {
		const result = v.validateChildLifecycle({...(current === undefined ? {} : {current}), allowed: [current === "shipped" ? "shipped" : "draft"]});
		say(name, result.ok ? "ok" : "refused");
	}
} else if (process.argv[2] === "decimals") {
	for (const one of JSON.parse(String.raw`__DECIMAL_CASES__`)) {
		say(one.name, show(v.validateMeasure(one.document)));
	}
} else if (process.argv[2] === "keywords") {
	const base = { current: "draft", from: "a", match: "a", class: ["a"], in: ["a"] };
	say("subsets-ok", show(v.validateOrderLifecycle(base)));
	say("subsets-bad", show(v.validateOrderLifecycle({ current: "draft", class: ["a"], in: ["z"] })));
	const frame = (change) => show(v.checkOrderLifecycleAdvanceFrame(base, { ...base, ...change }));
	say("frame-same", frame({ current: "placed" }));
	say("frame-from", frame({ from: "b" }));
	say("frame-match", frame({ match: "b" }));
	say("frame-class", frame({ class: ["a", "b"] }));
} else {
	const gate = (open) => () => open;
	say("guard-true", show(v.checkOrderLifecycleTransition("placed", "advance", "shipped", gate(true))));
	say("guard-false", show(v.checkOrderLifecycleTransition("placed", "advance", "shipped", gate(false))));
	say("undeclared", show(v.checkOrderLifecycleTransition("shipped", "advance", "placed", gate(true))));
	const frame = (before, after) => show(v.checkOrderLifecycleAdvanceFrame(before, after));
	say("frame-same", frame({ current: "draft", note: "a" }, { current: "placed", note: "a" }));
	say("frame-changed", frame({ current: "draft", note: "a" }, { current: "draft", note: "b" }));
	say("child-states", v.transitionsFromChildLifecycle("placed", "advance").length);
	const child = (to, key) => show(v.checkChildLifecycleTransition("placed", "advance", to, (given) => given === key));
	say("child-own", child("cancelled", "ChildLifecycle.can_ship"));
	say("child-own-wrong-key", child("cancelled", "OrderLifecycle.can_ship"));
	say("child-inherited", child("shipped", "OrderLifecycle.can_ship"));
	say("child-frame-exported", typeof v.checkChildLifecycleCancelFrame);
}
process.stdout.write(out.join("\n") + "\n");
"#;

fn run_typescript(ir: &Value, scenario: &str, scratch: &Path) -> Vec<String> {
    let (package, _) = generate(ir, "typescript", scratch);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let compiled = scratch.join("compiled");
    let tsc = Command::new(root.join("node_modules/.bin/tsc"))
        .args([
            "--ignoreConfig",
            "--strict",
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
    let run = Command::new("node")
        .args(["--input-type=module", "-e"])
        .arg(
            TYPESCRIPT_DRIVER
                .replace("__CASES__", FRAME_CASES)
                .replace("__DECIMAL_CASES__", DECIMAL_CASES),
        )
        .arg(compiled.join("validators.js"))
        .arg(scenario)
        .output()
        .expect("node");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    lines(&run.stdout)
}

/// Calls the generated Python functions through an embedded interpreter,
/// building each hook from callables the standard library provides.
const PYTHON_DRIVER: &str = r##"use pyo3::prelude::*;
use pyo3::types::PyDict;

fn show(result: PyResult<Bound<'_, PyAny>>, py: Python<'_>) -> String {
    match result {
        Ok(_) => "ok".to_owned(),
        Err(error) => {
            let value = error.value(py);
            if let Ok(code) = value.getattr("code").and_then(|code| code.extract::<String>()) {
                return code;
            }
            if let Ok(first) = value.call_method0("errors").and_then(|all| all.get_item(0)) {
                if let Ok(kind) = first.get_item("type").and_then(|kind| kind.extract::<String>()) {
                    return kind;
                }
            }
            format!("not a refusal: {error}")
        }
    }
}

fn validate<'py>(py: Python<'py>, module: &str, class: &str, document: &str) -> PyResult<Bound<'py, PyAny>> {
    let value = py.import("json")?.call_method1("loads", (document,))?;
    let adapter = py.import("pydantic")?.getattr("TypeAdapter")?;
    let class = py.import(format!("generated_models.{module}"))?.getattr(class)?;
    let depth = PyDict::new(py);
    depth.set_item("_parent_depth", 0)?;
    adapter.call((class,), Some(&depth))?.call_method1("validate_python", (value,))
}

fn say(name: &str, value: String) {
    println!("{name} {value}");
}

fn main() {
    let mut arguments = std::env::args().skip(1);
    let scenario = arguments.next().expect("the scenario");
    let package_dir = arguments.next().expect("the package directory");
    Python::attach(|py| {
        let mut modules = 0;
        for entry in std::fs::read_dir(&package_dir).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let Some(stem) = name.strip_suffix(".py") else { continue };
            let module = if stem == "__init__" { "generated_models".to_owned() } else { format!("generated_models.{stem}") };
            py.import(module.as_str()).unwrap_or_else(|error| panic!("{module} does not import: {error}"));
            modules += 1;
        }
        say("modules", modules.to_string());
        let package = py.import("generated_models").unwrap();
        let operator = py.import("operator").unwrap();
        let functools = py.import("functools").unwrap();
        let equal_to = |key: &str| functools.getattr("partial").unwrap().call1((operator.getattr("eq").unwrap(), key)).unwrap();
        let names = |list: Bound<'_, PyAny>| -> String {
            list.try_iter().unwrap().map(|item| {
                let item = item.unwrap();
                let state = item.get_item(0).unwrap_or(item);
                state.getattr("value").unwrap().extract::<String>().unwrap()
            }).collect::<Vec<_>>().join(",")
        };
        match scenario.as_str() {
            "bound-snapshot" => for (name, input) in [
                ("nonterminal", r#"{"current":"draft","allowed":["draft"]}"#),
                ("terminal", r#"{"current":"shipped","allowed":["shipped"]}"#),
                ("absent", r#"{"allowed":["draft"]}"#),
                ("null", r#"{"current":null,"allowed":["draft"]}"#),
                ("unknown", r#"{"current":"lost","allowed":["draft"]}"#),
            ] {
                let result = validate(py, "ChildLifecycle", "ChildLifecycle", input);
                say(name, if result.is_ok() { "ok" } else { "refused" }.to_owned());
            },
            "business" => {
                let lifecycle = py.import("generated_models.OrderLifecycle").unwrap();
                let state = |name: &str| lifecycle.getattr("OrderLifecycleState").unwrap().call1((name,)).unwrap();
                let trigger = |name: &str| package.getattr("OrderLifecycleTrigger").unwrap().call1((name,)).unwrap();
                let check = package.getattr("check_order_lifecycle_transition").unwrap();
                let t = |from: &str, to: &str| show(check.call1((state(from), trigger("advance"), state(to))), py);
                say("draft-placed", t("draft", "placed"));
                say("placed-shipped", t("placed", "shipped"));
                say("placed-cancelled", t("placed", "cancelled"));
                say("draft-shipped", t("draft", "shipped"));
                let from = package.getattr("order_lifecycle_transitions_from").unwrap();
                say("targets", from.call1((state("placed"), trigger("advance"))).unwrap().len().unwrap().to_string());
            }
            "machines" => {
                let machine = py.import("generated_models.MachineB").unwrap();
                let state = |name: &str| machine.getattr("MachineBState").unwrap().call1((name,)).unwrap();
                let trigger = |name: &str| package.getattr("MachineBTrigger").unwrap().call1((name,)).unwrap();
                let check = package.getattr("check_machine_b_transition").unwrap();
                let t = |from: &str, on: &str, to: &str, key: &str| show(check.call1((state(from), trigger(on), state(to), equal_to(key))), py);
                say("a1-a2", t("a1", "go", "a2", "MachineA.ok"));
                say("a1-b1", t("a1", "go", "b1", "MachineA.ok"));
                say("a2-in-own", t("a2", "go", "in", "MachineC.ok"));
                say("a2-in-wrong-key", t("a2", "go", "in", "MachineA.ok"));
                say("in-b1", t("in", "back", "b1", "none"));
                say("b1-a1", t("b1", "go", "a1", "none"));
                let from = package.getattr("machine_b_transitions_from").unwrap();
                say("a1-targets", names(from.call1((state("a1"), trigger("go"))).unwrap()));
                say("states", machine.getattr("MachineBState").unwrap().try_iter().unwrap().map(|one| one.unwrap().getattr("value").unwrap().extract::<String>().unwrap()).collect::<Vec<_>>().join(","));
                let abstract_check = package.hasattr("check_machine_a_transition").unwrap();
                say("abstract-check", if abstract_check { "function".to_owned() } else { "undefined".to_owned() });
            }
            "states" => {
                let cases: Vec<serde_json::Value> = serde_json::from_str(r#"__CASES__"#).unwrap();
                let frame = package.getattr("check_order_lifecycle_advance_frame").unwrap();
                for case in cases.iter() {
                    let read = |key: &str| validate(py, "OrderLifecycle", "OrderLifecycle", &case[key].to_string()).unwrap();
                    say(case["name"].as_str().unwrap(), show(frame.call1((read("before"), read("after"))), py));
                }
            }
            "unique-root" => {
                let root = |name: &str, document: &str| {
                    if validate(py, name, name, document).is_ok() { "accepted" } else { "refused" }.to_owned()
                };
                say("repeat", root("Distinct", r#"["a", "a"]"#));
                say("distinct", root("Distinct", r#"["a", "b"]"#));
                say("named", root("Loose", r#"["a", "a"]"#));
                say("aliased", root("Plainu", r#"["a", "a"]"#));
                say("aliased_distinct", root("Plainu", r#"["a", "b"]"#));
                let class = py.import("generated_models.Distinct").unwrap().getattr("Distinct").unwrap();
                let built = if class.hasattr("model_fields").unwrap() {
                    class.call1((vec!["a", "a"],)).map(|_| "accepted").unwrap_or("refused").to_owned()
                } else {
                    root("Distinct", r#"["a", "a"]"#)
                };
                say("built", built);
            }
            "days" => {
                let long = "X".repeat(80);
                let root = |name: &str, document: &str| show(validate(py, name, name, document), py);
                for (label, value) in [
                    ("day", r#""2024-05-06""#),
                    ("seconds", "86400"),
                    ("seconds-text", r#""86400""#),
                    ("with-time", r#""2024-05-06T00:00:00""#),
                ] {
                    say(&format!("alias-of-union-{label}"), root("DueAlias", &format!(r#"{{"kind": "day", "value": {value}}}"#)));
                    say(&format!("alias-of-map-{label}"), root("ClosuresAlias", &format!(r#"{{"k": {value}}}"#)));
                    say(&format!("long-map-{label}"), root(&format!("Closures{long}"), &format!(r#"{{"k": {value}}}"#)));
                    say(&format!("long-day-{label}"), root(&format!("Someday{long}"), value));
                    say(&format!("long-union-{label}"), root(&format!("Due{long}"), &format!(r#"{{"kind": "day", "value": {value}}}"#)));
                    say(&format!("untagged-{label}"), root("Mixed", value));
                }
                say("untagged-other", root("Mixed", r#""123e4567-e89b-42d3-a456-426614174000""#));
                let datetime = py.import("datetime").unwrap();
                let day = |year: i32| datetime.getattr("date").unwrap().call1((year, 5, 6)).unwrap();
                let instant = |hour: i32| datetime.getattr("datetime").unwrap().call1((2024, 5, 6, hour)).unwrap();
                let bounded = |value: Bound<'_, PyAny>| {
                    let dict = PyDict::new(py);
                    dict.set_item("opens", value).unwrap();
                    show(package.getattr("Season").unwrap().call((), Some(&dict)), py)
                };
                say("constructor-within", bounded(day(2024)));
                say("constructor-below", bounded(day(2023)));
                say("constructor-above", bounded(day(2025)));
                say("constructor-midnight", bounded(instant(0)));
                say("constructor-with-time", bounded(instant(5)));
                say("constructor-bytes", bounded(pyo3::types::PyBytes::new(py, b"86400").into_any()));
                let decimal = py.import("decimal").unwrap().getattr("Decimal").unwrap().call1((86400,)).unwrap();
                say("constructor-decimal", bounded(decimal));
                let scope = PyDict::new(py);
                for name in ["types", "collections"] {
                    scope.set_item(name, py.import(name).unwrap()).unwrap();
                }
                let adapter = py.import("pydantic").unwrap().getattr("TypeAdapter").unwrap();
                let depth = PyDict::new(py);
                depth.set_item("_parent_depth", 0).unwrap();
                let given = |class: &str, expression: &str| {
                    let value = py.import("builtins").unwrap().call_method1("eval", (expression, &scope)).unwrap();
                    let class = py.import(format!("generated_models.{class}")).unwrap().getattr(class).unwrap();
                    show(adapter.call((class,), Some(&depth)).unwrap().call_method1("validate_python", (value,)), py)
                };
                for (label, day) in [("day", "'2024-05-06'"), ("seconds", "86400"), ("seconds-text", "'86400'"), ("early", "'2023-05-06'")] {
                    for (shape, items) in [
                        ("list", "[@]"),
                        ("tuple", "(@,)"),
                        ("set", "{@}"),
                        ("frozenset", "frozenset({@})"),
                        ("deque", "collections.deque([@])"),
                        ("keys", "{@: 1}.keys()"),
                        ("values", "{1: @}.values()"),
                        ("generator", "(one for one in [@])"),
                        ("iterator", "iter([@])"),
                    ] {
                        let items = items.replace('@', day);
                        for member in ["days", "terms"] {
                            say(&format!("{member}-{shape}-{label}"), given("Season", &format!("{{'opens': '2024-05-06', '{member}': {items}}}")));
                        }
                        say(&format!("root-{shape}-{label}"), given("Terms", &items));
                    }
                    for (shape, open, close) in [("proxy", "types.MappingProxyType(", ")"), ("userdict", "collections.UserDict(", ")")] {
                        say(&format!("record-{shape}-{label}"), given("Season", &format!("{open}{{'opens': {day}}}{close}")));
                        say(&format!("case-{shape}-{label}"), given("Due", &format!("{open}{{'kind': 'day', 'value': {day}}}{close}")));
                        say(&format!("table-{shape}-{label}"), given("Season", &format!("{{'opens': '2024-05-06', 'table': {open}{{'k': {day}}}{close}}}")));
                    }
                    for class in ["Loop", "LoopAlias"] {
                        say(&format!("{class}-{label}"), given(class, &format!("{{'kind': 'day', 'value': {day}}}")));
                        say(&format!("{class}-nested-{label}"), given(class, &format!("{{'kind': 'node', 'value': {{'loop': {{'kind': 'day', 'value': {day}}}}}}}")));
                    }
                    say(&format!("chain-{label}"), given("Chain", &format!("{{'kind': 'node', 'value': {{'chain': {{'kind': 'day', 'value': {day}}}}}}}")));
                    say(&format!("knot-{label}"), given("Knot", day));
                    say(&format!("knot-nested-{label}"), given("Knot", &format!("{{'knot': {day}}}")));
                    say(&format!("node-{label}"), given("Node", &format!("{{'on': {day}}}")));
                    say(&format!("untagged-alias-{label}"), given("MixedAlias", day));
                    say(&format!("untagged-alias-alias-{label}"), given("MixedAliasAlias", day));
                }
                say("coil", given("Coil", "{'kind': 'day', 'value': {'on': '2024-05-06'}}"));
                say("alias-alias-module", if package.hasattr("DueAliasAlias").unwrap() { "ok" } else { "missing" }.to_owned());
            }
            "unique-constructor" => {
                let class = py.import("generated_models.Collected").unwrap().getattr("Collected").unwrap();
                let built = |keywords: &[(&str, Vec<&str>)]| {
                    let dict = PyDict::new(py);
                    for (key, items) in keywords {
                        dict.set_item(key, items).unwrap();
                    }
                    if class.call((), Some(&dict)).is_ok() { "accepted" } else { "refused" }.to_owned()
                };
                say("repeat", built(&[("distinct", vec!["a", "a"])]));
                say("distinct", built(&[("distinct", vec!["a", "b"])]));
                say("alias", built(&[("aliased", vec!["a", "a"])]));
                say("validated", show(validate(py, "Collected", "Collected", r#"{"distinct": ["a", "a"]}"#), py));
                if !class.hasattr("model_fields").unwrap() {
                    let positional = class.call1((vec!["a", "a"],));
                    say("positional", if positional.is_ok() { "accepted" } else { "refused" }.to_owned());
                }
            }
            "restated-constructor" => {
                let class = py.import("generated_models.Solo").unwrap().getattr("Solo").unwrap();
                let keyword = |text: &str| {
                    let dict = PyDict::new(py);
                    dict.set_item("restated", text).unwrap();
                    if class.call((), Some(&dict)).is_ok() { "accepted" } else { "refused" }.to_owned()
                };
                say("keyword-good", keyword("az"));
                say("keyword-bad", keyword("ab"));
                say("validated-bad", show(validate(py, "Solo", "Solo", r#"{"restated": "ab"}"#), py));
                if !class.hasattr("model_fields").unwrap() {
                    let positional = |text: &str| {
                        if class.call1((text,)).is_ok() { "accepted" } else { "refused" }.to_owned()
                    };
                    say("positional-good", positional("az"));
                    say("positional-bad", positional("ab"));
                }
            }
            "defaults" => {
                let read = validate(py, "Defaulted", "Defaulted", "{}").unwrap();
                let wire = py.import("pydantic_core").unwrap().call_method1("to_jsonable_python", (&read,)).unwrap();
                let dumped = py.import("json").unwrap().call_method1("dumps", (wire,)).unwrap();
                say("read", dumped.extract::<String>().unwrap());
            }
            "copies" => {
                let frame = package.getattr("check_order_lifecycle_advance_frame").unwrap();
                let dataclasses = py.import("dataclasses").unwrap();
                for (name, document) in [
                    ("copy-absent", r#"{"current": "draft", "req_prices": []}"#),
                    ("copy-null", r#"{"current": "draft", "req_prices": [], "opt_prices": null, "one_name": null}"#),
                ] {
                    let before = validate(py, "OrderLifecycle", "OrderLifecycle", document).unwrap();
                    let after = if before.hasattr("model_copy").unwrap() {
                        before.call_method0("model_copy").unwrap()
                    } else {
                        dataclasses.getattr("replace").unwrap().call1((&before,)).unwrap()
                    };
                    say(name, show(frame.call1((&before, &after)), py));
                    say(&format!("{name}-reversed"), show(frame.call1((&after, &before)), py));
                }
            }
            "constructor" => {
                let class = py.import("generated_models.OrderLifecycle").unwrap().getattr("OrderLifecycle").unwrap();
                let built = |member: &str| {
                    let keywords = PyDict::new(py);
                    keywords.set_item("current", "draft").unwrap();
                    keywords.set_item("req_prices", Vec::<String>::new()).unwrap();
                    keywords.set_item(member, py.None()).unwrap();
                    if class.call((), Some(&keywords)).is_ok() { "accepted" } else { "refused" }.to_owned()
                };
                say("constructor-optional-null", built("plain_prices"));
                say("constructor-nullable-null", built("opt_prices"));
                say("validated-optional-null", show(validate(py, "OrderLifecycle", "OrderLifecycle", r#"{"current": "draft", "req_prices": [], "plain_prices": null}"#), py));
                if class.hasattr("model_fields").unwrap() {
                    let proxy = py.import("types").unwrap().getattr("MappingProxyType").unwrap();
                    let members = PyDict::new(py);
                    members.set_item("current", "draft").unwrap();
                    members.set_item("req_prices", Vec::<String>::new()).unwrap();
                    let validate_proxy = || show(class.call_method1("model_validate", (proxy.call1((&members,)).unwrap(),)), py);
                    say("proxy-optional-absent", validate_proxy());
                    members.set_item("opt_prices", py.None()).unwrap();
                    say("proxy-nullable-null", validate_proxy());
                    members.set_item("plain_prices", py.None()).unwrap();
                    say("proxy-optional-null", validate_proxy());
                }
            }
            "keywords" => {
                let module = "OrderLifecycle";
                let class = "OrderLifecycle";
                let base = r#"{"current": "draft", "from": "a", "match": "a", "class": ["a"], "in": ["a"]}"#;
                say("subsets-ok", show(validate(py, module, class, base), py));
                say("subsets-bad", show(validate(py, module, class, r#"{"current": "draft", "class": ["a"], "in": ["z"]}"#), py));
                let frame = package.getattr("check_order_lifecycle_advance_frame").unwrap();
                let before = validate(py, module, class, base).unwrap();
                for (name, document) in [
                    ("frame-same", r#"{"current": "placed", "from": "a", "match": "a", "class": ["a"], "in": ["a"]}"#),
                    ("frame-from", r#"{"current": "draft", "from": "b", "match": "a", "class": ["a"], "in": ["a"]}"#),
                    ("frame-match", r#"{"current": "draft", "from": "a", "match": "b", "class": ["a"], "in": ["a"]}"#),
                    ("frame-class", r#"{"current": "draft", "from": "a", "match": "a", "class": ["a", "b"], "in": ["a"]}"#),
                ] {
                    let after = validate(py, module, class, document).unwrap();
                    say(name, show(frame.call1((&before, after)), py));
                }
            }
            _ => {
                let lifecycle = py.import("generated_models.OrderLifecycle").unwrap();
                let state = |name: &str| lifecycle.getattr("OrderLifecycleState").unwrap().call1((name,)).unwrap();
                let trigger = |name: &str| package.getattr("OrderLifecycleTrigger").unwrap().call1((name,)).unwrap();
                let check = package.getattr("check_order_lifecycle_transition").unwrap();
                let open = py.import("builtins").unwrap().getattr("bool").unwrap();
                let shut = operator.getattr("not_").unwrap();
                say("guard-true", show(check.call1((state("placed"), trigger("advance"), state("shipped"), open.clone())), py));
                say("guard-false", show(check.call1((state("placed"), trigger("advance"), state("shipped"), shut.clone())), py));
                say("undeclared", show(check.call1((state("shipped"), trigger("advance"), state("placed"), open.clone())), py));
                let model = |note: &str, current: &str| validate(py, "OrderLifecycle", "OrderLifecycle", &format!(r#"{{"current": "{current}", "note": "{note}"}}"#)).unwrap();
                let frame = package.getattr("check_order_lifecycle_advance_frame").unwrap();
                say("frame-same", show(frame.call1((model("a", "draft"), model("a", "placed"))), py));
                say("frame-changed", show(frame.call1((model("a", "draft"), model("b", "draft"))), py));
                let child_module = py.import("generated_models.ChildLifecycle").unwrap();
                let child_state = |name: &str| child_module.getattr("ChildLifecycleState").unwrap().call1((name,)).unwrap();
                let child_trigger = package.getattr("ChildLifecycleTrigger").unwrap().call1(("advance",)).unwrap();
                let child_from = package.getattr("child_lifecycle_transitions_from").unwrap();
                say("child-states", child_from.call1((child_state("placed"), &child_trigger)).unwrap().len().unwrap().to_string());
                let child_check = package.getattr("check_child_lifecycle_transition").unwrap();
                let child = |to: &str, key: &str| show(child_check.call1((child_state("placed"), &child_trigger, child_state(to), equal_to(key))), py);
                say("child-own", child("cancelled", "ChildLifecycle.can_ship"));
                say("child-own-wrong-key", child("cancelled", "OrderLifecycle.can_ship"));
                say("child-inherited", child("shipped", "OrderLifecycle.can_ship"));
                let exported = package.hasattr("check_child_lifecycle_cancel_frame").unwrap();
                say("child-frame-exported", if exported { "function".to_owned() } else { "undefined".to_owned() });
            }
        }
    });
}
"##;

fn run_python(ir: &Value, target: &str, scenario: &str, scratch: &Path) -> Vec<String> {
    let (generated, _) = generate(ir, target, scratch);
    let site_root = scratch.join("site");
    fs::create_dir(&site_root).unwrap();
    fs::rename(&generated, site_root.join("generated_models")).unwrap();
    let consumer = scratch.join("consumer");
    fs::create_dir_all(consumer.join("src")).unwrap();
    fs::write(
        consumer.join("src/main.rs"),
        PYTHON_DRIVER.replace("__CASES__", FRAME_CASES),
    )
    .unwrap();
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
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let environment = std::env::var_os("VIRTUAL_ENV")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join(".venv"));
    let site = fs::read_dir(environment.join("lib"))
        .expect("the Python environment: run `poetry install`")
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("site-packages"))
        .find(|path| path.is_dir())
        .expect("a site-packages directory");
    let python = environment.join("bin/python");
    let run = Command::new(env!("CARGO"))
        .args(["run", "--offline", "--locked", "-j", "4", "--quiet", "--"])
        .arg(scenario)
        .arg(site_root.join("generated_models"))
        .current_dir(&consumer)
        .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc"))
        .env("CARGO_TARGET_DIR", scratch.join("target"))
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
    lines(&run.stdout)
}

fn assert_business(lines: &[String]) {
    accepted(lines, "draft-placed");
    accepted(lines, "placed-shipped");
    accepted(lines, "placed-cancelled");
    refused(lines, "draft-shipped", TRANSITION);
    assert_eq!(answer(lines, "targets"), "2");
}

fn assert_inherited(lines: &[String]) {
    accepted(lines, "guard-true");
    refused(lines, "guard-false", TRANSITION);
    refused(lines, "undeclared", TRANSITION);
    accepted(lines, "frame-same");
    refused(lines, "frame-changed", FRAME);
    assert_eq!(answer(lines, "child-states"), "2");
    accepted(lines, "child-own");
    refused(lines, "child-own-wrong-key", TRANSITION);
    accepted(lines, "child-inherited");
}

#[trace(
    "TC-2002",
    "FR-156-AC-8",
    "FR-156-AC-9",
    "FR-156-AC-10",
    "FR-156-AC-11"
)]
#[test]
fn the_generated_rust_crate_checks_the_business_transitions() {
    let scratch = tempfile::tempdir().unwrap();
    assert_business(&run_rust(
        &document(BUSINESS),
        RUST_BUSINESS,
        scratch.path(),
    ));
}

#[trace(
    "TC-2002",
    "FR-156-AC-8",
    "FR-156-AC-9",
    "FR-156-AC-10",
    "FR-156-AC-11"
)]
#[test]
fn the_generated_typescript_checks_the_business_transitions() {
    let scratch = tempfile::tempdir().unwrap();
    assert_business(&run_typescript(
        &document(BUSINESS),
        "business",
        scratch.path(),
    ));
}

#[trace(
    "TC-2002",
    "FR-156-AC-8",
    "FR-156-AC-9",
    "FR-156-AC-10",
    "FR-156-AC-11"
)]
#[test]
fn the_generated_python_checks_the_business_transitions() {
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        assert_business(&run_python(
            &document(BUSINESS),
            target,
            "business",
            scratch.path(),
        ));
    }
}

#[trace(
    "TC-2002",
    "TC-2003",
    "TC-2004",
    "FR-156-AC-8",
    "FR-156-AC-12",
    "FR-156-AC-13",
    "FR-156-AC-14",
    "FR-156-AC-16",
    "FR-156-AC-17",
    "FR-156-AC-18"
)]
#[test]
fn the_generated_rust_crate_checks_guards_frames_and_inherited_machines() {
    let scratch = tempfile::tempdir().unwrap();
    assert_inherited(&run_rust(
        &constructs_with_inheritance(),
        RUST_INHERITED,
        scratch.path(),
    ));
}

#[trace(
    "TC-2002",
    "TC-2003",
    "TC-2004",
    "FR-156-AC-8",
    "FR-156-AC-12",
    "FR-156-AC-13",
    "FR-156-AC-14",
    "FR-156-AC-16",
    "FR-156-AC-17",
    "FR-156-AC-18",
    "FR-156-AC-19"
)]
#[test]
fn the_generated_typescript_checks_guards_frames_and_inherited_machines() {
    let scratch = tempfile::tempdir().unwrap();
    let got = run_typescript(&constructs_with_inheritance(), "constructs", scratch.path());
    assert_inherited(&got);
    assert_eq!(answer(&got, "child-frame-exported"), "undefined");
}

#[trace(
    "TC-2002",
    "TC-2003",
    "TC-2004",
    "FR-156-AC-8",
    "FR-156-AC-12",
    "FR-156-AC-13",
    "FR-156-AC-14",
    "FR-156-AC-16",
    "FR-156-AC-17",
    "FR-156-AC-18",
    "FR-156-AC-19"
)]
#[test]
fn the_generated_python_checks_guards_frames_and_inherited_machines() {
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let got = run_python(
            &constructs_with_inheritance(),
            target,
            "constructs",
            scratch.path(),
        );
        assert_inherited(&got);
        assert_eq!(answer(&got, "child-frame-exported"), "undefined");
    }
}

fn advisories(manifest: &Value) -> Vec<String> {
    manifest["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entry| entry["message"].as_str().map(str::to_owned))
        .collect()
}

fn assert_subsets_without_a_check(ir: &Value) {
    let scratch = tempfile::tempdir().unwrap();
    for target in [
        "rust",
        "typescript",
        "python-pydantic-v2",
        "python-dataclass",
    ] {
        let (out, manifest) = generate(ir, target, &scratch.path().join(target));
        assert!(
            advisories(&manifest)
                .iter()
                .any(|message| message.contains("carries subsets as data and enforces none")),
            "{target}: the subsets advisory stays"
        );
        let mut generated = String::new();
        for entry in walk(&out) {
            generated.push_str(&fs::read_to_string(entry).unwrap_or_default());
        }
        assert!(!generated.contains("SUBSET_VIOLATION"), "{target}");
    }
}

#[trace("TC-2001", "FR-156-AC-7", "FR-142-AC-8")]
#[test]
fn subsets_over_different_types_generate_no_check_and_keep_the_advisory() {
    let mut ir = document(CONSTRUCTS);
    let order = node_mut(&mut ir, "ix://agent-ix/orders/FR-001");
    for field in order["fields"].as_array_mut().unwrap() {
        if field["name"] == "badges" {
            field["typeRef"] = json!("ix://agent-ix/orders/FR-001Note");
        }
    }
    assert_subsets_without_a_check(&ir);
}

#[trace("TC-2001", "FR-156-AC-7", "FR-142-AC-8")]
#[test]
fn subsets_over_different_nullability_generate_no_check_and_keep_the_advisory() {
    let mut ir = document(CONSTRUCTS);
    let order = node_mut(&mut ir, "ix://agent-ix/orders/FR-001");
    for field in order["fields"].as_array_mut().unwrap() {
        if field["name"] == "badges" {
            field["nullable"] = json!(true);
        }
    }
    assert_subsets_without_a_check(&ir);
}

fn walk(directory: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(walk(&path));
        } else {
            found.push(path);
        }
    }
    found
}

#[trace("TC-2004", "FR-156-AC-19")]
#[test]
fn an_interface_owner_gets_no_frame_check() {
    let mut ir = document(CONSTRUCTS);
    let repository = node_mut(&mut ir, "ix://agent-ix/orders/RP-001");
    for operation in repository["operations"].as_array_mut().unwrap() {
        operation["frame"] = json!({"modifies": ["ix://agent-ix/orders/SM-001/current"], "creates": [], "deletes": []});
    }
    let scratch = tempfile::tempdir().unwrap();
    let (out, _) = generate(&ir, "rust", scratch.path());
    let repository = fs::read_to_string(out.join("src/types/order_repository.rs")).unwrap();
    assert!(!repository.contains("_frame"));
    let (out, _) = generate(&ir, "typescript", scratch.path());
    let validators = fs::read_to_string(out.join("validators.ts")).unwrap();
    assert!(!validators.contains("checkOrderRepository"));
}

fn assert_keywords(lines: &[String]) {
    accepted(lines, "subsets-ok");
    refused(lines, "subsets-bad", "SUBSET_VIOLATION");
    accepted(lines, "frame-same");
    refused(lines, "frame-from", FRAME);
    refused(lines, "frame-match", FRAME);
    refused(lines, "frame-class", FRAME);
}

fn assert_machines(lines: &[String]) {
    assert_machines_with(lines, "2");
}

fn assert_machines_with(lines: &[String], targets: &str) {
    accepted(lines, "a1-a2");
    accepted(lines, "a1-b1");
    accepted(lines, "a2-in-own");
    refused(lines, "a2-in-wrong-key", TRANSITION);
    accepted(lines, "in-b1");
    refused(lines, "b1-a1", TRANSITION);
    assert_eq!(answer(lines, "a1-targets"), targets);
}

#[trace("TC-2004", "FR-156-AC-1", "FR-156-AC-18", "FR-156-AC-30")]
#[test]
fn the_generated_rust_crate_reads_fields_named_by_keywords() {
    let scratch = tempfile::tempdir().unwrap();
    assert_keywords(&run_rust(
        &keyword_document(),
        RUST_KEYWORDS,
        scratch.path(),
    ));
}

#[trace("TC-2004", "FR-156-AC-1", "FR-156-AC-18", "FR-156-AC-30")]
#[test]
fn the_generated_typescript_reads_fields_named_by_keywords() {
    let scratch = tempfile::tempdir().unwrap();
    assert_keywords(&run_typescript(
        &keyword_document(),
        "keywords",
        scratch.path(),
    ));
}

#[trace("TC-2004", "FR-156-AC-1", "FR-156-AC-18", "FR-156-AC-30")]
#[test]
fn the_generated_python_reads_fields_named_by_keywords_in_every_profile() {
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let got = run_python(&keyword_document(), target, "keywords", scratch.path());
        assert!(
            answer(&got, "modules").parse::<usize>().unwrap() > 0,
            "{target}"
        );
        assert_keywords(&got);
    }
}

/// Every symbol an advisory names as a generated check appears in the output
/// of the target that reported it.
fn assert_advisories_name_generated_symbols(target: &str, manifest: &Value, out: &Path) {
    let mut generated = String::new();
    for entry in walk(out) {
        generated.push_str(&fs::read_to_string(entry).unwrap_or_default());
    }
    for message in advisories(manifest) {
        if !message.contains("refuses a violation only when called") {
            continue;
        }
        let named = message.split('`').skip(1).step_by(2);
        for symbol in named {
            let symbol = symbol.rsplit("::").next().unwrap();
            assert!(
                generated.contains(symbol),
                "{target}: the advisory names {symbol}, which the output does not define: {message}"
            );
        }
    }
}

/// No target generates a transition check for the abstract machine, and
/// no advisory names one.
#[trace("TC-2002", "FR-156-AC-27")]
#[test]
fn no_target_generates_a_transition_check_for_an_abstract_machine() {
    let ir = machines_document();
    let scratch = tempfile::tempdir().unwrap();
    for (target, symbol) in [
        ("rust", "MachineA::check_transition"),
        ("typescript", "checkMachineATransition"),
        ("python-pydantic-v2", "check_machine_a_transition"),
        ("python-dataclass", "check_machine_a_transition"),
    ] {
        let (out, manifest) = generate(&ir, target, &scratch.path().join(target));
        let mut generated = String::new();
        for entry in walk(&out) {
            generated.push_str(&fs::read_to_string(entry).unwrap_or_default());
        }
        let bare = symbol.rsplit("::").next().unwrap();
        assert!(
            generated.contains(
                &bare
                    .replace("MachineA", "MachineB")
                    .replace("machine_a", "machine_b")
            ),
            "{target}: the concrete machine keeps its check"
        );
        let abstract_check = if target == "rust" {
            generated.contains("impl MachineA")
        } else {
            generated.contains(bare)
        };
        assert!(!abstract_check, "{target}: {symbol}");
        for message in advisories(&manifest) {
            assert!(!message.contains(symbol), "{target}: {message}");
        }
        assert_advisories_name_generated_symbols(target, &manifest, &out);
    }
}

#[trace(
    "TC-2003",
    "FR-156-AC-13",
    "FR-156-AC-14",
    "FR-156-AC-15",
    "FR-156-AC-16",
    "FR-156-AC-28"
)]
#[test]
fn the_generated_rust_crate_counts_a_supertype_reached_twice_once() {
    let scratch = tempfile::tempdir().unwrap();
    let got = run_rust(&machines_document(), RUST_MACHINES, scratch.path());
    assert_machines(&got);
    assert_eq!(answer(&got, "states"), "0,1,2,3");
}

#[trace(
    "TC-2003",
    "FR-156-AC-13",
    "FR-156-AC-14",
    "FR-156-AC-15",
    "FR-156-AC-16",
    "FR-156-AC-28"
)]
#[test]
fn the_generated_typescript_counts_a_supertype_reached_twice_once() {
    let scratch = tempfile::tempdir().unwrap();
    let ir = machines_document();
    assert_machines(&run_typescript(&ir, "machines", scratch.path()));
    let (out, _) = generate(&ir, "typescript", &scratch.path().join("text"));
    let types = fs::read_to_string(out.join("types.ts")).unwrap();
    assert!(types.contains(r#"export type MachineBState = "a1" | "a2" | "b1" | "in";"#));
    assert!(types.contains(r#"export type MachineBGuard = "MachineA.ok" | "MachineC.ok";"#));
}

#[trace(
    "TC-2003",
    "FR-156-AC-13",
    "FR-156-AC-14",
    "FR-156-AC-15",
    "FR-156-AC-16",
    "FR-156-AC-28"
)]
#[test]
fn the_generated_python_counts_a_supertype_reached_twice_once() {
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let got = run_python(&machines_document(), target, "machines", scratch.path());
        assert!(
            answer(&got, "modules").parse::<usize>().unwrap() > 0,
            "{target}"
        );
        assert_machines_with(&got, "a2,b1");
        assert_eq!(answer(&got, "states"), "a1,a2,b1,in");
        assert_eq!(answer(&got, "abstract-check"), "undefined");
    }
}

/// Machines whose one guarded transition has every combination of state and
/// guard name length, so that the generated lookup takes each of the shapes
/// rustfmt gives a single guarded target.
fn width_machines_document() -> Value {
    let mut ir = document(CONSTRUCTS);
    add_nullable_subsets(&mut ir);
    add_wide_element(&mut ir);
    let template = node_mut(&mut ir, "ix://agent-ix/orders/SM-001").clone();
    let origin = template["origin"].clone();
    let prefix = "ix://agent-ix/orders/";
    for (state_index, state_length) in [2, 6, 10, 14, 18, 22, 26, 30].into_iter().enumerate() {
        for (guard_index, guard_length) in [2, 6, 10, 14, 18, 22, 26, 30].into_iter().enumerate() {
            let owner = format!("W{state_index}-{guard_index}");
            let from = format!("{prefix}{owner}/{}", "a".repeat(state_length));
            let to = format!("{prefix}{owner}/{}", "b".repeat(state_length));
            let guard = "g".repeat(guard_length);
            let mut clause = template["clauses"][0].clone();
            clause["clauseId"] = json!(guard);
            clause["identity"] = json!(format!("{prefix}{owner}/{guard}"));
            let mut one = template.clone();
            let object = one.as_object_mut().unwrap();
            object.insert("identity".into(), json!(format!("{prefix}{owner}")));
            object.insert(
                "displayName".into(),
                json!(format!(
                    "Width{}{}",
                    char::from(b'A' + state_index as u8),
                    char::from(b'A' + guard_index as u8)
                )),
            );
            object.insert("fields".into(), json!([]));
            object.insert("clauses".into(), json!([clause]));
            object.insert(
                "operations".into(),
                json!([{
                    "identity": format!("{prefix}{owner}/go"),
                    "name": "go",
                    "origin": origin,
                    "params": [],
                    "pre": [],
                    "post": []
                }]),
            );
            object.insert("relationships".into(), json!([]));
            object.insert(
                "states".into(),
                json!([
                    {"identity": from, "name": "a".repeat(state_length), "origin": origin},
                    {"identity": to, "name": "b".repeat(state_length), "origin": origin}
                ]),
            );
            object.insert(
                "transitions".into(),
                json!([{
                    "identity": format!("{prefix}{owner}/t0"),
                    "from": from,
                    "to": to,
                    "trigger": format!("{prefix}{owner}/go"),
                    "guard": guard,
                    "emits": [],
                    "origin": origin
                }]),
            );
            ir["types"].as_array_mut().unwrap().push(one);
        }
    }
    ir
}

/// The generated Rust is a rustfmt fixed point for every length of a single
/// guarded transition, and the crate, which declares an abstract machine in
/// the other document, compiles.
#[trace("TC-2002", "TC-2023", "FR-060-AC-3", "FR-156-AC-11")]
#[trace("TC-2073", "FR-060-AC-3")]
#[trace("TC-2102", "FR-060-AC-3")]
#[trace("TC-2132", "FR-060-AC-3")]
#[test]
fn the_generated_transition_lookup_is_formatted_for_every_name_length() {
    for (at, ir) in [
        width_machines_document(),
        nullable_collections_document(false),
        decimal_grid_document(),
        layout_shapes_document(),
        long_default_shapes_document(),
        long_name_shapes_document(),
        frame_state_document(),
        frame_shapes_document(),
    ]
    .iter()
    .enumerate()
    {
        let scratch = tempfile::tempdir().unwrap();
        let (crate_root, _) = generate(ir, "rust", scratch.path());
        let format = Command::new(env!("CARGO"))
            .args(["fmt", "--check"])
            .current_dir(&crate_root)
            .output()
            .expect("cargo fmt");
        assert!(
            format.status.success(),
            "document {at}: {}{}",
            String::from_utf8_lossy(&format.stdout),
            String::from_utf8_lossy(&format.stderr)
        );
    }
}

/// The advisory of a member kind sits at the first occurrence no check
/// covers, and names a callable check only when every occurrence has one.
#[trace("TC-2007", "FR-142-AC-8", "FR-156-AC-26")]
#[test]
fn the_advisory_names_a_check_only_when_every_occurrence_has_one() {
    let scratch = tempfile::tempdir().unwrap();
    let mixed = machines_document();
    let abstract_index = mixed["types"]
        .as_array()
        .unwrap()
        .iter()
        .position(|node| node["identity"] == "ix://agent-ix/orders/SM-A")
        .unwrap();
    let whole = document(CONSTRUCTS);
    for target in [
        "rust",
        "typescript",
        "python-pydantic-v2",
        "python-dataclass",
    ] {
        let (out, manifest) = generate(&mixed, target, &scratch.path().join(target));
        let entries = manifest["diagnostics"].as_array().unwrap();
        let transitions = entries
            .iter()
            .find(|entry| {
                entry["message"]
                    .as_str()
                    .unwrap()
                    .contains("carries transitions")
            })
            .unwrap();
        let message = transitions["message"].as_str().unwrap();
        assert!(
            !message.contains("refuses a violation only when called"),
            "{target}: an occurrence has no check: {message}"
        );
        assert!(
            message.contains(&format!("/ir/types/{abstract_index}/transitions/0")),
            "{target}: the advisory sits at the abstract machine: {message}"
        );
        assert_advisories_name_generated_symbols(target, &manifest, &out);

        let (out, manifest) = generate(
            &whole,
            target,
            &scratch.path().join(format!("{target}-whole")),
        );
        let called = advisories(&manifest)
            .into_iter()
            .filter(|message| message.contains("carries transitions"))
            .collect::<Vec<_>>();
        assert!(
            called[0].contains("refuses a violation only when called"),
            "{target}: every occurrence has a check: {called:?}"
        );
        assert_advisories_name_generated_symbols(target, &manifest, &out);
    }
}

/// Records whose subsetted collection is nullable, as every
/// combination of a collection and a single subsetting field does.
fn add_nullable_subsets(ir: &mut Value) {
    let template = node_mut(ir, "ix://agent-ix/orders/VO-001").clone();
    let origin = template["origin"].clone();
    for (name, field, subsetting_collection, subsetted_nullable, subsetting_nullable) in [
        ("NullTagged", "rest", true, true, true),
        ("NullOne", "rest", false, true, false),
        ("NullMany", "rest", true, true, false),
        ("NullHeld", "rest", true, false, true),
        (
            "NullLong",
            "a_rather_long_subsetting_field_name_here",
            true,
            true,
            true,
        ),
    ] {
        let owner = format!("ix://agent-ix/orders/{name}");
        let mut many = string_field(&owner, "many", &origin, true);
        many["nullable"] = json!(subsetted_nullable);
        let mut one = string_field(&owner, field, &origin, subsetting_collection);
        one["nullable"] = json!(subsetting_nullable);
        one["subsets"] = json!([format!("{owner}/many")]);
        let mut record = template.clone();
        let object = record.as_object_mut().unwrap();
        object.insert("identity".into(), json!(owner));
        object.insert("displayName".into(), json!(name));

        object.insert("fields".into(), json!([many, one]));
        for key in ["states", "transitions"] {
            object.remove(key);
        }
        for key in ["clauses", "operations", "relationships"] {
            object.insert(key.into(), json!([]));
        }
        ir["types"].as_array_mut().unwrap().push(record);
    }
}

/// A record whose optional nullable collection field has an element type name
/// too long for its declaration to fit on the line after the field name.
fn add_wide_element(ir: &mut Value) {
    let name = "AnElementTypeNameLongEnoughToPassTheWidthOfTheNextLine";
    let identity = format!("ix://agent-ix/orders/{name}");
    let mut scalar = node_mut(ir, "ix://agent-ix/orders/String").clone();
    scalar["identity"] = json!(identity);
    scalar["displayName"] = json!(name);
    scalar["extensions"] = json!([]);
    ir["types"].as_array_mut().unwrap().push(scalar);
    let long_type = "TypeNameOfSixtySixCharactersThatCannotShareALineWithALongFieldName";
    let long_identity = format!("ix://agent-ix/orders/{long_type}");
    let mut scalar = node_mut(ir, "ix://agent-ix/orders/String").clone();
    scalar["identity"] = json!(long_identity);
    scalar["displayName"] = json!(long_type);
    scalar["extensions"] = json!([]);
    ir["types"].as_array_mut().unwrap().push(scalar);
    let mut record = node_mut(ir, "ix://agent-ix/orders/VO-001").clone();
    let origin = record["origin"].clone();
    let owner = "ix://agent-ix/orders/Parcel";
    let mut lines = string_field(owner, "lines", &origin, true);
    lines["nullable"] = json!(true);
    lines["typeRef"] = json!(identity);
    let long_name = "a_field_name_of_seventy_two_characters_that_leaves_no_room_for_a_type_xx";
    let mut single = string_field(owner, long_name, &origin, false);
    single["presence"] = json!("required");
    single["nullable"] = json!(true);
    single["typeRef"] = json!(long_identity);
    let object = record.as_object_mut().unwrap();
    object.insert("identity".into(), json!(owner));
    object.insert("displayName".into(), json!("Parcel"));
    object.insert("fields".into(), json!([lines, single]));
    for key in ["states", "transitions"] {
        object.remove(key);
    }
    for key in ["clauses", "operations", "relationships"] {
        object.insert(key.into(), json!([]));
    }
    ir["types"].as_array_mut().unwrap().push(record);
}

/// A record whose collection fields are nullable: required and optional, of
/// strings and of decimals.
fn nullable_collections_document(decimals: bool) -> Value {
    let mut ir = document(CONSTRUCTS);
    if decimals {
        let mut money = node_mut(&mut ir, "ix://agent-ix/orders/String").clone();
        money["identity"] = json!("ix://agent-ix/orders/Money");
        money["displayName"] = json!("Money");
        money["scalar"] = json!("decimal");
        money["decimal"] = json!({"precision": 10, "scale": 2});
        ir["types"].as_array_mut().unwrap().push(money);
    }
    let mut record = node_mut(&mut ir, "ix://agent-ix/orders/VO-001").clone();
    let origin = record["origin"].clone();
    let owner = "ix://agent-ix/orders/Ledger";
    let field = |name: &str, type_ref: &str, required: bool| {
        let mut field = string_field(owner, name, &origin, true);
        field["nullable"] = json!(true);
        field["typeRef"] = json!(type_ref);
        if required {
            field["presence"] = json!("required");
            field["multiplicity"]["lower"] = json!(1);
            field["multiplicity"]["unique"] = json!(true);
        }
        field
    };
    let text = "ix://agent-ix/orders/String";
    let money = "ix://agent-ix/orders/Money";
    let mut fields = vec![
        field("names", text, true),
        field("maybe_names", text, false),
    ];
    if decimals {
        fields.push(field("prices", money, true));
        fields.push(field("maybe_prices", money, false));
    }
    let object = record.as_object_mut().unwrap();
    object.insert("identity".into(), json!(owner));
    object.insert("displayName".into(), json!("Ledger"));
    object.insert("fields".into(), json!(fields));
    for key in ["states", "transitions"] {
        object.remove(key);
    }
    for key in ["clauses", "operations", "relationships"] {
        object.insert(key.into(), json!([]));
    }
    ir["types"].as_array_mut().unwrap().push(record);
    ir
}

/// Records whose field names and decimal scalar names run through a grid of
/// lengths, each holding a decimal, a unique and an optional collection of
/// decimals, and a single and a collection of an alias with a length
/// constraint, so a line the emitter wraps at one width is wrapped at another.
fn decimal_grid_document() -> Value {
    let mut ir = document(CONSTRUCTS);
    let template = node_mut(&mut ir, "ix://agent-ix/orders/VO-001").clone();
    let origin = template["origin"].clone();
    let prefix = "ix://agent-ix/orders/";
    let lengths = [1, 5, 9, 13, 17, 21, 25, 29, 64, 80];
    let field_lengths = [1, 12, 24, 36, 37, 42, 48, 60, 70];
    for (scalar_index, scalar_length) in lengths.into_iter().enumerate() {
        let name = format!("M{}", "m".repeat(scalar_length));
        let mut money = node_mut(&mut ir, "ix://agent-ix/orders/String").clone();
        money["identity"] = json!(format!("{prefix}{name}"));
        money["displayName"] = json!(name);
        money["scalar"] = json!("decimal");
        money["decimal"] = json!({"precision": 10, "scale": 2});
        money["extensions"] = json!([]);
        money["constraints"] = json!([{
            "identity": format!("{prefix}constraint/{name}/min"),
            "keyword": "min",
            "operands": {"value": "0.5"},
            "appliesTo": format!("{prefix}{name}"),
            "diagnosticCode": format!("agent-ix.orders.{}_MIN", name.to_uppercase()),
            "origin": origin
        }]);
        ir["types"].as_array_mut().unwrap().push(money);
        for (field_index, field_length) in field_lengths.into_iter().enumerate() {
            let owner = format!(
                "{prefix}Grid{}{}",
                char::from(b'A' + scalar_index as u8),
                char::from(b'A' + field_index as u8)
            );
            let stem = "f".repeat(field_length);
            let field =
                |suffix: &str, type_ref: &str, lower: i64, collection: bool, unique: bool| {
                    let mut field =
                        string_field(&owner, &format!("{stem}_{suffix}"), &origin, collection);
                    field["typeRef"] = json!(type_ref);
                    field["multiplicity"]["lower"] = json!(lower);
                    field["multiplicity"]["unique"] = json!(unique);
                    if lower > 0 {
                        field["presence"] = json!("required");
                    }
                    field
                };
            let nullable = |mut field: Value| {
                field["nullable"] = json!(true);
                field
            };
            let money = format!("{prefix}{name}");
            let code = format!("{prefix}FR-001Note");
            let mut record = template.clone();
            let object = record.as_object_mut().unwrap();
            object.insert("identity".into(), json!(owner));
            object.insert(
                "displayName".into(),
                json!(format!(
                    "Grid{}{}",
                    char::from(b'A' + scalar_index as u8),
                    char::from(b'A' + field_index as u8)
                )),
            );
            object.insert(
                "fields".into(),
                json!([
                    field("one", &money, 1, false, false),
                    field("many", &money, 1, true, true),
                    field("opt", &money, 0, true, false),
                    field("code", &code, 1, false, false),
                    field("codes", &code, 1, true, false),
                    nullable(field("nullcodes", &code, 0, true, false)),
                    nullable(field("reqnullcodes", &code, 1, true, false)),
                ]),
            );
            for key in ["states", "transitions"] {
                object.remove(key);
            }
            for key in ["clauses", "operations", "relationships"] {
                object.insert(key.into(), json!([]));
            }
            ir["types"].as_array_mut().unwrap().push(record);
        }
    }
    ir
}

/// Records and scalars that take the layouts rustfmt gives the generated
/// shapes the other grids do not reach: crate re-exports whose names share a
/// prefix or differ by a number, defaults built through a constructor over
/// type names of every length, a deserializing constructor over many field
/// names of every width up to the packing limit, and a scalar of a wide
/// integer.
fn layout_shapes_document() -> Value {
    let mut ir = document(CONSTRUCTS);
    let template = node_mut(&mut ir, "ix://agent-ix/orders/VO-001").clone();
    let origin = template["origin"].clone();
    let prefix = "ix://agent-ix/orders/";
    let scalar = |ir: &Value, name: &str, kind: &str| {
        let mut node = ir["types"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["identity"] == "ix://agent-ix/orders/String")
            .unwrap()
            .clone();
        node["identity"] = json!(format!("{prefix}{name}"));
        node["displayName"] = json!(name);
        node["scalar"] = json!(kind);
        node["extensions"] = json!([]);
        node
    };
    let record = |name: &str, fields: Vec<Value>| {
        let mut record = template.clone();
        let object = record.as_object_mut().unwrap();
        object.insert("identity".into(), json!(format!("{prefix}{name}")));
        object.insert("displayName".into(), json!(name));
        object.insert("fields".into(), json!(fields));
        for key in ["states", "transitions"] {
            object.remove(key);
        }
        for key in ["clauses", "operations", "relationships"] {
            object.insert(key.into(), json!([]));
        }
        record
    };
    let field = |owner: &str, name: &str, type_ref: &str, collection: bool| {
        let mut field = string_field(&format!("{prefix}{owner}"), name, &origin, collection);
        field["typeRef"] = json!(format!("{prefix}{type_ref}"));
        field
    };
    let defaulted = |mut field: Value, value: Value| {
        field["defaultKind"] = json!("semantic");
        field["defaultValue"] = value;
        field
    };
    let mut wide = scalar(&ir, "Wide", "integer");
    wide["constraints"] = json!([{
        "identity": format!("{prefix}constraint/Wide/max"),
        "keyword": "max",
        "operands": {"value": "18446744073709551615"},
        "appliesTo": format!("{prefix}Wide"),
        "diagnosticCode": "agent-ix.orders.WIDE_MAX",
        "origin": origin
    }]);
    let mut types = vec![wide];
    for name in ["code", "code2", "g1", "g2", "g10", "g11", "g19", "g20"] {
        let mut shown = name.to_owned();
        shown[..1].make_ascii_uppercase();
        types.push(record(&shown, Vec::new()));
    }
    for (at, length) in [8, 20, 40, 46, 47, 48, 50, 55, 56, 57, 60, 65, 69, 70]
        .into_iter()
        .enumerate()
    {
        let name = format!("T{}", "t".repeat(length));
        types.push(scalar(&ir, &name, "string"));
        let owner = format!("Default{at}");
        let members = [
            (false, false, false),
            (false, true, false),
            (true, false, false),
            (true, true, false),
            (false, false, true),
            (true, false, true),
            (false, true, true),
            (true, true, true),
        ];
        // A function signature that passes 100 columns takes a layout of its own,
        // so the longer names carry only the members whose signature fits.
        let kept = match length {
            0..=30 => 8,
            31..=63 => 2,
            _ => 1,
        };
        let fields = members
            .into_iter()
            .enumerate()
            .take(kept)
            .map(|(index, (nullable, optional, collection))| {
                let value = if collection {
                    json!(["a", "b"])
                } else {
                    json!("x")
                };
                let mut one = defaulted(
                    field(&owner, &format!("m{index}"), &name, collection),
                    value,
                );
                one["nullable"] = json!(nullable);
                if !optional {
                    one["presence"] = json!("required");
                }
                one
            })
            .collect();
        types.push(record(&owner, fields));
    }
    let wide_fields = vec![
        defaulted(field("DefaultWide", "one", "Wide", false), json!("7")),
        defaulted(
            field("DefaultWide", "many", "Wide", true),
            json!(["7", "8"]),
        ),
    ];
    types.push(record("DefaultWide", wide_fields));
    for width in 1..=8usize {
        let names: Vec<String> = (0..26usize)
            .map(|at| {
                let mut name = String::new();
                let mut rest = at;
                for _ in 0..width {
                    name.push(char::from(b'a' + (rest % 26) as u8));
                    rest /= 26;
                }
                name
            })
            .collect();
        for count in [3, 7, 12, 26] {
            let owner = format!("Short{width}x{count}");
            let fields = names[..count]
                .iter()
                .map(|name| {
                    let mut one = field(&owner, name, "String", false);
                    one["presence"] = json!("required");
                    one
                })
                .collect();
            types.push(record(&owner, fields));
        }
    }
    // A wide integer scalar and a collection of an alias, each named through
    // the lengths at which rustfmt changes how it wraps the header, the loop and
    // the serialization impl.
    for length in [60, 70, 72, 73, 74, 80, 90] {
        let name = format!("W{}", "w".repeat(length));
        let mut node = types[0].clone();
        node["identity"] = json!(format!("{prefix}{name}"));
        node["displayName"] = json!(name);
        node["constraints"][0]["appliesTo"] = json!(format!("{prefix}{name}"));
        node["constraints"][0]["identity"] = json!(format!("{prefix}constraint/{name}/max"));
        types.push(node);
    }
    for stem in [60, 64, 68, 70, 71, 72, 73, 74, 75, 76, 77, 78] {
        let owner = format!("Loop{stem}");
        let name = |suffix: &str| format!("{}_{suffix}", "l".repeat(stem));
        let many = field(&owner, &name("codes"), "FR-001Note", true);
        let mut required = many.clone();
        required["presence"] = json!("required");
        required["multiplicity"]["lower"] = json!(1);
        let mut optional = field(&owner, &name("more"), "FR-001Note", true);
        optional["presence"] = json!("optional");
        types.push(record(&owner, vec![required, optional]));
    }
    // Argument lists that pack into lines around the 100-column limit.
    for total in 8..=11usize {
        for fours in 0..=total {
            for order in [false, true] {
                let owner = format!("Pack{total}x{fours}{}", if order { "r" } else { "f" });
                let mut idents: Vec<String> = (0..fours)
                    .map(|at| format!("f{at:03}"))
                    .chain((0..total - fours).map(|at| format!("g{at:04}")))
                    .collect();
                if order {
                    idents.reverse();
                }
                let fields = idents
                    .iter()
                    .map(|ident| {
                        let mut one = field(&owner, ident, "String", false);
                        one["presence"] = json!("required");
                        one
                    })
                    .collect();
                types.push(record(&owner, fields));
            }
        }
    }
    ir["types"].as_array_mut().unwrap().extend(types);
    ir
}

/// Records whose defaults and guards pass 100 columns: a default function over
/// a type name of every length and each form of member, a guarded member named
/// at every length that breaks rustfmt's `if let` header, a collection default
/// of ten or more items in the identity metadata, and serde attributes that
/// name long default functions.
fn long_default_shapes_document() -> Value {
    let mut ir = document(CONSTRUCTS);
    let template = node_mut(&mut ir, "ix://agent-ix/orders/VO-001").clone();
    let origin = template["origin"].clone();
    let prefix = "ix://agent-ix/orders/";
    let string = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["identity"] == "ix://agent-ix/orders/String")
        .unwrap()
        .clone();
    let scalar = |name: &str, bound: bool| {
        let mut node = string.clone();
        node["identity"] = json!(format!("{prefix}{name}"));
        node["displayName"] = json!(name);
        node["extensions"] = json!([]);
        node["constraints"] = if bound {
            json!([{
                "identity": format!("{prefix}constraint/{name}/maxLength"),
                "keyword": "maxLength",
                "operands": {"value": 9},
                "appliesTo": format!("{prefix}{name}"),
                "diagnosticCode": "agent-ix.orders.LONG_MAX",
                "origin": origin
            }])
        } else {
            json!([])
        };
        node
    };
    let record = |name: &str, fields: Vec<Value>| {
        let mut record = template.clone();
        let object = record.as_object_mut().unwrap();
        object.insert("identity".into(), json!(format!("{prefix}{name}")));
        object.insert("displayName".into(), json!(name));
        object.insert("fields".into(), json!(fields));
        for key in ["states", "transitions"] {
            object.remove(key);
        }
        for key in ["clauses", "operations", "relationships"] {
            object.insert(key.into(), json!([]));
        }
        record
    };
    let member = |owner: &str,
                  name: &str,
                  type_ref: &str,
                  (nullable, optional, collection): (bool, bool, bool)| {
        let mut field = string_field(&format!("{prefix}{owner}"), name, &origin, collection);
        field["typeRef"] = json!(format!("{prefix}{type_ref}"));
        field["nullable"] = json!(nullable);
        field["presence"] = json!(if optional { "optional" } else { "required" });
        field
    };
    let forms = [
        (false, false, false),
        (false, true, false),
        (true, false, false),
        (true, true, false),
        (false, false, true),
        (true, false, true),
        (false, true, true),
        (true, true, true),
    ];
    let mut types = Vec::new();
    for length in [20, 30, 36, 40, 46, 50, 56, 60, 66, 70, 76] {
        let name = format!("D{}", "d".repeat(length));
        types.push(scalar(&name, false));
        let owner = format!("Signed{length}");
        let fields = forms
            .iter()
            .enumerate()
            .map(|(at, form)| {
                let mut one = member(&owner, &format!("m{at}"), &name, *form);
                one["defaultKind"] = json!("semantic");
                one["defaultValue"] = if form.2 {
                    json!(["a", "b"])
                } else {
                    json!("x")
                };
                one
            })
            .collect();
        types.push(record(&owner, fields));
    }
    types.push(scalar("Guarded", true));
    for length in [
        30, 36, 38, 40, 42, 44, 50, 60, 70, 72, 74, 75, 76, 78, 80, 90,
    ] {
        let owner = format!("Guard{length}");
        let fields = forms
            .iter()
            .enumerate()
            .map(|(at, form)| {
                member(
                    &owner,
                    &format!("{}{at}", "g".repeat(length)),
                    "Guarded",
                    *form,
                )
            })
            .collect();
        types.push(record(&owner, fields));
    }
    for length in [30, 40, 50, 60, 70, 80] {
        let long = format!("D{}", "e".repeat(length));
        types.push(scalar(&long, false));
        let owner = format!("Attribute{length}");
        let mut one = member(&owner, &format!("{}x", "a".repeat(length)), &long, forms[1]);
        one["defaultKind"] = json!("semantic");
        one["defaultValue"] = json!("x");
        types.push(record(&owner, vec![one]));
    }
    for items in [9, 10, 11, 14] {
        let owner = format!("Listed{items}");
        let mut many = member(&owner, "items", "String", forms[6]);
        many["defaultKind"] = json!("semantic");
        many["defaultValue"] = json!((0..items).map(|at| format!("item{at}")).collect::<Vec<_>>());
        types.push(record(&owner, vec![many]));
    }
    // A short alias over a constrained scalar, whose constructor call and its
    // `expect` can share one line.
    for length in 1..12 {
        let alias = format!("K{}", "k".repeat(length - 1));
        types.push(json!({
            "identity": format!("{prefix}{alias}"),
            "displayName": alias,
            "kind": "alias",
            "roles": [],
            "origin": origin,
            "constraints": [],
            "extensions": [],
            "unknownPolicy": "reject",
            "target": format!("{prefix}Guarded")
        }));
        let owner = format!("L{length}");
        let mut one = member(&owner, "k", &alias, forms[0]);
        one["defaultKind"] = json!("semantic");
        one["defaultValue"] = json!("x");
        types.push(record(&owner, vec![one]));
    }
    let filled = format!("{prefix}Filled");
    types.push(json!({
        "identity": filled,
        "displayName": "Filled",
        "kind": "sequence",
        "roles": [],
        "origin": origin,
        "constraints": [{
            "identity": format!("{prefix}constraint/Filled/nonEmpty"),
            "keyword": "nonEmpty",
            "operands": {},
            "appliesTo": filled,
            "diagnosticCode": "agent-ix.orders.FILLED",
            "origin": origin
        }],
        "extensions": [],
        "unknownPolicy": "reject",
        "items": format!("{prefix}String")
    }));
    for length in 1..80 {
        // A record named `length` characters long holding a nonEmpty named
        // sequence, alone and beside a defaulted member.
        let named = |letter: char| format!("{letter}{}", "n".repeat(length - 1));
        let alone = named('A');
        let alone_member = member(&alone, "m", "Filled", forms[1]);
        types.push(record(&alone, vec![alone_member]));
        let beside = named('B');
        let beside_member = member(&beside, "m", "Filled", forms[1]);
        let mut defaulted = member(&beside, "d", "String", forms[1]);
        defaulted["defaultKind"] = json!("semantic");
        defaulted["defaultValue"] = json!("x");
        let mut required = member(&beside, "e", "String", forms[0]);
        required["defaultKind"] = json!("semantic");
        required["defaultValue"] = json!("x");
        types.push(record(&beside, vec![beside_member, defaulted, required]));
        // A member named `length` characters long in a short record.
        let owner = format!("C{length}");
        let mut fields: Vec<Value> = forms
            .iter()
            .enumerate()
            .map(|(at, form)| {
                member(
                    &owner,
                    &format!("{}{at}", "c".repeat(length)),
                    "Filled",
                    *form,
                )
            })
            .collect();
        let mut defaulted = member(&owner, &"d".repeat(length), "String", forms[1]);
        defaulted["defaultKind"] = json!("semantic");
        defaulted["defaultValue"] = json!("x");
        fields.push(defaulted);
        types.push(record(&owner, fields));
    }
    // An alias over a constrained scalar, whose target names are long, holding
    // defaults; members of a constrained alias whose names are long; and a
    // member of a bounded timestamp alias.
    let alias = |name: &str, target: &str, keyword: &str, operands: Value| {
        json!({
            "identity": format!("{prefix}{name}"),
            "displayName": name,
            "kind": "alias",
            "roles": [],
            "origin": origin,
            "constraints": [{
                "identity": format!("{prefix}constraint/{name}/{keyword}"),
                "keyword": keyword,
                "operands": operands,
                "appliesTo": format!("{prefix}{name}"),
                "diagnosticCode": "agent-ix.orders.LONG_ALIAS",
                "origin": origin
            }],
            "extensions": [],
            "unknownPolicy": "reject",
            "target": target
        })
    };
    types.push(alias(
        "Capped",
        &format!("{prefix}String"),
        "maxLength",
        json!({"value": 3}),
    ));
    types.push(alias(
        "Moment",
        "ix://filament/native/Timestamp",
        "min",
        json!({"value": "2020-01-01T00:00:00Z"}),
    ));
    for length in 1..=90 {
        let target = format!("S{}", "s".repeat(length));
        types.push(scalar(&target, false));
        let bounded = format!("A{}", "a".repeat(length));
        types.push(alias(
            &bounded,
            &format!("{prefix}{target}"),
            "maxLength",
            json!({"value": 9}),
        ));
        let owner = format!("W{}", "w".repeat(length));
        let mut fields: Vec<Value> = forms
            .iter()
            .enumerate()
            .map(|(at, form)| {
                let mut one = member(&owner, &format!("d{at}"), &bounded, *form);
                one["defaultKind"] = json!("semantic");
                one["defaultValue"] = if form.2 {
                    json!(["a", "b"])
                } else {
                    json!("x")
                };
                one
            })
            .collect();
        let kinds: &[(&str, &str)] = if length <= 25 {
            &[("h", "Capped"), ("t", "Moment")]
        } else {
            &[("h", "Capped")]
        };
        for (letter, type_ref) in kinds {
            fields.extend(forms.iter().enumerate().map(|(at, form)| {
                member(
                    &owner,
                    &format!("{}{at}", letter.repeat(length)),
                    type_ref,
                    *form,
                )
            }));
        }
        types.push(record(&owner, fields));
    }
    ir["types"].as_array_mut().unwrap().extend(types);
    ir
}

/// Types and members named up to 120 characters: a record, a scalar, a
/// constrained alias, a named sequence and a named map, each at every name
/// length, whose `impl Name {` header and accessors rustfmt lays out by the
/// width of the name, and a member of a date-time minimum and of a date
/// minimum, in each form of member, whose parsing call line grows with the
/// member name.
fn long_name_shapes_document() -> Value {
    let mut ir = document(CONSTRUCTS);
    let template = node_mut(&mut ir, "ix://agent-ix/orders/VO-001").clone();
    let origin = template["origin"].clone();
    let prefix = "ix://agent-ix/orders/";
    let string = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["identity"] == "ix://agent-ix/orders/String")
        .unwrap()
        .clone();
    let enumeration = node_mut(&mut ir, "ix://agent-ix/orders/EN-001").clone();
    let record = |name: &str, fields: Vec<Value>| {
        let mut record = template.clone();
        let object = record.as_object_mut().unwrap();
        object.insert("identity".into(), json!(format!("{prefix}{name}")));
        object.insert("displayName".into(), json!(name));
        object.insert("fields".into(), json!(fields));
        for key in ["states", "transitions"] {
            object.remove(key);
        }
        for key in ["clauses", "operations", "relationships"] {
            object.insert(key.into(), json!([]));
        }
        record
    };
    let member = |owner: &str,
                  name: &str,
                  type_ref: &str,
                  (nullable, optional, collection): (bool, bool, bool)| {
        let mut field = string_field(&format!("{prefix}{owner}"), name, &origin, collection);
        field["typeRef"] = json!(type_ref);
        field["nullable"] = json!(nullable);
        field["presence"] = json!(if optional { "optional" } else { "required" });
        field
    };
    let constrained = |name: &str, kind: &str, target: Value, keyword: &str, operands: Value| {
        let mut node = json!({
            "identity": format!("{prefix}{name}"),
            "displayName": name,
            "kind": kind,
            "roles": [],
            "origin": origin,
            "constraints": [{
                "identity": format!("{prefix}constraint/{name}/{keyword}"),
                "keyword": keyword,
                "operands": operands,
                "appliesTo": format!("{prefix}{name}"),
                "diagnosticCode": "agent-ix.orders.LONG_NAME",
                "origin": origin
            }],
            "extensions": [],
            "unknownPolicy": "reject"
        });
        for (key, value) in target.as_object().unwrap() {
            node[key] = value.clone();
        }
        node
    };
    let forms = [
        (false, false, false),
        (false, true, false),
        (true, false, false),
        (true, true, false),
        (false, false, true),
        (true, false, true),
        (false, true, true),
        (true, true, true),
    ];
    let mut types = Vec::new();
    let mut scalar = string.clone();
    scalar["extensions"] = json!([]);
    scalar["constraints"] = json!([]);
    for (name, kind) in [("Stamp", "datetime"), ("Calendar", "date")] {
        let mut node = scalar.clone();
        node["identity"] = json!(format!("{prefix}{name}"));
        node["displayName"] = json!(name);
        node["scalar"] = json!(kind);
        types.push(node);
    }
    types.push(constrained(
        "Moment",
        "alias",
        json!({"target": format!("{prefix}Stamp")}),
        "min",
        json!({"value": "2020-01-01T00:00:00Z"}),
    ));
    types.push(constrained(
        "Anniversary",
        "alias",
        json!({"target": format!("{prefix}Calendar")}),
        "min",
        json!({"value": "2020-01-01"}),
    ));
    for length in 1..=120 {
        let word = |letter: char| format!("{letter}{}", "x".repeat(length - 1));
        let plain = word('R');
        let mut listed = enumeration.clone();
        let named = word('E');
        listed["identity"] = json!(format!("{prefix}{named}"));
        listed["displayName"] = json!(named);
        for (at, variant) in listed["variants"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            variant["identity"] = json!(format!("{prefix}variant/{named}-{at}"));
        }
        types.push(listed);
        types.push(record(
            &plain,
            vec![member(&plain, "m", &format!("{prefix}String"), forms[1])],
        ));
        let mut node = scalar.clone();
        let named = word('S');
        node["identity"] = json!(format!("{prefix}{named}"));
        node["displayName"] = json!(named);
        types.push(node);
        types.push(constrained(
            &word('A'),
            "alias",
            json!({"target": format!("{prefix}{named}")}),
            "maxLength",
            json!({"value": 9}),
        ));
        types.push(constrained(
            &word('Q'),
            "sequence",
            json!({"items": format!("{prefix}String")}),
            "nonEmpty",
            json!({}),
        ));
        types.push(constrained(
            &word('M'),
            "map",
            json!({
                "keys": format!("{prefix}String"),
                "values": format!("{prefix}String"),
                "bound": {"lower": 0}
            }),
            "nonEmpty",
            json!({}),
        ));
        for (letter, type_ref) in [('t', "Moment"), ('d', "Anniversary")] {
            let owner = word(if letter == 't' { 'T' } else { 'D' });
            let fields = forms
                .iter()
                .enumerate()
                .map(|(at, form)| {
                    member(
                        &owner,
                        &format!("{}{at}", letter.to_string().repeat(length)),
                        &format!("{prefix}{type_ref}"),
                        *form,
                    )
                })
                .collect();
            types.push(record(&owner, fields));
        }
    }
    ir["types"].as_array_mut().unwrap().extend(types);
    ir
}

const RUST_NULLABLE_COLLECTIONS: &str = r#"//! Reads a record whose collection fields are nullable.

use agent_ix_orders::types::ledger::Ledger;
use serde_json::{json, Value};

fn read(document: Value) -> Result<Ledger, String> {
    serde_json::from_value(document).map_err(|error| error.to_string())
}

fn show(result: &Result<Ledger, String>) -> String {
    match result {
        Ok(_) => "ok".to_owned(),
        Err(error) => error.lines().next().unwrap_or_default().to_owned(),
    }
}

fn main() {
    let base = json!({"names": ["a"], "prices": ["1.5"]});
    let with = |key: &str, value: Value| {
        let mut document = base.clone();
        document[key] = value;
        document
    };
    println!("null-required {}", show(&read(with("names", Value::Null))));
    println!("null-required-decimals {}", show(&read(with("prices", Value::Null))));
    println!("value {}", show(&read(base.clone())));
    println!("null-element {}", show(&read(with("names", json!(["a", null])))));
    println!("null-decimal-element {}", show(&read(with("prices", json!(["1.5", null])))));
    println!("absent-required {}", show(&read(json!({"prices": null}))));
    println!("empty-below-lower {}", show(&read(with("names", json!([])))));
    println!("duplicate {}", show(&read(with("names", json!(["a", "a"])))));
    println!("null-optional {:?}", read(with("maybe_names", Value::Null)).unwrap().maybe_names);
    println!("absent-optional {:?}", read(base.clone()).unwrap().maybe_names);
    println!("value-optional {:?}", read(with("maybe_names", json!(["x"]))).unwrap().maybe_names);
    println!("null-optional-decimals {:?}", read(with("maybe_prices", Value::Null)).unwrap().maybe_prices);
    println!("absent-optional-decimals {:?}", read(base.clone()).unwrap().maybe_prices);
    println!("null-element-optional {}", show(&read(with("maybe_names", json!(["x", null])))));
    println!("null-element-optional-decimals {}", show(&read(with("maybe_prices", json!([null])))));
    for (name, document) in [
        ("round-null", with("names", Value::Null)),
        ("round-optional-null", with("maybe_names", Value::Null)),
        ("round-optional-null-decimals", with("maybe_prices", Value::Null)),
        ("round-optional-absent", base.clone()),
        ("round-decimals", with("maybe_prices", json!(["2.5"]))),
    ] {
        let written = serde_json::to_value(read(document.clone()).unwrap()).unwrap();
        println!("{name} {written}");
    }
}
"#;

/// A nullable collection field admits `null` for the collection and refuses
/// `null` as an element, and where it is optional an absent member, a written
/// `null` and a value are three states that are written back as they came.
#[trace("TC-2050", "FR-054-AC-24", "FR-054-AC-3")]
#[test]
fn the_generated_rust_admits_a_null_collection_and_refuses_a_null_element() {
    let scratch = tempfile::tempdir().unwrap();
    let got = run_rust(
        &nullable_collections_document(true),
        RUST_NULLABLE_COLLECTIONS,
        scratch.path(),
    );
    for name in ["null-required", "null-required-decimals", "value"] {
        accepted(&got, name);
    }
    for name in [
        "null-element",
        "null-decimal-element",
        "absent-required",
        "empty-below-lower",
        "duplicate",
        "null-element-optional",
        "null-element-optional-decimals",
    ] {
        assert_ne!(answer(&got, name), "ok", "{name}: {got:#?}");
    }
    assert_eq!(answer(&got, "null-optional"), "Some(Null)");
    assert_eq!(answer(&got, "absent-optional"), "None");
    assert!(answer(&got, "value-optional").starts_with("Some(Value("));
    assert_eq!(answer(&got, "null-optional-decimals"), "Some(Null)");
    assert_eq!(answer(&got, "absent-optional-decimals"), "None");
    assert_eq!(
        answer(&got, "round-null"),
        r#"{"names":null,"prices":["1.50"]}"#
    );
    assert_eq!(
        answer(&got, "round-optional-null"),
        r#"{"maybe_names":null,"names":["a"],"prices":["1.50"]}"#
    );
    assert_eq!(
        answer(&got, "round-optional-null-decimals"),
        r#"{"maybe_prices":null,"names":["a"],"prices":["1.50"]}"#
    );
    assert_eq!(
        answer(&got, "round-optional-absent"),
        r#"{"names":["a"],"prices":["1.50"]}"#
    );
    assert_eq!(
        answer(&got, "round-decimals"),
        r#"{"maybe_prices":["2.50"],"names":["a"],"prices":["1.50"]}"#
    );
}

/// Pairs of values of a machine whose fields hold collections of decimals and
/// of strings, with the frame check refusing every pair that differs in a
/// field the frame of `advance` does not grant.
const FRAME_CASES: &str = r#"[
{"name": "default-absent-vs-same-value", "refused": false,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "with_default": "x"}},
{"name": "default-absent-vs-other-value", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "with_default": "y"}},
{"name": "null-default-absent-vs-null", "refused": false,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "with_null_stamp": null}},
{"name": "null-default-null-vs-absent", "refused": false,
 "before": {"current": "draft", "req_prices": [], "with_null_stamp": null},
 "after": {"current": "draft", "req_prices": []}},
{"name": "null-default-absent-vs-value", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "with_null_stamp": "2020-01-01T00:00:00Z"}},
{"name": "null-vs-empty", "refused": true,
 "before": {"current": "draft", "req_prices": [], "opt_prices": null},
 "after": {"current": "draft", "req_prices": [], "opt_prices": []}},
{"name": "absent-vs-null", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "opt_prices": null}},
{"name": "absent-vs-empty", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "opt_prices": []}},
{"name": "required-null-vs-empty", "refused": true,
 "before": {"current": "draft", "req_prices": null},
 "after": {"current": "draft", "req_prices": []}},
{"name": "plain-absent-vs-empty", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "plain_prices": []}},
{"name": "names-null-vs-empty", "refused": true,
 "before": {"current": "draft", "req_prices": [], "opt_names": null},
 "after": {"current": "draft", "req_prices": [], "opt_names": []}},
{"name": "single-name-absent-vs-null", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "one_name": null}},
{"name": "single-name-absent-vs-value", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "one_name": "a"}},
{"name": "single-name-null-vs-value", "refused": true,
 "before": {"current": "draft", "req_prices": [], "one_name": null},
 "after": {"current": "draft", "req_prices": [], "one_name": "a"}},
{"name": "single-name-other-value", "refused": true,
 "before": {"current": "draft", "req_prices": [], "one_name": "a"},
 "after": {"current": "draft", "req_prices": [], "one_name": "b"}},
{"name": "single-name-same-value", "refused": false,
 "before": {"current": "draft", "req_prices": [], "one_name": "a"},
 "after": {"current": "placed", "req_prices": [], "one_name": "a"}},
{"name": "single-price-absent-vs-null", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "one_price": null}},
{"name": "single-price-absent-vs-value", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "one_price": "1.5"}},
{"name": "single-price-null-vs-value", "refused": true,
 "before": {"current": "draft", "req_prices": [], "one_price": null},
 "after": {"current": "draft", "req_prices": [], "one_price": "1.5"}},
{"name": "single-price-rescaled", "refused": false,
 "before": {"current": "draft", "req_prices": [], "one_price": "1.5"},
 "after": {"current": "placed", "req_prices": [], "one_price": "1.50"}},
{"name": "single-price-other-value", "refused": true,
 "before": {"current": "draft", "req_prices": [], "one_price": "1.5"},
 "after": {"current": "draft", "req_prices": [], "one_price": "1.6"}},
{"name": "names-absent-vs-null", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "opt_names": null}},
{"name": "names-absent-vs-empty", "refused": true,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "draft", "req_prices": [], "opt_names": []}},
{"name": "names-empty-vs-value", "refused": true,
 "before": {"current": "draft", "req_prices": [], "opt_names": []},
 "after": {"current": "draft", "req_prices": [], "opt_names": ["a"]}},
{"name": "names-same-values", "refused": false,
 "before": {"current": "draft", "req_prices": [], "opt_names": ["a", "b"]},
 "after": {"current": "placed", "req_prices": [], "opt_names": ["a", "b"]}},
{"name": "same-null", "refused": false,
 "before": {"current": "draft", "req_prices": [], "opt_prices": null},
 "after": {"current": "placed", "req_prices": [], "opt_prices": null}},
{"name": "required-rescaled", "refused": false,
 "before": {"current": "draft", "req_prices": ["1", "2.5"]},
 "after": {"current": "placed", "req_prices": ["1.0", "2.50"]}},
{"name": "optional-rescaled", "refused": false,
 "before": {"current": "draft", "req_prices": [], "opt_prices": ["1"]},
 "after": {"current": "placed", "req_prices": [], "opt_prices": ["1.00"]}},
{"name": "different-value", "refused": true,
 "before": {"current": "draft", "req_prices": ["1.5"]},
 "after": {"current": "draft", "req_prices": ["1.51"]}},
{"name": "same-absent", "refused": false,
 "before": {"current": "draft", "req_prices": []},
 "after": {"current": "placed", "req_prices": []}},
{"name": "same-values", "refused": false,
 "before": {"current": "draft", "req_prices": ["1.5"], "opt_prices": ["2"]},
 "after": {"current": "placed", "req_prices": ["1.5"], "opt_prices": ["2"]}}
]"#;

/// The constructs fixture whose state machine holds a required and an
/// optional nullable collection of decimals, an optional collection of
/// decimals and an optional nullable collection of strings, none of which the
/// frame of its operation grants.
fn frame_state_document() -> Value {
    let mut ir = document(CONSTRUCTS);
    let mut money = node_mut(&mut ir, "ix://agent-ix/orders/String").clone();
    money["identity"] = json!("ix://agent-ix/orders/Money");
    money["displayName"] = json!("Money");
    money["scalar"] = json!("decimal");
    money["decimal"] = json!({"precision": 10, "scale": 2});
    money["extensions"] = json!([]);
    ir["types"].as_array_mut().unwrap().push(money);
    let owner = "ix://agent-ix/orders/SM-001";
    let machine = node_mut(&mut ir, owner);
    let origin = machine["origin"].clone();
    let fields = machine["fields"].as_array_mut().unwrap();
    for (name, type_ref, required, nullable, collection) in [
        ("req_prices", "Money", true, true, true),
        ("opt_prices", "Money", false, true, true),
        ("plain_prices", "Money", false, false, true),
        ("opt_names", "String", false, true, true),
        ("one_name", "String", false, true, false),
        ("one_price", "Money", false, true, false),
    ] {
        let mut field = string_field(owner, name, &origin, collection);
        field["typeRef"] = json!(format!("ix://agent-ix/orders/{type_ref}"));
        field["nullable"] = json!(nullable);
        if required {
            field["presence"] = json!("required");
        }
        fields.push(field);
    }
    let mut defaulted = string_field(owner, "with_default", &origin, false);
    defaulted["defaultKind"] = json!("semantic");
    defaulted["defaultValue"] = json!("x");
    fields.push(defaulted);
    let mut stamped = string_field(owner, "with_null_stamp", &origin, false);
    stamped["typeRef"] = json!("ix://filament/native/Timestamp");
    stamped["nullable"] = json!(true);
    stamped["defaultKind"] = json!("semantic");
    stamped["defaultValue"] = Value::Null;
    fields.push(stamped);
    ir
}

/// The frame document with decimal fields of every presence and nullability,
/// single and collection, whose names run through a range of lengths, so the
/// comparison the frame check emits wraps at several widths.
fn frame_shapes_document() -> Value {
    let mut ir = frame_state_document();
    let owner = "ix://agent-ix/orders/SM-001";
    let machine = node_mut(&mut ir, owner);
    let origin = machine["origin"].clone();
    let fields = machine["fields"].as_array_mut().unwrap();
    for length in [1, 4, 8, 12, 16, 20, 24, 28, 32] {
        let stem = "p".repeat(length);
        for (suffix, collection, required, nullable) in [
            ("many", true, true, false),
            ("one", false, true, false),
            ("maybe", false, false, true),
            ("plain", false, false, false),
            ("nullmany", true, false, true),
            ("reqnull", true, true, true),
        ] {
            let mut field = string_field(owner, &format!("{stem}_{suffix}"), &origin, collection);
            field["typeRef"] = json!("ix://agent-ix/orders/Money");
            field["nullable"] = json!(nullable);
            if required {
                field["presence"] = json!("required");
            }
            fields.push(field);
        }
    }
    ir
}

const RUST_FRAME_STATES: &str = r##"//! Calls the generated frame check over each pair of states.

use agent_ix_orders::types::order_lifecycle::OrderLifecycle as L;
use serde_json::Value;

fn read(document: &Value) -> L {
    serde_json::from_value(document.clone()).expect("a lifecycle")
}

fn main() {
    let cases: Vec<Value> = serde_json::from_str(r#"__CASES__"#).unwrap();
    for case in &cases {
        let result = match L::check_advance_frame(&read(&case["before"]), &read(&case["after"])) {
            Ok(()) => "ok".to_owned(),
            Err(error) => error.to_string(),
        };
        println!("{} {result}", case["name"].as_str().unwrap());
    }
}
"##;

fn assert_frame_states(lines: &[String]) {
    let cases: Vec<Value> = serde_json::from_str(FRAME_CASES).unwrap();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        if case["refused"] == json!(true) {
            refused(lines, name, FRAME);
        } else {
            accepted(lines, name);
        }
    }
}

/// The frame check of every target that decides it tells an absent member, a
/// written `null` and a value, an empty collection included, apart, and
/// reads decimals that are equal by value as the same.
#[trace("TC-2053", "FR-156-AC-18")]
#[trace("TC-2101", "FR-156-AC-37")]
#[trace(
    "TC-2072",
    "FR-156-AC-32",
    "FR-156-AC-33",
    "FR-156-AC-34",
    "FR-156-AC-35",
    "FR-156-AC-37",
    "TC-2136"
)]
#[test]
fn the_generated_rust_frame_check_tells_absent_null_and_empty_apart() {
    let scratch = tempfile::tempdir().unwrap();
    assert_frame_states(&run_rust(
        &frame_state_document(),
        &RUST_FRAME_STATES.replace("__CASES__", FRAME_CASES),
        scratch.path(),
    ));
}

#[trace("TC-2053", "FR-156-AC-18")]
#[trace("TC-2101", "FR-156-AC-37")]
#[trace(
    "TC-2072",
    "FR-156-AC-32",
    "FR-156-AC-33",
    "FR-156-AC-34",
    "FR-156-AC-35",
    "FR-156-AC-37",
    "TC-2136"
)]
#[test]
fn the_generated_typescript_frame_check_tells_absent_null_and_empty_apart() {
    let scratch = tempfile::tempdir().unwrap();
    assert_frame_states(&run_typescript(
        &frame_state_document(),
        "states",
        scratch.path(),
    ));
}

#[trace("TC-2053", "FR-156-AC-18")]
#[trace("TC-2101", "FR-156-AC-37")]
#[trace(
    "TC-2072",
    "FR-156-AC-32",
    "FR-156-AC-33",
    "FR-156-AC-34",
    "FR-156-AC-35",
    "FR-156-AC-38",
    "FR-156-AC-37",
    "TC-2136"
)]
#[test]
fn the_generated_python_frame_check_tells_absent_null_and_empty_apart() {
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let got = run_python(&frame_state_document(), target, "states", scratch.path());
        assert_frame_states(&got);
    }
}

/// A copy of an instance, whether made by `model_copy` or `dataclasses.replace`,
/// is the same value as the original, whether the original's member was absent
/// or written `null`.
#[trace("TC-2072", "FR-156-AC-36", "FR-156-AC-38")]
#[test]
fn a_copy_of_a_python_instance_passes_the_frame_check_of_its_original() {
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let got = run_python(&frame_state_document(), target, "copies", scratch.path());
        for name in ["copy-absent", "copy-null"] {
            accepted(&got, name);
            accepted(&got, &format!("{name}-reversed"));
        }
    }
}

/// A written `null` for an optional member that is not nullable is refused
/// when validated from a mapping, and by the constructor of the model class;
/// the dataclass constructor reads a keyword `None` as the member being absent.
#[trace("TC-2070", "FR-066-AC-38", "FR-066-AC-39")]
#[test]
fn the_python_profiles_refuse_a_written_null_where_the_wire_is_read() {
    let scratch = tempfile::tempdir().unwrap();
    let got = run_python(
        &frame_state_document(),
        "python-pydantic-v2",
        "constructor",
        scratch.path(),
    );
    assert_eq!(answer(&got, "constructor-optional-null"), "refused");
    assert_eq!(answer(&got, "constructor-nullable-null"), "accepted");
    refused(&got, "validated-optional-null", "null_not_permitted");
    accepted(&got, "proxy-optional-absent");
    accepted(&got, "proxy-nullable-null");
    refused(&got, "proxy-optional-null", "null_not_permitted");
    let scratch = tempfile::tempdir().unwrap();
    let got = run_python(
        &frame_state_document(),
        "python-dataclass",
        "constructor",
        scratch.path(),
    );
    assert_eq!(answer(&got, "constructor-optional-null"), "accepted");
    assert_eq!(answer(&got, "constructor-nullable-null"), "accepted");
    refused(&got, "validated-optional-null", "null_not_permitted");
}

/// Decimal documents and whether a decimal reads each as inside its bounds:
/// a fractional bound, an integer-valued bound and a value written without a
/// fraction, and two spellings of one value in a unique collection.
const DECIMAL_CASES: &str = r#"[
{"name": "over-integer-max", "document": {"amount": "10.5"}, "ok": false},
{"name": "at-integer-max", "document": {"amount": "10"}, "ok": true},
{"name": "under-fractional-min", "document": {"amount": "0.4"}, "ok": false},
{"name": "whole-under-fractional-max", "document": {"ceiling": "1"}, "ok": true},
{"name": "over-fractional-max", "document": {"ceiling": "1.6"}, "ok": false},
{"name": "distinct-values-unique", "document": {"set": ["1", "2"]}, "ok": true},
{"name": "one-value-twice-unique", "document": {"set": ["1", "1.0"]}, "ok": false}
]"#;

/// A record of decimals with a fractional and an integer-valued bound and a
/// unique collection of them.
fn decimal_bounds_document() -> Value {
    let mut ir = document(CONSTRUCTS);
    let template = node_mut(&mut ir, "ix://agent-ix/orders/String").clone();
    let record_template = node_mut(&mut ir, "ix://agent-ix/orders/VO-001").clone();
    let origin = record_template["origin"].clone();
    let prefix = "ix://agent-ix/orders/";
    for (name, bounds) in [
        ("Amount", vec![("min", "0.5"), ("max", "10")]),
        ("Ceiling", vec![("max", "1.5")]),
    ] {
        let mut scalar = template.clone();
        scalar["identity"] = json!(format!("{prefix}{name}"));
        scalar["displayName"] = json!(name);
        scalar["scalar"] = json!("decimal");
        scalar["decimal"] = json!({"precision": 10, "scale": 2});
        scalar["extensions"] = json!([]);
        scalar["constraints"] = json!(bounds
            .iter()
            .map(|(keyword, value)| json!({
                "identity": format!("{prefix}constraint/{name}/{keyword}"),
                "keyword": keyword,
                "operands": {"value": value},
                "appliesTo": format!("{prefix}{name}"),
                "diagnosticCode": format!("agent-ix.orders.{}_{}", name.to_uppercase(), keyword.to_uppercase()),
                "origin": origin
            }))
            .collect::<Vec<_>>());
        ir["types"].as_array_mut().unwrap().push(scalar);
    }
    let owner = format!("{prefix}Measure");
    let field = |name: &str, type_ref: &str, collection: bool| {
        let mut field = string_field(&owner, name, &origin, collection);
        field["typeRef"] = json!(format!("{prefix}{type_ref}"));
        if collection {
            field["multiplicity"]["unique"] = json!(true);
        }
        field
    };
    let mut record = record_template;
    let object = record.as_object_mut().unwrap();
    object.insert("identity".into(), json!(owner));
    object.insert("displayName".into(), json!("Measure"));
    object.insert(
        "fields".into(),
        json!([
            field("amount", "Amount", false),
            field("ceiling", "Ceiling", false),
            field("set", "Amount", true)
        ]),
    );
    for key in ["states", "transitions"] {
        object.remove(key);
    }
    for key in ["clauses", "operations", "relationships"] {
        object.insert(key.into(), json!([]));
    }
    ir["types"].as_array_mut().unwrap().push(record);
    ir
}

const RUST_DECIMAL_BOUNDS: &str = r##"//! Reads each decimal document into the record.

use agent_ix_orders::types::measure::Measure;
use serde_json::Value;

fn main() {
    let cases: Vec<Value> = serde_json::from_str(r#"__CASES__"#).unwrap();
    for case in &cases {
        let result = match serde_json::from_value::<Measure>(case["document"].clone()) {
            Ok(_) => "ok".to_owned(),
            Err(error) => error.to_string().lines().next().unwrap_or_default().to_owned(),
        };
        println!("{} {result}", case["name"].as_str().unwrap());
    }
}
"##;

fn assert_decimal_cases(lines: &[String]) {
    let cases: Vec<Value> = serde_json::from_str(DECIMAL_CASES).unwrap();
    for case in cases {
        let name = case["name"].as_str().unwrap();
        if case["ok"] == json!(true) {
            accepted(lines, name);
        } else {
            assert_ne!(answer(lines, name), "ok", "{name}");
        }
    }
}

/// A decimal is inside a bound by numeric value in the targets that generate
/// decimal bounds, whatever the spelling of the value or of the bound, and a
/// unique collection of decimals treats two spellings of one value as a
/// repeat. JSON Schema refuses to generate a decimal bound, and the Python
/// targets are projected from it, so they have no row here.
#[trace("TC-2074", "FR-066-AC-40")]
#[test]
fn the_rust_and_typescript_targets_compare_decimals_by_value() {
    let scratch = tempfile::tempdir().unwrap();
    assert_decimal_cases(&run_rust(
        &decimal_bounds_document(),
        &RUST_DECIMAL_BOUNDS.replace("__CASES__", DECIMAL_CASES),
        scratch.path(),
    ));
    let scratch = tempfile::tempdir().unwrap();
    assert_decimal_cases(&run_typescript(
        &decimal_bounds_document(),
        "decimals",
        scratch.path(),
    ));
}

/// The members of the defaulted record of the cross-target fixture, read from
/// the empty document.
const DEFAULTED: &str = r#"{"amount":"1.50","count":42,"debt":"-1.50","minus":"-3","names":["a","b"],"nil":"0","status":"closed","text":"x","whole":"1"}"#;

/// Members declared on the defaulted record beside the fixture's own: a boolean,
/// a string, a member typed by an alias, and the formatted natives.
const EXTRA_DEFAULTS: [(&str, &str, &str); 8] = [
    ("flag", "ix://filament/native/Boolean", "true"),
    ("word", "ix://filament/native/String", "\"w\""),
    ("code", "ix://agent-ix/verdicts/Code", "\"abc\""),
    (
        "moment",
        "ix://filament/native/Timestamp",
        "\"2020-01-01T00:00:00Z\"",
    ),
    ("day", "ix://filament/native/Date", "\"2024-02-29\""),
    (
        "uid",
        "ix://filament/native/UUID",
        "\"123e4567-e89b-12d3-a456-426614174000\"",
    ),
    ("span", "ix://filament/native/Duration", "\"PT1S\""),
    ("octets", "ix://filament/native/Bytes", "\"AAEC\""),
];

const RUST_DEFAULTS: &str = r##"//! Reads the empty document into the defaulted record and writes it back.

use agent_ix_verdicts::Defaulted;

fn main() {
    let read: Defaulted = serde_json::from_str("{}").expect("an empty document");
    let wire = serde_json::to_value(&read).unwrap();
    println!("read {}", serde_json::to_string(&wire).unwrap());
}
"##;

fn verdict_fixture() -> Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/semantic/v1/target-verdicts.json");
    let fixture: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    fixture["ir"].clone()
}

/// The fixture with one more defaulted member on the `Defaulted` record.
fn with_default(mut ir: Value, name: &str, type_ref: &str, value: Value) -> Value {
    let mut field = type_mut(&mut ir, "Defaulted")["fields"][0].clone();
    field["identity"] = json!(format!("ix://agent-ix/verdicts/Defaulted/{name}"));
    field["name"] = json!(name);
    field["typeRef"] = json!(type_ref);
    field["defaultValue"] = value;
    type_mut(&mut ir, "Defaulted")["fields"]
        .as_array_mut()
        .unwrap()
        .push(field);
    ir
}

fn canonical(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("{text}: {error}"))
}

/// A defaulted member that is absent reads as its declared default in every
/// target: a string, an integer, a decimal, an enumeration member and a
/// collection.
#[trace("TC-2101", "FR-156-AC-37", "FR-066-AC-30", "FR-054-AC-28")]
#[test]
fn an_absent_defaulted_member_reads_as_its_default_in_every_target() {
    let mut expected = canonical(DEFAULTED);
    let mut ir = verdict_fixture();
    for (name, type_ref, value) in EXTRA_DEFAULTS {
        ir = with_default(ir, name, type_ref, canonical(value));
        expected[name] = canonical(value);
    }
    let scratch = tempfile::tempdir().unwrap();
    let rust = run_rust(&ir, RUST_DEFAULTS, scratch.path());
    assert_eq!(canonical(answer(&rust, "read")), expected, "rust");
    let scratch = tempfile::tempdir().unwrap();
    let typescript = run_typescript(&ir, "defaults", scratch.path());
    assert_eq!(
        canonical(answer(&typescript, "read")),
        expected,
        "typescript"
    );
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let python = run_python(&ir, target, "defaults", scratch.path());
        assert_eq!(canonical(answer(&python, "read")), expected, "{target}");
    }
}

fn generate_diagnostics(ir: &Value, target: &str, scratch: &Path) -> Vec<Value> {
    fs::create_dir_all(scratch).unwrap();
    let input = scratch.join(format!("{target}.ir.json"));
    fs::write(&input, serde_json::to_vec(ir).unwrap()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", target, "--ir"])
        .arg(&input)
        .arg("--out-root")
        .arg(scratch.join(target))
        .output()
        .expect("native compiler invocation");
    let manifest: Value = serde_json::from_slice(&result.stdout).expect("generation manifest");
    manifest["diagnostics"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

fn refusals<'a>(diagnostics: &'a [Value], code: &str) -> Vec<&'a Value> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic["code"] == code && diagnostic["blocking"] == true)
        .collect()
}

fn type_mut<'a>(ir: &'a mut Value, name: &str) -> &'a mut Value {
    ir["types"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|node| node["displayName"] == name)
        .unwrap_or_else(|| panic!("no type {name}"))
}

/// The generated JSON Schema carries each declared default in wire form for
/// the kinds a Python model reads as the member's own type, writes an integer
/// digit for digit, and carries none for a timestamp member.
#[trace("TC-2103", "FR-100-AC-20", "FR-100-AC-21")]
#[test]
fn the_json_schema_carries_the_declared_default_of_each_covered_kind() {
    let scratch = tempfile::tempdir().unwrap();
    let mut ir = verdict_fixture();
    for (name, type_ref, value) in [
        ("flag", "ix://filament/native/Boolean", json!(true)),
        (
            "big",
            "ix://agent-ix/verdicts/Wide",
            json!("9007199254740993"),
        ),
        (
            "moment",
            "ix://filament/native/Timestamp",
            json!("2020-01-01T00:00:00Z"),
        ),
    ] {
        ir = with_default(ir, name, type_ref, value);
    }
    let (out, _) = generate(&ir, "json-schema", scratch.path());
    let schema: Value =
        serde_json::from_slice(&fs::read(out.join("Defaulted.json")).unwrap()).unwrap();
    let property = |name: &str| schema["properties"][name].clone();
    assert_eq!(property("text")["default"], json!("x"));
    assert_eq!(property("count")["default"], json!(42));
    assert_eq!(property("amount")["default"], json!("1.50"));
    assert_eq!(property("debt")["default"], json!("-1.50"));
    assert_eq!(property("whole")["default"], json!("1"));
    assert_eq!(property("nil")["default"], json!("0"));
    assert_eq!(property("minus")["default"], json!("-3"));
    assert_eq!(property("flag")["default"], json!(true));
    assert_eq!(property("status")["default"], json!("closed"));
    assert_eq!(property("names")["default"], json!(["a", "b"]));
    assert_eq!(
        property("big")["default"],
        json!("9007199254740993"),
        "a wide integer default is written exactly"
    );
    assert!(property("moment").get("default").is_none());
}

/// A type-list constraint that names a native type, a unit or a type of another
/// package has no type of the document to render on, so every target refuses.
#[trace("TC-2104", "FR-100-AC-22", "FR-054-AC-26", "FR-064-AC-31")]
#[test]
fn a_constraint_naming_no_type_of_the_document_is_refused_by_every_target() {
    // A type of another package is refused where the document is admitted; a
    // native type and a unit are admitted and refused where the target renders.
    let applicable = "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE";
    for (subject, keyword, code) in [
        ("ix://filament/native/String", "maxLength", applicable),
        (
            "ix://other/pkg/Thing",
            "maxLength",
            "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
        ),
        ("ix://filament/unit/ms", "max", applicable),
    ] {
        let mut ir = verdict_fixture();
        let entry = &mut type_mut(&mut ir, "Label")["constraints"][0];
        entry["appliesTo"] = json!(subject);
        entry["keyword"] = json!(keyword);
        if keyword == "max" {
            entry["operands"] = json!({"value": "3"});
        }
        let position = ir["types"]
            .as_array()
            .unwrap()
            .iter()
            .position(|node| node["displayName"] == "Label")
            .unwrap();
        for target in [
            "json-schema",
            "rust",
            "typescript",
            "python-pydantic-v2",
            "python-dataclass",
        ] {
            let scratch = tempfile::tempdir().unwrap();
            let diagnostics = generate_diagnostics(&ir, target, scratch.path());
            let found = refusals(&diagnostics, code);
            assert_eq!(found.len(), 1, "{target} {subject}: {diagnostics:#?}");
            if code == applicable {
                let pointer = format!("/ir/types/{position}/constraints/0");
                assert!(
                    found[0]["message"].as_str().unwrap().contains(&pointer),
                    "{target} {subject}: {}",
                    found[0]["message"]
                );
            }
            assert!(
                !scratch.path().join(target).join("Label.json").exists()
                    && !scratch.path().join(target).join("Cargo.toml").exists()
                    && !scratch.path().join(target).join("validators.ts").exists(),
                "{target} {subject} wrote files"
            );
        }
    }
}

/// The JSON Schema backend refuses what a type list asks of a decimal type
/// whichever list holds it, and refuses a repeated keyword it cannot combine.
#[trace("TC-2105", "FR-100-AC-24", "FR-100-AC-25")]
#[test]
fn the_json_schema_refuses_decimal_bounds_and_repeated_keywords_in_a_list_naming_the_subject() {
    let code = "agent-ix.compiler.UNDECLARED_LOSS";
    let decimal = |own: bool| {
        let mut ir = verdict_fixture();
        let mut money = node_mut(&mut ir, "ix://agent-ix/verdicts/Text").clone();
        money["identity"] = json!("ix://agent-ix/verdicts/Money");
        money["displayName"] = json!("Money");
        money["scalar"] = json!("decimal");
        money["decimal"] = json!({"precision": 10, "scale": 2});
        money["constraints"] = json!([]);
        let bound = json!({
            "identity": "ix://agent-ix/verdicts/constraint/Money/min",
            "keyword": "min",
            "operands": {"value": "1"},
            "appliesTo": "ix://agent-ix/verdicts/Money",
            "diagnosticCode": "agent-ix.verdicts.MONEY_MIN",
            "origin": money["origin"]
        });
        let holder = if own {
            &mut money
        } else {
            type_mut(&mut ir, "Label")
        };
        holder["constraints"].as_array_mut().unwrap().push(bound);
        ir["types"].as_array_mut().unwrap().push(money);
        ir
    };
    let mut seen = Vec::new();
    for own in [true, false] {
        let scratch = tempfile::tempdir().unwrap();
        let diagnostics = generate_diagnostics(&decimal(own), "json-schema", scratch.path());
        seen.push(refusals(&diagnostics, code).len());
    }
    assert_eq!(
        seen,
        [1, 1],
        "the own list and the naming list are refused alike"
    );
    for keyword in ["pattern", "format", "enumValues"] {
        let mut ir = verdict_fixture();
        let origin = type_mut(&mut ir, "Label")["origin"].clone();
        let operands = match keyword {
            "pattern" => json!({"regex": "^a", "dialect": "ecma-262"}),
            "format" => json!({"name": "agent-ix:email"}),
            _ => json!({"values": ["a"]}),
        };
        let entries: Vec<Value> = (0..2)
            .map(|at| {
                json!({
                    "identity": format!("ix://agent-ix/verdicts/constraint/Label/{keyword}{at}"),
                    "keyword": keyword,
                    "operands": operands,
                    "appliesTo": "ix://agent-ix/verdicts/Tag",
                    "diagnosticCode": "agent-ix.verdicts.TAG_LENGTH",
                    "origin": origin
                })
            })
            .collect();
        type_mut(&mut ir, "Label")["constraints"]
            .as_array_mut()
            .unwrap()
            .extend(entries);
        let scratch = tempfile::tempdir().unwrap();
        let diagnostics = generate_diagnostics(&ir, "json-schema", scratch.path());
        assert_eq!(
            refusals(&diagnostics, code).len(),
            1,
            "{keyword}: {diagnostics:#?}"
        );
    }
    let mut ir = verdict_fixture();
    let origin = type_mut(&mut ir, "Label")["origin"].clone();
    for (owner, subject) in [("Text", "Text"), ("Label", "Tag")] {
        type_mut(&mut ir, owner)["constraints"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "identity": format!("ix://agent-ix/verdicts/constraint/{owner}/chainedPattern"),
                "keyword": "pattern",
                "operands": {"regex": "^.", "dialect": "ecma-262"},
                "appliesTo": format!("ix://agent-ix/verdicts/{subject}"),
                "diagnosticCode": "agent-ix.verdicts.TAG_LENGTH",
                "origin": origin
            }));
    }
    // The pattern on `Text` would also constrain the key of the fixture's maps,
    // which every target refuses by itself, so the maps are keyed by a native.
    for map in ["Lookup", "Dictionary", "Grouped"] {
        type_mut(&mut ir, map)["keys"] = json!("ix://filament/native/String");
    }
    let scratch = tempfile::tempdir().unwrap();
    let diagnostics = generate_diagnostics(&ir, "json-schema", scratch.path());
    assert_eq!(
        refusals(&diagnostics, code).len(),
        1,
        "a pattern on an alias and on its target: {diagnostics:#?}"
    );
}

/// A default that does not read as its member's type, or breaks a constraint on
/// the member, is refused at generation by every target with one diagnostic at
/// the default, and a default at the edge of what is admitted is accepted.
#[trace("TC-2131", "FR-100-AC-27")]
#[trace("TC-2686", "FR-032-AC-11")]
#[test]
fn a_default_that_breaks_its_member_is_refused_by_every_target() {
    let code = "agent-ix.rust-backend.UNREPRESENTABLE_DEFAULT_VALUE";
    let table = [
        ("ix://agent-ix/verdicts/Code", json!("abcd"), true, ""),
        ("ix://agent-ix/verdicts/Code", json!("abc"), false, ""),
        ("ix://agent-ix/verdicts/Small", json!("99"), true, ""),
        ("ix://agent-ix/verdicts/Small", json!("50"), false, ""),
        ("ix://filament/native/Timestamp", json!("garbage"), true, ""),
        ("ix://filament/native/Date", json!("2025-02-29"), true, ""),
        ("ix://filament/native/Date", json!("0000-01-01"), true, ""),
        (
            "ix://filament/native/Date",
            json!("2024-02-29T00:00:00Z"),
            true,
            "",
        ),
        ("ix://filament/native/Date", json!("2024-02-29"), false, ""),
        ("ix://filament/native/UUID", json!("zzz"), true, ""),
        ("ix://filament/native/Duration", json!("1 hour"), true, ""),
        ("ix://filament/native/Boolean", json!("yes"), true, ""),
        ("ix://filament/native/String", json!(1), true, ""),
        ("ix://filament/native/Bytes", json!("A"), true, ""),
        (
            "ix://filament/native/Integer",
            json!("9007199254740993"),
            true,
            "",
        ),
        (
            "ix://filament/native/Integer",
            json!("-9007199254740993"),
            true,
            "",
        ),
        (
            "ix://filament/native/Integer",
            json!("9007199254740991"),
            false,
            "",
        ),
        ("ix://agent-ix/verdicts/Status", json!("pending"), true, ""),
        ("ix://agent-ix/verdicts/Status", json!("closed"), false, ""),
        ("ix://agent-ix/verdicts/Code", json!("abc"), true, "proved"),
        (
            "ix://agent-ix/verdicts/Tight",
            json!("1.000000000000000000000000001"),
            true,
            "decimal",
        ),
        (
            "ix://agent-ix/verdicts/Tight",
            json!("1.000000000000000000000000000"),
            false,
            "decimal",
        ),
        (
            "ix://agent-ix/verdicts/Distinct",
            json!(["a", "a"]),
            true,
            "",
        ),
        ("ix://agent-ix/verdicts/Distinct", json!(["abcd"]), true, ""),
        ("ix://agent-ix/verdicts/Filled", json!([]), true, ""),
        (
            "ix://agent-ix/verdicts/Code",
            json!(["a", "a"]),
            true,
            "unique",
        ),
        (
            "ix://agent-ix/verdicts/Code",
            json!(["a", "b"]),
            false,
            "unique",
        ),
    ];
    for (type_ref, value, refused, setup) in table {
        let mut ir = with_default(verdict_fixture(), "probe", type_ref, value.clone());
        if setup == "decimal" {
            let mut tight = type_mut(&mut ir, "Wide").clone();
            tight["identity"] = json!("ix://agent-ix/verdicts/Tight");
            tight["displayName"] = json!("Tight");
            tight["scalar"] = json!("decimal");
            tight["decimal"] = json!({"precision": 30, "scale": 27});
            tight["constraints"] = json!([tight["constraints"][1].clone()]);
            tight["constraints"][0]["identity"] =
                json!("ix://agent-ix/verdicts/constraint/Tight/max");
            tight["constraints"][0]["appliesTo"] = json!("ix://agent-ix/verdicts/Tight");
            tight["constraints"][0]["operands"]["value"] = json!("1");
            ir["types"].as_array_mut().unwrap().push(tight);
        }
        if setup == "unique" {
            let probe = type_mut(&mut ir, "Defaulted")["fields"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap();
            probe["multiplicity"] = json!({"lower": 0, "ordered": false, "unique": true});
        }
        if setup == "proved" {
            // A pattern the generator holds only as a hand-written validator.
            let origin = type_mut(&mut ir, "Code")["origin"].clone();
            type_mut(&mut ir, "Code")["constraints"]
                .as_array_mut()
                .unwrap()
                .push(json!({
                    "identity": "ix://agent-ix/verdicts/constraint/Code/proved",
                    "keyword": "pattern",
                    "operands": {
                        "regex": "^(?!/)(?![A-Za-z]:)(?![\\s\\S]*[\\u005c\\u000a\\u000d\\u2028\\u2029])(?!.*(?:^|/)\\.\\.(?:/|$))[^\\u0000]+$",
                        "dialect": "ecma-262"
                    },
                    "appliesTo": "ix://agent-ix/verdicts/Code",
                    "diagnosticCode": "agent-ix.verdicts.PROVED",
                    "origin": origin
                }));
        }
        let position = ir["types"]
            .as_array()
            .unwrap()
            .iter()
            .position(|node| node["displayName"] == "Defaulted")
            .unwrap();
        for target in [
            "json-schema",
            "rust",
            "typescript",
            "python-pydantic-v2",
            "python-dataclass",
        ] {
            let scratch = tempfile::tempdir().unwrap();
            let diagnostics = generate_diagnostics(&ir, target, scratch.path());
            let found = refusals(&diagnostics, code);
            assert_eq!(
                found.len(),
                usize::from(refused),
                "{target} {type_ref} {value}: {diagnostics:#?}"
            );
            if refused {
                let pointer = format!("/ir/types/{position}/fields/");
                assert!(
                    found[0]["message"].as_str().unwrap().contains(&pointer),
                    "{target} {type_ref} {value}: {}",
                    found[0]["message"]
                );
            }
        }
    }
}

/// The constructor of each Python profile refuses a repeated item in a unique
/// named sequence, as validating a document does, including a positional
/// argument of the dataclass.
#[trace("TC-2137", "FR-156-AC-39")]
#[test]
fn the_python_constructors_refuse_a_repeated_item_in_a_unique_sequence() {
    let ir = verdict_fixture();
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let got = run_python(&ir, target, "unique-constructor", scratch.path());
        assert_eq!(answer(&got, "repeat"), "refused", "{target}");
        assert_eq!(answer(&got, "distinct"), "accepted", "{target}");
        assert_eq!(answer(&got, "alias"), "refused", "{target}");
        if target == "python-dataclass" {
            assert_eq!(answer(&got, "positional"), "refused", "{target}");
        }
    }
}

const FIVE: [&str; 5] = [
    "json-schema",
    "python-pydantic-v2",
    "python-dataclass",
    "rust",
    "typescript",
];

/// The blocking diagnostics of one target over `ir`, as (code, message).
fn blocking(ir: &Value, target: &str) -> Vec<(String, String)> {
    let scratch = tempfile::tempdir().unwrap();
    generate_diagnostics(ir, target, scratch.path())
        .iter()
        .filter(|entry| entry["blocking"] == json!(true))
        .map(|entry| {
            (
                entry["code"].as_str().unwrap().to_owned(),
                entry["message"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// A constraint entry on `owner`'s list, over `subject`.
fn constraint_entry(ir: &mut Value, owner: &str, subject: &str, keyword: &str, operands: Value) {
    let origin = type_mut(ir, owner)["origin"].clone();
    let at = type_mut(ir, owner)["constraints"].as_array().unwrap().len();
    type_mut(ir, owner)["constraints"]
        .as_array_mut()
        .unwrap()
        .push(json!({
            "identity": format!("ix://agent-ix/verdicts/constraint/{owner}/{keyword}{at}"),
            "keyword": keyword,
            "operands": operands,
            "appliesTo": format!("ix://agent-ix/verdicts/{subject}"),
            "diagnosticCode": "agent-ix.verdicts.PROBE",
            "origin": origin
        }));
}

/// A bound on a duration is refused by every target with one diagnostic; a
/// bound on a timestamp, which Rust and TypeScript enforce, is a declared loss
/// in JSON Schema and so in both Python targets; a bound on a date, which the
/// Python targets enforce too, is a declared loss in JSON Schema alone.
#[trace("TC-2160", "FR-100-AC-28", "FR-100-AC-31")]
#[test]
fn a_bound_on_a_temporal_member_is_decided_alike_by_every_target() {
    const INSTANT: &str = "ix://agent-ix/verdicts/Instant";
    for (scalar, subject, bound, refused_everywhere) in [
        ("duration", INSTANT, "PT1H", true),
        ("datetime", INSTANT, "2020-01-01T00:00:00Z", false),
        ("date", INSTANT, "2020-01-01", false),
        (
            "datetime",
            "ix://filament/native/Timestamp",
            "2020-01-01T00:00:00Z",
            false,
        ),
        ("date", "ix://filament/native/Date", "2020-01-01", false),
    ] {
        let mut ir = verdict_fixture();
        let mut base = type_mut(&mut ir, "Ident").clone();
        base["identity"] = json!(INSTANT);
        base["displayName"] = json!("Instant");
        base["scalar"] = json!(scalar);
        ir["types"].as_array_mut().unwrap().push(base);
        let mut lapse = type_mut(&mut ir, "Small").clone();
        lapse["identity"] = json!("ix://agent-ix/verdicts/Lapse");
        lapse["displayName"] = json!("Lapse");
        lapse["target"] = json!(subject);
        lapse["constraints"] = json!([]);
        ir["types"].as_array_mut().unwrap().push(lapse);
        constraint_entry(&mut ir, "Lapse", "Lapse", "min", json!({"value": bound}));
        let mut sites = Vec::new();
        for target in FIVE {
            let found = blocking(&ir, target);
            let expected = if refused_everywhere {
                Some("agent-ix.rust-backend.UNORDERED_SUBJECT")
            } else if matches!(target, "rust" | "typescript")
                || (scalar == "date" && target != "json-schema")
            {
                None
            } else {
                Some("agent-ix.compiler.UNDECLARED_LOSS")
            };
            match expected {
                Some(code) => {
                    assert_eq!(found.len(), 1, "{target} {subject}: {found:#?}");
                    assert_eq!(found[0].0, code, "{target} {subject}");
                    sites.push(found[0].1.split(':').next().unwrap().to_owned());
                }
                None => assert!(found.is_empty(), "{target} {subject}: {found:#?}"),
            }
        }
        if refused_everywhere {
            assert!(sites.windows(2).all(|pair| pair[0] == pair[1]), "{sites:?}");
        }
    }
}

/// `unique` over a map applies to no subject, in a type's list, in a list that
/// names the map, in an alias's list or in a member's own list: the readers
/// refuse it at admission, so every target gives that one diagnostic, once,
/// with one code, owned by the constraint.
#[trace("TC-2161", "FR-100-AC-29")]
#[test]
fn unique_on_a_map_is_refused_alike_by_every_target() {
    let code = "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE";
    let uniques = |ir: &Value| -> Vec<String> {
        ir["types"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|node| {
                let own = node["constraints"].as_array().into_iter().flatten();
                let members = node["fields"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .flat_map(|field| field["constraints"].as_array().into_iter().flatten());
                own.chain(members).collect::<Vec<_>>()
            })
            .filter(|entry| entry["keyword"] == json!("unique"))
            .map(|entry| entry["identity"].as_str().unwrap().to_owned())
            .collect()
    };
    let baseline = uniques(&verdict_fixture());
    for site in ["own", "named", "alias", "member"] {
        let mut ir = verdict_fixture();
        match site {
            "own" => constraint_entry(&mut ir, "Dictionary", "Dictionary", "unique", json!({})),
            "named" => constraint_entry(&mut ir, "Loose", "Dictionary", "unique", json!({})),
            "alias" => {
                let mut alias = type_mut(&mut ir, "Small").clone();
                alias["identity"] = json!("ix://agent-ix/verdicts/Table");
                alias["displayName"] = json!("Table");
                alias["target"] = json!("ix://agent-ix/verdicts/Dictionary");
                alias["constraints"] = json!([]);
                ir["types"].as_array_mut().unwrap().push(alias);
                constraint_entry(&mut ir, "Table", "Table", "unique", json!({}));
            }
            _ => {
                let mut field = type_mut(&mut ir, "Raw")["fields"][0].clone();
                field["identity"] = json!("ix://agent-ix/verdicts/Raw/table");
                field["name"] = json!("table");
                field["typeRef"] = json!("ix://agent-ix/verdicts/Dictionary");
                field["constraints"] = json!([{
                    "identity": "ix://agent-ix/verdicts/constraint/Raw/table/unique",
                    "keyword": "unique",
                    "operands": {},
                    "appliesTo": "ix://agent-ix/verdicts/Raw/table",
                    "diagnosticCode": "agent-ix.verdicts.PROBE",
                    "origin": field["origin"].clone()
                }]);
                type_mut(&mut ir, "Raw")["fields"]
                    .as_array_mut()
                    .unwrap()
                    .push(field);
            }
        }
        // The `unique` constraint this site adds owns the refusal.
        let constraint: Vec<String> = uniques(&ir)
            .into_iter()
            .filter(|identity| !baseline.contains(identity))
            .collect();
        assert_eq!(constraint.len(), 1, "{site}: {constraint:?}");
        for target in FIVE {
            let scratch = tempfile::tempdir().unwrap();
            let found: Vec<Value> = generate_diagnostics(&ir, target, scratch.path())
                .into_iter()
                .filter(|entry| entry["blocking"] == json!(true))
                .collect();
            assert_eq!(found.len(), 1, "{target} {site}: {found:#?}");
            assert_eq!(found[0]["code"], json!(code), "{target} {site}: {found:#?}");
            assert_eq!(
                found[0]["owner"],
                json!(constraint[0]),
                "{target} {site}: the refusal is owned by the constraint: {found:#?}"
            );
        }
    }
}

/// A named sequence that states `unique` and is validated as a document root
/// refuses a repeated item in both Python profiles, and a model that wraps a
/// built instance of one still walks it.
#[trace("TC-2162", "FR-156-AC-39")]
#[test]
fn a_unique_named_sequence_validated_as_a_root_refuses_a_repeated_item_in_python() {
    let mut ir = verdict_fixture();
    let mut plain = type_mut(&mut ir, "Loose").clone();
    plain["identity"] = json!("ix://agent-ix/verdicts/Plainu");
    plain["displayName"] = json!("Plainu");
    plain["kind"] = json!("alias");
    plain["target"] = json!("ix://agent-ix/verdicts/Loose");
    plain.as_object_mut().unwrap().remove("items");
    let mut unique = type_mut(&mut ir, "Distinct")["constraints"][0].clone();
    unique["identity"] = json!("ix://agent-ix/verdicts/constraint/Plainu/unique");
    unique["appliesTo"] = json!("ix://agent-ix/verdicts/Plainu");
    plain["constraints"] = json!([unique]);
    ir["types"].as_array_mut().unwrap().push(plain);
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let got = run_python(&ir, target, "unique-root", scratch.path());
        assert_eq!(answer(&got, "repeat"), "refused", "{target}");
        assert_eq!(answer(&got, "distinct"), "accepted", "{target}");
        assert_eq!(answer(&got, "named"), "refused", "{target}");
        assert_eq!(answer(&got, "built"), "refused", "{target}");
        assert_eq!(answer(&got, "aliased"), "refused", "{target}");
        assert_eq!(answer(&got, "aliased_distinct"), "accepted", "{target}");
    }
}

/// A bound that names no day is refused by every target that checks a day,
/// with one code, on a type and on a member.
#[trace("TC-2688", "FR-032-AC-12")]
#[test]
fn a_bound_that_names_no_day_is_refused_by_every_target_that_checks_one() {
    for (operand, code) in [
        ("2024-02-29", None),
        ("2024-02-30", Some("agent-ix.semantic-ir.INVALID_OPERAND")),
        ("0000-01-01", Some("agent-ix.semantic-ir.INVALID_OPERAND")),
        (
            "2024-01-01T00:00:00Z",
            Some("agent-ix.semantic-ir.INVALID_OPERAND"),
        ),
        ("2024-2-1", Some("agent-ix.semantic-ir.INVALID_OPERAND")),
    ] {
        assert_day_operand("min", json!({ "value": operand }), code);
    }
}

/// A date that lists its values refuses a listed text that names no day, in
/// every target that refuses such a bound; JSON Schema writes the list as it
/// stands.
#[trace("TC-2698", "FR-032-AC-14")]
#[test]
fn a_listed_value_that_names_no_day_is_refused_by_every_target_that_checks_one() {
    for (listed, code) in [
        ("2024-02-29", None),
        ("2024-02-30", Some("agent-ix.semantic-ir.INVALID_OPERAND")),
        ("0000-01-01", Some("agent-ix.semantic-ir.INVALID_OPERAND")),
        ("2024-2-1", Some("agent-ix.semantic-ir.INVALID_OPERAND")),
    ] {
        let ir = assert_day_operand(
            "enumValues",
            json!({ "values": ["2024-05-06", listed] }),
            code,
        );
        assert_eq!(blocking(&ir, "json-schema"), [], "{listed}");
    }
}

/// Asserts the diagnostics for a constraint on an alias of a native `Date`, on
/// a declared `date` scalar and on a member, and returns the document of the
/// last.
fn assert_day_operand(keyword: &str, operands: Value, code: Option<&str>) -> Value {
    let mut documents = Vec::new();
    for (owner, name) in [("Someday", "Fair"), ("Calendar", "Fortnight")] {
        let mut ir = verdict_fixture();
        let mut node = type_mut(&mut ir, owner).clone();
        node["identity"] = json!(format!("ix://agent-ix/verdicts/{name}"));
        node["displayName"] = json!(name);
        ir["types"].as_array_mut().unwrap().push(node);
        constraint_entry(&mut ir, name, name, keyword, operands.clone());
        documents.push(ir);
    }
    let mut ir = verdict_fixture();
    let field = &mut type_mut(&mut ir, "Dated")["fields"][0];
    field["constraints"] = json!([{
        "identity": "ix://agent-ix/verdicts/constraint/Dated/on/probe",
        "keyword": keyword,
        "operands": operands,
        "appliesTo": field["identity"].clone(),
        "diagnosticCode": "agent-ix.verdicts.PROBE",
        "origin": field["origin"].clone()
    }]);
    documents.push(ir.clone());
    for (site, ir) in documents.iter().enumerate() {
        for target in [
            "rust",
            "typescript",
            "c99",
            "python-pydantic-v2",
            "python-dataclass",
        ] {
            let mut found = blocking(ir, target);
            // The fixture states no capacities, which C99 asks for once the
            // operands are valid.
            found.retain(|(code, _)| target != "c99" || code.ends_with("INVALID_OPERAND"));
            let codes: Vec<_> = found.iter().map(|(code, _)| code.as_str()).collect();
            assert_eq!(
                codes,
                code.into_iter().collect::<Vec<_>>(),
                "{target} {site} {operands}: {found:#?}"
            );
        }
    }
    ir
}

/// The Python profiles hold a day to its wire form where a union case, a map or
/// a type of its own is reached through an alias, has a class header the
/// producer wraps, is a branch of an untagged union or takes part in a cycle of
/// references, and hold a constructor to the bounds of a member. They hold it
/// in every mapping and collection a model reads, and refuse one that yields
/// its days only once.
#[trace("TC-2686", "FR-032-AC-11", "FR-156-AC-51")]
#[trace("TC-2688", "FR-032-AC-12", "FR-156-AC-52")]
#[trace("TC-2697", "FR-156-AC-53")]
#[test]
fn the_python_profiles_hold_a_day_at_every_root_and_in_a_constructor() {
    let mut ir = verdict_fixture();
    let long = "X".repeat(80);
    let copy = |ir: &mut Value, from: &str, name: &str| {
        let text = type_mut(ir, from).to_string().replace(
            &format!("ix://agent-ix/verdicts/{from}\""),
            &format!("ix://agent-ix/verdicts/{name}\""),
        );
        let mut node: Value = serde_json::from_str(&text).unwrap();
        node["displayName"] = json!(name);
        let variants = node.get_mut("variants").and_then(Value::as_array_mut);
        for (at, variant) in variants.into_iter().flatten().enumerate() {
            variant["identity"] = json!(format!("ix://agent-ix/verdicts/{name}/case{at}"));
        }
        ir["types"].as_array_mut().unwrap().push(node);
    };
    for name in ["Closures", "Someday", "Due"] {
        copy(&mut ir, name, &format!("{name}{long}"));
    }
    for (name, target) in [
        ("DueAlias", "Due"),
        ("DueAliasAlias", "DueAlias"),
        ("ClosuresAlias", "Closures"),
        ("MixedAlias", "Mixed"),
        ("MixedAliasAlias", "MixedAlias"),
        ("LoopAlias", "Loop"),
    ] {
        copy(&mut ir, "Someday", name);
        type_mut(&mut ir, name)["target"] = json!(format!("ix://agent-ix/verdicts/{target}"));
    }
    copy(&mut ir, "Due", "Mixed");
    let mixed = type_mut(&mut ir, "Mixed");
    mixed["representation"] = json!("untagged");
    mixed["variants"][1]["payloadType"] = json!("ix://filament/native/UUID");
    let bounded: Value = serde_json::from_str(include_str!(
        "../../../fixtures/semantic/v1/day-bound-verdicts.json"
    ))
    .unwrap();
    for name in ["Term", "Terms", "Fiscal", "Season"] {
        let node = bounded["ir"]["types"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["displayName"] == name)
            .unwrap();
        ir["types"].as_array_mut().unwrap().push(node.clone());
    }
    let member = |ir: &mut Value, owner: &str, name: &str, reference: &str| {
        let mut field = type_mut(ir, "Season")["fields"][1].clone();
        field["identity"] = json!(format!("ix://agent-ix/verdicts/{owner}/{name}"));
        field["name"] = json!(name);
        field["typeRef"] = json!(reference);
        field["constraints"] = json!([]);
        field
    };
    let verdicts = |name: &str| format!("ix://agent-ix/verdicts/{name}");
    for (name, reference) in [("terms", "Terms"), ("table", "Closures")] {
        let field = member(&mut ir, "Season", name, &verdicts(reference));
        type_mut(&mut ir, "Season")["fields"]
            .as_array_mut()
            .unwrap()
            .push(field);
    }
    // The producer moves these types, which refer to each other, to one module.
    // `Coil` names a case `day` too, whose payload is no day.
    copy(&mut ir, "Season", "Node");
    let mut on = member(&mut ir, "Node", "on", "ix://filament/native/Date");
    on["constraints"] = type_mut(&mut ir, "Season")["fields"][0]["constraints"].clone();
    for entry in on["constraints"].as_array_mut().unwrap() {
        let keyword = entry["keyword"].as_str().unwrap().to_owned();
        entry["identity"] = json!(verdicts(&format!("constraint/Node/on/{keyword}")));
        entry["appliesTo"] = json!(verdicts("Node/on"));
    }
    let mut fields = vec![on];
    for (name, reference) in [("coil", "Coil"), ("loop", "Loop"), ("knot", "Knot")] {
        fields.push(member(&mut ir, "Node", name, &verdicts(reference)));
    }
    type_mut(&mut ir, "Node")["fields"] = json!(fields);
    for name in ["Coil", "Loop", "Knot"] {
        copy(&mut ir, "Due", name);
        let node = type_mut(&mut ir, name);
        node["variants"][1]["name"] = json!("node");
        node["variants"][1]["payloadType"] = json!(verdicts("Node"));
    }
    type_mut(&mut ir, "Coil")["variants"][0]["payloadType"] = json!(verdicts("Node"));
    type_mut(&mut ir, "Knot")["representation"] = json!("untagged");
    // A second cycle, which the producer moves to a module of its own.
    copy(&mut ir, "Season", "Bead");
    let chain = member(&mut ir, "Bead", "chain", &verdicts("Chain"));
    type_mut(&mut ir, "Bead")["fields"] = json!([chain]);
    copy(&mut ir, "Loop", "Chain");
    type_mut(&mut ir, "Chain")["variants"][1]["payloadType"] = json!(verdicts("Bead"));
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let got = run_python(&ir, target, "days", scratch.path());
        for site in [
            "alias-of-union",
            "alias-of-map",
            "long-map",
            "long-day",
            "long-union",
            "untagged",
        ] {
            assert_eq!(answer(&got, &format!("{site}-day")), "ok", "{target}");
            for refused in ["seconds", "seconds-text", "with-time"] {
                let case = format!("{site}-{refused}");
                assert_ne!(answer(&got, &case), "ok", "{target} {case}");
            }
        }
        assert_eq!(answer(&got, "untagged-other"), "ok", "{target}");
        for (case, expected) in [
            ("constructor-within", "ok"),
            ("constructor-below", "bound_violated"),
            ("constructor-above", "bound_violated"),
            ("constructor-midnight", "ok"),
            ("constructor-with-time", "date_from_datetime_inexact"),
            ("constructor-bytes", "wire_malformed"),
            ("constructor-decimal", "wire_malformed"),
        ] {
            assert_eq!(answer(&got, case), expected, "{target} {case}");
        }
        for shape in [
            "list",
            "tuple",
            "set",
            "frozenset",
            "deque",
            "keys",
            "values",
            "generator",
            "iterator",
        ] {
            let once = matches!(shape, "generator" | "iterator");
            for site in ["days", "terms", "root"] {
                for (day, expected) in [
                    ("day", "ok"),
                    ("seconds", "wire_malformed"),
                    ("seconds-text", "wire_malformed"),
                    ("early", "bound_violated"),
                ] {
                    let case = format!("{site}-{shape}-{day}");
                    let expected = if once { "wire_malformed" } else { expected };
                    assert_eq!(answer(&got, &case), expected, "{target} {case}");
                }
            }
        }
        // The dataclass profile reads a record from no mapping but a `dict`.
        let record = if target == "python-dataclass" {
            "dataclass_type"
        } else {
            "ok"
        };
        for shape in ["proxy", "userdict"] {
            for (site, day, expected) in [
                ("record", "day", record),
                ("record", "seconds", "wire_malformed"),
                ("record", "seconds-text", "wire_malformed"),
                ("record", "early", "bound_violated"),
                ("case", "day", record),
                ("case", "seconds", "wire_malformed"),
                ("case", "seconds-text", "wire_malformed"),
                ("table", "day", "ok"),
                ("table", "seconds", "wire_malformed"),
                ("table", "seconds-text", "wire_malformed"),
            ] {
                let case = format!("{site}-{shape}-{day}");
                assert_eq!(answer(&got, &case), expected, "{target} {case}");
            }
        }
        for site in [
            "Loop",
            "Loop-nested",
            "LoopAlias",
            "LoopAlias-nested",
            "chain",
            "knot",
            "knot-nested",
            "node",
        ] {
            assert_eq!(
                answer(&got, &format!("{site}-day")),
                "ok",
                "{target} {site}"
            );
            for refused in ["seconds", "seconds-text"] {
                let case = format!("{site}-{refused}");
                assert_ne!(answer(&got, &case), "ok", "{target} {case}");
            }
        }
        assert_eq!(answer(&got, "node-seconds"), "wire_malformed", "{target}");
        assert_eq!(answer(&got, "node-early"), "bound_violated", "{target}");
        assert_eq!(answer(&got, "coil"), "ok", "{target}");
        // The producer writes these aliases as classes with no branch at all.
        for site in ["untagged-alias", "untagged-alias-alias"] {
            for refused in ["seconds", "seconds-text"] {
                let case = format!("{site}-{refused}");
                assert_ne!(answer(&got, &case), "ok", "{target} {case}");
            }
        }
        assert_eq!(answer(&got, "alias-alias-module"), "ok", "{target}");
    }
}

/// Every target accepts the same format names, and every other name is
/// refused once by every target with one code at one pointer.
#[trace("TC-2163", "FR-100-AC-30", "FR-100-AC-32")]
#[test]
fn every_target_accepts_the_same_format_names() {
    let accepted = [
        "agent-ix:uuid",
        "agent-ix:date",
        "agent-ix:date-time",
        "agent-ix:duration",
        "agent-ix:email",
        "agent-ix:uri",
        "iana:email",
        "iana:uri",
    ];
    for name in accepted.iter().chain(&["agent-ix:plain-text", "iana:date"]) {
        let mut ir = verdict_fixture();
        let mut text = type_mut(&mut ir, "Small").clone();
        text["identity"] = json!("ix://agent-ix/verdicts/Formatted");
        text["displayName"] = json!("Formatted");
        text["target"] = json!("ix://filament/native/String");
        text["constraints"] = json!([]);
        ir["types"].as_array_mut().unwrap().push(text);
        constraint_entry(
            &mut ir,
            "Formatted",
            "Formatted",
            "format",
            json!({"name": name}),
        );
        let mut sites = Vec::new();
        for target in FIVE {
            let found = blocking(&ir, target);
            if accepted.contains(name) {
                assert!(found.is_empty(), "{target} {name}: {found:#?}");
            } else {
                assert_eq!(found.len(), 1, "{target} {name}: {found:#?}");
                assert_eq!(
                    found[0].0, "agent-ix.rust-backend.UNKNOWN_FORMAT",
                    "{target}"
                );
                sites.push(found[0].1.split(':').next().unwrap().to_owned());
            }
        }
        assert!(
            sites.windows(2).all(|pair| pair[0] == pair[1]),
            "{name}: {sites:?}"
        );
    }
}

/// A unique named sequence over a record, whose alias in the dataclass profile
/// wraps over several lines at some name lengths, generates in every target
/// and in both Python profiles keeps its walk.
#[trace("TC-2165", "FR-156-AC-39")]
#[test]
fn a_unique_named_sequence_generates_in_every_python_profile_at_every_name_length() {
    for length in 1..=40 {
        let mut ir = verdict_fixture();
        let name = format!("Seq{}", "Q".repeat(length));
        let mut sequence = type_mut(&mut ir, "Distinct").clone();
        let identity = format!("ix://agent-ix/verdicts/{name}");
        sequence["identity"] = json!(identity);
        sequence["displayName"] = json!(name);
        for (at, entry) in sequence["constraints"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .enumerate()
        {
            entry["appliesTo"] = json!(identity);
            entry["identity"] = json!(format!("{identity}/constraint{at}"));
        }
        ir["types"].as_array_mut().unwrap().push(sequence);
        for target in ["python-pydantic-v2", "python-dataclass"] {
            let scratch = tempfile::tempdir().unwrap();
            let diagnostics = generate_diagnostics(&ir, target, scratch.path());
            let blocking: Vec<_> = diagnostics
                .iter()
                .filter(|entry| entry["blocking"] == json!(true))
                .collect();
            assert!(blocking.is_empty(), "{target} {length}: {blocking:#?}");
        }
    }
}

/// Uniqueness over members that hold a decimal or a float32, at any depth, is a
/// declared loss in JSON Schema and both Python targets, which compare wire
/// text, while Rust and TypeScript compare by value; a collection of members
/// that hold neither generates everywhere.
#[trace("TC-2167", "FR-100-AC-35")]
#[test]
fn unique_over_members_that_hold_a_decimal_or_float32_is_a_loss_outside_rust_and_typescript() {
    let node = |ir: &mut Value, template: &str, name: &str, extra: Value| {
        let mut node = type_mut(ir, template).clone();
        node["identity"] = json!(format!("ix://agent-ix/verdicts/{name}"));
        node["displayName"] = json!(name);
        node["constraints"] = json!([]);
        for (key, value) in extra.as_object().unwrap() {
            node[key] = value.clone();
        }
        ir["types"].as_array_mut().unwrap().push(node);
    };
    let reference = |name: &str| json!(format!("ix://agent-ix/verdicts/{name}"));
    for (held, scalar, expected_loss) in [
        ("Amount", "decimal", true),
        ("Ratio", "float32", true),
        ("Plain", "string", false),
    ] {
        for shape in ["list", "alias", "map", "member"] {
            let mut ir = verdict_fixture();
            node(&mut ir, "Cap", held, json!({"scalar": scalar}));
            if scalar == "decimal" {
                type_mut(&mut ir, held)["decimal"] = json!({"precision": 10, "scale": 2});
            }
            let mut price = type_mut(&mut ir, "Raw").clone();
            price["identity"] = json!("ix://agent-ix/verdicts/Price");
            price["displayName"] = json!("Price");
            price["fields"][0]["identity"] = json!("ix://agent-ix/verdicts/Price/held");
            price["fields"][0]["name"] = json!("held");
            price["fields"][0]["typeRef"] = reference(held);
            price["fields"] = json!([price["fields"][0].clone()]);
            ir["types"].as_array_mut().unwrap().push(price);
            match shape {
                "list" => {
                    node(
                        &mut ir,
                        "Distinct",
                        "Priced",
                        json!({"items": reference("Price")}),
                    );
                    constraint_entry(&mut ir, "Priced", "Priced", "unique", json!({}));
                }
                "alias" => {
                    node(
                        &mut ir,
                        "Distinct",
                        "Priced",
                        json!({"items": reference("Price")}),
                    );
                    node(
                        &mut ir,
                        "Small",
                        "Rewrapped",
                        json!({"target": reference("Priced")}),
                    );
                    constraint_entry(&mut ir, "Priced", "Priced", "unique", json!({}));
                }
                "map" => {
                    node(
                        &mut ir,
                        "Dictionary",
                        "Table",
                        json!({"values": reference("Price")}),
                    );
                    node(
                        &mut ir,
                        "Distinct",
                        "Priced",
                        json!({"items": reference("Table")}),
                    );
                    constraint_entry(&mut ir, "Priced", "Priced", "unique", json!({}));
                }
                _ => {
                    node(
                        &mut ir,
                        "Distinct",
                        "Priced",
                        json!({"items": reference("Price")}),
                    );
                    let mut field = type_mut(&mut ir, "Raw")["fields"][0].clone();
                    field["identity"] = json!("ix://agent-ix/verdicts/Raw/many");
                    field["name"] = json!("many");
                    field["typeRef"] = reference("Price");
                    field["multiplicity"] =
                        json!({"lower": 0, "upper": 4, "ordered": false, "unique": true});
                    type_mut(&mut ir, "Raw")["fields"]
                        .as_array_mut()
                        .unwrap()
                        .push(field);
                }
            }
            for target in FIVE {
                let found = blocking(&ir, target);
                let lossy = expected_loss && !matches!(target, "rust" | "typescript");
                assert_eq!(
                    found.len(),
                    usize::from(lossy),
                    "{target} {held} {shape}: {found:#?}"
                );
                if lossy {
                    assert_eq!(
                        found[0].0, "agent-ix.compiler.UNDECLARED_LOSS",
                        "{target} {held} {shape}"
                    );
                }
            }
        }
    }
}

/// A `pattern` and a format whose grammar is a pattern both write the one
/// `pattern` member of a schema, so the JSON Schema backend refuses the pair in
/// either order, and two such formats alike.
#[trace("TC-2105", "FR-100-AC-24")]
#[test]
fn the_json_schema_refuses_a_pattern_beside_a_format_that_is_a_pattern() {
    let code = "agent-ix.compiler.UNDECLARED_LOSS";
    let pattern = json!({"regex": "^x", "dialect": "ecma-262"});
    let email = json!({"name": "agent-ix:email"});
    let uri = json!({"name": "agent-ix:uri"});
    let cases = [
        [("pattern", &pattern), ("format", &email)],
        [("format", &email), ("pattern", &pattern)],
        [("format", &email), ("format", &uri)],
    ];
    for (at, pair) in cases.iter().enumerate() {
        let mut ir = verdict_fixture();
        let origin = type_mut(&mut ir, "Label")["origin"].clone();
        for (index, (keyword, operands)) in pair.iter().enumerate() {
            type_mut(&mut ir, "Label")["constraints"]
                .as_array_mut()
                .unwrap()
                .push(json!({
                    "identity": format!("ix://agent-ix/verdicts/constraint/Label/mixed{at}{index}"),
                    "keyword": keyword,
                    "operands": operands,
                    "appliesTo": "ix://agent-ix/verdicts/Tag",
                    "diagnosticCode": "agent-ix.verdicts.TAG_LENGTH",
                    "origin": origin
                }));
        }
        let scratch = tempfile::tempdir().unwrap();
        let diagnostics = generate_diagnostics(&ir, "json-schema", scratch.path());
        assert_eq!(refusals(&diagnostics, code).len(), 1, "case {at}");
    }
}

/// An alias of `target` named `name`, with the constraints `entries` in its own list.
fn add_alias(ir: &mut Value, name: &str, target: &str, entries: &[(&str, Value)]) {
    let mut alias = type_mut(ir, "Small").clone();
    alias["identity"] = json!(format!("ix://agent-ix/verdicts/{name}"));
    alias["displayName"] = json!(name);
    alias["target"] = json!(target);
    alias["constraints"] = json!([]);
    ir["types"].as_array_mut().unwrap().push(alias);
    for (keyword, operands) in entries {
        constraint_entry(ir, name, name, keyword, operands.clone());
    }
}

/// A required member `name` of `owner` typed `type_ref`, with the constraints
/// `entries` in its own list.
fn add_member(ir: &mut Value, owner: &str, name: &str, type_ref: &str, entries: &[(&str, Value)]) {
    let mut field = type_mut(ir, "Raw")["fields"][0].clone();
    let identity = format!("ix://agent-ix/verdicts/{owner}/{name}");
    field["identity"] = json!(identity);
    field["name"] = json!(name);
    field["typeRef"] = json!(type_ref);
    field["constraints"] = Value::Array(
        entries
            .iter()
            .enumerate()
            .map(|(at, (keyword, operands))| {
                json!({
                    "identity": format!("ix://agent-ix/verdicts/constraint/{owner}/{name}/{keyword}{at}"),
                    "keyword": keyword,
                    "operands": operands,
                    "appliesTo": identity,
                    "diagnosticCode": "agent-ix.verdicts.PROBE",
                    "origin": field["origin"].clone()
                })
            })
            .collect(),
    );
    type_mut(ir, owner)["fields"]
        .as_array_mut()
        .unwrap()
        .push(field);
}

fn named(name: &str) -> String {
    format!("ix://agent-ix/verdicts/{name}")
}

/// A member constraint beside a type constraint is enforced by every target:
/// a pattern (a grammar format counts) with a pattern, two formats of different
/// names, an enumeration with an enumeration, a pattern, a format, a length or
/// a numeric bound, and a date or date-time format with a pattern or a length,
/// in a plain, a nullable and a collection member, generate everywhere with no
/// loss diagnostic. A pattern or grammar format beside a length, and a member
/// over a type with no constraint, generate everywhere too.
#[trace(
    "TC-2200",
    "FR-100-AC-36",
    "FR-100-AC-41",
    "FR-100-AC-42",
    "FR-100-AC-43",
    "FR-100-AC-44"
)]
#[test]
fn a_member_constraint_over_a_type_constraint_is_enforced_by_every_target() {
    let pattern = json!({"regex": "z$", "dialect": "ecma-262"});
    let email = json!({"name": "agent-ix:email"});
    let date_time = json!({"name": "agent-ix:date-time"});
    let date = json!({"name": "agent-ix:date"});
    let uri = json!({"name": "agent-ix:uri"});
    let values = |texts: &[&str]| json!({"values": texts});
    let values_of = |list: Value| json!({"values": list});
    type Shape<'a> = (&'a str, &'a str, Vec<(&'a str, Value)>);
    let shapes: Vec<Shape> = vec![
        (
            "alias pattern",
            "Prefixed",
            vec![("pattern", pattern.clone())],
        ),
        (
            "alias format",
            "Mailbox",
            vec![("pattern", pattern.clone())],
        ),
        (
            "format over pattern",
            "Prefixed",
            vec![("format", email.clone())],
        ),
        (
            "alias chain",
            "Chained2",
            vec![("pattern", pattern.clone())],
        ),
        ("no type pattern", "Tag", vec![("pattern", pattern.clone())]),
        (
            "format over format of the same grammar",
            "Mailbox",
            vec![("format", email.clone())],
        ),
        (
            "grammar format over another grammar format",
            "Mailbox",
            vec![("format", uri.clone())],
        ),
        (
            "date-time over date",
            "Day",
            vec![("format", date_time.clone())],
        ),
        (
            "date over date-time",
            "Stamped2",
            vec![("format", date.clone())],
        ),
        (
            "enumValues over enumValues",
            "Choices",
            vec![("enumValues", values(&["b", "c"]))],
        ),
        (
            "by-name pattern over a pattern",
            "Named",
            vec![("pattern", pattern.clone())],
        ),
        (
            "pattern over enumValues",
            "Choices",
            vec![("pattern", json!({"regex": "^[bc]$", "dialect": "ecma-262"}))],
        ),
        (
            "enumValues over pattern",
            "Prefixed",
            vec![("enumValues", values(&["ab", "b"]))],
        ),
        (
            "email over enumValues",
            "Emailed",
            vec![("format", email.clone())],
        ),
        (
            "pattern over date",
            "Day",
            vec![("pattern", pattern.clone())],
        ),
        (
            "length over date",
            "Day",
            vec![("maxLength", json!({"value": 20}))],
        ),
        (
            "enumValues over length",
            "Code",
            vec![("enumValues", values(&["a"]))],
        ),
        (
            "length over enumValues",
            "Choices",
            vec![("maxLength", json!({"value": 9}))],
        ),
        (
            "enumValues over float bound",
            "FloatEnum",
            vec![("max", json!({"value": 10}))],
        ),
        (
            "float enumValues over a bound",
            "Gauge",
            vec![("enumValues", values_of(json!([5, 15])))],
        ),
        (
            "integer enumValues over a bound",
            "Small",
            vec![("enumValues", values(&["5", "60"]))],
        ),
        (
            "integer bound over enumValues",
            "IntEnum",
            vec![("min", json!({"value": "3"}))],
        ),
        (
            "length over length",
            "Code",
            vec![("maxLength", json!({"value": 2}))],
        ),
        (
            "pattern over length",
            "Code",
            vec![("pattern", pattern.clone())],
        ),
        (
            "grammar format over length",
            "Code",
            vec![("format", email.clone())],
        ),
        (
            "length over pattern",
            "Prefixed",
            vec![("minLength", json!({"value": 2}))],
        ),
        (
            "length over grammar format",
            "Mailbox",
            vec![("minLength", json!({"value": 2}))],
        ),
    ];
    for (shape, type_name, entries) in shapes {
        for variant in ["plain", "nullable", "collection"] {
            let mut ir = verdict_fixture();
            add_alias(&mut ir, "Chained2", &named("Prefixed"), &[]);
            add_alias(
                &mut ir,
                "Stamped2",
                &named("Text"),
                &[("format", date_time.clone())],
            );
            add_alias(&mut ir, "Named", &named("Text"), &[]);
            add_alias(
                &mut ir,
                "FloatEnum",
                "ix://filament/native/Float64",
                &[("enumValues", values_of(json!([1, 5, 20])))],
            );
            add_alias(
                &mut ir,
                "IntEnum",
                "ix://filament/native/Integer",
                &[("enumValues", values(&["1", "5", "20"]))],
            );
            constraint_entry(
                &mut ir,
                "Prefixed",
                "Named",
                "pattern",
                json!({"regex": "^a", "dialect": "ecma-262"}),
            );
            add_member(&mut ir, "Raw", "restated", &named(type_name), &entries);
            let field = type_mut(&mut ir, "Raw")["fields"]
                .as_array_mut()
                .unwrap()
                .last_mut()
                .unwrap();
            match variant {
                "nullable" => field["nullable"] = json!(true),
                "collection" => {
                    field["multiplicity"] =
                        json!({"lower": 0, "upper": 3, "ordered": false, "unique": false})
                }
                _ => {}
            }
            for target in FIVE {
                let found = blocking(&ir, target);
                assert!(found.is_empty(), "{target} {shape} {variant}: {found:#?}");
            }
        }
    }
}

/// A document with a decimal scalar that states an enumeration.
fn decimal_enum_document() -> Value {
    let mut ir = verdict_fixture();
    let mut cash = type_mut(&mut ir, "Text").clone();
    cash["identity"] = json!(named("Cash"));
    cash["displayName"] = json!("Cash");
    cash["scalar"] = json!("decimal");
    cash["decimal"] = json!({"precision": 10, "scale": 2});
    cash["constraints"] = json!([]);
    ir["types"].as_array_mut().unwrap().push(cash);
    constraint_entry(
        &mut ir,
        "Cash",
        "Cash",
        "enumValues",
        json!({"values": ["1.5", "2.5"]}),
    );
    ir
}

/// A decimal member that states a restriction its type's chain states beside
/// is the one pair that stays a declared loss, reported once for the member in
/// the JSON Schema backend and both Python targets, while Rust and TypeScript
/// generate and enforce both.
#[trace("TC-2200", "FR-100-AC-48")]
#[test]
fn a_decimal_member_restating_its_type_is_one_loss_for_the_member() {
    let mut ir = decimal_enum_document();
    add_member(
        &mut ir,
        "Raw",
        "cash",
        &named("Cash"),
        &[("enumValues", json!({"values": ["2.5", "3.5"]}))],
    );
    for target in FIVE {
        let found = blocking(&ir, target);
        if matches!(target, "rust" | "typescript") {
            assert!(found.is_empty(), "{target}: {found:#?}");
        } else {
            assert_eq!(found.len(), 1, "{target}: {found:#?}");
            assert_eq!(found[0].0, "agent-ix.compiler.UNDECLARED_LOSS");
            assert!(found[0]
                .1
                .contains("the member's enumValues with the type's enumValues"));
        }
    }
}

/// An integer member whose own restrictions and whose type's are written in
/// different wire forms (a safe number beside a wide interval string) has no
/// value that satisfies both, so the pair is one declared loss for the member
/// in the JSON Schema backend and both Python targets, whichever side is wide.
#[trace("TC-2200", "FR-100-AC-51")]
#[test]
fn an_integer_member_restating_its_type_in_another_wire_form_is_one_loss() {
    let values = |texts: &[&str]| json!({"values": texts});
    let wide = [
        ("min", json!({"value": "0"})),
        ("max", json!({"value": "18446744073709551615"})),
    ];
    for (name, type_entries, member_entries) in [
        (
            "enumerated type, wide member",
            vec![("enumValues", values(&["1", "5"]))],
            wide.to_vec(),
        ),
        (
            "wide type, enumerated member",
            wide.to_vec(),
            vec![("enumValues", values(&["5", "7"]))],
        ),
    ] {
        let mut ir = verdict_fixture();
        add_alias(
            &mut ir,
            "WireType",
            "ix://filament/native/Integer",
            &type_entries,
        );
        add_member(&mut ir, "Raw", "count", &named("WireType"), &member_entries);
        for target in FIVE {
            let found = blocking(&ir, target);
            if matches!(target, "rust" | "typescript") {
                assert!(found.is_empty(), "{name} {target}: {found:#?}");
            } else {
                assert_eq!(found.len(), 1, "{name} {target}: {found:#?}");
                assert_eq!(found[0].0, "agent-ix.compiler.UNDECLARED_LOSS");
            }
        }
    }
}

/// The constructor of each Python profile refuses a value that breaks a
/// restriction its member states beside its type's, as validating a document
/// does: a keyword argument in both profiles, a positional argument in the
/// dataclass.
#[trace("TC-2210", "FR-156-AC-41")]
#[test]
fn the_python_constructors_refuse_a_value_that_breaks_a_restated_restriction() {
    let mut ir = verdict_fixture();
    let mut solo = type_mut(&mut ir, "Raw").clone();
    solo["fields"] = json!([]);
    solo["constraints"] = json!([]);
    solo["identity"] = json!(named("Solo"));
    solo["displayName"] = json!("Solo");
    ir["types"].as_array_mut().unwrap().push(solo);
    add_member(
        &mut ir,
        "Solo",
        "restated",
        &named("Prefixed"),
        &[("pattern", json!({"regex": "z$", "dialect": "ecma-262"}))],
    );
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let got = run_python(&ir, target, "restated-constructor", scratch.path());
        assert_eq!(answer(&got, "keyword-good"), "accepted", "{target}");
        assert_eq!(answer(&got, "keyword-bad"), "refused", "{target}");
        assert_eq!(
            answer(&got, "validated-bad"),
            "restated_constraint_violated",
            "{target}"
        );
        if target == "python-dataclass" {
            assert_eq!(answer(&got, "positional-good"), "accepted", "{target}");
            assert_eq!(answer(&got, "positional-bad"), "refused", "{target}");
        }
    }
}

/// A member typed by an integer alias whose chain states an enumeration, with
/// no restriction of its own, writes the enumeration as numbers whatever the
/// number of aliases between: a Rust crate cannot yet hold two or more
/// (PLAT-2332), so the longer chains are decided here on the JSON Schema.
#[trace("TC-2212", "FR-100-AC-50")]
#[test]
fn a_member_of_an_integer_enumeration_chain_writes_the_enumeration_in_json_schema() {
    let mut ir = verdict_fixture();
    add_alias(
        &mut ir,
        "IntChain1",
        "ix://filament/native/Integer",
        &[("enumValues", json!({"values": ["1", "5"]}))],
    );
    add_alias(&mut ir, "IntChain2", &named("IntChain1"), &[]);
    add_alias(&mut ir, "IntChain3", &named("IntChain2"), &[]);
    for hops in 1..=3 {
        add_member(
            &mut ir,
            "Raw",
            &format!("hops{hops}"),
            &named(&format!("IntChain{hops}")),
            &[],
        );
    }
    let scratch = tempfile::tempdir().unwrap();
    let (out, _) = generate(&ir, "json-schema", scratch.path());
    let schema: Value = serde_json::from_slice(&fs::read(out.join("Raw.json")).unwrap()).unwrap();
    for hops in 1..=3 {
        let property = &schema["properties"][format!("hops{hops}")];
        assert_eq!(property["type"], json!("integer"), "{hops} hops");
        assert_eq!(property["enum"], json!([1, 5]), "{hops} hops");
    }
}

/// The generated Python models of a member that restates its type carry its own
/// restrictions in an emitted validator, and a member whose restriction one
/// schema object holds beside its type's carries none.
#[trace("TC-2210", "FR-156-AC-40")]
#[test]
fn the_python_models_carry_a_restating_member_in_an_emitted_validator() {
    let mut ir = verdict_fixture();
    add_member(
        &mut ir,
        "Raw",
        "restated",
        &named("Prefixed"),
        &[("pattern", json!({"regex": "z$", "dialect": "ecma-262"}))],
    );
    add_member(
        &mut ir,
        "Raw",
        "longer",
        &named("Prefixed"),
        &[("maxLength", json!({"value": 9}))],
    );
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let (out, _) = generate(&ir, target, scratch.path());
        let source = fs::read_to_string(out.join("Raw.py")).unwrap();
        assert!(source.contains("def _semantic_restated("), "{target}");
        assert!(
            source.contains(
                "seen.get('restated', seen.get('restated')), ('schema', {'pattern': 'z\\\\Z'})"
            ),
            "{target}: the member's pattern ends at the end of the text"
        );
        assert!(!source.contains("seen.get('longer'"), "{target}");
    }
}

/// A member inherited from a supertype is reported once, at the type that
/// declares it, not once per subtype.
#[trace("TC-2200", "FR-100-AC-46")]
#[test]
fn an_inherited_member_that_restates_a_decimal_is_reported_once() {
    let mut ir = decimal_enum_document();
    add_member(
        &mut ir,
        "Tagged",
        "cash",
        &named("Cash"),
        &[("enumValues", json!({"values": ["2.5", "3.5"]}))],
    );
    for target in ["json-schema", "python-pydantic-v2", "python-dataclass"] {
        let found = blocking(&ir, target);
        assert_eq!(found.len(), 1, "{target}: {found:#?}");
    }
}

/// A declared default is held to a date-time bound by every fraction digit: a
/// default that equals an exclusive minimum after its trailing zeros, or sorts
/// below it past the eighteenth digit, is refused by Rust and TypeScript, and
/// one that sorts above it only past the eighteenth digit generates.
#[trace("TC-2202", "FR-100-AC-39")]
#[test]
fn a_default_is_held_to_a_date_time_bound_by_every_fraction_digit() {
    let at = |digits: &str| format!("2024-01-01T00:00:00.{digits}Z");
    for (digits, refused) in [
        ("12345678901234567891", false),
        ("12345678901234567890", true),
        ("1234567890123456780", true),
    ] {
        let mut ir = verdict_fixture();
        add_alias(
            &mut ir,
            "Later",
            &named("Moment"),
            &[("exclusiveMin", json!({"value": at("1234567890123456789")}))],
        );
        let ir = with_default(ir, "later", &named("Later"), json!(at(digits)));
        for target in ["rust", "typescript"] {
            let found = blocking(&ir, target);
            assert_eq!(
                found.len(),
                usize::from(refused),
                "{target} {digits}: {found:#?}"
            );
            if refused {
                assert_eq!(
                    found[0].0, "agent-ix.rust-backend.UNREPRESENTABLE_DEFAULT_VALUE",
                    "{target} {digits}"
                );
            }
        }
    }
}

/// A map whose `keys` type carries a constraint, in its own list, in a list that
/// names it, through an alias chain or on a scalar, is refused once by every
/// target, with one code at the pointer of the map's `keys`; a map whose key
/// type carries none generates in every target.
#[trace("TC-2203", "FR-100-AC-40", "FR-066-AC-43", "FR-054-AC-29")]
#[test]
fn a_map_whose_key_type_carries_a_constraint_is_refused_alike_by_every_target() {
    let code = "agent-ix.compiler.UNSUPPORTED_MAP_KEY";
    for (shape, refused) in [
        ("own list", true),
        ("named list", true),
        ("alias chain", true),
        ("scalar", true),
        ("plain alias", false),
        ("native", false),
    ] {
        let mut ir = verdict_fixture();
        let own = [("maxLength", json!({"value": 3}))];
        let narrow: &[(&str, Value)] = if shape == "own list" || shape == "alias chain" {
            &own
        } else {
            &[]
        };
        add_alias(&mut ir, "Narrow", &named("Text"), narrow);
        add_alias(&mut ir, "Rewrapped", &named("Narrow"), &[]);
        let keys = match shape {
            "own list" | "named list" => named("Narrow"),
            "alias chain" | "plain alias" => named("Rewrapped"),
            "scalar" => named("Cap"),
            _ => "ix://filament/native/String".to_owned(),
        };
        if shape == "named list" {
            constraint_entry(&mut ir, "Loose", "Narrow", "maxLength", json!({"value": 3}));
        }
        type_mut(&mut ir, "Dictionary")["keys"] = json!(keys);
        let mut sites = Vec::new();
        for target in FIVE {
            let found = blocking(&ir, target);
            assert_eq!(
                found.len(),
                usize::from(refused),
                "{target} {shape}: {found:#?}"
            );
            if refused {
                assert_eq!(found[0].0, code, "{target} {shape}");
                sites.push(found[0].1.split(':').next().unwrap().to_owned());
            }
        }
        if refused {
            let at = ir["types"]
                .as_array()
                .unwrap()
                .iter()
                .position(|node| node["displayName"] == "Dictionary")
                .unwrap();
            assert_eq!(sites, vec![format!("/ir/types/{at}/keys"); 5], "{shape}");
        }
    }
}

/// The validator of an enumeration document root holds the restrictions stated
/// beside the values and not the values, which the profile's own enumeration
/// check refuses with its own error, and an enumeration with only the implied
/// safe-integer range gets none.
#[trace("TC-2258", "FR-156-AC-51")]
#[test]
fn an_enumeration_root_validator_holds_only_the_restrictions_beside_the_values() {
    let ir = verdict_fixture();
    for target in ["python-pydantic-v2", "python-dataclass"] {
        let scratch = tempfile::tempdir().unwrap();
        let (out, _) = generate(&ir, target, scratch.path());
        let read = |name: &str| fs::read_to_string(out.join(format!("{name}.py"))).unwrap();
        let held = read("CeStrEnumLength3");
        assert!(held.contains("'maxLength': 2"), "{target}: {held}");
        assert!(
            held.contains("('schema', {'maxLength': 2})"),
            "{target}: {held}"
        );
        for plain in ["IEnum", "RcInt1", "CeIntEnumBound1", "RxIntEnumMin"] {
            let source = read(plain);
            assert!(
                !source.contains("__get_pydantic_core_schema__"),
                "{target} {plain}: {source}"
            );
        }
        let bounded = read("CeIntEnumBound3");
        assert!(
            bounded.contains("('schema', {'maximum': 10})"),
            "{target}: {bounded}"
        );
    }
}
/// A map keyed by a declared `uuid` scalar, a declared `duration` scalar or a
/// constrained `bytes` scalar is refused once by every target with
/// `INVALID_MAP_KEY`.
#[trace("TC-2224", "FR-068-AC-56")]
#[test]
fn a_map_keyed_by_no_scalar_key_type_is_refused_alike_by_every_target() {
    let code = "agent-ix.semantic-ir.INVALID_MAP_KEY";
    for (shape, scalar) in [
        ("uuid scalar", Some("uuid")),
        ("duration scalar", Some("duration")),
        ("constrained bytes scalar", None),
    ] {
        let mut ir = verdict_fixture();
        let keys = match scalar {
            Some(scalar) => {
                let mut key = type_mut(&mut ir, "Text").clone();
                key["identity"] = json!("ix://agent-ix/verdicts/Keyed");
                key["displayName"] = json!("Keyed");
                key["scalar"] = json!(scalar);
                ir["types"].as_array_mut().unwrap().push(key);
                named("Keyed")
            }
            None => named("ShortBytes"),
        };
        type_mut(&mut ir, "Dictionary")["keys"] = json!(keys);
        for target in FIVE {
            let scratch = tempfile::tempdir().unwrap();
            let diagnostics = generate_diagnostics(&ir, target, scratch.path());
            let found = refusals(&diagnostics, code);
            assert_eq!(found.len(), 1, "{target} {shape}: {diagnostics:#?}");
            let blocked = diagnostics
                .iter()
                .filter(|entry| entry["blocking"] == json!(true));
            assert_eq!(blocked.count(), 1, "{target} {shape}: {diagnostics:#?}");
        }
    }
}

const STATE_BASE: &str = "ix://agent-ix/orders/SM-001";
const STATE_CHILD: &str = "ix://agent-ix/orders/SM-002";
const ORDER_STATUS: &str = "ix://agent-ix/orders/EN-001";

fn state_field_document() -> Value {
    let mut ir = constructs_with_inheritance();
    let machine = node_mut(&mut ir, STATE_BASE);
    machine["abstract"] = json!(true);
    let origin = machine["origin"].clone();
    machine["states"].as_array_mut().unwrap().push(json!({
        "identity": format!("{STATE_BASE}/draft"), "name": "draft", "origin": origin
    }));
    machine["transitions"][0]["from"] = json!(format!("{STATE_BASE}/draft"));
    machine["transitions"][0]["to"] = json!(format!("{STATE_BASE}/placed"));
    let fields = machine["fields"].as_array_mut().unwrap();
    fields.retain(|field| field["name"] == "current");
    fields[0]["subsets"] = json!([format!("{STATE_BASE}/allowed")]);
    fields.push(json!({
        "identity": format!("{STATE_BASE}/allowed"), "name": "allowed", "typeRef": ORDER_STATUS,
        "presence": "required", "nullable": false, "defaultKind": "none", "extensions": [],
        "origin": origin, "multiplicity": {"lower": 0, "ordered": false, "unique": false}
    }));
    let machine = node_mut(&mut ir, STATE_CHILD);
    machine["stateField"] = json!(format!("{STATE_BASE}/current"));
    machine["transitions"][0]["trigger"] = json!(format!("{STATE_CHILD}/cancel"));
    ir
}

const RUST_STATE_FIELD: &str = r#"//! Exercises the checked mutation of the generated machine.
use agent_ix_orders::types::child_lifecycle::{ChildLifecycle as Machine, ChildLifecycleTrigger as Trigger};
use agent_ix_orders::OrderStatus as State;
use serde_json::json;

fn snapshot(state: &str, allowed: &[&str]) -> Machine {
    serde_json::from_value(json!({"current": state, "allowed": allowed})).unwrap()
}

fn code(result: Result<(), agent_ix_orders::support::ValidationError>, expected: &str) {
    assert!(result.unwrap_err().to_string().contains(expected), "{expected}");
}

fn main() {
    let mut succeeds = snapshot("draft", &["draft", "placed"]);
    assert_eq!(succeeds.current(), &State::Draft);
    succeeds.try_transition(Trigger::Advance, State::Placed, |_| true).unwrap();
    assert_eq!(succeeds.current(), &State::Placed);
    code(succeeds.try_transition(Trigger::Advance, State::Placed, |_| true), "TRANSITION_NOT_DECLARED");
    assert_eq!(succeeds.current(), &State::Placed);

    let mut restricted = snapshot("draft", &["draft"]);
    code(restricted.try_transition(Trigger::Advance, State::Placed, |_| true), "SUBSET_VIOLATION");
    assert_eq!(restricted.current(), &State::Draft);

    let mut fails = snapshot("draft", &["draft", "placed"]);
    for (trigger, to, guard) in [
        (Trigger::Cancel, State::Placed, true),
        (Trigger::Advance, State::Shipped, true),
        (Trigger::Advance, State::Placed, false),
    ] {
        code(fails.try_transition(trigger, to, |_| guard), "TRANSITION_NOT_DECLARED");
        assert_eq!(fails.current(), &State::Draft);
    }
    println!("mutation ok");
}
"#;

const RUST_STATE_SNAPSHOT: &str = r#"//! Admits standalone snapshots through the generated Serde and Rust APIs.
use agent_ix_orders::types::child_lifecycle::ChildLifecycle as Machine;
use agent_ix_orders::OrderStatus;
use serde_json::json;

fn main() {
    for (name, input) in [
        ("nonterminal", json!({"current":"draft","allowed":["draft"]})),
        ("terminal", json!({"current":"shipped","allowed":["shipped"]})),
        ("absent", json!({"allowed":["draft"]})),
        ("null", json!({"current":null,"allowed":["draft"]})),
        ("unknown", json!({"current":"lost","allowed":["draft"]})),
    ] {
        let snapshot = serde_json::from_value::<Machine>(input.clone());
        if let Ok(value) = &snapshot {
            assert_eq!(serde_json::to_value(value).unwrap(), input);
        }
        println!("{name} {}", if snapshot.is_ok() { "ok" } else { "refused" });
    }
    assert_eq!(Machine::try_new(OrderStatus::Shipped, vec![OrderStatus::Shipped]).unwrap().current(), &OrderStatus::Shipped);
}
"#;

#[trace("TC-2395", "FR-156-AC-48")]
#[test]
fn state_field_mutation_uses_the_actual_receiver_and_preserves_it_on_refusal() {
    let scratch = tempfile::tempdir().unwrap();
    let ir = state_field_document();
    accepted(&run_rust(&ir, RUST_STATE_FIELD, scratch.path()), "mutation");
    let root = scratch.path().join("rust");
    for (name, statement, reason) in [
        (
            "direct",
            "value.current = OrderStatus::Draft;",
            "error[E0616]",
        ),
        (
            "borrow",
            "let _: &mut OrderStatus = value.current();",
            "types differ in mutability",
        ),
    ] {
        let probe = format!(
            "//! This consumer deliberately crosses the state-field boundary.\nuse agent_ix_orders::{{ChildLifecycle, OrderStatus}}; fn probe(value: &mut ChildLifecycle) {{ {statement} }} fn main() {{}}"
        );
        fs::write(root.join(format!("examples/{name}.rs")), probe).unwrap();
        let build = Command::new(env!("CARGO"))
            .args(["check", "--offline", "-j", "4", "--example", name])
            .current_dir(&root)
            .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc"))
            .env("CARGO_TARGET_DIR", scratch.path().join("target"))
            .output()
            .unwrap();
        assert!(!build.status.success());
        let diagnostic = String::from_utf8_lossy(&build.stderr);
        assert!(
            diagnostic.contains(reason) && diagnostic.contains("current"),
            "{diagnostic}"
        );
    }
}

#[trace("TC-2395", "FR-156-AC-48")]
#[test]
fn state_field_getter_and_frame_method_cannot_share_a_rust_name() {
    let scratch = tempfile::tempdir().unwrap();
    let mut ir = document(CONSTRUCTS);
    node_mut(&mut ir, ORDER_STATUS)["variants"]
        .as_array_mut()
        .unwrap()
        .retain(|variant| matches!(variant["name"].as_str(), Some("placed" | "shipped")));
    let machine = node_mut(&mut ir, STATE_BASE);
    let field_id = format!("{STATE_BASE}/check_advance_frame");
    machine["fields"][0]["name"] = json!("check_advance_frame");
    machine["fields"][0]["identity"] = json!(field_id);
    machine["operations"][0]["frame"]["modifies"] = json!([field_id]);
    let (root, _) = generate(&ir, "rust", &scratch.path().join("no-getter"));
    let source = fs::read_to_string(root.join("src/types/order_lifecycle.rs")).unwrap();
    assert_eq!(source.matches("pub fn check_advance_frame").count(), 1);

    node_mut(&mut ir, STATE_BASE)["stateField"] = json!(field_id);
    let blocked = scratch.path().join("blocked");
    let diagnostics = generate_diagnostics(&ir, "rust", &blocked);
    let collision = refusals(&diagnostics, "agent-ix.rust-backend.NAME_COLLISION");
    assert_eq!(collision.len(), 1, "{diagnostics:#?}");
    let message = collision[0]["message"].as_str().unwrap();
    assert!(
        message.contains(&field_id) && message.contains(&format!("{STATE_BASE}/advance")),
        "{message}"
    );
    assert!(!blocked.join("rust/src/types/order_lifecycle.rs").exists());
}

fn state_snapshot_cases() -> [(bool, Value); 5] {
    [
        (true, json!({"current":"draft","allowed":["draft"]})),
        (true, json!({"current":"shipped","allowed":["shipped"]})),
        (false, json!({"allowed":["draft"]})),
        (false, json!({"current":null,"allowed":["draft"]})),
        (false, json!({"current":"lost","allowed":["draft"]})),
    ]
}

fn assert_snapshot_answers(answers: &[String]) {
    for name in ["nonterminal", "terminal"] {
        accepted(answers, name);
    }
    for name in ["absent", "null", "unknown"] {
        assert_eq!(answer(answers, name), "refused");
    }
}

#[trace("TC-2394", "FR-156-AC-52")]
#[test]
fn state_field_snapshot_admission_in_every_target() {
    let scratch = tempfile::tempdir().unwrap();
    let ir = state_field_document();
    assert_snapshot_answers(&run_rust(
        &ir,
        RUST_STATE_SNAPSHOT,
        &scratch.path().join("serde"),
    ));
    assert_snapshot_answers(&run_typescript(
        &ir,
        "bound-snapshot",
        &scratch.path().join("ts"),
    ));
    for target in ["python-pydantic-v2", "python-dataclass"] {
        assert_snapshot_answers(&run_python(
            &ir,
            target,
            "bound-snapshot",
            &scratch.path().join(target),
        ));
    }
    let (out, _) = generate(&ir, "json-schema", &scratch.path().join("schema"));
    let read = |file: &Path| serde_json::from_slice::<Value>(&fs::read(file).unwrap()).unwrap();
    let mut registry = jsonschema::Registry::new();
    for file in walk(&out)
        .iter()
        .filter(|file| file.extension().is_some_and(|ext| ext == "json"))
    {
        let schema = read(file);
        if let Some(identity) = schema["$id"].as_str().map(str::to_owned) {
            registry = registry
                .add(
                    identity,
                    jsonschema::Draft::Draft202012.create_resource(schema),
                )
                .unwrap();
        }
    }
    let registry = registry.prepare().unwrap();
    let schema = read(&out.join("ChildLifecycle.json"));
    let validator = jsonschema::draft202012::options()
        .with_registry(&registry)
        .build(&schema)
        .unwrap();
    for (expected, instance) in state_snapshot_cases() {
        assert_eq!(validator.is_valid(&instance), expected, "{instance}");
    }
}

#[trace("TC-2396", "FR-142-AC-8", "FR-156-AC-49", "FR-156-AC-50")]
#[test]
fn state_field_transition_advisories_follow_concrete_receiver_coverage() {
    let scratch = tempfile::tempdir().unwrap();
    let ir = state_field_document();
    let transitions = |manifest: &Value| {
        advisories(manifest)
            .into_iter()
            .filter(|msg| msg.contains("carries transitions"))
            .collect::<Vec<_>>()
    };
    let (_, checked) = generate(&ir, "rust", &scratch.path().join("checked"));
    assert!(transitions(&checked).is_empty());
    assert!(advisories(&checked)
        .iter()
        .any(|msg| msg.contains("carries guards")));
    for target in [
        "typescript",
        "json-schema",
        "python-pydantic-v2",
        "python-dataclass",
    ] {
        let (_, manifest) = generate(&ir, target, &scratch.path().join(target));
        assert_eq!(transitions(&manifest).len(), 1, "{target}");
    }

    let expected_pointer = |ir: &Value| {
        let index = ir["types"]
            .as_array()
            .unwrap()
            .iter()
            .position(|node| node["identity"] == STATE_BASE)
            .unwrap();
        format!("/ir/types/{index}/transitions/0:")
    };
    let mut mixed = ir.clone();
    let mut other = node_mut(&mut mixed, STATE_CHILD).clone();
    let members = other.as_object_mut().unwrap();
    for name in [
        "stateField",
        "states",
        "transitions",
        "operations",
        "clauses",
    ] {
        members.remove(name);
    }
    other["identity"] = json!("ix://agent-ix/orders/SM-003");
    other["displayName"] = json!("UnboundLifecycle");
    other["states"] = json!([]);
    other["transitions"] = json!([]);
    other["operations"] = json!([{
        "identity":"ix://agent-ix/orders/SM-003/check",
        "name":"check", "origin":other["origin"], "params":[], "pre":[], "post":[]
    }]);
    mixed["types"].as_array_mut().unwrap().push(other);
    let (_, manifest) = generate(&mixed, "rust", &scratch.path().join("mixed"));
    let remaining = transitions(&manifest);
    assert_eq!(remaining.len(), 1);
    assert!(
        remaining[0].starts_with(&expected_pointer(&mixed)),
        "{remaining:?}"
    );

    let mut with_orphan = ir.clone();
    let base = node_mut(&mut with_orphan, STATE_BASE);
    let machine = |id, name, abstract_type| {
        json!({
            "identity": id, "displayName": name, "kind": base["kind"],
            "roles": base["roles"], "origin": base["origin"], "unknownPolicy": "reject",
            "abstract": abstract_type, "constraints": [], "extensions": [],
            "states": [{"identity": format!("{id}/stopped"), "name": "stopped", "origin": base["origin"]}],
            "operations": [{"identity": format!("{id}/stop"), "name": "stop", "origin": base["origin"], "params": [], "pre": [], "post": []}],
            "transitions": [{"identity": format!("{id}/transition0"), "from": format!("{id}/stopped"), "to": format!("{id}/stopped"), "trigger": format!("{id}/stop"), "emits": [], "origin": base["origin"]}]
        })
    };
    let callable = machine("ix://agent-ix/orders/SM-004", "CallableLifecycle", false);
    let orphan = machine("ix://agent-ix/orders/SM-005", "AbstractLifecycle", true);
    let callable_at = with_orphan["types"].as_array().unwrap().len();
    with_orphan["types"].as_array_mut().unwrap().push(callable);
    let (_, manifest) = generate(&with_orphan, "rust", &scratch.path().join("callable-only"));
    let remaining = transitions(&manifest);
    assert_eq!(remaining.len(), 1);
    assert!(
        remaining[0].starts_with(&format!("/ir/types/{callable_at}/transitions/0:")),
        "{remaining:?}"
    );
    assert!(
        remaining[0].contains("CallableLifecycle::check_transition"),
        "{remaining:?}"
    );

    with_orphan["types"].as_array_mut().unwrap().push(orphan);
    let (_, manifest) = generate(&with_orphan, "rust", &scratch.path().join("abstract"));
    let remaining = transitions(&manifest);
    assert_eq!(remaining.len(), 1);
    assert!(
        remaining[0].starts_with(&format!("/ir/types/{}/transitions/0:", callable_at + 1))
            && !remaining[0].contains("generated check"),
        "{remaining:?}"
    );
}

fn reader_bundle(ir: &Value) -> agent_ix_semantic_ir::json::Json {
    agent_ix_semantic_ir::json::parse(&json!({"ir": ir}).to_string()).unwrap()
}

#[trace("TC-2390", "FR-141-AC-12", "FR-141-AC-13")]
#[test]
fn state_field_reader_and_schema_admit_the_binding_and_refuse_incompatible_forms() {
    use agent_ix_semantic_ir::{decide, ResultState};

    let bound = state_field_document();
    let check = |value: &Value| decide(&reader_bundle(value));
    let admitted = |value: &Value| {
        let report = check(value);
        assert_eq!(
            report.result_state,
            ResultState::Success,
            "{:?}",
            report.diagnostics
        );
    };
    let refused = |value: &Value, code: &str| {
        let report = check(value);
        assert!(
            report
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code.ends_with(code)
                    && diagnostic.pointer.ends_with("/stateField")),
            "expected {code}, got {:?}",
            report.diagnostics
        );
    };
    admitted(&bound);
    let mut unbound = bound.clone();
    node_mut(&mut unbound, STATE_CHILD)
        .as_object_mut()
        .unwrap()
        .remove("stateField");
    admitted(&unbound);

    type Edit = fn(&mut Value);
    let cases: [(&str, Edit); 16] = [
        ("UNRESOLVED_CONSTRUCT_REF", |ir| {
            node_mut(ir, STATE_CHILD)["stateField"] = json!(format!("{STATE_BASE}/missing"))
        }),
        ("UNRESOLVED_CONSTRUCT_REF", |ir| {
            node_mut(ir, STATE_CHILD)["stateField"] = json!(format!("{STATE_BASE}/advance"))
        }),
        ("UNRESOLVED_CONSTRUCT_REF", |ir| {
            let mut field = node_mut(ir, STATE_BASE)["fields"][0].clone();
            field["identity"] = json!(format!("{STATE_CHILD}/current"));
            field["redefines"] = json!(format!("{STATE_BASE}/current"));
            node_mut(ir, STATE_CHILD)["fields"] = json!([field]);
        }),
        ("INVALID_STATE_FIELD", |ir| {
            let field = &mut node_mut(ir, STATE_BASE)["fields"][0];
            field["presence"] = json!("optional");
            field["multiplicity"]["lower"] = json!(0);
        }),
        ("INVALID_STATE_FIELD", |ir| {
            node_mut(ir, STATE_BASE)["fields"][0]["nullable"] = json!(true)
        }),
        ("INVALID_STATE_FIELD", |ir| {
            node_mut(ir, STATE_BASE)["fields"][0]["multiplicity"]["upper"] = json!(2)
        }),
        ("INVALID_STATE_FIELD", |ir| {
            let kind = node_mut(ir, STATE_CHILD)["kind"].clone();
            ir["constructs"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|entry| entry["kind"] == kind)
                .unwrap()["construct"]["members"]["identityFields"] = json!("optional");
            node_mut(ir, STATE_CHILD)["identityFields"] = json!([format!("{STATE_BASE}/current")]);
        }),
        ("INVALID_STATE_FIELD", |ir| {
            node_mut(ir, STATE_BASE)["fields"][0]["typeRef"] = json!("ix://agent-ix/orders/String")
        }),
        ("INVALID_STATE_FIELD", |ir| {
            node_mut(ir, ORDER_STATUS)["unknownPolicy"] = json!("surface")
        }),
        ("INVALID_STATE_FIELD", |ir| {
            node_mut(ir, ORDER_STATUS)["variants"][0]["payloadType"] =
                json!("ix://agent-ix/orders/String")
        }),
        ("INVALID_STATE_FIELD", |ir| {
            node_mut(ir, ORDER_STATUS)["variants"]
                .as_array_mut()
                .unwrap()
                .pop();
        }),
        ("INVALID_STATE_FIELD", |ir| {
            node_mut(ir, ORDER_STATUS)["variants"][0]["name"] = json!("unlisted")
        }),
        ("INVALID_STATE_FIELD", |ir| {
            node_mut(ir, ORDER_STATUS)["variants"][0]["name"] = json!("placed")
        }),
        ("SCHEMA_VIOLATION", |ir| {
            node_mut(ir, STATE_CHILD)["stateField"] = json!(7)
        }),
        ("SCHEMA_VIOLATION", |ir| {
            node_mut(ir, STATE_CHILD)["abstract"] = json!(true)
        }),
        ("SCHEMA_VIOLATION", |ir| {
            let kind = node_mut(ir, STATE_CHILD)["kind"].clone();
            ir["constructs"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|entry| entry["kind"] == kind)
                .unwrap()["construct"]["immutable"] = json!(true);
        }),
    ];
    for (code, edit) in cases {
        let mut changed = bound.clone();
        edit(&mut changed);
        refused(&changed, code);
    }
    let mut scalar_state = bound.clone();
    node_mut(&mut scalar_state, STATE_BASE)["fields"][0]["typeRef"] =
        json!("ix://agent-ix/orders/String");
    let report = check(&scalar_state);
    let message = report
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.code.ends_with("INVALID_STATE_FIELD"))
        .map(|diagnostic| diagnostic.message.clone())
        .expect("a scalar state field is refused");
    assert!(
        message.contains(STATE_BASE)
            && message.contains("ix://agent-ix/orders/String")
            && message.contains("closed enumeration")
            && message.contains("one-to-one"),
        "{message}"
    );
    let mut defaulted = bound.clone();
    let field = &mut node_mut(&mut defaulted, STATE_BASE)["fields"][0];
    field["defaultKind"] = json!("semantic");
    field["defaultValue"] = json!("draft");
    refused(&defaulted, "INVALID_STATE_FIELD");
    node_mut(&mut defaulted, STATE_CHILD)
        .as_object_mut()
        .unwrap()
        .remove("stateField");
    admitted(&defaulted);

    let common: Value = serde_json::from_str(include_str!(
        "../../../schema/semantic/v2/common.schema.json"
    ))
    .unwrap();
    let root: Value = serde_json::from_str(include_str!(
        "../../../schema/semantic/v2/semantic-ir.schema.json"
    ))
    .unwrap();
    let identity = common["$id"].as_str().unwrap().to_owned();
    let registry = jsonschema::Registry::new()
        .add(
            identity,
            jsonschema::Draft::Draft202012.create_resource(common),
        )
        .unwrap()
        .prepare()
        .unwrap();
    let make = |schema| {
        jsonschema::draft202012::options()
            .with_registry(&registry)
            .build(schema)
            .unwrap()
    };
    let current = make(&root);
    assert!(current.is_valid(&bound));
    assert!(current.is_valid(&unbound));
    for field in [json!(false), json!("not-an-identity")] {
        let mut invalid = bound.clone();
        node_mut(&mut invalid, STATE_CHILD)["stateField"] = field;
        assert!(!current.is_valid(&invalid));
        refused(&invalid, "SCHEMA_VIOLATION");
    }
    let mut old_schema = root.clone();
    old_schema["$defs"]["typeDefinition"]["properties"]
        .as_object_mut()
        .unwrap()
        .remove("stateField");
    let old = make(&old_schema);
    assert!(old.is_valid(&unbound));
    assert!(!old.is_valid(&bound));

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(BUSINESS);
    let original = fs::read(&path).unwrap();
    let read = agent_ix_semantic_compiler::read_ir(
        &original,
        agent_ix_semantic_compiler::ImportedExports::Unknown,
    )
    .unwrap();
    assert_eq!(
        read.normalized().unwrap(),
        String::from_utf8(original).unwrap().trim_end()
    );
}

#[trace("TC-2391", "FR-051-AC-43")]
#[test]
fn state_field_binding_moves_are_breaking_for_semantic_and_typescript_consumers() {
    use agent_ix_semantic_compiler::compatibility::{diff, Disposition};
    use agent_ix_semantic_ir::compat::{classify, Classification};

    let bound = state_field_document();
    let mut unbound = bound.clone();
    node_mut(&mut unbound, STATE_CHILD)
        .as_object_mut()
        .unwrap()
        .remove("stateField");
    let mut retargeted = bound.clone();
    let mut next = node_mut(&mut retargeted, STATE_BASE)["fields"][0].clone();
    next["identity"] = json!(format!("{STATE_CHILD}/next"));
    next["name"] = json!("next");
    let node = node_mut(&mut retargeted, STATE_CHILD);
    node["fields"] = json!([next]);
    node["stateField"] = json!(format!("{STATE_CHILD}/next"));
    let mut before_retarget = retargeted.clone();
    node_mut(&mut before_retarget, STATE_CHILD)["stateField"] =
        json!(format!("{STATE_BASE}/current"));
    for (old, new) in [
        (&unbound, &bound),
        (&bound, &unbound),
        (&before_retarget, &retargeted),
    ] {
        let report = diff(old, new, &json!({})).unwrap();
        assert_eq!(report.changes.len(), 1, "{:?}", report.changes);
        let change = &report.changes[0];
        assert_eq!(change.family, "type");
        assert_eq!(change.identity, STATE_CHILD);
        assert_eq!(change.disposition, Disposition::Breaking);
        assert_eq!(
            classify(&reader_bundle(old), &reader_bundle(new), true, true),
            Classification::Breaking
        );

        let case = json!({"input": {"ir":new}, "before": {"ir":old}});
        let case = agent_ix_semantic_ir::json::parse(&case.to_string()).unwrap();
        let mut output = String::new();
        agent_ix_semantic_compiler::typescript::conformance_answer(
            "binding",
            &case,
            Default::default(),
            &mut output,
        )
        .unwrap();
        assert!(
            output.contains("\"classification\":\"breaking\""),
            "{output}"
        );
    }
    let mut without_child = bound.clone();
    without_child["types"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["identity"] != STATE_CHILD);
    let addition = diff(&without_child, &bound, &json!({})).unwrap();
    assert!(addition
        .changes
        .iter()
        .any(|change| change.identity == STATE_CHILD
            && change.family == "type"
            && change.disposition == Disposition::Additive));
    assert!(diff(&bound, &bound, &json!({}))
        .unwrap()
        .changes
        .iter()
        .all(|change| change.disposition == Disposition::Patch));
}

#[trace("TC-2396", "FR-156-AC-50")]
#[test]
fn state_field_unbound_package_matches_the_pre_binding_generation() {
    use sha2::{Digest, Sha256};

    let scratch = tempfile::tempdir().unwrap();
    let ir = document(BUSINESS);
    // Tree digests of the unbound document. An intended change to a generator
    // moves them; the change that makes it shows that only its own output moved.
    for (target, label, callable, expected) in [
        (
            "rust",
            "Rust",
            Some("OrderLifecycle::check_transition"),
            "c4b1357f062d7a189d00ea5ea7c3e3f23843f6900a079320ec39f98dbe77882d",
        ),
        (
            "typescript",
            "TypeScript",
            Some("checkOrderLifecycleTransition"),
            "5c4aecf42dc93fdd6b9e44ace2874b47613d66f9a0f3b628290896a514d75da3",
        ),
        (
            "json-schema",
            "JSON Schema",
            None,
            "003290d7f6706a4fa37882684585e13faea56732cc7555c3d393cb720ea4766d",
        ),
        (
            "python-pydantic-v2",
            "python-pydantic-v2",
            Some("check_order_lifecycle_transition"),
            "ab3efa52f1c236bf3dbc61fd89a3b5e583b527a16dcdd195386aa15bf244f62b",
        ),
        (
            "python-dataclass",
            "python-dataclass",
            Some("check_order_lifecycle_transition"),
            "c7a9c27bfee2bd616f14d986c3d3c890c0842522ecfa3622c6a5427b22576d85",
        ),
    ] {
        let (out, manifest) = generate(&ir, target, &scratch.path().join(target));
        let mut files = walk(&out)
            .into_iter()
            .map(|file| {
                let relative = file
                    .strip_prefix(&out)
                    .unwrap()
                    .components()
                    .map(|part| part.as_os_str().to_str().unwrap())
                    .collect::<Vec<_>>()
                    .join("/");
                (relative, file)
            })
            .collect::<Vec<_>>();
        files.sort_unstable_by(|left, right| left.0.cmp(&right.0));
        let mut tree = Sha256::new();
        for (relative, file) in files {
            let digest = Sha256::digest(fs::read(file).unwrap());
            tree.update(format!("{digest:x}  {relative}\n"));
        }
        assert_eq!(
            format!("{:x}", tree.finalize()),
            expected,
            "{target} package bytes"
        );
        let detail = callable.map_or_else(String::new, |check| {
            format!(
                " at admission; the generated check `{check}` refuses a violation only when called"
            )
        });
        let expected = format!(
            "/ir/types/9/transitions/0: the {label} backend carries transitions as data and enforces none{detail} (declared loss, agent-ix/filament-core-data#161)"
        );
        let found = advisories(&manifest)
            .into_iter()
            .filter(|msg| msg.contains("carries transitions"))
            .collect::<Vec<_>>();
        assert_eq!(found, [expected], "{target} transitions advisory");
    }
}
