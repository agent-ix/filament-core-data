//! End-to-end qualification through the same entry point as a consumer.
use ix_trace_rs::trace;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};
use tempfile::tempdir;

const DOMAIN: &str =
    include_str!("../../../fixtures/semantic/v1/positive/sysml-config-domain-bundle.json");
const EXPORT: &str = "ix://agent-ix/config-service/ConfigRevision";

fn request(format: &str) -> Value {
    let source: Value = serde_json::from_str(DOMAIN).unwrap();
    let mut mapping: Value = serde_json::from_str(include_str!(
        "../../../fixtures/semantic/v1/positive/mapping.json"
    ))
    .unwrap();
    let mut profile: Value = serde_json::from_str(include_str!(
        "../../../fixtures/semantic/v1/positive/profile.json"
    ))
    .unwrap();
    mapping["sourceType"] = json!(EXPORT);
    mapping["targetType"] = json!(EXPORT);
    mapping["representation"] = json!(format);
    mapping["correspondences"] = json!([
 {"sourceIdentity":format!("{EXPORT}/key"),"targetLocus":"frontmatter.id"},
 {"sourceIdentity":format!("{EXPORT}/revision"),"targetLocus":"heading:Revision/body"}]);
    profile["authority"] = json!("derived-projection");
    profile["roundTrip"] = json!("one-way");
    profile["editDirection"] = json!("read-only");
    mapping["transformation"] = json!({"kind":"projection","purity":"pure","deterministic":true,
 "externalReads":[],"externalWrites":[],"failureStates":["invalid","unsupported"],"retryIdempotent":true,
 "preservation":"one-way","selectedIdentities":[EXPORT]});
    json!({"format":format,"targetVersion":"1.0.0","boundary":"config service report","export":EXPORT,
 "source":source,"mapping":mapping,"profile":profile,"fixture":{"document":"---\nid: example\n---\n# Revision\n42\n"}})
}

fn run(root: &Path, request: &Value, expected: &str) -> Value {
    let input = root.join("request.json");
    fs::write(&input, serde_json::to_vec(request).unwrap()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .arg("project")
        .arg("--request")
        .arg(input)
        .arg("--out-root")
        .arg(root.join("out"))
        .output()
        .unwrap();
    let manifest: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| {
        panic!(
            "missing project response: {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    assert_eq!(manifest["state"], expected, "{manifest}");
    assert_eq!(
        output.status.success(),
        matches!(expected, "success" | "lossy")
    );
    manifest
}

#[test]
fn projection_binds_source_to_files() {
    let tmp = tempdir().unwrap();
    let mut req = request("markdown");
    let result = run(tmp.path(), &req, "success");
    let out = tmp.path().join("out");
    let manifest: Value =
        serde_json::from_slice(&fs::read(out.join("projection.json")).unwrap()).unwrap();
    assert_eq!(manifest, result);
    assert_eq!(
        manifest["sourceFingerprint"],
        format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(&req["source"]).unwrap())
        )
    );
    for file in manifest["files"].as_array().unwrap() {
        let bytes = fs::read(out.join(file["path"].as_str().unwrap())).unwrap();
        assert_eq!(file["sha256"], format!("{:x}", Sha256::digest(bytes)));
    }
    assert_eq!(manifest["mapping"], req["mapping"]);
    req["source"]["source"]["version"] = json!("1.0.1");
    assert_ne!(
        run(tmp.path(), &req, "success")["sourceFingerprint"],
        result["sourceFingerprint"]
    );
    let before = fs::read(out.join("projection.json")).unwrap();
    for key in ["boundary", "fixture", "export", "targetVersion"] {
        let mut bad = req.clone();
        bad[key] = Value::Null;
        run(tmp.path(), &bad, "invalid");
    }
    req["mapping"]["representation"] = json!("avro");
    run(tmp.path(), &req, "invalid");
    assert_eq!(before, fs::read(out.join("projection.json")).unwrap());
}

#[test]
fn projection_rejects_undeclared_and_false_lossless() {
    let tmp = tempdir().unwrap();
    let mut req = request("markdown");
    req["mapping"]["correspondences"]
        .as_array_mut()
        .unwrap()
        .pop();
    run(tmp.path(), &req, "invalid");
    let lost = format!("{EXPORT}/revision");
    req["profile"]["allowedOmissions"] = json!([lost]);
    req["mapping"]["transformation"]["omittedIdentities"] = json!([lost]);
    let result = run(tmp.path(), &req, "lossy");
    assert_eq!(result["losses"][0]["identity"], lost);
    assert_eq!(result["losses"][0]["source"]["startLine"], 5);
    req["profile"]["authority"] = json!("semantic-source");
    run(tmp.path(), &req, "invalid");
    req["profile"]["authority"] = json!("derived-projection");
    req["profile"]["roundTrip"] = json!("semantic-lossless");
    req["mapping"]["transformation"]["preservation"] = json!("semantic-lossless");
    run(tmp.path(), &req, "invalid");
}
