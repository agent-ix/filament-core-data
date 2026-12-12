// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent IX

use agent_ix_semantic_ir::{
    decide,
    json::{parse, to_canonical_string, Json},
};

const ORIGIN: &str = r#"{"generated":{"generatorIdentity":"ix://acme/config/case-author","generatorVersion":"1.0.0","inputIdentities":["ix://acme/config/source"]}}"#;
const MULTIPLICITY: &str = r#"{"lower":1,"upper":1,"ordered":false,"unique":false}"#;
const RATIONAL: &str = "ix://filament/native/Rational";
const VALUE_TYPE: &str =
    include_str!("../../../fixtures/semantic/v1/reader-contract/rational-value-type.json");

fn member(identity: &str, name: &str, type_ref: &str, extra: &str) -> String {
    format!(
        r#"{{"identity":"{identity}","name":"{name}","typeRef":"{type_ref}","multiplicity":{MULTIPLICITY},"presence":"required","nullable":false,"defaultKind":"none"{extra},"origin":{ORIGIN}}}"#
    )
}

/// A schema-complete document: one record with a field, an operation
/// parameter and an operation result typed `type_ref`, `field_extra` added to
/// the field and `constraints` on the record.
fn document(type_ref: &str, field_extra: &str, constraints: &str) -> String {
    let field = member("ix://acme/config/Config/r", "r", type_ref, field_extra);
    let param = member("ix://acme/config/Config/op/by", "by", type_ref, "");
    format!(
        r#"{{"ir":{{"contractVersion":"2.0.0","canonicalization":{{"algorithm":"rfc8785-v1"}},"source":{{"identity":"ix://test/orders/source","version":"1","dialect":"spec-bundle"}},"package":{{"identity":"acme/config","version":"1","mappingVersions":["1.0.0"],"profileVersions":[]}},"constructs":[],"types":[{{"identity":"ix://acme/config/Config","displayName":"Config","kind":"record","roles":[],"origin":{ORIGIN},"constraints":[{constraints}],"extensions":[],"unknownPolicy":"reject","fields":[{field}],"operations":[{{"identity":"ix://acme/config/Config/op","name":"op","params":[{param}],"returns":{{"typeRef":"{type_ref}","multiplicity":{MULTIPLICITY},"nullable":false}},"pre":[],"post":[],"origin":{ORIGIN}}}]}}],"occurrences":[],"extensions":[]}}}}"#
    )
}

fn codes(text: &str) -> Vec<(&'static str, String)> {
    let bundle = parse(text).expect("authored document is JSON");
    decide(&bundle)
        .diagnostics
        .into_iter()
        .map(|d| (d.code, d.pointer))
        .collect()
}

fn constraint(keyword: &str, operand: &str) -> String {
    format!(
        r#"{{"identity":"ix://acme/config/Config/c","keyword":"{keyword}","operands":{operand},"appliesTo":"{RATIONAL}","diagnosticCode":"ix://acme/config/C","origin":{ORIGIN}}}"#
    )
}

/// Tracing: TC-1842
/// ACs: FR-146-AC-1
#[test]
fn tc_1842_bare_rational_field_param_and_result_are_accepted_with_no_diagnostic() {
    assert_eq!(codes(&document(RATIONAL, "", "")), vec![]);
}

/// A misspelled native name is still refused (byte-for-byte comparison).
///
/// Tracing: TC-1842
/// ACs: FR-146-AC-1
#[test]
fn tc_1842_rational_name_is_exact() {
    let wrong = codes(&document("ix://filament/native/rational", "", ""));
    assert!(wrong
        .iter()
        .all(|(code, _)| *code == "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF"));
    assert!(!wrong.is_empty());
}

