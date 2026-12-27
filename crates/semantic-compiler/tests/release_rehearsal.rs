//! Release qualification against the native CLI and its retained artifact evidence.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ix_trace_rs::trace;
use serde_json::Value;
use sha2::{Digest, Sha256};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn document(run: &Path, path: &str) -> Result<Value> {
    Ok(serde_json::from_slice(&fs::read(run.join(path))?)?)
}

fn archived_ir_documents(root: &Path) -> Result<Vec<String>> {
    fn visit(root: &Path, relative: &Path, documents: &mut Vec<String>) -> Result<()> {
        let path = root.join(relative);
        if path.is_dir() {
            for entry in fs::read_dir(path)? {
                visit(root, &relative.join(entry?.file_name()), documents)?;
            }
        } else if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            let value: Value = serde_json::from_slice(&fs::read(path)?)?;
            for candidate in [&value, &value["ir"]] {
                if candidate["contractVersion"] == "2.0.0" && candidate["types"].is_array() {
                    documents.push(relative.to_string_lossy().replace('\\', "/"));
                }
            }
        }
        Ok(())
    }

    let mut documents = Vec::new();
    visit(root, Path::new(""), &mut documents)?;
    documents.sort();
    Ok(documents)
}

fn verify_python_route_inventory(documents: &[String], route: &[Value]) -> Result<()> {
    let mut expected = documents
        .iter()
        .flat_map(|document| {
            ["python-pydantic-v2", "python-dataclass"]
                .into_iter()
                .map(move |target| (document.clone(), target.to_owned()))
        })
        .collect::<Vec<_>>();
    expected.sort();
    let mut observed = route
        .iter()
        .map(|row| {
            Ok((
                row["document"]
                    .as_str()
                    .ok_or("route row has no document")?
                    .to_owned(),
                row["target"]
                    .as_str()
                    .ok_or("route row has no target")?
                    .to_owned(),
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    observed.sort();
    if observed != expected {
        return Err(
            "Python route does not cover the exact archived IR inventory for both targets".into(),
        );
    }
    Ok(())
}

#[test]
#[trace("FR-190-AC-16")]
fn python_route_inventory_rejects_missing_duplicate_and_extra_rows() {
    let documents = vec!["a.json".to_owned(), "nested/b.json".to_owned()];
    let mut complete = Vec::new();
    for document in &documents {
        for target in ["python-pydantic-v2", "python-dataclass"] {
            complete.push(serde_json::json!({ "document": document, "target": target }));
        }
    }
    assert!(verify_python_route_inventory(&documents, &complete).is_ok());

    let mut missing = complete.clone();
    missing.pop();
    assert!(verify_python_route_inventory(&documents, &missing).is_err());

    let mut duplicate = complete.clone();
    duplicate[3] = duplicate[0].clone();
    assert!(verify_python_route_inventory(&documents, &duplicate).is_err());

    let mut extra = complete;
    extra.push(serde_json::json!({
        "document": "unexpected.json",
        "target": "python-pydantic-v2"
    }));
    assert!(verify_python_route_inventory(&documents, &extra).is_err());
}

/// Check the release directory, the archived executable, and that the bill of
/// materials names every component with a notice in the bundle.
fn verify_bundle(run: &Path, provenance: &Value, inventory: &Value) -> Result<()> {
    let candidate = &provenance["candidate"];
    let version = candidate["compilerVersion"].as_str().ok_or("no version")?;
    let name = format!("semantic-compiler-{version}-x86_64-linux");
    let release = run.join("candidate/release");
    let archive = release.join(format!("{name}.tar.gz"));
    assert_eq!(
        candidate["bundle"]["archive"]["path"]
            .as_str()
            .map(Path::new),
        Some(archive.as_path())
    );
    assert_eq!(
        fs::read_to_string(release.join("SHA256SUMS"))?,
        format!(
            "{}  semantic-compiler-{version}-source.tar\n{}  {name}.tar.gz\n",
            candidate["archive"]["sha256"].as_str().ok_or("no digest")?,
            candidate["bundle"]["archive"]["sha256"]
                .as_str()
                .ok_or("no digest")?
        )
    );
    assert_eq!(fs::read_dir(&release)?.count(), 3);
    assert_eq!(
        document(run, "candidate/bundle-substitution.json")?["subject"],
        candidate["bundle"]["archive"]
    );
    let executable = Command::new("tar")
        .arg("-xzOf")
        .arg(&archive)
        .arg(format!("{name}/bin/semantic-compiler"))
        .output()?;
    assert!(executable.status.success());
    assert_eq!(
        candidate["binary"]["sha256"],
        format!("{:x}", Sha256::digest(&executable.stdout))
    );

    let components = inventory["bundleComponents"]
        .as_array()
        .ok_or("no bundle components")?;
    let listing = Command::new("tar").arg("-tzf").arg(&archive).output()?;
    let listing = String::from_utf8(listing.stdout)?;
    let notices = listing
        .lines()
        .filter(|path| path.starts_with(&format!("{name}/notices/")) && !path.ends_with('/'))
        .count();
    assert_eq!(notices, components.len());
    let lock = fs::read_to_string(run.join("candidate/unpacked/source/Cargo.lock"))?;
    for name in ["quire-rs", "ix-trace-rs"] {
        let source = components
            .iter()
            .find(|component| component["name"] == name)
            .and_then(|component| component["source"].as_str())
            .ok_or(name)?;
        let (repository, commit) = source.split_once(" at commit ").ok_or("no commit")?;
        assert_eq!(repository, format!("https://github.com/agent-ix/{name}"));
        assert!(lock.contains(&format!("#{commit}\"")), "{source}");
    }
    let mut python = components
        .iter()
        .filter(|component| component["ecosystem"] == "python")
        .filter_map(|component| component["name"].as_str())
        .map(|name| name.to_lowercase().replace('_', "-"))
        .collect::<Vec<_>>();
    python.sort();
    assert_eq!(
        python,
        [
            "annotated-types",
            "datamodel-code-generator",
            "inflect",
            "jinja2",
            "markupsafe",
            "more-itertools",
            "pydantic",
            "pydantic-core",
            "pyyaml",
            "typeguard",
            "typing-extensions",
            "typing-inspection",
        ]
    );
    for name in [
        "Rust standard library",
        "@biomejs/cli-linux-x64",
        "@typespec/compiler",
        "serde",
    ] {
        assert!(
            components.iter().any(|component| component["name"] == name),
            "{name}"
        );
    }
    Ok(())
}

#[test]
#[ignore = "builds three independent source archives and requires host isolation plus pinned packaging tools"]
#[trace(
    "TC-1422",
    "TC-1423",
    "TC-1424",
    "TC-1425",
    "TC-2440",
    "TC-2441",
    "TC-2442",
    "TC-2590",
    "TC-2591",
    "TC-2592",
    "TC-2593",
    "TC-2594",
    "TC-2595",
    "TC-2596",
    "TC-2597",
    "TC-2598",
    "TC-2599",
    "TC-2600",
    "TC-2601",
    "TC-2603",
    "TC-2606",
    "FR-158-AC-1",
    "FR-158-AC-2",
    "FR-158-AC-3",
    "FR-158-AC-4",
    "FR-158-AC-5",
    "FR-158-AC-6",
    "FR-158-AC-7",
    "FR-158-AC-9",
    "FR-170-AC-1",
    "FR-171-CON-2",
    "FR-190-AC-1",
    "FR-190-AC-2",
    "FR-190-AC-3",
    "FR-190-AC-4",
    "FR-190-AC-5",
    "FR-190-AC-6",
    "FR-190-AC-7",
    "FR-190-AC-8",
    "FR-190-AC-9",
    "FR-190-AC-10",
    "FR-190-AC-11",
    "FR-190-AC-12",
    "FR-190-AC-14",
    "FR-190-AC-16",
    "FR-190-AC-17",
    "NFR-040-AC-1",
    "NFR-040-AC-2",
    "NFR-040-AC-3",
    "NFR-040-AC-4",
    "NFR-040-AC-6"
)]
fn qualifies_archived_candidate_and_retains_release_evidence() -> Result<()> {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let candidate = env::var("FCD_REHEARSAL_CANDIDATE")?;
    let baseline = env::var("FCD_REHEARSAL_BASELINE")?;
    let run = PathBuf::from(env::var_os("FCD_REHEARSAL_OUTPUT").ok_or("set FCD_REHEARSAL_OUTPUT")?);
    if env::var("FCD_REHEARSAL_VERIFY_RETAINED").as_deref() != Ok("1") {
        let status = Command::new(env!("CARGO_BIN_EXE_release-rehearsal"))
            .current_dir(&checkout)
            .env("MAKEFLAGS", "-ni")
            .env("MFLAGS", "-ni")
            .env("GNUMAKEFLAGS", "-ni")
            .args([&candidate, &baseline])
            .arg(&run)
            .status()?;
        assert!(status.success(), "rehearsal failed: {}", run.display());
    }
    let run = run.canonicalize()?;

    let provenance = document(&run, "provenance.json")?;
    assert_eq!(provenance["candidate"]["revision"], candidate);
    assert_eq!(provenance["baseline"]["revision"], baseline);
    assert_eq!(provenance["repeatCompiler"]["revision"], candidate);
    assert_eq!(provenance["irContract"], "2.0.0");
    for (directory, compiler) in [
        ("baseline", &provenance["baseline"]),
        ("candidate", &provenance["candidate"]),
        ("repeat", &provenance["repeatCompiler"]),
    ] {
        let isolation = document(&run, &format!("{directory}/source-isolation.json"))?;
        assert_eq!(isolation["checkoutReadDenied"], true);
        assert_eq!(isolation["extractedManifestReadable"], true);
        assert_eq!(isolation["archiveSha256"], compiler["archive"]["sha256"]);
        let schema = compiler["schemaSubjects"]
            .as_array()
            .ok_or("missing archived schemas")?;
        let archive_schemas = run.join(directory).join("unpacked/source/schema/semantic");
        for segment in ["v1", "v2"] {
            let schema_dir = archive_schemas.join(segment);
            if segment == "v2" && !schema_dir.try_exists()? {
                continue;
            }
            let archived_schema = schema_dir.join("semantic-ir.schema.json");
            let digest = format!("{:x}", Sha256::digest(fs::read(&archived_schema)?));
            assert!(schema.iter().any(|row| {
                row["path"]
                    .as_str()
                    .is_some_and(|path| Path::new(path) == archived_schema)
                    && row["sha256"] == digest
            }));
        }
        let refusal = document(&run, &format!("{directory}/source-substitution.json"))?;
        assert!(refusal["refusal"]
            .as_str()
            .is_some_and(|message| message.starts_with("SHA-256 mismatch")));
        assert!(!run.join(directory).join("substituted-unpacked").exists());
    }
    assert_eq!(
        document(&run, "candidate/admitted.json")?["contractVersion"],
        "2.0.0"
    );
    assert_eq!(
        document(&run, "candidate/inspection-2.0.0.json")?["diagnostics"],
        serde_json::json!([])
    );
    for version in ["1.0.0", "1.1.0"] {
        let report = document(&run, &format!("candidate/inspection-{version}.json"))?;
        assert_eq!(report["diagnostics"][0]["pointer"], "/ir/contractVersion");
        assert_eq!(
            report["diagnostics"][0]["code"],
            "agent-ix.semantic-ir.SCHEMA_VIOLATION"
        );
    }

    let canaries = provenance["canaries"]
        .as_array()
        .ok_or("missing canaries")?;
    assert_eq!(canaries.len(), 3);
    for canary in canaries {
        let language = canary["language"]
            .as_str()
            .ok_or("missing canary language")?;
        assert_eq!(
            canary["compilerArchiveSha256"],
            provenance["candidate"]["archive"]["sha256"]
        );
        assert_eq!(
            canary["compilerSha256"],
            provenance["candidate"]["binary"]["sha256"]
        );
        assert!(Path::new(
            canary["installedDependencies"]
                .as_str()
                .ok_or("no installed dependencies")?
        )
        .is_file());
        let log = fs::read_to_string(run.join(format!("candidate/{language}/consumer/run.log")))?;
        assert!(
            log.contains("admitted Note and refused an empty id"),
            "{log}"
        );
        if language == "rust" {
            assert_eq!(
                canary["packagingInputs"]["packager"],
                provenance["candidate"]["tools"]["cargo"]
            );
        }
    }
    let refusal = document(&run, "candidate/canary-substitution.json")?;
    let rejected = refusal
        .as_array()
        .ok_or("missing native substitution results")?;
    assert_eq!(rejected.len(), 3);
    for result in rejected {
        assert!(result["refusal"]
            .as_str()
            .is_some_and(|message| message.starts_with("SHA-256 mismatch")));
    }
    let inventory = document(&run, "bill-of-materials.json")?;
    assert!(inventory["candidateCompilerBuild"]["packages"]
        .as_array()
        .ok_or("no Cargo inventory")?
        .iter()
        .any(|package| package["name"] == "agent-ix-semantic-compiler"
            && package["version"].is_string()));
    let dependencies = inventory["installedCanaryDependencies"]
        .as_array()
        .ok_or("no installed inventories")?;
    assert_eq!(dependencies.len(), 3);
    assert!(dependencies
        .iter()
        .all(|entry| entry["dependencies"].is_object() || entry["dependencies"].is_array()));

    verify_bundle(&run, &provenance, &inventory)?;

    let input = document(&run, "repeatability-inputs.json")?;
    assert_eq!(input["stageToolsAndLocksMatch"], true);
    assert_eq!(input["canaryPackagingInputsMatch"], true);
    let reproducibility = document(&run, "reproducibility.json")?;
    let pairs = reproducibility
        .as_array()
        .ok_or("missing archive comparisons")?;
    assert_eq!(pairs.len(), 5);
    assert!(pairs.iter().all(
        |entry| entry["equal"] == true && entry["first"]["sha256"] == entry["second"]["sha256"]
    ));

    let corpus = document(&run, "candidate/differential.json")?;
    assert_eq!(corpus["exitCode"], 0);
    let bindings = document(&run, "candidate/corpus-bindings.json")?;
    let bindings = bindings.as_array().ok_or("missing adapter bindings")?;
    let exercised = corpus["adapters"]
        .as_array()
        .ok_or("missing corpus adapters")?;
    assert_eq!(bindings.len(), exercised.len());
    for adapter in exercised {
        assert_eq!(adapter["matched"], corpus["cases"]);
        assert_eq!(adapter["unmet"], 0);
        assert_eq!(adapter["failed"], 0);
        let command = bindings
            .iter()
            .find(|record| record["adapter"] == adapter["adapter"])
            .ok_or("adapter was not bound")?;
        assert_eq!(
            command["compilerArchiveSha256"],
            provenance["candidate"]["archive"]["sha256"]
        );
        if adapter["adapter"] != "rust-backend" {
            assert_eq!(
                command["command"][0],
                provenance["candidate"]["binary"]["path"]
            );
            assert_eq!(
                command["executableSha256"],
                provenance["candidate"]["binary"]["sha256"]
            );
        }
    }

    let route = document(&run, "candidate/python-route.json")?;
    let route = route.as_array().ok_or("missing Python comparison")?;
    assert!(route.iter().all(|row| row["equal"] == true));
    let fixture_root = run.join("candidate/unpacked/source/fixtures/semantic/v1");
    let documents = archived_ir_documents(&fixture_root)?;
    assert!(
        !documents.is_empty(),
        "archived IR 2.0.0 fixture inventory is empty"
    );
    verify_python_route_inventory(&documents, route)?;
    for target in ["python-pydantic-v2", "python-dataclass"] {
        assert!(route.iter().any(|row| {
            row["document"] == "target-verdicts.json"
                && row["target"] == target
                && row["status"] == 0
        }));
    }

    let rollback = document(&run, "rollback.json")?;
    for (key, name) in [
        ("qualification", "qualification"),
        ("failedCandidateControl", "failure-control"),
    ] {
        let check = &rollback[key];
        assert_eq!(check["candidatePassed"], name == "qualification");
        assert_eq!(check["baselineRestored"], true);
        assert_eq!(check["candidateWithdrawn"], true);
        assert_eq!(check["originalArchivesRetrievable"], true);
        assert_eq!(
            check["baselineCompilerSha256"],
            provenance["baseline"]["binary"]["sha256"]
        );
        let before = run.join(format!("baseline/{name}-before.json"));
        let after = run.join(format!("baseline/{name}-after.json"));
        assert_eq!(fs::read(before)?, fs::read(after)?);
    }
    let substituted = &rollback["substitutedBaselineControl"];
    assert_eq!(substituted["candidatePassed"], true);
    assert_eq!(substituted["baselineRestored"], false);
    assert_eq!(substituted["rollbackDigestRefused"], true);
    assert_eq!(substituted["candidateWithdrawn"], true);
    assert!(!run
        .join("baseline/substituted-baseline-after.json")
        .exists());

    let assessment = document(&run, "assessment.json")?;
    assert_eq!(assessment["qualification"]["candidateRevision"], candidate);
    let historical = document(&run, "excluded-generation.json")?;
    assert_eq!(
        historical["revision"],
        "aa03bc4cfb19773e037df979a43161fd8fa5491d"
    );
    assert_eq!(historical["strictExit"], 1);
    assert_eq!(historical["strictReportProduced"], false);
    assert_eq!(
        historical["retainedAdmission"]["diagnostics"]
            .as_array()
            .ok_or("missing historical admission diagnostics")?
            .len(),
        7
    );
    for path in [
        "conformance/corpus.json",
        "conformance/divergences.json",
        "conformance/thresholds.json",
        "conformance/adapters/registry.json",
    ] {
        let tracked = Command::new("git")
            .current_dir(&checkout)
            .args(["show", &format!("{candidate}:{path}")])
            .output()?;
        assert!(tracked.status.success(), "could not read candidate {path}");
        assert_eq!(
            fs::read(run.join("candidate/unpacked/source").join(path))?,
            tracked.stdout,
            "archived qualification changed {path}"
        );
    }
    let receipt = document(&run, "qualification-inputs.json")?;
    assert_eq!(receipt["sourceRevision"], candidate);
    assert_eq!(receipt["technicalHolds"], serde_json::json!([]));
    assert_eq!(
        receipt["authorWorkflows"],
        serde_json::json!({"x86_64-linux": {
            "bundleSha256": receipt["subjects"]["bundle-x86_64-linux"]["sha256"],
            "failure": null,
        }})
    );
    assert_eq!(
        assessment["qualification"]["technicalHolds"],
        serde_json::json!([])
    );
    assert_eq!(
        assessment["publicDownload"],
        "pending the publication decision"
    );
    let compatibility = fs::read_to_string(run.join("compatibility-checks.log"))?;
    assert_eq!(
        compatibility.lines().last(),
        Some("Archived compatibility checks completed")
    );
    assert!(
        compatibility.contains("test compatibility_gate_requires_full_package_agreement ... ok")
    );
    assert!(compatibility.contains("documents agree; 0 divergence rows, 0 unadjudicated"));
    for (name, artifact) in receipt["subjects"]
        .as_object()
        .ok_or("missing receipt subjects")?
    {
        let path = artifact["path"].as_str().ok_or("missing artifact path")?;
        let bytes = fs::read(run.join(path))?;
        assert_eq!(
            artifact["sha256"],
            format!("{:x}", Sha256::digest(bytes)),
            "{name}"
        );
    }
    assert_eq!(assessment["recommendation"], "hold");
    Ok(())
}
