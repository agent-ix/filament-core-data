//! Compiled against the freshly generated Serde-only package.
mod adapter;

use adapter::*;
use agent_ix_requirement::Requirement;
use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[test]
#[trace("TC-2444", "FR-159-AC-1", "FR-159-AC-2", "FR-159-AC-3")]
fn source_and_checked_handoff_agree() {
    let invalid = Requirement::try_new(0, true).unwrap();
    assert_eq!(invalid.test_count, 0);
    let driver = PathBuf::from(std::env::var_os("FSL").unwrap());
    let ir = read("ir.json").unwrap();
    compile(&driver, 1).unwrap();
    for missing in [None, Some([" "].as_slice())] {
        assert_eq!(
            check(Path::new("./absent/fsl"), &ir, true, missing),
            Err(Failure::EvidenceUnavailable)
        );
    }
    for (value, tests, expected) in [
        (
            Requirement::try_new(1, true).unwrap(),
            ["TC-001"].as_slice(),
            Verdict::Holds,
        ),
        (invalid, &[], Verdict::Violated),
        (Requirement::try_new(0, false).unwrap(), &[], Verdict::Holds),
    ] {
        let result = check(&driver, &ir, value.verified, Some(tests)).unwrap();
        let mut reference = inputs();
        reference["clause"] = observation(&value).unwrap();
        let (code, report) = invoke(
            &driver,
            "run",
            &json!({"format":"native-run/1","request":reference}),
        )
        .unwrap();
        assert_eq!(classify(code, &report).unwrap(), expected);
        assert_eq!(result.verdict, expected);
        assert_eq!(result.identity, CLAUSE);
        assert_eq!(result.source_span["path"], "types/main.tsp");
        assert_eq!(result.source_span["startLine"], 4);
    }

    let package = read("handoff/checked-package.json").unwrap();
    let inventory = read("handoff/inventory.json").unwrap();
    let other = "ix://agent-ix/requirement/Other";
    let find = |id: &str| {
        ir["types"]
            .as_array()
            .unwrap()
            .iter()
            .position(|ty| ty["identity"] == id)
            .unwrap()
    };
    assert_eq!(
        ir["types"][find(other)]["clauses"][0]["clauseId"],
        "HasTest"
    );
    assert_eq!(
        bind(&ir, other, &package, &inventory),
        Err(Failure::InvalidBinding)
    );
    let mut duplicate = package.clone();
    duplicate["claim_names"]
        .as_array_mut()
        .unwrap()
        .push(package["claim_names"][0].clone());
    assert_eq!(
        bind(&ir, OWNER, &duplicate, &inventory),
        Err(Failure::InvalidBinding)
    );
    let mut changed = ir.clone();
    changed["types"][find(OWNER)]["clauses"][0]["language"] = json!("ocl");
    assert_eq!(
        bind(&changed, OWNER, &package, &inventory),
        Err(Failure::Unsupported)
    );
    let mut changed = ir.clone();
    changed["types"][find(OWNER)]["clauses"][0]["identity"] =
        ir["types"][find(other)]["clauses"][0]["identity"].clone();
    assert_eq!(
        bind(&changed, OWNER, &package, &inventory),
        Err(Failure::InvalidBinding)
    );
    let mut stale = ir.clone();
    stale["package"]["version"] = json!("2.0.0");
    assert_eq!(
        bind(&stale, OWNER, &package, &inventory),
        Err(Failure::InvalidBinding)
    );

    // The stale handoff has the same model, name and expression. Only its
    // formal revision differs. The absent driver must never be consulted.
    std::fs::rename("handoff", "original").unwrap();
    compile(&driver, 2).unwrap();
    assert_eq!(
        check(Path::new("./absent/fsl"), &ir, true, Some(&["TC-001"])),
        Err(Failure::InvalidBinding)
    );
}

#[test]
#[trace("TC-2445", "FR-159-AC-4")]
fn non_verdicts_cannot_pass() {
    use Failure::*;
    let report = json!({"format":"filament-outcome/1","operation":"monitor","category":"success",
        "last_stage":"S6a","diagnostics":[],
        "items":[{"request_index":0,"category":"success","cause":null,"clause":"HasTest","result":"tested",
            "axes":{"activation":"active","execution":"completed","truth":"true","settlement":"closed-scope"}}]});
    assert_eq!(classify(0, &report), Ok(Verdict::Holds));
    for (code, category, reason) in [
        (11, "indeterminate", Indeterminate),
        (20, "refusal", Refused),
        (21, "unsupported", Unsupported),
        (22, "incomplete", Incomplete),
        (30, "internal", Evaluation),
    ] {
        let mut r = report.clone();
        r["category"] = json!(category);
        assert_eq!(classify(code, &r), Err(reason));
    }
    for (pointer, value) in [
        ("/items", json!([])),
        ("/diagnostics", json!([{"code":"error"}])),
        ("/last_stage", json!("S4")),
        ("/items/0/clause", json!("Other")),
        ("/items/0/axes/execution", json!("skipped")),
        ("/items/0/axes/truth", json!("false")),
        ("/items/0/result", json!("refuted")),
        ("/items/0/axes/activation", json!("inactive")),
    ] {
        let mut r = report.clone();
        *r.pointer_mut(pointer).unwrap() = value;
        assert_eq!(classify(0, &r), Err(InvalidResponse), "{pointer}");
    }
    assert_eq!(classify(10, &report), Err(InvalidResponse));
    assert_eq!(classify(0, &Value::Null), Err(InvalidResponse));
    assert_eq!(
        invoke(Path::new("./absent/fsl"), "missing", &json!({})),
        Err(Unavailable)
    );
}
