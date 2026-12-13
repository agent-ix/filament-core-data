use std::{fs, path::Path, process::Command};

use ix_trace_rs::trace;
use serde_json::Value;

use crate::{read_ir, ImportedExports};

use super::{identity, model, package, runtime, types, validators};

const INPUT: &str =
    include_str!("../../../../test/fixtures/backends/typescript/input/semantic-ir.json");
const FROZEN: &str =
    include_str!("../../../../test/fixtures/backends/typescript/expected/types.ts");
const CONSTRUCTS: &str =
    include_str!("../../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json");

fn render(input: &str) -> String {
    let document = read_ir(input.as_bytes(), ImportedExports::Unknown).expect("valid fixture JSON");
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
    let model = model::resolve(&document.bundle).unwrap_or_else(|error| panic!("{error}"));
    types::render(&model)
}

#[test]
#[trace("FR-066-AC-32")]
fn generated_validation_runtime_compiles_with_no_imports() {
    let source = runtime::source();
    for declaration in [
        "export type ValidationResult<T> =",
        "export function ownMember(value: object, key: string): Member",
        "export function copyAccessor(",
        "export function compareDecimal(left: string, right: string): number",
        "export function isUniqueFloat32Collection(value: unknown): boolean",
        "export const MAX_VALIDATION_DEPTH = 256;",
        "export const VALIDATION_CODES = {",
    ] {
        assert!(source.contains(declaration), "{declaration}");
    }
    assert_eq!(source.matches("agent-ix.typescript-backend.").count(), 23);
    assert!(source.lines().all(|line| !line.starts_with("import ")));

    assert_compiles(&[("errors.ts", source)]);
}

