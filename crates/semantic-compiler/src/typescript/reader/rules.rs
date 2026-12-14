//! The rules that raise `SCHEMA_VIOLATION` beyond what the published schemas
//! state. They apply only to a bundle with no schema-violation site, and a
//! bundle one of them refuses is refused by these rules alone.

use std::collections::{HashMap, HashSet};

use agent_ix_semantic_ir::diag::{child, index, Located};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::vocabulary::VALUE_TYPE_MEANING;
use ix_trace_rs::implements;

use super::{finding, package, SCHEMA_VIOLATION};
use crate::array;
use crate::targets::kind_key;

/// The construct meaning of a population, which may stand declared before any
/// type is of its kind.
const POPULATION_MEANING: &str = "filament.meaning.model.population/v1";

/// The largest counter a reader holds exactly as a binary double: 2^53 - 1.
const COUNTER_LIMIT: f64 = 9_007_199_254_740_991.0;

/// Every finding of the rules that follow the schema layer, unordered.
pub(super) fn checks(bundle: &Json, ir: &Json) -> Vec<Located> {
    let mut found = counters(bundle);
    found.extend(package::order(bundle));
    found.extend(constructs(bundle, ir));
    found
}

/// A type or population whose kind names no `constructs` entry is refused at
/// its `kind`, a kind declared twice and an unused kind other than the
/// population meaning are refused at the entry's `kind`; a Rational scalar, and a type-level `unit`, on a type whose
/// entry has another meaning than the value-type meaning is refused at the
/// scalar and at the unit. A kind with no entry has no meaning to check, so the
/// kind finding stands alone.
#[implements("FR-142-AC-21", "FR-142-AC-22", "FR-142-AC-23")]
fn constructs(bundle: &Json, ir: &Json) -> Vec<Located> {
    let mut meanings: HashMap<(&str, &str), Option<&str>> = HashMap::new();
    let mut first_entry: Vec<((&str, &str), usize)> = Vec::new();
    let mut found = Vec::new();
    for (position, entry) in array(ir, "constructs").iter().enumerate() {
        let Some(kind) = entry.get("kind").and_then(kind_key) else {
            continue;
        };
        if meanings.contains_key(&kind) {
            found.push(finding(
                bundle,
                SCHEMA_VIOLATION,
                child(&index("/ir/constructs", position), "kind"),
                "a kind is declared once",
            ));
            continue;
        }
        let meaning = entry
            .get("construct")
            .and_then(|construct| construct.get("meaning"))
            .and_then(Json::as_str);
        meanings.insert(kind, meaning);
        first_entry.push((kind, position));
    }
    let mut used = HashSet::new();
    for (list, rational) in [("types", true), ("populations", false)] {
        for (position, node) in array(ir, list).iter().enumerate() {
            let at = index(&format!("/ir/{list}"), position);
            let Some(kind) = node.get("kind").and_then(kind_key) else {
                continue;
            };
            used.insert(kind);
            let Some(meaning) = meanings.get(&kind) else {
                found.push(finding(
                    bundle,
                    SCHEMA_VIOLATION,
                    child(&at, "kind"),
                    "a kind names a constructs entry",
                ));
                continue;
            };
            let value_type = *meaning == Some(VALUE_TYPE_MEANING);
            if rational
                && !value_type
                && node.get("scalar").and_then(Json::as_str) == Some("rational")
            {
                found.push(finding(
                    bundle,
                    SCHEMA_VIOLATION,
                    child(&at, "scalar"),
                    "a Rational scalar requires a value-type construct",
                ));
                if node.get("unit").is_some() {
                    found.push(finding(
                        bundle,
                        SCHEMA_VIOLATION,
                        child(&at, "unit"),
                        "a type-level unit requires a Rational value type",
                    ));
                }
            }
        }
    }
    for (kind, position) in first_entry {
        if !used.contains(&kind) && meanings[&kind] != Some(POPULATION_MEANING) {
            found.push(finding(
                bundle,
                SCHEMA_VIOLATION,
                child(&index("/ir/constructs", position), "kind"),
                "a type or population is of that kind",
            ));
        }
    }
    found
}

/// A counter of 2^53 or more, refused at the counter.
///
/// A counter is read where the document places one, by member name: a
/// `multiplicity` or a map `bound` holds `lower` and `upper`, a source locus
/// (the `source` of an `origin`, or a `sourceSpan`) holds four positions, and a
/// `minLength` or `maxLength` constraint holds its length in `operands.value`.
/// Members whose value the document leaves free-form are not entered.
#[implements("FR-144-AC-27", "FR-144-AC-28")]
fn counters(bundle: &Json) -> Vec<Located> {
    let mut found = Vec::new();
    read_counters(bundle, bundle, "", &mut found);
    found
}

/// The members whose value no schema types, so no counter sits inside them.
const FREE_FORM: [&str; 6] = [
    "payload",
    "defaultValue",
    "operands",
    "value",
    "unit",
    "options",
];

fn read_counters(bundle: &Json, node: &Json, at: &str, found: &mut Vec<Located>) {
    match node {
        Json::Array(items) => {
            for (position, item) in items.iter().enumerate() {
                read_counters(bundle, item, &index(at, position), found);
            }
        }
        Json::Object(members) => {
            for (name, value) in members {
                let here = child(at, name);
                let bounds: &[&str] = match name.as_str() {
                    "multiplicity" | "bound" => &["lower", "upper"],
                    _ => &[],
                };
                for member in bounds {
                    check_counter(bundle, value.get(member), &child(&here, member), found);
                }
                let locus = match name.as_str() {
                    "origin" => value
                        .get("source")
                        .map(|source| (source, child(&here, "source"))),
                    "sourceSpan" => Some((value, here.clone())),
                    _ => None,
                };
                if let Some((source, source_at)) = locus {
                    for member in ["startLine", "startColumn", "endLine", "endColumn"] {
                        check_counter(
                            bundle,
                            source.get(member),
                            &child(&source_at, member),
                            found,
                        );
                    }
                }
                if !FREE_FORM.contains(&name.as_str()) {
                    read_counters(bundle, value, &here, found);
                }
            }
            if matches!(
                node.get("keyword").and_then(Json::as_str),
                Some("minLength" | "maxLength")
            ) {
                let at = child(&child(at, "operands"), "value");
                check_counter(
                    bundle,
                    node.get("operands").and_then(|o| o.get("value")),
                    &at,
                    found,
                );
            }
        }
        _ => {}
    }
}

/// Refuses `value` at `at` when it is a number above the largest counter.
fn check_counter(bundle: &Json, value: Option<&Json>, at: &str, found: &mut Vec<Located>) {
    let Some(Json::Number(lexeme)) = value else {
        return;
    };
    if lexeme
        .parse::<f64>()
        .is_ok_and(|number| number > COUNTER_LIMIT)
    {
        found.push(finding(
            bundle,
            SCHEMA_VIOLATION,
            at.to_owned(),
            "a counter is at most 9007199254740991",
        ));
    }
}
