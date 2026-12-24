use std::collections::{BTreeMap, BTreeSet};

use ix_trace_rs::implements;
use serde_json::{json, Value};

use super::evidence::Evidence;
use super::numbers::{self, Subject};
use super::{array, by_identity, canonical, same, show, text_or, DiffError, Disposition, Recorder};

type Types<'a> = BTreeMap<&'a str, &'a Value>;

#[implements(
    "FR-051-AC-1",
    "FR-051-AC-2",
    "FR-051-AC-16",
    "FR-051-AC-17",
    "FR-051-AC-18",
    "FR-051-AC-19"
)]
pub(super) fn diff(
    before: &Value,
    after: &Value,
    evidence: &Evidence<'_>,
    recorder: &mut Recorder,
) -> Result<(), DiffError> {
    let old_types = by_identity(&before["types"]);
    let new_types = by_identity(&after["types"]);
    let old_names: BTreeSet<_> = old_types
        .values()
        .filter_map(|item| item["displayName"].as_str())
        .collect();

    for (identity, previous) in &old_types {
        if new_types.contains_key(identity) {
            continue;
        }
        let name = show(previous.get("displayName"));
        let replacement = array(&after["types"]).iter().find(|candidate| {
            candidate["displayName"] == previous["displayName"]
                && candidate["identity"]
                    .as_str()
                    .is_some_and(|id| !old_types.contains_key(id))
        });
        if let Some(replacement) = replacement {
            recorder.record(
                *identity,
                "identity",
                Disposition::Breaking,
                format!(
                    "the stable identity of {name} changed to {}",
                    show(replacement.get("identity"))
                ),
            );
        } else {
            recorder.record(
                *identity,
                "type",
                Disposition::Breaking,
                format!("the type {name} was removed"),
            );
        }
    }

    for (identity, next) in &new_types {
        if let Some(previous) = old_types.get(identity) {
            changed_type(
                identity, previous, next, &old_types, &new_types, evidence, recorder,
            )?;
        } else if !old_names.contains(text_or(&next["displayName"], "undefined")) {
            recorder.record(
                *identity,
                "type",
                Disposition::Additive,
                format!("the type {} was added", show(next.get("displayName"))),
            );
        }
    }

    keyed_nodes(
        &before["populations"],
        &after["populations"],
        "populations",
        "population",
        |_| Disposition::Additive,
        recorder,
        |identity, old, new, recorder| {
            record_members(
                identity,
                "populations",
                "population",
                old,
                new,
                &POPULATION,
                recorder,
            );
        },
    );
    constructs(before, after, recorder);
    for (collection, family, noun, rule) in [
        ("dimensions", "dimension", "dimension", &DIMENSION),
        ("units", "unit-definition", "unit definition", &UNIT),
        (
            "dimensionEquivalences",
            "dimension-equivalence",
            "dimension equivalence",
            &DIMENSION_EQUIVALENCE,
        ),
    ] {
        keyed_nodes(
            &before[collection],
            &after[collection],
            family,
            noun,
            |_| Disposition::Additive,
            recorder,
            |identity, old, new, recorder| {
                record_members(identity, family, noun, old, new, rule, recorder);
            },
        );
    }
    document_members(before, after, recorder);
    Ok(())
}

