// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent IX

//! A test-only, independent reference for state-machine and subset cross-field rules.
//!
//! The reference below reads raw JSON and the published contract shapes. It does not
//! call the compiler, a generator, the semantic IR reader, or the JavaScript oracle.
//! Each result is separately compared with the Rust semantic IR reader as the SUT.

use std::collections::{BTreeSet, HashMap, HashSet};

use agent_ix_semantic_ir::{decide, json::parse, ResultState};
use ix_trace_rs::trace;
use serde_json::{json, Value};

const INDEX: &str = include_str!("../../../conformance/oracle/rust-state-subset/index.json");
const CANONICAL_CORPUS: &str = include_str!("../../../conformance/corpus.json");
const BASE: &str =
    include_str!("../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json");

#[derive(Clone, Debug, Eq, PartialEq)]
struct Finding {
    code: String,
    pointer: String,
}

fn type_mut<'a>(ir: &'a mut Value, identity: &str) -> &'a mut Value {
    ir["types"]
        .as_array_mut()
        .expect("fixture has a type array")
        .iter_mut()
        .find(|ty| ty["identity"] == identity)
        .unwrap_or_else(|| panic!("fixture type {identity} exists"))
}

// `Value`'s mutable index operator inserts null for a missing key. Keep the
// search read-only for types without this optional member, then mutate only
// the matching published base node.
fn field_mut<'a>(ir: &'a mut Value, identity: &str) -> &'a mut Value {
    ir["types"]
        .as_array_mut()
        .expect("fixture has a type array")
        .iter_mut()
        .flat_map(|ty| {
            ty.get_mut("fields")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
        })
        .find(|field| field["identity"] == identity)
        .unwrap_or_else(|| panic!("fixture field {identity} exists"))
}

fn transition_mut<'a>(ir: &'a mut Value, identity: &str) -> &'a mut Value {
    ir["types"]
        .as_array_mut()
        .expect("fixture has a type array")
        .iter_mut()
        .flat_map(|ty| {
            ty.get_mut("transitions")
                .and_then(Value::as_array_mut)
                .into_iter()
                .flatten()
        })
        .find(|transition| transition["identity"] == identity)
        .unwrap_or_else(|| panic!("fixture transition {identity} exists"))
}

fn apply_case(base: &Value, case: &Value) -> Value {
    let mut ir = base.clone();
    for edit in case["edits"].as_array().expect("case edits are an array") {
        let target = edit["target"].as_str().expect("edit target is text");
        let identity = edit["identity"].as_str().expect("edit identity is text");
        let member = edit["member"].as_str().expect("edit member is text");
        let value = if let Some(names) = edit["retainNames"].as_array() {
            let retained: HashSet<&str> = names
                .iter()
                .map(|name| name.as_str().expect("retained name is text"))
                .collect();
            let source = type_mut(&mut ir, identity)[member]
                .as_array()
                .expect("filtered member is an array");
            Value::Array(
                source
                    .iter()
                    .filter(|entry| {
                        entry["name"]
                            .as_str()
                            .is_some_and(|name| retained.contains(name))
                    })
                    .cloned()
                    .collect(),
            )
        } else {
            edit["value"].clone()
        };
        let target = match target {
            "type" => type_mut(&mut ir, identity),
            "field" => field_mut(&mut ir, identity),
            "transition" => transition_mut(&mut ir, identity),
            other => panic!("unknown fixture edit target {other}"),
        };
        target
            .as_object_mut()
            .expect("edited fixture node is an object")
            .insert(member.to_string(), value);
    }
    json!({"ir": ir})
}

fn identity(value: &Value) -> Option<&str> {
    value.get("identity").and_then(Value::as_str)
}

fn kind_shape<'a>(ir: &'a Value, kind: &Value) -> Option<&'a str> {
    ir["constructs"].as_array()?.iter().find_map(|entry| {
        (entry.get("kind")? == kind)
            .then(|| entry.get("construct")?.get("shape")?.as_str())
            .flatten()
    })
}

