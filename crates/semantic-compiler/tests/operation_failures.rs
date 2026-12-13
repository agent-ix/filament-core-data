//! FR-157: an operation's declared failure type in each generated target.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

use agent_ix_semantic_compiler::targets::{generate_with_producer, State, Target};
use agent_ix_semantic_ir::json::{parse, Json};
use ix_trace_rs::trace;
use serde_json::{json, Value};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const CONSTRUCTS: &str =
    include_str!("../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json");
const SAVE: &str = "ix://agent-ix/orders/RP-001/save";
const CLEAR: &str = "ix://agent-ix/orders/OP-001/clear";
const FAILURE: &str = "ix://agent-ix/orders/EV-001";
const NATIVE: &str = "ix://filament/native/String";

fn plain() -> Value {
    serde_json::from_str(CONSTRUCTS).expect("constructs fixture")
}

fn operation<'a>(ir: &'a mut Value, identity: &str) -> &'a mut Value {
    ir["types"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .filter_map(|ty| ty.get_mut("operations")?.as_array_mut())
        .flatten()
        .find(|operation| operation["identity"] == identity)
        .expect("fixture operation")
}

/// The fixture where the repository's `save` and the entity's `clear` declare a failure.
fn failing(returns: bool) -> Value {
    let mut ir = plain();
    let save = operation(&mut ir, SAVE);
    save["fails"] = json!({"typeRef": FAILURE});
    if !returns {
        save.as_object_mut().unwrap().remove("returns");
    }
    operation(&mut ir, CLEAR)["fails"] = json!({"typeRef": NATIVE});
    ir
}

fn generate(target: &str, ir: &Value, out: &Path) {
    let input = out.with_extension("ir.json");
    fs::write(&input, serde_json::to_vec(ir).unwrap()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", target, "--ir"])
        .arg(&input)
        .arg("--out-root")
        .arg(out)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{target}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
}

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn rust_crate(ir: &Value, scratch: &Path) -> std::path::PathBuf {
    let out = scratch.join("crate");
    generate("rust", ir, &out);
    out
}

#[trace("TC-1976", "FR-157-AC-9")]
#[test]
fn rust_renders_a_declared_failure_as_a_result() {
    let scratch = tempfile::tempdir().unwrap();
    let with_returns = rust_crate(&failing(true), scratch.path());
    let repository = read(&with_returns, "src/types/order_repository.rs");
    assert!(repository.contains(
        "    fn save(&mut self, order: crate::Order) -> Result<crate::Order, crate::OrderPlaced>;"
    ));
    assert!(
        repository.contains("-> crate::Order;"),
        "find_by_id keeps its signature"
    );
    let formatted = Command::new(env!("CARGO"))
        .args(["fmt", "--check"])
        .current_dir(&with_returns)
        .output()
        .unwrap();
    assert!(
        formatted.status.success(),
        "{}",
        String::from_utf8_lossy(&formatted.stdout)
    );
    let without_returns = scratch.path().join("no-returns");
    generate("rust", &failing(false), &without_returns);
    assert!(read(&without_returns, "src/types/order_repository.rs")
        .contains("-> Result<(), crate::OrderPlaced>;"));
}

#[trace("TC-1976", "FR-157-AC-21")]
#[test]
fn rust_lists_the_failures_of_a_type_without_trait_methods() {
    let scratch = tempfile::tempdir().unwrap();
    let out = rust_crate(&failing(true), scratch.path());
    let basket = read(&out, "src/types/basket.rs");
    assert!(basket.contains(
        "pub const OPERATION_FAILURES: &[(&str, &str)] = &[(\"clear\", \"ix://filament/native/String\")];"
    ));
    assert!(!read(&out, "src/types/order_repository.rs").contains("OPERATION_FAILURES"));
    assert!(!read(&out, "src/types/order.rs").contains("OPERATION_FAILURES"));
}

#[trace("TC-1976", "FR-157-AC-9")]
#[test]
fn a_rust_consumer_must_return_the_declared_result() {
    let scratch = tempfile::tempdir().unwrap();
    let out = rust_crate(&failing(true), scratch.path());
    fs::create_dir(out.join("tests")).unwrap();
    let check = |consumer: &str| {
        fs::write(out.join("tests/consumer.rs"), consumer).unwrap();
        Command::new(env!("CARGO"))
            .current_dir(&out)
            .env("CARGO_TARGET_DIR", scratch.path().join("target"))
            .args(["check", "--offline", "-j", "4", "--tests"])
            .output()
            .unwrap()
    };
    let implementation = |save: &str| {
        format!(
            "#![allow(dead_code, missing_docs)]\n\
             use agent_ix_orders::{{support::Uuid, Order, OrderPlaced, OrderRepository}};\n\
             struct Store;\n\
             impl OrderRepository for Store {{\n\
                 fn find_by_id(&mut self, _id: Uuid) -> Order {{ unimplemented!() }}\n\
                 {save}\n\
             }}\n"
        )
    };
    let accepted = check(&implementation(
        "fn save(&mut self, _order: Order) -> Result<Order, OrderPlaced> { unimplemented!() }",
    ));
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stderr)
    );
    let refused = check(&implementation(
        "fn save(&mut self, _order: Order) -> Order { unimplemented!() }",
    ));
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("E0053"));
}