fn assert_compiles(sources: &[(&str, &str)]) {
    let output = tempfile::tempdir().expect("generated sources");
    let files = sources
        .iter()
        .map(|(name, source)| {
            let path = output.path().join(name);
            fs::write(&path, source).expect("generated source");
            path
        })
        .collect::<Vec<_>>();
    let compiler = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../node_modules/.bin/tsc");
    let result = Command::new(compiler)
        .args([
            "--noEmit",
            "--strict",
            "--noUnusedLocals",
            "--noUnusedParameters",
            "--target",
            "ES2022",
            "--skipLibCheck",
        ])
        .args(files)
        .output()
        .expect("pinned TypeScript compiler installed by repository checks");
    assert!(
        result.status.success(),
        "{}{}",
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
#[trace("FR-066-AC-33")]
fn generated_scalar_validators_compile_with_precise_integer_checks() {
    let mut input: Value = serde_json::from_str(INPUT).expect("fixture JSON");
    input["occurrences"] = serde_json::json!([]);
    let nodes = input["types"].as_array_mut().expect("types");
    nodes.retain(|node| {
        ["Count", "Millis", "Text", "Status"]
            .iter()
            .any(|name| node["displayName"] == *name)
    });
    let mut max = nodes
        .iter()
        .find(|node| node["displayName"] == "Count")
        .expect("Count")["constraints"][0]
        .clone();
    max["identity"] = "ix://agent-ix/conformance/constraint/millis-max".into();
    max["keyword"] = "max".into();
    max["appliesTo"] = "ix://agent-ix/conformance/Millis".into();
    max["diagnosticCode"] = "agent-ix.conformance.MILLIS_MAX".into();
    max["operands"]["value"] = "9007199254740993".into();
    nodes
        .iter_mut()
        .find(|node| node["displayName"] == "Millis")
        .expect("Millis")["constraints"] = vec![max].into();
    let read = read_ir(input.to_string().as_bytes(), ImportedExports::Unknown).expect("valid JSON");
    assert!(read.diagnostics().is_empty(), "{:?}", read.diagnostics());
    let model = model::resolve(&read.bundle).unwrap_or_else(|error| panic!("{error}"));
    let checks = validators::render(&model)
        .unwrap_or_else(|error| panic!("{}: {}", error.identity, error.feature));
    assert!(
        checks.contains("export function validateCount(input: unknown): ValidationResult<Count>")
    );
    assert!(checks.contains("Number.isNaN(candidate)"));
    assert!(checks.contains("Number.isSafeInteger(candidate)"));
    assert!(checks.contains("BigInt(candidate) <= BigInt(\"9007199254740993\")"));
    assert!(checks.contains("agent-ix.conformance.MILLIS_MAX"));
    assert!(checks.contains("const variants: readonly string[] = [\"draft\", \"final\"]"));
    assert_compiles(&[
        ("errors.ts", runtime::source()),
        ("types.ts", &types::render(&model)),
        ("validators.ts", &checks),
    ]);
}

#[test]
#[trace("FR-066-AC-34")]
fn generated_aggregate_validators_compile_for_the_existing_model_fixture() {
    let read = read_ir(INPUT.as_bytes(), ImportedExports::Unknown).expect("valid JSON");
    let model = model::resolve(&read.bundle).unwrap_or_else(|error| panic!("{error}"));
    let checks = validators::render(&model)
        .unwrap_or_else(|error| panic!("{}: {}", error.identity, error.feature));
    for name in ["Node", "TextMap", "TextList", "Payload", "NodeRef"] {
        assert!(checks.contains(&format!("export function validate{name}(input: unknown)")));
    }
    for expression in [
        "out[\"status\"] = \"draft\";",
        "CODES.MISSING_REQUIRED",
        "CODES.EXPLICIT_UNDEFINED",
        "CODES.NULL_NOT_PERMITTED",
        "checkNodeRef(member.value[index], join(at, String(index)), errors, surfaced, depth + 1)",
    ] {
        assert!(checks.contains(expression), "{expression}");
    }
    assert_compiles(&[
        ("errors.ts", runtime::source()),
        ("types.ts", &types::render(&model)),
        ("validators.ts", &checks),
    ]);
}

#[test]
#[trace("FR-066-AC-35")]
fn generated_aggregate_validators_check_native_scalar_operands() {
    let mut input: Value = serde_json::from_str(INPUT).expect("fixture JSON");
    let types = input["types"].as_array_mut().expect("fixture types");
    let count = types
        .iter()
        .find(|node| node["displayName"] == "Count")
        .expect("scalar")["constraints"][0]
        .clone();
    let mut unique = count;
    unique["identity"] = "ix://agent-ix/conformance/constraint/list-unique".into();
    unique["appliesTo"] = "ix://agent-ix/conformance/TextList".into();
    unique["keyword"] = "unique".into();
    unique["operands"] = serde_json::json!({});
    for declaration in types {
        match declaration["displayName"].as_str().unwrap_or_default() {
            "Node" => {
                declaration["fields"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|node| node["name"] == "id")
                    .unwrap()["typeRef"] = "ix://filament/native/String".into()
            }
            "TextMap" => declaration["values"] = "ix://filament/native/Integer".into(),
            "TextList" => {
                declaration["items"] = "ix://filament/native/Float32".into();
                declaration["constraints"] = vec![unique.clone()].into();
            }
            "Payload" => {
                declaration["variants"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .find(|node| node["name"] == "count")
                    .unwrap()["payloadType"] = "ix://filament/native/Boolean".into()
            }
            _ => {}
        }
    }
    let read = read_ir(input.to_string().as_bytes(), ImportedExports::Unknown).expect("valid JSON");
    assert!(read.diagnostics().is_empty(), "{:?}", read.diagnostics());
    let model = model::resolve(&read.bundle).unwrap_or_else(|error| panic!("{error}"));
    let checks = validators::render(&model)
        .unwrap_or_else(|error| panic!("{}: {}", error.identity, error.feature));
    for call in [
        "checkNative(member.value, at, errors, \"string\")",
        "checkNative(member.value, join(pointer, key), errors, \"integer\")",
        "checkNative(candidate[index], join(pointer, String(index)), errors, \"float32\")",
        "checkNative(payload.value, join(pointer, \"value\"), errors, \"boolean\")",
        "isUniqueFloat32Collection(candidate)",
    ] {
        assert!(checks.contains(call), "{call}");
    }
    assert_compiles(&[
        ("errors.ts", runtime::source()),
        ("types.ts", &types::render(&model)),
        ("validators.ts", &checks),
    ]);
}

#[test]
#[trace("FR-067-AC-21")]
fn native_identity_metadata_carries_the_fixture_contract_without_imports() {
    let read = read_ir(INPUT.as_bytes(), ImportedExports::Unknown).expect("valid JSON");
    let model = model::resolve(&read.bundle).unwrap_or_else(|error| panic!("{error}"));
    let source = identity::render(&model);
    for detail in [
        "Node: \"ix://agent-ix/conformance/Node\"",
        "\"Node.id\": \"ix://agent-ix/conformance/Node/id\"",
        "\"Node.elapsed\": \"ms\"",
        "kind: \"semantic\", value: \"draft\"",
        "identity: \"ix://agent-ix/conformance/relationship/node-references-node\"",
        "identity: \"ix://agent-ix/conformance/ext/doc\"",
        "observedAt: \"2026-01-01T00:00:00Z\"",
        "export const TYPE_OPERATIONS =",
        "export const TYPE_CLAUSES =",
        "export const TYPE_VARIANTS =",
        "export const TYPE_CONSTRAINTS =",
    ] {
        assert!(source.contains(detail), "{detail}");
    }
    assert!(source.lines().all(|line| !line.starts_with("import ")));
    assert!(!source.contains("export const POPULATIONS"));
    assert_compiles(&[("identity.ts", &source)]);
}

#[test]
#[trace("FR-067-AC-19", "FR-067-AC-20")]
fn native_construct_metadata_carries_members_operation_frames_and_population_kind() {
    let read =
        read_ir(CONSTRUCTS.as_bytes(), ImportedExports::Unknown).expect("valid fixture JSON");
    let model = model::resolve(&read.bundle).unwrap_or_else(|error| panic!("{error}"));
    let source = identity::render(&model);
    for detail in [
        "Order: [\"id\"]",
        "export const TYPE_SUPERTYPES =",
        "export const TYPE_TRANSITIONS =",
        "trigger: \"advance\"",
        "export const OPERATION_CONTRACTS =",
        "\"OrderLifecycle.advance\": {",
        "language: \"filament\"",
        "text: \"to <> current\"",
        "export const POPULATIONS =",
        "displayName: \"OpenOrders\"",
        "name: \"population\"",
        "extent: \"open\"",
    ] {
        assert!(source.contains(detail), "{detail}");
    }
    assert_compiles(&[("identity.ts", &source)]);
}

#[test]
#[trace("FR-064-AC-25", "FR-068-AC-28")]
fn construct_equality_and_target_losses_follow_the_declared_identity() {
    let read =
        read_ir(CONSTRUCTS.as_bytes(), ImportedExports::Unknown).expect("valid fixture JSON");
    let package = super::generate(&read.bundle, crate::IrLimits::default(), 1000).unwrap();
    assert_eq!(package.files.len(), 7, "{:?}", package.diagnostics);
    assert!(package.diagnostics.iter().all(|entry| !entry.blocking));
    execute_package(
        &package.files,
        r#"
import assert from "node:assert/strict";
import { OrderEquals, OrderLineEquals } from "./compiled/index.js";
assert.equal(OrderEquals({ id: "first" }, { id: "first", note: "changed" }), true);
assert.equal(OrderEquals({ id: "first" }, { id: "second" }), false);
assert.equal(OrderLineEquals({ sku: "one", quantity: 2 }, { quantity: 2, sku: "one" }), true);
assert.equal(OrderLineEquals({ sku: "one", quantity: 2 }, { sku: "one", quantity: 3 }), false);
"#,
    );

    let original: Value = serde_json::from_str(CONSTRUCTS).expect("constructs fixture");
    for display_name in ["OrderLifecycleState", "OrderEquals", "OrderLineEquals"] {
        let mut input = original.clone();
        input["types"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|entry| entry["displayName"] == "OrderStatus")
            .unwrap()["displayName"] = display_name.into();
        let read =
            read_ir(input.to_string().as_bytes(), ImportedExports::Unknown).expect("valid JSON");
        assert!(read.diagnostics().is_empty(), "{:?}", read.diagnostics());
        let refused = super::generate(&read.bundle, crate::IrLimits::default(), 1000).unwrap();
        assert!(refused.files.is_empty());
        let [finding] = refused.diagnostics.as_slice() else {
            panic!("{:?}", refused.diagnostics);
        };
        assert_eq!(
            finding.code,
            "agent-ix.typescript-backend.IDENTIFIER_COLLISION"
        );
        assert!(finding.message.contains(display_name));
        assert!(finding.locus.is_some());
    }
    let mut held = original.clone();
    let types = held["types"].as_array_mut().unwrap();
    let party = types
        .iter()
        .find(|entry| entry["displayName"] == "Party")
        .unwrap()["identity"]
        .clone();
    types
        .iter_mut()
        .find(|entry| entry["displayName"] == "Order")
        .unwrap()["fields"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|field| field["name"] == "status")
        .unwrap()["typeRef"] = party.clone();
    let read = read_ir(held.to_string().as_bytes(), ImportedExports::Unknown).expect("valid JSON");
    assert!(read.diagnostics().is_empty(), "{:?}", read.diagnostics());
    let refused = super::generate(&read.bundle, crate::IrLimits::default(), 1000).unwrap();
    assert!(refused.files.is_empty());
    let [finding] = refused.diagnostics.as_slice() else {
        panic!("{:?}", refused.diagnostics);
    };
    assert_eq!(
        finding.code,
        "agent-ix.typescript-backend.ABSTRACT_TYPE_HELD"
    );
    assert!(finding.pointer.ends_with("/typeRef"));
    assert!(finding.locus.is_some());

    let mut referring = original;
    let types = referring["types"].as_array_mut().unwrap();
    let origin = types
        .iter()
        .find(|entry| entry["displayName"] == "Party")
        .unwrap()["origin"]
        .clone();
    types.push(serde_json::json!({"identity": "ix://agent-ix/orders/PartyRef", "displayName": "PartyRef", "kind": "reference", "target": party, "roles": [], "unknownPolicy": "reject", "origin": origin, "extensions": [], "constraints": []}));
    let read =
        read_ir(referring.to_string().as_bytes(), ImportedExports::Unknown).expect("valid JSON");
    let observed = super::generate(&read.bundle, crate::IrLimits::default(), 1000).unwrap();
    assert_eq!(observed.files.len(), 7, "{:?}", observed.diagnostics);
}

#[test]
#[trace("FR-068-AC-28")]
fn format_and_duration_order_are_target_losses_without_admission_errors() {
    let mut input: Value = serde_json::from_str(INPUT).expect("fixture JSON");
    let types = input["types"].as_array_mut().expect("types");
    let count = types
        .iter_mut()
        .find(|node| node["displayName"] == "Count")
        .expect("Count");
    count["scalar"] = "duration".into();
    count["constraints"][0]["operands"]["value"] = "PT1S".into();
    let mut format = count["constraints"][0].clone();
    format["identity"] = "ix://agent-ix/conformance/constraint/text-custom-format".into();
    format["appliesTo"] = "ix://agent-ix/conformance/Text".into();
    format["keyword"] = "format".into();
    format["operands"] = serde_json::json!({"name": "agent-ix:unknown-format"});
    types
        .iter_mut()
        .find(|node| node["displayName"] == "Text")
        .expect("Text")["constraints"] = vec![format].into();
    let read = read_ir(input.to_string().as_bytes(), ImportedExports::Unknown).expect("valid JSON");
    assert!(read.diagnostics().is_empty(), "{:?}", read.diagnostics());
    let refused = super::generate(&read.bundle, crate::IrLimits::default(), 1000).unwrap();
    assert!(refused.files.is_empty());
    let mut codes = refused
        .diagnostics
        .iter()
        .map(|finding| {
            assert!(finding.blocking);
            assert!(finding.locus.is_some());
            (finding.code, finding.owner.as_str())
        })
        .collect::<Vec<_>>();
    codes.sort_unstable();
    assert_eq!(
        codes,
        [
            (
                "agent-ix.typescript-backend.DURATION_ORDER_NOT_REPRESENTABLE",
                "ix://agent-ix/conformance/Count"
            ),
            (
                "agent-ix.typescript-backend.FORMAT_NOT_IMPLEMENTED",
                "ix://agent-ix/conformance/Text"
            ),
        ]
    );
}

#[test]
#[trace("FR-065-AC-23")]
fn private_package_compiles_and_validates_through_its_named_barrel() {
    let read = read_ir(INPUT.as_bytes(), ImportedExports::Unknown).expect("valid fixture JSON");
    let model = model::resolve(&read.bundle).unwrap_or_else(|error| panic!("{error}"));
    let files = package::render(&model).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        files
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
        [
            "LICENSE",
            "errors.ts",
            "identity.ts",
            "index.ts",
            "package.json",
            "types.ts",
            "validators.ts"
        ]
    );
    let at = |path: &str| {
        files
            .iter()
            .find(|file| file.path == path)
            .expect("package path")
    };
    assert_eq!(
        at("package.json").text,
        include_str!("../../../../test/fixtures/backends/typescript/expected/package.json")
    );
    assert_eq!(at("LICENSE").text, include_str!("../../../../LICENSE"));
    assert_eq!(
        at("package.json").semantic_identities,
        ["ix://agent-ix/conformance"]
    );
    assert_eq!(
        at("types.ts").semantic_identities.len(),
        model.entries.len()
    );
    assert!(at("index.ts").text.contains("\tvalidateNode,\n"));
    assert!(at("index.ts").text.contains("\tNodeRefOf,\n"));
    assert!(!at("index.ts").text.contains("\townMember,"));
    assert!(!at("index.ts").text.contains("export *"));

    execute_package(
        &files,
        r#"
import assert from "node:assert/strict";
import { NodeRefOf, validateNode } from "./compiled/index.js";
const valid = { id: "root", elapsed: 3, children: [NodeRefOf("child")], payload: { kind: "count", value: 2 } };
assert.deepEqual(validateNode(valid), { ok: true, surfaced: [], value: { ...valid, status: "draft" } });
const invalid = validateNode({ ...valid, elapsed: -1, label: undefined });
assert.equal(invalid.ok, false);
assert.deepEqual(invalid.errors.map(({ pointer, code }) => [pointer, code]), [
  ["/elapsed", "agent-ix.conformance.COUNT_MIN"],
  ["/label", "agent-ix.typescript-backend.EXPLICIT_UNDEFINED"],
]);
const hostile = Object.defineProperty({ ...valid }, "id", { get() { throw new Error("id getter invoked"); } });
const refused = validateNode(hostile);
assert.equal(refused.ok, false);
assert.equal(refused.errors[0].code, "agent-ix.typescript-backend.ACCESSOR_MEMBER");
"#,
    );
}

/// Writes the package to a new directory and compiles it with the pinned
/// `tsc` under the strictest flags the package supports.
fn compile_package(files: &[crate::targets::File]) -> tempfile::TempDir {
    let scratch = tempfile::tempdir().expect("generated package directory");
    for file in files {
        fs::write(scratch.path().join(&file.path), &file.text).expect("generated file");
    }
    let compiler = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../node_modules/.bin/tsc");
    let compiled = Command::new(compiler)
        .current_dir(scratch.path())
        .args([
            "--strict",
            "--exactOptionalPropertyTypes",
            "--noUnusedLocals",
            "--noUnusedParameters",
            "--target",
            "ES2022",
            "--module",
            "NodeNext",
            "--outDir",
            "compiled",
            "index.ts",
        ])
        .output()
        .expect("pinned TypeScript compiler");
    assert!(
        compiled.status.success(),
        "{}{}",
        String::from_utf8_lossy(&compiled.stdout),
        String::from_utf8_lossy(&compiled.stderr)
    );
    scratch
}

fn execute_package(files: &[crate::targets::File], script: &str) {
    let scratch = compile_package(files);
    let runtime = Command::new("node")
        .current_dir(scratch.path())
        .args(["--input-type=module", "--eval", script])
        .output()
        .expect("run generated package with Node");
    assert!(
        runtime.status.success(),
        "{}{}",
        String::from_utf8_lossy(&runtime.stdout),
        String::from_utf8_lossy(&runtime.stderr)
    );
}

#[test]
#[trace("FR-066-AC-36")]
fn field_local_constraints_run_at_the_field_with_the_effective_wire() {
    let mut input: Value = serde_json::from_str(INPUT).expect("fixture JSON");
    let declarations = input["types"].as_array_mut().expect("types");
    let origin = declarations
        .iter()
        .find(|node| node["displayName"] == "Count")
        .expect("Count")["origin"]
        .clone();
    let fields = declarations
        .iter_mut()
        .find(|node| node["displayName"] == "Node")
        .expect("Node")["fields"]
        .as_array_mut()
        .expect("fields");
    for (field, keyword, value, code) in [
        (
            "id",
            "minLength",
            serde_json::json!(4),
            "agent-ix.conformance.NODE_ID_MIN_LENGTH",
        ),
        (
            "elapsed",
            "max",
            serde_json::json!("9007199254740993"),
            "agent-ix.conformance.NODE_ELAPSED_MAX",
        ),
    ] {
        let field_row = fields
            .iter_mut()
            .find(|row| row["name"] == field)
            .expect("field");
        let local = serde_json::json!({
            "identity": format!("ix://agent-ix/conformance/constraint/node-{field}-local"),
            "keyword": keyword,
            "operands": { "value": value },
            "appliesTo": field_row["identity"],
            "diagnosticCode": code,
            "origin": origin,
        });
        field_row["constraints"] = vec![local].into();
    }
    let read = read_ir(input.to_string().as_bytes(), ImportedExports::Unknown).expect("valid JSON");
    assert!(read.diagnostics().is_empty(), "{:?}", read.diagnostics());
    let model = model::resolve(&read.bundle).unwrap_or_else(|error| panic!("{error}"));
    let files = package::render(&model).unwrap_or_else(|error| panic!("{error}"));
    let types = &files
        .iter()
        .find(|file| file.path == "types.ts")
        .unwrap()
        .text;
    assert!(types.contains("readonly elapsed: string;"));
    assert!(types.contains("export type Millis = number;"));
    execute_package(
        &files,
        r#"
import assert from "node:assert/strict";
import { validateNode, validateMillis } from "./compiled/index.js";
assert.equal(validateMillis(9).ok, true);
assert.equal(validateNode({ id: "root", elapsed: "9007199254740993" }).ok, true);
const invalid = validateNode({ id: "x", elapsed: "9007199254740994" });
assert.equal(invalid.ok, false);
assert.deepEqual(invalid.errors.map(({ pointer, code }) => [pointer, code]), [
  ["/elapsed", "agent-ix.conformance.NODE_ELAPSED_MAX"],
  ["/id", "agent-ix.conformance.NODE_ID_MIN_LENGTH"],
]);
"#,
    );
}

#[test]
#[trace(
    "TC-1979",
    "FR-064-AC-7",
    "FR-064-AC-8",
    "FR-064-AC-15",
    "FR-064-AC-29",
    "FR-157-AC-15"
)]
fn declaration_fixture_matches_the_current_typescript_projection() {
    let current = FROZEN
        .split_once("\n\n")
        .expect("license header")
        .1
        .replace(
            "export type Millis = Count;",
            "export type Millis = number;",
        );
    let result = render(INPUT);
    assert_eq!(result, current);
    let mut permuted: Value = serde_json::from_str(INPUT).expect("fixture JSON");
    permuted["types"].as_array_mut().expect("types").reverse();
    assert_eq!(render(&permuted.to_string()), result);
}

