// SPDX-License-Identifier: AGPL-3.0-or-later
//! Native analytical compiler contract tests.
#![cfg(feature = "qa-projection")]

use agent_ix_semantic_compiler::qa::{
    self, Format, Input, MeasurementQuery, Profile, Request, Snapshot, SourceKind, QUOIN_CONTRACT,
};
use ix_trace_rs::trace;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

const REV: &str = "1234567890111111111111111111111111111111";
const REPO: &str = "agent-ix/qa-source";
const TIME: &str = "2026-12-20T01:00:00Z";

fn file(root: &Path, name: &str, kind: SourceKind, value: &Value) -> Input {
    let bytes = serde_json::to_vec(value).unwrap();
    fs::write(root.join(name), &bytes).unwrap();
    Input {
        path: name.into(),
        digest: format!("sha256:{:x}", Sha256::digest(&bytes)),
        kind,
        schema_revision: 2,
        partition_spec: 2,
        source_uri: None,
    }
}

fn request(inputs: Vec<Input>) -> Request {
    Request {
        repository: REPO.to_owned(),
        revision: REV.to_owned(),
        contract_revision: QUOIN_CONTRACT.to_owned(),
        workload: "control".to_owned(),
        materialized_at: TIME.to_owned(),
        profile: Profile::Full,
        inputs,
    }
}

fn validator() -> qa::Validator {
    let path =
        std::env::var_os("QUOIN_QA_VALIDATOR").expect("set QUOIN_QA_VALIDATOR to Quoin 0.25.0");
    qa::Validator::open(
        &std::path::PathBuf::from(path),
        &std::env::var("QUOIN_QA_VALIDATOR_DIGEST").unwrap(),
    )
    .unwrap()
}

fn measurement(id: &str, timestamp: &str) -> Value {
    json!({
        "schemaVersion":1,"collectionId":id,"subject":"projection","scope":{"case":"one"},
        "toolIdentity":"producer","toolVersion":"one","configDigest":format!("sha256:{}", "0".repeat(64)),
        "timestamp":timestamp,"sourceRevision":REV,"environment":{"profile":"release"},
        "observations":[{"metric":"cost","planId":"MP-1","definitionVersion":"v1",
            "dimensions":{"test":"x"},"state":"measured","value":0.75,"unit":"ms",
            "shape":"scalar","population":{"identity":["test"],"matched":1,"examined":2,"future":true}}],
        "rawEvidence":{"log":["exact","source"]},
    })
}