fn type_indexes(ir: &Value) -> HashMap<&str, usize> {
    ir["types"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter_map(|(index, ty)| Some((identity(ty)?, index)))
        .collect()
}

fn ancestor_ids(ir: &Value, start: &str, indexes: &HashMap<&str, usize>) -> HashSet<String> {
    let types = ir["types"].as_array().expect("fixture has a type array");
    let mut seen = HashSet::new();
    let mut pending = vec![start.to_string()];
    while let Some(current) = pending.pop() {
        if let Some(index) = indexes.get(current.as_str()) {
            if let Some(supertypes) = types[*index].get("supertypes").and_then(Value::as_array) {
                for supertype in supertypes.iter().filter_map(Value::as_str) {
                    if seen.insert(supertype.to_string()) {
                        pending.push(supertype.to_string());
                    }
                }
            }
        }
    }
    seen
}

fn type_index_by_identity(ir: &Value, identity: &str) -> Option<usize> {
    ir["types"]
        .as_array()?
        .iter()
        .position(|ty| ty.get("identity").and_then(Value::as_str) == Some(identity))
}

fn field_owner<'a>(ir: &'a Value, field_identity: &str) -> Option<(&'a Value, usize, usize)> {
    for (type_index, ty) in ir["types"].as_array()?.iter().enumerate() {
        if let Some(fields) = ty.get("fields").and_then(Value::as_array) {
            for (field_index, field) in fields.iter().enumerate() {
                if identity(field) == Some(field_identity) {
                    return Some((ty, type_index, field_index));
                }
            }
        }
    }
    None
}

fn type_is_shape(ir: &Value, ty: &Value, shape: &str) -> bool {
    ty.get("kind")
        .is_some_and(|kind| kind_shape(ir, kind) == Some(shape))
}

fn member_identity_exists<'a>(
    types: impl Iterator<Item = &'a Value>,
    member: &str,
    wanted: &str,
) -> bool {
    types.into_iter().any(|ty| {
        ty.get(member)
            .and_then(Value::as_array)
            .is_some_and(|items| items.iter().any(|item| identity(item) == Some(wanted)))
    })
}

fn state_field_is_valid(
    ir: &Value,
    machine: &Value,
    field: &Value,
    indexes: &HashMap<&str, usize>,
) -> bool {
    if field["presence"] != "required"
        || field["nullable"] != false
        || field["defaultKind"] == "semantic"
        || field["multiplicity"]["lower"] != 1
        || field["multiplicity"]["upper"] != 1
        || machine["identityFields"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item.as_str() == identity(field)))
    {
        return false;
    }

    let Some(type_ref) = field.get("typeRef").and_then(Value::as_str) else {
        return false;
    };
    let Some(enum_index) = type_index_by_identity(ir, type_ref) else {
        return false;
    };
    let types = ir["types"].as_array().expect("fixture has a type array");
    let enumeration = &types[enum_index];
    if !type_is_shape(ir, enumeration, "enumeration") || enumeration["unknownPolicy"] != "reject" {
        return false;
    }

    let enum_names: Vec<&str> = match enumeration["variants"].as_array() {
        Some(variants) => variants
            .iter()
            .map(|variant| variant.get("name").and_then(Value::as_str))
            .collect::<Option<Vec<_>>>()
            .unwrap_or_default(),
        None => return false,
    };
    if enum_names.is_empty()
        || enumeration["variants"].as_array().is_some_and(|variants| {
            variants
                .iter()
                .any(|variant| variant.get("payloadType").is_some())
        })
    {
        return false;
    }

    let machine_identity = identity(machine).unwrap_or_default();
    let mut state_names = BTreeSet::new();
    let mut effective = ancestor_ids(ir, machine_identity, indexes);
    effective.insert(machine_identity.to_string());
    for ty in types
        .iter()
        .filter(|ty| identity(ty).is_some_and(|id| effective.contains(id)))
    {
        let Some(states) = ty.get("states").and_then(Value::as_array) else {
            continue;
        };
        for state in states {
            let Some(name) = state.get("name").and_then(Value::as_str) else {
                return false;
            };
            if !state_names.insert(name.to_string()) {
                return false;
            }
        }
    }
    if state_names.is_empty() {
        return false;
    }
    let enum_name_set: BTreeSet<&str> = enum_names.into_iter().collect();
    state_names.len() == enum_name_set.len()
        && state_names
            .iter()
            .all(|name| enum_name_set.contains(name.as_str()))
}

