//! The normal lift preserves independently authored Properties presence.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use agent_ix_extraction_frontend::diagnostics::{Code, WireCode};
use agent_ix_extraction_frontend::{lift, LiftOutcome};
use ix_trace_rs::trace;
use serde_json::{json, Value};

const ARTIFACT: &str = "spec/functional/FR-001-basket.md";

fn authored_bundle(root: &Path, items_presence: &str) -> PathBuf {
    let bundle = root.join("bundle");
    common::copy_tree(&common::fixture("lower/collections"), &bundle);
    let artifact = bundle.join(ARTIFACT);
    let original = fs::read_to_string(&artifact).expect("read basket");
    let (head, _) = original
        .split_once("## Properties")
        .expect("Properties section");
    fs::write(
        artifact,
        format!(
            "{head}## Properties\n\n\
             | Field | Type | Multiplicity | Constraints | Presence |\n\
             | --- | --- | --- | --- | --- |\n\
             | id | UUID | 1 | identity | |\n\
             | items | String | 1..* | | {items_presence} |\n\
             | tags | String | 0..* | | required |\n\
             | labels | String | 0..* | | |\n"
        ),
    )
    .expect("write authored basket");
    bundle
}

#[trace("TC-1227", "FR-093-AC-8", "FR-106-AC-1", "FR-106-AC-2", "FR-106-AC-5")]
#[test]
fn tc_1227_authored_presence_and_legacy_loss_share_the_normal_lift() {
    let root = tempfile::tempdir().expect("scratch");
    let bundle = authored_bundle(root.path(), "optional");
    let request = common::request_at(&bundle, root.path());
    let outcome = lift(&request);
    let LiftOutcome::Written {
        document,
        diagnostics,
        ..
    } = outcome
    else {
        panic!("presence fixture did not lift: {outcome:?}");
    };
    let ir: Value = serde_json::from_slice(&document).expect("read IR");
    let basket = ir["types"]
        .as_array()
        .expect("types")
        .iter()
        .find(|entry| entry["displayName"] == "Basket")
        .expect("Basket type");
    let fields = basket["fields"].as_array().expect("fields");
    for (name, presence, lower) in [
        ("items", "optional", 1),
        ("tags", "required", 0),
        ("labels", "optional", 0),
    ] {
        let field = fields
            .iter()
            .find(|field| field["name"] == name)
            .expect(name);
        assert_eq!(field["presence"], presence, "{name}");
        assert_eq!(
            field["multiplicity"],
            json!({"lower": lower, "ordered": false, "unique": false}),
            "{name}"
        );
    }
    let losses: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == WireCode::Registry(Code::DeclaredLoss))
        .collect();
    let [loss] = losses.as_slice() else {
        panic!("expected one legacy presence loss: {losses:?}");
    };
    assert!(loss.message.contains("field labels"), "{loss:?}");
    assert!(
        loss.message.contains("required-collection-presence"),
        "{loss:?}"
    );
    let locus = loss.locus.as_ref().expect("loss locus");
    assert_eq!(locus.path, ARTIFACT);
    let line = fs::read_to_string(bundle.join(ARTIFACT))
        .expect("read basket")
        .lines()
        .position(|line| line.starts_with("| labels |"))
        .expect("labels row");
    assert_eq!(locus.start_line, line + 1);
}

#[trace("TC-1227", "FR-093-AC-8")]
#[test]
fn tc_1227_legacy_parameter_reports_one_loss_at_its_row_in_the_public_lift() {
    const OPERATIONS: &str = "spec/functional/operations.md";
    let root = tempfile::tempdir().expect("scratch");
    let bundle = root.path().join("bundle");
    common::copy_tree(&common::fixture("business"), &bundle);
    let path = bundle.join(OPERATIONS);
    let original = fs::read_to_string(&path).expect("read operations");
    let row = "| extraLines | OrderLine | 0..* | |";
    let modified = original.replace(
        "| quantity | Integer | 1 | |",
        &format!("| quantity | Integer | 1 | |\n{row}"),
    );
    let row_line = modified
        .lines()
        .position(|line| line == row)
        .expect("added parameter")
        + 1;
    fs::write(path, modified).expect("write operations");

    let outcome = lift(&common::request_at(&bundle, root.path()));
    let LiftOutcome::Written {
        document,
        diagnostics,
        ..
    } = outcome
    else {
        panic!("legacy parameter did not lift: {outcome:?}");
    };
    let ir: Value = serde_json::from_slice(&document).expect("read IR");
    let basket = ir["types"]
        .as_array()
        .expect("types")
        .iter()
        .find(|entry| entry["displayName"] == "Basket")
        .expect("Basket type");
    let add_line = basket["operations"]
        .as_array()
        .expect("operations")
        .iter()
        .find(|operation| operation["name"] == "addLine")
        .expect("addLine");
    let parameter = add_line["params"]
        .as_array()
        .expect("params")
        .iter()
        .find(|param| param["name"] == "extraLines")
        .expect("extraLines");
    assert_eq!(parameter["presence"], "optional");
    assert_eq!(
        parameter["multiplicity"],
        json!({"lower": 0, "ordered": false, "unique": false})
    );
    let losses: Vec<_> = diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic.code == WireCode::Registry(Code::DeclaredLoss)
                && diagnostic.message.contains("extraLines")
        })
        .collect();
    let [loss] = losses.as_slice() else {
        panic!("expected one legacy parameter loss: {losses:?}");
    };
    assert!(!loss.blocking);
    assert!(loss.message.contains("required-collection-presence"));
    let locus = loss.locus.as_ref().expect("parameter loss locus");
    assert_eq!(locus.path, OPERATIONS);
    assert_eq!(locus.start_line, row_line);
    assert_eq!(locus.start_column, 3);
    assert_eq!(parameter["origin"]["source"]["startLine"], row_line);
}

#[trace("TC-1227", "FR-093-AC-8")]
#[test]
fn tc_1227_presence_authoring_uses_the_engine_cell_and_mapping_checks() {
    let root = tempfile::tempdir().expect("scratch");
    let malformed = authored_bundle(root.path(), "sometimes");
    let invalid = lift(&common::request_at(&malformed, root.path()));
    assert!(
        matches!(invalid, LiftOutcome::Blocked { .. }),
        "{invalid:?}"
    );
    assert!(
        invalid
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.blocking
                && diagnostic.message.contains("semantic.invalid-model-cell")),
        "{invalid:?}"
    );

    let bundle = authored_bundle(root.path(), "optional");
    let module = root.path().join("module");
    common::copy_tree(&common::business_module(), &module);
    let manifest = module.join("manifest.yaml");
    let with_presence = fs::read_to_string(&manifest).expect("module manifest");
    let without_presence = with_presence.replace(", presence,", ",");
    assert_ne!(with_presence, without_presence);
    fs::write(manifest, without_presence).expect("write opted-out module");
    let mut request = common::request_at(&bundle, root.path());
    request.module_roots = vec![module, common::edge_vocabulary()];
    let undeclared = lift(&request);
    assert!(
        matches!(undeclared, LiftOutcome::Blocked { .. }),
        "{undeclared:?}"
    );
    assert!(
        undeclared
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.blocking
                && diagnostic
                    .message
                    .contains("semantic.feature-not-extractable")),
        "{undeclared:?}"
    );
}
