//! The compatibility classifier, over the IR surface only.
//!
//! `contracts-v1.md` fixes the vocabulary — "Reports classify patch, additive,
//! conditional, breaking, unknown, and invalid changes" — and the tie-break:
//! "Cross-target disagreement produces the most restrictive result".
//! `spec/functional/FR-036` states the corpus's declared restrictiveness order,
//! most restrictive first: `invalid`, `breaking`, `unknown`, `conditional`,
//! `additive`, `patch`.
//!
//! The classifier reads the IR surface and nothing else:
//! `compatibility-report.schema.json` and FR-025 stay the authority for the
//! profile, mapping, representation, generated-target, and consumer-evidence
//! surfaces.

use ix_trace_rs::implements;

use crate::json::{to_canonical_string, Json};
use crate::rules::Document;

mod domain;
pub use domain::{
    alias_domain_change, bounded_domain_change, constraint_keyword_changed,
    referenced_bounds_change,
};

/// One of the six dispositions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Classification {
    /// No change a rule models, and nothing unclassifiable.
    Patch,
    /// A change every consumer tolerates.
    Additive,
    /// A change whose disposition depends on consumer policy.
    Conditional,
    /// A change no rule models.
    Unknown,
    /// A change that breaks a consumer.
    Breaking,
    /// A pair at least one document of which is invalid.
    Invalid,
}

impl Classification {
    /// The wire name.
    pub fn as_str(self) -> &'static str {
        match self {
            Classification::Patch => "patch",
            Classification::Additive => "additive",
            Classification::Conditional => "conditional",
            Classification::Unknown => "unknown",
            Classification::Breaking => "breaking",
            Classification::Invalid => "invalid",
        }
    }
}

struct Report {
    worst: Classification,
}

impl Report {
    fn note(&mut self, classification: Classification) {
        if classification > self.worst {
            self.worst = classification;
        }
    }
}

/// Classifies a before/after pair of input bundles.
///
/// `before_valid` and `after_valid` are the verdicts of the document layer:
/// "a pair is classified only when both documents are valid".
pub fn classify(
    before: &Json,
    after: &Json,
    before_valid: bool,
    after_valid: bool,
) -> Classification {
    if !before_valid || !after_valid {
        return Classification::Invalid;
    }
    let (before_doc, after_doc) = match (Document::read(before), Document::read(after)) {
        (Some(before_doc), Some(after_doc)) => (before_doc, after_doc),
        _ => return Classification::Invalid,
    };
    let mut report = Report {
        worst: Classification::Patch,
    };

    // fcd#179: contract 2.0.0 is the only one, so no contract-version move
    // between two valid documents can occur any more; kept as a general,
    // conditional default rather than special-cased, since a future contract
    // revision is not this ticket's to predict.
    if before_doc.ir.get("contractVersion") != after_doc.ir.get("contractVersion") {
        report.note(Classification::Conditional);
    }

    compare_extensions(&before_doc, &after_doc, &mut report);

    let accepts_unknown_members = after
        .get("consumerPolicy")
        .and_then(|policy| policy.get("unknownExtensions"))
        .and_then(Json::as_str)
        .is_some_and(|policy| matches!(policy, "preserve" | "surface"));
    for definition in before_doc.types {
        let identity = match definition.get("identity").and_then(Json::as_str) {
            Some(identity) => identity,
            None => continue,
        };
        match after_doc.type_of(identity) {
            None => report.note(Classification::Breaking),
            Some(later) => compare_type(
                &before_doc,
                definition,
                &after_doc,
                later,
                accepts_unknown_members,
                &mut report,
            ),
        }
    }
    report.worst
}