/// Independent rules derived from FR-141 / FR-142 and the published semantic IR schema.
fn reference_findings(bundle: &Value) -> Vec<Finding> {
    let Some(ir) = bundle.get("ir") else {
        return Vec::new();
    };
    let Some(types) = ir.get("types").and_then(Value::as_array) else {
        return Vec::new();
    };
    let indexes = type_indexes(ir);
    let mut findings = Vec::new();

    for (type_index, ty) in types.iter().enumerate() {
        let Some(type_identity) = identity(ty) else {
            continue;
        };
        if type_is_shape(ir, ty, "state_machine") {
            let mut effective = ancestor_ids(ir, type_identity, &indexes);
            effective.insert(type_identity.to_string());
            let effective_types = types
                .iter()
                .filter(|candidate| identity(candidate).is_some_and(|id| effective.contains(id)));

            if let Some(state_field) = ty.get("stateField").and_then(Value::as_str) {
                let field = effective_types
                    .clone()
                    .flat_map(|candidate| candidate["fields"].as_array().into_iter().flatten())
                    .find(|candidate| identity(candidate) == Some(state_field));
                let pointer = format!("/ir/types/{type_index}/stateField");
                match field {
                    None => findings.push(Finding {
                        code: "agent-ix.semantic-ir.UNRESOLVED_CONSTRUCT_REF".to_string(),
                        pointer,
                    }),
                    Some(field) if !state_field_is_valid(ir, ty, field, &indexes) => {
                        findings.push(Finding {
                            code: "agent-ix.semantic-ir.INVALID_STATE_FIELD".to_string(),
                            pointer,
                        })
                    }
                    Some(_) => {}
                }
            }

            if let Some(transitions) = ty.get("transitions").and_then(Value::as_array) {
                for (transition_index, transition) in transitions.iter().enumerate() {
                    for member in ["from", "to"] {
                        let Some(wanted) = transition.get(member).and_then(Value::as_str) else {
                            continue;
                        };
                        if !member_identity_exists(effective_types.clone(), "states", wanted) {
                            findings.push(Finding {
                                code: "agent-ix.semantic-ir.UNRESOLVED_CONSTRUCT_REF".to_string(),
                                pointer: format!(
                                    "/ir/types/{type_index}/transitions/{transition_index}/{member}"
                                ),
                            });
                        }
                    }
                    if let Some(wanted) = transition.get("trigger").and_then(Value::as_str) {
                        if !member_identity_exists(effective_types.clone(), "operations", wanted) {
                            findings.push(Finding {
                                code: "agent-ix.semantic-ir.UNRESOLVED_CONSTRUCT_REF".to_string(),
                                pointer: format!(
                                    "/ir/types/{type_index}/transitions/{transition_index}/trigger"
                                ),
                            });
                        }
                    }
                    if let Some(wanted) = transition.get("guard").and_then(Value::as_str) {
                        let has_clause = ty["clauses"].as_array().is_some_and(|clauses| {
                            clauses.iter().any(|clause| clause["clauseId"] == wanted)
                        });
                        if !has_clause {
                            findings.push(Finding {
                                code: "agent-ix.semantic-ir.DANGLING_CLAUSE_REF".to_string(),
                                pointer: format!(
                                    "/ir/types/{type_index}/transitions/{transition_index}/guard"
                                ),
                            });
                        }
                    }
                }
            }
        }

        for (field_index, field) in ty["fields"].as_array().into_iter().flatten().enumerate() {
            let Some(subsets) = field.get("subsets").and_then(Value::as_array) else {
                continue;
            };
            let mut allowed_owners = ancestor_ids(ir, type_identity, &indexes);
            allowed_owners.insert(type_identity.to_string());
            for (subset_index, target) in subsets.iter().enumerate() {
                let Some(target_identity) = target.as_str() else {
                    continue;
                };
                let valid = field_owner(ir, target_identity)
                    .and_then(|(owner, _, _)| identity(owner))
                    .is_some_and(|owner| allowed_owners.contains(owner));
                if !valid {
                    findings.push(Finding {
                        code: "agent-ix.semantic-ir.UNRESOLVED_FEATURE_REF".to_string(),
                        pointer: format!(
                            "/ir/types/{type_index}/fields/{field_index}/subsets/{subset_index}"
                        ),
                    });
                }
            }
        }
    }

    findings.sort_by(|left, right| (&left.pointer, &left.code).cmp(&(&right.pointer, &right.code)));
    findings
}

fn expected_findings(case: &Value) -> Vec<Finding> {
    case["expected"]["diagnostics"]
        .as_array()
        .expect("case expected diagnostics are an array")
        .iter()
        .map(|diagnostic| Finding {
            code: diagnostic["code"]
                .as_str()
                .expect("expected code is text")
                .to_string(),
            pointer: diagnostic["pointer"]
                .as_str()
                .expect("expected pointer is text")
                .to_string(),
        })
        .collect()
}

