use std::io::Cursor;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use ix_trace_rs::trace;

use super::*;
use crate::release_support::Receipt;

const PROFILE_JSON: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../packages/semantic-kernel/profiles/fr-088-declaration-schema.json"
));

fn repository() -> io::Result<PathBuf> {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
}

fn edit(root: &Path, file: &str, mutate: impl FnOnce(&mut Value)) -> io::Result<()> {
    let mut value = json_input(root, file)?;
    mutate(&mut value);
    super::super::write_json(&root.join(file), &value)
}

fn retain(root: &Path, file: &str, contents: &[u8]) -> io::Result<()> {
    let path = root.join(file);
    fs::create_dir_all(path.parent().expect("fixture file has a parent"))?;
    fs::write(path, contents)
}

fn fixture_archive(root: &Path) -> io::Result<Artifact> {
    let archive = root.join("candidate.tar");
    let status = Command::new("tar")
        .current_dir(root.join("unpacked"))
        .arg("-cf")
        .arg(&archive)
        .arg("source")
        .status()?;
    assert!(status.success());
    Artifact::record(root, &archive)
}

fn fixture_receipt(root: &Path, compiler: Artifact) -> io::Result<Run> {
    Receipt {
        source_revision: "a".repeat(40),
        compiler_version: "0.1.0".into(),
        tracked_inputs: vec![],
        subjects: BTreeMap::from([("compiler".into(), compiler)]),
        author_workflows: BTreeMap::new(),
        technical_holds: vec![],
    }
    .write(root)?;
    Run::open(root)
}

#[test]
#[trace("TC-2499", "FR-088-AC-18")]
fn admits_exact_profile_and_refuses_scoped_variation_before_emitting_evidence() -> io::Result<()> {
    let default_limits = IrLimits::default();
    let version = "0.4.6";
    let exact = scoped_profile(PROFILE_JSON.as_bytes(), default_limits, version)?;
    let mismatches = [
        (
            "/identity",
            json!("ix://agent-ix/filament-core-data/profile/other"),
        ),
        ("/version", json!("1.0.1")),
        ("/authority", json!("semantic-source")),
        ("/editDirection", json!("write-only")),
        ("/roundTrip", json!("semantic-lossless")),
        ("/unknownPolicy", json!("preserve")),
        ("/unknownPolicy", json!("surface")),
        (
            "/allowedOmissions",
            json!(["ix://agent-ix/semantic-core/TypeRef"]),
        ),
        ("/enrichment", json!(true)),
        ("/materializationLifetime", json!("run")),
        ("/options/target", json!("avro")),
        ("/options/indexPath", json!("alternate.json")),
        ("/options/semanticCoreVersion", json!("0.4.5")),
        ("/options/schemaMediaType", json!("application/json")),
        ("/options/indexMediaType", json!("application/schema+json")),
        (
            "/options/instanceMediaType",
            json!("application/schema+json"),
        ),
        ("/options/schemaIdentity", json!("relative-id")),
        ("/options/discriminator", json!("tag")),
        ("/options/canonicalization", json!("normalize")),
    ];
    for (pointer, replacement) in mismatches {
        let mut changed = exact.clone();
        *changed.pointer_mut(pointer).expect("tested required field") = replacement;
        let text = changed.to_string();
        admit_document(DocumentKind::Profile, &text, ReadLimits::default())
            .expect("mutation passes generic admission");
        let error = scoped_profile(text.as_bytes(), default_limits, version).unwrap_err();
        assert!(
            error.to_string().contains(&format!("{PROFILE}{pointer}")),
            "{error}"
        );
    }
    let limits = IrLimits {
        max_input_bytes: PROFILE_JSON.len() + 2,
        ..default_limits
    };
    let mut padded = PROFILE_JSON.as_bytes().to_vec();
    padded.resize(limits.max_input_bytes, b' ');
    assert!(scoped_profile(&padded, limits, version).is_ok());
    padded.push(b'!');
    let read_error = bounded(Cursor::new(&padded), PROFILE, limits.max_input_bytes).unwrap_err();
    let parse_error = scoped_profile(&padded, limits, version).unwrap_err();
    assert_eq!(read_error.to_string(), parse_error.to_string());
    assert!(parse_error.to_string().contains("maxInputBytes"));
    let scratch = tempfile::tempdir()?;
    let root = scratch.path().canonicalize()?;
    retain(&root, CORE_PACKAGE, &bytes(&repository()?, CORE_PACKAGE)?)?;
    retain(&root, "alternate-profile.json", PROFILE_JSON.as_bytes())?;
    assert!(Declarations::read(&root)
        .unwrap_err()
        .to_string()
        .contains(PROFILE));
    Ok(())
}