#[test]
#[trace("FR-064-AC-28")]
fn integer_alias_width_preserves_the_target_and_exact_safe_boundary() {
    let mut input: Value = serde_json::from_str(INPUT).expect("fixture JSON");
    let nodes = input["types"].as_array().expect("types");
    let base = nodes
        .iter()
        .find(|node| node["displayName"] == "Count")
        .expect("Count");
    let mut max = base["constraints"][0].clone();
    max["identity"] = "ix://agent-ix/conformance/constraint/millis-max".into();
    max["keyword"] = "max".into();
    max["appliesTo"] = "ix://agent-ix/conformance/Millis".into();
    max["diagnosticCode"] = "agent-ix.conformance.MILLIS_MAX".into();
    let alias = nodes
        .iter()
        .position(|node| node["displayName"] == "Millis")
        .expect("Millis");
    for (bound, expected) in [
        ("18446744073709551615", "string"),
        ("9007199254740991", "number"),
        ("100", "number"),
    ] {
        max["operands"]["value"] = bound.into();
        input["types"][alias]["constraints"] = vec![max.clone()].into();
        let result = render(&input.to_string());
        assert!(result.contains("export type Count = number;"));
        assert!(result.contains(&format!("export type Millis = {expected};")));
    }
}

#[test]
#[trace("FR-064-AC-25")]
fn construct_projection_carries_declared_method_states_and_effective_fields() {
    let result = render(CONSTRUCTS);
    let (_, order) = result
        .split_once("export interface Order {\n")
        .expect("Order declaration");
    let (order, _) = order.split_once("}\n").expect("Order declaration end");
    assert_eq!(order.matches("readonly id: UUID;").count(), 1);
    assert_eq!(
        order
            .matches("readonly labels?: readonly String[];")
            .count(),
        1
    );
    assert!(result.contains("export interface OrderRepository {\n\tfindById(id: UUID): Order | undefined;\n\tsave(order: Order): Order;\n}"));
    assert!(result.contains("export type OrderLifecycleState = \"placed\" | \"shipped\";"));
    assert!(!result.contains("export interface Ordering"));
}

