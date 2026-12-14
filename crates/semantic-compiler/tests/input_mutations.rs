use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

use agent_ix_semantic_compiler::{
    compatibility,
    frontend::kernel::lower_bundle,
    package_document::{admit_document, DocumentKind, PackageDocumentError},
    package_resolve::resolve_packages,
    read_ir, rust_serde,
    targets::{generate_with_producer, Producer, State, Target},
    ImportedExports,
};
use agent_ix_semantic_ir::json::{parse, Json, ReadLimits};
use ix_trace_rs::trace;
use serde_json::{json, Value};

const PACKAGE: &str = include_str!(
    "../../../test/fixtures/compiler/shared/typespec/records-and-scalars/package-manifest.json"
);
const IR: &str =
    include_str!("../../../fixtures/semantic/v1/positive/sysml-config-domain-bundle.json");
const IDENTIFIER: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/Identifier.json");
const SEEDS: usize = 512;
/// Fixed seeds per surface of the second fuzz: compatibility diff, package
/// resolution and the four generation targets.
const SURFACE_SEEDS: usize = 128;
const CORE: &str = include_str!("../../../conformance/bases/core-2-0.json");
const REQUEST: &str = include_str!("../../../fixtures/semantic/v1/positive/compiler-request.json");
const PROFILE: &str = include_str!("../../../fixtures/semantic/v1/positive/profile.json");
const DIAMOND: [(&str, &str); 4] = [
    (
        "root/package-manifest.json",
        include_str!(
            "../../../test/fixtures/compiler/cases/diamond/root/root/package-manifest.json"
        ),
    ),
    (
        "registry/left/package-manifest.json",
        include_str!(
            "../../../test/fixtures/compiler/cases/diamond/registry/left/package-manifest.json"
        ),
    ),
    (
        "registry/right/package-manifest.json",
        include_str!(
            "../../../test/fixtures/compiler/cases/diamond/registry/right/package-manifest.json"
        ),
    ),
    (
        "registry/core/package-manifest.json",
        include_str!(
            "../../../test/fixtures/compiler/cases/diamond/registry/core/package-manifest.json"
        ),
    ),
];