#[implements("FR-051-AC-25", "FR-051-AC-33", "FR-051-AC-41", "FR-051-AC-43")]
fn changed_type(
    identity: &str,
    previous: &Value,
    next: &Value,
    old_types: &Types<'_>,
    new_types: &Types<'_>,
    evidence: &Evidence<'_>,
    recorder: &mut Recorder,
) -> Result<(), DiffError> {
    let old_subject = Subject::resolve(old_types, Some(identity));
    let new_subject = Subject::resolve(new_types, Some(identity));
    let old_kind = kind_label(previous.get("kind"));
    let new_kind = kind_label(next.get("kind"));
    if old_kind != new_kind {
        recorder.record(
            identity,
            "type",
            Disposition::Breaking,
            format!("the structural kind changed from {old_kind} to {new_kind}"),
        );
    } else {
        if let Some(disposition) = numbers::scalar_change(old_subject.scalar, new_subject.scalar) {
            let before = show(previous.get("scalar"));
            let after = show(next.get("scalar"));
            recorder.record(
                identity,
                "type",
                disposition,
                format!("the scalar domain changed from {before} to {after}"),
            );
        }
        if let Some(disposition) =
            numbers::decimal_policy_change(old_subject.decimal, new_subject.decimal)
        {
            recorder.record(identity, "type", disposition, "the decimal policy changed");
        }
        if previous["target"] != next["target"] {
            let disposition = if previous["kind"] == "alias" {
                let fallback =
                    numbers::reference_change(previous, next, &old_subject, &new_subject);
                type_move(
                    old_types,
                    previous["target"].as_str(),
                    new_types,
                    next["target"].as_str(),
                    (previous, next),
                    fallback,
                )
            } else {
                Disposition::Breaking
            };
            recorder.record(
                identity,
                "type",
                disposition,
                format!(
                    "the target changed from {} to {}",
                    show(previous.get("target")),
                    show(next.get("target"))
                ),
            );
        }
        for member in ["items", "values"] {
            if previous[member] != next[member] {
                let disposition = type_move(
                    old_types,
                    previous[member].as_str(),
                    new_types,
                    next[member].as_str(),
                    (previous, next),
                    Disposition::Breaking,
                );
                recorder.record(
                    identity,
                    "type",
                    disposition,
                    format!(
                        "the {member} type changed from {} to {}",
                        show(previous.get(member)),
                        show(next.get(member))
                    ),
                );
            }
        }
        if integer_wire_changed(&old_subject, &new_subject, &Value::Null, &Value::Null) {
            recorder.record(
                identity,
                "type",
                Disposition::Breaking,
                "the integer wire form changed between safe and wide",
            );
        }
    }

    if !same_array(&previous["supertypes"], &next["supertypes"]) {
        recorder.record(
            identity,
            "generalization",
            Disposition::Breaking,
            "the supertypes changed",
        );
    }
    if (previous["abstract"] == true) != (next["abstract"] == true) {
        if next["abstract"] == true {
            recorder.record(
                identity,
                "abstract",
                Disposition::Breaking,
                "the type became abstract, disallowing the direct instances it previously allowed",
            );
        } else {
            recorder.record(
                identity,
                "abstract",
                Disposition::Additive,
                "the type became concrete, allowing direct instances it previously disallowed",
            );
        }
    }
    if previous.get("unknownPolicy") != next.get("unknownPolicy") {
        let before = show(previous.get("unknownPolicy"));
        let after = show(next.get("unknownPolicy"));
        recorder.record(
            identity,
            "unknown-policy",
            if after == "reject" {
                Disposition::Breaking
            } else {
                Disposition::Conditional
            },
            format!("the unknown policy changed from {before} to {after}"),
        );
    }

    fields(previous, next, old_types, new_types, recorder)?;
    variants(previous, next, old_types, new_types, evidence, recorder);
    positions(identity, previous, next, old_types, new_types, recorder);
    constraints(previous, next, &old_subject, &new_subject, recorder);
    for (collection, family, added, rule) in [
        (
            "relationships",
            "relationship",
            Disposition::Conditional,
            &RELATIONSHIP,
        ),
        ("operations", "operation", Disposition::Additive, &OPERATION),
        ("clauses", "clause", Disposition::Additive, &CLAUSE),
    ] {
        keyed_nodes(
            &previous[collection],
            &next[collection],
            family,
            family,
            |_| added,
            recorder,
            |identity, old, new, recorder| {
                record_members(identity, family, family, old, new, rule, recorder);
            },
        );
    }
    if old_kind == new_kind {
        record_members(identity, "type", "type", previous, next, &TYPE, recorder);
    }

    if !same(previous, next) && same(&without_doc(previous), &without_doc(next)) {
        recorder.record(
            identity,
            "documentation",
            Disposition::Patch,
            "only documentation changed; no semantic value moved",
        );
    }
    Ok(())
}

fn kind_label(kind: Option<&Value>) -> String {
    match kind {
        Some(kind) if kind.is_object() => {
            format!("{}/{}", show(kind.get("module")), show(kind.get("name")))
        }
        _ => show(kind),
    }
}

fn without_doc(value: &Value) -> Value {
    fn strip(node: &mut Value) {
        if let Some(extensions) = node.get_mut("extensions").and_then(Value::as_array_mut) {
            extensions
                .retain(|extension| !text_or(&extension["identity"], "").ends_with("/ext/doc"));
        }
    }
    let mut value = value.clone();
    strip(&mut value);
    if let Some(fields) = value.get_mut("fields").and_then(Value::as_array_mut) {
        for field in fields {
            strip(field);
        }
    }
    value
}

fn same_array(left: &Value, right: &Value) -> bool {
    let left = array(left);
    let right = array(right);
    left.len() == right.len()
        && left
            .iter()
            .zip(right)
            .all(|(left, right)| same(left, right))
}

