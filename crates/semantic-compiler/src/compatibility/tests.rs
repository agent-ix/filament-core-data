use std::collections::BTreeSet;
use std::path::Path;

use ix_trace_rs::trace;
use serde_json::{json, Value};

use super::{diff, normalize, normalized_bytes, parse, DiffError, Disposition, FAMILY_MAP};

const SOURCE: &str = "ix://agent-ix/assurance/source";

fn pair_document() -> Value {
    json!({"contractVersion": "2.0.0", "source": {"identity": SOURCE}, "types": []})
}

#[trace("FR-051-AC-41")]
#[test]
fn unknown_record_policy_transitions_agree() {
    let document = |policy: &str| {
        let mut document = pair_document();
        document["types"] = json!([{
            "identity": "ix://agent-ix/assurance/source/Record",
            "kind": "record",
            "fields": [],
            "unknownPolicy": policy
        }]);
        document
    };
    let reader = |document: &Value| {
        agent_ix_semantic_ir::json::parse(&json!({"ir": document}).to_string()).unwrap()
    };
    for old in ["preserve", "surface", "reject"] {
        for new in ["preserve", "surface", "reject"] {
            let old_document = document(old);
            let new_document = document(new);
            let expected = if old == new {
                Disposition::Patch
            } else if new == "reject" {
                Disposition::Breaking
            } else {
                Disposition::Conditional
            };
            let report = diff(&old_document, &new_document, &Value::Null).unwrap();
            assert_eq!(report.aggregate_disposition, expected, "{old} to {new}");
            let reader_result = agent_ix_semantic_ir::compat::classify(
                &reader(&old_document),
                &reader(&new_document),
                true,
                true,
            );
            assert_eq!(
                serde_json::to_value(expected).unwrap(),
                reader_result.as_str(),
                "{old} to {new}"
            );
        }
    }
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
        if id == "target-disagreement" {
            let field = report
                .changes
                .iter()
                .find(|change| change.family == "field")
                .unwrap();
            assert_eq!(field.disposition, Disposition::Conditional);
            assert!(field.target_results.is_empty());
            let artifact = report
                .changes
                .iter()
                .find(|change| change.family == "generated-api")
                .unwrap();
            assert_eq!(artifact.disposition, Disposition::Breaking);
            assert_eq!(artifact.target_results.len(), 3);
        }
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

#[trace("FR-051-AC-1")]
#[test]
fn an_upper_bound_of_negative_zero_narrows_like_zero() {
    let record = |upper: &str| {
        let mut document = pair_document();
        document["types"] = json!([string_type("Name"), {
            "identity": named("Record"),
            "kind": "record",
            "fields": [{
                "identity": named("Record/names"),
                "name": "names",
                "typeRef": named("Name"),
                "multiplicity": {
                    "lower": 0,
                    "upper": serde_json::from_str::<Value>(upper).unwrap()
                }
            }]
        }]);
        document
    };
    let report = diff(&record("3"), &record("-0"), &Value::Null).unwrap();
    assert_eq!(report.aggregate_disposition, Disposition::Breaking);
    assert_eq!(
        report,
        diff(&record("3"), &record("0"), &Value::Null).unwrap()
    );
}

#[trace("FR-051-AC-18")]
#[test]
fn a_decimal_scale_of_negative_zero_compares_like_zero() {
    let money = |precision: u8, scale: &str| {
        let mut document = pair_document();
        document["types"] = json!([{
            "identity": named("Money"),
            "kind": "scalar",
            "scalar": "decimal",
            "constraints": [],
            "decimal": {
                "precision": precision,
                "scale": serde_json::from_str::<Value>(scale).unwrap()
            }
        }]);
        document
    };
    assert_eq!(
        aggregate(&money(5, "0"), &money(7, "-0"), &Value::Null),
        Disposition::Conditional
    );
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
    assert_eq!(report.aggregate_disposition, Disposition::Invalid);
    assert_eq!(report.changes.len(), 2);
    let [artifact, declaration] = &report.changes[..] else {
        unreachable!("the report contains the artifact and declaration changes");
    };
    assert_eq!(artifact.identity, SOURCE);
    assert_eq!(artifact.family, "generated-api");
    assert_eq!(artifact.disposition, Disposition::Invalid);
    assert_eq!(artifact.target_results[0].target, "rust");
    assert_eq!(declaration.disposition, Disposition::Breaking);
    assert_eq!(declaration.target_results[0].target, "typescript");
    assert_eq!(declaration.affected_consumers, ["client"]);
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
            "decimal": (scalar == "decimal").then(|| json!({"precision": 38, "scale": 21})),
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
    let mut decimal_only = old.clone();
    decimal_only["types"][0] = changed["types"][0].clone();
    let narrower = diff(&decimal_only, &old, &Value::Null).unwrap();
    assert_eq!(narrower.aggregate_disposition, Disposition::Breaking);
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

#[trace("TC-2631", "FR-051-AC-46")]
#[test]
fn an_unchanged_position_moves_with_the_type_its_alias_reaches() {
    const POSITION: &str = "ix://agent-ix/assurance/type/Pair/p0";
    let document = |target: &str| {
        let mut document = pair_document();
        document["types"] = json!([
            string_type("Text"),
            {"identity": named("Words"), "displayName": "Words", "kind": "alias",
             "target": named("Text"), "constraints": []},
            {"identity": named("Strict"), "displayName": "Strict", "kind": "alias",
             "target": named("Text"), "constraints": [{
                "identity": "ix://agent-ix/assurance/constraint/strict-min",
                "keyword": "minLength", "operands": {"value": 1},
                "appliesTo": named("Strict")
            }]},
            {"identity": named("Part"), "displayName": "Part", "kind": "alias",
             "target": target, "constraints": []},
            {"identity": named("Pair"), "displayName": "Pair",
             "kind": {"module": "agent-ix/foundation", "name": "tuple"},
             "positions": [{"identity": POSITION, "typeRef": named("Part")}]}
        ]);
        document
    };
    let native = |name: &str| format!("ix://filament/native/{name}");
    for (from, to, alias, position) in [
        (
            native("Float32"),
            native("Float64"),
            Disposition::Conditional,
            Some(Disposition::Breaking),
        ),
        (
            native("Integer"),
            named("Text"),
            Disposition::Breaking,
            Some(Disposition::Breaking),
        ),
        (named("Text"), named("Words"), Disposition::Patch, None),
        (named("Text"), named("Strict"), Disposition::Breaking, None),
    ] {
        let report = diff(&document(&from), &document(&to), &Value::Null).expect("tuple report");
        let worst = |identity: &str| {
            report
                .changes
                .iter()
                .filter(|change| change.identity == identity)
                .map(|change| change.disposition)
                .max()
        };
        assert_eq!(worst(&named("Part")), Some(alias), "{from} to {to}");
        assert_eq!(worst(POSITION), position, "{from} to {to}");
        assert_eq!(
            Some(report.aggregate_disposition),
            position.max(Some(alias)),
            "{from} to {to}"
        );
    }
}

const HOST: &str = "ix://agent-ix/assurance/type/Host";
const NODE: &str = "ix://agent-ix/assurance/node/Member";

fn string_type(name: &str) -> Value {
    json!({
        "identity": format!("ix://agent-ix/assurance/type/{name}"),
        "displayName": name,
        "kind": "scalar",
        "scalar": "string",
        "constraints": []
    })
}

fn named(name: &str) -> String {
    format!("ix://agent-ix/assurance/type/{name}")
}

fn aggregate(old: &Value, new: &Value, request: &Value) -> Disposition {
    diff(old, new, request)
        .unwrap_or_else(|error| panic!("{error}"))
        .aggregate_disposition
}

fn schema_members(definition: &Value) -> Vec<String> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut shapes = vec![definition];
    while let Some(shape) = shapes.pop() {
        if let Some(properties) = shape["properties"].as_object() {
            names.extend(properties.keys().cloned());
        }
        if let Some(branches) = shape["oneOf"].as_array() {
            shapes.extend(branches);
        }
    }
    names.remove("identity");
    names.into_iter().collect()
}

/// Which classification a changed member must receive.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Expect {
    Breaking,
    Unknown,
    Patch,
    /// Classified by its own rows, which the other tests in this module cover.
    Elsewhere,
}

