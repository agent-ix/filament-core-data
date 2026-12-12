use agent_ix_semantic_compiler::{read_ir, sysml, ImportedExports};
use agent_ix_semantic_ir::{
    diag::Severity,
    json::{parse, to_document_string, Json},
    patch::apply,
};
use ix_trace_rs::trace;

const DOMAIN: &str =
    include_str!("../../../fixtures/semantic/v1/positive/sysml-config-domain-bundle.json");

const EXPECTED: &str = concat!(
    "package 'config_service' {\n",
    "  doc /* semantic identity: agent-ix/config-service; source ix://agent-ix/config-service/spec; contract 2.0.0; generator ix://agent-ix/filament-core-data/sysml-target */\n",
    "  doc /* semantic identity: ix://agent-ix/config-service/ConfigRevision */\n",
    "  item def 'ConfigRevision' {\n",
    "    doc /* semantic identity: ix://agent-ix/config-service/ConfigRevision/key */\n",
    "    attribute 'key' : ScalarValues::String;\n",
    "    doc /* semantic identity: ix://agent-ix/config-service/ConfigRevision/revision */\n",
    "    attribute 'revision' : ScalarValues::Integer;\n",
    "  }\n",
    "}\n",
);

fn patched(operations: &str) -> Json {
    let domain = parse(DOMAIN).expect("domain fixture");
    let patch = parse(operations).expect("IR patch");
    apply(&domain, patch.as_array().expect("patch array")).expect("apply patch")
}

#[trace("FR-138-AC-2", "FR-138-AC-4", "FR-138-AC-7", "FR-138-AC-8")]
#[test]
fn native_domain_projection_matches_existing_sysml_except_retired_digest() {
    let input = read_ir(DOMAIN.as_bytes(), ImportedExports::Unknown).expect("IR parses");
    assert!(input.diagnostics().is_empty(), "{:?}", input.diagnostics());
    for _ in 0..2 {
        let output = sysml::project(input.document());
        assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
        let file = output.file.expect("successful projection emits a file");
        assert_eq!(file.text, EXPECTED);
        assert_eq!(file.path, "model.sysml");
        assert_eq!(file.media_type, "text/x-sysml");
        assert_eq!(
            file.semantic_identities,
            ["ix://agent-ix/config-service/ConfigRevision"]
        );
    }
    assert_eq!(sysml::ROUND_TRIP, "one-way");
}

#[trace("FR-138-AC-5", "FR-138-AC-6", "FR-138-AC-8")]
#[test]
fn native_sysml_refuses_unsupported_input_without_file_and_anchors_diagnostics() {
    let document = patched(
        r#"[
      {"op":"add","path":"/types/2/abstract","value":true}
    ]"#,
    );
    let input = read_ir(
        to_document_string(&document).as_bytes(),
        ImportedExports::Unknown,
    )
    .expect("IR parses");
    assert!(input.diagnostics().is_empty(), "{:?}", input.diagnostics());
    let output = sysml::project(input.document());
    assert!(output.file.is_none());
    let [diagnostic] = output.diagnostics.as_slice() else {
        panic!("{:?}", output.diagnostics);
    };
    assert_eq!(
        diagnostic.code,
        "agent-ix.sysml-target.UNSUPPORTED_CONSTRUCT"
    );
    assert!(diagnostic.blocking);
    assert_eq!(diagnostic.message, "ix://agent-ix/config-service/ConfigRevision: abstract type semantics have no SysML mapping");
    assert_eq!(diagnostic.pointer, "/types/2");
    assert_eq!(
        diagnostic
            .locus
            .as_ref()
            .and_then(|locus| locus.get("path"))
            .and_then(Json::as_str),
        Some("spec/functional/FR-006-config-version-entity.md")
    );
}

#[trace("FR-138-AC-5", "FR-138-AC-6", "FR-144-AC-21")]
#[test]
fn native_sysml_keeps_numeric_text_and_declared_loss() {
    let document = patched(
        r#"[
      {"op":"replace","path":"/types/0/scalar","value":"float32"},
      {"op":"replace","path":"/types/1/scalar","value":"decimal"},
      {"op":"add","path":"/types/1/decimal","value":{"precision":5,"scale":2}},
      {"op":"replace","path":"/types/2/fields/0/multiplicity/lower","value":0},
      {"op":"remove","path":"/types/2/fields/0/multiplicity/upper"}
    ]"#,
    );
    let input = read_ir(
        to_document_string(&document).as_bytes(),
        ImportedExports::Unknown,
    )
    .expect("IR parses");
    assert!(input.diagnostics().is_empty(), "{:?}", input.diagnostics());
    let output = sysml::project(input.document());
    let file = output.file.expect("warnings preserve output");
    assert_eq!(
        file.text,
        EXPECTED
            .replace("ScalarValues::String;", "ScalarValues::Real [0..*];")
            .replace("ScalarValues::Integer;", "ScalarValues::Real;")
    );
    assert_eq!(output.diagnostics.len(), 2);
    for (finding, (message, line)) in output.diagnostics.iter().zip([
        ("field key maps float32 to ScalarValues::Real and loses float32 width 32", 4),
        ("field revision maps decimal to ScalarValues::Real and loses decimal policy precision 5, scale 2", 5),
    ]) {
        assert_eq!(finding.code, "agent-ix.sysml-target.DECLARED_LOSS");
        assert!(!finding.blocking);
        assert!(matches!(finding.severity, Severity::Warning));
        assert_eq!(finding.message, message);
        assert_eq!(finding.locus.as_ref().and_then(|locus| locus.get("startLine")).and_then(Json::as_i64), Some(line));
    }
}

#[trace("FR-138-AC-5", "FR-138-AC-6")]
#[test]
fn native_sysml_refuses_colliding_mapped_type_names_at_both_loci() {
    let document = patched(
        r#"[
      {"op":"replace","path":"/types/2/identity","value":"ix://agent-ix/config-service/Config-Revision"},
      {"op":"replace","path":"/types/2/fields","value":[]},
      {"op":"copy","from":"/types/2","path":"/types/3"},
      {"op":"replace","path":"/types/3/identity","value":"ix://agent-ix/config-service/Config_Revision"},
      {"op":"replace","path":"/types/3/displayName","value":"OtherRevision"}
    ]"#,
    );
    let output = sysml::project(&document);
    assert!(output.file.is_none());
    assert_eq!(output.diagnostics.len(), 2, "{:?}", output.diagnostics);
    for (diagnostic, expected) in output.diagnostics.iter().zip(["/types/2", "/types/3"]) {
        assert_eq!(
            diagnostic.code,
            "agent-ix.sysml-target.UNSUPPORTED_CONSTRUCT"
        );
        assert_eq!(diagnostic.pointer, expected);
        assert!(diagnostic.locus.is_some());
        assert!(diagnostic
            .message
            .contains("Config_Revision collide in top-level type"));
    }
}
