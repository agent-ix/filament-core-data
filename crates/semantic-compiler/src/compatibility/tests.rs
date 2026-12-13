use std::collections::BTreeSet;
use std::path::Path;

use ix_trace_rs::trace;
use serde_json::{json, Value};

use super::{diff, normalize, normalized_bytes, parse, DiffError, Disposition, FAMILY_MAP};

const SOURCE: &str = "ix://agent-ix/assurance/source";

fn pair_document() -> Value {
    json!({"contractVersion": "2.0.0", "source": {"identity": SOURCE}, "types": []})
}

#[trace(
    "FR-051-AC-1",
    "FR-051-AC-2",
    "FR-051-AC-5",
    "FR-051-AC-11",
    "FR-051-AC-15"
)]
#[test]
fn published_cases_keep_their_dispositions_families_and_schema() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let case_index: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/semantic/v1/compatibility/cases.json"
    ))
    .expect("published case index");
    let map: Value = serde_json::from_str(FAMILY_MAP).expect("published family map");
    let mut families = BTreeSet::new();
    for entry in case_index.as_array().expect("cases") {
        let id = entry["id"].as_str().expect("case id");
        let fixture = path.join(format!(
            "test/fixtures/compiler/compatibility/cases/{id}.json"
        ));
        let case: Value = serde_json::from_slice(&std::fs::read(fixture).expect("fixed case"))
            .expect("case JSON");
        let report = diff(&case["old"], &case["new"], &case["request"])
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        let report_value = serde_json::to_value(&report).expect("report JSON");
        assert_eq!(
            report_value["aggregateDisposition"], entry["expected"],
            "{id}"
        );
        let observed_family = entry["family"].as_str().expect("observed family");
        assert!(map["families"].get(observed_family).is_some(), "{id}");
        // The published unknown-consumer row names the generated API gate.
        // Its constructed pair actually adds a field without backend advice.
        let observed_family = if id == "unknown-consumer" {
            "field"
        } else {
            observed_family
        };
        let expected = &map["families"][observed_family];
        let unowned_vocabulary =
            matches!(observed_family, "constraint-vocabulary" | "kernel-scalar");
        assert!(
            report_value["changes"]
                .as_array()
                .expect("changes")
                .iter()
                .any(|change| {
                    change["family"] == expected["family"]
                        && change["surface"] == expected["surface"]
                        && (!unowned_vocabulary
                            || change["identity"] == "ix://agent-ix/filament-core-data/vocabulary")
                }),
            "{id}: {report:?}"
        );
        families.extend(report.changes.iter().map(|change| change.family.clone()));
        assert!(report_value.get("oldFingerprint").is_none());
        assert!(report_value.get("newFingerprint").is_none());
        let repeated = diff(&case["old"], &case["new"], &case["request"]).expect("repeated diff");
        assert_eq!(
            serde_json::to_vec(&report).unwrap(),
            serde_json::to_vec(&repeated).unwrap(),
            "{id}"
        );
    }
    let schema: Value = serde_json::from_str(agent_ix_semantic_schema::COMPATIBILITY_REPORT)
        .expect("report schema");
    let declared = schema
        .pointer("/properties/changes/items/properties/family/enum")
        .and_then(Value::as_array)
        .expect("families")
        .iter()
        .map(|family| family.as_str().expect("family name").to_owned())
        .collect::<BTreeSet<_>>();
    assert_eq!(families, declared);
}

#[trace("FR-051-AC-3", "FR-051-AC-4", "FR-051-AC-6")]
#[test]
fn evidence_and_required_gates_are_explicit() {
    let mut next = pair_document();
    let old = next.clone();
    let report = diff(&old, &next, &Value::Null).expect("identical docs");
    assert_eq!(report.changes.len(), 1);
    assert_eq!(report.changes[0].identity, SOURCE);
    assert_eq!(report.changes[0].family, "documentation");
    assert_eq!(report.aggregate_disposition, Disposition::Patch);
    for family in [
        "profile",
        "authority",
        "mapping",
        "loss",
        "protobuf-reservation",
        "generated-api",
        "constraint-vocabulary",
        "kernel-scalar",
    ] {
        assert!(
            report
                .required_gates
                .iter()
                .any(|entry| entry.contains(family)),
            "{family}"
        );
    }
    next["types"] = json!([{"identity": "ix://agent-ix/assurance/type/New", "displayName": "New"}]);
    let options = json!({
        "consumerEvidenceStatus": "unknown",
        "consumerPolicies": [{"consumer": "client", "unknownExtensions": "reject"}],
        "targetResults": {
            "*": [{"target": "rust", "disposition": "invalid"}],
            "ix://agent-ix/assurance/type/New": [{"target": "typescript", "disposition": "breaking"}]
        },
        "retainedBridges": ["quoin-manifest-legacy-v1", "avro-v1"]
    });
    let report = diff(&old, &next, &options).expect("target disagreement");
    assert_eq!(report.aggregate_disposition, Disposition::Breaking);
    assert_eq!(report.changes[0].target_results[0].target, "typescript");
    assert_eq!(report.changes[0].affected_consumers, ["client"]);
    assert_eq!(
        report.retained_bridges,
        ["avro-v1", "quoin-manifest-legacy-v1"]
    );
    assert!(!report
        .required_gates
        .iter()
        .any(|gate| gate.contains("generated-api")));
}

