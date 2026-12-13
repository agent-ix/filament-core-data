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

#[trace("TC-1064", "FR-087-AC-19")]
#[test]
fn kernel_gap_matches_strict_type_checking_in_each_family() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let gap: serde_json::Value = serde_json::from_str(include_str!(
        "../../../python_backend/qualification/kernel-gaps.json"
    ))
    .unwrap();
    assert_eq!(gap["finding"], "F1");
    assert_eq!(gap["blockedCriterion"], "FR-087-AC-12");
    assert_eq!(gap["evidence"], "TC-1064");
    assert_eq!(
        gap["construct"],
        "ConstraintKeyword.format shadows str.format"
    );
    assert_eq!(gap["closableByPreparation"], false);
    assert!(!gap["disposition"].as_str().unwrap().trim().is_empty());

    // Repeat TC-1064's strict check with structured output to identify each family.
    let packages = Path::new("packages/semantic-kernel/python");
    let cache = tempfile::tempdir().unwrap();
    let output = Command::new("poetry")
        .current_dir(&root)
        .env("MYPYPATH", root.join("packages/semantic-kernel"))
        .args([
            "run",
            "mypy",
            "--strict",
            "--no-error-summary",
            "-O",
            "json",
            "--cache-dir",
        ])
        .arg(cache.path())
        .arg(packages)
        .arg("packages/semantic-kernel/examples/python")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    let mut families = Vec::new();
    for line in stdout.lines() {
        let error: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(error["severity"], "error", "{line}");
        assert_eq!(error["code"], "assignment", "{line}");
        let message = error["message"].as_str().unwrap();
        assert!(
            message.contains(r#"base class "str" defined the type as "def format("#),
            "{line}"
        );
        let path = Path::new(error["file"].as_str().unwrap())
            .strip_prefix(packages)
            .unwrap();
        assert_eq!(path.file_name().unwrap(), "ConstraintKeyword.py");
        families.push(path.parent().unwrap().to_str().unwrap().to_owned());
    }
    families.sort_unstable();
    assert!(!families.is_empty(), "{output:?}");
    assert!(families.windows(2).all(|pair| pair[0] != pair[1]));
    assert_eq!(gap["families"], serde_json::json!(families));
}