/// A document whose node of `kind` carries `member`, or lacks it for `None`.
fn hosted(kind: &str, member: &str, value: Option<&Value>) -> Value {
    let set = |node: &mut Value| {
        if let Some(value) = value {
            node[member] = value.clone();
        }
    };
    let mut node = json!({"identity": NODE});
    set(&mut node);
    let mut document = pair_document();
    let host = |extra: Value| {
        let mut host = json!({
            "identity": HOST,
            "displayName": "Host",
            "kind": "record"
        });
        for (key, member) in extra.as_object().expect("extra members") {
            host[key] = member.clone();
        }
        host
    };
    match kind {
        "document" => set(&mut document),
        "package" => {
            document["package"] = json!({"identity": "ix://agent-ix/assurance/package"});
            set(&mut document["package"]);
        }
        "construct" | "constructDeclaration" => {
            let mut entry = json!({
                "kind": {"module": "agent-ix/business", "name": "entity"},
                "construct": {"identity": "none"}
            });
            set(if kind == "construct" {
                &mut entry
            } else {
                &mut entry["construct"]
            });
            document["constructs"] = json!([entry]);
        }
        "extension" => document["extensions"] = json!([node]),
        "type" => {
            let mut host = host(json!({}));
            set(&mut host);
            document["types"] = json!([host]);
        }
        "field" => document["types"] = json!([host(json!({"fields": [node]}))]),
        "variant" => {
            document["types"] = json!([host(json!({"kind": "enum", "variants": [node]}))]);
        }
        "position" => {
            document["types"] = json!([host(json!({
                "kind": {"module": "agent-ix/foundation", "name": "tuple"},
                "positions": [node]
            }))]);
        }
        "relationship" => document["types"] = json!([host(json!({"relationships": [node]}))]),
        "operation" => document["types"] = json!([host(json!({"operations": [node]}))]),
        "clause" => document["types"] = json!([host(json!({"clauses": [node]}))]),
        "constraint" => document["types"] = json!([host(json!({"constraints": [node]}))]),
        "population" => document["populations"] = json!([node]),
        "dimension" => document["dimensions"] = json!([node]),
        "unit" => document["units"] = json!([node]),
        "dimensionEquivalence" => document["dimensionEquivalences"] = json!([node]),
        other => panic!("unknown node kind {other}"),
    }
    document
}