#[trace("FR-051-AC-2")]
#[test]
fn graph_observations_distinguish_identity_and_changed_members() {
    for (collection, identity, member, old_member, new_member) in [
        (
            "dimensions",
            "ix://agent-ix/assurance/dimension/Time",
            "base",
            json!(true),
            json!(false),
        ),
        (
            "units",
            "ix://agent-ix/assurance/unit/Second",
            "offset",
            json!("0"),
            json!("1/2"),
        ),
        (
            "dimensionEquivalences",
            "ix://agent-ix/assurance/dimension-equivalence/TimeClockTime",
            "rootScale",
            json!("1"),
            json!("1/2"),
        ),
    ] {
        let old = pair_document();
        let mut added = old.clone();
        added[collection] = json!([{"identity": identity}]);
        added[collection][0][member] = old_member;
        let mut changed = added.clone();
        changed[collection][0][member] = new_member;
        let next_id = format!("{identity}Next");
        let mut renamed = added.clone();
        renamed[collection][0]["identity"] = json!(next_id);
        for (before, next, expected) in [
            (&old, &added, Disposition::Additive),
            (&added, &old, Disposition::Breaking),
            (&added, &changed, Disposition::Breaking),
        ] {
            let report = diff(before, next, &Value::Null).expect("graph report");
            assert_eq!(report.changes.len(), 1, "{collection}");
            let item = &report.changes[0];
            assert_eq!(
                (
                    item.identity.as_str(),
                    item.family.as_str(),
                    item.surface.as_str(),
                    item.disposition
                ),
                (identity, "type", "semantic", expected)
            );
        }
        let report = diff(&added, &renamed, &Value::Null).expect("renamed graph node");
        assert_eq!(report.changes.len(), 2);
        assert_eq!(report.changes[0].identity, identity);
        assert_eq!(report.changes[0].disposition, Disposition::Breaking);
        assert_eq!(report.changes[1].identity, next_id);
        assert_eq!(report.changes[1].disposition, Disposition::Additive);
    }
}