/// `node` as a new definition: its identity, and every identity under it, take
/// `name`, and an identity outside the definition's own, such as a variant's or a
/// constraint's, and a diagnostic code take it as a suffix.
fn definition_named(node: &Value, name: &str) -> Value {
    fn rewrite(value: &mut Value, from: &str, to: &str, name: &str) {
        match value {
            Value::String(text) => {
                if text == from {
                    *text = to.to_owned();
                } else if let Some(rest) = text.strip_prefix(&format!("{from}/")) {
                    *text = format!("{to}/{rest}");
                }
            }
            Value::Array(items) => {
                for item in items {
                    rewrite(item, from, to, name);
                }
            }
            Value::Object(members) => {
                for (key, member) in members.iter_mut() {
                    rewrite(member, from, to, name);
                    let suffixed = match key.as_str() {
                        "identity" => member
                            .as_str()
                            .filter(|text| !text.starts_with(to))
                            .map(|text| format!("{text}-{name}")),
                        "diagnosticCode" => member
                            .as_str()
                            .map(|text| format!("{text}_{}", name.to_uppercase())),
                        _ => None,
                    };
                    if let Some(suffixed) = suffixed {
                        *member = suffixed.into();
                    }
                }
            }
            _ => {}
        }
    }
    let from = node["identity"].as_str().expect("identity").to_owned();
    let to = format!("ix://agent-ix/conformance/{name}");
    let mut renamed = node.clone();
    rewrite(&mut renamed, &from, &to, name);
    renamed["displayName"] = name.into();
    renamed
}

