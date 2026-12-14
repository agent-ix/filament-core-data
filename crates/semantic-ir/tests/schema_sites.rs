// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent IX

//! Schema-violation sites (FR-068-AC-46): the Rust IR reader reports the sites
//! the contracts-v1 rule gives for every row of the shared table.

use agent_ix_semantic_ir::{
    decide,
    json::{parse, Json},
    patch::apply,
};
use ix_trace_rs::trace;

const TABLE: &str = include_str!("../../../fixtures/semantic/v1/reader-contract/schema-sites.json");
const RULES: &str = include_str!("../../../fixtures/semantic/v1/reader-contract/rule-sites.json");
const CORE: &str = include_str!("../../../conformance/bases/core-2-0.json");
const PACKAGE: &str = include_str!("../../../conformance/bases/package-2-0.json");
const MINIMAL: &str = include_str!("../../../conformance/bases/minimal-2-0.json");
const RATIONAL: &str =
    include_str!("../../../fixtures/semantic/v1/reader-contract/rational-value-type.json");

const SCHEMA_VIOLATION: &str = "agent-ix.semantic-ir.SCHEMA_VIOLATION";

/// The bundle a row patches.
fn base(id: &str) -> Json {
    match id {
        "core-2-0" => parse(CORE).expect("core base"),
        "package-2-0" => parse(PACKAGE).expect("package base"),
        "minimal-2-0" => parse(MINIMAL).expect("minimal base"),
        "rational-value-type" => Json::Object(vec![(
            "ir".to_owned(),
            parse(RATIONAL).expect("rational fixture"),
        )]),
        other => panic!("unknown base {other}"),
    }
}

/// The rows of a shared table the reader answers differently from the table.
fn differing_rows(table: &str) -> (usize, Vec<String>) {
    let table = parse(table).expect("site table");
    let rows = table
        .get("rows")
        .and_then(Json::as_array)
        .expect("rows array");
    let mut wrong = Vec::new();
    for row in rows {
        let id = row.get("id").and_then(Json::as_str).expect("row id");
        let ops = row.get("ops").and_then(Json::as_array).expect("row ops");
        let bundle = apply(
            &base(row.get("base").and_then(Json::as_str).expect("base")),
            ops,
        )
        .unwrap_or_else(|error| panic!("{id}: {error:?}"));
        let expected: Vec<&str> = row
            .get("sites")
            .and_then(Json::as_array)
            .expect("row sites")
            .iter()
            .map(|site| site.as_str().expect("site"))
            .collect();
        let verdict = decide(&bundle);
        let found: Vec<&str> = verdict
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.code == SCHEMA_VIOLATION)
            .map(|diagnostic| diagnostic.pointer.as_str())
            .collect();
        let others = verdict
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code != SCHEMA_VIOLATION);
        if found != expected || others {
            wrong.push(format!("{id}: want {expected:?}, got {found:?}"));
        }
    }
    (rows.len(), wrong)
}

/// Every row of the shared table gives exactly the sites its derivation states.
#[trace(
    "TC-2110",
    "FR-068-AC-46",
    "FR-068-AC-49",
    "FR-068-AC-50",
    "FR-068-AC-51",
    "FR-022-AC-8",
    "FR-022-AC-9",
    "FR-144-AC-5",
    "FR-144-AC-28"
)]
#[test]
fn rust_ir_reader_reports_the_sites_of_every_table_row() {
    let (rows, wrong) = differing_rows(TABLE);
    assert!(rows >= 40, "the table covers every applicator shape");
    assert!(
        wrong.is_empty(),
        "{} rows differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Every row of the rule table, a schema-valid bundle decided by a rule outside
/// the schema, gives exactly the sites its derivation states.
#[trace(
    "TC-2140",
    "TC-2142",
    "TC-2146",
    "TC-2147",
    "FR-144-AC-27",
    "FR-068-AC-52",
    "FR-068-AC-53",
    "FR-068-AC-54",
    "FR-142-AC-21",
    "FR-142-AC-22",
    "FR-142-AC-23"
)]
#[test]
fn rust_ir_reader_reports_the_sites_of_every_rule_row() {
    let (rows, wrong) = differing_rows(RULES);
    assert!(rows >= 19, "the table covers every rule");
    assert!(
        wrong.is_empty(),
        "{} rows differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