#[trace("FR-051-AC-6", "FR-051-AC-18", "FR-051-AC-19")]
#[test]
fn exact_bounds_and_normalization_preserve_authored_array_order() {
    let mut old = pair_document();
    fn declaration(name: &str, scalar: &str, value: &str) -> Value {
        json!({
            "identity": format!("ix://agent-ix/assurance/type/{name}"),
            "displayName": name,
            "kind": "scalar",
            "scalar": scalar,
            "constraints": [{
                "identity": format!("ix://agent-ix/assurance/constraint/{name}/max"),
                "keyword": "max",
                "operands": {"value": value}
            }]
        })
    }
    old["types"] = json!([
        declaration("Decimal", "decimal", "0.100000000000000000001"),
        declaration("Integer", "integer", "18446744073709551615"),
    ]);
    let mut reordered = old.clone();
    reordered["types"].as_array_mut().unwrap().reverse();
    assert_ne!(
        normalized_bytes(&old).unwrap(),
        normalized_bytes(&reordered).unwrap()
    );
    assert_eq!(
        diff(&old, &reordered, &Value::Null)
            .unwrap()
            .aggregate_disposition,
        Disposition::Patch
    );
    let mut changed = old.clone();
    changed["types"][0]["constraints"][0]["operands"]["value"] = json!("0.100000000000000000002");
    changed["types"][1]["constraints"][0]["operands"]["value"] = json!("18446744073709551614");
    let report = diff(&old, &changed, &Value::Null).unwrap();
    assert_eq!(report.changes.len(), 2);
    assert_eq!(report.changes[0].disposition, Disposition::Conditional);
    assert_eq!(report.changes[1].disposition, Disposition::Breaking);
    changed["types"][1]["constraints"][0]["operands"]["value"] = json!("100");
    let report = diff(&old, &changed, &Value::Null).unwrap();
    assert!(report
        .changes
        .iter()
        .any(|item| item.rationale.contains("safe and wide")));
    let bundle = format!(r#"{{"ir":{old}}}"#);
    assert_eq!(
        normalized_bytes(&old).unwrap(),
        normalize::normalized(&parse(&bundle).unwrap())
    );
}

#[trace("FR-051-AC-5")]
#[test]
fn unsupported_contract_is_a_refusal_on_either_side() {
    let current = pair_document();
    let mut stale = current.clone();
    stale["contractVersion"] = json!("1.0.0");
    for (old, new, side) in [(&stale, &current, "old"), (&current, &stale, "new")] {
        assert_eq!(
            diff(old, new, &Value::Null),
            Err(DiffError::UnsupportedContract {
                side,
                version: "1.0.0".into()
            })
        );
    }
}

#[trace("FR-051-AC-16", "FR-051-AC-17")]
#[test]
fn construct_fields_population_and_frame_have_their_own_identities() {
    const CONSTRUCT: &str = "ix://agent-ix/business/construct/entity";
    const OPERATION: &str = "ix://agent-ix/assurance/type/Artifact/update";
    const POPULATION: &str = "ix://agent-ix/assurance/population/Orders";
    let mut old = pair_document();
    old["constructs"] = json!([{
        "kind": {"module": "agent-ix/business", "name": "entity"},
        "construct": {
            "identity": "identified", "shape": "record",
            "members": {"fields": "required"}, "references": {},
            "rules": ["min_clauses"], "immutable": false, "meaning": "filament.meaning.model.object-type/v1"
        }
    }]);
    old["types"] = json!([{
        "identity": "ix://agent-ix/assurance/type/Artifact", "displayName": "Artifact", "kind": "record",
        "operations": [{"identity": OPERATION, "frame": {"modifies": []}}]
    }]);
    old["populations"] = json!([{
        "identity": POPULATION, "kind": {"module": "agent-ix/business", "name": "population"},
        "members": ["ix://agent-ix/assurance/type/Artifact"], "extent": "closed"
    }]);

    for (member, replacement) in [
        ("identity", json!("none")),
        ("shape", json!("interface")),
        ("members", json!({"fields": "optional"})),
        ("rules", json!([])),
        ("references", json!({"members": ["item"]})),
        ("immutable", json!(true)),
        ("meaning", json!("filament.meaning.model.value-type/v1")),
    ] {
        let mut new = old.clone();
        new["constructs"][0]["construct"][member] = replacement;
        let report = diff(&old, &new, &Value::Null).expect("construct report");
        assert_eq!(report.changes.len(), 1, "{member}");
        assert_eq!(report.changes[0].identity, CONSTRUCT, "{member}");
        assert_eq!(
            report.changes[0].disposition,
            Disposition::Breaking,
            "{member}"
        );
        assert!(report.changes[0].rationale.contains(member));
    }

    let mut new = old.clone();
    new["types"][0]["operations"][0]["frame"]["modifies"] = json!(["self.count"]);
    new["populations"][0]["extent"] = json!("open");
    let report = diff(&old, &new, &Value::Null).expect("frame and population report");
    assert_eq!(
        report
            .changes
            .iter()
            .map(|change| (
                change.identity.as_str(),
                change.family.as_str(),
                change.disposition
            ))
            .collect::<Vec<_>>(),
        [
            (POPULATION, "type", Disposition::Breaking),
            (OPERATION, "type", Disposition::Breaking)
        ]
    );
}

#[trace("FR-051-AC-2", "FR-051-AC-15")]
#[test]
fn tuple_change_follows_position_and_resolved_reference() {
    const POSITION: &str = "ix://agent-ix/assurance/type/Pair/first";
    let mut old = pair_document();
    old["types"] = json!([
        {
            "identity": "ix://agent-ix/assurance/type/Number",
            "displayName": "Number",
            "kind": "alias",
            "target": "ix://filament/native/Integer"
        },
        {
            "identity": "ix://agent-ix/assurance/type/Pair",
            "displayName": "Pair",
            "kind": {"module": "agent-ix/foundation", "name": "tuple"},
            "positions": [{"identity": POSITION, "typeRef": "ix://agent-ix/assurance/type/Number"}]
        }
    ]);
    let mut new = old.clone();
    new["types"][0]["target"] = json!("ix://filament/native/Boolean");
    let report = diff(&old, &new, &Value::Null).expect("tuple report");
    let position = report
        .changes
        .iter()
        .find(|change| change.identity == POSITION)
        .expect("position change");
    assert_eq!(position.disposition, Disposition::Breaking);
    assert_eq!(position.family, "type");
}

#[trace("TC-1982", "FR-157-AC-17")]
#[test]
fn adding_removing_or_changing_fails_is_breaking() {
    const OPERATION: &str = "ix://agent-ix/assurance/type/Artifact/update";
    let document = |fails: Option<&str>| {
        let mut operation = json!({"identity": OPERATION});
        if let Some(type_ref) = fails {
            operation["fails"] = json!({"typeRef": type_ref});
        }
        let mut document = pair_document();
        document["types"] = json!([{
            "identity": "ix://agent-ix/assurance/type/Artifact", "displayName": "Artifact",
            "kind": "record", "operations": [operation]
        }]);
        document
    };
    let none = document(None);
    let first = document(Some("ix://agent-ix/assurance/type/Rejected"));
    let second = document(Some("ix://agent-ix/assurance/type/Refused"));
    assert!(diff(&first, &first, &Value::Null)
        .expect("unchanged report")
        .changes
        .iter()
        .all(|change| change.identity != OPERATION));
    for (before, after) in [(&none, &first), (&first, &none), (&first, &second)] {
        let report = diff(before, after, &Value::Null).expect("fails report");
        assert_eq!(
            report
                .changes
                .iter()
                .map(|change| (change.identity.as_str(), change.disposition))
                .collect::<Vec<_>>(),
            [(OPERATION, Disposition::Breaking)]
        );
    }
}