fn integer_wire_changed(
    before: &Subject<'_>,
    after: &Subject<'_>,
    before_local: &Value,
    after_local: &Value,
) -> bool {
    before.scalar == Some("integer")
        && after.scalar == Some("integer")
        && before.is_wide(before_local) != after.is_wide(after_local)
}

fn numeric_bounds_subject(scalar: Option<&str>) -> bool {
    matches!(scalar, Some("integer" | "decimal"))
}

#[implements("FR-051-AC-20", "FR-051-AC-27", "FR-051-AC-42")]
fn fields(
    previous: &Value,
    next: &Value,
    old_types: &Types<'_>,
    new_types: &Types<'_>,
    recorder: &mut Recorder,
) -> Result<(), DiffError> {
    let before = by_identity(&previous["fields"]);
    let after = by_identity(&next["fields"]);
    for (identity, field) in &before {
        if !after.contains_key(identity) {
            recorder.record(
                *identity,
                "field",
                Disposition::Breaking,
                format!("the field {} was removed", show(field.get("name"))),
            );
        }
    }
    for (identity, field) in after {
        let Some(original) = before.get(identity) else {
            let required = field["presence"] == "required";
            let qualifier = if required { "required" } else { "optional" };
            let disposition = if required {
                Disposition::Breaking
            } else {
                Disposition::Conditional
            };
            recorder.record(
                identity,
                "field",
                disposition,
                format!(
                    "the {qualifier} field {} was added",
                    show(field.get("name"))
                ),
            );
            continue;
        };
        let old_subject = Subject::resolve(old_types, original["typeRef"].as_str());
        let new_subject = Subject::resolve(new_types, field["typeRef"].as_str());
        if integer_wire_changed(&old_subject, &new_subject, original, field) {
            recorder.record(
                identity,
                "type",
                Disposition::Breaking,
                "the field's integer wire form changed between safe and wide",
            );
        }
        constraints(original, field, &old_subject, &new_subject, recorder);

        if let Some(disposition) =
            multiplicity_change(&original["multiplicity"], &field["multiplicity"])
        {
            recorder.record(
                identity,
                "multiplicity",
                disposition,
                format!(
                    "multiplicity changed from {} to {}",
                    canonical(&original["multiplicity"])?,
                    canonical(&field["multiplicity"])?
                ),
            );
        }
        if original["unit"] != field["unit"] {
            recorder.record(
                identity,
                "unit",
                Disposition::Breaking,
                format!(
                    "the unit changed from {} to {}",
                    text_or(&original["unit"], "none"),
                    text_or(&field["unit"], "none")
                ),
            );
        }
        if original.get("typeRef") != field.get("typeRef") {
            let disposition = type_move(
                old_types,
                original["typeRef"].as_str(),
                new_types,
                field["typeRef"].as_str(),
                (original, field),
                numbers::reference_change(original, field, &old_subject, &new_subject),
            );
            recorder.record(
                identity,
                "type",
                disposition,
                format!(
                    "the field's type reference changed from {} to {}",
                    show(original.get("typeRef")),
                    show(field.get("typeRef"))
                ),
            );
        }
        let policy = numbers::decimal_policy_change(original.get("decimal"), field.get("decimal"));
        if let Some(disposition) = policy {
            recorder.record(
                identity,
                "type",
                disposition,
                "the field's decimal policy changed",
            );
        }
        field_presence(identity, original, field, recorder);
        record_members(
            identity, "field", "field", original, field, &FIELD, recorder,
        );
    }
    Ok(())
}

#[implements("FR-051-AC-45")]
fn field_presence(identity: &str, original: &Value, field: &Value, recorder: &mut Recorder) {
    if (original["nullable"] == true) != (field["nullable"] == true) {
        recorder.record(
            identity,
            "field",
            Disposition::Breaking,
            if field["nullable"] == true {
                "the field became nullable"
            } else {
                "the field became non-nullable"
            },
        );
    }
    if original.get("defaultKind") != field.get("defaultKind")
        || !same(&original["defaultValue"], &field["defaultValue"])
    {
        recorder.record(
            identity,
            "field",
            Disposition::Conditional,
            format!(
                "the default changed from {} to {}",
                show(original.get("defaultKind")),
                show(field.get("defaultKind"))
            ),
        );
    }
    if original["presence"] != field["presence"] {
        let disposition = if field["presence"] == "required" {
            Disposition::Breaking
        } else {
            Disposition::Additive
        };
        recorder.record(
            identity,
            "field",
            disposition,
            format!(
                "presence changed from {} to {}",
                show(original.get("presence")),
                show(field.get("presence"))
            ),
        );
    }
    if !same_array(&original["subsets"], &field["subsets"]) {
        recorder.record(
            identity,
            "subsets",
            Disposition::Breaking,
            "the subsetted supertype fields changed",
        );
    }
    if original["redefines"] != field["redefines"] {
        recorder.record(
            identity,
            "redefines",
            Disposition::Breaking,
            format!(
                "the redefined field changed from {} to {}",
                text_or(&original["redefines"], "none"),
                text_or(&field["redefines"], "none")
            ),
        );
    }
}

