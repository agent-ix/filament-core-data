//! Independent TypeScript admission rules. This module is private until the
//! complete reader can take over the existing adapter slot.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use agent_ix_semantic_ir::diag::{
    chain, child, index, is_semantic_identity, locus_for, Located, Severity,
};
use agent_ix_semantic_ir::json::{to_document_string, Json};
use agent_ix_semantic_schema::{
    COMMON, CONSUMER_POLICY, MAPPING, PACKAGE_MANIFEST, PROFILE, SEMANTIC_IR,
};
use ix_trace_rs::implements;
use jsonschema::{error::ValidationErrorKind, ValidationError, Validator};

use crate::{array, embedded_schema, DEFAULT_MAX_DIAGNOSTICS};

mod local;
mod package;
mod rules;

const BUNDLE: &str = include_str!("../../../../conformance/schema/input-bundle.schema.json");
const GRAPH: &str = include_str!("../../../../conformance/schema/package-graph.schema.json");
const BACKEND: &str = "ix://agent-ix/filament-core-data/backend/typescript";
const INVALID_DOCUMENT: &str = "agent-ix.semantic-ir.INVALID_DOCUMENT";
const SCHEMA_VIOLATION: &str = "agent-ix.semantic-ir.SCHEMA_VIOLATION";
const INVALID_MULTIPLICITY: &str = "agent-ix.semantic-ir.INVALID_MULTIPLICITY";

pub(super) struct Limits {
    pub(super) max_nodes: usize,
    pub(super) max_collection_items: usize,
    pub(super) max_diagnostics: usize,
    pub(super) max_alias_depth: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_nodes: 1_000_000,
            max_collection_items: 100_000,
            max_diagnostics: DEFAULT_MAX_DIAGNOSTICS,
            max_alias_depth: 256,
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum ResourceStop {
    Nodes(usize),
    CollectionItems(usize),
}

#[derive(Debug)]
pub(super) enum MemberAdmission {
    Unavailable(ResourceStop),
    Checked {
        diagnostics: Vec<Located>,
        blocked: bool,
        omitted: usize,
        suppressions: Vec<Suppression>,
    },
}

#[derive(Debug, Eq, PartialEq)]
pub(super) struct Suppression {
    pub(super) rule: &'static str,
    pub(super) missing: String,
}

#[implements("FR-068-AC-14", "FR-068-AC-29")]
pub(super) fn check_document_members(
    bundle: &Json,
    limits: &Limits,
) -> Result<MemberAdmission, String> {
    let Some(ir) = bundle
        .get("ir")
        .filter(|document| document.as_object().is_some())
    else {
        return Ok(finish(
            vec![finding(
                bundle,
                INVALID_DOCUMENT,
                String::new(),
                "the value is not a conformance input bundle",
            )],
            limits,
            Vec::new(),
        ));
    };
    if let Some(resource) = budget(ir, limits) {
        return Ok(MemberAdmission::Unavailable(resource));
    }
    let structural = schema(bundle)?;
    if !structural.is_empty() {
        return Ok(finish(structural, limits, Vec::new()));
    }
    let beyond_schema = rules::checks(bundle, ir);
    if !beyond_schema.is_empty() {
        return Ok(finish(beyond_schema, limits, Vec::new()));
    }
    let mut diagnostics = local::checks(bundle, ir, limits);
    for (definition_at, definition) in array(ir, "types").iter().enumerate() {
        let relationships_at = child(&index("/ir/types", definition_at), "relationships");
        for (relationship_at, relationship) in array(definition, "relationships").iter().enumerate()
        {
            let at = index(&relationships_at, relationship_at);
            for end in ["sourceEnd", "targetEnd"] {
                let Some(bounds) = relationship
                    .get(end)
                    .and_then(|node| node.get("multiplicity"))
                else {
                    continue;
                };
                let lower = bounds.get("lower").and_then(Json::as_i64);
                let upper = bounds.get("upper").and_then(Json::as_i64);
                if lower.zip(upper).is_some_and(|(lower, upper)| lower > upper) {
                    let pointer = child(&child(&child(&at, end), "multiplicity"), "upper");
                    diagnostics.push(finding(
                        bundle,
                        INVALID_MULTIPLICITY,
                        pointer,
                        "the upper bound is below the lower bound",
                    ));
                }
            }
        }
    }
    let suppressions = package::checks(bundle, ir, &mut diagnostics);
    Ok(finish(diagnostics, limits, suppressions))
}

fn budget(ir: &Json, limits: &Limits) -> Option<ResourceStop> {
    let mut widest = 0;
    let mut seen = 0;
    let mut remaining = vec![ir];
    while let Some(node) = remaining.pop() {
        seen += 1;
        let available = limits
            .max_nodes
            .saturating_sub(seen)
            .saturating_sub(remaining.len());
        if seen > limits.max_nodes {
            return Some(ResourceStop::Nodes(limits.max_nodes));
        }
        if let Some(members) = node.as_array() {
            if members.len() > available {
                return Some(ResourceStop::Nodes(limits.max_nodes));
            }
            widest = widest.max(members.len());
            remaining.extend(members);
        } else if let Some(members) = node.as_object() {
            if members.len() > available {
                return Some(ResourceStop::Nodes(limits.max_nodes));
            }
            remaining.extend(members.iter().map(|(_, member)| member));
        }
    }
    (widest > limits.max_collection_items)
        .then_some(ResourceStop::CollectionItems(limits.max_collection_items))
}

fn schema(bundle: &Json) -> Result<Vec<Located>, String> {
    static VALIDATOR: OnceLock<Result<Validator, String>> = OnceLock::new();
    let validator = VALIDATOR
        .get_or_init(|| {
            embedded_schema::validator(
                BUNDLE,
                &[
                    COMMON,
                    SEMANTIC_IR,
                    PACKAGE_MANIFEST,
                    GRAPH,
                    PROFILE,
                    MAPPING,
                    CONSUMER_POLICY,
                ],
            )
        })
        .as_ref()
        .map_err(Clone::clone)?;
    Ok(sites_of(validator, bundle)?
        .into_iter()
        .map(|site| {
            finding(
                bundle,
                SCHEMA_VIOLATION,
                site,
                "the value satisfies the published schema for its bundle member",
            )
        })
        .collect())
}

/// The schema-violation sites of `bundle` under `validator`.
fn sites_of(validator: &Validator, bundle: &Json) -> Result<Vec<String>, String> {
    let instance: serde_json::Value =
        serde_json::from_str(&to_document_string(bundle)).map_err(|error| error.to_string())?;
    let mut sites = BTreeSet::new();
    for error in validator.iter_errors(&instance) {
        schema_sites(&error, &mut sites);
    }
    Ok(without_prefixes(&sites))
}

/// Adds the failure locations of one validator error under the contracts-v1
/// schema-violation site rule: an assertion fails where it applies, and a
/// failing `anyOf` or `oneOf` passes on its one selected branch.
#[implements("FR-036-AC-18", "FR-068-AC-45")]
fn schema_sites(error: &ValidationError<'_>, sites: &mut BTreeSet<String>) {
    match error.kind() {
        ValidationErrorKind::AnyOf { context } | ValidationErrorKind::OneOfNotValid { context } => {
            match selected_branch(error, context) {
                Some(branch) => {
                    for inner in branch {
                        schema_sites(inner, sites);
                    }
                }
                None => {
                    sites.insert(error.instance_path().to_string());
                }
            }
        }
        _ => {
            sites.insert(error.instance_path().to_string());
        }
    }
}

/// The branch of a failing combinator whose discriminating assertions all hold,
/// when exactly one does.
fn selected_branch<'e, 'a>(
    error: &ValidationError<'_>,
    context: &'e [Vec<ValidationError<'a>>],
) -> Option<&'e [ValidationError<'a>]> {
    let combinator = error.evaluation_path().to_string();
    let mut selected = context.iter().enumerate().filter(|(position, branch)| {
        !fails_discriminator(branch, &format!("{combinator}/{position}"))
    });
    let (_, only) = selected.next()?;
    selected.next().is_none().then_some(only.as_slice())
}