#[trace("TC-1977", "FR-157-AC-10")]
#[test]
fn typescript_renders_a_declared_failure_as_an_operation_result() {
    let scratch = tempfile::tempdir().unwrap();
    let with_returns = scratch.path().join("returns");
    generate("typescript", &failing(true), &with_returns);
    let types = read(&with_returns, "types.ts");
    assert!(types.contains("\tsave(order: Order): OperationResult<Order, OrderPlaced>;"));
    assert!(types.contains("\tfindById(id: UUID): Order | undefined;"));
    let without_returns = scratch.path().join("no-returns");
    generate("typescript", &failing(false), &without_returns);
    assert!(read(&without_returns, "types.ts")
        .contains("\tsave(order: Order): OperationResult<void, OrderPlaced>;"));
}

#[trace("TC-1977", "FR-157-AC-11")]
#[test]
fn typescript_emits_the_operation_result_only_for_a_declared_failure() {
    let scratch = tempfile::tempdir().unwrap();
    let absent = scratch.path().join("plain");
    generate("typescript", &plain(), &absent);
    for file in ["types.ts", "index.ts", "identity.ts"] {
        assert!(!read(&absent, file).contains("OperationResult"), "{file}");
    }
    let present = scratch.path().join("failing");
    generate("typescript", &failing(true), &present);
    assert!(read(&present, "types.ts").contains(concat!(
        "export type OperationResult<T, E> =\n",
        "\t| { readonly ok: true; readonly value: T }\n",
        "\t| { readonly ok: false; readonly error: E };\n"
    )));
    assert!(read(&present, "index.ts").contains("\tOperationResult,\n"));
}

#[trace("TC-1977", "FR-157-AC-22")]
#[test]
fn typescript_lists_the_failures_of_a_type_without_interface_methods() {
    let scratch = tempfile::tempdir().unwrap();
    let out = scratch.path().join("failing");
    generate("typescript", &failing(true), &out);
    let identity = read(&out, "identity.ts");
    assert!(identity.contains(
        "export const TYPE_OPERATION_FAILURES = {\n\t\"Basket.clear\": \"ix://filament/native/String\",\n} as const satisfies Record<string, string>;"
    ));
    assert!(!identity.contains("\"OrderRepository.save\": \"ix://"));
    let absent = scratch.path().join("plain");
    generate("typescript", &plain(), &absent);
    assert!(!read(&absent, "identity.ts").contains("TYPE_OPERATION_FAILURES"));
}

