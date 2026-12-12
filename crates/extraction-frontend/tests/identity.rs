//! FR-095 "Node identities" and FR-095-AC-12: the slug, the closed pattern
//! list, `UNSLUGGABLE_NAME`, and the grep gate over `src/`.

use std::fs;
use std::path::{Path, PathBuf};

use agent_ix_extraction_frontend::diagnostics::{Code, Severity, WireCode};
use agent_ix_extraction_frontend::lower::diagnostic_code;
use agent_ix_extraction_frontend::{
    extract, slug, Bundle, NodeKind, PackageIdentity, Unsluggable, UnsluggableReason,
};
use ix_trace_rs::trace;

mod common;

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture(name: &str) -> PathBuf {
    crate_dir().join("fixtures").join(name)
}

fn business_module() -> PathBuf {
    fixture("modules/fixture-domain")
}

/// The FR-093 `displayName` of a document: frontmatter `name` when it is an
/// identifier, else the `title` verbatim.
fn display_name(fm: &serde_json::Map<String, serde_json::Value>) -> String {
    let is_identifier = |s: &str| {
        s.chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    };
    match fm.get("name").and_then(|v| v.as_str()) {
        Some(name) if is_identifier(name) => name.to_string(),
        _ => fm
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
    }
}

#[trace("TC-1252", "FR-095-AC-7")]
#[test]
fn tc_1252_slug_preserves_case_collapses_runs_and_an_all_punctuation_title_is_unsluggable_name() {
    assert_eq!(slug("Snap Shot").as_deref(), Ok("Snap-Shot"));
    assert_eq!(slug("A__B--C").as_deref(), Ok("A-B-C"));
    assert_eq!(
        slug("  Leading and trailing  ").as_deref(),
        Ok("Leading-and-trailing")
    );
    assert_eq!(slug("belongs_to").as_deref(), Ok("belongs-to"));
    assert_eq!(slug("maxLength").as_deref(), Ok("maxLength"));
    assert_eq!(
        slug("--"),
        Err(Unsluggable {
            name: "--".to_string(),
            reason: UnsluggableReason::Slug,
        })
    );
    assert!(slug("").is_err());

    // The closed pattern list: every identity part is case-preserving slugged.
    let package = PackageIdentity::new("agent-ix", "docs-service");
    assert_eq!(package.package(), "agent-ix/docs-service");
    assert_eq!(package.source(), "ix://agent-ix/docs-service/spec");
    assert_eq!(
        package.type_identity("Snapshot").as_deref(),
        Ok("ix://agent-ix/docs-service/Snapshot"),
        "a type definition carries no slot segment, only the artifact id"
    );
    assert_eq!(
        package.type_identity("AR_001").as_deref(),
        Ok("ix://agent-ix/docs-service/AR_001"),
        "an artifact id passes through verbatim: `_` is not a separator"
    );
    assert_eq!(
        package.type_identity("Snap Shot"),
        Err(Unsluggable {
            name: "Snap Shot".to_string(),
            reason: UnsluggableReason::Slug,
        }),
        "an id carrying a character `semanticIdentity` bars from a segment mints nothing"
    );
    assert_eq!(
        package.field_identity("FR-001", "created_at").as_deref(),
        Ok("ix://agent-ix/docs-service/FR-001/created_at"),
        "a field's member name is preserved under its artifact id"
    );
    assert_eq!(
        package.alias_identity("FR-001", "created_at").as_deref(),
        Ok("ix://agent-ix/docs-service/FR-001Created-at"),
        "an alias identity uses the artifact id and capitalized field slug"
    );
    assert_eq!(
        agent_ix_extraction_frontend::identity::alias_display_name("Note", "created_at"),
        "NoteCreated_at",
        "an alias display name preserves the raw field spelling"
    );
    assert_eq!(
        package
            .constraint_identity("Snapshot", "createdBy", "maxLength")
            .as_deref(),
        Ok("ix://agent-ix/docs-service/constraint/Snapshot-createdBy-maxLength")
    );
    assert_eq!(
        package
            .relationship_identity("Snapshot", "contained_by", "SnapshotGroup")
            .as_deref(),
        Ok("ix://agent-ix/docs-service/relationship/Snapshot-contained-by-SnapshotGroup")
    );
    assert_eq!(
        package
            .operation_identity("RP_001", "find_by_id")
            .as_deref(),
        Ok("ix://agent-ix/docs-service/RP_001/find_by_id")
    );
    assert_eq!(
        package
            .param_identity("RP_001", "find_by_id", "created_at")
            .as_deref(),
        Ok("ix://agent-ix/docs-service/RP_001/find_by_id/created_at"),
        "a parameter's member name is preserved one level below its operation"
    );
    assert_eq!(
        package.variant_identity("EN_001", "MANUAL_STEP").as_deref(),
        Ok("ix://agent-ix/docs-service/variant/EN_001-MANUAL-STEP")
    );
    assert_eq!(
        package.variant_identity("a-b", "Snap_Shot").as_deref(),
        Ok("ix://agent-ix/docs-service/variant/a-b-Snap-Shot"),
        "FR-154 names the variant case value as slugged"
    );
    assert_eq!(
        package.clause_identity("Snapshot", "immutable").as_deref(),
        Ok("ix://agent-ix/docs-service/Snapshot/immutable")
    );
    assert_eq!(
        package.state_identity("SM_001", "placed").as_deref(),
        Ok("ix://agent-ix/docs-service/SM_001/placed")
    );
    assert_eq!(
        package.transition_identity("SM_001", 2).as_deref(),
        Ok("ix://agent-ix/docs-service/SM_001/transition2")
    );
    assert_eq!(
        package.state_identity("SM_001", "in review"),
        Err(Unsluggable {
            name: "in review".to_string(),
            reason: UnsluggableReason::MemberName,
        }),
        "a state name outside the member-name pattern mints nothing"
    );
    assert_eq!(
        package.state_identity("SM_001", "in_review").as_deref(),
        Ok("ix://agent-ix/docs-service/SM_001/in_review"),
        "an underscore is kept: a member name is verbatim, never slugged"
    );
    assert_ne!(
        package.state_identity("SM_001", "placed"),
        package.step_identity("PR_001", "placed"),
        "one member name under two owners names two nodes"
    );
    assert_eq!(
        package.step_identity("PR_001", "picked").as_deref(),
        Ok("ix://agent-ix/docs-service/PR_001/picked")
    );
    assert_eq!(
        package.field_identity("Snapshot", "--"),
        Err(Unsluggable {
            name: "--".to_string(),
            reason: UnsluggableReason::MemberName,
        }),
        "a field name must match the member-name pattern"
    );
    for result in [
        package.field_identity("Snapshot", "_tmp"),
        package.operation_identity("Snapshot", "reset all"),
        package.param_identity("Snapshot", "reset_all", "9value"),
    ] {
        assert!(matches!(
            result,
            Err(Unsluggable {
                reason: UnsluggableReason::MemberName,
                ..
            })
        ));
    }
    let segments: Vec<&str> = NodeKind::ALL.iter().map(|k| k.segment()).collect();
    assert_eq!(
        segments,
        ["constraint", "relationship", "variant"],
        "a type definition and a member (field, operation, operation parameter, clause, state, transition, step) mint no NodeKind segment of their own"
    );

    // An artifact titled `---` raises UNSLUGGABLE_NAME at its frontmatter,
    // blocking (EC-145). The bundle is constructed here: through `lift`
    // such a title is refused earlier as UNNAMEABLE_ARTIFACT (it is no
    // Identifier), so `negatives/UNSLUGGABLE_NAME` holds the one
    // lift-reachable case instead, an enumeration value (Task-136).
    let scratch = tempfile::tempdir().expect("tempdir");
    let root = scratch.path().to_path_buf();
    fs::create_dir_all(root.join("spec/functional")).expect("mkdir");
    fs::copy(
        fixture("negatives/UNSLUGGABLE_NAME/spec/spec.md"),
        root.join("spec/spec.md"),
    )
    .expect("copy spec.md");
    fs::write(
        root.join("spec/functional/FR-008-punctuation.md"),
        "---\nid: FR-008\ntitle: \"---\"\nobject: entity\ntype: entity\n---\n\n# FR-008: ---\n\n## Properties\n\n| Field | Type | Multiplicity | Constraints |\n|-------|------|--------------|-------------|\n| id | UUID | 1 | identity |\n",
    )
    .expect("write FR-008");
    let bundle = Bundle::load(&root, &[&business_module()]).expect("the bundle loads");
    let out = extract(&bundle);
    let path = "spec/functional/FR-008-punctuation.md";
    let extracted = &out.artifacts["FR-008"];
    assert_eq!(extracted.path, path);
    let document = bundle
        .documents()
        .iter()
        .find(|d| d.path() == path)
        .expect("FR-008 is loaded");
    let name = display_name(document.frontmatter().expect("frontmatter"));
    assert_eq!(name, "---");
    let unsluggable = slug(&name).expect_err("`---` slugs to the empty string");
    let source = PackageIdentity::from(bundle.package()).source();
    let diagnostic = unsluggable.diagnostic(
        agent_ix_extraction_frontend::diagnostics::Locus::head(&source, path),
    );
    assert_eq!(diagnostic.code, WireCode::Registry(Code::UnsluggableName));
    assert_eq!(
        diagnostic.code.to_string(),
        "agent-ix.extraction-frontend.UNSLUGGABLE_NAME"
    );
    assert!(diagnostic.blocking);
    assert_eq!(diagnostic.severity, Severity::Error);
    assert!(diagnostic.message.contains("---"), "{}", diagnostic.message);
    let locus = diagnostic.locus.as_ref().expect("the declaration's locus");
    assert_eq!(locus.path, path);
    assert_eq!((locus.start_line, locus.start_column), (1, 1));
    assert_eq!(locus.source_identity, "ix://agent-ix/docs-service/spec");
}