#[trace("FR-166-AC-1", "FR-166-AC-2", "FR-167-AC-1")]
#[test]
fn cli_exact_values_preserve_absent_null_and_empty_lists() {
    let source = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let records = [
        None,
        Some(Value::Null),
        Some(json!([])),
        Some(json!(["kept", null])),
    ];
    let mut inputs = Vec::new();
    for (i, notes) in records.into_iter().enumerate() {
        let mut value = json!({"schemaVersion":1,"id":format!("{i}"),"timestamp":TIME,"amount":"-12345678901234.5678"});
        if let Some(notes) = notes {
            value["notes"] = notes;
        }
        inputs.push(file(
            source.path(),
            &format!("control{i}.json"),
            SourceKind::DecimalControl,
            &value,
        ));
    }
    let mut request = request(inputs);
    request.contract_revision = "qa-fixed-decimal-v1".to_owned();
    let request_path = source.path().join("request.json");
    fs::write(&request_path, serde_json::to_vec(&request).unwrap()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-qa"))
        .arg("build")
        .arg(request_path)
        .arg(source.path())
        .arg(destination.path())
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    for format in ["ipc", "parquet"] {
        let output = Command::new(env!("CARGO_BIN_EXE_semantic-qa"))
            .arg("read")
            .arg(destination.path())
            .arg(format)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let rows: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
        for (i, row) in rows.iter().enumerate() {
            let expected: Value = serde_json::from_slice(
                &fs::read(source.path().join(format!("control{i}.json"))).unwrap(),
            )
            .unwrap();
            assert_eq!(row["record"], expected);
            assert_eq!(row["provenance"]["sourceDigest"], request.inputs[i].digest);
        }
    }

    for invalid_amount in ["123456789012345.1234", "1.12345", "1.234", "-0.0000"] {
        let data = json!({"schemaVersion":1,"id":"bad","timestamp":TIME,"amount":invalid_amount});
        request.inputs = vec![file(
            source.path(),
            "bad.json",
            SourceKind::DecimalControl,
            &data,
        )];
        let error =
            qa::publish(request.clone(), source.path(), destination.path(), None).unwrap_err();
        assert!(error.to_string().contains("exact decimal"), "{error}");
    }
}

#[trace("FR-165-AC-1", "FR-167-AC-1", "FR-167-AC-2", "FR-168-AC-1")]
#[test]
#[ignore = "requires the published Quoin 0.25.0 executable"]
fn mixed_partitions_and_schemas_preserve_lineage_and_query_answers() {
    let source = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let mut old = file(
        source.path(),
        "old.json",
        SourceKind::Measurement,
        &measurement("a", "2026-08-27T04:49:00+02:00"),
    );
    old.partition_spec = 1;
    old.schema_revision = 1;
    let mut new = file(
        source.path(),
        "new.json",
        SourceKind::Measurement,
        &measurement("b", "2026-09-01T01:02:03Z"),
    );
    new.source_uri = Some("fixture:source".to_owned());
    let unknown = file(
        source.path(),
        "unknown.json",
        SourceKind::Measurement,
        &measurement("c", "historical"),
    );
    let request = request(vec![old, new, unknown]);
    let manifest = qa::publish(
        request.clone(),
        source.path(),
        destination.path(),
        Some(&validator()),
    )
    .unwrap();
    assert_eq!(manifest.artifacts.len(), 6);
    let snapshot = Snapshot::open(destination.path()).unwrap();
    for format in [Format::Ipc, Format::Parquet] {
        let unpadded = MeasurementQuery {
            from: Some("2026-8-27".to_owned()),
            ..Default::default()
        };
        assert!(qa::query_json(&request, source.path(), &unpadded)
            .unwrap_err()
            .to_string()
            .contains("canonical YYYY-MM-DD"));
        assert!(qa::query_snapshot(&snapshot, format, &unpadded)
            .unwrap_err()
            .to_string()
            .contains("canonical YYYY-MM-DD"));
        let rows = qa::read(&snapshot, format).unwrap();
        assert_eq!(rows.len(), 3);
        assert!(!rows[0]["provenance"]
            .as_object()
            .unwrap()
            .contains_key("sourceUri"));
        assert_eq!(rows[1]["provenance"]["sourceUri"], "fixture:source");
        for query in [
            MeasurementQuery::default(),
            MeasurementQuery {
                from: Some("2026-08-27".to_owned()),
                until: Some("2026-09-01".to_owned()),
                metric: Some("cost".to_owned()),
                tool: None,
            },
        ] {
            let baseline = qa::query_json(&request, source.path(), &query).unwrap();
            let projected = qa::query_snapshot(&snapshot, format, &query).unwrap();
            assert_eq!(
                baseline.observations,
                if query.from.is_none() { 3 } else { 1 }
            );
            assert_eq!(projected.result_digest, baseline.result_digest);
            assert_eq!(projected.files_opened, baseline.observations);
        }
    }
    let mut lossy = request.clone();
    lossy.profile = Profile::MeasurementReport;
    let qualified =
        qa::publish(lossy, source.path(), destination.path(), Some(&validator())).unwrap();
    assert_eq!(qualified.state, "lossy");
    let json = serde_json::to_value(qualified).unwrap();
    assert_eq!(json["losses"].as_array().unwrap().len(), 3);
    assert_eq!(json["losses"][0]["source_digest"], request.inputs[0].digest);
    for row in qa::read(
        &Snapshot::open(destination.path()).unwrap(),
        Format::Parquet,
    )
    .unwrap()
    {
        assert!(row["record"].get("rawEvidence").is_none());
    }
    let file = &manifest.artifacts[0];
    let pointer: Value =
        serde_json::from_slice(&fs::read(destination.path().join("CURRENT")).unwrap()).unwrap();
    let current = destination
        .path()
        .join(pointer["generation"].as_str().unwrap())
        .join(&file.path);
    fs::write(current, b"tampered shard").unwrap();
    let snapshot = Snapshot::open(destination.path()).unwrap();
    assert!(qa::read(&snapshot, file.format)
        .unwrap_err()
        .to_string()
        .contains("artifact bytes differ"));
}

#[trace("FR-165-AC-1", "FR-167-AC-2")]
#[test]
#[ignore = "requires the published Quoin 0.25.0 executable"]
fn source_admission_rejects_v2_without_attestation_and_undeclared_content() {
    let source = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let mut record = measurement("v2", TIME);
    record["schemaVersion"] = json!(2);
    let request = request(vec![file(
        source.path(),
        "v2.json",
        SourceKind::Measurement,
        &record,
    )]);
    let error = qa::publish(
        request.clone(),
        source.path(),
        destination.path(),
        Some(&validator()),
    )
    .unwrap_err();
    assert!(error.to_string().contains("verificationStack"), "{error}");
    let mut changed = request.clone();
    changed.inputs[0].digest = format!("sha256:{}", "a".repeat(64));
    assert!(qa::publish(
        changed,
        source.path(),
        destination.path(),
        Some(&validator())
    )
    .unwrap_err()
    .to_string()
    .contains("source digest"));
    record["verificationStack"] = json!({});
    let mut invalid_stack = request.clone();
    invalid_stack.inputs = vec![file(
        source.path(),
        "v2.json",
        SourceKind::Measurement,
        &record,
    )];
    assert!(qa::publish(
        invalid_stack,
        source.path(),
        destination.path(),
        Some(&validator())
    )
    .unwrap_err()
    .to_string()
    .contains("verificationStack"));
    let sha = format!("sha256:{}", "2".repeat(64));
    record["verificationStack"] = json!({
        "schemaVersion":"verification-stack-attestation-v1",
        "executableDigest":sha,"lockDigest":sha,"buildProfile":"release",
        "toolchains":{"rust":"stable"},
        "sources":{"qa":{"remote":"https://example.invalid/qa","revision":REV,"sourceState":"clean"}},
        "capabilities":["measurement"],"artifacts":{"tool":sha},
        "protectedApparatus":{"MP-1":{"fixture.json":sha}}
    });
    let mut protected = request.clone();
    protected.inputs = vec![file(
        source.path(),
        "v2.json",
        SourceKind::Measurement,
        &record,
    )];
    qa::publish(
        protected,
        source.path(),
        destination.path(),
        Some(&validator()),
    )
    .unwrap();
    for format in [Format::Ipc, Format::Parquet] {
        let row = &qa::read(&Snapshot::open(destination.path()).unwrap(), format).unwrap()[0];
        assert_eq!(
            row["record"]["verificationStack"]["protectedApparatus"]["MP-1"]["fixture.json"],
            sha
        );
    }
    record["schemaVersion"] = json!(1);
    record.as_object_mut().unwrap().remove("verificationStack");
    record["sneakyContribution"] = json!(true);
    let mut changed = request;
    changed.inputs = vec![file(
        source.path(),
        "v2.json",
        SourceKind::Measurement,
        &record,
    )];
    assert!(qa::publish(
        changed,
        source.path(),
        destination.path(),
        Some(&validator())
    )
    .unwrap_err()
    .to_string()
    .contains("unmapped member"));
}

#[trace("FR-165-AC-2", "FR-166-AC-1")]
#[test]
#[ignore = "requires the published Quoin 0.25.0 executable"]
fn scoped_native_run_and_finding_outcomes_survive() {
    let source = tempfile::tempdir().unwrap();
    let destination = tempfile::tempdir().unwrap();
    let mut files = [("S1", Some(5)), ("S2", Some(0)), ("S3", None)]
        .map(|(suite, count)| {
            let mut scan = json!({"schemaVersion":1,"suite":suite,"commit":REV,"tool":"scanner",
            "timestamp":TIME,"findings":[],"ruleset":"check"});
            if let Some(count) = count {
                scan["rulesEvaluated"] = json!(count);
            }
            file(
                source.path(),
                &format!("{suite}.json"),
                SourceKind::Finding,
                &scan,
            )
        })
        .to_vec();
    let run = json!({"schemaVersion":1,"suite":"S1","commit":REV,"tool":"rust","timestamp":TIME,
        "entries":[{"symbol":"foo","outcome":"pass"},{"symbol":"bar","outcome":"fail"},
            {"symbol":"baz","outcome":"skip"},{"symbol":"qux","outcome":"error"}]});
    files.push(file(source.path(), "run.json", SourceKind::Run, &run));
    qa::publish(
        request(files),
        source.path(),
        destination.path(),
        Some(&validator()),
    )
    .unwrap();
    let snapshot = Snapshot::open(destination.path()).unwrap();
    for format in [Format::Ipc, Format::Parquet] {
        let rows = qa::read(&snapshot, format).unwrap();
        assert!(rows.iter().any(|row| row["record"] == run));
        for (suite, status) in [
            ("S1", qa::ScanStatus::NoFindings),
            ("S2", qa::ScanStatus::Vacuous),
            ("S3", qa::ScanStatus::UnknownCoverage),
            ("S4", qa::ScanStatus::Absent),
        ] {
            assert_eq!(qa::scan_status(&rows, REPO, suite, REV), status);
        }
    }
    let authored = b"qualified source requirement";
    fs::write(source.path().join("fr.md"), authored).unwrap();
    let digest = |bytes: &[u8]| format!("sha256:{:x}", Sha256::digest(bytes));
    let mut artifact = json!({"id":"FR-135","title":"Selected requirement",
        "acceptanceCriteria":[{"id":"FR-135-AC-1"}],
        "provenance":{"path":"fr.md","digest":digest(authored)}});
    let artifact_path = source.path().join("artifact.json");
    let artifact_bytes = serde_json::to_vec(&artifact).unwrap();
    fs::write(&artifact_path, &artifact_bytes).unwrap();
    let schema = serde_json::to_vec(&json!({
        "$id":"https://schemas.agent-ix.org/agent-ix/spec-artifacts-iso/FR.json",
        "type":"object","required":["id","title","provenance","acceptanceCriteria"],
        "properties":{"title":{"type":"string"}}
    }))
    .unwrap();
    fs::write(source.path().join("FR.json"), &schema).unwrap();
    let bindings = ["foo", "bar", "baz", "qux"].map(|symbol| {
        json!({
            "repository":REPO,"revision":REV,"criterion":"FR-135-AC-1","suite":"S1","symbol":symbol
        })
    });
    let selection = json!({"repository":REPO,"revision":REV,"criterion":"FR-135-AC-1",
    "artifactId":"FR-135","artifactDigest":digest(&artifact_bytes),"sourcePath":"fr.md",
    "sourceDigest":digest(authored),"schemaFiles":{"FR.json":digest(&schema)},
        "bindings":bindings});
    let selection_path = source.path().join("selection.json");
    fs::write(&selection_path, serde_json::to_vec(&selection).unwrap()).unwrap();
    let command = |format: &str| {
        Command::new(env!("CARGO_BIN_EXE_semantic-qa"))
            .arg("coverage")
            .arg(destination.path())
            .arg(format)
            .arg(&selection_path)
            .arg(&artifact_path)
            .arg(source.path())
            .arg(source.path())
            .output()
            .unwrap()
    };
    for format in ["ipc", "parquet"] {
        let result = command(format);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let evidence: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(
            evidence,
            json!({"criteria":1,"bound":4,"executed":2,
            "outcomes":{"pass":1,"fail":1,"skip":1,"error":1}})
        );
    }
    artifact["title"] = json!("Different checkout, same short criterion");
    let swapped = serde_json::to_vec(&artifact).unwrap();
    fs::write(&artifact_path, &swapped).unwrap();
    let refused = command("ipc");
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("scoped coverage pin"));
    artifact["title"] = json!(false);
    let invalid = serde_json::to_vec(&artifact).unwrap();
    fs::write(&artifact_path, &invalid).unwrap();
    let mut selection = selection;
    selection["artifactDigest"] = json!(digest(&invalid));
    fs::write(&selection_path, serde_json::to_vec(&selection).unwrap()).unwrap();
    let refused = command("ipc");
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("ISO ArtifactFR"));
    let mut wrong_wire = run.clone();
    wrong_wire["schemaVersion"] = json!(2);
    let mut wrong_outcome = run.clone();
    wrong_outcome["entries"][0]["outcome"] = json!("not-a-quoin-outcome");
    for (record, family, reason) in [
        (&run, SourceKind::Finding, "did not retain"),
        (&wrong_wire, SourceKind::Run, "wire revision"),
        (&wrong_outcome, SourceKind::Run, "did not retain"),
    ] {
        let input = file(source.path(), "refused.json", family, record);
        let error = qa::publish(
            request(vec![input]),
            source.path(),
            destination.path(),
            Some(&validator()),
        )
        .unwrap_err();
        assert!(error.to_string().contains(reason), "{error}");
    }
}

#[trace("FR-165-AC-1")]
#[test]
fn validator_digest_mismatch_refuses_before_execution() {
    let root = tempfile::tempdir().unwrap();
    let executable = root.path().join("not-an-executable");
    fs::write(&executable, b"untrusted bytes").unwrap();
    let error = qa::Validator::open(&executable, &format!("sha256:{}", "a".repeat(64)))
        .err()
        .unwrap();
    assert!(
        error.to_string().contains("executable digest differs"),
        "{error}"
    );
}

#[trace("FR-165-AC-1")]
#[test]
#[ignore = "requires the published Quoin 0.25.0 executable"]
fn refuses_duplicate_scoped_collection_before_publication() {
    let source = tempfile::tempdir().unwrap();
    let output = tempfile::tempdir().unwrap();
    let record = measurement("duplicate", TIME);
    let inputs = ["a.json", "b.json"]
        .map(|name| file(source.path(), name, SourceKind::Measurement, &record));
    let error = qa::publish(
        request(inputs.to_vec()),
        source.path(),
        output.path(),
        Some(&validator()),
    )
    .unwrap_err();
    assert!(error
        .to_string()
        .contains("duplicate source record identity duplicate"));
    assert!(!output.path().join("CURRENT").exists());
}
