use agent_ix_semantic_ir::json::{parse, Json};
use ix_trace_rs::trace;
use std::{fs, path::Path, process::Command};

#[trace("FR-082-AC-26")]
#[test]
fn kernel_ir_command_only_reads_declared_schema_documents() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bundle = root.join("packages/semantic-kernel/bundle.json");
    let inventory = root.join("packages/semantic-core/inventory.json");
    let schema_root = root.join("packages/semantic-core/generated/json-schema");
    let declaration = parse(&fs::read_to_string(&bundle).unwrap()).unwrap();
    let documents = declaration
        .get("documents")
        .and_then(Json::as_array)
        .unwrap();
    let scratch = tempfile::tempdir().unwrap();
    for file in documents {
        let file = file.as_str().unwrap();
        fs::copy(schema_root.join(file), scratch.path().join(file)).unwrap();
    }
    fs::write(scratch.path().join("Unenumerated.json"), "malformed").unwrap();
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .args(["kernel-ir", "--bundle"])
            .arg(&bundle)
            .arg("--inventory")
            .arg(&inventory)
            .arg("--schema-root")
            .arg(scratch.path())
            .output()
            .unwrap()
    };
    let output = run();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        output.stdout,
        include_bytes!("../../../packages/semantic-kernel/semantic-ir.json")
    );
    let file = documents[0].as_str().unwrap();
    fs::write(scratch.path().join(file), r#"{"maxLength":1}"#).unwrap();
    let refused = run();
    assert_eq!(refused.status.code(), Some(1), "{refused:?}");
    assert!(refused.stdout.is_empty());
    assert!(String::from_utf8_lossy(&refused.stderr).contains(&format!("{file}/maxLength")));
}
