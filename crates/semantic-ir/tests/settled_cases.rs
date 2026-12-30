// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent IX

//! The corpus cases that settle where the Rust IR reader and the independent
//! oracle agree on map `unique`, a decimal policy whose walk reaches no
//! decimal, a unit or map keys naming a broken alias, an option `inner`, map
//! keys, element and payload types, and default values: each case's authored
//! diagnostics are exactly what the reader raises.

use agent_ix_semantic_ir::json::{parse, Json};
use agent_ix_semantic_ir::{decide, patch::apply};
use ix_trace_rs::trace;

const BASE: &str = include_str!("../../../conformance/bases/core-2-0.json");

const CASES: [&str; 47] = [
    include_str!("../../../conformance/cases/constraint/CONS-062.json"),
    include_str!("../../../conformance/cases/constraint/CONS-063.json"),
    include_str!("../../../conformance/cases/constraint/CONS-064.json"),
    include_str!("../../../conformance/cases/scalar/SCAL-017.json"),
    include_str!("../../../conformance/cases/scalar/SCAL-018.json"),
    include_str!("../../../conformance/cases/scalar/SCAL-019.json"),
    include_str!("../../../conformance/cases/scalar/SCAL-020.json"),
    include_str!("../../../conformance/cases/scalar/SCAL-021.json"),
    include_str!("../../../conformance/cases/operation/OP-020.json"),
    include_str!("../../../conformance/cases/operation/OP-021.json"),
    include_str!("../../../conformance/cases/alias/ALIAS-020.json"),
    include_str!("../../../conformance/cases/alias/ALIAS-021.json"),
    include_str!("../../../conformance/cases/alias/ALIAS-022.json"),
    include_str!("../../../conformance/cases/sequence-map/SEQMAP-016.json"),
    include_str!("../../../conformance/cases/sequence-map/SEQMAP-017.json"),
    include_str!("../../../conformance/cases/sequence-map/SEQMAP-018.json"),
    include_str!("../../../conformance/cases/sequence-map/SEQMAP-019.json"),
    include_str!("../../../conformance/cases/sequence-map/SEQMAP-020.json"),
    include_str!("../../../conformance/cases/sequence-map/SEQMAP-021.json"),
    include_str!("../../../conformance/cases/sequence-map/SEQMAP-022.json"),
    include_str!("../../../conformance/cases/sequence-map/SEQMAP-023.json"),
    include_str!("../../../conformance/cases/sequence-map/SEQMAP-024.json"),
    include_str!("../../../conformance/cases/union/UNION-014.json"),
    include_str!("../../../conformance/cases/union/UNION-015.json"),
    include_str!("../../../conformance/cases/field-default/DEF-011.json"),
    include_str!("../../../conformance/cases/field-default/DEF-012.json"),
    include_str!("../../../conformance/cases/field-default/DEF-013.json"),
    include_str!("../../../conformance/cases/field-default/DEF-014.json"),
    include_str!("../../../conformance/cases/field-default/DEF-015.json"),
    include_str!("../../../conformance/cases/alias/ALIAS-023.json"),
    include_str!("../../../conformance/cases/scalar/SCAL-022.json"),
    include_str!("../../../conformance/cases/scalar/SCAL-023.json"),
    include_str!("../../../conformance/cases/scalar/SCAL-024.json"),
    include_str!("../../../conformance/cases/union/UNION-016.json"),
    include_str!("../../../conformance/cases/union/UNION-017.json"),
    include_str!("../../../conformance/cases/union/UNION-018.json"),
    include_str!("../../../conformance/cases/field-default/DEF-016.json"),
    include_str!("../../../conformance/cases/field-default/DEF-017.json"),
    include_str!("../../../conformance/cases/field-default/DEF-018.json"),
    include_str!("../../../conformance/cases/field-default/DEF-019.json"),
    include_str!("../../../conformance/cases/field-default/DEF-020.json"),
    include_str!("../../../conformance/cases/field-default/DEF-021.json"),
    include_str!("../../../conformance/cases/field-default/DEF-022.json"),
    include_str!("../../../conformance/cases/field-default/DEF-023.json"),
    include_str!("../../../conformance/cases/unit/UNIT-006.json"),
    include_str!("../../../conformance/cases/constraint/CONS-065.json"),
    include_str!("../../../conformance/cases/constraint/CONS-066.json"),
];

fn texts<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    node.get(key).and_then(Json::as_array).expect(key)
}

#[test]
#[trace(
    "TC-2260",
    "TC-2261",
    "TC-2262",
    "TC-2263",
    "TC-2264",
    "TC-2265",
    "TC-2266",
    "TC-2267",
    "TC-2268",
    "TC-2269",
    "TC-2270",
    "TC-2271",
    "TC-2272",
    "TC-2273",
    "TC-2274",
    "TC-2275",
    "TC-2276",
    "TC-2277",
    "TC-2278",
    "TC-2280",
    "TC-2281",
    "TC-2282",
    "TC-2283",
    "TC-2284",
    "FR-144-AC-48",
    "FR-144-AC-49",
    "FR-144-AC-50",
    "FR-144-AC-51",
    "FR-144-AC-52",
    "FR-144-AC-53",
    "FR-144-AC-54",
    "FR-144-AC-55",
    "FR-144-AC-56",
    "FR-144-AC-57",
    "FR-144-AC-58",
    "FR-029-AC-14",
    "FR-050-AC-34",
    "FR-068-AC-58",
    "FR-068-AC-59",
    "FR-068-AC-60",
    "FR-068-AC-61",
    "FR-148-AC-11",
    "FR-148-AC-12",
    "FR-144-AC-59",
    "FR-144-AC-60",
    "FR-144-AC-61",
    "FR-144-AC-62",
    "FR-148-AC-13",
    "TC-2291",
    "TC-2292",
    "TC-2293",
    "TC-2294",
    "TC-2295",
    "FR-146-AC-23",
    "FR-144-AC-63",
    "FR-144-AC-64",
    "FR-146-AC-34",
    "FR-146-AC-35"
)]
fn each_settled_case_gives_the_reader_its_authored_diagnostics() {
    let base = parse(BASE).expect("core base");
    for text in CASES {
        let case = parse(text).expect("case");
        let id = case.get("id").and_then(Json::as_str).expect("id");
        let bundle = apply(&base, texts(&case, "ops")).expect("case materializes");
        let mut found: Vec<(String, String)> = decide(&bundle)
            .diagnostics
            .into_iter()
            .map(|row| (row.pointer, row.code.to_owned()))
            .collect();
        let mut wanted: Vec<(String, String)> =
            texts(case.get("expected").expect("expected"), "diagnostics")
                .iter()
                .map(|row| {
                    (
                        row.get("pointer")
                            .and_then(Json::as_str)
                            .expect("pointer")
                            .to_owned(),
                        row.get("diagnostic")
                            .and_then(|diagnostic| diagnostic.get("code"))
                            .and_then(Json::as_str)
                            .expect("code")
                            .to_owned(),
                    )
                })
                .collect();
        found.sort();
        wanted.sort();
        assert_eq!(found, wanted, "{id}");
    }
}
