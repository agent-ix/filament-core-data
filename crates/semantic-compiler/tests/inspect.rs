use agent_ix_semantic_compiler::{inspect::inspect_ir, read_ir, ImportedExports};
use agent_ix_semantic_ir::{
    decide,
    json::{parse, to_canonical_string, to_document_string, Json, JsonErrorKind},
    patch::apply,
    ResultState,
};
use ix_trace_rs::trace;
use std::{collections::HashSet, fs, path::Path, process::Command};

const CORE: &str = include_str!("../../../conformance/bases/core-2-0.json");
const UNRESOLVED_RELATIONSHIP: &str = "agent-ix.semantic-ir.UNRESOLVED_RELATIONSHIP_TARGET";
const UNRESOLVED_FIELD: &str = "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF";

#[trace("FR-050-AC-19")]
#[test]
fn native_reference_targets_require_an_explicit_matching_export() {
    let foreign = patched(
        r#"[{"op":"replace","path":"/ir/types/7/target","value":"ix://other-org/dependency/Node"}]"#,
    );
    let original = document(&foreign);
    let strict = decide(&foreign);
    assert_eq!(strict.result_state, ResultState::Invalid);
    assert_eq!(strict.diagnostics[0].pointer, "/ir/types/7/target");
    let empty = HashSet::new();
    let unrelated = HashSet::from(["ix://other-org/dependency/Text".to_owned()]);
    for exports in [
        ImportedExports::Unknown,
        ImportedExports::Selected(&empty),
        ImportedExports::Selected(&unrelated),
    ] {
        let refused = read_ir(original.as_bytes(), exports).expect("valid JSON");
        let [finding] = refused.diagnostics() else {
            panic!("{:?}", refused.diagnostics());
        };
        assert_eq!(finding.code, UNRESOLVED_FIELD);
        assert_eq!(finding.pointer, "/ir/types/7/target");
        assert!(refused.suppressions().is_empty());
    }
    let selected = HashSet::from(["ix://other-org/dependency/Node".to_owned()]);
    let admitted =
        read_ir(original.as_bytes(), ImportedExports::Selected(&selected)).expect("valid JSON");
    assert!(
        admitted.diagnostics().is_empty(),
        "{:?}",
        admitted.diagnostics()
    );
    assert!(admitted.suppressions().is_empty());
}

fn fixture() -> Json {
    parse(CORE).expect("core fixture parses")
}

fn patched(operations: &str) -> Json {
    let patch = parse(operations).expect("patch parses");
    apply(&fixture(), patch.as_array().expect("patch array")).expect("patch applies to fixture")
}

fn document(bundle: &Json) -> String {
    to_document_string(bundle.get("ir").expect("IR document"))
}

fn cli(path: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"));
    command.args(["inspect", "--ir"]).arg(path);
    command
}

#[trace("FR-052-AC-21")]
#[test]
fn retired_prototype_command_preserves_the_archived_spike() {
    let archived =
        include_str!("../../../spikes/typespec-feasibility/generated/custom/semantic-ir.json");
    let prototype = parse(archived).unwrap();
    assert_eq!(
        prototype.get("schemaVersion").and_then(Json::as_str),
        Some("1.0.0")
    );
    assert!(prototype
        .get("types")
        .and_then(Json::as_array)
        .is_some_and(|types| !types.is_empty()));
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("prototype.json");
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["emit-ir", "--out"])
        .arg(&output)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&result.stderr).contains("unknown command: emit-ir"));
    assert!(!output.exists());
}

