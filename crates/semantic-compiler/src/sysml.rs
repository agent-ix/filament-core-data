//! Pure one-way SysML v2 textual projection of admitted Semantic IR.

use crate::array;
use agent_ix_semantic_ir::{
    diag::{child, index, locus_for, Located, Severity},
    json::Json,
};
use ix_trace_rs::implements;
use std::{collections::HashMap, fmt::Write};

/// The successful projection's generator identity.
pub const IDENTITY: &str = "ix://agent-ix/filament-core-data/sysml-target";
/// The target's registered backend version.
pub const VERSION: &str = "0.1.0";
/// The target's round-trip policy.
pub const ROUND_TRIP: &str = "one-way";

const UNSUPPORTED: &str = "agent-ix.sysml-target.UNSUPPORTED_CONSTRUCT";
const DECLARED_LOSS: &str = "agent-ix.sysml-target.DECLARED_LOSS";

/// An emitted SysML file and its manifest metadata.
pub struct SysmlFile {
    /// Path relative to the target output root.
    pub path: &'static str,
    /// Registered media type for the target file.
    pub media_type: &'static str,
    /// The identities of the emitted definitions in authored order.
    pub semantic_identities: Vec<String>,
    /// UTF-8 output with its final newline.
    pub text: String,
}

/// A projection and its source-located diagnostics.
pub struct SysmlProjection {
    /// One file for a successful projection, absent on any blocking finding.
    pub file: Option<SysmlFile>,
    /// Declared losses and unmappable constructs in projection order.
    pub diagnostics: Vec<Located>,
}

#[derive(Clone)]
struct Node<'a> {
    json: &'a Json,
    pointer: String,
}

impl<'a> Node<'a> {
    fn list(&self, key: &str) -> impl Iterator<Item = Node<'a>> + use<'a> {
        let pointer = child(&self.pointer, key);
        array(self.json, key)
            .iter()
            .enumerate()
            .map(move |(position, json)| Node {
                json,
                pointer: index(&pointer, position),
            })
    }

    fn name(&self, key: &str) -> Option<&'a str> {
        self.json.get(key).and_then(Json::as_str)
    }

    fn identity(&self) -> &'a str {
        self.name("identity").unwrap_or("undefined")
    }

    fn short_name(&self, fallback: Option<&str>) -> String {
        match self.name("identity").map(short_name) {
            Some(name) if !name.is_empty() => name,
            _ => fallback.unwrap_or_default().to_owned(),
        }
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Kind {
    Record,
    Enum,
    Alias,
    Scalar,
}

impl Kind {
    fn of(node: &Node<'_>) -> Option<Self> {
        match node.name("kind")? {
            "record" => Some(Self::Record),
            "enum" => Some(Self::Enum),
            "alias" => Some(Self::Alias),
            "scalar" => Some(Self::Scalar),
            _ => None,
        }
    }
}

struct Render<'a> {
    ir: &'a Json,
    definitions: HashMap<&'a str, Node<'a>>,
    diagnostics: Vec<Located>,
}

/// Renders an IR document previously admitted by the compiler.
///
/// This operation does not open files, execute tools, or choose an output root.
#[implements("FR-138-AC-2", "FR-138-AC-4", "FR-138-AC-8")]
pub fn project(ir: &Json) -> SysmlProjection {
    let root = Node {
        json: ir,
        pointer: String::new(),
    };
    let types: Vec<_> = root.list("types").collect();
    let mut render = Render {
        ir,
        definitions: types
            .iter()
            .map(|node| (node.identity(), node.clone()))
            .collect(),
        diagnostics: Vec::new(),
    };
    render.refuse_members(&root, &["extensions", "constructs"]);
    render.check_collisions(
        types
            .iter()
            .filter(|node| Kind::of(node) != Some(Kind::Scalar))
            .cloned(),
        "top-level type",
    );
    for node in &types {
        let (member, scope) = match Kind::of(node) {
            Some(Kind::Record) => ("fields", "fields of"),
            Some(Kind::Enum) => ("variants", "variants of"),
            _ => continue,
        };
        render.check_collisions(node.list(member), &format!("{scope} {}", node.identity()));
    }
    let definitions: Vec<_> = types
        .iter()
        .filter_map(|node| render.definition(node))
        .collect();
    for occurrence in root.list("occurrences") {
        render.unsupported(&occurrence, "occurrence has no SysML mapping");
    }
    let file = if render.diagnostics.iter().any(|entry| entry.blocking) {
        None
    } else {
        render.package(&root, &types, &definitions)
    };
    SysmlProjection {
        file,
        diagnostics: render.diagnostics,
    }
}

