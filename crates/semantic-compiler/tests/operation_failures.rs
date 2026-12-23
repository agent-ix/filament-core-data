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
                "--ignoreConfig",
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
            let members: String = document
                .get("properties")
                .and_then(Json::as_object)
                .unwrap_or_default()
                .iter()
                .map(|(name, _)| format!("    {name}: object\n"))
                .collect();
            let states = if class == "OrderLifecycle" {
                "from enum import StrEnum\n\nclass OrderLifecycleState(StrEnum):\n    placed = 'placed'\n    shipped = 'shipped'\n\n"
            } else {
                ""
            };
            let body = if members.is_empty() {
                "    pass\n"
            } else {
                &members
            };
            files.insert(
                format!("{}.py", path.trim_end_matches(".json")),
                format!("from __future__ import annotations\n\n{states}class {class}:\n{body}"),
            );
        }
    }
    files.insert(
        "__init__.py".to_owned(),
        concat!(
            "\"\"\"Generated package.\"\"\"\n",
            "\n",
            "from .constructs import ABSTRACT, OrderRepository\n",
            "\n",
            "__all__ = [\n",
            "    \"ABSTRACT\",\n",
            "    \"OrderRepository\",\n",
            "]\n",
        )
        .to_owned(),
    );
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

/// A change a test makes to the files the stub producer returned.
type Tweak = fn(&mut BTreeMap<String, String>);

/// The files the stub producer returned and the generation built from them.
type PythonRun = (
    BTreeMap<String, String>,
    agent_ix_semantic_compiler::targets::Generation,
);

fn python_with(ir: &Value, tweak: impl Fn(&mut BTreeMap<String, String>)) -> PythonRun {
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
        tweak(&mut produced);
        Ok(produced.clone())
    };
    let generation = generate_with_producer(
        Target::PythonPydantic,
        &request,
        |text, _| text.to_owned(),
        Some(&mut produce),
    )
    .unwrap();
    (produced, generation)
}

fn python(ir: &Value) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let (produced, generation) = python_with(ir, |_| {});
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

/// The document without transitions, frames, subsets and optional members
/// that are not nullable, so that the structural pass has nothing to add and
/// every file can be compared.
fn without_structure(mut ir: Value) -> Value {
    for node in ir["types"].as_array_mut().unwrap() {
        let node = node.as_object_mut().unwrap();
        // A UUID member carries a structural check of its own spelling.
        if node.get("scalar") == Some(&json!("uuid")) {
            node.insert("scalar".into(), json!("string"));
        }
        if node.contains_key("transitions") {
            node.insert("transitions".into(), json!([]));
        }
        for operation in node
            .get_mut("operations")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            operation.as_object_mut().unwrap().remove("frame");
        }
        for field in node
            .get_mut("fields")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            let field = field.as_object_mut().unwrap();
            field.remove("subsets");
            if field.get("presence") == Some(&json!("optional")) {
                field.insert("nullable".into(), json!(true));
            }
        }
    }
    ir
}

