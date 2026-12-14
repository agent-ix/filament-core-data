//! The rules that raise `SCHEMA_VIOLATION` beyond what the published schemas
//! state. They apply only to a bundle with no schema-violation site, and a
//! bundle one of them refuses is refused by these rules alone.

use std::collections::HashMap;
use std::sync::OnceLock;

use agent_ix_semantic_ir::diag::{child, index, Located};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::vocabulary::VALUE_TYPE_MEANING;
use agent_ix_semantic_schema::{
    COMMON, CONSUMER_POLICY, MAPPING, PACKAGE_MANIFEST, PROFILE, SEMANTIC_IR,
};
use ix_trace_rs::implements;
use jsonschema::Validator;
use serde_json::Value;

use super::{finding, package, sites_of, BUNDLE, GRAPH, SCHEMA_VIOLATION};
use crate::targets::kind_key;
use crate::{array, embedded_schema};

/// The largest counter a reader holds exactly as a binary double: 2^53 - 1.
const COUNTER_LIMIT: u64 = 9_007_199_254_740_991;

/// Where the contract places a counter: a published schema file, the `$defs`
/// entry that carries it and its members.
const COUNTERS: &[(&str, &str, &[&str])] = &[
    (
        "semantic-ir.schema.json",
        "multiplicity",
        &["lower", "upper"],
    ),
    ("semantic-ir.schema.json", "mapBound", &["lower", "upper"]),
    (
        "common.schema.json",
        "sourceLocus",
        &["startLine", "startColumn", "endLine", "endColumn"],
    ),
];

/// Every finding of the rules that follow the schema layer, unordered.
pub(super) fn checks(bundle: &Json, ir: &Json) -> Result<Vec<Located>, String> {
    let mut found = counters(bundle)?;
    found.extend(package::order(bundle));
    found.extend(constructs(bundle, ir));
    Ok(found)
}

/// A type or population whose kind names no `constructs` entry is refused at
/// its `kind`; a Rational scalar, and a type-level `unit`, on a type whose
/// entry has another meaning than the value-type meaning is refused at the
/// scalar and at the unit. A kind with no entry has no meaning to check, so the
/// kind finding stands alone.
#[implements("FR-142-AC-21", "FR-142-AC-22", "FR-142-AC-23")]
fn constructs(bundle: &Json, ir: &Json) -> Vec<Located> {
    let meanings: HashMap<(&str, &str), Option<&str>> = array(ir, "constructs")
        .iter()
        .filter_map(|entry| {
            let meaning = entry
                .get("construct")
                .and_then(|construct| construct.get("meaning"))
                .and_then(Json::as_str);
            Some((kind_key(entry.get("kind")?)?, meaning))
        })
        .collect();
    let mut found = Vec::new();
    for (list, rational) in [("types", true), ("populations", false)] {
        for (position, node) in array(ir, list).iter().enumerate() {
            let at = index(&format!("/ir/{list}"), position);
            let Some(kind) = node.get("kind").and_then(kind_key) else {
                continue;
            };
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
    found
}

/// A counter of 2^53 or more, refused at the counter.
///
/// The counter schemas are the published ones with an upper limit added at
/// each counter, so a counter above the limit fails there and nowhere else.
#[implements("FR-144-AC-27", "FR-144-AC-28")]
fn counters(bundle: &Json) -> Result<Vec<Located>, String> {
    Ok(sites_of(counter_validator()?, bundle)?
        .into_iter()
        .map(|site| {
            finding(
                bundle,
                SCHEMA_VIOLATION,
                site,
                "a counter is at most 9007199254740991",
            )
        })
        .collect())
}

fn counter_validator() -> Result<&'static Validator, String> {
    static VALIDATOR: OnceLock<Result<Validator, String>> = OnceLock::new();
    VALIDATOR
        .get_or_init(|| {
            let mut documents = Vec::new();
            for text in [
                COMMON,
                SEMANTIC_IR,
                PACKAGE_MANIFEST,
                GRAPH,
                PROFILE,
                MAPPING,
                CONSUMER_POLICY,
            ] {
                let mut document: Value =
                    serde_json::from_str(text).map_err(|error| error.to_string())?;
                limit_counters(&mut document);
                documents.push(document.to_string());
            }
            let dependencies: Vec<&str> = documents.iter().map(String::as_str).collect();
            embedded_schema::validator(BUNDLE, &dependencies)
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Adds the counter limit to the counters of one published schema document.
fn limit_counters(document: &mut Value) {
    let id = document["$id"].as_str().unwrap_or_default().to_owned();
    for (file, name, members) in COUNTERS {
        if !id.ends_with(file) {
            continue;
        }
        for member in *members {
            if let Some(node) = document.pointer_mut(&format!("/$defs/{name}/properties/{member}"))
            {
                node["maximum"] = Value::from(COUNTER_LIMIT);
            }
        }
    }
    if !id.ends_with("semantic-ir.schema.json") {
        return;
    }
    let branches = document
        .pointer_mut("/$defs/constraint/oneOf")
        .and_then(Value::as_array_mut);
    for branch in branches.into_iter().flatten() {
        let lengths = branch
            .pointer("/properties/keyword/enum")
            .and_then(Value::as_array)
            .is_some_and(|names| names.iter().any(|name| name == "minLength"));
        if let Some(operand) = branch
            .pointer_mut("/properties/operands/properties/value")
            .filter(|_| lengths)
        {
            operand["maximum"] = Value::from(COUNTER_LIMIT);
        }
    }
}