impl Render<'_> {
    fn package(
        &mut self,
        root: &Node<'_>,
        types: &[Node<'_>],
        definitions: &[String],
    ) -> Option<SysmlFile> {
        let source = at(root.json.get("source"), "identity").unwrap_or("undefined");
        let contract = root.name("contractVersion").unwrap_or("undefined");
        let package = at(root.json.get("package"), "identity").unwrap_or(source);
        let name = short_name(package);
        if !valid_name(&name) {
            let node = types
                .iter()
                .find(|node| locus_for(self.ir, &node.pointer).is_some())
                .unwrap_or(root);
            let message = format!(
                "{}: name {} cannot be represented as a SysML unrestricted name",
                fragment(package),
                fragment(&name)
            );
            self.diagnostic(node, UNSUPPORTED, message);
            return None;
        }

        let mut text = format!(
            "package '{name}' {{\n  doc /* semantic identity: {package}; source {source}; contract {contract}; generator {IDENTITY} */\n"
        );
        for definition in definitions {
            text.push_str(definition);
        }
        text.push_str("}\n");
        Some(SysmlFile {
            path: "model.sysml",
            media_type: "text/x-sysml",
            semantic_identities: types
                .iter()
                .filter(|node| Kind::of(node) != Some(Kind::Scalar))
                .map(|node| node.identity().to_owned())
                .collect(),
            text,
        })
    }

    #[implements("FR-138-AC-5", "FR-138-AC-6")]
    fn check_collisions<'a>(&mut self, nodes: impl Iterator<Item = Node<'a>>, scope: &str) {
        let mut seen: HashMap<String, Node<'a>> = HashMap::new();
        for node in nodes {
            let name = node.short_name(node.name("displayName").or_else(|| node.name("name")));
            if name.is_empty() {
                continue;
            }
            if let Some(prior) = seen
                .get(&name)
                .filter(|prior| prior.identity() != node.identity())
            {
                let reason = format!(
                    "semantic identity tails {} collide in {scope}",
                    fragment(&name)
                );
                self.unsupported(prior, &reason);
                self.unsupported(&node, &reason);
            } else {
                seen.insert(name, node);
            }
        }
    }

    #[implements("FR-138-AC-5", "FR-138-AC-6")]
    fn definition(&mut self, node: &Node<'_>) -> Option<String> {
        self.refuse_members(
            node,
            &[
                "clauses",
                "constraints",
                "extensions",
                "operations",
                "relationships",
                "members",
            ],
        );
        let Some(kind) = Kind::of(node) else {
            let kind = string_value(node.json.get("kind"));
            self.unsupported(
                node,
                &format!("kind {} has no SysML mapping", fragment(&kind)),
            );
            return None;
        };
        for (forbidden, reason) in [
            (
                node.json.get("abstract").and_then(Json::as_bool) == Some(true),
                "abstract type semantics have no SysML mapping",
            ),
            (
                !array(node.json, "supertypes").is_empty(),
                "supertypes have no SysML mapping",
            ),
            (
                !array(node.json, "identityFields").is_empty(),
                "identity fields have no SysML mapping",
            ),
        ] {
            if forbidden {
                self.unsupported(node, reason);
                return None;
            }
        }
        match kind {
            Kind::Record => self.record(node),
            Kind::Enum => self.enum_definition(node),
            Kind::Alias => self.alias(node),
            Kind::Scalar => {
                if scalar_name(node).is_none() {
                    self.unsupported(
                        node,
                        &format!(
                            "scalar {} has no SysML mapping",
                            fragment(node.name("scalar").unwrap_or("undefined"))
                        ),
                    );
                }
                None
            }
        }
    }

    fn record(&mut self, node: &Node<'_>) -> Option<String> {
        let name = self.identifier(node, "displayName")?;
        let mut text = format!(
            "  doc /* semantic identity: {} */\n  item def {name} {{\n",
            node.identity()
        );
        for field in node.list("fields") {
            self.refuse_members(&field, &["constraints", "extensions"]);
            if field.name("defaultKind") != Some("none")
                || field.json.get("nullable").and_then(Json::as_bool) == Some(true)
            {
                self.unsupported(&field, "field default or nullability has no SysML mapping");
            }
            let name = self.identifier(&field, "name");
            let target = self.field_type(&field);
            if let (Some(name), Some(target)) = (name, target) {
                let _ = writeln!(
                    text,
                    "    doc /* semantic identity: {} */\n    attribute {name} : {target}{};",
                    field.identity(),
                    cardinality(field.json)
                );
            }
        }
        text.push_str("  }\n");
        Some(text)
    }

    fn enum_definition(&mut self, node: &Node<'_>) -> Option<String> {
        let name = self.identifier(node, "displayName")?;
        let mut text = format!(
            "  doc /* semantic identity: {} */\n  enum def {name} {{\n",
            node.identity()
        );
        for variant in node.list("variants") {
            if let Some(name) = self.identifier(&variant, "name") {
                let _ = writeln!(text, "    {name};");
            }
        }
        text.push_str("  }\n");
        Some(text)
    }

    fn alias(&mut self, node: &Node<'_>) -> Option<String> {
        let name = self.identifier(node, "displayName");
        let reference = node.name("target").unwrap_or("undefined");
        let Some(target) = self.definitions.get(reference).cloned() else {
            self.unsupported(
                node,
                &format!(
                    "alias target {} names no declared type and has no SysML mapping",
                    fragment(reference)
                ),
            );
            return None;
        };
        let target_name = scalar_name(&target)
            .map(str::to_owned)
            .or_else(|| self.identifier(&target, "displayName"));
        Some(format!(
            "  doc /* semantic identity: {} */\n  alias {} for {};\n",
            node.identity(),
            name?,
            target_name?
        ))
    }

    #[implements("FR-144-AC-21")]
    fn field_type(&mut self, field: &Node<'_>) -> Option<String> {
        let reference = field.name("typeRef").unwrap_or("undefined");
        let Some(target) = self.definitions.get(reference).cloned() else {
            self.unsupported(
                field,
                &format!("type {} has no SysML mapping", fragment(reference)),
            );
            return None;
        };
        if let Some(name) = scalar_name(&target) {
            let loss = match target.name("scalar") {
                Some("float32") => Some("float32 width 32".to_owned()),
                Some("float64") => Some("float64 width 64".to_owned()),
                Some("decimal") => {
                    let decimal = target.json.get("decimal");
                    Some(format!(
                        "decimal policy precision {}, scale {}",
                        string_value(decimal.and_then(|node| node.get("precision"))),
                        string_value(decimal.and_then(|node| node.get("scale")))
                    ))
                }
                _ => None,
            };
            if let Some(loss) = loss {
                let field_name = fragment(field.name("name").unwrap_or("undefined"));
                let scalar = target.name("scalar").unwrap_or("undefined");
                self.diagnostic(
                    field,
                    DECLARED_LOSS,
                    format!(
                        "field {field_name} maps {scalar} to ScalarValues::Real and loses {loss}"
                    ),
                );
            }
            return Some(name.to_owned());
        }
        match Kind::of(&target) {
            Some(Kind::Enum) => self.identifier(&target, "displayName"),
            Some(Kind::Record) => {
                self.unsupported(
                    field,
                    &format!(
                        "record-valued field {} has no SysML attribute mapping",
                        fragment(field.name("name").unwrap_or("undefined"))
                    ),
                );
                None
            }
            _ => {
                self.unsupported(
                    field,
                    &format!("type {} has no SysML field mapping", fragment(reference)),
                );
                None
            }
        }
    }

    fn identifier(&mut self, node: &Node<'_>, fallback: &str) -> Option<String> {
        let supplied = node.json.get(fallback);
        let fallback = supplied.and_then(Json::as_str);
        let name = node.short_name(fallback);
        if supplied.is_some() && !fallback.is_some_and(valid_name) {
            self.unsupported_name(node, &string_value(supplied));
            return None;
        }
        if !valid_name(&name) {
            self.unsupported_name(node, &name);
            return None;
        }
        Some(format!("'{name}'"))
    }

    fn unsupported_name(&mut self, node: &Node<'_>, name: &str) {
        self.unsupported(
            node,
            &format!(
                "name {} cannot be represented as a SysML unrestricted name",
                fragment(name)
            ),
        );
    }

    fn refuse_members(&mut self, parent: &Node<'_>, members: &[&str]) {
        for name in members {
            for node in parent.list(name) {
                self.unsupported(&node, &format!("{name} has no SysML mapping"));
            }
        }
    }

    #[implements("FR-138-AC-5", "FR-138-AC-6")]
    fn unsupported(&mut self, node: &Node<'_>, reason: &str) {
        let label = node
            .json
            .as_str()
            .or_else(|| node.name("identity"))
            .or_else(|| node.name("name"))
            .unwrap_or("node");
        self.diagnostic(node, UNSUPPORTED, format!("{}: {reason}", fragment(label)));
    }

    fn diagnostic(&mut self, node: &Node<'_>, code: &'static str, message: String) {
        let blocking = code == UNSUPPORTED;
        self.diagnostics.push(Located {
            code,
            severity: if blocking {
                Severity::Error
            } else {
                Severity::Warning
            },
            message,
            owner: IDENTITY.to_owned(),
            blocking,
            pointer: node.pointer.clone(),
            locus: locus_for(self.ir, &node.pointer),
        });
    }
}