/// The classification each schema member of a node kind must receive. A
/// member the table does not name is a schema change nobody classified.
fn expected_for(kind: &str, member: &str) -> Option<Expect> {
    use Expect::{Breaking, Elsewhere, Patch, Unknown};
    let table: &[(&str, Expect)] = match kind {
        "document" => &[
            ("contractVersion", Elsewhere),
            ("package", Elsewhere),
            ("dimensions", Elsewhere),
            ("units", Elsewhere),
            ("types", Elsewhere),
            ("populations", Elsewhere),
            ("constructs", Elsewhere),
            ("extensions", Elsewhere),
            ("canonicalization", Patch),
            ("source", Patch),
            ("occurrences", Patch),
        ],
        "package" => &[
            ("version", Patch),
            ("mappingVersions", Patch),
            ("profileVersions", Patch),
        ],
        "extension" => &[
            ("required", Elsewhere),
            ("version", Unknown),
            ("capability", Unknown),
            ("payload", Unknown),
        ],
        "type" => &[
            ("displayName", Patch),
            ("origin", Patch),
            ("kind", Elsewhere),
            ("scalar", Elsewhere),
            ("decimal", Elsewhere),
            ("target", Elsewhere),
            ("items", Elsewhere),
            ("values", Elsewhere),
            ("supertypes", Elsewhere),
            ("abstract", Elsewhere),
            ("unknownPolicy", Elsewhere),
            ("fields", Elsewhere),
            ("variants", Elsewhere),
            ("positions", Elsewhere),
            ("constraints", Elsewhere),
            ("relationships", Elsewhere),
            ("operations", Elsewhere),
            ("clauses", Elsewhere),
            ("roles", Unknown),
            ("stateField", Breaking),
            ("extensions", Unknown),
            ("textProfile", Unknown),
            ("unit", Unknown),
            ("identityFields", Unknown),
            ("owner", Unknown),
            ("members", Unknown),
            ("occurrenceField", Unknown),
            ("states", Unknown),
            ("transitions", Unknown),
            ("steps", Unknown),
            ("persists", Unknown),
            ("vocabulary", Unknown),
            ("direction", Unknown),
            ("interfaceType", Unknown),
            ("multiplicity", Unknown),
            ("declaredType", Unknown),
            ("flowDirection", Unknown),
            ("sourceEnd", Unknown),
            ("targetEnd", Unknown),
            ("sourceElement", Unknown),
            ("targetElement", Unknown),
            ("featureOrder", Unknown),
            ("inner", Unknown),
            ("keys", Unknown),
            ("bound", Unknown),
        ],
        "field" => &[
            ("origin", Patch),
            ("typeRef", Elsewhere),
            ("decimal", Elsewhere),
            ("presence", Elsewhere),
            ("nullable", Elsewhere),
            ("defaultKind", Elsewhere),
            ("defaultValue", Elsewhere),
            ("multiplicity", Elsewhere),
            ("unit", Elsewhere),
            ("subsets", Elsewhere),
            ("redefines", Elsewhere),
            ("constraints", Elsewhere),
            ("name", Unknown),
            ("extensions", Unknown),
            ("textProfile", Unknown),
        ],
        "variant" => &[
            ("origin", Patch),
            ("payloadType", Elsewhere),
            ("name", Unknown),
        ],
        "position" => &[("origin", Patch), ("typeRef", Elsewhere)],
        "relationship" => &[
            ("origin", Patch),
            ("category", Breaking),
            ("composite", Breaking),
            ("direction", Breaking),
            ("sourceEnd", Breaking),
            ("targetEnd", Breaking),
        ],
        "operation" => &[
            ("origin", Patch),
            ("name", Breaking),
            ("params", Breaking),
            ("returns", Breaking),
            ("fails", Breaking),
            ("pre", Breaking),
            ("post", Breaking),
            ("frame", Breaking),
            ("redefines", Breaking),
        ],
        "clause" => &[
            ("origin", Patch),
            ("sourceSpan", Patch),
            ("language", Breaking),
            ("clauseId", Breaking),
            ("text", Unknown),
        ],
        "constraint" => &[
            ("origin", Patch),
            ("diagnosticCode", Patch),
            ("keyword", Elsewhere),
            ("operands", Elsewhere),
            ("appliesTo", Unknown),
        ],
        "population" => &[
            ("origin", Patch),
            ("displayName", Patch),
            ("kind", Breaking),
            ("members", Breaking),
            ("extent", Breaking),
            ("symmetric", Breaking),
        ],
        "dimension" => &[
            ("origin", Patch),
            ("name", Breaking),
            ("base", Breaking),
            ("terms", Breaking),
        ],
        "unit" => &[
            ("origin", Patch),
            ("name", Breaking),
            ("dimension", Breaking),
            ("target", Breaking),
            ("scale", Breaking),
            ("offset", Breaking),
        ],
        "dimensionEquivalence" => &[
            ("origin", Patch),
            ("dimensions", Breaking),
            ("rootScale", Breaking),
        ],
        "construct" => &[
            ("kind", Elsewhere),
            ("construct", Elsewhere),
            ("moduleVersion", Unknown),
        ],
        "constructDeclaration" => &[
            ("shape", Breaking),
            ("members", Breaking),
            ("rules", Breaking),
            ("references", Breaking),
            ("immutable", Breaking),
            ("meaning", Breaking),
        ],
        other => panic!("unknown node kind {other}"),
    };
    table
        .iter()
        .find(|(name, _)| *name == member)
        .map(|(_, expect)| *expect)
}