fn registered_codes() -> BTreeSet<String> {
    [
        (include_str!("../data/diagnostics.json"), "entries"),
        (
            include_str!("../data/rust-serde/diagnostics.json"),
            "entries",
        ),
        (
            include_str!("../../../conformance/diagnostic-codes.json"),
            "codes",
        ),
    ]
    .into_iter()
    .flat_map(|(text, key)| {
        let register: Value = serde_json::from_str(text).unwrap();
        register[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["code"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    })
    .collect()
}

fn edit_json_text(original: &str, seed: usize) -> String {
    let offset = (seed * 4409) % original.len();
    let mut bytes = original.as_bytes().to_vec();
    assert!(bytes.is_ascii(), "the text mutation fixtures are ASCII");
    bytes[offset] = 32 + (seed % 94) as u8;
    String::from_utf8(bytes).unwrap()
}

#[trace("TC-586", "NFR-020-AC-8")]
#[test]
fn mutated_manifests_and_ir_return_only_registered_diagnostics() {
    let registered = registered_codes();
    let limits = ReadLimits::default();
    assert!(admit_document(DocumentKind::Manifest, PACKAGE, limits).is_ok());
    assert!(read_ir(IR.as_bytes(), ImportedExports::Unknown)
        .unwrap()
        .diagnostics()
        .is_empty());

    let mut parse_refusals = (0, 0);
    let mut located_refusals = (0, 0);
    for seed in 0..SEEDS {
        let manifest = edit_json_text(PACKAGE, seed);
        match admit_document(DocumentKind::Manifest, &manifest, limits) {
            Ok(_) => {}
            Err(PackageDocumentError::Parse(_) | PackageDocumentError::Instance(_)) => {
                parse_refusals.0 += 1;
            }
            Err(PackageDocumentError::Invalid(findings)) => {
                located_refusals.0 += 1;
                for finding in findings {
                    assert!(
                        registered.contains(finding.code),
                        "seed {seed}: {finding:?}"
                    );
                }
            }
            Err(error) => panic!("seed {seed}: unexpected manifest setup failure: {error:?}"),
        }
        let ir = edit_json_text(IR, seed);
        match read_ir(ir.as_bytes(), ImportedExports::Unknown) {
            Ok(admitted) => {
                located_refusals.1 += usize::from(!admitted.diagnostics().is_empty());
                for finding in admitted.diagnostics() {
                    assert!(
                        registered.contains(finding.code),
                        "seed {seed}: {finding:?}"
                    );
                }
            }
            Err(_) => parse_refusals.1 += 1,
        }
    }
    assert!(parse_refusals.0 > 0 && parse_refusals.1 > 0);
    assert!(located_refusals.0 > 0 && located_refusals.1 > 0);
}

#[trace("FR-084-AC-19")]
#[test]
fn mutated_kernel_bundles_leave_inputs_unchanged_and_return_a_verdict() {
    let registered = registered_codes();
    let identifier: Value = serde_json::from_str(IDENTIFIER).unwrap();
    let mut admitted = 0;
    let mut refused = 0;
    for seed in 0..SEEDS {
        let mut schema = identifier.clone();
        schema["description"] = format!("mutated schema {seed}").into();
        match seed % 4 {
            0 => schema["patternProperties"] = serde_json::json!({}),
            1 => schema["type"] = serde_json::json!(["string", seed]),
            2 => schema["$id"] = "malformed".into(),
            _ => {}
        }
        let input = parse(&schema.to_string()).unwrap();
        let original = input.clone();
        match lower_bundle(&[("Identifier.json", &input)]) {
            Ok(_) => admitted += 1,
            Err(findings) => {
                refused += 1;
                assert!(!findings.is_empty(), "seed {seed}");
                for finding in findings {
                    assert!(
                        registered.contains(finding.code),
                        "seed {seed}: {finding:?}"
                    );
                }
            }
        }
        assert_eq!(input, original, "seed {seed}");
    }
    assert!(
        admitted > 0 && refused > 0,
        "{admitted} admitted, {refused} refused"
    );
}

/// One printable byte of `original` replaced. The surface salt moves each
/// surface's edits to its own offsets.
fn edit_text(original: &str, seed: usize, salt: usize) -> String {
    assert!(original.is_ascii(), "the text mutation fixtures are ASCII");
    let offset = (seed * 4409 + salt) % original.len();
    let mut bytes = original.as_bytes().to_vec();
    bytes[offset] = 32 + (seed % 94) as u8;
    String::from_utf8(bytes).unwrap()
}

#[trace("NFR-020-AC-8")]
#[test]
fn mutated_compatibility_inputs_terminate_and_leave_the_documents_unchanged() {
    eprintln!("compatibility diff: seeds 0..{SURFACE_SEEDS}, offset (seed * 4409 + 1) % length");
    let original: Value = serde_json::from_str(IR).unwrap();
    let evidence = serde_json::json!({});
    let (mut reported, mut refused) = (0, 0);
    for seed in 0..SURFACE_SEEDS {
        // Both sides take turns being the mutated one.
        let mutated = edit_text(IR, seed, 1);
        let Ok(changed) = serde_json::from_str::<Value>(&mutated) else {
            refused += 1;
            continue;
        };
        let (old, new) = if seed % 2 == 0 {
            (original.clone(), changed.clone())
        } else {
            (changed.clone(), original.clone())
        };
        let (old_before, new_before) = (old.clone(), new.clone());
        match compatibility::diff(&old, &new, &evidence) {
            Ok(report) => {
                reported += 1;
                assert!(
                    serde_json::to_value(&report).is_ok(),
                    "seed {seed}: {report:?}"
                );
            }
            Err(error) => {
                refused += 1;
                let message = error.to_string();
                assert!(
                    !message.chars().any(char::is_control) && message.chars().count() <= 360,
                    "seed {seed}: {message:?}"
                );
            }
        }
        assert_eq!(old, old_before, "seed {seed}");
        assert_eq!(new, new_before, "seed {seed}");
    }
    assert!(
        reported > 0 && refused > 0,
        "{reported} reported, {refused} refused"
    );
}

#[trace("NFR-020-AC-8")]
#[test]
fn mutated_package_manifest_sets_resolve_or_refuse_with_registered_codes() {
    eprintln!("package resolution: seeds 0..{SURFACE_SEEDS}, one of four manifests, offset (seed * 4409 + 2) % length");
    let registered = registered_codes();
    let limits = ReadLimits::default();
    let (mut resolved, mut refused) = (0, 0);
    for seed in 0..SURFACE_SEEDS {
        let scratch = tempfile::tempdir().unwrap();
        let victim = seed % DIAMOND.len();
        for (at, (path, text)) in DIAMOND.iter().enumerate() {
            let text = if at == victim {
                edit_text(text, seed, 2)
            } else {
                (*text).to_owned()
            };
            let path = scratch.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::create_dir_all(path.parent().unwrap().join("types")).unwrap();
            fs::write(&path, text).unwrap();
        }
        let before = tree(scratch.path());
        let search = [
            scratch.path().join("registry/left"),
            scratch.path().join("registry/right"),
            scratch.path().join("registry/core"),
        ]
        .map(|path| path.parent().unwrap().to_owned());
        match resolve_packages(&scratch.path().join("root"), &search[..1], limits, 1000) {
            Ok(_) => resolved += 1,
            Err(error) => {
                refused += 1;
                let message = error.to_string();
                assert!(
                    !message.chars().any(|c| c.is_control() && c != '\n'),
                    "seed {seed}: {message:?}"
                );
                for code in codes_of(&error) {
                    assert!(registered.contains(code), "seed {seed}: {code} in {error}");
                }
            }
        }
        assert_eq!(
            before,
            tree(scratch.path()),
            "seed {seed}: the inputs changed"
        );
    }
    assert!(
        resolved > 0 && refused > 0,
        "{resolved} resolved, {refused} refused"
    );
}

/// Every file under `root` with its bytes.
fn tree(root: &std::path::Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.to_owned()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                files.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
    }
    files
}

/// The diagnostic codes a resolution failure carries.
fn codes_of(
    error: &agent_ix_semantic_compiler::package_resolve::ResolveError,
) -> Vec<&'static str> {
    use agent_ix_semantic_compiler::package_resolve::ResolveError;
    match error {
        ResolveError::File(_) => Vec::new(),
        ResolveError::Document { code, .. } => vec![*code],
        ResolveError::Selection(selection) => vec![selection.code()],
        ResolveError::Graph {
            selection,
            findings,
        } => selection
            .iter()
            .map(|selection| selection.code())
            .chain(findings.iter().map(|finding| finding.code))
            .collect(),
    }
}

