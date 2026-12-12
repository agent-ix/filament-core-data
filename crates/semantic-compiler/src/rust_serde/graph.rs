//! Strongly connected type components and layout indirection for Rust.

use std::collections::{BTreeMap, BTreeSet};

use ix_trace_rs::implements;

/// How a wire type reference contributes to Rust layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Position {
    /// A field, alias, or union payload stored directly.
    Direct,
    /// A collection already introduces indirect storage.
    Collection,
    /// A reference stores identity independently of its target's layout.
    Identity,
    /// A parameter or result appears in metadata.
    Metadata,
}

/// A reference from one declaration to another.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Edge<'a> {
    /// The enclosing type identity.
    pub from: &'a str,
    /// The referenced type identity.
    pub to: &'a str,
    /// The stable key of the referenced member.
    pub key: &'a str,
    /// The mapping position of the reference.
    pub position: Position,
}

/// Components and layout decisions over the admitted graph.
#[derive(Debug, Eq, PartialEq)]
pub struct Layout<'a> {
    /// A component number per type, assigned in authored node order.
    pub component_of: BTreeMap<&'a str, usize>,
    /// Stable keys of direct edges that must use `Box<_>`.
    pub boxed: BTreeSet<&'a str>,
}

/// Resolves recursive size dependencies without recursion on the host stack.
///
/// Every recognized edge contributes to component membership. Only a direct
/// edge inside the component receives an extra `Box`.
#[implements("FR-054-AC-7")]
pub fn build<'a>(nodes: &[&'a str], edges: &[Edge<'a>]) -> Layout<'a> {
    let index: BTreeMap<_, _> = nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (*node, index))
        .collect();
    let mut forward = vec![Vec::new(); nodes.len()];
    let mut reverse = vec![Vec::new(); nodes.len()];
    for edge in edges {
        let (Some(&from), Some(&to)) = (index.get(edge.from), index.get(edge.to)) else {
            continue;
        };
        forward[from].push(to);
        reverse[to].push(from);
    }
    let order = finish_order(&forward);
    let mut assigned = vec![None; nodes.len()];
    for root in order.into_iter().rev() {
        if assigned[root].is_some() {
            continue;
        }
        let mut pending = vec![root];
        assigned[root] = Some(root);
        while let Some(node) = pending.pop() {
            for &predecessor in &reverse[node] {
                if assigned[predecessor].is_none() {
                    assigned[predecessor] = Some(root);
                    pending.push(predecessor);
                }
            }
        }
    }
    let mut rank = BTreeMap::new();
    let component_of: BTreeMap<_, _> = nodes
        .iter()
        .zip(assigned)
        .filter_map(|(node, component)| {
            let component = component?;
            let next = rank.len();
            Some((*node, *rank.entry(component).or_insert(next)))
        })
        .collect();
    let boxed = edges
        .iter()
        .filter(|edge| {
            edge.position == Position::Direct
                && component_of
                    .get(edge.from)
                    .is_some_and(|same| component_of.get(edge.to) == Some(same))
        })
        .map(|edge| edge.key)
        .collect();
    Layout {
        component_of,
        boxed,
    }
}

fn finish_order(graph: &[Vec<usize>]) -> Vec<usize> {
    let mut order = Vec::with_capacity(graph.len());
    let mut discovered = vec![false; graph.len()];
    for root in 0..graph.len() {
        if discovered[root] {
            continue;
        }
        discovered[root] = true;
        let mut pending = vec![(root, graph[root].iter())];
        while let Some((node, neighbors)) = pending.last_mut() {
            if let Some(&next) = neighbors.next() {
                if !discovered[next] {
                    discovered[next] = true;
                    pending.push((next, graph[next].iter()));
                }
            } else {
                order.push(*node);
                pending.pop();
            }
        }
    }
    order
}

#[cfg(test)]
mod tests {
    use super::{build, Edge, Position};
    use ix_trace_rs::trace;

    #[trace("FR-054-AC-7")]
    #[test]
    fn cycle_rank_is_stable_and_only_direct_edges_box() {
        let edge = |from, to, key, position| Edge {
            from,
            to,
            key,
            position,
        };
        let nodes = ["A", "B", "C", "D", "E"];
        let edges = [
            edge("A", "A", "self", Position::Direct),
            edge("B", "C", "through_alias", Position::Direct),
            edge("C", "B", "through_collection", Position::Collection),
            edge("C", "D", "outside_component", Position::Direct),
            edge("D", "E", "through_payload", Position::Direct),
            edge("E", "D", "identity", Position::Identity),
            edge("E", "external", "import", Position::Direct),
        ];
        let layout = build(&nodes, &edges);
        assert_eq!(
            layout.boxed.iter().copied().collect::<Vec<_>>(),
            ["self", "through_alias", "through_payload"]
        );
        assert_eq!(
            layout.component_of.values().copied().collect::<Vec<_>>(),
            [0, 1, 1, 2, 2]
        );
        let mut reversed = edges;
        reversed.reverse();
        assert_eq!(build(&nodes, &reversed), layout);
    }

    #[trace("FR-054-AC-7")]
    #[test]
    fn deep_acyclic_alias_chain_needs_no_indirection() {
        let ids: Vec<_> = (0..1024).map(|id| format!("T{id}")).collect();
        let nodes: Vec<_> = ids.iter().map(String::as_str).collect();
        let edges: Vec<_> = nodes
            .windows(2)
            .map(|pair| Edge {
                from: pair[0],
                to: pair[1],
                key: pair[0],
                position: Position::Direct,
            })
            .collect();
        let layout = build(&nodes, &edges);
        assert!(layout.boxed.is_empty());
        assert_eq!(layout.component_of["T1023"], 1023);
    }
}
