//! FR-149. The module manifest schema against the manifest reader it mirrors.
//!
//! The reader's keys are taken from the reader: each entry type is handed one
//! key that no manifest has, and the refusal names the keys it does read.

use std::collections::{BTreeMap, BTreeSet};

use agent_ix_semantic_schema::MODULE_MANIFEST;
use ix_trace_rs::trace;
use quire_rs::extract::locator::LocatorAssert;
use quire_rs::loader::manifest::Manifest;
use quire_rs::path_query::{PathFamily, PathPolicy, PolicyDisposition};
use quire_rs::traceability as model;
use quire_rs::{EvidenceKindDef, Registry};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

const EVERY_KEY: &str =
    include_str!("../../../fixtures/semantic/v1/module-manifest-reader/every-key.json");
const BROKEN: &str =
    include_str!("../../../fixtures/semantic/v1/module-manifest-reader/broken.json");
const FRONTMATTER: &str =
    include_str!("../../../fixtures/semantic/v1/module-manifest-reader/frontmatter.json");
const PROBE: &str = "key_no_manifest_has";

fn schema() -> Value {
    serde_json::from_str(MODULE_MANIFEST).unwrap()
}

/// Where the schema refuses `manifest`: one JSON pointer for each error.
fn refusals(manifest: &Value) -> Vec<String> {
    jsonschema::draft202012::new(&schema())
        .unwrap()
        .iter_errors(manifest)
        .map(|error| error.instance_path().to_string())
        .collect()
}

/// Why the reader refuses `manifest`, or drops one of its declarations.
fn reader_refusal(manifest: &Value) -> Option<String> {
    let bytes = serde_json::to_vec(manifest).unwrap();
    let schemas = BTreeMap::from([("frontmatter.json".to_owned(), FRONTMATTER.to_owned())]);
    let registry = match Registry::from_inline_parts(&bytes, &schemas) {
        Ok(registry) => registry,
        Err(error) => return Some(error.to_string()),
    };
    if !registry.failures().is_empty() {
        return Some(
            registry
                .failures()
                .iter()
                .map(|failure| failure.reason.as_str())
                .collect::<Vec<_>>()
                .join("; "),
        );
    }
    if let Err(dropped) = registry.require_complete_model() {
        return Some(dropped.to_string());
    }
    registry
        .traceability()
        .is_none()
        .then(|| "the reader read no traceability model".to_owned())
}

#[test]
#[trace(
    "TC-2650",
    "FR-149-AC-12",
    "FR-149-AC-17",
    "FR-149-AC-18",
    "FR-149-AC-19",
    "FR-149-AC-20",
    "FR-149-AC-21"
)]
fn tc_2650_a_manifest_with_every_key_is_accepted_and_loaded_whole() {
    let manifest: Value = serde_json::from_str(EVERY_KEY).unwrap();
    assert_eq!(refusals(&manifest), Vec::<String>::new());
    assert_eq!(reader_refusal(&manifest), None);

    let declared = schema()["$defs"]["TraceabilityModel"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>();
    let written = manifest["traceability"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<BTreeSet<_>>();
    assert_eq!(
        written, declared,
        "the fixture leaves a traceability key out"
    );
}

/// Apply one change of `broken.json`.
fn broken(manifest: &Value, change: &Value) -> Value {
    let mut manifest = manifest.clone();
    let (path, value) = match change.get("set") {
        Some(path) => (path, Some(change["value"].clone())),
        None => (&change["remove"], None),
    };
    let (parent, key) = path.as_str().unwrap().rsplit_once('/').unwrap();
    let parent = manifest.pointer_mut(parent).unwrap().as_object_mut();
    match value {
        Some(value) => {
            parent.unwrap().insert(key.to_owned(), value);
        }
        None => assert!(parent.unwrap().remove(key).is_some(), "{change}"),
    }
    manifest
}

#[test]
#[trace(
    "TC-2651",
    "FR-149-AC-13",
    "FR-149-AC-17",
    "FR-149-AC-18",
    "FR-149-AC-19",
    "FR-149-AC-20",
    "FR-149-AC-21"
)]
fn tc_2651_each_broken_rule_is_refused_by_the_schema_and_by_the_reader() {
    let manifest: Value = serde_json::from_str(EVERY_KEY).unwrap();
    let changes: Vec<Value> = serde_json::from_str(BROKEN).unwrap();
    // Unchanged, the manifest is accepted by both, so a refusal below is the
    // change's.
    assert_eq!(reader_refusal(&manifest), None);
    let mut failed = Vec::new();
    for change in &changes {
        let rule = change["rule"].as_str().unwrap();
        let at = change["refused_at"].as_str().unwrap();
        let manifest = broken(&manifest, change);
        let found = refusals(&manifest);
        if !found
            .iter()
            .any(|path| path == at || path.starts_with(&format!("{at}/")))
        {
            failed.push(format!("{rule}: the schema refused at {found:?}, not {at}"));
        }
        if reader_refusal(&manifest).is_none() {
            failed.push(format!("{rule}: the reader accepted it"));
        }
    }
    assert!(!changes.is_empty());
    assert_eq!(failed, Vec::<String>::new());
}