#[trace(
    "TC-2632",
    "FR-051-AC-17",
    "FR-051-AC-24",
    "FR-051-AC-29",
    "FR-051-AC-35",
    "FR-051-AC-37",
    "FR-051-AC-38",
    "FR-051-AC-39",
    "FR-051-AC-43"
)]
#[test]
fn every_schema_member_is_classified_or_declared_non_semantic() {
    let schema: Value = serde_json::from_str(agent_ix_semantic_schema::SEMANTIC_IR).expect("IR");
    let common: Value = serde_json::from_str(agent_ix_semantic_schema::COMMON).expect("common");
    let defs = &schema["$defs"];
    let nodes = [
        ("document", schema.clone()),
        ("package", schema["properties"]["package"].clone()),
        ("extension", common["$defs"]["extension"].clone()),
        ("type", defs["typeDefinition"].clone()),
        ("field", defs["field"].clone()),
        ("variant", defs["variant"].clone()),
        ("position", defs["position"].clone()),
        ("relationship", defs["relationship"].clone()),
        ("operation", defs["operation"].clone()),
        ("clause", defs["clause"].clone()),
        ("constraint", defs["constraint"].clone()),
        ("population", defs["population"].clone()),
        ("dimension", defs["dimension"].clone()),
        ("unit", defs["unit"].clone()),
        ("construct", defs["construct"].clone()),
        ("constructDeclaration", defs["constructDeclaration"].clone()),
        (
            "dimensionEquivalence",
            json!({"properties": {"dimensions": {}, "rootScale": {}, "origin": {}}}),
        ),
    ];
    let mut checked = 0;
    for (kind, definition) in nodes {
        let members = schema_members(&definition);
        assert!(!members.is_empty(), "{kind} declares no members");
        for member in members {
            let expect = expected_for(kind, &member)
                .unwrap_or_else(|| panic!("{kind}.{member} has no declared classification"));
            if expect == Expect::Elsewhere {
                continue;
            }
            let (before, after) = if member == "extensions" && kind != "document" {
                (
                    json!([]),
                    json!([{"identity": "ix://agent-ix/assurance/ext/other"}]),
                )
            } else {
                (json!("before"), json!("after"))
            };
            let wanted = match expect {
                Expect::Breaking => Disposition::Breaking,
                Expect::Unknown => Disposition::Unknown,
                Expect::Patch => Disposition::Patch,
                Expect::Elsewhere => unreachable!("skipped above"),
            };
            for (old, new, change) in [
                (Some(&before), Some(&after), "changed"),
                (None, Some(&after), "added"),
                (Some(&after), None, "removed"),
            ] {
                assert_eq!(
                    aggregate(
                        &hosted(kind, &member, old),
                        &hosted(kind, &member, new),
                        &Value::Null
                    ),
                    wanted,
                    "{kind}.{member}: {change}"
                );
            }
            checked += 1;
        }
    }
    assert!(
        checked > 55,
        "the schema walk reached only {checked} members"
    );
}