#[test]
#[trace("TC-2500", "FR-088-AC-12", "FR-088-AC-19")]
fn binds_all_declarations_and_refuses_inventory_and_reference_drift() -> io::Result<()> {
    let source = repository()?;
    let declarations = Declarations::read(&source)?;
    assert_eq!(declarations.package_version, "0.4.6");
    assert_eq!(declarations.exports.len(), 38);
    assert_eq!(declarations.external_resolutions, 0);
    assert!(declarations.references > 0);

    let scratch = tempfile::tempdir()?;
    let root = scratch.path().canonicalize()?;
    for file in declarations.tracked_inputs() {
        retain(&root, &file, &bytes(&source, &file)?)?;
    }
    let rust = Declarations::read(&root)?;
    assert_eq!(declarations, rust);
    let wire = format!("{SCHEMAS}/TypeRefTarget.json");
    fs::remove_file(root.join(&wire))?;
    assert!(Declarations::read(&root)
        .unwrap_err()
        .to_string()
        .contains("missing TypeRefTarget.json"));
    retain(&root, &wire, &bytes(&source, &wire)?)?;

    let unindexed = format!("{SCHEMAS}/Unindexed.json");
    retain(&root, &unindexed, b"{}")?;
    assert!(Declarations::read(&root)
        .unwrap_err()
        .to_string()
        .contains("unexpected Unindexed.json"));
    fs::remove_file(root.join(unindexed))?;

    edit(&root, INDEX, |index| {
        let documents = index["documents"]
            .as_array_mut()
            .expect("indexed documents");
        documents.insert(0, documents[0].clone());
    })?;
    assert!(Declarations::read(&root)
        .unwrap_err()
        .to_string()
        .contains("duplicate or unsorted schema ClauseLanguage.json"));
    retain(&root, INDEX, &bytes(&source, INDEX)?)?;

    let schema = format!("{SCHEMAS}/TypeRef.json");
    for reference in [
        "https://example.invalid/x.json",
        "../outside.json",
        "/etc/passwd",
        "#/absent",
    ] {
        edit(&root, &schema, |document| {
            document["properties"]["target"]["$ref"] = reference.into()
        })?;
        let error = Declarations::read(&root).unwrap_err().to_string();
        assert!(
            error.contains("TypeRef.json/properties/target/$ref") && error.contains(reference),
            "{error}"
        );
    }
    Ok(())
}

#[test]
#[trace("TC-2501", "FR-088-AC-20")]
fn requires_the_actual_selected_branch_closure_diagnostic_in_captured_observations(
) -> io::Result<()> {
    let instance = json!({"target": {"kind": "KernelScalar", "value": "String", "extra": 1}});
    let closure = Some(("/target/extra", "#/oneOf/1/unevaluatedProperties/not"));
    let mut observation = Witness {
        id: "PAR-0114".into(),
        instance: instance.clone(),
        after_validation: instance.clone(),
        accepted: false,
        errors: vec![AjvDiagnostic {
            keyword: "not".into(),
            schema_path: "#/oneOf/0/unevaluatedProperties/not".into(),
            instance_path: "/target/extra".into(),
            params: json!({}),
            message: "must NOT be valid".into(),
        }],
    };
    assert!(witness(&observation, "PAR-0114", &instance, closure).is_err());
    observation.errors[0].schema_path = "#/oneOf/1/unevaluatedProperties/not".into();
    witness(&observation, "PAR-0114", &instance, closure)?;
    observation.after_validation["target"]["value"] = json!("changed");
    assert!(witness(&observation, "PAR-0114", &instance, closure).is_err());
    Ok(())
}

