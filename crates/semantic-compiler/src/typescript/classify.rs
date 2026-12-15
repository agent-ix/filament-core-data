use std::collections::BTreeMap;

pub(super) use agent_ix_semantic_ir::compat::Classification;
use agent_ix_semantic_ir::compat::{
    alias_domain_change, constraint_keyword_changed, referenced_bounds_change,
};
use agent_ix_semantic_ir::json::{try_to_canonical_string, Json};
use ix_trace_rs::implements;

use super::normalized::materialize;
use crate::{array, NULL};

type Declarations<'a> = BTreeMap<&'a str, &'a Json>;

struct Context<'a> {
    before_types: Declarations<'a>,
    after_types: Declarations<'a>,
    optional_parameter_addition: Classification,
    variant_addition: Classification,
}

const TYPE_MEMBERS: &[&str] = &[
    "identity",
    "displayName",
    "kind",
    "scalar",
    "target",
    "items",
    "values",
    "unknownPolicy",
    "origin",
    "extensions",
    "constraints",
    "variants",
    "relationships",
    "operations",
    "fields",
    "positions",
    "stateField",
];
const FIELD_MEMBERS: &[&str] = &[
    "constraints",
    "identity",
    "name",
    "typeRef",
    "presence",
    "nullable",
    "defaultKind",
    "defaultValue",
    "unit",
    "origin",
    "multiplicity",
    "extensions",
];

#[implements("FR-069-AC-12", "FR-069-AC-17", "FR-069-AC-28")]
pub(super) fn classify(
    before: &Json,
    after: &Json,
    consumer: Option<&Json>,
    blocked: bool,
) -> Classification {
    if blocked {
        return Classification::Invalid;
    }
    let before = materialize(before);
    let after = materialize(after);
    let accepts_unknown = consumer
        .and_then(|policy| text(policy, "unknownExtensions"))
        .is_some_and(|policy| matches!(policy, "preserve" | "surface"));
    let variant = if accepts_unknown {
        Classification::Additive
    } else {
        Classification::Breaking
    };
    let context = Context {
        before_types: indexed(array(&before, "types")),
        after_types: indexed(array(&after, "types")),
        optional_parameter_addition: if accepts_unknown {
            Classification::Additive
        } else {
            Classification::Conditional
        },
        variant_addition: variant,
    };
    let mut rank = Classification::Patch;
    for member in ["source", "package"] {
        if changed(get(&before, member), get(&after, member), &["identity"]) {
            rank = rank.max(Classification::Breaking);
        }
        let modeled: &[&str] = if member == "source" {
            &["identity", "version", "dialect"]
        } else {
            &["identity", "version", "mappingVersions", "profileVersions"]
        };
        if residue_changed(get(&before, member), get(&after, member), modeled) {
            rank = rank.max(Classification::Unknown);
        }
    }
    if residue_changed(
        &before,
        &after,
        &[
            "contractVersion",
            "extensions",
            "types",
            "source",
            "package",
            "occurrences",
        ],
    ) {
        rank = rank.max(Classification::Unknown);
    }
    rank.max(extensions(&before, &after)).max(walk(
        &context.before_types,
        &context.after_types,
        |before, after| match (before, after) {
            (Some(before), Some(after)) => context.definition(before, after),
            (Some(_), None) => Classification::Breaking,
            (None, Some(_)) => Classification::Additive,
            (None, None) => Classification::Patch,
        },
    ))
}