fn compare_extensions(before: &Document<'_>, after: &Document<'_>, report: &mut Report) {
    let empty: &[Json] = &[];
    let earlier = before
        .ir
        .get("extensions")
        .and_then(Json::as_array)
        .unwrap_or(empty);
    let later = after
        .ir
        .get("extensions")
        .and_then(Json::as_array)
        .unwrap_or(empty);
    let key = |extension: &Json| {
        extension
            .get("identity")
            .and_then(Json::as_str)
            .unwrap_or("")
            .to_string()
    };
    for extension in earlier {
        let identity = key(extension);
        match later.iter().find(|other| key(other) == identity) {
            None => report.note(Classification::Breaking),
            Some(other) => {
                let was_required = extension.get("required").and_then(Json::as_bool) == Some(true);
                let is_required = other.get("required").and_then(Json::as_bool) == Some(true);
                if !was_required && is_required {
                    report.note(Classification::Breaking);
                } else if was_required && !is_required {
                    report.note(Classification::Additive);
                } else if to_canonical_string(extension) != to_canonical_string(other) {
                    report.note(Classification::Conditional);
                }
            }
        }
    }
    for extension in later {
        let identity = key(extension);
        if earlier.iter().any(|other| key(other) == identity) {
            continue;
        }
        // "Required additions ... are breaking. Optional additions are additive
        // only when every target and known consumer preserves, ignores, or
        // surfaces them as declared."
        if extension.get("required").and_then(Json::as_bool) == Some(true) {
            report.note(Classification::Breaking);
        } else {
            report.note(Classification::Additive);
        }
    }
}

#[implements("FR-051-AC-41", "FR-051-AC-43")]
fn compare_type(
    before: &Document<'_>,
    earlier: &Json,
    after: &Document<'_>,
    later: &Json,
    accepts_unknown_members: bool,
    report: &mut Report,
) {
    for member in ["kind", "scalar", "stateField"] {
        if earlier.get(member) != later.get(member) {
            report.note(Classification::Breaking);
        }
    }
    for member in ["target", "items", "values"] {
        let earlier_ref = earlier.get(member).and_then(Json::as_str);
        let later_ref = later.get(member).and_then(Json::as_str);
        if earlier_ref.is_none() && later_ref.is_none() {
            continue;
        }
        if member == "target"
            && earlier.get("kind").and_then(Json::as_str) == Some("reference")
            && earlier_ref != later_ref
        {
            report.note(Classification::Breaking);
            continue;
        }
        report.note(compare_reference(
            before,
            earlier_ref,
            after,
            later_ref,
            &[],
            &[],
        ));
    }
    let old_policy = earlier.get("unknownPolicy").and_then(Json::as_str);
    let new_policy = later.get("unknownPolicy").and_then(Json::as_str);
    if old_policy != new_policy {
        report.note(if new_policy == Some("reject") {
            Classification::Breaking
        } else {
            Classification::Conditional
        });
    }

    compare_constraints(before, earlier, after, later, report);
    compare_fields(before, earlier, after, later, report);
    compare_variants(
        before,
        earlier,
        after,
        later,
        accepts_unknown_members,
        report,
    );
    compare_positions(before, earlier, after, later, report);
    compare_relationships(earlier, later, report);
    compare_operations(before, earlier, after, later, report);
    compare_clauses(earlier, later, report);
}

fn compare_reference<'a>(
    before: &Document<'a>,
    earlier: Option<&'a str>,
    after: &Document<'a>,
    later: Option<&'a str>,
    before_constraints: &[&'a Json],
    after_constraints: &[&'a Json],
) -> Classification {
    if earlier == later {
        return Classification::Patch;
    }
    match (earlier, later) {
        (Some(earlier), Some(later)) => alias_domain_change(
            earlier,
            later,
            |id| before.type_of(id),
            |id| after.type_of(id),
            before_constraints,
            after_constraints,
        )
        .unwrap_or(Classification::Breaking),
        _ => Classification::Breaking,
    }
}

fn members<'a>(node: &'a Json, name: &str) -> &'a [Json] {
    node.get(name).and_then(Json::as_array).unwrap_or(&[])
}

fn identity_of(node: &Json) -> &str {
    node.get("identity").and_then(Json::as_str).unwrap_or("")
}