#[trace("TC-1977", "FR-157-AC-10")]
#[test]
fn a_strict_typescript_consumer_must_return_the_declared_result() {
    let scratch = tempfile::tempdir().unwrap();
    let out = scratch.path().join("package");
    generate("typescript", &failing(true), &out);
    fs::write(out.join("package.json"), r#"{"type":"module"}"#).unwrap();
    let tsc = Path::new(ROOT).join("../../node_modules/.bin/tsc");
    let check = |save: &str| {
        let consumer = format!(
            "import type {{ Order, OrderPlaced, OrderRepository, OperationResult }} from \"./types.js\";\n\
             export const store: OrderRepository = {{\n\
                 findById: () => undefined,\n\
                 save: {save},\n\
             }};\n\
             export type Outcome = OperationResult<Order, OrderPlaced>;\n"
        );
        fs::write(out.join("consumer.ts"), consumer).unwrap();
        Command::new(&tsc)
            .args([
                "--strict",
                "--noEmit",
                "--target",
                "es2022",
                "--module",
                "NodeNext",
                "consumer.ts",
            ])
            .current_dir(&out)
            .output()
            .unwrap()
    };
    let accepted = check(
        "(order: Order): OperationResult<Order, OrderPlaced> => ({ ok: true, value: order })",
    );
    assert!(
        accepted.status.success(),
        "{}",
        String::from_utf8_lossy(&accepted.stdout)
    );
    let refused = check("(order: Order): Order => order");
    assert!(!refused.status.success());
}

/// A package shaped as the qualified producer returns it: one class per
/// document that has instances, and a construct module that renders each
/// operation of a type without instances as a Protocol method stub.
fn runner_files(input: &Json) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for (path, document) in input.get("documents").and_then(Json::as_object).unwrap() {
        let title = document.get("title").and_then(Json::as_str).unwrap();
        if document.get("not").is_none() {
            let class = title.replace([' ', '-'], "");
            files.insert(
                format!("{}.py", path.trim_end_matches(".json")),
                format!("from __future__ import annotations\n\nclass {class}:\n    pass\n"),
            );
        }
    }
    files.insert(
        "constructs.py".to_owned(),
        concat!(
            "\"\"\"Construct metadata of the generated types (FR-079, FR-142).\n",
            "\n",
            "Rendered from the `x-agent-ix-*` construct annotations of the JSON Schema\n",
            "documents this package was generated from. Do not edit: regenerate through\n",
            "the backend seam.\"\"\"\n",
            "\n",
            "from __future__ import annotations\n",
            "\n",
            "from typing import Protocol\n",
            "\n",
            "from .Order import Order\n",
            "\n",
            "\n",
            "class OrderRepository(Protocol):\n",
            "    \"\"\"Persists `Order`; an interface holding no state of its own.\"\"\"\n",
            "\n",
            "    def find_by_id(self, id: UUIDModel) -> Order | None: ...\n",
            "\n",
            "    def save(self, order: Order) -> Order: ...\n",
        )
        .to_owned(),
    );
    files
}

fn python(ir: &Value) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let request = parse(
        &json!({
            "contractVersion": "1.0.0",
            "ir": ir,
            "profile": {
                "contractVersion": "1.0.0",
                "identity": "ix://agent-ix/filament-core-data/profile/python",
                "version": "2.0.0",
                "authority": "semantic-source",
                "editDirection": "read-only",
                "roundTrip": "one-way",
                "unknownPolicy": "reject",
                "allowedOmissions": [],
                "enrichment": false,
                "materializationLifetime": "durable"
            },
            "mappings": [],
            "backend": {
                "identity": "ix://agent-ix/filament-core-data/python-target",
                "version": "1.0.0",
                "supportedIrVersions": ["2.0.0"],
                "supportedFeatures": ["record"],
                "options": {}
            },
            "outputRoot": "generated/python",
            "limits": {"maxInputBytes": 16777216, "maxDepth": 128, "maxNodes": 100000, "maxCollectionItems": 10000, "maxDiagnostics": 1000}
        })
        .to_string(),
    )
    .unwrap();
    let mut produced = BTreeMap::new();
    let mut produce = |input: &Json| {
        produced = runner_files(input);
        Ok(produced.clone())
    };
    let generation = generate_with_producer(
        Target::PythonPydantic,
        &request,
        |text, _| text.to_owned(),
        Some(&mut produce),
    )
    .unwrap();
    assert_eq!(
        generation.state,
        State::Success,
        "{:?}",
        generation.diagnostics
    );
    let generated = generation
        .files
        .into_iter()
        .map(|file| (file.path, file.text))
        .collect();
    (produced, generated)
}