/// Whether a branch's errors include a failing discriminating assertion: a
/// `type`, `const`, `enum` or `required` on the value, a `const` or `enum` on a
/// member, or a nested combinator whose branches all have one, each reached from
/// the branch only through `$ref` and `allOf`.
fn fails_discriminator(errors: &[ValidationError<'_>], branch: &str) -> bool {
    errors.iter().any(|error| {
        let path = error.evaluation_path().to_string();
        let Some(relative) = path
            .strip_prefix(branch)
            .and_then(|rest| rest.strip_prefix('/'))
        else {
            return false;
        };
        let mut steps = relative.split('/').peekable();
        let mut on_member = false;
        while let Some(step) = steps.next() {
            match step {
                "$ref" => {}
                "allOf" => {
                    steps.next();
                }
                "properties" if !on_member => {
                    on_member = true;
                    steps.next();
                }
                keyword => {
                    return steps.peek().is_none()
                        && match error.kind() {
                            ValidationErrorKind::Constant { .. }
                            | ValidationErrorKind::Enum { .. } => {
                                keyword == "const" || keyword == "enum"
                            }
                            ValidationErrorKind::Type { .. }
                            | ValidationErrorKind::Required { .. } => !on_member,
                            ValidationErrorKind::AnyOf { context }
                            | ValidationErrorKind::OneOfNotValid { context } => {
                                !on_member
                                    && context.iter().enumerate().all(|(position, nested)| {
                                        fails_discriminator(nested, &format!("{path}/{position}"))
                                    })
                            }
                            _ => false,
                        };
                }
            }
        }
        false
    })
}

/// The locations in `sites` that no other location extends by whole path
/// segments, in code-unit order.
#[implements("FR-036-AC-18", "FR-068-AC-45")]
fn without_prefixes(sites: &BTreeSet<String>) -> Vec<String> {
    let mut kept: Vec<String> = sites
        .iter()
        .filter(|site| {
            let from = format!("{site}/");
            let to = format!("{site}0");
            sites.range(from..to).next().is_none()
        })
        .cloned()
        .collect();
    kept.sort_by(|left, right| left.encode_utf16().cmp(right.encode_utf16()));
    kept
}

fn finding(bundle: &Json, code: &'static str, pointer: String, message: &str) -> Located {
    let context = pointer.clone();
    finding_from(bundle, code, pointer, &context, message)
}

#[implements(
    "FR-068-AC-33",
    "FR-068-AC-34",
    "FR-068-AC-35",
    "FR-068-AC-36",
    "FR-068-AC-37",
    "FR-068-AC-38",
    "FR-068-AC-39",
    "FR-068-AC-40",
    "FR-068-AC-41",
    "FR-068-AC-44"
)]
fn finding_from(
    bundle: &Json,
    code: &'static str,
    pointer: String,
    context: &str,
    message: &str,
) -> Located {
    let nodes = chain(bundle, context);
    let owner = nodes
        .iter()
        .rev()
        .find_map(|node| {
            node.get("identity")
                .and_then(Json::as_str)
                .filter(|identity| is_semantic_identity(identity))
        })
        .unwrap_or(BACKEND);
    let locus = locus_for(bundle, context);
    Located {
        pointer,
        code,
        message: message.to_owned(),
        owner: owner.to_owned(),
        severity: Severity::Error,
        blocking: true,
        locus,
    }
}

