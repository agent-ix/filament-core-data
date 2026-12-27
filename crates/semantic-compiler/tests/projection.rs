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
        .env(
            "FCD_PROJECTION_SDK",
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        )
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

#[trace("FR-151-AC-1")]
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

#[trace("FR-151-AC-2")]
#[test]
fn projection_rejects_undeclared_and_false_lossless() {
    let tmp = tempdir().unwrap();
    for body in ["42", " 42  "] {
        let mut no_omissions = request("markdown");
        no_omissions["fixture"]["document"] =
            json!(format!("---\nid: example\n---\n# Revision\n{body}\n"));
        run(tmp.path(), &no_omissions, "success");
        for claim in ["byte-lossless", "structure-lossless", "semantic-lossless"] {
            no_omissions["profile"]["roundTrip"] = json!(claim);
            no_omissions["mapping"]["transformation"]["preservation"] = json!(claim);
            assert!(run(tmp.path(), &no_omissions, "invalid")
                .to_string()
                .contains("unsupported round-trip"));
        }
    }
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

fn archive_request() -> Value {
    let mut req = request("kpar");
    req["mapping"]["correspondences"][0]["targetLocus"] = json!("key");
    req["mapping"]["correspondences"][1]["targetLocus"] = json!("revision");
    req["fixture"] = json!({"project":{"publisher":"agent-ix","name":"config-service","version":"1.0.0","license":"AGPL-3.0-or-later"},"index":{"config_service":"model.sysml"}});
    req
}

#[trace("FR-151-AC-9", "FR-151-AC-11", "TC-2496")]
#[test]
fn projection_rejects_stale_project_before_packaging() {
    let tmp = tempdir().unwrap();
    let mut req = archive_request();
    req["fixture"]["project"]
        .as_object_mut()
        .unwrap()
        .remove("license");
    assert!(run(tmp.path(), &req, "invalid")
        .to_string()
        .contains("fixture.project.license"));
    req["fixture"]["project"]["license"] = json!("AGPL-3.0-only");
    assert!(run(tmp.path(), &req, "invalid")
        .to_string()
        .contains("fixture.project.license"));
    let mut req = archive_request();
    req["fixture"]["project"]["version"] = json!("9.0.0");
    run(tmp.path(), &req, "invalid");
    let mut req = archive_request();
    req["fixture"]["index"] = json!({"config_service":"other.sysml"});
    run(tmp.path(), &req, "invalid");
}

#[trace("FR-151-AC-9", "FR-151-AC-11", "TC-2495")]
#[test]
fn projection_native_archive() {
    let tmp = tempdir().unwrap();
    let mut req = archive_request();
    if Command::new("sysand").arg("--version").output().is_err() {
        run(tmp.path(), &req, "unavailable");
        return;
    }
    let result = run(tmp.path(), &req, "success");
    assert_eq!(
        result["evidence"]["metadata"]["index"],
        req["fixture"]["index"]
    );
    assert_eq!(
        result["evidence"]["project"]["license"],
        "AGPL-3.0-or-later"
    );
    let bytes = fs::read(tmp.path().join("out/model.kpar")).unwrap();
    assert!(bytes.starts_with(b"PK"));
    req["fixture"]["project"]["name"] = json!("other");
    run(tmp.path(), &req, "invalid");
    assert_eq!(fs::read(tmp.path().join("out/model.kpar")).unwrap(), bytes);
}

fn columns(req: &mut Value) {
    req["mapping"]["correspondences"][0]["targetLocus"] = json!("name");
    req["mapping"]["correspondences"][1]["targetLocus"] = json!("revision");
}

#[trace("FR-151-AC-6")]
#[test]
fn projection_arrow_and_tabular_cycles() {
    let tmp = tempdir().unwrap();
    let mut req = request("arrow");
    columns(&mut req);
    req["source"]["types"][2]["fields"][1]["typeRef"] =
        json!("ix://agent-ix/config-service/String");
    req["fixture"] = json!({"schema":{"export":EXPORT,"fields":[
 {"name":"name","type":"Utf8","nullable":false,"identity":format!("{EXPORT}/key")},
 {"name":"revision","type":"Utf8","nullable":false,"identity":format!("{EXPORT}/revision")}] }});
    if sdk_installed("apache-arrow") {
        let result = run(tmp.path(), &req, "success");
        assert_eq!(result["evidence"], req["fixture"]["schema"]);
    } else {
        run(tmp.path(), &req, "unavailable");
    }
    let mut cyclic = req.clone();
    cyclic["source"]["types"][2]["fields"][0]["typeRef"] = json!(EXPORT);
    let mut other = cyclic["source"]["types"][2].clone();
    let id = "ix://agent-ix/config-service/Other";
    other["identity"] = json!(id);
    other["displayName"] = json!("Other");
    other["fields"].as_array_mut().unwrap().pop();
    other["fields"][0]["identity"] = json!(format!("{id}/key"));
    let mut indirect = cyclic.clone();
    indirect["source"]["types"]
        .as_array_mut()
        .unwrap()
        .push(other);
    indirect["source"]["types"][2]["fields"][0]["typeRef"] = json!(id);
    for format in ["arrow", "csv", "tsv", "parquet"] {
        for sample in [&mut cyclic, &mut indirect] {
            sample["format"] = json!(format);
            sample["mapping"]["representation"] = json!(format);
            let rejected = run(tmp.path(), sample, "invalid");
            assert!(
                rejected["diagnostics"][0]["message"]
                    .as_str()
                    .unwrap()
                    .contains("recursive field graph"),
                "{rejected}"
            );
        }
        if format != "arrow" {
            req["format"] = json!(format);
            req["mapping"]["representation"] = json!(format);
            run(tmp.path(), &req, "unsupported");
        }
    }
}

#[trace("FR-151-AC-7")]
#[test]
fn projection_markdown_loci_are_unique() {
    let engine = include_str!("../../../Cargo.lock")
        .split_once("name = \"quire-rs\"\nversion = \"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .expect("Cargo.lock names quire-rs")
        .0;
    let tmp = tempdir().unwrap();
    let mut req = request("markdown");
    req["fixture"]["document"]=json!("---\nid: example\nrelationships:\n  - type: parent\n    target: doc-1\n---\n# Revision\n42\n\n| Key |\n| --- |\n| one |\n");
    for (locus, expected) in [
        ("heading:Revision", json!("Revision")),
        ("heading:Revision/column:Key", json!(["one"])),
        ("relationship:parent", json!("doc-1")),
    ] {
        req["mapping"]["correspondences"][1]["targetLocus"] = json!(locus);
        let result = run(tmp.path(), &req, "success");
        assert_eq!(result["tools"]["quire-rs"], engine);
        let rows: Value =
            serde_json::from_slice(&fs::read(tmp.path().join("out/loci.json")).unwrap()).unwrap();
        assert_eq!(rows[1]["value"], expected);
    }
    req["mapping"]["correspondences"][1]["targetLocus"] = json!("heading:Missing");
    run(tmp.path(), &req, "invalid");
    req["mapping"]["correspondences"][1]["targetLocus"] = json!("heading:Revision");
    req["fixture"]["document"] = json!("---\nid: example\n---\n# Revision\n42\n# Revision\n43\n");
    run(tmp.path(), &req, "invalid");
}

fn avro_request() -> Value {
    let mut req = request("avro");
    columns(&mut req);
    req["profile"]["authority"] = json!("compatibility-bridge");
    let schema = json!({"type":"record","name":"Revision","fields":[{"type":"string","name":"name"},{"type":"long","name":"revision"}]});
    let mut reader = schema.clone();
    reader["fields"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"added","type":"boolean","default":true}));
    req["fixture"] = json!({"writer":schema,"reader":reader,"record":{"key":"doc","revision":12},"expected":{"name":"doc","revision":12,"added":true}});
    req
}

