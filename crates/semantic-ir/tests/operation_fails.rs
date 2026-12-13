// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent IX

//! FR-157: an operation's optional `fails`, decided by the schema layer, the
//! cross-field rules and the compatibility classifier.

use agent_ix_semantic_ir::compat::{classify, Classification};
use agent_ix_semantic_ir::decide;
use agent_ix_semantic_ir::json::{parse, Json};
use agent_ix_semantic_ir::patch::apply;
use ix_trace_rs::trace;

const BASE: &str =
    include_str!("../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json");
const SAVE: &str = "/types/15/operations/1";

fn bundle(ir: &Json) -> Json {
    Json::Object(vec![("ir".to_owned(), ir.clone())])
}

/// The fixture with one JSON patch operation applied.
fn patched(op: &str, path: &str, value: &str) -> Json {
    let operation = format!(r#"{{"op":"{op}","path":"{path}","value":{value}}}"#);
    apply(
        &parse(BASE).expect("fixture is JSON"),
        &[parse(&operation).expect("operation is JSON")],
    )
    .expect("patch applies")
}

fn failing_with(value: &str) -> Json {
    patched("add", &format!("{SAVE}/fails"), value)
}

fn failing_on(type_ref: &str) -> Json {
    failing_with(&format!(r#"{{"typeRef":"{type_ref}"}}"#))
}

fn verdict(ir: &Json) -> Vec<(&'static str, String)> {
    decide(&bundle(ir))
        .diagnostics
        .iter()
        .map(|diagnostic| (diagnostic.code, diagnostic.pointer.clone()))
        .collect()
}

#[trace("TC-1973", "FR-157-AC-1")]
#[test]
fn an_operation_admits_one_failure_type() {
    assert_eq!(
        verdict(&failing_on("ix://agent-ix/orders/EV-001")),
        Vec::new()
    );
}

#[trace("TC-1973", "FR-157-AC-2")]
#[test]
fn a_failure_with_another_member_or_a_bad_type_ref_is_a_schema_violation() {
    let schema = "agent-ix.semantic-ir.SCHEMA_VIOLATION";
    for (case, value, pointer) in [
        (
            "extra member",
            r#"{"typeRef":"ix://agent-ix/orders/EV-001","multiplicity":{"lower":1,"ordered":false,"unique":false}}"#,
            "/ir/types/15/operations/1/fails",
        ),
        ("missing typeRef", "{}", "/ir/types/15/operations/1/fails"),
        (
            "not an identity",
            r#"{"typeRef":"EV-001"}"#,
            "/ir/types/15/operations/1/fails/typeRef",
        ),
    ] {
        assert_eq!(
            verdict(&failing_with(value)),
            [(schema, pointer.to_owned())],
            "{case}"
        );
    }
}

#[trace("TC-1974", "FR-157-AC-3")]
#[test]
fn an_unresolved_failure_type_is_refused_where_a_return_type_is() {
    assert_eq!(
        verdict(&failing_on("ix://agent-ix/orders/Missing")),
        [(
            "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
            "/ir/types/15/operations/1/fails/typeRef".to_owned()
        )]
    );
}

#[trace("TC-1974", "FR-157-AC-4")]
#[test]
fn a_failure_type_without_instances_is_refused() {
    for (case, type_ref) in [
        ("interface", "ix://agent-ix/orders/RP-001"),
        ("namespace", "ix://agent-ix/orders/DM-001"),
    ] {
        assert_eq!(
            verdict(&failing_on(type_ref)),
            [(
                "agent-ix.semantic-ir.INVALID_FAILURE_TYPE",
                "/ir/types/15/operations/1/fails/typeRef".to_owned()
            )],
            "{case}"
        );
    }
}

#[trace("TC-1974", "FR-157-AC-4")]
#[test]
fn record_enumeration_and_native_failure_types_are_admitted() {
    for type_ref in [
        "ix://agent-ix/orders/FR-000",
        "ix://agent-ix/orders/EN-001",
        "ix://filament/native/String",
    ] {
        assert_eq!(verdict(&failing_on(type_ref)), Vec::new(), "{type_ref}");
    }
}

#[trace("TC-1980", "FR-157-AC-16")]
#[test]
fn adding_removing_or_changing_fails_is_breaking() {
    let plain = parse(BASE).expect("fixture is JSON");
    let failing = failing_on("ix://agent-ix/orders/EV-001");
    let other = failing_on("ix://agent-ix/orders/FR-000");
    let classified =
        |before: &Json, after: &Json| classify(&bundle(before), &bundle(after), true, true);
    assert_eq!(classified(&plain, &plain), Classification::Patch);
    assert_eq!(classified(&failing, &failing), Classification::Patch);
    assert_eq!(classified(&plain, &failing), Classification::Breaking);
    assert_eq!(classified(&failing, &plain), Classification::Breaking);
    assert_eq!(classified(&failing, &other), Classification::Breaking);
}

#[trace("TC-1987", "FR-157-AC-26")]
#[test]
fn the_clock_and_unit_references_are_not_failure_types() {
    for type_ref in [
        "ix://filament/native/Clock",
        "ix://filament/unit/si/m",
        "ix://filament/unit/si/Absent",
    ] {
        assert_eq!(
            verdict(&failing_on(type_ref)),
            [(
                "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
                "/ir/types/15/operations/1/fails/typeRef".to_owned()
            )],
            "{type_ref}"
        );
    }
}