#[implements("FR-051-AC-44")]
fn compare_constraints(
    before_doc: &Document<'_>,
    earlier: &Json,
    after_doc: &Document<'_>,
    later: &Json,
    report: &mut Report,
) {
    let before = members(earlier, "constraints");
    let after = members(later, "constraints");
    if constraint_keyword_changed(before, after) {
        report.note(Classification::Breaking);
        return;
    }
    if before != after {
        if let Some(disposition) = referenced_bounds_change(
            identity_of(earlier),
            identity_of(later),
            |id| before_doc.type_of(id),
            |id| after_doc.type_of(id),
            &[],
            &[],
        ) {
            report.note(disposition);
            return;
        }
    }
    for constraint in before {
        let identity = identity_of(constraint);
        match after.iter().find(|other| identity_of(other) == identity) {
            // "a constraint relaxation as additive"
            None => report.note(Classification::Additive),
            Some(other) => {
                if to_canonical_string(constraint) == to_canonical_string(other) {
                    continue;
                }
                report.note(operand_move(constraint, other));
            }
        }
    }
    for constraint in after {
        let identity = identity_of(constraint);
        if !before.iter().any(|other| identity_of(other) == identity) {
            // "a constraint tightening ... as conditional"
            report.note(Classification::Conditional);
        }
    }
}

/// A constraint operand read as a number: a JSON number, or a canonical
/// decimal string on an integer bound, exact past 2^53.
#[derive(Clone, Copy)]
enum Bound {
    Integer(i128),
    Float(f64),
}

impl Bound {
    fn of(value: &Json) -> Option<Self> {
        if let Some(text) = value.as_str() {
            let digits = text.strip_prefix('-').unwrap_or(text);
            let canonical = match digits.as_bytes() {
                [b'0'] => !text.starts_with('-'),
                [first, rest @ ..] => {
                    (b'1'..=b'9').contains(first) && rest.iter().all(u8::is_ascii_digit)
                }
                [] => false,
            };
            return canonical
                .then(|| text.parse().ok())
                .flatten()
                .map(Self::Integer);
        }
        value
            .as_i64()
            .map(|number| Self::Integer(i128::from(number)))
            .or_else(|| value.as_f64().map(Self::Float))
    }

    fn float(self) -> f64 {
        match self {
            Self::Integer(number) => number as f64,
            Self::Float(number) => number,
        }
    }

    /// Whether `self` is greater than `other`.
    fn exceeds(self, other: Self) -> bool {
        match (self, other) {
            (Self::Integer(left), Self::Integer(right)) => left > right,
            _ => self.float() > other.float(),
        }
    }
}

fn operand_move(earlier: &Json, later: &Json) -> Classification {
    let keyword = earlier.get("keyword").and_then(Json::as_str).unwrap_or("");
    if later.get("keyword").and_then(Json::as_str) != Some(keyword) {
        return Classification::Conditional;
    }
    let operand = |constraint: &Json| {
        constraint
            .get("operands")
            .and_then(|operands| operands.get("value"))
            .and_then(Bound::of)
    };
    let (before, after) = match (operand(earlier), operand(later)) {
        (Some(before), Some(after)) => (before, after),
        _ => return Classification::Conditional,
    };
    let tightening = match keyword {
        "min" | "minLength" | "exclusiveMin" => after.exceeds(before),
        "max" | "maxLength" | "exclusiveMax" => before.exceeds(after),
        _ => return Classification::Conditional,
    };
    if tightening {
        Classification::Conditional
    } else {
        Classification::Additive
    }
}

/// The effective multiplicity of a field: the declared one, or the one
/// FR-027-CON-1 derives from `presence` when none is declared.
fn effective_multiplicity(field: &Json) -> (i64, Option<i64>, bool, bool) {
    match field.get("multiplicity") {
        Some(multiplicity) if multiplicity.as_object().is_some() => (
            multiplicity
                .get("lower")
                .and_then(Json::as_i64)
                .unwrap_or(0),
            multiplicity.get("upper").and_then(Json::as_i64),
            multiplicity.get("ordered").and_then(Json::as_bool) == Some(true),
            multiplicity.get("unique").and_then(Json::as_bool) == Some(true),
        ),
        _ => {
            let lower = if field.get("presence").and_then(Json::as_str) == Some("required") {
                1
            } else {
                0
            };
            (lower, Some(1), false, false)
        }
    }
}