#[trace("FR-151-AC-8")]
#[test]
fn projection_avro_compatibility() {
    let tmp = tempdir().unwrap();
    let mut req = avro_request();
    let result = run(tmp.path(), &req, "success");
    assert_eq!(result["authority"], "compatibility-bridge");
    assert_eq!(result["evidence"]["decoded"], req["fixture"]["expected"]);
    let out = tmp.path().join("out");
    let datum = out.join("record.datum");
    let before = fs::read(&datum).unwrap();
    let manifest_before = fs::read(out.join("projection.json")).unwrap();
    let mut extra = req.clone();
    extra["fixture"]["record"]["discarded"] = json!(true);
    assert!(run(tmp.path(), &extra, "invalid")
        .to_string()
        .contains("unmapped extra field"));
    let mut multiple = req.clone();
    multiple["source"]["types"][2]["fields"][1]["multiplicity"]["upper"] = json!(3);
    run(tmp.path(), &multiple, "invalid");
    multiple["fixture"]["record"]["revision"] = json!([12]);
    run(tmp.path(), &multiple, "invalid");
    let mut missing_correspondence = req.clone();
    missing_correspondence["mapping"]["correspondences"]
        .as_array_mut()
        .unwrap()
        .pop();
    let refusal = run(tmp.path(), &missing_correspondence, "invalid");
    assert_eq!(refusal["files"], json!([]));
    assert_eq!(refusal["diagnostics"][0]["blocking"], true);
    assert_eq!(
        refusal["diagnostics"][0]["message"],
        "Missing field in record: \"revision\""
    );
    assert_eq!(fs::read(&datum).unwrap(), before);
    assert_eq!(
        fs::read(out.join("projection.json")).unwrap(),
        manifest_before
    );

    let mut invalid_source = req.clone();
    invalid_source["fixture"]["record"] = json!({"key":"doc"});
    assert!(run(tmp.path(), &invalid_source, "invalid")
        .to_string()
        .contains("invalid Avro source record"));

    let mut declared_omission = missing_correspondence;
    let omitted_identities = json!([format!("{EXPORT}/revision")]);
    declared_omission["profile"]["allowedOmissions"] = omitted_identities.clone();
    declared_omission["mapping"]["transformation"]["omittedIdentities"] = omitted_identities;
    declared_omission["fixture"]["record"] = invalid_source["fixture"]["record"].clone();
    let refusal = run(tmp.path(), &declared_omission, "invalid");
    assert_eq!(refusal["files"], json!([]));
    assert_eq!(refusal["diagnostics"][0]["blocking"], true);
    assert_eq!(
        refusal["diagnostics"][0]["message"],
        "invalid Avro source record at : \"revision\" is a required property"
    );

    req["fixture"]["reader"]["fields"][1]["type"] = json!("boolean");
    run(tmp.path(), &req, "invalid");
    assert_eq!(fs::read(datum).unwrap(), before);
    assert_eq!(
        fs::read(out.join("projection.json")).unwrap(),
        manifest_before
    );
}