fn multiplicity_change(before: &Value, after: &Value) -> Option<Disposition> {
    if same(before, after) {
        return None;
    }
    if ["ordered", "unique"].into_iter().any(|flag| {
        before[flag].as_bool().unwrap_or(false) != after[flag].as_bool().unwrap_or(false)
    }) {
        return Some(Disposition::Breaking);
    }
    let lower = |value: &Value| value["lower"].as_u64().unwrap_or(0);
    let upper = |value: &Value| value["upper"].as_u64().unwrap_or(u64::MAX);
    let widened = lower(after) <= lower(before) && upper(after) >= upper(before);
    Some(if widened {
        Disposition::Additive
    } else {
        Disposition::Breaking
    })
}

#[implements("FR-051-AC-27", "FR-051-AC-28")]
fn positions(
    identity: &str,
    previous: &Value,
    next: &Value,
    old_types: &Types<'_>,
    new_types: &Types<'_>,
    recorder: &mut Recorder,
) {
    let before = array(&previous["positions"]);
    let after = array(&next["positions"]);
    if before.len() != after.len() {
        recorder.record(
            identity,
            "tuple",
            Disposition::Breaking,
            format!(
                "the tuple position count changed from {} to {}",
                before.len(),
                after.len()
            ),
        );
    }
    for (index, (old, new)) in before.iter().zip(after).enumerate() {
        let moved = type_move(
            old_types,
            old["typeRef"].as_str(),
            new_types,
            new["typeRef"].as_str(),
            (old, new),
            Disposition::Breaking,
        );
        record_members(
            show(new.get("identity")),
            "tuple",
            "tuple position",
            old,
            new,
            &POSITION,
            recorder,
        );
        let disposition = if old["identity"] != new["identity"] {
            Disposition::Breaking
        } else {
            moved
        };
        if disposition != Disposition::Patch {
            recorder.record(
                show(new.get("identity")),
                "tuple",
                disposition,
                format!("the tuple position {index} changed identity or type"),
            );
        }
    }
}

#[implements(
    "FR-051-AC-20",
    "FR-051-AC-21",
    "FR-051-AC-22",
    "FR-051-AC-23",
    "FR-051-AC-27"
)]
fn variants(
    previous: &Value,
    next: &Value,
    old_types: &Types<'_>,
    new_types: &Types<'_>,
    evidence: &Evidence<'_>,
    recorder: &mut Recorder,
) {
    let family = if next["kind"] == "union" {
        "union"
    } else {
        "enum"
    };
    let before = by_identity(&previous["variants"]);
    let after = by_identity(&next["variants"]);
    for (identity, variant) in &before {
        if !after.contains_key(identity) {
            recorder.record(
                *identity,
                family,
                Disposition::Breaking,
                format!("the variant {} was removed", show(variant.get("name"))),
            );
        }
    }
    for (identity, variant) in after {
        if let Some(original) = before.get(identity) {
            record_members(
                identity, family, "variant", original, variant, &VARIANT, recorder,
            );
            if !same(&original["payloadType"], &variant["payloadType"]) {
                let disposition = type_move(
                    old_types,
                    original["payloadType"].as_str(),
                    new_types,
                    variant["payloadType"].as_str(),
                    (original, variant),
                    Disposition::Breaking,
                );
                recorder.record(
                    identity,
                    family,
                    disposition,
                    format!(
                        "the variant payload changed from {} to {}",
                        text_or(&original["payloadType"], "none"),
                        text_or(&variant["payloadType"], "none")
                    ),
                );
            }
        } else {
            recorder.record(
                identity,
                family,
                evidence.variant_addition(),
                format!("the variant {} was added", show(variant.get("name"))),
            );
        }
    }
}