fn scalar_name(node: &Node<'_>) -> Option<&'static str> {
    if Kind::of(node) != Some(Kind::Scalar) {
        return None;
    }
    match node.name("scalar")? {
        "boolean" => Some("ScalarValues::Boolean"),
        "integer" => Some("ScalarValues::Integer"),
        "decimal" | "float32" | "float64" => Some("ScalarValues::Real"),
        "string" => Some("ScalarValues::String"),
        _ => None,
    }
}

pub(crate) fn short_name(identity: &str) -> String {
    let tail = identity.rsplit('/').next().unwrap_or_default();
    tail.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect()
}

fn valid_name(name: &str) -> bool {
    !name.is_empty() && !name.contains(['\n', '\r', '\''])
}

fn at<'a>(node: Option<&'a Json>, key: &str) -> Option<&'a str> {
    node?.get(key)?.as_str()
}

fn cardinality(field: &Json) -> String {
    let multiplicity = field.get("multiplicity");
    let lower = multiplicity
        .and_then(|node| node.get("lower"))
        .and_then(Json::as_i64)
        .unwrap_or(1);
    let upper = multiplicity
        .and_then(|node| node.get("upper"))
        .and_then(Json::as_i64);
    if lower == 1 && upper == Some(1) {
        String::new()
    } else {
        let upper = upper.map_or_else(|| "*".to_owned(), |value| value.to_string());
        format!(" [{lower}..{upper}]")
    }
}

fn string_value(node: Option<&Json>) -> String {
    match node {
        Some(Json::Str(value) | Json::Number(value)) => value.clone(),
        Some(Json::Object(_)) => "[object Object]".to_owned(),
        Some(Json::Bool(value)) => value.to_string(),
        Some(Json::Null) => "null".to_owned(),
        Some(Json::Array(_)) => String::new(),
        None => "undefined".to_owned(),
    }
}

fn fragment(text: &str) -> String {
    let mut result = String::new();
    let mut whitespace = false;
    let mut units = 0;
    for ch in text.chars() {
        let space = ch.is_whitespace();
        if space && whitespace {
            continue;
        }
        let ch = if space { ' ' } else { ch };
        units += ch.len_utf16();
        if units > 120 {
            while result.encode_utf16().count() > 119 {
                result.pop();
            }
            result.push('…');
            return result;
        }
        result.push(ch);
        whitespace = space;
    }
    result
}