/// Measures one named compact JSON wire sample without schema setup or file I/O.
#[trace("FR-007-AC-5", "FR-007-CON-1")]
#[test]
#[ignore = "run explicitly for observational release measurements"]
fn measure_candidate_native_json_serialization() {
    use std::{hint::black_box, time::Instant};

    const WARMUP: usize = 100;
    const BATCHES: usize = 15;
    const OPERATIONS: usize = 1_000;

    fn median_ns<T>(mut operation: impl FnMut() -> T) -> u128 {
        for _ in 0..WARMUP {
            black_box(operation());
        }
        let mut elapsed = [0; BATCHES];
        for batch in &mut elapsed {
            let start = Instant::now();
            for _ in 0..OPERATIONS {
                black_box(operation());
            }
            *batch = start.elapsed().as_nanos();
        }
        elapsed.sort_unstable();
        elapsed[BATCHES / 2] / OPERATIONS as u128
    }

    let record = json!({"name": "doc", "revision": 12});
    let encode_json = || serde_json::to_vec(black_box(&record)).unwrap();
    let json_bytes = encode_json();
    let decode_json = || serde_json::from_slice::<Value>(black_box(&json_bytes)).unwrap();

    assert_eq!(decode_json(), record);
    assert_eq!(json_bytes, br#"{"name":"doc","revision":12}"#);

    let source_revision = std::env::var("FCD_MEASUREMENT_SOURCE_REVISION")
        .expect("Makefile supplies the candidate source revision");
    let source_archive_sha256 = std::env::var("FCD_MEASUREMENT_SOURCE_ARCHIVE_SHA256")
        .expect("Makefile supplies the candidate source archive digest");
    assert_eq!(source_revision.len(), 40);
    assert!(source_revision.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let archive = Command::new("git")
        .current_dir(&repository)
        .args([
            "archive",
            "--format=tar",
            "--prefix=source/",
            "--",
            &source_revision,
        ])
        .output()
        .expect("archive the exact candidate commit");
    assert!(archive.status.success(), "{archive:?}");
    assert_eq!(
        format!("{:x}", Sha256::digest(&archive.stdout)),
        source_archive_sha256
    );
    let cargo_lock_sha256 = format!(
        "{:x}",
        Sha256::digest(include_bytes!("../../../Cargo.lock"))
    );
    let candidate_lock = Command::new("git")
        .current_dir(&repository)
        .args(["show", &format!("{source_revision}:Cargo.lock")])
        .output()
        .expect("read the candidate's locked codec inputs");
    assert!(candidate_lock.status.success(), "{candidate_lock:?}");
    assert_eq!(
        format!("{:x}", Sha256::digest(&candidate_lock.stdout)),
        cargo_lock_sha256,
        "the observation must use the candidate's actual lockfile"
    );

    let revision = Command::new("git")
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .args(["rev-parse", "HEAD"])
        .output()
        .unwrap();
    assert!(revision.status.success(), "{revision:?}");
    let revision = String::from_utf8(revision.stdout).unwrap();
    let measurements = json!({
        "criterion": "FR-007-AC-5",
        "sourceRevision": source_revision,
        "sourceArchiveSha256": source_archive_sha256,
        "implementationRevision": revision.trim(),
        "compilerVersion": env!("CARGO_PKG_VERSION"),
        "measurementInputs": measurement_input_digests(&record),
        "codec": {
            "name": "serde_json",
            "version": locked_package_version("serde_json")
        },
        "runtime": {
            "rustc": tool_version("rustc", &["--version", "--verbose"]),
            "cargo": tool_version("cargo", &["--version"]),
            "os": std::env::consts::OS,
            "architecture": std::env::consts::ARCH
        },
        "sample": record,
        "procedure": {
            "warmupOperations": WARMUP,
            "batches": BATCHES,
            "operationsPerBatch": OPERATIONS,
            "statistic": "median batch elapsed nanoseconds divided by operation count"
        },
        "compactJson": {
            "bytes": json_bytes.len(),
            "wireBytesHex": bytes_hex(&json_bytes),
            "wireSha256": format!("{:x}", Sha256::digest(&json_bytes)),
            "encodeMedianNsPerOperation": median_ns(encode_json),
            "decodeMedianNsPerOperation": median_ns(decode_json)
        }
    });
    use serde::Serialize as _;
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    let mut bytes = Vec::new();
    measurements
        .serialize(&mut serde_json::Serializer::with_formatter(
            &mut bytes, formatter,
        ))
        .unwrap();
    bytes.push(b'\n');
    if let Some(output) = std::env::var_os("FCD_MEASUREMENT_OUT").filter(|path| !path.is_empty()) {
        use std::io::Write as _;
        fs::File::create_new(output)
            .unwrap()
            .write_all(&bytes)
            .unwrap();
    }
    print!("{}", String::from_utf8(bytes).unwrap());
}

fn measurement_input_digests(sample: &Value) -> Value {
    json!({
        "cargoLockSha256": format!("{:x}", Sha256::digest(include_bytes!("../../../Cargo.lock"))),
        "projectionTestSha256": format!("{:x}", Sha256::digest(include_bytes!("projection.rs"))),
        "sampleSha256": format!("{:x}", Sha256::digest(serde_json::to_vec(sample).unwrap()))
    })
}

fn bytes_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn locked_package_version(name: &str) -> String {
    let name_line = format!("name = \"{name}\"");
    include_str!("../../../Cargo.lock")
        .split("[[package]]")
        .find(|package| package.lines().any(|line| line == name_line))
        .and_then(|package| {
            package.lines().find_map(|line| {
                line.strip_prefix("version = \"")
                    .and_then(|version| version.strip_suffix('"'))
            })
        })
        .map(str::to_owned)
        .unwrap_or_else(|| panic!("Cargo.lock has no version for {name}"))
}

fn tool_version(program: &str, arguments: &[&str]) -> String {
    let output = Command::new(program).args(arguments).output().unwrap();
    assert!(output.status.success(), "{program} version probe failed");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[trace("FR-007-AC-5", "FR-007-CON-1")]
#[test]
fn retained_measurement_carries_locked_inputs_and_observations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let record = std::env::var_os("FCD_MEASUREMENT_RECORD").map_or_else(
        || {
            root.join(
                "docs/semantic-data-system/evidence/plat-293-native-json-measurement-1dcb.json",
            )
        },
        |path| root.join(path),
    );
    let bytes = fs::read(record).unwrap();
    let measurement: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(measurement["criterion"], "FR-007-AC-5");
    assert_eq!(
        measurement["sourceRevision"],
        std::env::var("FCD_MEASUREMENT_SOURCE_REVISION")
            .unwrap_or_else(|_| "1dcb5e827020a8525c0f5265e1ec0477f170d0e1".to_owned())
    );
    assert_eq!(
        measurement["sourceArchiveSha256"],
        std::env::var("FCD_MEASUREMENT_SOURCE_ARCHIVE_SHA256").unwrap_or_else(|_| {
            "17c7268c0ab0931570129f2bea6e763e7ddd9902b7d5e9b3242822aa5b872784".to_owned()
        })
    );
    assert_eq!(measurement["compilerVersion"], "0.1.0");
    let revision = measurement["implementationRevision"].as_str().unwrap();
    assert_eq!(revision.len(), 40);
    assert!(revision.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let sample = json!({"name": "doc", "revision": 12});
    for name in measurement_input_digests(&sample)
        .as_object()
        .unwrap()
        .keys()
    {
        let digest = measurement["measurementInputs"][name].as_str().unwrap();
        assert_eq!(digest.len(), 64, "{name}");
        assert!(
            digest.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "{name}"
        );
    }
    assert_eq!(
        measurement["measurementInputs"]["cargoLockSha256"],
        "8a5a8b91166dbb343924a8593880852562a8749e7a78e4d60169ad84a2026375"
    );
    if std::env::var_os("FCD_CHECK_MEASUREMENT_INPUTS").is_some() {
        assert_eq!(
            measurement["measurementInputs"],
            measurement_input_digests(&sample)
        );
    }
    assert_eq!(measurement["sample"], sample);
    assert_eq!(measurement["codec"]["name"], "serde_json");
    assert_eq!(
        measurement["codec"]["version"],
        locked_package_version("serde_json")
    );
    assert!(!measurement["runtime"]["os"]
        .as_str()
        .unwrap_or_default()
        .is_empty());
    assert!(!measurement["runtime"]["architecture"]
        .as_str()
        .unwrap_or_default()
        .is_empty());
    assert!(measurement["runtime"]["rustc"]
        .as_str()
        .unwrap()
        .starts_with("rustc 1.100.1"));
    assert!(measurement["runtime"]["cargo"]
        .as_str()
        .unwrap()
        .starts_with("cargo 1.100.1"));
    assert_eq!(
        measurement["procedure"]["statistic"],
        "median batch elapsed nanoseconds divided by operation count"
    );
    for field in ["batches", "operationsPerBatch", "warmupOperations"] {
        assert!(
            measurement["procedure"][field].as_u64().unwrap_or_default() > 0,
            "{field}"
        );
    }
    let compact_json = &measurement["compactJson"];
    let wire = br#"{"name":"doc","revision":12}"#;
    assert_eq!(
        compact_json["bytes"],
        serde_json::to_vec(&sample).unwrap().len()
    );
    assert_eq!(compact_json["wireBytesHex"], bytes_hex(wire));
    assert_eq!(
        compact_json["wireSha256"],
        format!("{:x}", Sha256::digest(wire))
    );
    assert!(compact_json["encodeMedianNsPerOperation"]
        .as_u64()
        .is_some());
    assert!(compact_json["decodeMedianNsPerOperation"]
        .as_u64()
        .is_some());
    assert!(measurement.get("avroDatum").is_none());
}

fn sdk_installed(package: &str) -> bool {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../node_modules")
        .join(package)
        .join("package.json")
        .is_file()
        && Command::new("node").arg("--version").output().is_ok()
}
fn official(format: &str) -> Value {
    let mut req = request(format);
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spikes/typespec-feasibility");
    let model = if format == "json" {
        "AgentIx.Semantic.Core.Artifact"
    } else {
        "AgentIx.Semantic.Wire.ArtifactMessage"
    };
    let export = format!("ix://agent-ix/semantic/{model}");
    let mut files = json!({});
    for path in [
        "main.tsp",
        "packages/semantic-core/main.tsp",
        "packages/assurance/main.tsp",
        "packages/wire/main.tsp",
    ] {
        files[path] = json!(fs::read_to_string(base.join(path)).unwrap());
    }
    req["source"] = json!({"model":model,"package":{"identity":"agent-ix/semantic","version":"0.1.0","mappingVersions":["1.0.0"],"profileVersions":["1.0.0"]},"files":files});
    req["export"] = json!(export);
    req["mapping"]["sourceType"] = json!(export);
    req["mapping"]["targetType"] = json!(export);
    req["mapping"]["transformation"]["selectedIdentities"] = json!([export]);
    let members: &[&str] = if format == "json" {
        &[
            "artifactType",
            "explicitNullNote",
            "extensions",
            "id",
            "kind",
            "legacyLabel",
            "objects",
            "provenance",
            "relations",
            "role",
            "summary",
            "title",
        ]
    } else {
        &["id", "artifact_type", "title", "summary", "provenance_json"]
    };
    req["mapping"]["correspondences"] = Value::Array(
        members
            .iter()
            .map(|name| json!({"sourceIdentity":format!("{export}/{name}"),"targetLocus":name}))
            .collect(),
    );
    if format == "json" {
        let load = |name: &str| {
            serde_json::from_slice::<Value>(
                &fs::read(base.join("generated/fixtures").join(name)).unwrap(),
            )
            .unwrap()["artifact"]
                .clone()
        };
        req["fixture"] = json!({"schemaId":"https://schemas.agent-ix.org/semantic-core/0.1.0/artifact",
 "valid":load("representative.json"),"invalid":load("invalid.json"),
 "workaround":{"owner":"agent-ix/filament-core-data","upstream":"https://github.com/agent-ix/filament-core-data/issues/31",
 "regression":"projection_schema_aliases","removal":"Unaliased helper resolves both pinned namespaces",
 "pins":{"@typespec/compiler":"1.19.0","@typespec/json-schema":"1.19.0","@typespec/protobuf":"0.89.0","@typespec/versioning":"0.89.0","ajv":"8.20.0","ajv-formats":"3.0.1"}}});
    } else {
        let expected = json!({"package":"agentix.semantic.v1","definitions":{"ArtifactMessage":{"oneofs":{"_summary":{"oneof":["summary"]}},"fields":{"id":{"type":"string","id":1},"artifact_type":{"type":"string","id":2},"title":{"type":"string","id":3},"summary":{"type":"string","id":4,"options":{"proto3_optional":true}},"provenance_json":{"type":"string","id":5}},"reserved":[[6,6],[7,7],"legacy_path"]},"EventMessage":{"oneofs":{"_correlation_id":{"oneof":["correlation_id"]}},"fields":{"id":{"type":"string","id":1},"event_type":{"type":"string","id":2},"subject_id":{"type":"string","id":3},"occurred_at":{"type":"string","id":4},"payload_json":{"type":"string","id":5},"correlation_id":{"type":"string","id":6,"options":{"proto3_optional":true}}}}}});
        let mut previous = expected.clone();
        previous["definitions"]["ArtifactMessage"]["fields"]
            .as_object_mut()
            .unwrap()
            .remove("title");
        req["fixture"] = json!({"package":"agentix.semantic.v1","message":"ArtifactMessage","expected":expected,"previous":previous});
    }
    req
}

#[trace("FR-151-AC-3", "FR-151-AC-4")]
#[test]
fn projection_schema_aliases() {
    let tmp = tempdir().unwrap();
    let mut req = official("json");
    if !sdk_installed("@typespec/compiler") {
        run(tmp.path(), &req, "unavailable");
        return;
    }
    let result = run(tmp.path(), &req, "success");
    assert_eq!(
        result["evidence"]["workaround"]["aliases"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        fs::read(tmp.path().join("out/raw-schema.json")).unwrap(),
        include_bytes!(
            "../../../spikes/typespec-feasibility/generated/official/json-schema/semantic.json"
        )
    );
    req["fixture"]["workaround"]["pins"]["ajv"] = json!("8.0.0");
    run(tmp.path(), &req, "invalid");
    req["fixture"]["workaround"]["pins"]["ajv"] = json!("8.20.0");
    req["fixture"]["workaround"]["owner"] = Value::Null;
    run(tmp.path(), &req, "invalid");
    let mut third = official("json");
    let mut mistaken = third.clone();
    mistaken["fixture"]["schemaId"] =
        json!("https://schemas.agent-ix.org/semantic-core/0.1.0/other");
    let path = "packages/semantic-core/main.tsp";
    let body = mistaken["source"]["files"][path]
        .as_str()
        .unwrap()
        .replace(
            "model Artifact {",
            "model Other is Artifact;\n  @id(\"artifact\")\n  model Artifact {",
        )
        .replace(
            "@id(\"artifact\")\n  model Other",
            "@id(\"other\")\n  model Other",
        );
    mistaken["source"]["files"][path] = json!(body);
    let refusal = run(tmp.path(), &mistaken, "invalid");
    assert!(
        refusal["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("Schema ID does not identify"),
        "{refusal}"
    );
    let path = "packages/assurance/main.tsp";
    let body = third["source"]["files"][path]
        .as_str()
        .unwrap()
        .replace("/assurance/0.1.0/", "/other/0.1.0/");
    third["source"]["files"][path] = json!(body);
    run(tmp.path(), &third, "invalid");
}

#[trace("FR-151-AC-3", "FR-151-AC-5")]
#[test]
fn projection_wire_descriptor() {
    let tmp = tempdir().unwrap();
    let mut req = official("protobuf");
    if !sdk_installed("@typespec/compiler") {
        run(tmp.path(), &req, "unavailable");
        return;
    }
    run(tmp.path(), &req, "success");
    assert_eq!(
        fs::read(tmp.path().join("out/raw-wire.proto")).unwrap(),
        include_bytes!(
            "../../../spikes/typespec-feasibility/generated/official/protobuf/semantic.proto"
        )
    );
    let manifest = tmp.path().join("out/projection.json");
    let before = fs::read(&manifest).unwrap();
    let mut nested = req.clone();
    nested["fixture"]["previous"]["definitions"]["ArtifactMessage"]["nested"] =
        json!({"Removed":{"fields":{"lost":{"type":"string","id":1}}}});
    assert!(run(tmp.path(), &nested, "invalid")
        .to_string()
        .contains("nested Protobuf"));
    let mut other: Value = serde_json::from_str(&req.to_string().replace(
        "AgentIx.Semantic.Wire.ArtifactMessage",
        "Other.ArtifactMessage",
    ))
    .unwrap();
    let main = &mut other["source"]["files"]["main.tsp"];
    *main = json!(format!("{}\nnamespace Other {{ model ArtifactMessage {{ id: int32; artifact_type: int32; title: int32; summary: int32; provenance_json: int32; }} }}", main.as_str().unwrap()));
    assert!(run(tmp.path(), &other, "invalid")
        .to_string()
        .contains("declared Protobuf package member"));
    assert_eq!(fs::read(manifest).unwrap(), before);
    req["fixture"]["previous"]["definitions"]["ArtifactMessage"]["fields"]["id"]["id"] = json!(8);
    run(tmp.path(), &req, "invalid");
}

#[trace("FR-151-AC-10")]
#[test]
fn projection_unavailable_tool_preserves_previous_output() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    run(root, &request("markdown"), "success");
    let original = fs::read(root.join("out/projection.json")).unwrap();
    let input = root.join("request.json");
    fs::write(&input, serde_json::to_vec(&archive_request()).unwrap()).unwrap();
    let run_tool = || {
        let output = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .env("PATH", root)
            .arg("project")
            .arg("--request")
            .arg(&input)
            .arg("--out-root")
            .arg(root.join("out"))
            .output()
            .unwrap();
        assert!(!output.status.success());
        let manifest: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(manifest["state"], "unavailable", "{manifest}");
        assert_eq!(
            fs::read(root.join("out/projection.json")).unwrap(),
            original
        );
    };
    run_tool();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("/usr/bin/true", root.join("sysand")).unwrap();
        run_tool();
    }
    fs::write(root.join("out/unrelated"), "untouched").unwrap();
    run(root, &request("markdown"), "invalid");
    assert_eq!(fs::read(root.join("out/unrelated")).unwrap(), b"untouched");
}
