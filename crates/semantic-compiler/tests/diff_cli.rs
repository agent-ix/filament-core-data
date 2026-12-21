use std::{fs, path::Path, process::Command};

use ix_trace_rs::trace;
use serde_json::{json, Value};

const OPTIONAL: &str = include_str!(
    "../../../test/fixtures/compiler/compatibility/cases/optional-field-all-open.json"
);
const ADDITIVE: &str =
    include_str!("../../../test/fixtures/compiler/compatibility/cases/open-enum-addition.json");
const BREAKING: &str =
    include_str!("../../../test/fixtures/compiler/compatibility/cases/required-field.json");

#[trace("FR-007-AC-4")]
#[test]
fn strict_diff_holds_conditional_and_unknown_comparisons() {
    let directory = tempfile::tempdir().unwrap();
    let old = directory.path().join("old.json");
    let new = directory.path().join("new.json");
    let pair: Value = serde_json::from_str(OPTIONAL).unwrap();
    fs::write(&old, pair["old"].to_string()).unwrap();
    fs::write(&new, pair["new"].to_string()).unwrap();
    let invoke = |after: &Path, output: &Path, flags: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .args(["diff", "--old"])
            .arg(&old)
            .arg("--new")
            .arg(after)
            .arg("--out")
            .arg(output)
            .args(flags)
            .output()
            .unwrap()
    };
    for (index, (after, flags, status, disposition)) in [
        (new.as_path(), &[][..], 0, "conditional"),
        (&new, &["--require-compatible"], 1, "conditional"),
        (
            &new,
            &["--consumer-evidence", "unknown", "--require-compatible"],
            1,
            "unknown",
        ),
        (&old, &["--require-compatible"], 0, "patch"),
    ]
    .into_iter()
    .enumerate()
    {
        let output = directory.path().join(format!("report-{index}.json"));
        let result = invoke(after, &output, flags);
        assert_eq!(result.status.code(), Some(status), "{result:?}");
        let report: Value = serde_json::from_slice(&fs::read(&output).unwrap()).unwrap();
        assert_eq!(report["aggregateDisposition"], disposition);
    }
}