#[trace("FR-051-AC-24")]
#[test]
fn population_symmetry_is_a_semantic_member() {
    let population = |extra: Value| {
        let mut node = json!({
            "identity": NODE,
            "displayName": "Pop",
            "kind": {"module": "agent-ix/foundation", "name": "thing"},
            "members": [],
            "extent": "closed"
        });
        for (key, member) in extra.as_object().expect("extra members") {
            node[key] = member.clone();
        }
        let mut document = pair_document();
        document["populations"] = json!([node]);
        document
    };
    let absent = population(json!({}));
    let off = population(json!({"symmetric": false}));
    let on = population(json!({"symmetric": true}));
    assert_eq!(
        aggregate(&absent, &off, &Value::Null),
        Disposition::Patch,
        "absent and false are the same"
    );
    assert_eq!(aggregate(&off, &on, &Value::Null), Disposition::Breaking);
    assert_eq!(aggregate(&on, &absent, &Value::Null), Disposition::Breaking);
    assert_eq!(
        aggregate(
            &absent,
            &population(json!({"displayName": "Renamed"})),
            &Value::Null
        ),
        Disposition::Patch
    );
}

#[trace("FR-051-AC-26", "FR-051-AC-36")]
#[test]
fn package_identity_extensions_and_clause_text_have_their_rows() {
    let extension = |identity: &str, required: bool| json!({"identity": identity, "version": "1.0.0", "required": required, "payload": {}});
    let with = |extensions: Vec<Value>| {
        let mut document = pair_document();
        document["package"] = json!({"identity": "ix://agent-ix/assurance/package"});
        document["extensions"] = Value::Array(extensions);
        document
    };
    let none = with(vec![]);
    let optional = with(vec![extension("ix://agent-ix/assurance/ext/a", false)]);
    let required = with(vec![extension("ix://agent-ix/assurance/ext/a", true)]);
    let documentation = with(vec![extension("ix://agent-ix/assurance/ext/doc", true)]);
    for (old, new, wanted, label) in [
        (
            &none,
            &required,
            Disposition::Breaking,
            "required extension added",
        ),
        (
            &none,
            &optional,
            Disposition::Additive,
            "optional extension added",
        ),
        (&optional, &none, Disposition::Breaking, "extension removed"),
        (
            &optional,
            &required,
            Disposition::Breaking,
            "extension made required",
        ),
        (
            &none,
            &documentation,
            Disposition::Patch,
            "documentation extension",
        ),
    ] {
        assert_eq!(aggregate(old, new, &Value::Null), wanted, "{label}");
    }
    let mut renamed = none.clone();
    renamed["package"]["identity"] = json!("ix://agent-ix/assurance/other");
    assert_eq!(
        aggregate(&none, &renamed, &Value::Null),
        Disposition::Breaking,
        "package identity"
    );
}

#[trace(
    "FR-051-AC-20",
    "FR-051-AC-21",
    "FR-051-AC-22",
    "FR-051-AC-23",
    "FR-051-AC-33",
    "FR-051-AC-42"
)]
#[test]
fn member_additions_read_the_policy() {
    let policy = |consumer: &str, extensions: &str, modules: &str| json!({"consumer": consumer, "unknownExtensions": extensions, "unknownModules": modules});
    let host = |kind: &str, key: &str, members: Value| {
        let mut host = json!({
            "identity": HOST, "displayName": "Host", "kind": kind
        });
        host[key] = members;
        let mut document = pair_document();
        document["types"] = json!([host]);
        document
    };
    let optional_field = json!({
        "identity": NODE, "name": "n", "typeRef": named("Text"), "presence": "optional"
    });
    let variant = json!({"identity": NODE, "name": "n"});
    let relationship = json!({
        "identity": NODE, "category": "association", "composite": false, "direction": "forward"
    });
    let subjects = [
        ("optional field", "record", "fields", optional_field),
        ("enum member", "enum", "variants", variant.clone()),
        ("union variant", "union", "variants", variant),
        ("relationship", "record", "relationships", relationship),
    ];
    let cases: [(&str, Vec<Value>, &str, Disposition); 10] = [
        ("no policy", vec![], "current", Disposition::Conditional),
        (
            "preserve",
            vec![policy("c1", "preserve", "preserve")],
            "current",
            Disposition::Additive,
        ),
        (
            "surface",
            vec![policy("c2", "surface", "preserve")],
            "current",
            Disposition::Additive,
        ),
        (
            "reject",
            vec![policy("c3", "reject", "preserve")],
            "current",
            Disposition::Breaking,
        ),
        (
            "unknownModules reject alone",
            vec![policy("c4", "surface", "reject")],
            "current",
            Disposition::Additive,
        ),
        (
            "one rejecting policy among preserving ones",
            vec![
                policy("c5", "preserve", "preserve"),
                policy("c6", "reject", "preserve"),
            ],
            "current",
            Disposition::Breaking,
        ),
        (
            "stale",
            vec![policy("c7", "preserve", "preserve")],
            "stale",
            Disposition::Conditional,
        ),
        (
            "unknown",
            vec![policy("c8", "preserve", "preserve")],
            "unknown",
            Disposition::Unknown,
        ),
        (
            "stale without policy",
            vec![],
            "stale",
            Disposition::Conditional,
        ),
        (
            "unknown without policy",
            vec![],
            "unknown",
            Disposition::Unknown,
        ),
    ];
    for (label, kind, key, member) in subjects {
        let old = host(kind, key, json!([]));
        let new = host(kind, key, json!([member]));
        for (case, policies, status, wanted) in &cases {
            let request = json!({"consumerPolicies": policies, "consumerEvidenceStatus": status});
            let wanted = match key {
                "fields" | "relationships" if *wanted != Disposition::Unknown => {
                    Disposition::Conditional
                }
                "variants" if policies.is_empty() && *status == "current" => Disposition::Breaking,
                _ => *wanted,
            };
            assert_eq!(aggregate(&old, &new, &request), wanted, "{label}: {case}");
        }
    }
}