#[implements(
    "FR-051-AC-30",
    "FR-051-AC-31",
    "FR-051-AC-32",
    "FR-051-AC-44",
    "FR-051-AC-47"
)]
fn constraints(
    previous: &Value,
    next: &Value,
    old_subject: &Subject<'_>,
    new_subject: &Subject<'_>,
    recorder: &mut Recorder,
) {
    let before = by_identity(&previous["constraints"]);
    let after = by_identity(&next["constraints"]);
    if previous["constraints"] == next["constraints"] {
        return;
    }
    let bounded = numbers::bounds_change(old_subject, new_subject, previous, next);
    let numeric =
        old_subject.scalar == new_subject.scalar && numeric_bounds_subject(new_subject.scalar);
    let scope = |keyword: &Value| {
        let bound = numeric && numbers::is_bound(keyword)
            || new_subject.scalar == Some("string")
                && matches!(
                    keyword.as_str(),
                    Some("minLength" | "maxLength" | "nonEmpty")
                );
        if bound {
            bounded
        } else {
            None
        }
    };
    let disposition_for_bound = |keyword: &Value, default: Disposition| match scope(keyword) {
        Some(Disposition::Additive) if numeric => Disposition::Conditional,
        Some(Disposition::Additive) | None => default,
        Some(disposition) => disposition,
    };
    for (identity, constraint) in &before {
        if !after.contains_key(identity) {
            let disposition = disposition_for_bound(&constraint["keyword"], Disposition::Additive);
            recorder.record(
                *identity,
                "constraint",
                disposition,
                format!(
                    "the {} constraint was removed",
                    show(constraint.get("keyword"))
                ),
            );
        }
    }
    for (identity, constraint) in after {
        let keyword = &constraint["keyword"];
        let Some(original) = before.get(identity) else {
            let disposition = disposition_for_bound(keyword, Disposition::Conditional);
            recorder.record(
                identity,
                "constraint",
                disposition,
                format!(
                    "the {} constraint was added",
                    show(constraint.get("keyword"))
                ),
            );
            continue;
        };
        record_members(
            identity,
            "constraint",
            "constraint",
            original,
            constraint,
            &CONSTRAINT,
            recorder,
        );
        if original["keyword"] != *keyword {
            recorder.record(
                identity,
                "constraint",
                Disposition::Breaking,
                format!(
                    "the constraint keyword changed from {} to {}",
                    show(original.get("keyword")),
                    show(Some(keyword))
                ),
            );
            continue;
        }
        if same(&original["operands"], &constraint["operands"]) {
            if !same(original, constraint) {
                recorder.record(
                    identity,
                    "constraint",
                    Disposition::Patch,
                    "the constraint changed with no semantic operand change",
                );
            }
            continue;
        }
        let disposition = disposition_for_bound(keyword, Disposition::Conditional);
        recorder.record(
            identity,
            "constraint",
            disposition,
            format!("the {} operands changed", show(constraint.get("keyword"))),
        );
    }
}

fn keyed_nodes(
    before: &Value,
    after: &Value,
    family: &'static str,
    noun: &str,
    added: impl Fn(&Value) -> Disposition,
    recorder: &mut Recorder,
    mut changed: impl FnMut(&str, &Value, &Value, &mut Recorder),
) {
    let before = by_identity(before);
    let after = by_identity(after);
    for identity in before
        .keys()
        .filter(|identity| !after.contains_key(*identity))
    {
        recorder.record(
            *identity,
            family,
            Disposition::Breaking,
            format!("a {noun} was removed"),
        );
    }
    for (identity, value) in after {
        match before.get(identity) {
            None => recorder.record(
                identity,
                family,
                added(value),
                format!("a {noun} was added"),
            ),
            Some(original) => changed(identity, original, value, recorder),
        }
    }
}

fn changed_members(
    before: &Value,
    after: &Value,
    fields: &[&str],
    default: impl Fn(&str) -> Value,
) -> Option<String> {
    let members: Vec<_> = fields
        .iter()
        .copied()
        .filter(|member| {
            let fallback = default(member);
            let old = before
                .get(member)
                .filter(|value| !value.is_null())
                .unwrap_or(&fallback);
            let new = after
                .get(member)
                .filter(|value| !value.is_null())
                .unwrap_or(&fallback);
            !same(old, new)
        })
        .collect();
    (!members.is_empty()).then(|| members.join(", "))
}

fn construct_index(document: &Value) -> BTreeMap<String, &Value> {
    array(&document["constructs"])
        .iter()
        .map(|entry| (kind_label(entry.get("kind")), entry))
        .collect()
}

fn construct_identity(definition: &Value) -> String {
    let kind = &definition["kind"];
    format!(
        "ix://{}/construct/{}",
        show(kind.get("module")),
        show(kind.get("name"))
    )
}