/// The compile request for `target` around `ir`, as the generate command builds it.
fn generation_request(target: Target, ir: Json) -> Json {
    let features = json!([
        "scalar",
        "record",
        "enum",
        "union",
        "alias",
        "sequence",
        "map",
        "reference",
        "multiplicity",
        "nullability",
        "constraint",
        "unknown-policy",
        "extension",
        "identity-metadata"
    ]);
    let backend = match target {
        Target::Rust => rust_serde::backend(),
        Target::TypeScript => {
            json!({"identity": "ix://agent-ix/filament-core-data/backend/typescript",
            "version": "0.1.0", "supportedIrVersions": ["2.0.0"], "supportedFeatures": [
                "scalar", "record", "enum", "union", "alias", "sequence", "map", "reference",
                "supertypes", "feature-redefinition", "operation-contract", "populations",
                "recursion", "multiplicity", "nullability", "unknown-policy", "constraint",
                "relationship", "extension", "occurrence", "runtime-validation",
                "identity-metadata"], "options": {}})
        }
        Target::JsonSchema => json!({"identity": agent_ix_semantic_compiler::json_schema::IDENTITY,
            "version": "0.1.0", "supportedIrVersions": ["2.0.0"], "supportedFeatures": features, "options": {}}),
        _ => json!({"identity": "ix://agent-ix/filament-core-data/backend/python",
            "version": "0.1.0", "supportedIrVersions": ["2.0.0"], "supportedFeatures": features, "options": {}}),
    };
    let mut request: Value = serde_json::from_str(REQUEST).unwrap();
    request["profile"] = serde_json::from_str(PROFILE).unwrap();
    request["mappings"] = json!([]);
    request["backend"] = backend;
    let mut request = parse(&request.to_string()).unwrap();
    let Json::Object(members) = &mut request else {
        unreachable!()
    };
    members.iter_mut().find(|(name, _)| name == "ir").unwrap().1 = ir;
    request
}

