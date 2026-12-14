//! A fixed table of inputs, each reaching one mapping row or register code,
//! reconciled against the published mapping table and diagnostics register.
//!
//! The table has no randomness. Each input asserts the outcome it reaches: the
//! emitted shape markers, or the exact diagnostic code and pointer with no
//! file written.

mod mapping_outcomes {
    pub mod table;
}

use agent_ix_semantic_compiler::rust_serde::rows;
use ix_trace_rs::trace;
use mapping_outcomes::table::{self, cases, judge, reconcile, run, Case, Finding, Observed};
use serde_json::Value;

fn observe() -> (Vec<Case>, Vec<Observed>, Value, Value) {
    let cases = cases();
    let observed = cases.iter().map(|case| run(&(case.build)())).collect();
    (
        cases,
        observed,
        serde_json::from_str(table::MAPPING).unwrap(),
        serde_json::from_str(table::REGISTER).unwrap(),
    )
}

fn report(findings: &[Finding]) -> String {
    findings
        .iter()
        .map(|(detector, detail)| format!("{detector}: {detail}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[trace(
    "FR-054-AC-1",
    "FR-054-AC-2",
    "FR-054-AC-3",
    "FR-054-AC-9",
    "FR-054-AC-10"
)]
#[trace("FR-058-AC-3", "FR-058-AC-6", "FR-058-AC-8", "FR-058-AC-12")]
#[trace("FR-056-AC-8", "FR-062-AC-16")]
#[test]
fn every_input_reaches_the_outcome_the_table_states() {
    let (cases, observed, _mapping, register) = observe();
    let findings: Vec<_> = cases
        .iter()
        .zip(&observed)
        .flat_map(|(case, seen)| judge(case, seen, &register))
        .collect();
    assert!(findings.is_empty(), "{}", report(&findings));
}

#[trace("FR-054-AC-11", "FR-054-AC-12", "FR-058-AC-1", "FR-062-AC-16")]
#[test]
fn every_mapping_row_and_register_code_has_an_input_that_reaches_it() {
    let (cases, observed, mapping, register) = observe();
    let findings = reconcile(&cases, &observed, &mapping, &register);
    assert!(findings.is_empty(), "{}", report(&findings));
}

/// No IR scalar is named `number`, so the table reaches that row by the row
/// API the generator itself calls.
#[trace("FR-054-AC-2", "FR-062-AC-16")]
#[test]
fn the_number_row_is_reached_through_the_row_api() {
    for row in table::API_ROWS {
        let scalar = row.strip_prefix("scalar:").unwrap();
        assert_eq!(rows::scalar_base(scalar).as_deref(), Some("f64"), "{row}");
    }
}