#[trace("FR-051-AC-42")]
#[test]
fn optional_payload_uses_field_scoped_target_dispositions() {
    let pair: Value = serde_json::from_str(include_str!(
        "../../../../test/fixtures/compiler/compatibility/cases/optional-field-all-open.json"
    ))
    .unwrap();
    let field = "ix://agent-ix/assurance/Artifact/summary";
    for (identity, result, freshness, expected, attached) in [
        (field, "breaking", "current", Disposition::Breaking, true),
        (field, "breaking", "unknown", Disposition::Breaking, true),
        (field, "additive", "current", Disposition::Conditional, true),
        (
            "ix://agent-ix/assurance/Artifact/name",
            "breaking",
            "current",
            Disposition::Conditional,
            false,
        ),
    ] {
        let mut request = pair["request"].clone();
        request["consumerEvidenceStatus"] = json!(freshness);
        request["targetResults"] = json!({identity: [{"target": "reader", "disposition": result}]});
        let report = diff(&pair["old"], &pair["new"], &request).unwrap();
        assert_eq!(report.aggregate_disposition, expected);
        assert_eq!(report.changes.len(), 1);
        let change = &report.changes[0];
        assert_eq!(change.identity, field);
        assert_eq!(change.target_results.len(), usize::from(attached));
    }
}

#[trace("FR-051-AC-25", "FR-051-AC-27", "FR-051-AC-28", "FR-051-AC-40")]
#[test]
fn type_reference_moves_resolve_through_aliases_only() {
    let constrained = json!({
        "identity": named("Strict"), "displayName": "Strict", "kind": "alias",
        "target": named("Text"),
        "constraints": [{
            "identity": "ix://agent-ix/assurance/constraint/min", "keyword": "minLength",
            "operands": {"value": 1}, "appliesTo": named("Strict")
        }]
    });
    let types = |host: Value| {
        let mut document = pair_document();
        document["types"] = json!([
            string_type("Text"),
            string_type("Other"),
            {"identity": named("Named"), "displayName": "Named", "kind": "alias",
             "target": named("Text"), "constraints": [{
                "identity": "ix://agent-ix/assurance/constraint/named-min",
                "keyword": "minLength", "operands": {"value": 1},
                "appliesTo": named("Named")
            }]},
            {"identity": named("Titled"), "displayName": "Titled", "kind": "alias",
             "target": named("Text"), "constraints": [{
                "identity": "ix://agent-ix/assurance/constraint/titled-min",
                "keyword": "minLength", "operands": {"value": 1},
                "appliesTo": named("Titled")
            }]},
            {"identity": named("Words"), "displayName": "Words", "kind": "alias",
             "target": named("Text"), "constraints": []},
            {"identity": named("PatternText"), "displayName": "PatternText", "kind": "alias",
             "target": named("Text"), "constraints": [{
                "identity": "ix://agent-ix/assurance/constraint/text-pattern",
                "keyword": "pattern", "operands": {"regex": "^a+$", "dialect": "ecma-262"},
                "appliesTo": named("PatternText")
            }]},
            constrained.clone(),
            {"identity": named("Ref"), "displayName": "Ref", "kind": "reference",
             "target": named("Text"), "constraints": []},
            host
        ]);
        document
    };
    type HostFor = Box<dyn Fn(&str) -> Value>;
    let positions: [(&str, HostFor); 5] = [
        (
            "field",
            Box::new(|to| {
                json!({"identity": HOST, "displayName": "Host", "kind": "record",
                    "fields": [{"identity": NODE, "name": "f", "typeRef": to,
                        "presence": "required"}]})
            }),
        ),
        (
            "items",
            Box::new(
                |to| json!({"identity": HOST, "displayName": "Host", "kind": "sequence", "items": to}),
            ),
        ),
        (
            "values",
            Box::new(
                |to| json!({"identity": HOST, "displayName": "Host", "kind": "map", "values": to}),
            ),
        ),
        (
            "tuple position",
            Box::new(|to| {
                json!({"identity": HOST, "displayName": "Host",
                    "kind": {"module": "agent-ix/foundation", "name": "tuple"},
                    "positions": [{"identity": NODE, "typeRef": to}]})
            }),
        ),
        (
            "payload",
            Box::new(|to| {
                json!({"identity": HOST, "displayName": "Host", "kind": "union",
                    "variants": [{"identity": NODE, "name": "v", "payloadType": to}]})
            }),
        ),
    ];
    for (position, host) in &positions {
        let old = types(host(&named("Text")));
        for (to, wanted, label) in [
            ("Words", Disposition::Patch, "alias of the same type"),
            ("Strict", Disposition::Breaking, "alias adding a constraint"),
            (
                "PatternText",
                Disposition::Conditional,
                "alias adding an opaque predicate",
            ),
            ("Ref", Disposition::Breaking, "reference-kind definition"),
            ("Other", Disposition::Breaking, "a different type"),
        ] {
            let new = types(host(&named(to)));
            assert_eq!(
                aggregate(&old, &new, &Value::Null),
                wanted,
                "{position}: {label}"
            );
        }
        for (from, to, wanted, label) in [
            (
                "Named",
                "Titled",
                Disposition::Patch,
                "two aliases carrying equal constraints",
            ),
            (
                "Strict",
                "Text",
                Disposition::Additive,
                "alias dropping a constraint",
            ),
        ] {
            let old = types(host(&named(from)));
            let new = types(host(&named(to)));
            assert_eq!(
                aggregate(&old, &new, &Value::Null),
                wanted,
                "{position}: {label}"
            );
        }
    }
}