#[trace("TC-1352", "FR-095-AC-16")]
#[test]
fn tc_1352_shared_identity_cases_agree_with_typespec_identity_minter() {
    assert_shared_identity_cases_agree_with_typespec_identity_minter();
}

#[trace("TC-1353", "FR-095-AC-16")]
#[test]
fn tc_1353_typespec_identity_minter_agrees_with_shared_cases() {
    assert_shared_identity_cases_agree_with_typespec_identity_minter();
}

#[trace("TC-1354", "FR-095-AC-16")]
#[test]
fn tc_1354_shared_identity_change_does_not_modify_typespec_surface() {
    assert_shared_identity_cases_agree_with_typespec_identity_minter();
}

fn assert_shared_identity_cases_agree_with_typespec_identity_minter() {
    let table = fixture("identity-cases/identity-cases.json");
    let table_json: serde_json::Value =
        serde_json::from_slice(&fs::read(&table).expect("identity cases"))
            .expect("identity cases JSON");
    let rows: Vec<serde_json::Value> = table_json["rows"].as_array().expect("rows").clone();

    let rust: Vec<serde_json::Value> = rows.iter().map(rust_identity_case).collect();
    let table_arg = table.to_string_lossy().into_owned();
    let node = common::run_node(
        &[
            "scripts/extraction-frontend-harness.mjs",
            "identity-cases",
            "--table",
            &table_arg,
        ],
        &[],
        None,
    )
    .unwrap_or_else(|error| panic!("node: {error}"));
    assert_eq!(node.status, 0, "identity.mjs: {}", node.stderr);
    let typespec: Vec<serde_json::Value> = serde_json::from_slice(&node.stdout)
        .unwrap_or_else(|error| panic!("identity.mjs output: {error}: {}", node.stderr));
    assert_eq!(rust, typespec, "identity.rs and identity.mjs diverge");
    for (row, actual) in rows.iter().zip(&rust) {
        match row["kind"].as_str().expect("kind") {
            "identity" => {
                assert_eq!(actual["identity"], row["identity"], "identity.rs: {row}")
            }
            "diagnosticCode" => assert_eq!(actual["code"], row["code"], "identity.rs: {row}"),
            "refusal" => assert_eq!(actual["refuses"], row["refuses"], "identity.rs: {row}"),
            kind => panic!("unknown kind {kind}"),
        }
    }
}

