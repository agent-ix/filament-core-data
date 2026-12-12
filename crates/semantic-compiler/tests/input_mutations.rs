use std::collections::BTreeSet;

use agent_ix_semantic_compiler::{
    frontend::kernel::lower_bundle,
    package_document::{admit_document, DocumentKind, PackageDocumentError},
    read_ir, ImportedExports,
};
use agent_ix_semantic_ir::json::{parse, ReadLimits};
use ix_trace_rs::trace;
use serde_json::Value;

const PACKAGE: &str = include_str!(
    "../../../test/fixtures/compiler/shared/typespec/records-and-scalars/package-manifest.json"
);
const IR: &str =
    include_str!("../../../fixtures/semantic/v1/positive/sysml-config-domain-bundle.json");
const IDENTIFIER: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/Identifier.json");
const SEEDS: usize = 512;

fn registered_codes() -> BTreeSet<String> {
    [
        (include_str!("../data/diagnostics.json"), "entries"),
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