#[test]
#[trace("TC-2502", "FR-171-AC-8")]
fn verifies_exact_regular_archive_members_and_refuses_missing_report() -> io::Result<()> {
    let temporary = tempfile::tempdir()?;
    let root = temporary.path().canonicalize()?;
    let source = root.join("unpacked/source");
    retain(&source, PROFILE, PROFILE_JSON.as_bytes())?;
    retain(&source, INDEX, b"{}")?;
    let archive = root.join("candidate.tar");
    let compiler = fixture_archive(&root)?;
    let inputs = [PROFILE.to_owned()].into_iter().collect();
    verify_archive_inputs(&archive, &source, &inputs)?;
    assert!(fixture_receipt(&root, compiler)?
        .verify_declaration_profile()
        .unwrap_err()
        .to_string()
        .contains("missing run subject declaration-profile"));
    retain(&source, PROFILE, b"changed retained bytes")?;
    assert!(verify_archive_inputs(&archive, &source, &inputs)
        .unwrap_err()
        .to_string()
        .contains(PROFILE));

    fs::remove_file(source.join(PROFILE))?;
    let outside = root.join("out-of-root");
    retain(&root, "out-of-root", PROFILE_JSON.as_bytes())?;
    symlink(outside, source.join(PROFILE))?;
    let error = verify_archive_inputs(Path::new("/archive-must-not-be-read"), &source, &inputs)
        .unwrap_err();
    assert!(
        error.to_string().contains("outside its permitted root"),
        "{error}"
    );
    Ok(())
}

#[test]
#[trace("TC-2499", "TC-2502", "FR-088-AC-18", "FR-171-AC-8")]
fn the_archived_index_selects_the_profile_at_staging_and_reassessment() -> io::Result<()> {
    let scratch = tempfile::tempdir()?;
    let root = scratch.path().canonicalize()?;
    let source = root.join("unpacked/source");
    let revision = "a".repeat(40);
    retain(&source, "other-target.json", b"{}")?;
    let unrelated = fixture_archive(&root)?;
    assert!(!selected_for_staging(
        &root, &source, &revision, &unrelated
    )?);
    fixture_receipt(&root, unrelated)?.verify_declaration_profile()?;

    retain(&source, INDEX, b"{}")?;
    let missing = fixture_archive(&root)?;
    let staging = selected_for_staging(&root, &source, &revision, &missing).unwrap_err();
    let retained = fixture_receipt(&root, missing)?
        .verify_declaration_profile()
        .unwrap_err();
    assert!(staging.to_string().contains(PROFILE));
    assert_eq!(staging.to_string(), retained.to_string());

    retain(&source, PROFILE, PROFILE_JSON.as_bytes())?;
    let selected = fixture_archive(&root)?;
    assert!(selected_for_staging(&root, &source, &revision, &selected)?);
    fs::remove_file(source.join(PROFILE))?;
    let error = selected_for_staging(&root, &source, &revision, &selected).unwrap_err();
    assert!(error.to_string().contains(PROFILE));
    Ok(())
}

#[test]
#[trace("TC-2501", "FR-088-AC-20")]
fn the_locked_ajv_version_comes_from_the_document_of_the_project() -> io::Result<()> {
    const PNPM: &str = "importers:\n  .:\n    packageManagerDependencies:\n      pnpm:\n        version: 12.30.1\n";
    const PROJECT: &str =
        "importers:\n  .:\n    devDependencies:\n      ajv:\n        version: 8.20.0\n";
    for lock in [PROJECT.to_owned(), format!("---\n{PNPM}\n---\n{PROJECT}")] {
        assert_eq!(locked_ajv(lock.as_bytes())?.as_deref(), Some("8.20.0"));
    }
    assert_eq!(locked_ajv(PNPM.as_bytes())?, None);
    assert!(locked_ajv(b"importers: [").is_err());
    let repository = locked_ajv(&bytes(&repository()?, LOCK)?)?;
    assert!(repository.is_some());
    Ok(())
}
