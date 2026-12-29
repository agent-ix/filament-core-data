//! The links of one field reach the lifted document (FR-093-AC-15).

mod common;

use std::fs;
use std::path::Path;

use agent_ix_extraction_frontend::lower::FIELD_LINKS_EXTENSION;
use agent_ix_extraction_frontend::{lift, LiftOutcome};
use ix_trace_rs::trace;
use serde_json::{json, Value};

const TOKEN: &str = "effect-frames, relationships";
const LABELS: [&str; 2] = ["VO-001", "VO-002"];

/// The `lower/collections` bundle with a `Carries` column on its entity and
/// two value objects to link to, under a module that allows the verb and
/// names the mapping when `linked`.
fn lifted(root: &Path, linked: bool) -> LiftOutcome {
    lifted_with(root, linked, |_| {})
}

/// The same, after `change` has had the bundle's folder of artifacts.
fn lifted_with(root: &Path, linked: bool, change: impl Fn(&Path)) -> LiftOutcome {
    let bundle = root.join("bundle");
    common::copy_tree(&common::fixture("lower/collections"), &bundle);
    let functional = bundle.join("spec/functional");
    let artifact = functional.join("FR-001-basket.md");
    let original = fs::read_to_string(&artifact).expect("read basket");
    let (head, _) = original
        .split_once("## Properties")
        .expect("Properties section");
    let table = "| Field | Type | Multiplicity | Constraints | Carries | Reads |\n\
                 | --- | --- | --- | --- | --- | --- |\n\
                 | id | UUID | 1 | identity | | |\n\
                 | contact | String | 1 | | VO-002, VO-001 | |\n\
                 | phone | String | 1 | maxLength: 20 | VO-001 | VO-002 |\n";
    fs::write(&artifact, format!("{head}## Properties\n\n{table}")).expect("write basket");
    for id in LABELS {
        let label = format!(
            "---\nid: {id}\ntitle: Label{}\nobject: value_object\ntype: value_object\n---\n\n\
             # {id}\n\n## Description\n\nA label.\n\n## Properties\n\n\
             | Field | Type | Multiplicity | Constraints |\n\
             | --- | --- | --- | --- |\n| code | String | 1 | |\n",
            &id[5..]
        );
        fs::write(functional.join(format!("{id}.md")), label).expect("write label");
    }
    change(&functional);

    let mut request = common::request_at(&bundle, root);
    let module = root.join("module");
    common::copy_tree(&common::fixture("modules/fixture-domain"), &module);
    let manifest = module.join("manifest.yaml");
    let mut text = fs::read_to_string(&manifest).expect("read manifest");
    let links = "    references: [entity, aggregate_root, enumeration]\n";
    assert!(text.contains(TOKEN) && text.contains(links));
    text = text.replacen(
        links,
        &format!("{links}    carries: [value_object]\n    reads: [value_object]\n"),
        1,
    );
    if linked {
        text = text.replace(TOKEN, &format!("{TOKEN}, field-links"));
    }
    fs::write(manifest, text).expect("write manifest");
    for path in &mut request.module_roots {
        if path.ends_with("fixture-domain") {
            path.clone_from(&module);
        }
    }
    assert!(request.module_roots.contains(&module));
    lift(&request)
}

fn links_of(entry: &Value) -> Vec<&Value> {
    let extensions = entry["extensions"].as_array().expect("extensions");
    extensions
        .iter()
        .filter(|extension| extension["identity"] == FIELD_LINKS_EXTENSION)
        .collect()
}

#[trace("TC-2685", "FR-093-AC-15")]
#[test]
fn tc_2685_the_links_of_a_field_are_an_extension_of_its_ir_field() {
    let root = tempfile::tempdir().expect("scratch");
    let outcome = lifted(root.path(), true);
    let LiftOutcome::Written { document, .. } = outcome else {
        panic!("the linked entity did not lift: {outcome:?}");
    };
    let ir: Value = serde_json::from_slice(&document).expect("read IR");
    let types = ir["types"].as_array().expect("types");
    let basket = types
        .iter()
        .find(|entry| entry["displayName"] == "Basket")
        .expect("Basket type");
    let field = |name: &str| {
        let fields = basket["fields"].as_array().expect("fields");
        fields
            .iter()
            .find(|field| field["name"] == name)
            .expect("field")
    };
    let package = {
        let identity = basket["identity"].as_str().expect("identity");
        identity
            .rsplit_once('/')
            .expect("identity path")
            .0
            .to_string()
    };
    let expected = |links: &[(&str, &[&str])]| {
        let links: Vec<Value> = links
            .iter()
            .map(|(verb, ids)| {
                let targets: Vec<String> = ids.iter().map(|id| format!("{package}/{id}")).collect();
                json!({ "verb": verb, "targets": targets })
            })
            .collect();
        json!({
            "identity": FIELD_LINKS_EXTENSION,
            "version": "1.0.0",
            "required": false,
            "payload": { "links": links },
        })
    };
    assert_eq!(
        links_of(field("contact")),
        [&expected(&[("carries", &["VO-002", "VO-001"])])]
    );
    assert_eq!(
        links_of(field("phone")),
        [&expected(&[
            ("carries", &["VO-001"]),
            ("reads", &["VO-002"])
        ])]
    );
    assert!(links_of(field("id")).is_empty());
    let constraints = field("phone")["constraints"]
        .as_array()
        .expect("constraints");
    assert_eq!(
        constraints.len(),
        1,
        "the constraint stays beside the links"
    );
}

#[trace("TC-2685", "FR-093-AC-15")]
#[test]
fn tc_2685_a_link_column_blocks_without_the_mapping() {
    let root = tempfile::tempdir().expect("scratch");
    let outcome = lifted(root.path(), false);
    let LiftOutcome::Blocked { diagnostics, .. } = outcome else {
        panic!("the undeclared column lifted: {outcome:?}");
    };
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic
            .message
            .contains("semantic.invalid-model-cell")
            && diagnostic.message.contains("Carries")),
        "{diagnostics:?}"
    );
}

#[trace("TC-2685", "FR-093-AC-15")]
#[test]
fn tc_2685_a_link_to_a_type_that_lowers_to_nothing_refuses_the_entity() {
    let root = tempfile::tempdir().expect("scratch");
    let outcome = lifted_with(root.path(), true, |functional| {
        let label = functional.join("VO-002.md");
        let text = fs::read_to_string(&label).expect("read label");
        let (head, _) = text.split_once("| Field").expect("table");
        // A table with free columns is a legacy form, which only warns.
        let table =
            "| Column | Type | Constraints |\n| --- | --- | --- |\n| code | text | none |\n";
        fs::write(&label, format!("{head}{table}")).expect("write label");
    });
    let LiftOutcome::Blocked { diagnostics, .. } = outcome else {
        panic!("the entity lifted with a link to nothing: {outcome:?}");
    };
    let refusal = diagnostics
        .iter()
        .find(|diagnostic| diagnostic.message.contains("its field `contact` links to"))
        .unwrap_or_else(|| panic!("no refusal names the link: {diagnostics:?}"));
    assert!(refusal.message.contains("/VO-002, which lowers to nothing"));
    let locus = refusal.locus.as_ref().expect("the row");
    assert!(locus.path.ends_with("FR-001-basket.md"), "{locus:?}");
}