impl Context<'_> {
    #[implements("FR-051-AC-43", "FR-051-AC-44")]
    fn definition(&self, before: &Json, after: &Json) -> Classification {
        let mut rank = if residue_changed(before, after, TYPE_MEMBERS) {
            Classification::Unknown
        } else {
            Classification::Patch
        };
        if changed(
            before,
            after,
            &["displayName", "kind", "scalar", "stateField"],
        ) {
            return Classification::Breaking;
        }
        if text(before, "kind") == Some("reference") && changed(before, after, &["target"]) {
            return Classification::Breaking;
        }
        for member in ["target", "items", "values"] {
            rank = rank.max(self.reference_move(before, after, member));
        }
        if changed(before, after, &["unknownPolicy"]) {
            rank = rank.max(if text(after, "unknownPolicy") == Some("reject") {
                Classification::Breaking
            } else {
                Classification::Conditional
            });
        }
        if constraint_keyword_changed(array(before, "constraints"), array(after, "constraints")) {
            return Classification::Breaking;
        }
        let bounds = changed(before, after, &["constraints"])
            .then(|| {
                referenced_bounds_change(
                    text(before, "identity")?,
                    text(after, "identity")?,
                    |id| self.before_types.get(id).copied(),
                    |id| self.after_types.get(id).copied(),
                    &[],
                    &[],
                )
            })
            .flatten();
        let constraints = bounds.unwrap_or_else(|| {
            compare_members(
                before,
                after,
                "constraints",
                Some(Classification::Conditional),
                Classification::Conditional,
                |left, right| {
                    if same(Some(left), Some(right)) {
                        Classification::Patch
                    } else {
                        Classification::Conditional
                    }
                },
            )
        });
        let variants = compare_members(
            before,
            after,
            "variants",
            None,
            self.variant_addition,
            |left, right| {
                if changed(left, right, &["name"]) {
                    Classification::Breaking
                } else {
                    self.reference_move(left, right, "payloadType")
                }
            },
        );
        let relationships = compare_members(
            before,
            after,
            "relationships",
            None,
            Classification::Conditional,
            |left, right| {
                if same(Some(left), Some(right)) {
                    Classification::Patch
                } else {
                    Classification::Breaking
                }
            },
        );
        let operations = compare_members(
            before,
            after,
            "operations",
            None,
            Classification::Additive,
            |left, right| self.operation(left, right),
        );
        rank.max(extensions(before, after))
            .max(constraints)
            .max(variants)
            .max(relationships)
            .max(operations)
            .max(self.positions(before, after))
            .max(self.fields(before, after, "fields"))
    }

    fn reference_move(&self, before: &Json, after: &Json, member: &str) -> Classification {
        if !changed(before, after, &[member]) {
            return Classification::Patch;
        }
        text(before, member)
            .zip(text(after, member))
            .and_then(|(left, right)| {
                alias_domain_change(
                    left,
                    right,
                    |id| self.before_types.get(id).copied(),
                    |id| self.after_types.get(id).copied(),
                    &array(before, "constraints").iter().collect::<Vec<_>>(),
                    &array(after, "constraints").iter().collect::<Vec<_>>(),
                )
            })
            .unwrap_or(Classification::Breaking)
    }

    fn positions(&self, before: &Json, after: &Json) -> Classification {
        let before = array(before, "positions");
        let after = array(after, "positions");
        if before.len() != after.len() {
            return Classification::Breaking;
        }
        before
            .iter()
            .zip(after)
            .map(|(left, right)| {
                if changed(left, right, &["identity"]) {
                    Classification::Breaking
                } else {
                    self.reference_move(left, right, "typeRef")
                }
            })
            .max()
            .unwrap_or(Classification::Patch)
    }

    fn fields(&self, before: &Json, after: &Json, member: &str) -> Classification {
        let optional_addition = if member == "fields" {
            Classification::Conditional
        } else {
            self.optional_parameter_addition
        };
        walk(
            &indexed(array(before, member)),
            &indexed(array(after, member)),
            |before, after| match (before, after) {
                (Some(left), Some(right)) => self.field(left, right, member == "fields"),
                (Some(_), None) => Classification::Breaking,
                (None, Some(added)) if text(added, "presence") == Some("optional") => {
                    optional_addition
                }
                (None, Some(_)) => Classification::Breaking,
                (None, None) => Classification::Patch,
            },
        )
    }

    fn field(&self, before: &Json, after: &Json, check_residue: bool) -> Classification {
        if changed(before, after, &["name", "nullable", "unit"]) {
            return Classification::Breaking;
        }
        let mut rank = if check_residue && residue_changed(before, after, FIELD_MEMBERS) {
            Classification::Unknown
        } else {
            Classification::Patch
        };
        if changed(before, after, &["presence"]) {
            rank = rank.max(if text(after, "presence") == Some("required") {
                Classification::Breaking
            } else {
                Classification::Additive
            });
        }
        if changed(before, after, &["defaultKind", "defaultValue"]) {
            rank = rank.max(Classification::Conditional);
        }
        let references = text(before, "typeRef").zip(text(after, "typeRef"));
        let previous_constraints = array(before, "constraints");
        let next_constraints = array(after, "constraints");
        let before_bounds: Vec<_> = previous_constraints.iter().collect();
        let after_bounds: Vec<_> = next_constraints.iter().collect();
        rank = rank.max(self.reference_move(before, after, "typeRef"));
        if constraint_keyword_changed(previous_constraints, next_constraints) {
            return Classification::Breaking;
        }
        if previous_constraints != next_constraints {
            let bounds = references.and_then(|(left, right)| {
                referenced_bounds_change(
                    left,
                    right,
                    |id| self.before_types.get(id).copied(),
                    |id| self.after_types.get(id).copied(),
                    &before_bounds,
                    &after_bounds,
                )
            });
            rank = rank.max(bounds.unwrap_or(Classification::Conditional));
        }
        let lower = get(before, "multiplicity");
        let upper = get(after, "multiplicity");
        if changed(lower, upper, &["upper"]) {
            return Classification::Breaking;
        }
        if changed(lower, upper, &["ordered", "unique"]) {
            rank = rank.max(Classification::Conditional);
        }
        rank.max(extensions(before, after))
    }

    #[implements("FR-157-AC-18")]
    fn operation(&self, before: &Json, after: &Json) -> Classification {
        if changed(before, after, &["name", "returns", "fails", "pre", "post"]) {
            return Classification::Breaking;
        }
        self.fields(before, after, "params")
    }
}