/// The adverse consequence of the `string` scalar (FR-146 "The native
/// set"): a `min` bound on `Rational` is not applicable, and a string-row
/// keyword is.
///
/// Tracing: TC-1842
/// ACs: FR-146-AC-1
#[test]
fn tc_1842_rational_applicability_is_the_string_row() {
    let min = codes(&document(
        RATIONAL,
        "",
        &constraint("min", r#"{"value":"1/2"}"#),
    ));
    assert_eq!(
        min.iter().map(|(code, _)| *code).collect::<Vec<_>>(),
        vec!["agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE"],
        "{min:?}"
    );
    let length = codes(&document(
        RATIONAL,
        "",
        &constraint("minLength", r#"{"value":1}"#),
    ));
    assert_eq!(length, vec![], "minLength is admitted on the string row");
}

/// Tracing: TC-1910
/// ACs: FR-142-AC-18
#[test]
fn rational_value_type_carries_bounds_and_defers_their_interpretation() {
    let input = format!(r#"{{"ir":{VALUE_TYPE}}}"#);
    let parsed = parse(&input).expect("Rational value type fixture");
    let verdict = decide(&parsed);
    assert!(verdict.diagnostics.is_empty(), "{:?}", verdict.diagnostics);
    let normalized = parse(&verdict.normalized).expect("normalized IR");
    assert_eq!(
        normalized.get("types").map(to_canonical_string),
        parsed
            .get("ir")
            .and_then(|ir| ir.get("types"))
            .map(to_canonical_string)
    );

    let mut unbounded = parsed;
    let Json::Object(bundle) = &mut unbounded else {
        panic!("fixture is an object");
    };
    let (_, Json::Object(document)) = &mut bundle[0] else {
        panic!("fixture has an IR object");
    };
    let Some((_, Json::Array(types))) = document.iter_mut().find(|(key, _)| key == "types") else {
        panic!("fixture has types");
    };
    let Json::Object(definition) = &mut types[0] else {
        panic!("fixture has a type definition");
    };
    definition.retain(|(key, _)| key != "unit");
    let (_, constraints) = definition
        .iter_mut()
        .find(|(key, _)| key == "constraints")
        .expect("fixture has constraints");
    *constraints = Json::Array(Vec::new());
    assert!(decide(&unbounded).diagnostics.is_empty());

    let deferred = input
        .replacen(r#"{ "value": "-9223372036854775808" }"#, "null", 1)
        .replacen(
            r#""appliesTo": "ix://acme/numeric/Ratio""#,
            r#""appliesTo": "ix://acme/numeric/Absent""#,
            1,
        )
        .replacen(r#""unit": "ix://filament/unit/metre""#, r#""unit": 0"#, 1);
    assert!(deferred.contains(r#""operands": null"#), "{deferred}");
    assert!(codes(&deferred).is_empty(), "{:?}", codes(&deferred));

    let foreign_keyword = input
        .replacen(
            r#""keyword": "minNumerator""#,
            r#""keyword": "minLength""#,
            1,
        )
        .replacen(
            r#"{ "value": "-9223372036854775808" }"#,
            r#"{"value": 1}"#,
            1,
        )
        .replacen(
            r#""appliesTo": "ix://acme/numeric/Ratio""#,
            r#""appliesTo": "ix://acme/numeric/Absent""#,
            1,
        );
    assert!(codes(&foreign_keyword).is_empty());
}

/// Tracing: TC-1910
/// ACs: FR-142-AC-18
#[test]
fn rational_value_type_keeps_scope_and_constraint_envelope_closed() {
    let input = format!(r#"{{"ir":{VALUE_TYPE}}}"#);
    let forbidden_meaning = input.replace(
        "filament.meaning.model.value-type/v1",
        "filament.meaning.model.record-value-type/v1",
    );
    let scope_codes = codes(&forbidden_meaning);
    for pointer in ["/ir/types/0/scalar", "/ir/types/0/unit"] {
        assert!(
            scope_codes.contains(&("agent-ix.semantic-ir.SCHEMA_VIOLATION", pointer.to_owned()))
        );
    }
    for (from, to, pointer) in [
        (
            r#""scalar": "rational""#,
            r#""scalar": "integer""#,
            "/ir/types/0/constraints/0",
        ),
        (
            r#""keyword": "minNumerator""#,
            r#""keyword": "maxQuotient""#,
            "/ir/types/0/constraints/0",
        ),
        (
            r#""diagnosticCode": "bound.minNumerator""#,
            r#""diagnosticCode": "", "extra": 1"#,
            "/ir/types/0/constraints/0/diagnosticCode",
        ),
        (
            r#""operands": { "value": "-9223372036854775808" },"#,
            "",
            "/ir/types/0/constraints/0",
        ),
    ] {
        let changed = input.replacen(from, to, 1);
        assert_ne!(changed, input, "{from}");
        let diagnostics = codes(&changed);
        assert!(
            diagnostics.contains(&("agent-ix.semantic-ir.SCHEMA_VIOLATION", pointer.to_owned())),
            "{diagnostics:?}"
        );
    }
    let collision = input.replacen(
        "ix://acme/numeric/Ratio/maxNumerator",
        "ix://acme/numeric/Ratio/minNumerator",
        1,
    );
    assert!(codes(&collision).contains(&(
        "agent-ix.semantic-ir.DUPLICATE_IDENTITY",
        "/ir/types/0/constraints/1/identity".to_owned(),
    )));
}
