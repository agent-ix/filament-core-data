//! FR-143: authored native bindings through the public lift and IR admission.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use agent_ix_extraction_frontend::{lift, Code, LiftOutcome, LiftRequest, WireCode};
use ix_trace_rs::trace;
use serde_json::{json, Value};

const COUNT: &str = include_str!("fixtures/native-binding/bundle/spec/Count.md");
const COUNT_ROW: &str = "| Int | [0,9] |";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/native-binding")
}

fn request(tmp: &Path) -> LiftRequest {
    let fixture = fixture();
    let bundle_root = tmp.join("bundle");
    common::copy_tree(&fixture.join("bundle"), &bundle_root);
    LiftRequest {
        bundle_root,
        module_roots: vec![fixture.join("module")],
        out: tmp.join("semantic-ir.json"),
        diagnostics: None,
    }
}

fn type_named<'a>(document: &'a Value, name: &str) -> &'a Value {
    let identity = format!("ix://agent-ix/native-bindings/{name}");
    document["types"]
        .as_array()
        .expect("lifted types")
        .iter()
        .find(|definition| definition["identity"] == identity)
        .unwrap_or_else(|| panic!("missing lifted type {name}"))
}

#[trace("FR-143-AC-13", "TC-1911")]
#[test]
fn tc_1911_lifts_native_targets_and_exact_integer_bounds() {
    let tmp = tempfile::tempdir().expect("scratch");
    let request = request(tmp.path());
    for (id, row) in [
        ("Flag", "| Boolean | none |"),
        ("Total", "| Integer | none |"),
        ("Wide", "| Int | [-9007199254740993,9007199254740993] |"),
        ("Domain", "| Int | [-170141183460469231731687303715884105728,170141183460469231731687303715884105727] |"),
        ("Reversed", "| Int | [9,0] |"),
    ] {
        let artifact = COUNT.replace("Count", id).replace(COUNT_ROW, row);
        fs::write(request.bundle_root.join(format!("spec/{id}.md")), artifact)
            .expect("write value type");
    }
    let outcome = lift(&request);
    let LiftOutcome::Written {
        document,
        diagnostics,
        ..
    } = outcome
    else {
        panic!("native bindings must lift: {outcome:?}");
    };
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let document: Value = serde_json::from_slice(&document).expect("written IR");
    assert_eq!(document["contractVersion"], "2.0.0");
    for (id, native) in [("Flag", "Boolean"), ("Total", "Integer")] {
        let definition = type_named(&document, id);
        assert_eq!(
            definition["target"],
            format!("ix://filament/native/{native}")
        );
        assert_eq!(definition["constraints"], json!([]));
        assert!(definition.get("scalar").is_none());
    }
    let count = type_named(&document, "Count");
    assert_eq!(
        count["kind"],
        json!({ "module": "fixture/native-binding", "name": "value_type" })
    );
    assert_eq!(count["scalar"], "integer");
    assert!(count.get("target").is_none());
    for (id, lower, upper) in [
        ("Count", "0", "9"),
        ("Wide", "-9007199254740993", "9007199254740993"),
        (
            "Domain",
            "-170141183460469231731687303715884105728",
            "170141183460469231731687303715884105727",
        ),
        ("Reversed", "9", "0"),
    ] {
        let definition = type_named(&document, id);
        let constraints = definition["constraints"]
            .as_array()
            .expect("bound constraints");
        assert_eq!(constraints.len(), 2);
        for (keyword, value) in [("min", lower), ("max", upper)] {
            let bound = constraints
                .iter()
                .find(|bound| bound["keyword"] == keyword)
                .expect("bound");
            assert_eq!(
                bound["identity"],
                format!("ix://agent-ix/native-bindings/constraint/{id}/{keyword}")
            );
            assert_eq!(bound["appliesTo"], definition["identity"]);
            assert_eq!(bound["operands"], json!({ "value": value }));
            assert_eq!(bound["origin"]["source"]["path"], format!("spec/{id}.md"));
            assert_eq!(bound["origin"]["source"]["startLine"], 13);
        }
    }
}

#[trace("FR-143-AC-13", "TC-1911")]
#[test]
fn tc_1911_refuses_bindings_it_cannot_preserve() {
    for row in [
        "",
        "| Int | [0,9] |\n| Int | [0,8] |",
        "| Int | [0,9] |\n\n| Native Type | Constraint |\n| --- | --- |\n| Int | [0,8] |",
        "| Int | [0,9] |\n\n## Binding\n\n| Native Type | Constraint |\n| --- | --- |\n| Int | [0,8] |",
        "| Int | [0,9] |\n\n## 2. bInDiNg\n\n| Native Type | Constraint |\n| --- | --- |\n| Int | [0,8] |",
        "| Int | [0,09] |",
        "| Int | [0,+9] |",
        "| Int | [-0,9] |",
        "| Int | [0, 9] |",
        "| Integer | [0,9] |",
        "| Text | [1,64;nfc] |",
    ] {
        let tmp = tempfile::tempdir().expect("scratch");
        let request = request(tmp.path());
        fs::write(
            request.bundle_root.join("spec/Count.md"),
            COUNT.replace(COUNT_ROW, row),
        )
        .expect("write binding variant");
        let outcome = lift(&request);
        let LiftOutcome::Blocked { diagnostics } = outcome else {
            panic!("binding {row:?} must block: {outcome:?}");
        };
        assert_eq!(diagnostics.len(), 1, "{row:?}: {diagnostics:?}");
        assert_eq!(
            diagnostics[0].code,
            WireCode::Registry(Code::ArtifactNotLowered)
        );
        assert!(!request.out.exists(), "{row:?}");
    }
}

#[trace("FR-143-AC-13", "TC-1911")]
#[test]
fn tc_1911_refuses_out_of_range_integer_bounds_at_the_row() {
    for row in [
        "| Int | [-170141183460469231731687303715884105729,0] |",
        "| Int | [0,170141183460469231731687303715884105728] |",
    ] {
        let tmp = tempfile::tempdir().expect("scratch");
        let request = request(tmp.path());
        fs::write(
            request.bundle_root.join("spec/Count.md"),
            COUNT.replace(COUNT_ROW, row),
        )
        .expect("write out-of-range binding");
        let outcome = lift(&request);
        let LiftOutcome::Blocked { diagnostics } = outcome else {
            panic!("binding {row:?} must block: {outcome:?}");
        };
        let [diagnostic] = diagnostics.as_slice() else {
            panic!("expected one diagnostic for {row:?}: {diagnostics:?}");
        };
        assert_eq!(
            diagnostic.code,
            WireCode::Registry(Code::ArtifactNotLowered)
        );
        let locus = diagnostic.locus.as_ref().expect("binding row locus");
        assert_eq!(locus.path, "spec/Count.md");
        assert_eq!(locus.start_line, 13);
        assert!(!request.out.exists(), "{row:?}");
    }
}