/// The keys `T` reads, from its refusal of a key it does not read.
fn keys_of<T: DeserializeOwned>(input: Value) -> BTreeSet<String> {
    let error = match serde_json::from_value::<T>(input) {
        Ok(_) => panic!("{} accepts any key", std::any::type_name::<T>()),
        Err(error) => error.to_string(),
    };
    let (_, expected) = error
        .split_once(&format!("unknown field `{PROBE}`, expected "))
        .unwrap_or_else(|| panic!("{}: {error}", std::any::type_name::<T>()));
    expected
        .split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn probe() -> Value {
    json!({ PROBE: null })
}

/// The keys the reader declares, by the schema definition that mirrors it.
fn reader_keys() -> BTreeMap<&'static str, BTreeSet<String>> {
    let inside = |key: &str| json!({ key: probe() });
    let tagged = |kind: &str| json!({ "kind": kind, PROBE: null });
    let mut assertion = keys_of::<model::TableAssertion>(tagged("unique_ids"));
    assertion.extend(keys_of::<model::TableAssertion>(tagged(
        "all_pairs_unequal",
    )));
    assertion.insert("kind".to_owned());
    let marker = || keys_of::<model::TraceMarkerForm>(probe());
    // One type reads all three tag lists, and it refuses `entry_paths` outside
    // a shell marker (two changes of `broken.json`).
    let tag_form = || {
        let mut keys = marker();
        keys.remove("entry_paths");
        keys
    };

    BTreeMap::from([
        ("", keys_of::<Manifest>(probe())),
        ("EvidenceKindEntry", keys_of::<EvidenceKindDef>(probe())),
        ("LocatorAssert", keys_of::<LocatorAssert>(probe())),
        (
            "KeyProduct",
            keys_of::<LocatorAssert>(inside("key_product")),
        ),
        (
            "ColumnSource",
            keys_of::<LocatorAssert>(json!({ "key_product": { "keys": { "Id": probe() } } })),
        ),
        (
            "TraceabilityModel",
            keys_of::<model::TraceabilityModel>(probe()),
        ),
        ("TraceTarget", keys_of::<model::TraceTarget>(probe())),
        (
            "ChildValueWarning",
            keys_of::<model::ChildValueWarning>(probe()),
        ),
        ("TableAssertion", assertion),
        (
            "DocumentReference",
            keys_of::<model::DocumentReference>(probe()),
        ),
        (
            "StatusVocabulary",
            keys_of::<model::StatusVocabulary>(probe()),
        ),
        (
            "TraceTagGrammar",
            keys_of::<model::TraceTagGrammar>(probe()),
        ),
        ("TraceMarkerForm", marker()),
        ("TraceImplementsForm", tag_form()),
        ("TraceFormalizesForm", tag_form()),
        (
            "TraceIdQualifier",
            keys_of::<model::TraceIdQualifier>(probe()),
        ),
        (
            "ColumnVocabularies",
            keys_of::<model::ColumnVocabularies>(probe()),
        ),
        (
            "ObligationSource",
            keys_of::<model::ObligationSource>(probe()),
        ),
        (
            "CombinatorialColumns",
            keys_of::<model::CombinatorialColumns>(probe()),
        ),
        (
            "RequiredRelation",
            keys_of::<model::RequiredRelation>(probe()),
        ),
        (
            "VocabularyCoverage",
            keys_of::<model::VocabularyCoverage>(probe()),
        ),
        ("CarriedField", keys_of::<model::CarriedField>(probe())),
        (
            "FieldConsistency",
            keys_of::<model::FieldConsistency>(probe()),
        ),
        ("ViaHop", keys_of::<model::FieldConsistency>(inside("via"))),
        (
            "OrderFrom",
            keys_of::<model::FieldConsistency>(inside("order_from")),
        ),
        ("RequiredField", keys_of::<model::RequiredField>(probe())),
        ("VocabularyRule", keys_of::<model::VocabularyRule>(probe())),
        ("FieldLimit", keys_of::<model::FieldLimit>(probe())),
        ("FieldLimitBound", keys_of::<model::Limit>(probe())),
        ("RecordLink", keys_of::<model::RecordLink>(probe())),
        ("RowOrder", keys_of::<model::RowOrder>(probe())),
        ("LinkAgreement", keys_of::<model::LinkAgreement>(probe())),
        ("ItemTable", keys_of::<model::ItemTable>(probe())),
        ("RowNames", keys_of::<model::RowNames>(probe())),
        ("NamePlace", keys_of::<model::NamePlace>(probe())),
        ("SingleOwner", keys_of::<model::SingleOwner>(probe())),
        ("FlowRule", keys_of::<model::FlowRule>(probe())),
        ("FlowCondition", keys_of::<model::FlowCondition>(probe())),
        ("FlowStep", keys_of::<model::FlowStep>(probe())),
        (
            "FlowRemediation",
            keys_of::<model::FlowRemediation>(probe()),
        ),
        (
            "FlowAddRemediation",
            keys_of::<model::FlowRemediation>(inside("adds")),
        ),
        (
            "FlowSetRemediation",
            keys_of::<model::FlowRemediation>(inside("sets")),
        ),
        (
            "FlowRemoveRemediation",
            keys_of::<model::FlowRemediation>(inside("removes")),
        ),
        ("PathPolicy", keys_of::<PathPolicy>(probe())),
        ("PolicyDisposition", keys_of::<PolicyDisposition>(probe())),
        ("PathFamily", keys_of::<PathFamily>(probe())),
    ])
}

