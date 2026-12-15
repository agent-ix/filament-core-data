use std::{fs, process::Command};

use ix_trace_rs::trace;
use serde_json::{json, Value};

const ADDITIVE: &str = include_str!(
    "../../../test/fixtures/compiler/compatibility/cases/optional-field-all-open.json"
);
const BREAKING: &str =
    include_str!("../../../test/fixtures/compiler/compatibility/cases/required-field.json");

#[trace("FR-007-AC-4")]
#[test]
fn strict_diff_holds_conditional_and_unknown_comparisons() {
    let directory = tempfile::tempdir().unwrap();
    let old = directory.path().join("old.json");
    let new = directory.path().join("new.json");
    let output = directory.path().join("report.json");
    let pair: Value = serde_json::from_str(ADDITIVE).unwrap();
    fs::write(&old, pair["old"].to_string()).unwrap();
    fs::write(&new, pair["new"].to_string()).unwrap();
    let invoke = |after: &std::path::Path, flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .args(["diff", "--old"])
            .arg(&old)
            .arg("--new")
            .arg(after)
            .arg("--out")
            .arg(&output)
            .args(flags)
            .output()
            .unwrap()
    };
    for (after, flags, status, disposition) in [
        (new.as_path(), &[][..], 0, "conditional"),
        (&new, &["--require-compatible"], 1, "conditional"),
        (
            &new,
            &["--consumer-evidence", "unknown", "--require-compatible"],
            1,
            "unknown",
        ),
        (&old, &["--require-compatible"], 0, "patch"),
    ] {
        let result = invoke(after, flags);
        assert_eq!(result.status.code(), Some(status), "{result:?}");
        let report: Value = serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
        assert_eq!(report["aggregateDisposition"], disposition);
    }
}

#[trace("FR-052-AC-10", "FR-051-AC-5", "FR-051-AC-11")]
#[test]
fn native_diff_accepts_repeated_evidence_and_preserves_exit_codes() {
    let directory = tempfile::tempdir().unwrap();
    let old = directory.path().join("old.json");
    let new = directory.path().join("new.json");
    let policy = directory.path().join("policy.json");
    let output = directory.path().join("report.json");
    fs::write(&policy, json!({"consumer":"ix://agent-ix/test/consumer", "unknownExtensions":"preserve", "unknownModules":"preserve"}).to_string()).unwrap();
    for (fixture, status, disposition) in [(ADDITIVE, 0, "additive"), (BREAKING, 1, "breaking")] {
        let pair: Value = serde_json::from_str(fixture).unwrap();
        fs::write(&old, pair["old"].to_string()).unwrap();
        fs::write(&new, pair["new"].to_string()).unwrap();
        let invoke = || {
            Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
                .args(["diff", "--old"])
                .arg(&old)
                .arg("--new")
                .arg(&new)
                .arg("--out")
                .arg(&output)
                .arg("--consumer-policy")
                .arg(&policy)
                .output()
                .unwrap()
        };
        let result = invoke();
        assert_eq!(result.status.code(), Some(status), "{result:?}");
        let bytes = fs::read(&output).unwrap();
        let report: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(report["aggregateDisposition"], disposition);
        assert_eq!(
            report["changes"][0]["affectedConsumers"],
            json!(["ix://agent-ix/test/consumer"])
        );
        assert_eq!(invoke().status.code(), Some(status));
        assert_eq!(bytes, fs::read(&output).unwrap());
    }
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["diff", "--old"])
        .arg(&old)
        .arg("--new")
        .arg(&new)
        .arg("--out")
        .arg(&output)
        .args([
            "--target-result",
            "rust=additive",
            "--target-result",
            "typescript=breaking",
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    let report: Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    assert_eq!(
        report["changes"][0]["targetResults"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}