#[trace("TC-1978", "FR-157-AC-12")]
#[test]
fn python_emits_one_exception_class_per_failure_type() {
    let (_, files) = python(&failing(true));
    let constructs = &files["constructs.py"];
    assert!(constructs.contains("from .OrderPlaced import OrderPlaced\n"));
    assert!(constructs.contains(concat!(
        "class OrderPlacedFailure(Exception):\n",
        "    \"\"\"Raised by an operation that declares `OrderPlaced` as its failure type.\"\"\"\n",
        "\n",
        "    def __init__(self, error: OrderPlaced) -> None:\n",
        "        super().__init__(error)\n",
        "        self.error = error\n"
    )));
    assert!(constructs.contains("class StringFailure(Exception):"));
    assert!(constructs.contains("    def __init__(self, error: str) -> None:"));
    assert_eq!(constructs.matches("class OrderPlacedFailure").count(), 1);
}

#[trace("TC-1978", "FR-157-AC-13")]
#[test]
fn python_maps_each_failing_operation_to_its_exception() {
    let (_, files) = python(&failing(true));
    assert!(files["constructs.py"].contains(concat!(
        "OPERATION_FAILURES: dict[str, type[Exception]] = {\n",
        "    'Basket.clear': StringFailure,\n",
        "    'OrderRepository.save': OrderPlacedFailure,\n",
        "}\n"
    )));
}

#[trace("TC-1978", "FR-157-AC-14")]
#[test]
fn python_leaves_the_protocol_signature_unchanged() {
    let (produced, files) = python(&failing(true));
    let constructs = &files["constructs.py"];
    let signature = "    def save(self, order: Order) -> Order:";
    assert!(produced["constructs.py"].contains(&format!("{signature} ...")));
    assert!(constructs.contains(&format!(
        "{signature}\n        \"\"\"Raises `OrderPlacedFailure` carrying a `OrderPlaced`.\"\"\"\n        ...\n"
    )));
    assert!(constructs.contains("    def find_by_id(self, id: UUIDModel) -> Order | None: ...\n"));
}

#[trace("TC-1979", "FR-157-AC-15")]
#[test]
fn python_output_is_unchanged_when_no_operation_declares_a_failure() {
    let (produced, files) = python(&plain());
    assert_eq!(produced, files);
}

#[trace("TC-1981", "FR-157-AC-20")]
#[test]
fn json_schema_carries_fails_in_the_operation_annotations() {
    let scratch = tempfile::tempdir().unwrap();
    let out = scratch.path().join("schemas");
    generate("json-schema", &failing(true), &out);
    let repository: Value = serde_json::from_str(&read(&out, "OrderRepository.json")).unwrap();
    let operations = repository["x-agent-ix-operations"].as_array().unwrap();
    let save = operations
        .iter()
        .find(|operation| operation["name"] == "save")
        .unwrap();
    assert_eq!(save["fails"], json!({"typeRef": FAILURE}));
    let find = operations
        .iter()
        .find(|operation| operation["name"] == "findById")
        .unwrap();
    assert!(find.get("fails").is_none());
}

#[trace("TC-1980", "FR-157-AC-18")]
#[test]
fn the_typescript_classifier_reports_a_changed_failure_as_breaking() {
    let classification = |before: &Value, after: &Value| {
        let case =
            parse(&json!({"before": {"ir": before}, "input": {"ir": after}}).to_string()).unwrap();
        let mut answer = String::new();
        agent_ix_semantic_compiler::typescript::conformance_answer("fails", &case, &mut answer)
            .unwrap();
        serde_json::from_str::<Value>(&answer).unwrap()["classification"].clone()
    };
    let plain = plain();
    let failing = failing(true);
    let mut other = failing.clone();
    operation(&mut other, SAVE)["fails"] = json!({"typeRef": "ix://agent-ix/orders/FR-000"});
    assert_eq!(classification(&plain, &plain), "patch");
    assert_eq!(classification(&failing, &failing), "patch");
    assert_eq!(classification(&plain, &failing), "breaking");
    assert_eq!(classification(&failing, &plain), "breaking");
    assert_eq!(classification(&failing, &other), "breaking");
}