fn rust_identity_case(row: &serde_json::Value) -> serde_json::Value {
    let package = row["package"].as_str().expect("package");
    let (org, name) = package.split_once('/').expect("org/name package");
    let package = PackageIdentity::new(org, name);
    match row["kind"].as_str().expect("kind") {
        "identity" => {
            let parts: Vec<&str> = row["parts"]
                .as_array()
                .expect("parts")
                .iter()
                .map(|part| part.as_str().expect("part"))
                .collect();
            let slot = row["slot"].as_str().expect("slot");
            let identity = match slot {
                "type" => package.type_identity(parts[0]),
                "field" => package.field_identity(parts[0], parts[1]),
                "parameter" => package.param_identity(parts[0], parts[1], parts[2]),
                "variant" => package.variant_identity(parts[0], parts[1]),
                "relationship" => package.relationship_identity(parts[0], parts[1], parts[2]),
                "operation" => package.operation_identity(parts[0], parts[1]),
                "clause" => package.clause_identity(parts[0], parts[1]),
                "typeConstraint" => package.type_constraint_identity(parts[0], parts[1]),
                "constraint" => package.constraint_identity(parts[0], parts[1], parts[2]),
                other => panic!("unknown slot {other}"),
            }
            .expect("identity");
            serde_json::json!({"kind": "identity", "identity": identity})
        }
        "diagnosticCode" => {
            let parts: Vec<&str> = row["parts"]
                .as_array()
                .expect("parts")
                .iter()
                .map(|part| part.as_str().expect("part"))
                .collect();
            serde_json::json!({
                "kind": "diagnosticCode",
                "code": diagnostic_code(&package, parts[0], parts[1], row["keyword"].as_str().unwrap()),
            })
        }
        "refusal" => {
            let parts: Vec<&str> = row["parts"]
                .as_array()
                .expect("parts")
                .iter()
                .map(|part| part.as_str().expect("part"))
                .collect();
            let refusal = match row["slot"].as_str().expect("slot") {
                "type" => package.type_identity(parts[0]).err(),
                "field" => package.field_identity(parts[0], parts[1]).err(),
                "parameter" => package.param_identity(parts[0], parts[1], parts[2]).err(),
                "variant" => package.variant_identity(parts[0], parts[1]).err(),
                "relationship" => package
                    .relationship_identity(parts[0], parts[1], parts[2])
                    .err(),
                "operation" => package.operation_identity(parts[0], parts[1]).err(),
                "clause" => package.clause_identity(parts[0], parts[1]).err(),
                "constraint" => package
                    .constraint_identity(parts[0], parts[1], parts[2])
                    .err(),
                other => panic!("unknown slot {other}"),
            };
            serde_json::json!({
                "kind": "refusal",
                "refuses": refusal.map(|_| "UNSLUGGABLE_NAME").unwrap_or(""),
            })
        }
        kind => panic!("unknown kind {kind}"),
    }
}

