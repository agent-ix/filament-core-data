use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use ix_trace_rs::implements;
use serde_json::Value;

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
        recorder,
        |old, new| {
            changed_members(
                old,
                new,
                &["kind", "members", "extent"],
                |member| match member {
                    "members" => Value::Array(Vec::new()),
                    _ => Value::Null,
                },
            )
            .map(|changed| format!("a population's {changed} changed"))
        },
    );
    constructs(before, after, recorder);
    for (collection, family, noun, members) in [
        (
            "dimensions",
            "dimension",
            "dimension",
            &["base", "terms"][..],
        ),
        (
            "units",
            "unit-definition",
            "unit definition",
            &["dimension", "target", "scale", "offset"][..],
        ),
        (
            "dimensionEquivalences",
            "dimension-equivalence",
            "dimension equivalence",
            &["dimensions", "rootScale"][..],
        ),
    ] {
        keyed_nodes(
            &before[collection],
            &after[collection],
            family,
            noun,
            recorder,
            |old, new| {
                changed_members(old, new, members, |_| Value::Null)
                    .map(|changed| format!("a {noun}'s {changed} changed"))
            },
        );
    }
    Ok(())
}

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
        if matches!(previous["kind"].as_str(), Some("alias" | "reference"))
            && previous["target"] != next["target"]
            && old_subject.scalar == new_subject.scalar
            && numeric_bounds_subject(old_subject.scalar)
        {
            recorder.record(
                identity,
                "type",
                numbers::reference_change(&Value::Null, &Value::Null, &old_subject, &new_subject),
                "the alias target changed its effective numeric domain",
            );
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
        let tightened = before == "preserve" && after == "reject";
        recorder.record(
            identity,
            "unknown-policy",
            if tightened {
                Disposition::Breaking
            } else {
                Disposition::Conditional
            },
            format!("the unknown policy changed from {before} to {after}"),
        );
    }

    fields(previous, next, old_types, new_types, evidence, recorder)?;
    variants(previous, next, evidence, recorder);
    positions(identity, previous, next, old_types, new_types, recorder);
    constraints(
        previous,
        next,
        old_subject.scalar,
        new_subject.scalar,
        recorder,
    );
    for (collection, family) in [
        ("relationships", "relationship"),
        ("operations", "operation"),
        ("clauses", "clause"),
    ] {
        keyed_nodes(
            &previous[collection],
            &next[collection],
            family,
            family,
            recorder,
            |old, new| (!same(old, new)).then(|| format!("a {family} changed")),
        );
    }

    if !same_array(&previous["roles"], &next["roles"]) {
        recorder.record(
            identity,
            "type",
            Disposition::Conditional,
            "the declared roles changed",
        );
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

fn fields(
    previous: &Value,
    next: &Value,
    old_types: &Types<'_>,
    new_types: &Types<'_>,
    evidence: &Evidence<'_>,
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
                evidence.optional_addition()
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
        constraints(
            original,
            field,
            old_subject.scalar,
            new_subject.scalar,
            recorder,
        );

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
            recorder.record(
                identity,
                "type",
                numbers::reference_change(original, field, &old_subject, &new_subject),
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
    }
    Ok(())
}

fn field_presence(identity: &str, original: &Value, field: &Value, recorder: &mut Recorder) {
    if (original["nullable"] == true) != (field["nullable"] == true) {
        if field["nullable"] == true {
            recorder.record(
                identity,
                "field",
                Disposition::Conditional,
                "the field became nullable",
            );
        } else {
            recorder.record(
                identity,
                "field",
                Disposition::Breaking,
                "the field became non-nullable",
            );
        }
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
        let old_ref = resolved_ref(old["typeRef"].as_str(), old_types);
        let new_ref = resolved_ref(new["typeRef"].as_str(), new_types);
        if old["identity"] != new["identity"] || old_ref != new_ref {
            recorder.record(
                show(new.get("identity")),
                "tuple",
                Disposition::Breaking,
                format!("the tuple position {index} changed identity or type"),
            );
        }
    }
}

fn resolved_ref<'a>(mut current: Option<&'a str>, types: &Types<'a>) -> Option<&'a str> {
    let mut visited = BTreeSet::new();
    while let Some(identity) = current.filter(|identity| visited.insert(*identity)) {
        let Some(value) = types.get(identity) else {
            break;
        };
        match (value["kind"].as_str(), value["target"].as_str()) {
            (Some("alias" | "reference"), Some(target)) => current = Some(target),
            _ => break,
        }
    }
    current
}

fn variants(previous: &Value, next: &Value, evidence: &Evidence<'_>, recorder: &mut Recorder) {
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
            if !same(&original["payloadType"], &variant["payloadType"]) {
                recorder.record(
                    identity,
                    family,
                    Disposition::Breaking,
                    format!(
                        "the variant payload changed from {} to {}",
                        text_or(&original["payloadType"], "none"),
                        text_or(&variant["payloadType"], "none")
                    ),
                );
            }
        } else {
            let disposition = if family == "enum" {
                evidence.enum_addition()
            } else {
                Disposition::Additive
            };
            recorder.record(
                identity,
                family,
                disposition,
                format!("the variant {} was added", show(variant.get("name"))),
            );
        }
    }
}

fn constraints(
    previous: &Value,
    next: &Value,
    before_scalar: Option<&str>,
    after_scalar: Option<&str>,
    recorder: &mut Recorder,
) {
    let before = by_identity(&previous["constraints"]);
    let after = by_identity(&next["constraints"]);
    let numeric = before_scalar == after_scalar && numeric_bounds_subject(after_scalar);
    for (identity, constraint) in &before {
        if !after.contains_key(identity) {
            let disposition = if numeric && numbers::is_bound(&constraint["keyword"]) {
                Disposition::Conditional
            } else {
                Disposition::Breaking
            };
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
            recorder.record(
                identity,
                "constraint",
                Disposition::Breaking,
                format!(
                    "the {} constraint was added",
                    show(constraint.get("keyword"))
                ),
            );
            continue;
        };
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
        let mut disposition = Disposition::Breaking;
        if numeric
            && original["keyword"] == *keyword
            && numbers::is_bound(keyword)
            && original["operands"]
                .as_object()
                .is_some_and(|operands| operands.len() == 1)
            && constraint["operands"]
                .as_object()
                .is_some_and(|operands| operands.len() == 1)
        {
            disposition = match numbers::bound_direction(
                &original["operands"]["value"],
                &constraint["operands"]["value"],
                after_scalar,
            ) {
                Some(Ordering::Equal) => Disposition::Patch,
                Some(Ordering::Greater) if numbers::is_lower_bound(keyword) => {
                    Disposition::Conditional
                }
                Some(Ordering::Less) if !numbers::is_lower_bound(keyword) => {
                    Disposition::Conditional
                }
                _ => Disposition::Breaking,
            };
        }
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
    recorder: &mut Recorder,
    changed: impl Fn(&Value, &Value) -> Option<String>,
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
                Disposition::Additive,
                format!("a {noun} was added"),
            ),
            Some(original) => {
                if let Some(rationale) = changed(original, value) {
                    recorder.record(identity, family, Disposition::Breaking, rationale);
                }
            }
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
        let changed = changed_members(
            &original["construct"],
            &entry["construct"],
            &[
                "identity",
                "shape",
                "members",
                "rules",
                "references",
                "immutable",
                "meaning",
            ],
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
