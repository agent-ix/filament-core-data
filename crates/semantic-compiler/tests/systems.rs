//! Read the declarations through generated APIs, not just the IR or manifests.
use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn run(command: &mut Command) -> String {
    let output = command.output().expect("run target consumer");
    assert!(output.status.success(), "{command:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

fn compile(bundle: &str, out: &Path) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    run(Command::new("node")
        .current_dir(&root)
        .env(
            "SEMANTIC_COMPILER_BIN",
            env!("CARGO_BIN_EXE_semantic-compiler"),
        )
        .env("CARGO_BUILD_JOBS", "4")
        .arg("scripts/spec-to-targets.mjs")
        .arg(format!(
            "crates/extraction-frontend/fixtures/{bundle}/expected/semantic-ir.json"
        ))
        .arg(out)
        .arg("--compile"));
}

#[trace("TC-1970", "FR-142-AC-20")]
#[test]
fn architecture_members_survive_all_targets() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let scratch = tempfile::tempdir().unwrap();
    let out = scratch.path();
    compile("architecture", out);
    compile("business", &out.join("business"));

    let schema = |name: &str| -> Value {
        serde_json::from_slice(&fs::read(out.join(format!("json-schema/{name}.json"))).unwrap())
            .unwrap()
    };
    let types = fs::read_to_string(out.join("typescript/types.ts")).unwrap();
    for name in ["Flow", "Flow2"] {
        let interface = schema(name);
        assert_eq!(interface["not"], json!({}));
        let rate = &interface["x-agent-ix-interface-fields"][0];
        assert_eq!(rate["identity"], "ix://agent-ix/architecture/Flow/rate");
        assert_eq!(rate["typeRef"], "ix://agent-ix/architecture/Count");
        assert!(types.contains(&format!(
            "export interface {name} {{\n\treadonly rate: Count;"
        )));
    }
    assert_eq!(schema("Flow")["x-agent-ix-operations"], json!([]));
    assert_eq!(schema("Flow2")["x-agent-ix-operations"][0]["name"], "reset");
    assert!(types.contains("reset(): void;"));
    let ir: Value = serde_json::from_str(include_str!(
        "../../extraction-frontend/fixtures/architecture/expected/semantic-ir.json"
    ))
    .unwrap();
    for ty in ir["types"].as_array().unwrap() {
        let name = ty["displayName"].as_str().unwrap();
        let doc = schema(name);
        for key in [
            "featureOrder",
            "direction",
            "interfaceType",
            "multiplicity",
            "declaredType",
            "flowDirection",
            "sourceEnd",
            "targetEnd",
            "sourceElement",
            "targetElement",
        ] {
            if let Some(value) = ty.get(key) {
                assert_eq!(&doc["x-agent-ix-structure"][key], value, "{name}.{key}");
                let block = types
                    .split_once(&format!("export const {name} = {{"))
                    .unwrap()
                    .1
                    .split_once("} as const;")
                    .unwrap()
                    .0;
                assert!(block.contains(&format!("{key}:")), "{name}.{key}");
                if value.is_string() {
                    assert!(block.contains(&value.to_string()));
                }
            }
        }
    }

    for profile in ["python-dataclass", "python-pydantic-v2"] {
        let docs = run(Command::new("poetry")
            .current_dir(&root)
            .env("PYTHONPATH", out)
            .args(["run", "python", "-m", "pydoc"])
            .args(
                [
                    "constructs.Flow",
                    "constructs.Flow2",
                    "pump_out.PumpOut",
                    "sys_pump.SysPump",
                    "pipe.Pipe",
                    "pump_alloc.PumpAlloc",
                    "tank_in.TankIn",
                ]
                .map(|ty| format!("{profile}.{ty}")),
            ));
        assert_eq!(docs.matches("rate(self)").count(), 2);
        for member in [
            "reset(self)",
            "direction = 'out'",
            "direction = 'in'",
            "interfaceType = 'ix://agent-ix/architecture/Flow'",
            "declaredType = 'ix://agent-ix/architecture/Pump'",
            "flowDirection = 'source-to-target'",
            "sourceElement = 'ix://agent-ix/architecture/Pump/run'",
            "targetElement = 'ix://agent-ix/architecture/sys_pump'",
            "sourceEnd =",
            "targetEnd =",
            "multiplicity =",
            "featureOrder =",
        ] {
            assert!(docs.contains(member), "{profile} missing {member}");
        }
        let fields = if profile == "python-dataclass" {
            "__pydantic_fields__"
        } else {
            "model_fields"
        };
        assert_eq!(docs.matches(&format!("{fields} = {{}}")).count(), 5);
    }

    let rust = out.join("rust");
    fs::create_dir(rust.join("examples")).unwrap();
    fs::write(
        rust.join("examples/consumer.rs"),
        include_str!("fixtures/architecture_consumer.rs"),
    )
    .unwrap();
    run(Command::new(env!("CARGO"))
        .current_dir(rust)
        .env("CARGO_TARGET_DIR", out.join("target"))
        .args(["run", "--offline", "-j", "4", "--example", "consumer"]));
}