#[trace("FR-051-AC-34")]
#[test]
fn where_a_declaration_was_written_is_never_a_semantic_change() {
    let origin = |line: u64| json!({"source": {"path": "model.tsp", "startLine": line}});
    let host = |line: u64| {
        let mut document = pair_document();
        document["types"] = json!([{
            "identity": HOST, "displayName": "Host", "kind": "record",
            "operations": [{
                "identity": NODE, "name": "run", "origin": origin(line),
                "params": [{"name": "input", "typeRef": named("Text"), "origin": origin(line)}],
                "pre": [{"language": "en", "text": "ready", "origin": origin(line),
                    "sourceSpan": origin(line)}],
                "post": []
            }],
            "clauses": [{
                "identity": "ix://agent-ix/assurance/clause/c", "language": "en",
                "clauseId": "C1", "text": "t", "origin": origin(line)
            }]
        }]);
        document
    };
    assert_eq!(
        aggregate(&host(3), &host(5), &Value::Null),
        Disposition::Patch
    );
    let mut changed = host(5);
    changed["types"][0]["operations"][0]["params"][0]["typeRef"] = json!(named("Other"));
    assert_eq!(
        aggregate(&host(3), &changed, &Value::Null),
        Disposition::Breaking
    );
}

#[trace("FR-051-AC-35")]
#[test]
fn package_release_metadata_alone_is_a_patch() {
    let package = |version: &str| {
        let mut document = pair_document();
        document["package"] = json!({
            "identity": "ix://agent-ix/assurance/package", "version": version,
            "mappingVersions": ["1.0.0"], "profileVersions": [version]
        });
        document
    };
    assert_eq!(
        aggregate(&package("1.0.0"), &package("1.0.1"), &Value::Null),
        Disposition::Patch
    );
}

#[trace("TC-2630", "FR-051-AC-45")]
#[test]
fn field_nullability_presence_and_default_changes() {
    let document = |member: &str, value: &str| {
        let mut field = json!({
            "identity": NODE, "name": "f", "typeRef": named("Text"), "presence": "optional",
            "nullable": false, "defaultKind": "semantic", "defaultValue": "a"
        });
        field[member] = serde_json::from_str(value).unwrap();
        let mut document = pair_document();
        document["types"] = json!([
            string_type("Text"),
            {"identity": HOST, "displayName": "Host", "kind": "record", "fields": [field]}
        ]);
        document
    };
    for (member, from, to, wanted) in [
        ("nullable", "false", "true", Disposition::Breaking),
        ("nullable", "true", "false", Disposition::Breaking),
        (
            "presence",
            r#""optional""#,
            r#""required""#,
            Disposition::Breaking,
        ),
        (
            "presence",
            r#""required""#,
            r#""optional""#,
            Disposition::Additive,
        ),
        (
            "defaultKind",
            r#""semantic""#,
            r#""representation""#,
            Disposition::Conditional,
        ),
        ("defaultValue", r#""a""#, r#""b""#, Disposition::Conditional),
    ] {
        let report = diff(&document(member, from), &document(member, to), &Value::Null)
            .expect("field report");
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
            [(NODE, "field", wanted)],
            "{member}: {from} to {to}"
        );
    }
}