#[trace("FR-052-AC-19")]
#[test]
fn native_inspect_uses_the_named_package_for_reference_admission() {
    let dir = tempfile::tempdir().unwrap();
    let package = dir.path().join("package");
    fs::create_dir(&package).unwrap();
    let manifest = include_str!(
        "../../../test/fixtures/compiler/cases/minimal/root/minimal/package-manifest.json"
    );
    let input = dir.path().join("foreign.json");
    let foreign = patched(
        r#"[{"op":"replace","path":"/ir/types/8/relationships/0/targetEnd/type","value":"ix://other-org/dependency/Node"}]"#,
    );
    fs::write(&input, document(&foreign)).unwrap();

    let missing = cli(&input).arg("--package").arg(&package).output().unwrap();
    assert_eq!(missing.status.code(), Some(1));
    assert!(String::from_utf8(missing.stderr)
        .unwrap()
        .contains("package-manifest.json"));

    fs::write(package.join("package-manifest.json"), manifest).unwrap();
    let admitted = cli(&input).output().unwrap();
    assert_eq!(admitted.status.code(), Some(0));
    assert!(String::from_utf8(admitted.stdout)
        .unwrap()
        .contains("suppressed"));
    let resolved = cli(&input).arg("--package").arg(&package).output().unwrap();
    assert_eq!(resolved.status.code(), Some(1));
    let summary = String::from_utf8(resolved.stdout).unwrap();
    assert!(summary.contains(UNRESOLVED_RELATIONSHIP));
    assert!(!summary.contains("suppressed"));
    assert!(resolved.stderr.is_empty());
}

#[trace("FR-050-AC-1", "FR-052-AC-7", "FR-052-AC-8")]
#[test]
fn native_inspect_is_deterministic_and_lists_types() {
    let original = document(&fixture());
    let admitted = read_ir(original.as_bytes(), ImportedExports::Unknown).expect("IR parses");
    assert!(
        admitted.diagnostics().is_empty(),
        "{:?}",
        admitted.diagnostics()
    );
    assert!(admitted.normalized().is_some());
    let inspect = inspect_ir(&admitted);
    let text = inspect.text();
    let json = inspect.json();
    let parsed = parse(&json).expect("inspection JSON");
    assert_eq!(json.trim_end(), to_canonical_string(&parsed));
    let types = parsed.get("types").and_then(Json::as_array).expect("types");
    assert_eq!(types.len(), 10);
    assert!(types
        .windows(2)
        .all(|pair| pair[0].get("identity").and_then(Json::as_str)
            < pair[1].get("identity").and_then(Json::as_str)));
    assert!(text.contains("ix://agent-ix/conformance/Node  record  8 0 1 0 0"));
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("semantic-ir.json");
    fs::write(&path, original).expect("write input");
    for (flags, expected) in [(&[][..], text), (&["--json"][..], json)] {
        let first = cli(&path).args(flags).output().expect("inspect");
        let second = cli(&path).args(flags).output().expect("inspect");
        assert_eq!(first.status.code(), Some(0), "{first:?}");
        assert_eq!(first.stdout, expected.as_bytes());
        assert_eq!(first.stdout, second.stdout);
        assert!(first.stderr.is_empty());
    }
}

#[trace("FR-050-AC-17", "FR-052-AC-17")]
#[test]
fn native_admission_refuses_schema_before_normalizing() {
    let bundle = patched(
        r#"[
      {"op":"replace","path":"/ir/types/8/fields/1/nullable","value":"true"}
    ]"#,
    );
    let invalid_bytes = document(&bundle);
    let invalid = read_ir(invalid_bytes.as_bytes(), ImportedExports::Unknown).expect("valid JSON");
    assert!(invalid.normalized().is_none());
    let [diagnostic] = invalid.diagnostics() else {
        panic!("{:?}", invalid.diagnostics());
    };
    assert_eq!(diagnostic.pointer, "/ir/types/8/fields/1/nullable");
    assert_eq!(diagnostic.code, "agent-ix.semantic-ir.SCHEMA_VIOLATION");
    assert!(diagnostic.blocking);
    assert_eq!(
        diagnostic
            .locus
            .as_ref()
            .and_then(|locus| locus.get("path"))
            .and_then(Json::as_str),
        Some("model/node.tsp")
    );
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("invalid.json");
    fs::write(&path, invalid_bytes).expect("write input");
    let output = cli(&path).arg("--json").output().expect("inspect");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let summary =
        parse(std::str::from_utf8(&output.stdout).expect("UTF-8 summary")).expect("summary JSON");
    let finding = summary
        .get("diagnostics")
        .and_then(|entries| entries.at(0))
        .expect("finding");
    assert_eq!(
        finding.get("pointer").and_then(Json::as_str),
        Some(diagnostic.pointer.as_str())
    );
    assert_eq!(
        finding.get("locus").map(to_canonical_string),
        diagnostic.locus.as_ref().map(to_canonical_string),
    );
}