#[trace("NFR-020-AC-8", "FR-058-AC-3")]
#[test]
fn mutated_documents_generate_or_refuse_with_registered_codes_in_every_target() {
    let registered = registered_codes();
    let bundle: Value = serde_json::from_str(CORE).unwrap();
    let text = serde_json::to_string_pretty(&bundle["ir"]).unwrap();
    for (salt, target) in [
        Target::Rust,
        Target::TypeScript,
        Target::JsonSchema,
        Target::PythonPydantic,
    ]
    .into_iter()
    .enumerate()
    {
        let name = target.registration().0;
        eprintln!(
            "generate {name}: seeds 0..{SURFACE_SEEDS}, offset (seed * 4409 + {}) % length",
            3 + salt
        );
        let (mut generated, mut refused) = (0, 0);
        for seed in 0..SURFACE_SEEDS {
            let mutated = edit_text(&text, seed, 3 + salt);
            let Ok(ir) = parse(&mutated) else {
                refused += 1;
                continue;
            };
            let request = generation_request(target, ir);
            let before = request.clone();
            // The Python producer is not run: a producer that fails stands for any refusal after projection.
            let mut producer: Box<Producer<'_>> =
                Box::new(|_| Err("no producer in this check".to_owned()));
            let generation = generate_with_producer(
                target,
                &request,
                |text, _| text.to_owned(),
                Some(&mut *producer),
            )
            .unwrap_or_else(|error| panic!("{name} seed {seed}: {error}"));
            for entry in &generation.diagnostics {
                assert!(
                    registered.contains(entry.code),
                    "{name} seed {seed}: {}",
                    entry.code
                );
                assert!(
                    !entry.message.chars().any(char::is_control),
                    "{name} seed {seed}: {:?}",
                    entry.message
                );
            }
            match generation.state {
                State::Success | State::Lossy => {
                    generated += 1;
                    assert!(!generation.files.is_empty(), "{name} seed {seed}");
                    assert!(
                        generation.diagnostics.iter().all(|entry| !entry.blocking),
                        "{name} seed {seed}: {:?}",
                        generation.diagnostics
                    );
                }
                State::Invalid | State::Unsupported => {
                    refused += 1;
                    assert!(generation.files.is_empty(), "{name} seed {seed}");
                    assert!(
                        generation.diagnostics.iter().any(|entry| entry.blocking),
                        "{name} seed {seed}: refused without a blocking diagnostic"
                    );
                }
                State::Unavailable => panic!("{name} seed {seed}: unavailable"),
            }
            assert_eq!(request, before, "{name} seed {seed}: the request changed");
        }
        eprintln!("{name}: {generated} generated, {refused} refused");
        assert!(refused > 0, "{name}: nothing was refused");
        assert!(
            generated > 0 || target == Target::PythonPydantic,
            "{name}: nothing was generated"
        );
    }
}