#[test]
#[trace("TC-2020", "FR-064-AC-30")]
fn a_definition_named_like_a_global_the_package_refers_to_still_compiles() {
    const GLOBALS: &[&str] = &[
        "Array",
        "ArrayBuffer",
        "Awaited",
        "BigInt",
        "Boolean",
        "DataView",
        "Date",
        "Error",
        "Exclude",
        "Extract",
        "Float32Array",
        "Function",
        "Infinity",
        "Intl",
        "Iterable",
        "Iterator",
        "JSON",
        "Map",
        "Math",
        "NaN",
        "NonNullable",
        "Number",
        "Object",
        "Omit",
        "Partial",
        "Pick",
        "Promise",
        "Readonly",
        "ReadonlyArray",
        "ReadonlyMap",
        "ReadonlySet",
        "Record",
        "Reflect",
        "RegExp",
        "Required",
        "Set",
        "String",
        "Symbol",
        "TextDecoder",
        "TextEncoder",
        "Uint8Array",
        "WeakMap",
        "WeakSet",
        "globalThis",
    ];
    let original: Value = serde_json::from_str(INPUT).expect("fixture JSON");
    for kind in [
        "Text", "Millis", "Status", "TextList", "TextMap", "Payload", "NodeRef", "Node",
    ] {
        let template = original["types"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["displayName"] == kind)
            .expect("template definition");
        let mut input = original.clone();
        input["types"]
            .as_array_mut()
            .unwrap()
            .extend(GLOBALS.iter().map(|name| definition_named(template, name)));
        let read =
            read_ir(input.to_string().as_bytes(), ImportedExports::Unknown).expect("valid JSON");
        assert!(
            read.diagnostics().is_empty(),
            "{kind}: {:?}",
            read.diagnostics()
        );
        let model = model::resolve(&read.bundle).unwrap_or_else(|error| panic!("{kind}: {error}"));
        for name in GLOBALS {
            let rendered = model
                .entries
                .iter()
                .find(|entry| {
                    entry
                        .authored
                        .get("displayName")
                        .and_then(|value| value.as_str())
                        == Some(*name)
                })
                .map(|entry| entry.name.as_str());
            let expected = if *name == "Record" { "Record_" } else { name };
            assert_eq!(rendered, Some(expected), "{kind}: {name}");
        }
        let files = package::render(&model).unwrap_or_else(|error| panic!("{kind}: {error}"));
        compile_package(&files);
    }
}
