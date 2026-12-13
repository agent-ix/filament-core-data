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
        format!("{manifest}\n[dev-dependencies]\nserde_json = \"=1.0.151\"\n"),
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
        .args(["--input-type=module", "-e", TYPESCRIPT_DRIVER])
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

fn show(result: PyResult<Bound<'_, PyAny>>, py: Python<'_>) -> String {
    match result {
        Ok(_) => "ok".to_owned(),
        Err(error) => error
            .value(py)
            .getattr("code")
            .and_then(|code| code.extract::<String>())
            .unwrap_or_else(|_| format!("not a refusal: {error}")),
    }
}

fn main() {
    let scenario = std::env::args().nth(1).expect("the scenario");
    Python::attach(|py| {
        let package = py.import("generated_models").unwrap();
        let lifecycle = py.import("generated_models.OrderLifecycle").unwrap();
        let state = |name: &str| lifecycle.getattr("OrderLifecycleState").unwrap().call1((name,)).unwrap();
        let trigger = |name: &str| package.getattr("OrderLifecycleTrigger").unwrap().call1((name,)).unwrap();
        let say = |name: &str, value: String| println!("{name} {value}");
        let check = package.getattr("check_order_lifecycle_transition").unwrap();
        if scenario == "business" {
            let t = |from: &str, to: &str| show(check.call1((state(from), trigger("advance"), state(to))), py);
            say("draft-placed", t("draft", "placed"));
            say("placed-shipped", t("placed", "shipped"));
            say("placed-cancelled", t("placed", "cancelled"));
            say("draft-shipped", t("draft", "shipped"));
            let from = package.getattr("order_lifecycle_transitions_from").unwrap();
            say("targets", from.call1((state("placed"), trigger("advance"))).unwrap().len().unwrap().to_string());
            return;
        }
        let operator = py.import("operator").unwrap();
        let open = py.import("builtins").unwrap().getattr("bool").unwrap();
        let shut = operator.getattr("not_").unwrap();
        say("guard-true", show(check.call1((state("placed"), trigger("advance"), state("shipped"), open.clone())), py));
        say("guard-false", show(check.call1((state("placed"), trigger("advance"), state("shipped"), shut.clone())), py));
        say("undeclared", show(check.call1((state("shipped"), trigger("advance"), state("placed"), open.clone())), py));
        let json = py.import("json").unwrap();
        let model = |note: &str, current: &str| {
            let value = json.call_method1("loads", (format!(r#"{{"current": "{current}", "note": "{note}"}}"#),)).unwrap();
            let adapter = py.import("pydantic").unwrap().getattr("TypeAdapter").unwrap();
            let class = lifecycle.getattr("OrderLifecycle").unwrap();
            let depth = pyo3::types::PyDict::new(py);
            depth.set_item("_parent_depth", 0).unwrap();
            adapter.call((class,), Some(&depth)).unwrap().call_method1("validate_python", (value,)).unwrap()
        };
        let frame = package.getattr("check_order_lifecycle_advance_frame").unwrap();
        say("frame-same", show(frame.call1((model("a", "draft"), model("a", "placed"))), py));
        say("frame-changed", show(frame.call1((model("a", "draft"), model("b", "draft"))), py));
        let child_module = py.import("generated_models.ChildLifecycle").unwrap();
        let child_state = |name: &str| child_module.getattr("ChildLifecycleState").unwrap().call1((name,)).unwrap();
        let child_trigger = package.getattr("ChildLifecycleTrigger").unwrap().call1(("advance",)).unwrap();
        let child_from = package.getattr("child_lifecycle_transitions_from").unwrap();
        say("child-states", child_from.call1((child_state("placed"), &child_trigger)).unwrap().len().unwrap().to_string());
        let child_check = package.getattr("check_child_lifecycle_transition").unwrap();
        let functools = py.import("functools").unwrap();
        let equal_to = |key: &str| functools.getattr("partial").unwrap().call1((operator.getattr("eq").unwrap(), key)).unwrap();
        let child = |to: &str, key: &str| show(child_check.call1((child_state("placed"), &child_trigger, child_state(to), equal_to(key))), py);
        say("child-own", child("cancelled", "ChildLifecycle.can_ship"));
        say("child-own-wrong-key", child("cancelled", "OrderLifecycle.can_ship"));
        say("child-inherited", child("shipped", "OrderLifecycle.can_ship"));
        let exported = package.hasattr("check_child_lifecycle_cancel_frame").unwrap();
        say("child-frame-exported", if exported { "function".to_owned() } else { "undefined".to_owned() });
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
    let scratch = tempfile::tempdir().unwrap();
    for target in [
        "rust",
        "typescript",
        "python-pydantic-v2",
        "python-dataclass",
    ] {
        let (out, manifest) = generate(&ir, target, &scratch.path().join(target));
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