#[trace(
    "TC-2633",
    "FR-051-AC-30",
    "FR-051-AC-31",
    "FR-051-AC-32",
    "FR-051-AC-44",
    "FR-051-AC-47"
)]
#[test]
fn non_numeric_constraint_changes() {
    let schema: Value = serde_json::from_str(agent_ix_semantic_schema::SEMANTIC_IR).expect("IR");
    let operands = |keyword: &str, changed: bool| match keyword {
        "min" | "max" | "exclusiveMin" | "exclusiveMax" => {
            json!({"value": if changed { 9 } else { 1 }})
        }
        "minLength" | "maxLength" => json!({"value": if changed { 9 } else { 1 }}),
        "pattern" => json!({"regex": if changed { "b" } else { "a" }, "dialect": "ecma-262"}),
        "enumValues" => json!({"values": [if changed { "y" } else { "x" }]}),
        "format" => json!({"name": if changed { "x:b" } else { "x:a" }}),
        "minNumerator" | "maxNumerator" | "minDenominator" | "maxDenominator" => {
            json!({"value": if changed { "9" } else { "1" }})
        }
        _ => json!({}),
    };
    let subject = |scalar: &str, constraints: Vec<Value>| {
        let mut document = pair_document();
        let mut text = string_type("Text");
        text["scalar"] = json!(scalar);
        text["constraints"] = Value::Array(constraints);
        document["types"] = json!([text]);
        document
    };
    let constraint = |keyword: &str, changed: bool| {
        json!({
            "identity": NODE, "keyword": keyword, "operands": operands(keyword, changed),
            "appliesTo": named("Text"), "diagnosticCode": "agent-ix.test.code"
        })
    };
    let keywords_of = |shape: &Value| {
        shape["properties"]["keyword"]["enum"]
            .as_array()
            .expect("keywords")
            .iter()
            .map(|keyword| keyword.as_str().expect("keyword").to_owned())
            .collect::<Vec<_>>()
    };
    let mut keywords = BTreeSet::new();
    for branch in schema["$defs"]["constraint"]["oneOf"]
        .as_array()
        .expect("branches")
    {
        keywords.extend(keywords_of(branch).into_iter().map(|name| (name, "string")));
    }
    keywords.extend(
        keywords_of(&schema["$defs"]["rationalBoundConstraint"])
            .into_iter()
            .map(|name| (name, "rational")),
    );
    assert_eq!(
        keywords.len(),
        15,
        "the constraint keyword vocabulary changed"
    );
    for (keyword, scalar) in &keywords {
        let keyword = keyword.as_str();
        let subject = |constraints: Vec<Value>| subject(scalar, constraints);
        // Only the string length keywords have supported bounds on these subjects.
        let (added, raised, lowered) = match keyword {
            "minLength" => (
                Disposition::Breaking,
                Disposition::Breaking,
                Disposition::Conditional,
            ),
            "maxLength" => (
                Disposition::Breaking,
                Disposition::Conditional,
                Disposition::Breaking,
            ),
            "nonEmpty" => (
                Disposition::Breaking,
                Disposition::Conditional,
                Disposition::Conditional,
            ),
            _ => (
                Disposition::Conditional,
                Disposition::Conditional,
                Disposition::Conditional,
            ),
        };
        let base = constraint(keyword, false);
        let empty = subject(vec![]);
        let held = subject(vec![base.clone()]);
        assert_eq!(
            aggregate(&empty, &held, &Value::Null),
            added,
            "{keyword}: added"
        );
        assert_eq!(
            aggregate(&held, &empty, &Value::Null),
            Disposition::Additive,
            "{keyword}: removed"
        );
        if operands(keyword, true) != operands(keyword, false) {
            let changed = subject(vec![constraint(keyword, true)]);
            assert_eq!(
                aggregate(&held, &changed, &Value::Null),
                raised,
                "{keyword}: operands raised"
            );
            assert_eq!(
                aggregate(&changed, &held, &Value::Null),
                lowered,
                "{keyword}: operands lowered"
            );
        }
        let mut renamed = base.clone();
        renamed["keyword"] = json!(if keyword == "unique" {
            "nonEmpty"
        } else {
            "unique"
        });
        assert_eq!(
            aggregate(&held, &subject(vec![renamed]), &Value::Null),
            Disposition::Breaking,
            "{keyword}: keyword changed with equal operands"
        );
        let mut recoded = base;
        recoded["diagnosticCode"] = json!("agent-ix.test.other");
        assert_eq!(
            aggregate(&held, &subject(vec![recoded]), &Value::Null),
            Disposition::Patch,
            "{keyword}: diagnostic code"
        );
    }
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