#[trace("TC-1979", "FR-157-AC-15")]
#[test]
fn python_output_is_unchanged_when_no_operation_declares_a_failure() {
    let (produced, files) = python(&without_structure(plain()));
    // A date-time, integer, float or boolean member carries the check of its
    // own wire form; every other file is the producer's.
    assert_eq!(
        produced.keys().collect::<Vec<_>>(),
        files.keys().collect::<Vec<_>>()
    );
    for (path, text) in &produced {
        if text == &files[path] {
            continue;
        }
        assert!(
            files[path].contains("def _semantic_wire(cls, value):"),
            "{path}"
        );
        assert!(
            files[path].contains(&text.replace("from __future__ import annotations\n\n", "")),
            "{path}"
        );
    }
    assert!(files["OrderPlaced.py"].contains("def _semantic_wire(cls, value):"));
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

#[trace("TC-1983", "FR-157-AC-18")]
#[test]
fn the_typescript_classifier_reports_a_changed_failure_as_breaking() {
    let classification = |before: &Value, after: &Value| {
        let case =
            parse(&json!({"before": {"ir": before}, "input": {"ir": after}}).to_string()).unwrap();
        let mut answer = String::new();
        agent_ix_semantic_compiler::typescript::conformance_answer(
            "fails",
            &case,
            agent_ix_semantic_ir::rules::RuleLimits::default(),
            &mut answer,
        )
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

/// A document in which the alias named for `name` is renamed to `OperationResult`.
fn with_result_type(mut ir: Value) -> Value {
    let note = ir["types"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|ty| ty["identity"] == "ix://agent-ix/orders/FR-001Note")
        .unwrap();
    note["displayName"] = json!("OperationResult");
    ir
}

fn refusal(target: &str, ir: &Value) -> Value {
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("ir.json");
    fs::write(&input, serde_json::to_vec(ir).unwrap()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", target, "--ir"])
        .arg(&input)
        .arg("--out-root")
        .arg(scratch.path().join("out"))
        .output()
        .unwrap();
    serde_json::from_slice(&result.stdout).expect("manifest")
}

#[trace("TC-1985", "FR-157-AC-23")]
#[test]
fn typescript_refuses_a_type_named_like_the_emitted_operation_result() {
    let clash = refusal("typescript", &with_result_type(failing(true)));
    assert_eq!(clash["state"], "unsupported");
    let [diagnostic] = clash["diagnostics"].as_array().unwrap().as_slice() else {
        panic!("{clash}");
    };
    assert_eq!(
        diagnostic["code"],
        "agent-ix.typescript-backend.IDENTIFIER_COLLISION"
    );
    assert_eq!(diagnostic["owner"], "ix://agent-ix/orders/FR-001Note");
    assert!(diagnostic["message"]
        .as_str()
        .unwrap()
        .starts_with("/ir/types/7:"));
    let mut records_only = plain();
    operation(&mut records_only, CLEAR)["fails"] = json!({"typeRef": NATIVE});
    let accepted = refusal("typescript", &with_result_type(records_only));
    assert_eq!(accepted["state"], "success", "{accepted}");
}

#[trace("TC-1986", "FR-157-AC-24")]
#[test]
fn python_refuses_a_generated_name_the_package_already_binds() {
    let clashes: [(&str, Tweak); 3] = [
        ("an imported model", |files| {
            let constructs = files.get_mut("constructs.py").unwrap();
            *constructs = constructs.replace(
                "from .Order import Order\n",
                "from .Order import Order\nfrom .OrderPlaced import OrderPlaced as OrderPlacedFailure\n",
            );
        }),
        ("a declared name", |files| {
            files
                .get_mut("constructs.py")
                .unwrap()
                .push_str("\nOPERATION_FAILURES = {}\n");
        }),
        ("a root export", |files| {
            let root = files.get_mut("__init__.py").unwrap();
            *root = root.replace(
                "from .constructs import",
                "from .Other import StringFailure\nfrom .constructs import",
            );
        }),
    ];
    for (what, tweak) in clashes {
        let (_, generation) = python_with(&failing(true), tweak);
        assert_eq!(generation.state, State::Invalid, "{what}");
        assert!(generation.files.is_empty(), "{what}");
        let [diagnostic] = generation.diagnostics.as_slice() else {
            panic!("{what}: {:?}", generation.diagnostics);
        };
        assert_eq!(
            diagnostic.code, "agent-ix.compiler.BACKEND_CONTRACT_VIOLATION",
            "{what}"
        );
    }
}

#[trace("TC-1986", "FR-157-AC-25")]
#[test]
fn python_exports_the_generated_names_from_the_package_root() {
    let (_, files) = python(&failing(true));
    assert!(files["__init__.py"].contains(concat!(
        "from .constructs import ABSTRACT, InstanceRefusal, OPERATION_FAILURES, OrderLifecycleGuard, ",
        "OrderLifecycleTrigger, OrderPlacedFailure, OrderRepository, StringFailure, ",
        "check_order_lifecycle_advance_frame, check_order_lifecycle_transition, ",
        "order_lifecycle_transitions_from\n"
    )));
    assert!(files["__init__.py"].contains(concat!(
        "__all__ = [\n",
        "    \"ABSTRACT\",\n",
        "    \"InstanceRefusal\",\n",
        "    \"OPERATION_FAILURES\",\n",
        "    \"OrderLifecycleGuard\",\n",
        "    \"OrderLifecycleTrigger\",\n",
        "    \"OrderPlacedFailure\",\n",
        "    \"OrderRepository\",\n",
        "    \"StringFailure\",\n",
        "    \"check_order_lifecycle_advance_frame\",\n",
        "    \"check_order_lifecycle_transition\",\n",
        "    \"order_lifecycle_transitions_from\",\n",
        "]\n"
    )));
}

/// The diagnostics and result state the TypeScript target reader decides for `ir`.
fn target_reader(ir: &Value) -> Value {
    let case = parse(&json!({"input": {"ir": ir}}).to_string()).unwrap();
    let mut answer = String::new();
    agent_ix_semantic_compiler::typescript::conformance_answer(
        "fails",
        &case,
        agent_ix_semantic_ir::rules::RuleLimits::default(),
        &mut answer,
    )
    .unwrap();
    serde_json::from_str(&answer).unwrap()
}

#[trace("TC-1974", "TC-1987", "FR-157-AC-3", "FR-157-AC-26")]
#[test]
fn the_typescript_target_reader_resolves_the_failure_type() {
    let mut ir = plain();
    assert_eq!(target_reader(&ir)["resultState"], "success");
    for (type_ref, refused) in [
        (FAILURE, false),
        ("ix://agent-ix/orders/Absent", true),
        ("ix://filament/native/Clock", true),
        ("ix://filament/unit/si/m", true),
    ] {
        operation(&mut ir, SAVE)["fails"] = json!({"typeRef": type_ref});
        let answer = target_reader(&ir);
        let codes: Vec<_> = answer["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|diagnostic| {
                diagnostic["pointer"]
                    .as_str()
                    .is_some_and(|pointer| pointer.ends_with("/fails/typeRef"))
            })
            .collect();
        assert_eq!(codes.is_empty(), !refused, "{type_ref}: {answer}");
        for diagnostic in codes {
            assert_eq!(
                diagnostic["diagnostic"]["code"],
                "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF"
            );
        }
        assert_eq!(answer["resultState"] == "invalid", refused, "{type_ref}");
    }
}