#[implements("FR-059-AC-5")]
fn compare_fields(
    before_doc: &Document<'_>,
    earlier: &Json,
    after_doc: &Document<'_>,
    later: &Json,
    report: &mut Report,
) {
    let before = members(earlier, "fields");
    let after = members(later, "fields");
    for field in before {
        let identity = identity_of(field);
        match after.iter().find(|other| identity_of(other) == identity) {
            // "any removal ... [is] breaking"
            None => report.note(Classification::Breaking),
            Some(other) => compare_field(before_doc, field, after_doc, other, report),
        }
    }
    for field in after {
        let identity = identity_of(field);
        if before.iter().any(|other| identity_of(other) == identity) {
            continue;
        }
        if field.get("presence").and_then(Json::as_str) == Some("required") {
            report.note(Classification::Breaking);
        } else {
            report.note(Classification::Conditional);
        }
    }
}

fn compare_field(
    before_doc: &Document<'_>,
    earlier: &Json,
    after_doc: &Document<'_>,
    later: &Json,
    report: &mut Report,
) {
    if earlier.get("name") != later.get("name") {
        report.note(Classification::Breaking);
    }
    let old_ref = earlier.get("typeRef").and_then(Json::as_str);
    let new_ref = later.get("typeRef").and_then(Json::as_str);
    let old_local = members(earlier, "constraints");
    let new_local = members(later, "constraints");
    let old_bounds: Vec<_> = old_local.iter().collect();
    let new_bounds: Vec<_> = new_local.iter().collect();
    report.note(compare_reference(
        before_doc,
        old_ref,
        after_doc,
        new_ref,
        &old_bounds,
        &new_bounds,
    ));
    if constraint_keyword_changed(old_local, new_local) {
        report.note(Classification::Breaking);
    } else if old_local != new_local {
        let bounds = old_ref.zip(new_ref).and_then(|(old, new)| {
            referenced_bounds_change(
                old,
                new,
                |id| before_doc.type_of(id),
                |id| after_doc.type_of(id),
                &old_bounds,
                &new_bounds,
            )
        });
        report.note(bounds.unwrap_or(Classification::Conditional));
    }
    if earlier
        .get("nullable")
        .and_then(Json::as_bool)
        .unwrap_or(false)
        != later
            .get("nullable")
            .and_then(Json::as_bool)
            .unwrap_or(false)
    {
        report.note(Classification::Breaking);
    }
    // "a `unit`, `ordered`, or `unique` change as breaking" (FR-027).
    if earlier.get("unit").and_then(Json::as_str) != later.get("unit").and_then(Json::as_str) {
        report.note(Classification::Breaking);
    }
    let (before_lower, before_upper, before_ordered, before_unique) =
        effective_multiplicity(earlier);
    let (after_lower, after_upper, after_ordered, after_unique) = effective_multiplicity(later);
    if before_ordered != after_ordered || before_unique != after_unique {
        report.note(Classification::Breaking);
    }
    let narrowed = after_lower > before_lower
        || match (before_upper, after_upper) {
            (None, Some(_)) => true,
            (Some(before), Some(after)) => after < before,
            _ => false,
        };
    let widened = after_lower < before_lower
        || match (before_upper, after_upper) {
            (Some(_), None) => true,
            (Some(before), Some(after)) => after > before,
            _ => false,
        };
    if narrowed {
        report.note(Classification::Breaking);
    } else if widened {
        report.note(Classification::Additive);
    }
    if earlier.get("defaultKind") != later.get("defaultKind")
        || earlier.get("defaultValue") != later.get("defaultValue")
    {
        report.note(Classification::Conditional);
    }
}

#[implements("FR-059-AC-5")]
fn compare_variants(
    before_doc: &Document<'_>,
    earlier: &Json,
    after_doc: &Document<'_>,
    later: &Json,
    accepts_unknown_members: bool,
    report: &mut Report,
) {
    let before = members(earlier, "variants");
    let after = members(later, "variants");
    for variant in before {
        let identity = identity_of(variant);
        match after.iter().find(|other| identity_of(other) == identity) {
            None => report.note(Classification::Breaking),
            Some(other) => {
                if variant.get("name") != other.get("name") {
                    report.note(Classification::Breaking);
                }
                report.note(compare_reference(
                    before_doc,
                    variant.get("payloadType").and_then(Json::as_str),
                    after_doc,
                    other.get("payloadType").and_then(Json::as_str),
                    &[],
                    &[],
                ));
            }
        }
    }
    for variant in after {
        let identity = identity_of(variant);
        if !before.iter().any(|other| identity_of(other) == identity) {
            report.note(if accepts_unknown_members {
                Classification::Additive
            } else {
                Classification::Breaking
            });
        }
    }
}