fn compare_members(
    before: &Json,
    after: &Json,
    member: &str,
    removal: Option<Classification>,
    addition: Classification,
    paired: impl Fn(&Json, &Json) -> Classification,
) -> Classification {
    walk(
        &indexed(array(before, member)),
        &indexed(array(after, member)),
        |before, after| match (before, after) {
            (Some(left), Some(right)) => paired(left, right),
            (Some(_), None) => removal.unwrap_or(Classification::Breaking),
            (None, Some(_)) => addition,
            (None, None) => Classification::Patch,
        },
    )
}

fn extensions(before: &Json, after: &Json) -> Classification {
    let required = |value: &Json| value.get("required").and_then(Json::as_bool) == Some(true);
    walk(
        &indexed(array(before, "extensions")),
        &indexed(array(after, "extensions")),
        |before, after| match (before, after) {
            (Some(left), Some(right)) if same(Some(left), Some(right)) => Classification::Patch,
            (Some(left), Some(right)) if required(right) && !required(left) => {
                Classification::Breaking
            }
            (Some(_), Some(_)) => Classification::Conditional,
            (Some(_), None) => Classification::Breaking,
            (None, Some(added)) if required(added) => Classification::Breaking,
            (None, Some(_)) => Classification::Additive,
            (None, None) => Classification::Patch,
        },
    )
}

fn walk(
    before: &Declarations<'_>,
    after: &Declarations<'_>,
    evaluate: impl Fn(Option<&Json>, Option<&Json>) -> Classification,
) -> Classification {
    let compared = before
        .iter()
        .map(|(identity, node)| evaluate(Some(node), after.get(identity).copied()));
    let added = after
        .iter()
        .filter(|(identity, _)| !before.contains_key(**identity))
        .map(|(_, node)| evaluate(None, Some(node)));
    compared.chain(added).max().unwrap_or(Classification::Patch)
}

fn indexed(nodes: &[Json]) -> Declarations<'_> {
    let mut index = BTreeMap::new();
    for node in nodes {
        if let Some(identity) = text(node, "identity") {
            index.entry(identity).or_insert(node);
        }
    }
    index
}

fn residue_changed(before: &Json, after: &Json, modeled: &[&str]) -> bool {
    let read = |value: &Json| {
        value.as_object().map_or(0, |members| {
            members
                .iter()
                .filter(|(key, _)| !modeled.contains(&key.as_str()))
                .count()
        })
    };
    if read(before) != read(after) {
        return true;
    }
    before
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| !modeled.contains(&key.as_str()))
        .any(|(key, value)| !same(Some(value), after.get(key)))
}

fn changed(before: &Json, after: &Json, members: &[&str]) -> bool {
    members
        .iter()
        .any(|key| !same(before.get(key), after.get(key)))
}

