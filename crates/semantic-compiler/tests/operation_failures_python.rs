//! FR-157: the generated Python packages of both profiles, imported and run.
//!
//! A Rust consumer that embeds the interpreter imports each generated package,
//! looks every failing operation up in `OPERATION_FAILURES`, builds its
//! exception around an instance of the failure type, raises it and catches it.

use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const BASE: &str =
    include_str!("../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json");

/// A Rust consumer that raises and catches each declared failure.
const DRIVER: &str = r#"//! Raises each operation's declared failure against one generated package.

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
        let root = py.import(package.as_str()).unwrap();
        let table = root.getattr("OPERATION_FAILURES").unwrap();
        let adapter = py.import("pydantic").unwrap().getattr("TypeAdapter").unwrap();
        rows.iter()
            .map(|row| {
                let operation = row["operation"].as_str().expect("operation");
                let class = table.get_item(operation).unwrap();
                let name: String = class.getattr("__name__").unwrap().extract().unwrap();
                let module = row["module"].as_str().expect("module");
                let module = if module == "builtins" {
                    py.import("builtins").unwrap()
                } else {
                    py.import(format!("{package}.{module}")).unwrap()
                };
                let model = module.getattr(row["model"].as_str().expect("model")).unwrap();
                let depth = PyDict::new(py);
                depth.set_item("_parent_depth", 0).unwrap();
                let instance = adapter
                    .call((model,), Some(&depth))
                    .unwrap()
                    .call_method1("validate_json", (row["value"].to_string(),))
                    .unwrap();
                let raised = PyErr::from_value(class.call1((&instance,)).unwrap());
                let exception = raised.value(py);
                json!({
                    "operation": operation,
                    "class": name,
                    "caught": raised.is_instance(py, &class),
                    "isException": raised.is_instance_of::<pyo3::exceptions::PyException>(py),
                    "carries": exception.getattr("error").unwrap().eq(&instance).unwrap(),
                    "exported": root.getattr(name.as_str()).unwrap().is(&class),
                })
            })
            .collect()
    });
    println!("{}", serde_json::to_string(&answers).expect("answers"));
}
"#;

/// The constructs fixture in which each failure-type shape is declared by an
/// operation: a union shared by two interface operations, one of them with no
/// return type, an alias, a record and a native scalar.
fn failing() -> Value {
    let mut ir: Value = serde_json::from_str(BASE).expect("constructs fixture");
    let origin = json!({"source": {
        "path": "spec/functional/EV-001-order-placed.md",
        "sourceIdentity": "ix://agent-ix/orders/spec",
        "startColumn": 1,
        "startLine": 1
    }});
    ir["types"].as_array_mut().unwrap().push(json!({
        "identity": "ix://agent-ix/orders/SaveRejected",
        "displayName": "SaveRejected",
        "kind": "union",
        "roles": [],
        "constraints": [],
        "extensions": [],
        "unknownPolicy": "reject",
        "variants": [
            {
                "identity": "ix://agent-ix/orders/SaveRejected/Placed",
                "name": "Placed",
                "payloadType": "ix://agent-ix/orders/EV-001",
                "origin": origin
            },
            {
                "identity": "ix://agent-ix/orders/SaveRejected/Gone",
                "name": "Gone",
                "origin": origin
            }
        ],
        "origin": origin
    }));
    for (operation, failure) in [
        ("RP-001/save", "SaveRejected"),
        ("RP-001/findById", "SaveRejected"),
        ("OP-001/clear", "FR-001Note"),
        ("OP-001/addLine", "EV-001"),
    ] {
        declare(
            &mut ir,
            operation,
            &format!("ix://agent-ix/orders/{failure}"),
        );
    }
    declare(&mut ir, "SM-001/advance", "ix://filament/native/String");
    ir
}

fn declare(ir: &mut Value, operation: &str, failure: &str) {
    let identity = format!("ix://agent-ix/orders/{operation}");
    let operation = ir["types"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .filter_map(|ty| ty.get_mut("operations")?.as_array_mut())
        .flatten()
        .find(|candidate| candidate["identity"] == identity.as_str())
        .expect("fixture operation");
    operation["fails"] = json!({"typeRef": failure});
    if operation["name"] == "save" {
        operation.as_object_mut().unwrap().remove("returns");
    }
}

fn rows() -> Value {
    let placed = json!({
        "orderId": "3f2b8c0e-5d1a-4e7b-9c2d-1a2b3c4d5e6f",
        "placedAt": "2026-01-01T00:00:00Z"
    });
    json!([
        {"operation": "OrderRepository.save", "module": "SaveRejected", "model": "SaveRejected",
         "value": {"kind": "Gone"}, "class": "SaveRejectedFailure"},
        {"operation": "OrderRepository.findById", "module": "SaveRejected", "model": "SaveRejected",
         "value": {"kind": "Placed", "value": placed}, "class": "SaveRejectedFailure"},
        {"operation": "Basket.clear", "module": "OrderNote", "model": "OrderNote",
         "value": "out of stock", "class": "OrderNoteFailure"},
        {"operation": "Basket.addLine", "module": "OrderPlaced", "model": "OrderPlaced",
         "value": placed, "class": "OrderPlacedFailure"},
        {"operation": "OrderLifecycle.advance", "module": "builtins", "model": "str",
         "value": "refused", "class": "StringFailure"}
    ])
}

fn site_packages(root: &Path) -> PathBuf {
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

fn raise_and_catch(target: &str) {
    let scratch = tempfile::tempdir().unwrap();
    let ir = scratch.path().join("ir.json");
    fs::write(&ir, serde_json::to_vec(&failing()).unwrap()).unwrap();
    let package = "generated_models";
    let site_root = scratch.path().join("site");
    fs::create_dir(&site_root).unwrap();
    let generated = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", target, "--ir"])
        .arg(&ir)
        .arg("--out-root")
        .arg(site_root.join(package))
        .output()
        .unwrap();
    assert!(
        generated.status.success(),
        "{target}: {}",
        String::from_utf8_lossy(&generated.stdout)
    );
    let consumer = scratch.path().join("consumer");
    fs::create_dir_all(consumer.join("src")).unwrap();
    fs::write(consumer.join("src/main.rs"), DRIVER).unwrap();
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
    let rows = rows();
    let rows_path = scratch.path().join("rows.json");
    fs::write(&rows_path, rows.to_string()).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let site = site_packages(&root);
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
        "{target}: {}",
        String::from_utf8_lossy(&run.stderr)
    );
    let answers: Vec<Value> = serde_json::from_slice(&run.stdout).expect("driver answers");
    let rows = rows.as_array().unwrap();
    assert_eq!(answers.len(), rows.len());
    for (answer, row) in answers.iter().zip(rows) {
        let expected = json!({
            "operation": row["operation"],
            "class": row["class"],
            "caught": true,
            "isException": true,
            "carries": true,
            "exported": true
        });
        assert_eq!(answer, &expected, "{target}");
    }
}

#[trace("TC-1978", "FR-157-AC-12", "FR-157-AC-13", "FR-157-AC-25")]
#[test]
fn the_generated_pydantic_package_raises_and_catches_each_declared_failure() {
    raise_and_catch("python-pydantic-v2");
}

#[trace("TC-1978", "FR-157-AC-12", "FR-157-AC-13", "FR-157-AC-25")]
#[test]
fn the_generated_dataclass_package_raises_and_catches_each_declared_failure() {
    raise_and_catch("python-dataclass");
}