#[trace("FR-050-AC-18", "FR-052-AC-9", "FR-052-AC-17")]
#[test]
fn native_admission_distinguishes_unknown_empty_and_selected_exports() {
    let foreign = patched(
        r#"[
      {"op":"replace","path":"/ir/types/8/relationships/0/targetEnd/type","value":"ix://other-org/dependency/Node"},
      {"op":"replace","path":"/ir/types/8/fields/0/typeRef","value":"ix://other-org/dependency/Text"}
    ]"#,
    );
    assert_eq!(
        decide(&foreign).result_state,
        ResultState::Invalid,
        "strict bundle still demands a resolved graph"
    );
    let original = document(&foreign);
    let unknown = read_ir(original.as_bytes(), ImportedExports::Unknown).expect("IR parses");
    assert!(
        unknown.diagnostics().is_empty(),
        "{:?}",
        unknown.diagnostics()
    );
    let suppressed: Vec<_> = unknown
        .suppressions()
        .iter()
        .map(|entry| (entry.rule, entry.identity.as_str()))
        .collect();
    assert_eq!(
        suppressed,
        [
            (UNRESOLVED_FIELD, "ix://agent-ix/conformance/Node/id"),
            (
                UNRESOLVED_RELATIONSHIP,
                "ix://agent-ix/conformance/relationship/node-references-node"
            ),
        ]
    );
    let inspection = inspect_ir(&unknown);
    for rendered in [inspection.text(), inspection.json()] {
        assert!(rendered.contains(UNRESOLVED_FIELD));
        assert!(rendered.contains(UNRESOLVED_RELATIONSHIP));
        assert!(rendered.contains("ix://agent-ix/conformance/Node/id"));
    }

    let empty = read_ir(
        original.as_bytes(),
        ImportedExports::Selected(&HashSet::new()),
    )
    .expect("IR parses");
    assert!(empty.suppressions().is_empty());
    assert_eq!(
        empty
            .diagnostics()
            .iter()
            .map(|entry| entry.code)
            .collect::<Vec<_>>(),
        [UNRESOLVED_FIELD, UNRESOLVED_RELATIONSHIP]
    );
    let selected = HashSet::from([
        "ix://other-org/dependency/Node".to_owned(),
        "ix://other-org/dependency/Text".to_owned(),
    ]);
    let resolved =
        read_ir(original.as_bytes(), ImportedExports::Selected(&selected)).expect("IR parses");
    assert!(
        resolved.diagnostics().is_empty(),
        "{:?}",
        resolved.diagnostics()
    );
    assert!(resolved.suppressions().is_empty());

    let local_and_native = patched(
        r#"[
      {"op":"replace","path":"/ir/types/8/relationships/0/targetEnd/type","value":"ix://agent-ix/conformance/Missing"},
      {"op":"replace","path":"/ir/types/8/fields/0/typeRef","value":"ix://filament/native/Strng"}
    ]"#,
    );
    let refused = read_ir(
        document(&local_and_native).as_bytes(),
        ImportedExports::Unknown,
    )
    .expect("IR parses");
    assert!(refused.suppressions().is_empty());
    assert_eq!(
        refused
            .diagnostics()
            .iter()
            .map(|entry| entry.code)
            .collect::<Vec<_>>(),
        [UNRESOLVED_FIELD, UNRESOLVED_RELATIONSHIP]
    );
}