fn get<'a>(node: &'a Json, member: &str) -> &'a Json {
    node.get(member).unwrap_or(&NULL)
}
fn text<'a>(node: &'a Json, member: &str) -> Option<&'a str> {
    node.get(member).and_then(Json::as_str)
}

fn same(before: Option<&Json>, after: Option<&Json>) -> bool {
    match (before, after) {
        (None, None) => true,
        (Some(left), Some(right)) => {
            if left == right {
                return true;
            }
            match (
                try_to_canonical_string(left),
                try_to_canonical_string(right),
            ) {
                (Ok(left), Ok(right)) => left == right,
                _ => false,
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use agent_ix_semantic_ir::{json::parse, patch::apply};
    use ix_trace_rs::trace;

    use super::{classify, Classification};
    use crate::array;
    use agent_ix_semantic_ir::decide_with;
    use agent_ix_semantic_ir::rules::RuleLimits;

    #[test]
    #[trace("FR-069-AC-17", "FR-069-AC-28")]
    fn independent_type_script_classifier_covers_all_published_pairs() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let manifest =
            parse(include_str!("../../../../conformance/corpus.json")).expect("corpus manifest");
        let core =
            parse(include_str!("../../../../conformance/bases/core-2-0.json")).expect("core base");
        let package = parse(include_str!(
            "../../../../conformance/bases/package-2-0.json"
        ))
        .expect("package base");
        let mut compared = 0;
        let mut differences = Vec::new();
        for entry in array(&manifest, "cases") {
            let path = entry.get("path").and_then(|value| value.as_str()).unwrap();
            let document = fs::read_to_string(root.join(path))
                .unwrap_or_else(|error| panic!("{path}: {error}"));
            let case = parse(&document).expect("published case JSON");
            if case.get("kind").and_then(|value| value.as_str()) != Some("compatibility") {
                continue;
            }
            let base = |member| match case.get(member).and_then(|value| value.as_str()).unwrap() {
                "core-2-0" => &core,
                "package-2-0" => &package,
                other => panic!("unexpected published base {other}"),
            };
            let before =
                apply(base("beforeBase"), array(&case, "beforeOps")).expect("previous case bundle");
            let after = apply(base("base"), array(&case, "ops")).expect("current case bundle");
            let refused = [&before, &after].iter().any(|bundle| {
                decide_with(bundle, RuleLimits::default()).result_state
                    == agent_ix_semantic_ir::ResultState::Invalid
            });
            let policy = after.get("consumerPolicy");
            let decision = classify(
                before.get("ir").unwrap(),
                after.get("ir").unwrap(),
                policy,
                refused,
            );
            let expected = case
                .get("expected")
                .unwrap()
                .get("classification")
                .and_then(|value| value.as_str())
                .unwrap();
            if decision.as_str() != expected {
                differences.push(format!(
                    "{path}: expected {expected}, computed {}",
                    decision.as_str()
                ));
            }
            if path.ends_with("ENUM-004.json") || path.ends_with("UNION-004.json") {
                for (policy, expected) in [
                    ("reject", Classification::Breaking),
                    ("preserve", Classification::Additive),
                    ("surface", Classification::Additive),
                ] {
                    let consumer = parse(&format!(r#"{{"unknownExtensions":"{policy}"}}"#))
                        .expect("consumer policy");
                    assert_eq!(
                        classify(
                            before.get("ir").unwrap(),
                            after.get("ir").unwrap(),
                            Some(&consumer),
                            refused,
                        ),
                        expected,
                        "{path}, unknownExtensions: {policy}",
                    );
                }
            }
            compared += 1;
        }
        assert!(compared >= 25, "{compared} compatibility pairs");
        assert!(differences.is_empty(), "{}", differences.join("\n"));
    }

    #[test]
    #[trace("FR-069-AC-28")]
    fn occurrences_are_authored_data_and_do_not_change_the_classification() {
        let document = |occurrences: &str| {
            parse(&format!(
                r#"{{"contractVersion":"1.0.0","types":[],"occurrences":{occurrences}}}"#
            ))
            .expect("document")
        };
        assert_eq!(
            classify(
                &document("[]"),
                &document(r#"[{"identity":"a"}]"#),
                None,
                false,
            ),
            Classification::Patch
        );
    }
}
