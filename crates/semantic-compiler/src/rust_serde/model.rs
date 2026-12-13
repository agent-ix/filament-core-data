//! View of admitted types and their inherited constraint subjects.

use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::vocabulary::{Declaration, Shape};
use ix_trace_rs::implements;
use std::collections::{BTreeMap, BTreeSet};

/// Indexed types, retaining declaration references in document order.
pub struct Types<'a> {
    by_identity: BTreeMap<&'a str, &'a Json>,
    declarations: BTreeMap<(&'a str, &'a str), Declaration>,
    /// The constraints of each type by the type they constrain: the type an
    /// entry's `appliesTo` names, or the declaring type when it names no
    /// type of the document.
    subjects: BTreeMap<&'a str, Vec<&'a Json>>,
}

fn key(node: &Json) -> Option<(&str, &str)> {
    Some((node.get("module")?.as_str()?, node.get("name")?.as_str()?))
}

/// A type and the constraints it inherits while resolving the alias chain.
pub struct Subject<'a> {
    /// The resolved terminal type.
    pub terminal: &'a Json,
    /// Inherited operands in base-first order.
    pub constraints: Vec<&'a Json>,
    /// Number of alias wrappers traversed.
    pub aliases: usize,
    /// Terminal semantic identity, including a native target without a declaration.
    pub reference: &'a str,
}

impl<'a> Types<'a> {
    /// Indexes the declarations in a Semantic IR body already admitted by the reader.
    #[implements("FR-100-AC-19")]
    pub fn new(ir: &'a Json) -> Self {
        let by_identity: BTreeMap<&str, &Json> = ir
            .get("types")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|node| Some((node.get("identity")?.as_str()?, node)))
            .collect();
        let declarations = ir
            .get("constructs")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|node| {
                let key = key(node.get("kind")?)?;
                let definition = Declaration::read(node.get("construct")?).ok()?;
                Some((key, definition))
            })
            .collect();
        let mut subjects: BTreeMap<&str, Vec<&Json>> = BTreeMap::new();
        for node in ir.get("types").and_then(Json::as_array).unwrap_or_default() {
            let own = node
                .get("identity")
                .and_then(Json::as_str)
                .unwrap_or_default();
            for entry in node
                .get("constraints")
                .and_then(Json::as_array)
                .unwrap_or_default()
            {
                let named = entry
                    .get("appliesTo")
                    .and_then(Json::as_str)
                    .unwrap_or_default();
                let subject = if by_identity.contains_key(named) {
                    named
                } else {
                    own
                };
                subjects.entry(subject).or_default().push(entry);
            }
        }
        Self {
            by_identity,
            subjects,
            declarations,
        }
    }

    /// Looks up one package-local type.
    pub fn get(&self, identity: &str) -> Option<&'a Json> {
        self.by_identity.get(identity).copied()
    }

    /// Returns the authored kind name from either carrier.
    pub fn kind(&self, node: &'a Json) -> &'a str {
        node.get("kind")
            .and_then(|kind| kind.as_str().or_else(|| kind.get("name")?.as_str()))
            .unwrap_or_default()
    }

    /// Returns the structure declared by the document's constructor vocabulary.
    pub fn shape(&self, node: &'a Json) -> Option<Shape> {
        self.declaration(node).map(|declaration| declaration.shape)
    }

    /// Finds the declared construct vocabulary controlling a qualified kind.
    pub fn declaration(&self, node: &'a Json) -> Option<&Declaration> {
        let node_key = key(node.get("kind")?)?;
        self.declarations.get(&node_key)
    }

    /// Returns admitted ancestors in depth-first order, farthest first.
    pub fn ancestors(&self, node: &'a Json) -> Vec<&'a Json> {
        fn supers(node: &Json) -> std::slice::Iter<'_, Json> {
            node.get("supertypes")
                .and_then(Json::as_array)
                .unwrap_or_default()
                .iter()
        }
        let mut seen = BTreeSet::from([node
            .get("identity")
            .and_then(Json::as_str)
            .unwrap_or_default()]);
        let mut stack = vec![(node, supers(node))];
        let mut result = Vec::new();
        while let Some((current, candidates)) = stack.last_mut() {
            if let Some(parent) = candidates.next() {
                if let Some(identity) = parent.as_str().filter(|id| seen.insert(*id)) {
                    if let Some(ancestor) = self.get(identity) {
                        stack.push((ancestor, supers(ancestor)));
                    }
                }
            } else {
                if !std::ptr::eq(*current, node) {
                    result.push(*current);
                }
                stack.pop();
            }
        }
        result
    }

    /// Returns fields inherited and declared by the type in effective order.
    pub fn fields(&self, node: &'a Json) -> Vec<&'a Json> {
        let fields: Vec<_> = self
            .ancestors(node)
            .into_iter()
            .chain([node])
            .flat_map(|ancestor| {
                ancestor
                    .get("fields")
                    .and_then(Json::as_array)
                    .unwrap_or_default()
            })
            .collect();
        let redefined: BTreeSet<_> = fields
            .iter()
            .filter_map(|field| field.get("redefines")?.as_str())
            .collect();
        let mut seen = BTreeSet::new();
        fields
            .into_iter()
            .filter(|field| {
                field
                    .get("identity")
                    .and_then(Json::as_str)
                    .is_some_and(|id| !redefined.contains(id) && seen.insert(id))
            })
            .collect()
    }

    /// Resolves core and declared alias wrappers without recursing on the host stack.
    pub fn subject(&self, identity: &'a str) -> Option<Subject<'a>> {
        static NULL: Json = Json::Null;
        let mut current = identity;
        let mut seen = BTreeSet::new();
        let mut constraints = Vec::new();
        let mut aliases = 0;
        while seen.insert(current) {
            let Some(terminal) = self.get(current) else {
                return Some(Subject {
                    terminal: &NULL,
                    constraints: constraints.into_iter().rev().flatten().collect(),
                    aliases,
                    reference: current,
                });
            };
            let declared = self.subjects.get(current).cloned().unwrap_or_default();
            constraints.push(declared);
            let kind = terminal.get("kind")?;
            if kind.as_str() != Some("alias") && self.shape(terminal) != Some(Shape::Alias) {
                return Some(Subject {
                    terminal,
                    constraints: constraints.into_iter().rev().flatten().collect(),
                    aliases,
                    reference: current,
                });
            }
            aliases += 1;
            current = terminal.get("target")?.as_str()?;
        }
        None
    }
}
