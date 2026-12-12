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
        "| Text | none |",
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

#[trace("FR-143-AC-15", "TC-1913")]
#[test]
fn tc_1913_lifts_exact_native_forms() {
    let tmp = tempfile::tempdir().expect("scratch");
    let request = request(tmp.path());
    let profiles = [
        ("ScalarText", "unicode-scalars"),
        ("Composed", "nfc"),
        ("Decomposed", "nfd"),
        ("CompatComposed", "nfkc"),
        ("CompatDecomposed", "nfkd"),
        ("Utf8Text", "binary-utf8"),
    ];
    let floats = [
        ("WideFloat", "Float64", "[exact]"),
        ("NarrowFloat", "Float32", "none"),
        ("WideDefault", "Float64", "none"),
        ("NarrowExact", "Float32", "[exact]"),
    ];
    let write_type = |id, row: &str| {
        let artifact = COUNT.replace("Count", id).replace(COUNT_ROW, row);
        fs::write(request.bundle_root.join(format!("spec/{id}.md")), artifact)
            .expect("write value type");
    };
    write_type(
        "Ratio",
        "| Rational | [-9223372036854775808,9223372036854775807;1,9223372036854775807] |",
    );
    write_type("ZeroDenominator", "| Rational | [0,10;0,0] |");
    write_type("ReversedText", "| Text | [1048577,1048576;nfc] |");
    write_type(
        "CounterCeiling",
        "| Text | [9007199254740991,1048576;nfc] |",
    );
    for (id, profile) in profiles {
        write_type(id, &format!("| Text | [0,1048576;{profile}] |"));
    }
    for (id, native, constraint) in floats {
        write_type(id, &format!("| {native} | {constraint} |"));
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

    for (id, numerator_min, numerator_max, denominator_min, denominator_max) in [
        (
            "Ratio",
            "-9223372036854775808",
            "9223372036854775807",
            "1",
            "9223372036854775807",
        ),
        ("ZeroDenominator", "0", "10", "0", "0"),
    ] {
        assert_scalar(
            &document,
            id,
            "rational",
            [
                ("minNumerator", json!({ "value": numerator_min })),
                ("maxNumerator", json!({ "value": numerator_max })),
                ("minDenominator", json!({ "value": denominator_min })),
                ("maxDenominator", json!({ "value": denominator_max })),
            ],
        );
    }
    for (id, min) in [
        ("ReversedText", 1_048_577_u64),
        ("CounterCeiling", 9_007_199_254_740_991),
    ] {
        assert_scalar(
            &document,
            id,
            "string",
            [
                ("minLength", json!({ "value": min })),
                ("maxLength", json!({ "value": 1_048_576 })),
                ("format", json!({ "name": "text-profile:nfc" })),
            ],
        );
    }
    for (id, profile) in profiles {
        assert_scalar(
            &document,
            id,
            "string",
            [
                ("minLength", json!({ "value": 0 })),
                ("maxLength", json!({ "value": 1_048_576 })),
                (
                    "format",
                    json!({ "name": format!("text-profile:{profile}") }),
                ),
            ],
        );
    }
    for (id, native, _) in floats {
        let definition = type_named(&document, id);
        assert_eq!(
            definition["target"],
            format!("ix://filament/native/{native}")
        );
        assert!(definition.get("scalar").is_none());
        assert_eq!(definition["constraints"], json!([]));
    }
}

fn assert_scalar<const N: usize>(
    document: &Value,
    id: &str,
    scalar: &str,
    expected: [(&str, Value); N],
) {
    let definition = type_named(document, id);
    assert_eq!(definition["scalar"], scalar);
    assert!(definition.get("target").is_none());
    let constraints = definition["constraints"]
        .as_array()
        .expect("bound constraints");
    assert_eq!(constraints.len(), N);
    for (keyword, operands) in expected {
        let constraint = constraints
            .iter()
            .find(|constraint| constraint["keyword"] == keyword)
            .unwrap_or_else(|| panic!("missing {keyword} on {id}"));
        assert_eq!(
            constraint["identity"],
            format!("ix://agent-ix/native-bindings/constraint/{id}/{keyword}")
        );
        assert_eq!(constraint["appliesTo"], definition["identity"]);
        assert_eq!(constraint["operands"], operands);
        assert_eq!(
            constraint["origin"]["source"]["path"],
            format!("spec/{id}.md")
        );
        assert_eq!(constraint["origin"]["source"]["startLine"], 13);
    }
}

#[trace("FR-143-AC-15", "TC-1913")]
#[test]
fn tc_1913_refuses_unrepresentable_native_forms_at_the_row() {
    for row in [
        "| Rational | [0,10;01,5] |",
        "| Rational | [0,10;-1,5] |",
        "| Rational | [-9223372036854775809,10;1,5] |",
        "| Rational | [0,9223372036854775808;1,5] |",
        "| Rational | [0,10;1,9223372036854775808] |",
        "| Text | [-1,10;nfc] |",
        "| Text | [1, 10;nfc] |",
        "| Text | [01,10;nfc] |",
        "| Text | [1,10;utf8] |",
        "| Text | [1,1048577;nfc] |",
        "| Text | [9007199254740992,1048576;nfc] |",
        "| Float32 | [nearest-even] |",
        "| Float64 | [toward-zero] |",
        "| Decimal | [-100,100;0,4;exact] |",
    ] {
        let tmp = tempfile::tempdir().expect("scratch");
        let request = request(tmp.path());
        fs::write(
            request.bundle_root.join("spec/Count.md"),
            COUNT.replace(COUNT_ROW, row),
        )
        .expect("write unsupported binding");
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