/// A tuple's positions are an ordered product (FR-147): the shape is the
/// sequence of position identity and resolved type pairs, so any change of
/// the count, an identity or a resolved type is breaking.
fn compare_positions(
    before_doc: &Document<'_>,
    earlier: &Json,
    after_doc: &Document<'_>,
    later: &Json,
    report: &mut Report,
) {
    let before = members(earlier, "positions");
    let after = members(later, "positions");
    if before.len() != after.len() {
        report.note(Classification::Breaking);
    }
    for (earlier_position, later_position) in before.iter().zip(after.iter()) {
        if identity_of(earlier_position) != identity_of(later_position) {
            report.note(Classification::Breaking);
        }
        report.note(compare_reference(
            before_doc,
            earlier_position.get("typeRef").and_then(Json::as_str),
            after_doc,
            later_position.get("typeRef").and_then(Json::as_str),
            &[],
            &[],
        ));
    }
}

fn compare_relationships(earlier: &Json, later: &Json, report: &mut Report) {
    let before = members(earlier, "relationships");
    let after = members(later, "relationships");
    for relationship in before {
        let identity = identity_of(relationship);
        match after.iter().find(|other| identity_of(other) == identity) {
            None => report.note(Classification::Breaking),
            Some(other) => {
                if to_canonical_string(&strip_origin(relationship))
                    != to_canonical_string(&strip_origin(other))
                {
                    report.note(Classification::Breaking);
                }
            }
        }
    }
    for relationship in after {
        let identity = identity_of(relationship);
        if !before.iter().any(|other| identity_of(other) == identity) {
            report.note(Classification::Conditional);
        }
    }
}

#[implements("FR-157-AC-16")]
fn compare_operations(
    before_doc: &Document<'_>,
    earlier: &Json,
    after_doc: &Document<'_>,
    later: &Json,
    report: &mut Report,
) {
    let before = members(earlier, "operations");
    let after = members(later, "operations");
    for operation in before {
        let identity = identity_of(operation);
        match after.iter().find(|other| identity_of(other) == identity) {
            None => report.note(Classification::Breaking),
            Some(other) => {
                let before_params = members(operation, "params");
                let after_params = members(other, "params");
                let signature_changed = before_params.len() != after_params.len()
                    || before_params.iter().zip(after_params.iter()).any(
                        |(earlier_param, later_param)| {
                            let mut probe = Report {
                                worst: Classification::Patch,
                            };
                            compare_field(
                                before_doc,
                                earlier_param,
                                after_doc,
                                later_param,
                                &mut probe,
                            );
                            identity_of(earlier_param) != identity_of(later_param)
                                || probe.worst != Classification::Patch
                        },
                    );
                if signature_changed {
                    report.note(Classification::Breaking);
                }
                if operation.get("name") != other.get("name")
                    || to_canonical_string(operation.get("returns").unwrap_or(&Json::Null))
                        != to_canonical_string(other.get("returns").unwrap_or(&Json::Null))
                    || to_canonical_string(operation.get("fails").unwrap_or(&Json::Null))
                        != to_canonical_string(other.get("fails").unwrap_or(&Json::Null))
                {
                    report.note(Classification::Breaking);
                }
                for binding in ["pre", "post"] {
                    if operation.get(binding) != other.get(binding) {
                        report.note(Classification::Conditional);
                    }
                }
            }
        }
    }
    for operation in after {
        let identity = identity_of(operation);
        if !before.iter().any(|other| identity_of(other) == identity) {
            report.note(Classification::Conditional);
        }
    }
}

/// A clause carries opaque text the IR never parses, so a clause change is a
/// change no rule models: `unknown` rather than a silently-passing `patch`.
fn compare_clauses(earlier: &Json, later: &Json, report: &mut Report) {
    let before = members(earlier, "clauses");
    let after = members(later, "clauses");
    for clause in before {
        let identity = identity_of(clause);
        match after.iter().find(|other| identity_of(other) == identity) {
            None => report.note(Classification::Unknown),
            Some(other) => {
                if to_canonical_string(&strip_origin(clause))
                    != to_canonical_string(&strip_origin(other))
                {
                    report.note(Classification::Unknown);
                }
            }
        }
    }
    for clause in after {
        let identity = identity_of(clause);
        if !before.iter().any(|other| identity_of(other) == identity) {
            report.note(Classification::Unknown);
        }
    }
}