#[implements("FR-051-AC-17", "FR-051-AC-24")]
fn constructs(previous: &Value, next: &Value, recorder: &mut Recorder) {
    let before = construct_index(previous);
    let after = construct_index(next);
    for (key, entry) in &before {
        if !after.contains_key(key) {
            recorder.record(
                construct_identity(entry),
                "construct",
                Disposition::Breaking,
                format!("the construct {key} was removed"),
            );
        }
    }
    for (key, entry) in after {
        let identity = construct_identity(entry);
        let Some(original) = before.get(&key) else {
            recorder.record(
                identity,
                "construct",
                Disposition::Additive,
                format!("the construct {key} was added"),
            );
            continue;
        };
        record_members(
            identity.as_str(),
            "construct",
            "construct table entry",
            original,
            entry,
            &CONSTRUCT_ENTRY,
            recorder,
        );
        record_members(
            identity.as_str(),
            "construct",
            "construct declaration",
            &original["construct"],
            &entry["construct"],
            &CONSTRUCT,
            recorder,
        );
        let changed = changed_members(
            &original["construct"],
            &entry["construct"],
            CONSTRUCT.handled,
            |member| match member {
                "members" | "references" => Value::Object(Default::default()),
                "rules" => Value::Array(Vec::new()),
                "immutable" => Value::Bool(false),
                _ => Value::Null,
            },
        );
        if let Some(changed) = changed {
            recorder.record(
                identity,
                "construct",
                Disposition::Breaking,
                format!("the construct {key}'s {changed} changed"),
            );
        }
    }
}

/// How the members of one kind of node are classified.
///
/// A member in `breaking` is classified `breaking` when it differs. A member in
/// `handled` has its own rule elsewhere, and one in `non_semantic` carries no
/// meaning. Any other differing member is recorded `unknown`, so a member added
/// to the schema cannot pass as a `patch`.
struct Rule {
    breaking: &'static [&'static str],
    handled: &'static [&'static str],
    non_semantic: &'static [&'static str],
}

const CONSTRUCT_ENTRY: Rule = Rule {
    breaking: &[],
    handled: &["kind", "construct"],
    non_semantic: &[],
};
const CONSTRUCT: Rule = Rule {
    breaking: &[],
    handled: &[
        "identity",
        "shape",
        "members",
        "rules",
        "references",
        "immutable",
        "meaning",
    ],
    non_semantic: &[],
};
const RELATIONSHIP: Rule = Rule {
    breaking: &[
        "category",
        "composite",
        "direction",
        "sourceEnd",
        "targetEnd",
    ],
    handled: &[],
    non_semantic: &["origin"],
};
const OPERATION: Rule = Rule {
    breaking: &[
        "name",
        "params",
        "returns",
        "fails",
        "pre",
        "post",
        "frame",
        "redefines",
    ],
    handled: &[],
    non_semantic: &["origin"],
};
const CLAUSE: Rule = Rule {
    breaking: &["language", "clauseId"],
    handled: &[],
    non_semantic: &["origin", "sourceSpan"],
};
const CONSTRAINT: Rule = Rule {
    breaking: &[],
    handled: &["keyword", "operands"],
    non_semantic: &["origin", "diagnosticCode"],
};
const VARIANT: Rule = Rule {
    breaking: &[],
    handled: &["payloadType"],
    non_semantic: &["origin"],
};
const POSITION: Rule = Rule {
    breaking: &[],
    handled: &["typeRef"],
    non_semantic: &["origin"],
};
const FIELD: Rule = Rule {
    breaking: &[],
    handled: &[
        "typeRef",
        "decimal",
        "presence",
        "nullable",
        "defaultKind",
        "defaultValue",
        "multiplicity",
        "unit",
        "subsets",
        "redefines",
        "constraints",
    ],
    non_semantic: &["origin", "displayName"],
};
const TYPE: Rule = Rule {
    breaking: &["stateField"],
    handled: &[
        "kind",
        "scalar",
        "decimal",
        "target",
        "items",
        "values",
        "supertypes",
        "abstract",
        "unknownPolicy",
        "fields",
        "variants",
        "positions",
        "constraints",
        "relationships",
        "operations",
        "clauses",
    ],
    non_semantic: &["origin", "displayName"],
};
const POPULATION: Rule = Rule {
    breaking: &["kind", "members", "extent", "symmetric"],
    handled: &[],
    non_semantic: &["origin", "displayName"],
};
const DIMENSION: Rule = Rule {
    breaking: &["name", "base", "terms"],
    handled: &[],
    non_semantic: &["origin"],
};
const UNIT: Rule = Rule {
    breaking: &["name", "dimension", "target", "scale", "offset"],
    handled: &[],
    non_semantic: &["origin"],
};
const DIMENSION_EQUIVALENCE: Rule = Rule {
    breaking: &["dimensions", "rootScale"],
    handled: &[],
    non_semantic: &["origin"],
};
const PACKAGE: Rule = Rule {
    breaking: &[],
    handled: &[],
    non_semantic: &["version", "mappingVersions", "profileVersions"],
};
const EXTENSION: Rule = Rule {
    breaking: &[],
    handled: &["required"],
    non_semantic: &[],
};
const DOCUMENT: Rule = Rule {
    breaking: &[],
    handled: &[
        "contractVersion",
        "package",
        "dimensions",
        "units",
        "dimensionEquivalences",
        "types",
        "populations",
        "constructs",
        "extensions",
    ],
    non_semantic: &["source", "canonicalization", "occurrences"],
};