/// Every definition reachable from `node`.
fn reachable<'a>(schema: &'a Value, node: &'a Value, found: &mut BTreeSet<&'a str>) {
    match node {
        Value::Object(map) => {
            if let Some(name) = node["$ref"]
                .as_str()
                .and_then(|r| r.strip_prefix("#/$defs/"))
            {
                if found.insert(name) {
                    reachable(schema, &schema["$defs"][name], found);
                }
            }
            map.values()
                .for_each(|value| reachable(schema, value, found));
        }
        Value::Array(items) => items.iter().for_each(|item| reachable(schema, item, found)),
        _ => {}
    }
}

#[test]
#[trace("TC-2652", "FR-149-AC-14")]
fn tc_2652_the_schema_and_the_reader_declare_the_same_keys() {
    let schema = schema();
    let reader = reader_keys();
    let declared = |name: &str| {
        let node = match name {
            "" => &schema,
            name => &schema["$defs"][name],
        };
        node["properties"]
            .as_object()
            .unwrap_or_else(|| panic!("{name} has no properties"))
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>()
    };
    for (name, keys) in &reader {
        assert_eq!(&declared(name), keys, "`{name}` (empty: the manifest root)");
    }

    // A definition under `traceability` that no line above compares would let
    // a key pass unseen. The reader checks the two conditions and the endpoint
    // test by hand and names no key list for them.
    let mut found = BTreeSet::new();
    reachable(&schema, &schema["$defs"]["TraceabilityModel"], &mut found);
    let uncompared = found
        .into_iter()
        .filter(|name| schema["$defs"][name]["properties"].is_object())
        .filter(|name| !reader.contains_key(name))
        .collect::<Vec<_>>();
    assert_eq!(
        uncompared,
        ["EdgeCondition", "EndpointTest", "WhereSelector"]
    );
}
