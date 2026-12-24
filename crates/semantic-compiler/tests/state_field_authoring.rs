//! Both public compiler frontends use the released business construct declaration.
use ix_trace_rs::trace;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const SPEC: &str =
    "---\ntype: master-requirements\nname: orders\norg: agent-ix\ntitle: Orders\n---\n# Orders\n";
const STATUS: &str = r#"---
id: EN-001
title: Order Status
object: enumeration
type: enumeration
name: OrderStatus
---
# EN-001: Order Status

## Values
| Value | Description |
|-------|-------------|
| placed | Placed |
| shipped | Shipped |
"#;
const MACHINE: &str = r#"---
id: SM-001
title: Order Lifecycle
object: state_machine
type: state_machine
name: OrderLifecycle
relationships:
  - target: EN-001
    type: references
---
# SM-001: Order Lifecycle

## Properties
| Field | Type | Multiplicity | Constraints |
|-------|------|--------------|-------------|
| current | OrderStatus | 1 | |

## Operations
### advance

Returns: OrderStatus [1]

## States
| State | Description |
|-------|-------------|
| placed | Placed |
| shipped | Shipped |

## Transitions
| From | To | Trigger | Guard | Emits |
|------|----|---------|-------|-------|
| placed | shipped | advance | | |
| placed | shipped | advance | | |
"#;
const SOURCE: &str = r#"using AgentIx.Semantic.Decorators;
namespace AgentIx.Semantic;

enum EN_001 { placed, shipped }

@stateMachine("agent-ix/spec-objects-business", "state_machine", "current")
@transition("placed", "advance", "shipped")
@transition("placed", "advance", "shipped")
model SM_001 { current: EN_001; }

@operations("SM_001")
interface OrderOperations { advance(): EN_001; }
"#;
const MANIFEST: &str = include_str!(
    "../../../test/fixtures/compiler/shared/typespec/records-and-scalars/package-manifest.json"
);

fn run(dialect: &str, package: &Path, roots: &[&Path], out: &Path) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"));
    command
        .args(["compile", "--dialect", dialect, "--package"])
        .arg(package);
    for root in roots {
        command.arg("--module").arg(root);
    }
    if dialect == "typespec" {
        command.args(["--entrypoint", "types/main.tsp"]);
    }
    command
        .arg("--out")
        .arg(out)
        .arg("--diagnostics")
        .arg(out.with_extension("json.diagnostics.json"))
        .output()
        .unwrap()
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn compile(dialect: &str, package: &Path, roots: &[&Path], out: &Path) -> Value {
    let result = run(dialect, package, roots, out);
    assert!(
        result.status.success(),
        "{:?}\n{}",
        result.status,
        String::from_utf8_lossy(&result.stderr)
    );
    read(out)
}

fn machine(ir: &Value) -> &Value {
    ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["identity"] == "ix://agent-ix/orders/SM-001")
        .unwrap()
}

