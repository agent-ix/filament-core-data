//! Collects the layout dependencies between types selected for generation.

use super::{get, list, text, Entry};
use crate::rust_serde::graph::{self, Edge, Position};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn layout<'a>(
    entries: &[Entry<'a>],
    types: &crate::rust_serde::model::Types<'a>,
) -> (BTreeMap<&'a str, usize>, BTreeSet<String>) {
    let nodes = entries
        .iter()
        .map(|entry| entry.identity)
        .collect::<Vec<_>>();
    let by_identity = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (*node, index))
        .collect();
    let mut dependencies = Vec::new();
    for entry in entries {
        let mut add = |node, member, edge_owner, suffix, position| {
            let to = text(node, member);
            if !to.is_empty() {
                dependencies.push((
                    entry.identity,
                    to,
                    format!("{edge_owner}#{suffix}"),
                    position,
                ));
            }
        };
        let owner = entry.identity;
        match entry.rendering {
            "alias" => add(entry.node, "target", owner, "target", Position::Direct),
            "reference" => add(entry.node, "target", owner, "target", Position::Identity),
            "sequence" => add(entry.node, "items", owner, "items", Position::Collection),
            "map" => add(entry.node, "values", owner, "values", Position::Collection),
            _ => {}
        }
        for field in types.fields(entry.node) {
            let upper = get(get(field, "multiplicity"), "upper").as_i64();
            let position = if upper.is_none_or(|upper| upper > 1) {
                Position::Collection
            } else {
                Position::Direct
            };
            add(
                field,
                "typeRef",
                text(field, "identity"),
                "typeRef",
                position,
            );
        }
        for variant in list(entry.node, "variants") {
            add(
                variant,
                "payloadType",
                text(variant, "identity"),
                "payloadType",
                Position::Direct,
            );
        }
        for operation in list(entry.node, "operations") {
            for parameter in list(operation, "params") {
                add(
                    parameter,
                    "typeRef",
                    text(parameter, "identity"),
                    "typeRef",
                    Position::Metadata,
                );
            }
            add(
                get(operation, "returns"),
                "typeRef",
                text(operation, "identity"),
                "returns",
                Position::Metadata,
            );
        }
    }
    let edges: Vec<_> = dependencies
        .iter()
        .map(|(from, to, key, position)| Edge {
            from,
            to,
            key,
            position: *position,
        })
        .collect();
    let boxed = graph::build(&nodes, &edges)
        .boxed
        .into_iter()
        .map(str::to_owned)
        .collect();
    (by_identity, boxed)
}