#[trace("FR-007-AC-4")]
#[test]
fn strict_diff_refuses_invalid_inputs_and_existing_reports() {
    let directory = tempfile::tempdir().unwrap();
    let valid = directory.path().join("valid.json");
    let invalid = directory.path().join("invalid.json");
    let malformed = directory.path().join("malformed.json");
    let report = directory.path().join("report.json");
    let pair: Value = serde_json::from_str(OPTIONAL).unwrap();
    fs::write(&valid, pair["old"].to_string()).unwrap();
    fs::write(&invalid, r#"{"contractVersion":"2.0.0"}"#).unwrap();
    fs::write(&malformed, "{").unwrap();
    let invoke = |old: &Path, new: &Path| {
        Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .args(["diff", "--old"])
            .arg(old)
            .arg("--new")
            .arg(new)
            .arg("--out")
            .arg(&report)
            .arg("--require-compatible")
            .output()
            .unwrap()
    };
    for (old, new, diagnostic) in [(&invalid, &invalid, "--old"), (&valid, &invalid, "--new")] {
        let result = invoke(old, new);
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert_eq!(result.status.code(), Some(1), "{stderr}");
        assert!(stderr.contains(diagnostic), "{stderr}");
        assert!(
            stderr.contains("agent-ix.semantic-ir.SCHEMA_VIOLATION"),
            "{stderr}"
        );
        assert!(!report.exists());
    }
    let result = invoke(&malformed, &valid);
    assert_eq!(result.status.code(), Some(2));
    assert!(!report.exists());

    assert!(invoke(&valid, &valid).status.success());
    let previous = fs::read(&report).unwrap();
    let result = invoke(&malformed, &valid);
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert_eq!(result.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains("strict diff requires a fresh report path"),
        "{stderr}"
    );
    assert_eq!(fs::read(report).unwrap(), previous);
}

#[trace("FR-007-AC-4", "FR-007-CON-1")]
#[test]
fn make_gate_keeps_its_checks_and_strict_comparison() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let plan = Command::new("make")
        .current_dir(&root)
        .env_remove("MAKEFLAGS")
        .args(["-n", "compatibility-checks"])
        .output()
        .unwrap();
    assert!(plan.status.success(), "{plan:?}");
    let commands = String::from_utf8(plan.stdout).unwrap();
    let mut tail = commands.as_str();
    for expected in [
        "Python test prerequisite missing",
        "packages/semantic-kernel/parity/run.mjs --check",
        "test/conformance-corpus.test.ts -t TC-298",
        "published_cases_keep_their_dispositions_families_and_schema",
        "--test target_verdicts -- every_row",
    ] {
        let (_, remaining) = tail
            .split_once(expected)
            .unwrap_or_else(|| panic!("missing or out-of-order command: {expected}\n{commands}"));
        tail = remaining;
    }
    for retired in [
        "legacy-avro-retirement",
        "--test projection",
        "compatibility-measure",
        "retained_measurement_carries_locked_inputs_and_observations",
    ] {
        assert!(
            !commands.contains(retired),
            "retired check {retired:?} still runs in compatibility-checks:\n{commands}"
        );
    }
    let plan = Command::new("make")
        .current_dir(root)
        .env_remove("MAKEFLAGS")
        .args([
            "-n",
            "compatibility-gate",
            "CANDIDATE_RUN=dist/retained",
            "RUN_DIR=dist/check",
        ])
        .output()
        .unwrap();
    assert!(plan.status.success(), "{plan:?}");
    assert!(String::from_utf8(plan.stdout)
        .unwrap()
        .contains("compatibility-gate --candidate-run \"dist/retained\" --out-dir \"dist/check\""));

    let scratch = tempfile::tempdir().unwrap();
    let run = scratch.path().join("run");
    let retry = || {
        Command::new("make")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .env_remove("MAKEFLAGS")
            .arg("compatibility-gate")
            .arg(format!(
                "SEMANTIC_COMPILER={}",
                env!("CARGO_BIN_EXE_semantic-compiler")
            ))
            .arg(format!(
                "CANDIDATE_RUN={}",
                scratch.path().join("missing").display()
            ))
            .arg(format!("RUN_DIR={}", run.display()))
            .output()
            .unwrap()
    };
    let result = retry();
    assert!(!result.status.success(), "{result:?}");
    assert!(!run.join("strict-comparison.json").exists());
    let qualification: Value =
        serde_json::from_slice(&fs::read(run.join("qualification.json")).unwrap()).unwrap();
    assert!(qualification["technicalHolds"][0]
        .as_str()
        .unwrap()
        .contains("retained receipt"));
    fs::write(run.join("qualification.json"), "prior run").unwrap();
    let result = retry();
    assert!(!result.status.success(), "{result:?}");
    assert!(String::from_utf8_lossy(&result.stderr).contains("File exists"));
    assert_eq!(
        fs::read_to_string(run.join("qualification.json")).unwrap(),
        "prior run"
    );
}

#[trace(
    "FR-052-AC-10",
    "FR-051-AC-3",
    "FR-051-AC-5",
    "FR-051-AC-11",
    "FR-051-AC-42"
)]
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
    let pair: Value = serde_json::from_str(OPTIONAL).unwrap();
    fs::write(&old, pair["old"].to_string()).unwrap();
    fs::write(&new, pair["new"].to_string()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["diff", "--old"])
        .arg(&old)
        .arg("--new")
        .arg(&new)
        .arg("--out")
        .arg(&output)
        .args([
            "--consumer-evidence",
            "unknown",
            "--target-result",
            "rust=additive",
            "--target-result",
            "typescript=breaking",
        ])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    let report: Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    let changes = report["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    let artifact = changes
        .iter()
        .find(|change| change["family"] == "generated-api")
        .unwrap();
    assert_eq!(artifact["identity"], pair["new"]["source"]["identity"]);
    assert_eq!(artifact["surface"], "target");
    assert_eq!(artifact["disposition"], "breaking");
    assert_eq!(artifact["targetResults"].as_array().unwrap().len(), 2);
    let field = changes
        .iter()
        .find(|change| change["family"] == "field")
        .unwrap();
    assert_eq!(
        field["identity"],
        "ix://agent-ix/assurance/Artifact/summary"
    );
    assert_eq!(field["disposition"], "unknown");
    assert_eq!(field["targetResults"], json!([]));
}
