//! View of admitted types and their inherited constraint subjects.

use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::vocabulary::{Declaration, Shape};
use std::collections::{BTreeMap, BTreeSet};

/// Indexed types, retaining declaration references in document order.
pub struct Types<'a> {
    by_identity: BTreeMap<&'a str, &'a Json>,
    shapes: BTreeMap<(&'a str, &'a str), Shape>,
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
    pub fn new(ir: &'a Json) -> Self {
        let by_identity = ir
            .get("types")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|node| Some((node.get("identity")?.as_str()?, node)))
            .collect();
        let shapes = ir
            .get("constructs")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|node| {
                let key = key(node.get("kind")?)?;
                let definition = Declaration::read(node.get("construct")?).ok()?;
                Some((key, definition.shape))
            })
            .collect();
        Self {
            by_identity,
            shapes,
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
    pub fn shape(&self, node: &Json) -> Option<Shape> {
        let key = key(node.get("kind")?)?;
        self.shapes.get(&key).copied()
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
            let declared = terminal
                .get("constraints")
                .and_then(Json::as_array)
                .unwrap_or_default();
            constraints.push(declared);
            let kind = terminal.get("kind")?;
            let shape = key(kind).and_then(|key| self.shapes.get(&key));
            if kind.as_str() != Some("alias") && shape != Some(&Shape::Alias) {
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
