//! Exercise the generated code as an independent crate, outside the workspace lint gate.

use ix_trace_rs::trace;
use std::{fs, process::Command};

#[trace("FR-060-AC-16", "TC-1941")]
#[test]
fn wide_record_with_optional_nullable_bytes_passes_clippy() {
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("ir.json");
    let output = scratch.path().join("generated");
    let mut bundle: serde_json::Value =
        serde_json::from_str(include_str!("../../../conformance/bases/core-2-0.json")).unwrap();
    let text = &mut bundle["ir"]["types"][0];
    assert_eq!(text["displayName"], "Text");
    text["scalar"] = "bytes".into();
    text["constraints"][0]["keyword"] = "maxLength".into();
    text["constraints"][0]["operands"]["value"] = 0.into();
    fs::write(&input, serde_json::to_vec(&bundle["ir"]).unwrap()).unwrap();
    let generated = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", "rust", "--ir"])
        .arg(&input)
        .arg("--out-root")
        .arg(&output)
        .output()
        .unwrap();
    assert!(generated.status.success(), "{generated:?}");

    let lint = Command::new(env!("CARGO"))
        .current_dir(&output)
        .env("CARGO_TARGET_DIR", scratch.path().join("target"))
        .args([
            "clippy",
            "--offline",
            "-j",
            "4",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ])
        .output()
        .unwrap();
    assert!(
        lint.status.success(),
        "{}",
        String::from_utf8_lossy(&lint.stderr)
    );

    let node = fs::read_to_string(output.join("src/types/node.rs")).unwrap();
    let root = fs::read_to_string(output.join("src/types/root.rs")).unwrap();
    let scalar = fs::read_to_string(output.join("src/types/text.rs")).unwrap();
    let allowance = "#[allow(clippy::too_many_arguments)]";
    assert_eq!(node.matches(allowance).count(), 1);
    assert!(node.contains(&format!("{allowance}\n    pub fn try_new(")));
    assert!(!scalar.contains(allowance));
    assert!(!root.contains(allowance));
    assert!(scalar.contains("if !value.as_slice().is_empty()"));
    assert!(node.contains("if !(*value).get().as_slice().is_empty()"));
}

#[trace("FR-054-AC-27", "FR-060-AC-16", "TC-2130")]
#[test]
fn named_collections_with_their_own_constraints_pass_clippy() {
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("ir.json");
    let output = scratch.path().join("generated");
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/semantic/v1/target-verdicts.json"
    ))
    .unwrap();
    fs::write(&input, serde_json::to_vec(&fixture["ir"]).unwrap()).unwrap();
    let generated = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", "rust", "--ir"])
        .arg(&input)
        .arg("--out-root")
        .arg(&output)
        .output()
        .unwrap();
    assert!(generated.status.success(), "{generated:?}");
    let collected = fs::read_to_string(output.join("src/types/collected.rs")).unwrap();
    assert!(collected.contains("pub struct Collected"));

    let lint = Command::new(env!("CARGO"))
        .current_dir(&output)
        .env("CARGO_TARGET_DIR", scratch.path().join("target"))
        .args([
            "clippy",
            "--offline",
            "-j",
            "4",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ])
        .output()
        .unwrap();
    assert!(
        lint.status.success(),
        "{}",
        String::from_utf8_lossy(&lint.stderr)
    );
}