fn finish(
    mut diagnostics: Vec<Located>,
    limits: &Limits,
    suppressions: Vec<Suppression>,
) -> MemberAdmission {
    diagnostics.sort_by(|left, right| {
        left.pointer
            .encode_utf16()
            .cmp(right.pointer.encode_utf16())
            .then_with(|| left.code.cmp(right.code))
            .then_with(|| left.message.cmp(&right.message))
    });
    let blocked = diagnostics.iter().any(|diagnostic| diagnostic.blocking);
    let omitted = diagnostics.len().saturating_sub(limits.max_diagnostics);
    diagnostics.truncate(limits.max_diagnostics);
    MemberAdmission::Checked {
        diagnostics,
        blocked,
        omitted,
        suppressions,
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use agent_ix_semantic_ir::{json::parse, patch::apply};
    use ix_trace_rs::trace;

    use super::{
        check_document_members, finding, without_prefixes, Limits, MemberAdmission, ResourceStop,
    };
    use agent_ix_semantic_ir::json::{to_canonical_string, Json};

    const CORE: &str = include_str!("../../../../conformance/bases/core-2-0.json");
    const PACKAGE: &str = include_str!("../../../../conformance/bases/package-2-0.json");
    const MINIMAL: &str = include_str!("../../../../conformance/bases/minimal-2-0.json");
    const RATIONAL: &str =
        include_str!("../../../../fixtures/semantic/v1/reader-contract/rational-value-type.json");
    const SITE_TABLE: &str =
        include_str!("../../../../fixtures/semantic/v1/reader-contract/schema-sites.json");
    const RULE_TABLE: &str =
        include_str!("../../../../fixtures/semantic/v1/reader-contract/rule-sites.json");
    const LOCUS_TABLE: &str =
        include_str!("../../../../fixtures/semantic/v1/reader-contract/locus-precedence.json");

    /// A finding built here carries exactly the locus the shared table states.
    #[test]
    #[trace(
        "TC-2011",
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
    fn finding_locus_follows_the_published_precedence() {
        let table = parse(LOCUS_TABLE).expect("locus table");
        let Some(Json::Array(cases)) = table.get("cases") else {
            panic!("the table carries a cases array");
        };
        for case in cases {
            let id = case.get("id").and_then(Json::as_str).expect("case id");
            let document = case.get("document").expect("case document");
            let pointer = case.get("pointer").and_then(Json::as_str).expect("pointer");
            let expected = match case.get("locus").expect("case locus") {
                Json::Null => None,
                locus => Some(to_canonical_string(locus)),
            };
            let found = finding(document, "agent-ix.test.CODE", pointer.to_owned(), "m")
                .locus
                .map(|locus| to_canonical_string(&locus));
            assert_eq!(found, expected, "{id}");
        }
    }

    /// Every row of the shared table gives exactly the sites its derivation states.
    #[test]
    #[trace(
        "TC-2041",
        "TC-2110",
        "TC-2111",
        "TC-2112",
        "FR-068-AC-45",
        "FR-036-AC-26"
    )]
    fn admission_reports_the_sites_of_every_table_row() {
        let table = parse(SITE_TABLE).expect("site table");
        let Some(Json::Array(rows)) = table.get("rows") else {
            panic!("the table carries a rows array");
        };
        assert!(rows.len() >= 40, "the table covers every applicator shape");
        let mut wrong = Vec::new();
        for row in rows {
            let id = row.get("id").and_then(Json::as_str).expect("row id");
            let base = match row.get("base").and_then(Json::as_str).expect("base") {
                "core-2-0" => parse(CORE).expect("core base"),
                "package-2-0" => parse(PACKAGE).expect("package base"),
                "minimal-2-0" => parse(MINIMAL).expect("minimal base"),
                "rational-value-type" => Json::Object(vec![(
                    "ir".to_owned(),
                    parse(RATIONAL).expect("rational fixture"),
                )]),
                other => panic!("unknown base {other}"),
            };
            let bundle =
                apply(&base, crate::array(row, "ops")).unwrap_or_else(|e| panic!("{id}: {e:?}"));
            let expected: Vec<&str> = crate::array(row, "sites")
                .iter()
                .map(|site| site.as_str().expect("site"))
                .collect();
            let found = super::schema(&bundle).expect("schema");
            let found: Vec<&str> = found.iter().map(|site| site.pointer.as_str()).collect();
            if found != expected {
                wrong.push(format!("{id}: want {expected:?}, got {found:?}"));
            }
        }
        assert!(
            wrong.is_empty(),
            "{} rows differ:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }

    /// A location is dropped only when another location extends it by whole segments.
    #[test]
    #[trace("TC-2041", "FR-036-AC-10")]
    fn a_site_is_dropped_only_when_another_extends_it_by_whole_segments() {
        let found = without_prefixes(
            &[
                "/ir/types/1",
                "/ir/types/10/x",
                "/ir/a",
                "/ir/a/b",
                "/mappings/0",
            ]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        );
        assert_eq!(
            found,
            ["/ir/a/b", "/ir/types/1", "/ir/types/10/x", "/mappings/0"]
        );
    }

    /// A constraint naming a field or parameter is decided only in that
    /// member's own list; a type list may still name another type.
    #[test]
    #[trace(
        "TC-2061",
        "TC-2090",
        "TC-2092",
        "FR-050-AC-20",
        "FR-050-AC-21",
        "FR-050-AC-23"
    )]
    fn a_constraint_naming_a_member_belongs_in_that_members_own_list() {
        const LABEL: &str = "ix://agent-ix/conformance/Node/label";
        const SIZE: &str = "ix://agent-ix/conformance/Root/resize/size";
        const TEXT: &str = "ix://agent-ix/conformance/Text";
        const MILLIS: &str = "ix://agent-ix/conformance/Millis";
        let constraint = |applies: &str, keyword: &str, operand: &str| {
            format!(
                r#"{{"identity":"ix://agent-ix/conformance/constraint/probe","keyword":"{keyword}","appliesTo":"{applies}","operands":{{"value":{operand}}},"diagnosticCode":"agent-ix.conformance.PROBE","origin":{{"source":{{"sourceIdentity":"ix://agent-ix/filament-core-data/source/typespec","path":"model/node.tsp","startLine":7,"startColumn":3}}}}}}"#
            )
        };
        let text = constraint(TEXT, "maxLength", "5");
        let label = constraint(LABEL, "maxLength", "5");
        let size = constraint(SIZE, "min", r#""0""#);
        let millis = constraint(MILLIS, "min", r#""0""#);
        let missing = constraint("ix://agent-ix/conformance/Nope", "maxLength", "5");
        let unit = constraint("ix://filament/unit/ms", "min", r#""1""#);
        let table: [(&str, &str, String, Option<&str>); 12] = [
            (
                "a field's own list naming it",
                "/ir/types/8/fields/1/constraints",
                format!("[{label}]"),
                None,
            ),
            (
                "the type list naming its field",
                "/ir/types/8/constraints",
                format!("[{label}]"),
                Some("/ir/types/8/constraints/0/appliesTo"),
            ),
            (
                "a sibling field's list",
                "/ir/types/8/fields/0/constraints",
                format!("[{label}]"),
                Some("/ir/types/8/fields/0/constraints/0/appliesTo"),
            ),
            (
                "a parameter's own list naming it",
                "/ir/types/9/operations/0/params/0/constraints",
                format!("[{size}]"),
                None,
            ),
            (
                "the type list naming a parameter",
                "/ir/types/9/constraints",
                format!("[{size}]"),
                Some("/ir/types/9/constraints/0/appliesTo"),
            ),
            (
                "a field's list naming a parameter",
                "/ir/types/8/fields/0/constraints",
                format!("[{size}]"),
                Some("/ir/types/8/fields/0/constraints/0/appliesTo"),
            ),
            (
                "the type list naming another type",
                "/ir/types/8/constraints",
                format!("[{text}]"),
                None,
            ),
            (
                "a field's list naming a type",
                "/ir/types/8/fields/0/constraints",
                format!("[{text}]"),
                None,
            ),
            (
                "the type list naming an alias",
                "/ir/types/8/constraints",
                format!("[{millis}]"),
                None,
            ),
            (
                "the type list naming a missing type",
                "/ir/types/8/constraints",
                format!("[{missing}]"),
                Some("/ir/types/8/constraints/0/appliesTo"),
            ),
            (
                "a field's list naming a missing type",
                "/ir/types/8/fields/0/constraints",
                format!("[{missing}]"),
                Some("/ir/types/8/fields/0/constraints/0/appliesTo"),
            ),
            (
                "the type list naming a unit",
                "/ir/types/8/constraints",
                format!("[{unit}]"),
                None,
            ),
        ];
        let base = parse(CORE).expect("published base bundle");
        for (name, path, value, expected) in table {
            let ops = parse(&format!(
                r#"[{{"op":"add","path":"{path}","value":{value}}}]"#
            ))
            .expect("patch");
            let bundle = apply(&base, ops.as_array().unwrap()).expect("case materializes");
            let answer =
                check_document_members(&bundle, &Limits::default()).expect("valid bundle schema");
            let MemberAdmission::Checked { diagnostics, .. } = answer else {
                panic!("{name}: {answer:?}");
            };
            let found: Vec<(&str, &str)> = diagnostics
                .iter()
                .map(|row| (row.code, row.pointer.as_str()))
                .collect();
            let expected: Vec<(&str, &str)> = expected
                .map(|pointer| ("agent-ix.semantic-ir.UNRESOLVED_TYPE_REF", pointer))
                .into_iter()
                .collect();
            assert_eq!(found, expected, "{name}");
        }
    }

    /// A constraint naming a unit states a bound in that unit: `min` and `max`
    /// take a canonical rational string and no other keyword applies.
    #[test]
    #[trace("TC-2092", "FR-050-AC-21")]
    fn a_constraint_naming_a_unit_is_decided_as_a_quantity_bound() {
        const NOT_APPLICABLE: &str = "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE";
        const OUTSIDE_I128: &str = "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128";
        const INVALID_OPERAND: &str = "agent-ix.semantic-ir.INVALID_OPERAND";
        const AT: &str = "/ir/types/8/constraints/0";
        // (name, keyword, operand, expected (code, pointer suffix))
        type Row<'a> = (&'a str, &'a str, &'a str, Option<(&'a str, &'a str)>);
        let table: [Row; 11] = [
            ("a whole bound", "min", r#""-3""#, None),
            ("a fractional bound", "max", r#""5/2""#, None),
            (
                "a keyword that states no bound",
                "maxLength",
                "5",
                Some((NOT_APPLICABLE, "/keyword")),
            ),
            (
                "an unreduced bound",
                "max",
                r#""2/4""#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "a unit denominator",
                "max",
                r#""1/1""#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "a decimal spelling",
                "min",
                r#""1.5""#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "a zero numerator over a denominator",
                "min",
                r#""0/5""#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "a JSON number",
                "max",
                "3",
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "a whole bound past i128",
                "max",
                r#""170141183460469231731687303715884105728""#,
                Some((OUTSIDE_I128, "/operands/value")),
            ),
            (
                "a numerator past i128",
                "min",
                r#""-170141183460469231731687303715884105729/3""#,
                Some((OUTSIDE_I128, "/operands/value")),
            ),
            (
                "a numerator with a leading zero",
                "min",
                r#""01/3""#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
        ];
        let base = parse(CORE).expect("published base bundle");
        for (name, keyword, operand, expected) in table {
            let ops = parse(&format!(
                r#"[{{"op":"add","path":"/ir/types/8/constraints","value":[{{"identity":"ix://agent-ix/conformance/constraint/probe","keyword":"{keyword}","appliesTo":"ix://filament/unit/ms","operands":{{"value":{operand}}},"diagnosticCode":"agent-ix.conformance.PROBE","origin":{{"source":{{"sourceIdentity":"ix://agent-ix/filament-core-data/source/typespec","path":"model/node.tsp","startLine":7,"startColumn":3}}}}}}]}}]"#
            ))
            .expect("patch");
            let bundle = apply(&base, ops.as_array().unwrap()).expect("case materializes");
            let answer =
                check_document_members(&bundle, &Limits::default()).expect("valid bundle schema");
            let MemberAdmission::Checked { diagnostics, .. } = answer else {
                panic!("{name}: {answer:?}");
            };
            let found: Vec<(&str, String)> = diagnostics
                .iter()
                .map(|row| (row.code, row.pointer.clone()))
                .collect();
            let expected: Vec<(&str, String)> = expected
                .as_ref()
                .map(|(code, suffix)| (*code, format!("{AT}{suffix}")))
                .into_iter()
                .collect();
            assert_eq!(found, expected, "{name}");
        }
    }

    #[test]
    #[trace("FR-068-AC-29")]
    fn independent_reader_refuses_both_relationship_bound_inversions() {
        let base = parse(CORE).expect("published base bundle");
        let valid =
            check_document_members(&base, &Limits::default()).expect("published bundle schema");
        assert!(
            matches!(valid, MemberAdmission::Checked { diagnostics, blocked: false, omitted: 0, .. } if diagnostics.is_empty())
        );
        for (source, end) in [
            (
                include_str!("../../../../conformance/cases/relationship/REL-008.json"),
                "sourceEnd",
            ),
            (
                include_str!("../../../../conformance/cases/relationship/REL-009.json"),
                "targetEnd",
            ),
        ] {
            let row = parse(source).expect("published case");
            let bundle = apply(&base, row.get("ops").unwrap().as_array().unwrap())
                .expect("case materializes");
            let answer =
                check_document_members(&bundle, &Limits::default()).expect("valid bundle schema");
            let MemberAdmission::Checked {
                diagnostics,
                blocked: true,
                omitted: 0,
                ..
            } = answer
            else {
                panic!("{answer:?}");
            };
            let [error] = diagnostics.as_slice() else {
                panic!("{diagnostics:?}");
            };
            assert_eq!(error.code, "agent-ix.semantic-ir.INVALID_MULTIPLICITY");
            assert_eq!(
                error.pointer,
                format!("/ir/types/8/relationships/0/{end}/multiplicity/upper")
            );
            assert_eq!(
                error.owner,
                "ix://agent-ix/conformance/relationship/node-references-node"
            );
            let locus = error.locus.as_ref().expect("relationship source");
            assert_eq!(
                locus.get("path").and_then(|value| value.as_str()),
                Some("model/node.tsp")
            );
            assert_eq!(
                locus.get("startLine").and_then(|value| value.as_i64()),
                Some(14)
            );
        }
    }

    #[test]
    #[trace("FR-068-AC-30")]
    fn native_declaration_reader_locates_independent_published_failures() {
        let base = parse(CORE).expect("published base");
        for (case, code, pointer) in [
            (
                include_str!("../../../../conformance/cases/identity/IDENT-002.json"),
                "agent-ix.semantic-ir.DUPLICATE_IDENTITY",
                "/ir/types/8/fields/1/identity",
            ),
            (
                include_str!("../../../../conformance/cases/field-presence/PRES-009.json"),
                "agent-ix.semantic-ir.DUPLICATE_FIELD_NAME",
                "/ir/types/8/fields/1/name",
            ),
            (
                include_str!("../../../../conformance/cases/operation/OP-002.json"),
                "agent-ix.semantic-ir.DANGLING_CLAUSE_REF",
                "/ir/types/9/operations/0/pre/0",
            ),
            (
                include_str!("../../../../conformance/cases/sequence-map/SEQMAP-002.json"),
                "agent-ix.semantic-ir.UNRESOLVED_ELEMENT_TYPE",
                "/ir/types/4/items",
            ),
            (
                include_str!("../../../../conformance/cases/recursion/REC-002.json"),
                "agent-ix.semantic-ir.ALIAS_CYCLE",
                "/ir/types/10/target",
            ),
        ] {
            let case = parse(case).expect("published case");
            let materialized = apply(&base, case.get("ops").unwrap().as_array().unwrap())
                .expect("case materializes");
            let result = check_document_members(&materialized, &Limits::default()).unwrap();
            let MemberAdmission::Checked {
                diagnostics,
                blocked: true,
                omitted: 0,
                ..
            } = result
            else {
                panic!("{result:?}");
            };
            let [error] = diagnostics.as_slice() else {
                panic!("{diagnostics:?}");
            };
            assert_eq!((error.code, error.pointer.as_str()), (code, pointer));
            if code.ends_with("ALIAS_CYCLE") {
                let strict = check_document_members(
                    &materialized,
                    &Limits {
                        max_alias_depth: 0,
                        ..Limits::default()
                    },
                )
                .unwrap();
                let MemberAdmission::Checked { diagnostics, .. } = strict else {
                    panic!("{strict:?}");
                };
                let relevant: Vec<_> = diagnostics
                    .iter()
                    .filter(|error| error.pointer == pointer)
                    .map(|error| error.code)
                    .collect();
                assert_eq!(relevant, [code]);
            }
        }
    }

    #[test]
    #[trace("FR-068-AC-14", "FR-068-AC-29")]
    fn resource_and_schema_stops_precede_relationship_rules() {
        let base = parse(CORE).expect("published base");
        let modified = parse(r#"[
            {"op":"replace","path":"/ir/contractVersion","value":"1.0.0"},
            {"op":"replace","path":"/ir/types/8/relationships/0/targetEnd/multiplicity/lower","value":999}
        ]"#).expect("two independent mutations");
        let bundle = apply(&base, modified.as_array().unwrap()).expect("mutated bundle");
        let outcome = check_document_members(&bundle, &Limits::default()).unwrap();
        let MemberAdmission::Checked {
            diagnostics,
            blocked: true,
            omitted: 0,
            ..
        } = outcome
        else {
            panic!("{outcome:?}");
        };
        let [only] = diagnostics.as_slice() else {
            panic!("{diagnostics:?}");
        };
        assert_eq!(only.code, "agent-ix.semantic-ir.SCHEMA_VIOLATION");
        assert_eq!(only.pointer, "/ir/contractVersion");
        for (limits, stop) in [
            (
                Limits {
                    max_nodes: 1,
                    max_collection_items: 0,
                    ..Limits::default()
                },
                ResourceStop::Nodes(1),
            ),
            (
                Limits {
                    max_collection_items: 1,
                    ..Limits::default()
                },
                ResourceStop::CollectionItems(1),
            ),
        ] {
            let outcome = check_document_members(&bundle, &limits).unwrap();
            assert!(matches!(outcome, MemberAdmission::Unavailable(resource) if resource == stop));
        }
        let outcome = check_document_members(
            &bundle,
            &Limits {
                max_diagnostics: 0,
                ..Limits::default()
            },
        )
        .unwrap();
        assert!(
            matches!(outcome, MemberAdmission::Checked { diagnostics, blocked: true, omitted: 1, .. } if diagnostics.is_empty())
        );
    }

    #[test]
    #[trace("FR-068-AC-31")]
    fn independent_constraint_and_package_rules_match_published_decisions() {
        let core = parse(CORE).expect("published base");
        let packaged = parse(include_str!(
            "../../../../conformance/bases/package-2-0.json"
        ))
        .expect("published package base");
        let cases = [
            (
                &core,
                include_str!("../../../../conformance/cases/constraint/CONS-002.json"),
                "CONSTRAINT_NOT_APPLICABLE",
                "/ir/types/0/constraints/0",
            ),
            (
                &core,
                include_str!("../../../../conformance/cases/constraint/CONS-006.json"),
                "INVALID_OPERAND",
                "/ir/types/1/constraints/0/operands/value",
            ),
            (
                &core,
                include_str!("../../../../conformance/cases/constraint/CONS-007.json"),
                "INVALID_PATTERN",
                "/ir/types/0/constraints/1/operands/regex",
            ),
            (
                &packaged,
                include_str!("../../../../conformance/cases/package/PKG-002.json"),
                "UNRESOLVED_IMPORT",
                "/manifest/imports/0/packageIdentity",
            ),
            (
                &packaged,
                include_str!("../../../../conformance/cases/package/PKG-005.json"),
                "PACKAGE_CYCLE",
                "/packageGraph/packages/1/imports",
            ),
            (
                &packaged,
                include_str!("../../../../conformance/cases/package/PKG-007.json"),
                "UNKNOWN_MAPPING_TARGET",
                "/mappings/0/sourceType",
            ),
            (
                &packaged,
                include_str!("../../../../conformance/cases/package/PKG-008.json"),
                "UNDECLARED_LOSS",
                "/ir/types/8/identity",
            ),
            (
                &packaged,
                include_str!("../../../../conformance/cases/extension/EXT-002.json"),
                "UNKNOWN_REQUIRED_EXTENSION",
                "/ir/extensions/1/identity",
            ),
        ];
        for (base, case, code, pointer) in cases {
            let case = parse(case).expect("published case");
            let bundle = apply(base, case.get("ops").unwrap().as_array().unwrap())
                .expect("materialized case");
            let outcome = check_document_members(&bundle, &Limits::default()).unwrap();
            let MemberAdmission::Checked {
                diagnostics,
                blocked: true,
                ..
            } = outcome
            else {
                panic!("{outcome:?}");
            };
            let [finding] = diagnostics.as_slice() else {
                panic!("{diagnostics:?}");
            };
            assert_eq!(finding.code, format!("agent-ix.semantic-ir.{code}"));
            assert_eq!(finding.pointer, pointer);
        }
        let outcome = check_document_members(&core, &Limits::default()).unwrap();
        let MemberAdmission::Checked {
            diagnostics,
            suppressions,
            ..
        } = outcome
        else {
            panic!("{outcome:?}");
        };
        assert!(diagnostics.is_empty());
        let suppressed: Vec<_> = suppressions
            .iter()
            .map(|suppression| (suppression.rule, suppression.missing.as_str()))
            .collect();
        assert_eq!(
            suppressed,
            [
                ("unresolved-import", "manifest"),
                ("package-cycle", "packageGraph"),
                ("unknown-mapping-target", "mappings"),
                ("undeclared-loss", "manifest"),
                ("unknown-required-extension", "consumerPolicy")
            ]
        );
    }

    #[test]
    #[trace(
        "TC-2041",
        "TC-2090",
        "TC-2094",
        "FR-050-AC-23",
        "FR-068-AC-29",
        "FR-068-AC-30",
        "FR-068-AC-31",
        "FR-068-AC-45",
        "TC-2180",
        "FR-050-AC-26",
        "FR-050-AC-27",
        "TC-2183",
        "FR-144-AC-36",
        "TC-2184",
        "TC-2185",
        "TC-2186",
        "TC-2187",
        "TC-2188",
        "TC-2189",
        "TC-2190",
        "TC-2191",
        "FR-144-AC-37",
        "FR-144-AC-38",
        "FR-144-AC-39",
        "FR-144-AC-40",
        "FR-029-AC-9",
        "TC-2220",
        "TC-2221",
        "TC-2222",
        "FR-029-AC-10",
        "FR-029-AC-11",
        "FR-029-AC-12",
        "TC-2225",
        "FR-144-AC-41",
        "TC-2226",
        "TC-2227",
        "FR-144-AC-42",
        "FR-144-AC-43",
        "TC-2228",
        "TC-2229",
        "FR-148-AC-10",
        "FR-050-AC-28",
        "TC-2230",
        "TC-2231",
        "TC-2232",
        "TC-2233",
        "TC-2234",
        "TC-2235",
        "TC-2236",
        "TC-2237",
        "TC-2238",
        "FR-144-AC-44",
        "FR-144-AC-45",
        "FR-144-AC-46",
        "FR-050-AC-29",
        "FR-050-AC-30",
        "FR-050-AC-31",
        "FR-050-AC-32",
        "FR-050-AC-33",
        "FR-144-AC-47",
        "FR-146-AC-2",
        "FR-146-AC-29",
        "FR-146-AC-30",
        "FR-146-AC-31",
        "FR-146-AC-32",
        "FR-146-AC-33",
        "TC-2181",
        "TC-2182",
        "FR-144-AC-31",
        "FR-144-AC-32",
        "FR-144-AC-33",
        "FR-144-AC-34",
        "FR-144-AC-35"
    )]
    fn independent_type_script_admission_matches_the_published_corpus() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let manifest =
            parse(include_str!("../../../../conformance/corpus.json")).expect("corpus manifest");
        let core = parse(CORE).expect("core base");
        let package = parse(include_str!(
            "../../../../conformance/bases/package-2-0.json"
        ))
        .expect("package base");
        let minimal = parse(include_str!(
            "../../../../conformance/bases/minimal-2-0.json"
        ))
        .expect("minimal base");
        let mut checked = 0;
        let mut differences = Vec::new();
        for entry in crate::array(&manifest, "cases") {
            let path = entry.get("path").and_then(|value| value.as_str()).unwrap();
            let document = fs::read_to_string(root.join(path))
                .unwrap_or_else(|error| panic!("{path}: {error}"));
            let case = parse(&document).expect("published case JSON");
            let base = match case.get("base").and_then(|value| value.as_str()).unwrap() {
                "core-2-0" => &core,
                "package-2-0" => &package,
                "minimal-2-0" => &minimal,
                other => panic!("unexpected published base {other}"),
            };
            let bundle = apply(base, crate::array(&case, "ops")).expect("materialized case bundle");
            let observed = check_document_members(&bundle, &Limits::default()).unwrap();
            let MemberAdmission::Checked {
                diagnostics,
                blocked,
                omitted: 0,
                ..
            } = observed
            else {
                panic!("{path}: {observed:?}");
            };
            let state = if blocked { "invalid" } else { "success" };
            let expected = case.get("expected").unwrap();
            let expected_state = expected
                .get("resultState")
                .and_then(|value| value.as_str())
                .unwrap();
            let want: Vec<_> = crate::array(expected, "diagnostics")
                .iter()
                .map(|row| {
                    (
                        row.get("pointer").unwrap().as_str().unwrap(),
                        row.get("diagnostic")
                            .unwrap()
                            .get("code")
                            .unwrap()
                            .as_str()
                            .unwrap(),
                    )
                })
                .collect();
            let have: Vec<_> = diagnostics
                .iter()
                .map(|finding| (finding.pointer.as_str(), finding.code))
                .collect();
            if state != expected_state || have != want {
                differences.push(format!(
                    "{path}: expected {expected_state} {want:?}, computed {state} {have:?}"
                ));
            }
            checked += 1;
        }
        assert!(checked >= 116, "{checked} conformance cases");
        assert!(differences.is_empty(), "{}", differences.join("\n"));
    }

    /// The `(code, pointer)` pairs the admission reports for `bundle`.
    fn admitted(bundle: &Json) -> Vec<(&'static str, String)> {
        let answer =
            check_document_members(bundle, &Limits::default()).expect("valid bundle schema");
        let MemberAdmission::Checked { diagnostics, .. } = answer else {
            panic!("{answer:?}");
        };
        diagnostics
            .into_iter()
            .map(|row| (row.code, row.pointer))
            .collect()
    }

    /// Every row of the rule table, a schema-valid bundle decided by a rule
    /// outside the schema, gives exactly the sites its derivation states.
    #[test]
    #[trace(
        "TC-2140",
        "TC-2141",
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
    fn admission_reports_the_sites_of_every_rule_row() {
        let table = parse(RULE_TABLE).expect("rule table");
        let rows = crate::array(&table, "rows");
        assert!(rows.len() >= 31, "the table covers every rule");
        let mut wrong = Vec::new();
        for row in rows {
            let id = row.get("id").and_then(Json::as_str).expect("row id");
            let base = match row.get("base").and_then(Json::as_str).expect("base") {
                "core-2-0" => parse(CORE).expect("core base"),
                "package-2-0" => parse(PACKAGE).expect("package base"),
                other => panic!("unknown base {other}"),
            };
            let bundle =
                apply(&base, crate::array(row, "ops")).unwrap_or_else(|e| panic!("{id}: {e:?}"));
            let expected: Vec<&str> = crate::array(row, "sites")
                .iter()
                .map(|site| site.as_str().expect("site"))
                .collect();
            let found = admitted(&bundle);
            let pointers: Vec<&str> = found.iter().map(|(_, pointer)| pointer.as_str()).collect();
            let schema_only = found
                .iter()
                .all(|(code, _)| *code == "agent-ix.semantic-ir.SCHEMA_VIOLATION");
            if pointers != expected || !schema_only {
                wrong.push(format!("{id}: want {expected:?}, got {found:?}"));
            }
        }
        assert!(
            wrong.is_empty(),
            "{} rows differ:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }

    /// A schema site hides every rule outside the schema: a counter of 2^53
    /// beside a site is not reported.
    #[test]
    #[trace("TC-2141", "FR-144-AC-28")]
    fn a_counter_beside_a_schema_site_gives_the_site_alone() {
        let ops = parse(
            r#"[{"op":"replace","path":"/ir/types/9/origin/source/startLine","value":9007199254740992},
                {"op":"replace","path":"/ir/types/8/displayName","value":5}]"#,
        )
        .expect("patch");
        let bundle = apply(&parse(CORE).expect("core base"), ops.as_array().unwrap()).expect("ops");
        let found = admitted(&bundle);
        assert_eq!(
            found,
            [(
                "agent-ix.semantic-ir.SCHEMA_VIOLATION",
                "/ir/types/8/displayName".to_owned()
            )]
        );
    }

    /// The admission decides a constraint on the native clock as the Rust IR
    /// reader does: `min` and `max` take a canonical non-negative rational.
    #[test]
    #[trace("TC-2143", "FR-146-AC-27")]
    fn a_constraint_naming_the_native_clock_is_decided_as_a_clock_bound() {
        const NOT_APPLICABLE: &str = "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE";
        const OUTSIDE_I128: &str = "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128";
        const INVALID_OPERAND: &str = "agent-ix.semantic-ir.INVALID_OPERAND";
        const AT: &str = "/ir/types/8/constraints/0";
        type Row<'a> = (&'a str, &'a str, &'a str, Option<(&'a str, &'a str)>);
        let table: [Row; 9] = [
            ("a whole bound", "max", r#""3""#, None),
            ("a fractional bound", "min", r#""3/2""#, None),
            ("zero", "min", r#""0""#, None),
            (
                "a keyword that states no bound",
                "minLength",
                "1",
                Some((NOT_APPLICABLE, "/keyword")),
            ),
            (
                "a negative bound",
                "max",
                r#""-1""#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "an unreduced bound",
                "max",
                r#""2/4""#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "a JSON number",
                "max",
                "3",
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "a zero numerator over a denominator",
                "min",
                r#""0/5""#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "a bound past i128",
                "max",
                r#""170141183460469231731687303715884105728""#,
                Some((OUTSIDE_I128, "/operands/value")),
            ),
        ];
        let base = parse(CORE).expect("published base bundle");
        for (name, keyword, operand, expected) in table {
            let ops = parse(&format!(
                r#"[{{"op":"add","path":"/ir/types/8/constraints","value":[{{"identity":"ix://agent-ix/conformance/constraint/probe","keyword":"{keyword}","appliesTo":"ix://filament/native/Clock","operands":{{"value":{operand}}},"diagnosticCode":"agent-ix.conformance.PROBE","origin":{{"source":{{"sourceIdentity":"ix://agent-ix/filament-core-data/source/typespec","path":"model/node.tsp","startLine":7,"startColumn":3}}}}}}]}}]"#
            ))
            .expect("patch");
            let bundle = apply(&base, ops.as_array().unwrap()).expect("case materializes");
            let found = admitted(&bundle);
            let expected: Vec<(&str, String)> = expected
                .map(|(code, suffix)| (code, format!("{AT}{suffix}")))
                .into_iter()
                .collect();
            assert_eq!(found, expected, "{name}");
        }
    }

    /// The native clock is admitted as a field type, an alias target, a
    /// reference target and an operation result type; a constraint on an alias
    /// that reaches it is decided as a clock bound; and a clock member's own
    /// constraints are refused at the list, whatever they hold.
    #[test]
    #[trace("TC-2143", "FR-146-AC-26", "FR-146-AC-27", "FR-146-AC-28")]
    fn the_native_clock_is_admitted_where_the_contract_places_it() {
        const NOT_APPLICABLE: &str = "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE";
        const INVALID_OPERAND: &str = "agent-ix.semantic-ir.INVALID_OPERAND";
        const MEMBER: &str = "agent-ix.semantic-ir.INVALID_CLOCK_MEMBER";
        const ORIGIN: &str = r#"{"source":{"sourceIdentity":"ix://agent-ix/filament-core-data/source/typespec","path":"model/node.tsp","startLine":7,"startColumn":3}}"#;
        let alias = |kind: &str, target: &str| {
            format!(
                r#"{{"op":"add","path":"/ir/types/-","value":{{"identity":"ix://agent-ix/conformance/Probe","displayName":"Probe","kind":"{kind}","roles":[],"origin":{ORIGIN},"constraints":[],"extensions":[],"unknownPolicy":"reject","target":"{target}"}}}}"#
            )
        };
        let on_alias = |keyword: &str, operand: &str| {
            format!(
                r#"{},{{"op":"add","path":"/ir/types/8/constraints","value":[{{"identity":"ix://agent-ix/conformance/constraint/probe","keyword":"{keyword}","appliesTo":"ix://agent-ix/conformance/Probe","operands":{{"value":{operand}}},"diagnosticCode":"agent-ix.conformance.PROBE","origin":{ORIGIN}}}]}}"#,
                alias("alias", "ix://filament/native/Clock")
            )
        };
        let own = |operand: &str| {
            format!(
                r#"{{"op":"replace","path":"/ir/types/8/fields/1/typeRef","value":"ix://filament/native/Clock"}},{{"op":"replace","path":"/ir/types/8/fields/1/nullable","value":false}},{{"op":"add","path":"/ir/types/8/fields/1/constraints","value":[{{"identity":"ix://agent-ix/conformance/constraint/own","keyword":"max","appliesTo":"ix://agent-ix/conformance/Node/label","operands":{{"value":{operand}}},"diagnosticCode":"agent-ix.conformance.OWN","origin":{ORIGIN}}}]}}"#
            )
        };
        // (name, patch operations, expected (code, pointer))
        type Row<'a> = (&'a str, String, Vec<(&'a str, &'a str)>);
        let table: Vec<Row> = vec![
            ("an alias target", alias("alias", "ix://filament/native/Clock"), vec![]),
            ("a reference target", alias("reference", "ix://filament/native/Clock"), vec![]),
            (
                "a field type",
                r#"{"op":"replace","path":"/ir/types/8/fields/1/typeRef","value":"ix://filament/native/Clock"},{"op":"replace","path":"/ir/types/8/fields/1/nullable","value":false}"#.to_owned(),
                vec![],
            ),
            (
                "a result type",
                r#"{"op":"replace","path":"/ir/types/9/operations/0/returns/typeRef","value":"ix://filament/native/Clock"}"#.to_owned(),
                vec![],
            ),
            ("a bound on an alias", on_alias("max", r#""3/2""#), vec![]),
            (
                "a length keyword on an alias",
                on_alias("minLength", "1"),
                vec![(NOT_APPLICABLE, "/ir/types/8/constraints/0/keyword")],
            ),
            (
                "an unreduced bound on an alias",
                on_alias("max", r#""2/4""#),
                vec![(INVALID_OPERAND, "/ir/types/8/constraints/0/operands/value")],
            ),
            (
                "a valid constraint in a clock member's own list",
                own(r#""3/2""#),
                vec![(MEMBER, "/ir/types/8/fields/1/constraints")],
            ),
            (
                "an invalid constraint in a clock member's own list",
                own(r#""2/4""#),
                vec![(MEMBER, "/ir/types/8/fields/1/constraints")],
            ),
        ];
        let base = parse(CORE).expect("published base bundle");
        for (name, ops, expected) in table {
            let ops = parse(&format!("[{ops}]")).expect("patch");
            let bundle = apply(&base, ops.as_array().unwrap()).expect("case materializes");
            let found = admitted(&bundle);
            let expected: Vec<(&str, String)> = expected
                .into_iter()
                .map(|(code, pointer)| (code, pointer.to_owned()))
                .collect();
            assert_eq!(found, expected, "{name}");
        }
    }

    /// A decimal bound and each `enumValues` item is spelled for the subject's
    /// scalar and, for a decimal, its policy.
    #[test]
    #[trace("TC-2144", "TC-2145", "FR-144-AC-29", "FR-144-AC-30")]
    fn a_decimal_bound_and_each_enumerated_value_is_decided_against_the_subject() {
        const INVALID_OPERAND: &str = "agent-ix.semantic-ir.INVALID_OPERAND";
        const OUTSIDE_I128: &str = "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128";
        const OWN: &str = "/ir/types/8/fields/1";
        // (name, native type, keyword, operands, expected (code, pointer suffix))
        type Row<'a> = (
            &'a str,
            &'a str,
            &'a str,
            &'a str,
            Option<(&'a str, &'a str)>,
        );
        let table: [Row; 17] = [
            (
                "a bound within the policy",
                "Decimal",
                "min",
                r#"{"value":"12345678.99"}"#,
                None,
            ),
            (
                "a bound with too many fraction digits",
                "Decimal",
                "min",
                r#"{"value":"1.234"}"#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "a bound with too many integer digits",
                "Decimal",
                "max",
                r#"{"value":"123456789"}"#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "an integer bound past i128",
                "Integer",
                "min",
                r#"{"value":"170141183460469231731687303715884105728"}"#,
                Some((OUTSIDE_I128, "/operands/value")),
            ),
            (
                "a non-canonical integer bound",
                "Integer",
                "max",
                r#"{"value":"01"}"#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "a bound that is a JSON number",
                "Decimal",
                "max",
                r#"{"value":1.5}"#,
                Some((INVALID_OPERAND, "/operands/value")),
            ),
            (
                "decimal items within the policy",
                "Decimal",
                "enumValues",
                r#"{"values":["1.5","-2"]}"#,
                None,
            ),
            (
                "a decimal item with too many fraction digits",
                "Decimal",
                "enumValues",
                r#"{"values":["1.5","1.234"]}"#,
                Some((INVALID_OPERAND, "/operands/values/1")),
            ),
            (
                "a decimal item that is a JSON number",
                "Decimal",
                "enumValues",
                r#"{"values":[1.5]}"#,
                Some((INVALID_OPERAND, "/operands/values/0")),
            ),
            (
                "canonical integer items",
                "Integer",
                "enumValues",
                r#"{"values":["0","-7"]}"#,
                None,
            ),
            (
                "a non-canonical integer item",
                "Integer",
                "enumValues",
                r#"{"values":["1","01"]}"#,
                Some((INVALID_OPERAND, "/operands/values/1")),
            ),
            (
                "an integer item that is a JSON number",
                "Integer",
                "enumValues",
                r#"{"values":[3]}"#,
                Some((INVALID_OPERAND, "/operands/values/0")),
            ),
            (
                "an integer item past i128",
                "Integer",
                "enumValues",
                r#"{"values":["170141183460469231731687303715884105728"]}"#,
                Some((OUTSIDE_I128, "/operands/values/0")),
            ),
            (
                "exact float32 items",
                "Float32",
                "enumValues",
                r#"{"values":[0.5,2]}"#,
                None,
            ),
            (
                "a float32 item that is not a binary32 value",
                "Float32",
                "enumValues",
                r#"{"values":[0.5,0.1]}"#,
                Some((INVALID_OPERAND, "/operands/values/1")),
            ),
            (
                "a float64 item that is a string",
                "Float64",
                "enumValues",
                r#"{"values":["1"]}"#,
                Some((INVALID_OPERAND, "/operands/values/0")),
            ),
            (
                "finite float64 items",
                "Float64",
                "enumValues",
                r#"{"values":[0.1,1e300]}"#,
                None,
            ),
        ];
        let base = parse(CORE).expect("published base bundle");
        for (name, native, keyword, operands, expected) in table {
            let decimal = if native == "Decimal" {
                r#",{"op":"add","path":"/ir/types/8/fields/1/decimal","value":{"precision":10,"scale":2}}"#
            } else {
                ""
            };
            let ops = parse(&format!(
                r#"[{{"op":"replace","path":"/ir/types/8/fields/1/typeRef","value":"ix://filament/native/{native}"}}{decimal},{{"op":"add","path":"/ir/types/8/fields/1/constraints","value":[{{"identity":"ix://agent-ix/conformance/constraint/probe","keyword":"{keyword}","appliesTo":"ix://agent-ix/conformance/Node/label","operands":{operands},"diagnosticCode":"agent-ix.conformance.PROBE","origin":{{"source":{{"sourceIdentity":"ix://agent-ix/filament-core-data/source/typespec","path":"model/node.tsp","startLine":7,"startColumn":3}}}}}}]}}]"#
            ))
            .expect("patch");
            let bundle = apply(&base, ops.as_array().unwrap()).expect("case materializes");
            let found = admitted(&bundle);
            let expected: Vec<(&str, String)> = expected
                .map(|(code, suffix)| (code, format!("{OWN}/constraints/0{suffix}")))
                .into_iter()
                .collect();
            assert_eq!(found, expected, "{name}");
        }
    }

    /// Each map-type vector of the shared fixture draws `INVALID_MAP_KEY` and
    /// `UNRESOLVED_MAP_KEY` at the map's `keys` from the admission exactly where
    /// the Rust IR reader does, and from no other vector.
    #[test]
    #[trace("TC-2223", "TC-2239", "FR-068-AC-55", "FR-068-AC-57")]
    fn the_admission_refuses_a_map_key_that_is_no_scalar_key_type() {
        const MAP_KEY_CODES: [&str; 2] = [
            "agent-ix.semantic-ir.INVALID_MAP_KEY",
            "agent-ix.semantic-ir.UNRESOLVED_MAP_KEY",
        ];
        let base = parse(include_str!(
            "../../../../fixtures/semantic/v1/map-keys-bound/map-keys-bound.json"
        ))
        .expect("map base");
        let table = parse(include_str!(
            "../../../../fixtures/semantic/v1/map-keys-bound/cases.json"
        ))
        .expect("map vectors");
        let text = |value: &str| Json::Str(value.to_owned());
        let op = |name: &str, path: &str, value: Option<Json>| {
            let mut members = vec![
                ("op".to_owned(), text(name)),
                ("path".to_owned(), text(&format!("/ir{path}"))),
            ];
            members.extend(value.map(|value| ("value".to_owned(), value)));
            Json::Object(members)
        };
        let mut refused = 0;
        for case in crate::array(&table, "cases") {
            let id = case.get("id").and_then(Json::as_str).expect("id");
            let mut ops = Vec::new();
            for pair in crate::array(case, "set") {
                let path = pair.at(0).and_then(Json::as_str).expect("path");
                ops.push(op("add", path, pair.at(1).cloned()));
            }
            for path in crate::array(case, "remove") {
                ops.push(op("remove", path.as_str().expect("path"), None));
            }
            let bundle = apply(&Json::Object(vec![("ir".to_owned(), base.clone())]), &ops)
                .expect("vector materializes");
            let MemberAdmission::Checked { diagnostics, .. } =
                check_document_members(&bundle, &Limits::default()).unwrap()
            else {
                panic!("{id}: not checked");
            };
            let found: Vec<_> = diagnostics
                .iter()
                .filter(|finding| MAP_KEY_CODES.contains(&finding.code))
                .map(|finding| finding.pointer.as_str())
                .collect();
            let expected: Vec<_> = crate::array(case, "rust")
                .iter()
                .filter(|row| {
                    row.get("code")
                        .and_then(Json::as_str)
                        .is_some_and(|code| MAP_KEY_CODES.contains(&code))
                })
                .map(|row| row.get("pointer").and_then(Json::as_str).expect("pointer"))
                .collect();
            assert_eq!(found, expected, "{id}");
            refused += expected.len();
        }
        assert!(refused > 0);
    }

    /// A tuple position `typeRef` starts a decimal walk: one naming the native
    /// decimal with no policy is missing a policy, and one naming an alias that
    /// carries a policy over a decimal scalar that carries one is a conflict at the
    /// nearer node. The conflict is built from two nodes only the position
    /// reaches, so no other position or field of the document is judged by it.
    #[test]
    #[trace("TC-2238", "TC-2279", "FR-144-AC-47")]
    fn a_tuple_position_starts_a_decimal_walk() {
        let case = parse(include_str!(
            "../../../../conformance/cases/union/UNION-013.json"
        ))
        .expect("tuple case");
        let mut ops = crate::array(&case, "ops").to_vec();
        let base = parse(CORE).expect("core base");
        let missing = apply(&base, &ops).expect("case ops");
        assert_eq!(
            admitted(&missing),
            [(
                "agent-ix.semantic-ir.DECIMAL_POLICY_MISSING",
                "/ir/types/10/positions/0/typeRef".to_owned()
            )]
        );
        let more = parse(
            r#"[{"op":"add","path":"/ir/types/-","value":{"displayName":"Dec","roles":[],"origin":{"source":{"sourceIdentity":"ix://agent-ix/filament-core-data/source/typespec","path":"model/extra.tsp","startLine":200,"startColumn":1}},
                  "constraints":[],"extensions":[],"unknownPolicy":"reject",
                  "identity":"ix://agent-ix/conformance/Dec","kind":"scalar","scalar":"decimal",
                  "decimal":{"precision":5,"scale":0}}},
                {"op":"add","path":"/ir/types/-","value":{"displayName":"DecAlias","roles":[],"origin":{"source":{"sourceIdentity":"ix://agent-ix/filament-core-data/source/typespec","path":"model/extra.tsp","startLine":210,"startColumn":1}},
                  "constraints":[],"extensions":[],"unknownPolicy":"reject",
                  "identity":"ix://agent-ix/conformance/DecAlias","kind":"alias",
                  "target":"ix://agent-ix/conformance/Dec","decimal":{"precision":10,"scale":2}}},
                {"op":"add","path":"/ir/types/10/positions/0/typeRef","value":"ix://agent-ix/conformance/DecAlias"}]"#,
        )
        .expect("conflict ops");
        ops.extend(more.as_array().expect("array").iter().cloned());
        let conflict = apply(&base, &ops).expect("conflict ops apply");
        let want = [(
            "agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT",
            "/ir/types/12/decimal".to_owned(),
        )];
        assert_eq!(admitted(&conflict), want);
        let reader: Vec<_> = agent_ix_semantic_ir::decide(&conflict)
            .diagnostics
            .into_iter()
            .map(|row| (row.code, row.pointer))
            .collect();
        assert_eq!(reader, want, "the Rust IR reader on the same document");
    }

    /// The settled cases: map `unique`, a decimal policy whose walk reaches no
    /// decimal, a unit through a broken alias, option `inner`, map keys, element and
    /// payload types and defaults each give the admission the diagnostics the case
    /// states, the ones the Rust IR reader and the oracle give.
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
        "FR-148-AC-13"
    )]
    fn the_admission_gives_each_settled_case_its_authored_diagnostics() {
        let base = parse(CORE).expect("core base");
        let cases: [&str; 41] = [
            include_str!("../../../../conformance/cases/constraint/CONS-062.json"),
            include_str!("../../../../conformance/cases/constraint/CONS-063.json"),
            include_str!("../../../../conformance/cases/constraint/CONS-064.json"),
            include_str!("../../../../conformance/cases/scalar/SCAL-017.json"),
            include_str!("../../../../conformance/cases/scalar/SCAL-018.json"),
            include_str!("../../../../conformance/cases/scalar/SCAL-019.json"),
            include_str!("../../../../conformance/cases/scalar/SCAL-020.json"),
            include_str!("../../../../conformance/cases/scalar/SCAL-021.json"),
            include_str!("../../../../conformance/cases/operation/OP-020.json"),
            include_str!("../../../../conformance/cases/operation/OP-021.json"),
            include_str!("../../../../conformance/cases/alias/ALIAS-020.json"),
            include_str!("../../../../conformance/cases/alias/ALIAS-021.json"),
            include_str!("../../../../conformance/cases/alias/ALIAS-022.json"),
            include_str!("../../../../conformance/cases/sequence-map/SEQMAP-016.json"),
            include_str!("../../../../conformance/cases/sequence-map/SEQMAP-017.json"),
            include_str!("../../../../conformance/cases/sequence-map/SEQMAP-018.json"),
            include_str!("../../../../conformance/cases/sequence-map/SEQMAP-019.json"),
            include_str!("../../../../conformance/cases/sequence-map/SEQMAP-020.json"),
            include_str!("../../../../conformance/cases/sequence-map/SEQMAP-021.json"),
            include_str!("../../../../conformance/cases/sequence-map/SEQMAP-022.json"),
            include_str!("../../../../conformance/cases/sequence-map/SEQMAP-023.json"),
            include_str!("../../../../conformance/cases/union/UNION-014.json"),
            include_str!("../../../../conformance/cases/union/UNION-015.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-011.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-012.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-013.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-014.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-015.json"),
            include_str!("../../../../conformance/cases/alias/ALIAS-023.json"),
            include_str!("../../../../conformance/cases/scalar/SCAL-022.json"),
            include_str!("../../../../conformance/cases/scalar/SCAL-023.json"),
            include_str!("../../../../conformance/cases/scalar/SCAL-024.json"),
            include_str!("../../../../conformance/cases/union/UNION-016.json"),
            include_str!("../../../../conformance/cases/union/UNION-017.json"),
            include_str!("../../../../conformance/cases/union/UNION-018.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-016.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-017.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-018.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-019.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-020.json"),
            include_str!("../../../../conformance/cases/field-default/DEF-021.json"),
        ];
        for text in cases {
            let case = parse(text).expect("case");
            let id = case.get("id").and_then(Json::as_str).expect("id");
            let bundle = apply(&base, crate::array(&case, "ops")).expect("case materializes");
            let mut found: Vec<(String, String)> = admitted(&bundle)
                .into_iter()
                .map(|(code, pointer)| (pointer, code.to_owned()))
                .collect();
            let mut wanted: Vec<(String, String)> =
                crate::array(case.get("expected").expect("expected"), "diagnostics")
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
}