fn compare(bundle: &Value, typespec: &Value, version: &str) {
    let kind = &machine(bundle)["kind"];
    let entry = |ir: &Value| {
        ir["constructs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["kind"] == *kind)
            .unwrap()
            .clone()
    };
    let left = entry(bundle);
    assert_eq!(left, entry(typespec));
    assert_eq!(left["moduleVersion"], version);
    assert_eq!(
        left["construct"]["references"]["transitions"],
        serde_json::json!(["business:event-like"])
    );
    let owner = "ix://agent-ix/orders/SM-001";
    for ir in [bundle, typespec] {
        let one = machine(ir);
        assert_eq!(one["stateField"], format!("{owner}/current"));
        for (ordinal, transition) in one["transitions"].as_array().unwrap().iter().enumerate() {
            assert_eq!(
                transition["identity"],
                format!("{owner}/transition{ordinal}")
            );
            assert_eq!(transition["from"], format!("{owner}/placed"));
            assert_eq!(transition["to"], format!("{owner}/shipped"));
            assert_eq!(transition["trigger"], format!("{owner}/advance"));
        }
        assert_eq!(one["transitions"].as_array().unwrap().len(), 2);
    }
}

fn copy_module(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_module(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[trace("TC-2392", "TC-2393", "FR-052-AC-22", "FR-053-AC-21", "FR-143-AC-18")]
#[test]
fn state_field_round_trips_through_the_released_module() {
    let root = |name| {
        PathBuf::from(
            std::env::var_os(name)
                .unwrap_or_else(|| panic!("set {name} to its released module root")),
        )
    };
    let business = root("FCD_STATE_FIELD_BUSINESS_MODULE");
    let process = root("FCD_STATE_FIELD_PROCESS_MODULE");
    let roots = [business.as_path(), process.as_path()];
    let manifest_text = fs::read_to_string(business.join("manifest.yaml")).unwrap();
    let version = manifest_text
        .lines()
        .find_map(|line| line.strip_prefix("version: "))
        .expect("the module manifest has a version");
    let scratch = tempfile::tempdir().unwrap();
    let bundle = scratch.path().join("bundle");
    fs::create_dir_all(bundle.join("spec/functional")).unwrap();
    fs::write(bundle.join("spec/spec.md"), SPEC).unwrap();
    fs::write(bundle.join("spec/functional/EN-001-status.md"), STATUS).unwrap();
    let machine_path = bundle.join("spec/functional/SM-001-lifecycle.md");
    let tsp = scratch.path().join("typespec");
    fs::create_dir_all(tsp.join("types")).unwrap();
    let source = tsp.join("types/main.tsp");
    fs::write(
        tsp.join("package-manifest.json"),
        MANIFEST.replace("agent-ix/records-and-scalars", "agent-ix/orders"),
    )
    .unwrap();
    fs::write(&source, SOURCE).unwrap();
    let out = |name: &str| scratch.path().join(name);
    fs::write(
        &machine_path,
        format!("{MACHINE}\n## State Field\n\n`current`\n"),
    )
    .unwrap();
    let bundle_ir = compile("spec-bundle", &bundle, &roots, &out("bundle.json"));
    let tsp_ir = compile("typespec", &tsp, &roots, &out("tsp.json"));
    compare(&bundle_ir, &tsp_ir, version);

    let variation = scratch.path().join("varied-business");
    copy_module(&business, &variation);
    let manifest = variation.join("manifest.yaml");
    let altered = manifest_text
        .replacen(&format!("\nversion: {version}\n"), "\nversion: 99.0.0\n", 1)
        .replace(
            "    rules: [min_operations]\n    meaning: filament.meaning.model.state-machine/v1",
            "    rules: []\n    meaning: filament.meaning.model.state-machine/v1",
        );
    assert_ne!(manifest_text, altered);
    fs::write(manifest, altered).unwrap();
    let varied = [variation.as_path(), process.as_path()];
    let new_bundle = compile("spec-bundle", &bundle, &varied, &out("varied-bundle.json"));
    let new_tsp = compile("typespec", &tsp, &varied, &out("varied-tsp.json"));
    compare(&new_bundle, &new_tsp, "99.0.0");
    assert!(!new_bundle["constructs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["kind"] == machine(&new_bundle)["kind"])
        .unwrap()["construct"]["rules"]
        .to_string()
        .contains("min_operations"));

    let blocked = |name: &str, machine: &str, body: &str| {
        fs::write(&machine_path, format!("{machine}\n## State Field\n{body}")).unwrap();
        let ir_path = out(name);
        let result = run("spec-bundle", &bundle, &roots, &ir_path);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(!ir_path.exists());
        read(&out(&format!("{name}.diagnostics.json")))
    };
    let heading = MACHINE.lines().count() + 2;
    for (name, body, code, line) in [
        ("empty.json", "", "ARTIFACT_NOT_LOWERED", heading),
        (
            "unknown.json",
            "\n`unavailable`\n",
            "ARTIFACT_NOT_LOWERED",
            heading,
        ),
        (
            "malformed.json",
            "\nnot an inline identifier\n",
            "ENGINE_DIAGNOSTIC",
            heading + 2,
        ),
    ] {
        let diagnostics = blocked(name, MACHINE, body);
        assert!(
            diagnostics
                .as_array()
                .unwrap()
                .iter()
                .any(|diagnostic| diagnostic["blocking"] == true
                    && diagnostic["code"]
                        .as_str()
                        .is_some_and(|actual| actual.ends_with(code))
                    && diagnostic["locus"]["startLine"] == line
                    && (name != "unknown.json" || diagnostic["locus"]["endLine"] == heading + 2)),
            "{diagnostics:#}"
        );
    }
    let inadmissible = blocked(
        "inadmissible.json",
        &MACHINE.replace("OrderStatus | 1 |", "OrderStatus | 0..1 |"),
        "\n`current`\n",
    );
    assert!(
        inadmissible
            .as_array()
            .unwrap()
            .iter()
            .any(
                |entry| entry["causes"][0]["code"] == "agent-ix.semantic-ir.INVALID_STATE_FIELD"
                    && entry["causes"][0]["locus"]["startLine"] == heading
                    && entry["causes"][0]["locus"]["endLine"] == heading + 2
            ),
        "{inadmissible:#}"
    );
    let ancestor = bundle.join("spec/functional/SM-004-ancestor.md");
    fs::write(
        &ancestor,
        MACHINE
            .replace("SM-001", "SM-004")
            .replace("OrderLifecycle", "AncestorLifecycle"),
    )
    .unwrap();
    let specializes = MACHINE.replace(
        "relationships:\n",
        "relationships:\n  - target: SM-004\n    type: specializes\n",
    );
    let ambiguous = blocked("ambiguous.json", &specializes, "\n`current`\n");
    assert!(
        ambiguous
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["message"]
                .as_str()
                .is_some_and(|message| message.contains("must name exactly one effective field"))
                && entry["locus"]["startLine"] == heading + 2
                && entry["locus"]["endLine"] == heading + 4),
        "{ambiguous:#}"
    );
    fs::remove_file(ancestor).unwrap();
    fs::write(&machine_path, MACHINE).unwrap();
    let unbound = compile("spec-bundle", &bundle, &roots, &out("unbound.json"));
    assert!(machine(&unbound).get("stateField").is_none());

    let refused_tsp = |name: &str, source_text: &str, loaded: &[&Path], code: &str, line: usize| {
        fs::write(&source, source_text).unwrap();
        let ir_path = out(name);
        let result = run("typespec", &tsp, loaded, &ir_path);
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(!ir_path.exists());
        let diagnostics = read(&out(&format!("{name}.diagnostics.json")));
        assert!(
            diagnostics
                .as_array()
                .unwrap()
                .iter()
                .any(|diagnostic| diagnostic["code"]
                    .as_str()
                    .is_some_and(|actual| actual.ends_with(code))
                    && diagnostic["locus"]["startLine"] == line),
            "{diagnostics:#}"
        );
    };
    refused_tsp(
        "missing-module.json",
        SOURCE,
        &[],
        "INVALID_DECORATOR_ARGUMENT",
        6,
    );
    refused_tsp(
        "wrong-kind.json",
        &SOURCE.replace("\"state_machine\"", "\"enumeration\""),
        &roots,
        "INVALID_DECORATOR_ARGUMENT",
        6,
    );
    refused_tsp(
        "subtype.json",
        &SOURCE
            .replace("enum EN_001", "model Parent {} enum EN_001")
            .replace("model SM_001 {", "model SM_001 extends Parent {"),
        &roots,
        "UNSUPPORTED_DECLARATION",
        6,
    );
    refused_tsp(
        "missing-field.json",
        &SOURCE.replace("\"current\"", "\"absent\""),
        &roots,
        "INVALID_DECORATOR_ARGUMENT",
        6,
    );
    refused_tsp(
        "unknown-trigger.json",
        &SOURCE.replace("\"advance\"", "\"absent\""),
        &roots,
        "INVALID_DECORATOR_ARGUMENT",
        7,
    );
    refused_tsp(
        "undeclared-machine.json",
        &SOURCE.replace(
            "@stateMachine(\"agent-ix/spec-objects-business\", \"state_machine\", \"current\")",
            "",
        ),
        &roots,
        "UNSUPPORTED_DECLARATION",
        7,
    );
    let relationship =
        r#"@relationship("references", "traceability", "ix://agent-ix/orders/EN-001")"#;
    let bound_with_relationship =
        SOURCE.replace("model SM_001", &format!("{relationship}\nmodel SM_001"));
    refused_tsp(
        "bound-relationship.json",
        &bound_with_relationship,
        &roots,
        "NODES_ON_NON_RECORD",
        9,
    );
    let record_with_relationship = bound_with_relationship
        .lines()
        .filter(|line| !line.starts_with("@stateMachine") && !line.starts_with("@transition"))
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&source, record_with_relationship).unwrap();
    let record = compile("typespec", &tsp, &roots, &out("record-relationship.json"));
    assert_eq!(machine(&record)["kind"], "record");
    assert_eq!(
        machine(&record)["relationships"][0]["targetEnd"]["type"],
        "ix://agent-ix/orders/EN-001"
    );
    assert_eq!(machine(&record)["operations"][0]["name"], "advance");
}