/// Trace: FR-035-AC-11, FR-036-AC-33, FR-037-AC-13, FR-039-AC-10, TC-2620; FR-141-AC-3, FR-141-AC-12, FR-141-AC-13, FR-142-AC-4, FR-142-AC-16.
#[trace(
    "FR-035-AC-11",
    "FR-036-AC-33",
    "FR-037-AC-13",
    "FR-039-AC-10",
    "TC-2620",
    "FR-141-AC-3",
    "FR-141-AC-12",
    "FR-141-AC-13",
    "FR-142-AC-4",
    "FR-142-AC-16"
)]
#[test]
fn independent_rust_oracle_and_sut_cover_every_indexed_state_subset_case() {
    let index: Value = serde_json::from_str(INDEX).expect("the Rust state-subset index is JSON");
    let canonical: Value =
        serde_json::from_str(CANONICAL_CORPUS).expect("the canonical corpus is JSON");
    let base: Value = serde_json::from_str(BASE).expect("the published base fixture is JSON");
    let cases = index["cases"].as_array().expect("index cases are an array");
    let canonical_cases = canonical["cases"]
        .as_array()
        .expect("the canonical corpus cases are an array");
    let register = index["register"]
        .as_array()
        .expect("index register is an array");
    let mut failures = Vec::new();
    let mut ids = HashSet::new();

    for case in cases {
        let id = case["id"].as_str().expect("case id is text");
        if canonical_cases
            .iter()
            .any(|canonical| canonical["id"] == id)
        {
            failures.push(format!(
                "{id}: supplemental case leaked into the canonical corpus"
            ));
        }
        if !ids.insert(id) {
            failures.push(format!("{id}: duplicate case id"));
        }
        let bundle = apply_case(&base, case);
        let expected = expected_findings(case);
        let reference = reference_findings(&bundle);
        let reference_state = if reference.is_empty() {
            "success"
        } else {
            "invalid"
        };
        if reference != expected {
            failures.push(format!(
                "{id}: independent reference {reference:?} != {expected:?}"
            ));
        }
        if case["expected"]["resultState"] != reference_state {
            failures.push(format!(
                "{id}: independent reference state {reference_state} != {}",
                case["expected"]["resultState"]
            ));
        }

        let document = parse(&bundle.to_string()).expect("indexed fixture bundle is valid JSON");
        let sut = decide(&document);
        let sut_findings: Vec<Finding> = sut
            .diagnostics
            .iter()
            .map(|diagnostic| Finding {
                code: diagnostic.code.to_string(),
                pointer: diagnostic.pointer.clone(),
            })
            .collect();
        let sut_state = match sut.result_state {
            ResultState::Success => "success",
            ResultState::Invalid => "invalid",
            ResultState::Lossy => "lossy",
        };
        if sut_findings != reference || sut_state != reference_state {
            failures.push(format!(
                "{id}: Rust SUT {sut_state} {sut_findings:?} != independent reference {reference_state} {reference:?}"
            ));
        }
    }

    for rule in register {
        let rule_id = rule["id"].as_str().expect("rule id is text");
        for class_member in ["positiveCases", "negativeCases"] {
            let indexed = rule[class_member]
                .as_array()
                .unwrap_or_else(|| panic!("{rule_id}.{class_member} is an array"));
            if indexed.is_empty() {
                failures.push(format!("{rule_id}: {class_member} is empty"));
            }
            for case_id in indexed.iter().filter_map(Value::as_str) {
                if !cases.iter().any(|case| case["id"] == case_id) {
                    failures.push(format!("{rule_id}: indexed case {case_id} is absent"));
                }
            }
            let class = if class_member == "positiveCases" {
                "positive"
            } else {
                "negative"
            };
            if indexed.iter().filter_map(Value::as_str).any(|case_id| {
                !cases
                    .iter()
                    .any(|case| case["id"] == case_id && case["class"] == class)
            }) {
                failures.push(format!(
                    "{rule_id}: {class_member} indexes a case of another class"
                ));
            }
        }
    }

    for case in cases {
        let id = case["id"].as_str().expect("case id is text");
        for covered in case["covers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !register.iter().any(|rule| {
                rule["id"] == covered
                    && ["positiveCases", "negativeCases"].iter().any(|member| {
                        rule[*member]
                            .as_array()
                            .is_some_and(|listed| listed.iter().any(|item| item == id))
                    })
            }) {
                failures.push(format!(
                    "{id}: coverage rule {covered} does not index this case"
                ));
            }
        }
    }

    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