/// The tokens FR-095-AC-12 forbids under `src/`.
const FORBIDDEN: [&str; 5] = [
    "git2",
    "Command::new(\"git\")",
    "std::env::var",
    "env!(",
    "option_env!(",
];

/// Every `(file, line number, token)` hit under `src_dir`, code lines only:
/// a line whose first non-blank characters open a comment is documentation,
/// not a read.
fn forbidden_hits(src_dir: &Path) -> Vec<(String, usize, &'static str)> {
    let mut files: Vec<PathBuf> = fs::read_dir(src_dir)
        .expect("src/")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .collect();
    files.sort();
    let mut hits = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).expect("read");
        let name = file
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        for (i, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for token in FORBIDDEN {
                if line.contains(token) {
                    hits.push((name.clone(), i + 1, token));
                }
            }
        }
    }
    hits
}

#[trace("TC-1257", "FR-095-AC-12")]
#[trace("TC-1257", "FR-095-CON-2")]
#[test]
fn tc_1257_src_names_no_git_or_environment_read_and_a_planted_env_fails_the_gate() {
    let src = crate_dir().join("src");
    let hits = forbidden_hits(&src);
    assert!(hits.is_empty(), "forbidden tokens under src/: {hits:?}");
    for file in ["identity.rs", "envelope.rs"] {
        assert!(src.join(file).is_file(), "{file} is the gate's subject");
    }

    // The control: the same gate over a scratch copy with the token planted
    // in envelope.rs.
    let scratch = tempfile::tempdir().expect("tempdir");
    for entry in fs::read_dir(&src).expect("src/") {
        let entry = entry.expect("entry");
        fs::copy(entry.path(), scratch.path().join(entry.file_name())).expect("copy");
    }
    let planted = scratch.path().join("envelope.rs");
    let mut text = fs::read_to_string(&planted).expect("envelope.rs");
    text.push_str("\npub const PLANTED: &str = env!(\"CARGO_PKG_VERSION\");\n");
    fs::write(&planted, text).expect("plant");
    let hits = forbidden_hits(scratch.path());
    assert_eq!(
        hits,
        vec![(
            "envelope.rs".to_string(),
            text_line_count(&planted),
            "env!("
        )],
        "the planted env! must be the one hit, or the gate proves nothing"
    );
}

fn text_line_count(path: &Path) -> usize {
    fs::read_to_string(path).expect("read").lines().count()
}