fn is_documentation_extension(extension: &Value) -> bool {
    text_or(&extension["identity"], "").ends_with("/ext/doc")
}

/// The member as the comparison sees it: absent and `null` are the same, and
/// documentation extensions do not count.
fn member_view(node: &Value, key: &str) -> Option<Value> {
    let value = node.get(key).filter(|value| !value.is_null())?;
    match (key, value.as_array()) {
        ("extensions", Some(list)) => {
            let kept: Vec<Value> = list
                .iter()
                .filter(|extension| !is_documentation_extension(extension))
                .map(without_positions)
                .collect();
            (!kept.is_empty()).then_some(Value::Array(kept))
        }
        ("symmetric", _) if value == &Value::Bool(false) => None,
        _ => Some(without_positions(value)),
    }
}

/// The value without the `origin` and `sourceSpan` members at any depth: where a
/// declaration was written is not part of what it declares.
fn without_positions(value: &Value) -> Value {
    match value {
        Value::Object(members) => Value::Object(
            members
                .iter()
                .filter(|(name, _)| !matches!(name.as_str(), "origin" | "sourceSpan"))
                .map(|(name, member)| (name.clone(), without_positions(member)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_positions).collect()),
        other => other.clone(),
    }
}

/// The differing members of a node, split into those `rule` classifies
/// `breaking` and those it classifies nowhere.
#[implements(
    "FR-051-AC-24",
    "FR-051-AC-29",
    "FR-051-AC-34",
    "FR-051-AC-37",
    "FR-051-AC-38",
    "FR-051-AC-39"
)]
fn member_changes<'a>(
    before: &'a Value,
    after: &'a Value,
    rule: &Rule,
) -> (Vec<&'a str>, Vec<&'a str>) {
    let keys: BTreeSet<&str> = [before, after]
        .into_iter()
        .filter_map(Value::as_object)
        .flat_map(|object| object.keys().map(String::as_str))
        .collect();
    let mut breaking = Vec::new();
    let mut unclassified = Vec::new();
    for key in keys {
        let unchanged = match (member_view(before, key), member_view(after, key)) {
            (None, None) => true,
            (Some(old), Some(new)) => same(&old, &new),
            _ => false,
        };
        if unchanged
            || key == "identity"
            || rule.handled.contains(&key)
            || rule.non_semantic.contains(&key)
        {
            continue;
        }
        if rule.breaking.contains(&key) {
            breaking.push(key);
        } else {
            unclassified.push(key);
        }
    }
    (breaking, unclassified)
}

/// Records one `breaking` entry for the node's breaking members and one `unknown`
/// entry for its members no rule reads.
fn record_members(
    identity: impl Into<String>,
    family: &'static str,
    noun: &str,
    before: &Value,
    after: &Value,
    rule: &Rule,
    recorder: &mut Recorder,
) {
    let identity = identity.into();
    let (breaking, unclassified) = member_changes(before, after, rule);
    if !breaking.is_empty() {
        recorder.record(
            identity.clone(),
            family,
            Disposition::Breaking,
            format!("a {noun}'s {} changed", breaking.join(", ")),
        );
    }
    if !unclassified.is_empty() {
        recorder.record(
            identity,
            "unclassified",
            Disposition::Unknown,
            format!(
                "a {noun}'s {} changed and no classification row reads it",
                unclassified.join(", ")
            ),
        );
    }
}