/// A node with its `origin` dropped.
///
/// "Display names, generated identifiers, source paths, documentation,
/// timestamps, and database revisions never substitute for stable semantic
/// identity", so moving a node from a source origin to a generated one is not a
/// contract change.
fn strip_origin(node: &Json) -> Json {
    match node.as_object() {
        Some(members) => Json::Object(
            members
                .iter()
                .filter(|(name, _)| name != "origin")
                .cloned()
                .collect(),
        ),
        None => node.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::{classify, operand_move, Classification};
    use crate::json::parse;

    /// fcd#179 deleted contract 1.1.0 (and 1.0.0); the special-cased "the
    /// 1.1.0-to-2.0.0 uplift is additive" rule this test once asserted went
    /// with it, since no valid document is ever tagged 1.1.0 again. What
    /// remains is the general rule (`spec/functional/FR-051`): a document
    /// declaring types, changed only by a contract-version move, classifies
    /// `conditional` in either direction, never special-cased by the specific
    /// versions involved. Exercised through `classify`'s document-layer
    /// verdicts, a seam that lets this run over a historically-shaped pair
    /// without going through schema validation — so the "before" document
    /// below is a hand-written `1.1.0` literal, not a read of
    /// `config-version-v1-1.json`, which fcd#179 deleted along with every
    /// other document still declaring a deleted contract.
    #[test]
    fn tc_1757_classifies_a_contract_version_move_as_conditional() {
        let v11 = r#"{"contractVersion": "1.1.0", "types": [{"identity": "ix://agent-ix/config-service/type/ConfigOverlay", "kind": "record", "unknownPolicy": "reject", "extensions": []}]}"#;
        let wrap = |text: &str| parse(&format!(r#"{{"ir":{text}}}"#)).expect("a document");
        let before = wrap(v11);
        let after = wrap(&v11.replacen(
            r#""contractVersion": "1.1.0""#,
            r#""contractVersion": "2.0.0""#,
            1,
        ));
        let types = after
            .get("ir")
            .and_then(|ir| ir.get("types"))
            .and_then(crate::json::Json::as_array)
            .expect("types");
        assert!(!types.is_empty());
        assert_eq!(
            after
                .get("ir")
                .and_then(|ir| ir.get("contractVersion"))
                .and_then(crate::json::Json::as_str),
            Some("2.0.0")
        );
        assert_eq!(
            classify(&before, &after, true, true),
            Classification::Conditional
        );
        assert_eq!(
            classify(&after, &before, true, true),
            Classification::Conditional
        );
    }

    /// A bound given as a canonical decimal string compares as the integer it
    /// is, exactly past 2^53 where two doubles would be equal.
    ///
    /// Tracing: TC-1825
    /// ACs: FR-050-AC-14
    #[test]
    fn tc_1825_a_decimal_string_bound_classifies_as_an_integer() {
        let bound = |keyword: &str, value: &str| {
            parse(&format!(
                r#"{{"keyword":"{keyword}","operands":{{"value":{value}}}}}"#
            ))
            .expect("a constraint")
        };
        let max = |value: &str| bound("max", value);
        // 2^53 + 1 and 2^53 are one double and two integers.
        assert_eq!(
            operand_move(&max(r#""9007199254740993""#), &max(r#""9007199254740992""#)),
            Classification::Conditional
        );
        assert_eq!(
            operand_move(&max(r#""9007199254740992""#), &max(r#""9007199254740993""#)),
            Classification::Additive
        );
        assert_eq!(
            operand_move(&max(r#""18446744073709551615""#), &max("7")),
            Classification::Conditional
        );
        assert_eq!(
            operand_move(&max("7"), &max(r#""18446744073709551615""#)),
            Classification::Additive
        );
        // Not a canonical integer: no number to compare.
        assert_eq!(
            operand_move(&max(r#""01""#), &max("7")),
            Classification::Conditional
        );
    }
}
