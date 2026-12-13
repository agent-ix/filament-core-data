// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent IX

//! Diagnostic locus precedence (FR-068-AC-33..42): every rung of the published
//! order, and every candidate that must be skipped.

use agent_ix_semantic_ir::{
    diag::locus_for,
    json::{parse, to_canonical_string, Json},
};
use ix_trace_rs::trace;

const TABLE: &str =
    include_str!("../../../fixtures/semantic/v1/reader-contract/locus-precedence.json");

/// Every case of the shared table must select exactly its stated locus.
#[trace(
    "TC-2010",
    "TC-2043",
    "FR-068-AC-33",
    "FR-068-AC-34",
    "FR-068-AC-35",
    "FR-068-AC-36",
    "FR-068-AC-37",
    "FR-068-AC-38",
    "FR-068-AC-39",
    "FR-068-AC-40",
    "FR-068-AC-41",
    "FR-068-AC-42",
    "FR-068-AC-43",
    "FR-068-AC-44",
    "FR-068-AC-47",
    "FR-068-AC-48"
)]
#[test]
fn locus_follows_the_published_precedence_in_every_case() {
    let table = parse(TABLE).expect("locus table");
    let cases = match table.get("cases") {
        Some(Json::Array(cases)) => cases,
        _ => panic!("the table carries a cases array"),
    };
    assert!(cases.len() >= 18, "the table covers every rung");
    for case in cases {
        let id = case.get("id").and_then(Json::as_str).expect("case id");
        let document = case.get("document").expect("case document");
        let pointer = case
            .get("pointer")
            .and_then(Json::as_str)
            .expect("case pointer");
        let expected = match case.get("locus").expect("case locus") {
            Json::Null => None,
            locus => Some(to_canonical_string(locus)),
        };
        let found = locus_for(document, pointer).map(|locus| to_canonical_string(&locus));
        assert_eq!(found, expected, "{id}");
    }
}