/// Classifies the document members outside its type, population and graph
/// collections: the package, the extensions and anything no rule reads.
#[implements("FR-051-AC-26", "FR-051-AC-35", "FR-051-AC-36")]
fn document_members(before: &Value, after: &Value, recorder: &mut Recorder) {
    let identity = after["source"]["identity"]
        .as_str()
        .unwrap_or(super::UNKNOWN_SOURCE);
    if before["package"]["identity"] != after["package"]["identity"] {
        recorder.record(
            identity,
            "type",
            Disposition::Breaking,
            format!(
                "the package identity changed from {} to {}",
                show(before["package"].get("identity")),
                show(after["package"].get("identity"))
            ),
        );
    }
    record_members(
        identity,
        "type",
        "package",
        &before["package"],
        &after["package"],
        &PACKAGE,
        recorder,
    );
    let semantic = |list: &Value| {
        Value::Array(
            array(list)
                .iter()
                .filter(|extension| !is_documentation_extension(extension))
                .cloned()
                .collect(),
        )
    };
    keyed_nodes(
        &semantic(&before["extensions"]),
        &semantic(&after["extensions"]),
        "extension",
        "extension",
        |extension| {
            if extension["required"] == true {
                Disposition::Breaking
            } else {
                Disposition::Additive
            }
        },
        recorder,
        |extension, old, new, recorder| {
            if new["required"] == true && old["required"] != true {
                recorder.record(
                    extension,
                    "extension",
                    Disposition::Breaking,
                    "an extension became required",
                );
            }
            record_members(
                extension,
                "extension",
                "extension",
                old,
                new,
                &EXTENSION,
                recorder,
            );
        },
    );
    record_members(
        identity, "type", "document", before, after, &DOCUMENT, recorder,
    );
}

/// What a type reference resolves to through alias definitions alone.
#[derive(PartialEq)]
struct AliasChain {
    terminal: String,
    constraints: BTreeSet<String>,
    decimal: Option<Value>,
    unit: Option<Value>,
}

fn alias_chain(types: &Types<'_>, start: &str) -> AliasChain {
    let mut chain = AliasChain {
        terminal: start.to_owned(),
        constraints: BTreeSet::new(),
        decimal: None,
        unit: None,
    };
    let mut visited = BTreeSet::new();
    let mut current = start;
    while visited.insert(current) {
        chain.terminal = current.to_owned();
        let Some(definition) = types.get(current) else {
            break;
        };
        for constraint in array(&definition["constraints"]) {
            chain
                .constraints
                .insert(json!([constraint["keyword"], constraint["operands"]]).to_string());
        }
        for (slot, member) in [(&mut chain.decimal, "decimal"), (&mut chain.unit, "unit")] {
            if slot.is_none() {
                *slot = definition
                    .get(member)
                    .filter(|value| !value.is_null())
                    .cloned();
            }
        }
        if definition["kind"] != "alias" {
            break;
        }
        match definition["target"].as_str() {
            Some(target) => current = target,
            None => break,
        }
    }
    chain
}

/// Classifies a type reference moving between two types.
///
/// References that resolve through alias definitions alone to one terminal
/// type under equal accumulated constraints, decimal policy and unit denote the
/// same type. Otherwise a supported domain change is classified before using the
/// fallback for a different type or an unresolved move.
///
/// An unchanged reference moves only when an alias on its way was retargeted to
/// a different terminal type. Any other change on the way belongs to the entry
/// of the type that declares it.
#[implements("FR-051-AC-27", "FR-051-AC-28", "FR-051-AC-40", "FR-051-AC-46")]
fn type_move(
    old_types: &Types<'_>,
    old: Option<&str>,
    new_types: &Types<'_>,
    new: Option<&str>,
    (old_local, new_local): (&Value, &Value),
    fallback: Disposition,
) -> Disposition {
    let (Some(old), Some(new)) = (old, new) else {
        return if old == new {
            Disposition::Patch
        } else {
            fallback
        };
    };
    let before = alias_chain(old_types, old);
    let after = alias_chain(new_types, new);
    if old == new && before.terminal == after.terminal {
        return Disposition::Patch;
    }
    if [
        old_types.get(before.terminal.as_str()),
        new_types.get(after.terminal.as_str()),
    ]
    .into_iter()
    .flatten()
    .any(|node| node["kind"] == "reference")
    {
        return fallback;
    }
    if before == after {
        return Disposition::Patch;
    }
    if before.terminal == after.terminal
        && before.decimal == after.decimal
        && before.unit == after.unit
    {
        let old_subject = Subject::resolve(old_types, Some(old));
        let new_subject = Subject::resolve(new_types, Some(new));
        return match numbers::bounds_change(&old_subject, &new_subject, old_local, new_local) {
            Some(Disposition::Breaking) => Disposition::Breaking,
            Some(Disposition::Additive) => Disposition::Additive,
            _ if before.constraints.is_superset(&after.constraints) => Disposition::Additive,
            _ => Disposition::Conditional,
        };
    }
    fallback
}