#[trace("FR-050-AC-17", "FR-052-AC-11", "FR-052-AC-17")]
#[test]
fn native_inspect_refuses_malformed_json_and_invalid_cli_usage() {
    for (bytes, offset) in [(b"{\"ir\": ?".as_slice(), 7), (b"[\xff]".as_slice(), 1)] {
        let error = read_ir(bytes, ImportedExports::Unknown).expect_err("malformed bytes");
        assert_eq!(
            (error.kind, error.offset),
            (JsonErrorKind::Malformed, offset)
        );
    }
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("malformed.json");
    fs::write(&path, b"{\"ir\": ?").expect("write malformed input");
    let output = cli(&path).output().expect("inspect");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 diagnostic");
    assert!(
        stderr.contains("malformed.json") && stderr.contains("byte 7"),
        "{stderr}"
    );
    let output = cli(&directory.path().join("not-there.json"))
        .output()
        .expect("inspect");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not-there.json"));

    for flags in [
        &["unknown"][..],
        &["inspect", "--unknown"][..],
        &["inspect", "--json"][..],
        &["inspect", "--ir"][..],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .args(flags)
            .output()
            .expect("inspect");
        assert_eq!(output.status.code(), Some(2), "{flags:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("Usage:"));
    }
}

#[trace("FR-050-AC-17")]
#[test]
fn native_admission_refuses_all_historical_schema_bypass_cases() {
    let cases = [
        include_str!("../../../conformance/cases/field-default/DEF-002.json"),
        include_str!("../../../conformance/cases/field-presence/PRES-011.json"),
        include_str!("../../../conformance/cases/field-presence/PRES-012.json"),
        include_str!("../../../conformance/cases/field-presence/PRES-013.json"),
        include_str!("../../../conformance/cases/field-presence/PRES-014.json"),
        include_str!("../../../conformance/cases/field-presence/PRES-015.json"),
    ];
    for entry in cases {
        let case = parse(entry).expect("corpus case");
        let name = case.get("id").and_then(Json::as_str).expect("case id");
        let operations = case
            .get("ops")
            .and_then(Json::as_array)
            .expect("corpus patch");
        let bundle = apply(&fixture(), operations).expect("corpus patch applies");
        let read =
            read_ir(document(&bundle).as_bytes(), ImportedExports::Unknown).expect("IR parses");
        assert!(read.normalized().is_none(), "{name}");
        let [diagnostic] = read.diagnostics() else {
            panic!("{name}: {:?}", read.diagnostics());
        };
        assert!(
            diagnostic.blocking && diagnostic.locus.is_some(),
            "{name}: {diagnostic:?}"
        );
        assert_eq!(
            diagnostic.code, "agent-ix.semantic-ir.SCHEMA_VIOLATION",
            "{name}"
        );
    }
}

#[trace("NFR-020-AC-1", "NFR-020-AC-9")]
#[test]
fn native_admission_enforces_input_depth_node_and_collection_limits() {
    use agent_ix_semantic_compiler::{read_ir_with_limits, IrLimits};

    let original = document(&fixture());
    let limits = IrLimits {
        max_input_bytes: original.len(),
        ..IrLimits::default()
    };
    let read = read_ir_with_limits(original.as_bytes(), ImportedExports::Unknown, limits)
        .expect("exact byte limit admits");
    assert!(read.diagnostics().is_empty());
    let one_more = format!("{original}\n");
    let error = read_ir_with_limits(one_more.as_bytes(), ImportedExports::Unknown, limits)
        .expect_err("exceeds byte limit");
    assert_eq!(
        error.kind,
        JsonErrorKind::InputBytes {
            limit: original.len()
        }
    );
    assert!(error.message.contains("maxInputBytes"));

    let depth = IrLimits {
        max_depth: 3,
        ..limits
    };
    let error = read_ir_with_limits(original.as_bytes(), ImportedExports::Unknown, depth)
        .expect_err("exceeds depth");
    assert_eq!(error.kind, JsonErrorKind::Depth { limit: 3 });
    assert!(error.message.contains("maxDepth 3"));

    let nodes = IrLimits {
        max_nodes: 9,
        ..limits
    };
    let read = read_ir_with_limits(original.as_bytes(), ImportedExports::Unknown, nodes)
        .expect("IR parses");
    assert_eq!(
        read.diagnostics()[0].code,
        "agent-ix.compiler.LIMIT_MAX_NODES"
    );
    assert!(read.diagnostics()[0].message.contains("maxNodes 9"));
    assert!(read.normalized().is_none());

    let items = IrLimits {
        max_collection_items: 7,
        ..limits
    };
    let read = read_ir_with_limits(original.as_bytes(), ImportedExports::Unknown, items)
        .expect("IR parses");
    let diagnostic = &read.diagnostics()[0];
    assert_eq!(
        diagnostic.code,
        "agent-ix.compiler.LIMIT_MAX_COLLECTION_ITEMS"
    );
    assert_eq!(diagnostic.pointer, "/ir/types/8/fields");
    assert!(diagnostic.message.contains("maxCollectionItems 7"));
    assert!(read.normalized().is_none());
}
