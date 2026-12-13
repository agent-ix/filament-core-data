use std::collections::{BTreeSet, HashMap};
use std::fmt;

use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::rules::{Document, Resolved};
use agent_ix_semantic_ir::schema::MAX_SAFE_INTEGER;
use agent_ix_semantic_ir::vocabulary::{Declaration, Identity, Shape};
use ix_trace_rs::implements;

use super::names::{reserve, Collision};
use crate::array;
use crate::rust_serde::model::Types;

const WIRE_FORM: &str = "ix://agent-ix/semantic-core/extension/untagged-union-wire-form";

/// The identity under which the generated `OperationResult` type reserves its
/// name, so a document type of that name is refused as a collision.
pub(super) const OPERATION_RESULT: (&str, &str) =
    ("ix://agent-ix/generated/OperationResult", "OperationResult");

pub(super) struct Model<'a> {
    pub(super) entries: Vec<Entry<'a>>,
    pub(super) document: &'a Json,
    constructs: HashMap<(&'a str, &'a str), Declaration>,
    semantic: Document<'a>,
    pub(super) field_names: HashMap<&'a str, &'a str>,
    /// The document's types, with their effective fields and states.
    pub(super) types: Types<'a>,
}

impl<'a> Model<'a> {
    pub(super) fn declaration(&self, node: &'a Json) -> Option<&Declaration> {
        self.constructs.get(&construct_key(node)?)
    }

    pub(super) fn native_scalar(&self, identity: &str) -> Option<&'static str> {
        identity.strip_prefix(agent_ix_semantic_ir::rules::NATIVE_PREFIX)?;
        match self.semantic.resolve(identity) {
            Some(Resolved::Native(scalar)) => Some(scalar),
            _ => None,
        }
    }

    pub(super) fn equality(&self, entry: &Entry<'a>) -> Option<Identity> {
        let declaration = self.declaration(entry.authored)?;
        match declaration.identity {
            Identity::Value => Some(Identity::Value),
            Identity::Identified
                if entry.authored.get("abstract").and_then(Json::as_bool) != Some(true) =>
            {
                Some(Identity::Identified)
            }
            _ => None,
        }
    }
}

pub(super) struct Entry<'a> {
    pub(super) name: String,
    pub(super) authored: &'a Json,
    pub(super) form: Form<'a>,
    pub(super) validation: Validation<'a>,
}

pub(super) struct Validation<'a> {
    pub(super) scalar: Option<&'a str>,
    pub(super) constraints: Vec<&'a Json>,
    pub(super) decimal: Option<&'a Json>,
    pub(super) bounds: Option<IntegerBounds>,
}

#[derive(Default)]
pub(super) struct IntegerBounds {
    pub(super) lower: Option<i128>,
    pub(super) upper: Option<i128>,
}

impl IntegerBounds {
    pub(super) const SAFE: i128 = MAX_SAFE_INTEGER as i128;

    pub(super) fn wide(&self) -> bool {
        [self.lower, self.upper]
            .into_iter()
            .flatten()
            .any(|bound| !(-Self::SAFE..=Self::SAFE).contains(&bound))
    }

    pub(super) fn empty(&self) -> bool {
        self.lower.unwrap_or(-Self::SAFE) > self.upper.unwrap_or(Self::SAFE)
    }

    fn read(constraints: &[&Json]) -> Self {
        let (mut lower, mut upper) = (None::<i128>, None::<i128>);
        for bound in constraints {
            let Some(value) = bound
                .get("operands")
                .and_then(|object| object.get("value"))
                .and_then(Json::as_str)
                .and_then(|text| text.parse::<i128>().ok())
            else {
                continue;
            };
            let keyword = text(bound, "keyword");
            match keyword {
                "min" | "exclusiveMin" => {
                    let value = value.saturating_add(i128::from(keyword == "exclusiveMin"));
                    lower = Some(lower.map_or(value, |lower| lower.max(value)));
                }
                "max" | "exclusiveMax" => {
                    let value = value.saturating_sub(i128::from(keyword == "exclusiveMax"));
                    upper = Some(upper.map_or(value, |upper| upper.min(value)));
                }
                _ => {}
            }
        }
        Self { lower, upper }
    }
}

pub(super) enum Form<'a> {
    Scalar {
        scalar: &'a str,
        primitive: &'static str,
    },
    Record {
        fields: Vec<Member<'a>>,
        states: Option<Vec<&'a str>>,
    },
    Alias(String),
    Enum(Vec<&'a str>),
    Union {
        variants: Vec<Variant<'a>>,
        untagged: bool,
    },
    Sequence(String),
    Map(String),
    Reference(&'a str),
    Interface {
        fields: Vec<Member<'a>>,
        operations: Vec<Operation<'a>>,
    },
    Namespace,
}

pub(super) struct Variant<'a> {
    pub(super) name: &'a str,
    pub(super) payload: Option<String>,
    pub(super) type_ref: Option<&'a str>,
}

pub(super) struct Member<'a> {
    pub(super) authored: &'a Json,
    pub(super) name: &'a str,
    pub(super) element: String,
    pub(super) optional: bool,
    pub(super) nullable: bool,
    pub(super) collection: bool,
    pub(super) local: Option<LocalValidation<'a>>,
}

pub(super) struct LocalValidation<'a> {
    pub(super) kind: &'a str,
    pub(super) rules: Validation<'a>,
    pub(super) own_wire: bool,
}

pub(super) struct Operation<'a> {
    pub(super) name: &'a str,
    pub(super) params: Vec<Member<'a>>,
    pub(super) returns: Option<Member<'a>>,
    /// The element type of the declared failure.
    pub(super) fails: Option<String>,
}

#[derive(Debug)]
pub(super) enum ModelError<'a> {
    Invalid,
    Names(Vec<Collision<'a>>),
    Unsupported { identity: &'a str, kind: &'a str },
    InheritedField { identity: &'a str, name: &'a str },
}

impl fmt::Display for ModelError<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid => formatter.write_str("TypeScript requires admitted Semantic IR"),
            Self::Names(collisions) => {
                let descriptions = collisions
                    .iter()
                    .map(|collision| {
                        format!(
                            "{} is minted by {}",
                            collision.identifier,
                            collision.owners.join(", ")
                        )
                    })
                    .collect::<Vec<_>>();
                formatter.write_str(&descriptions.join("\n"))
            }
            Self::Unsupported { identity, kind } => write!(
                formatter,
                "TypeScript has no `{kind}` declaration for {identity}"
            ),
            Self::InheritedField { identity, name } => write!(
                formatter,
                "two effective fields on {identity} are named {name}"
            ),
        }
    }
}

struct Resolver<'a> {
    document: Document<'a>,
    names: HashMap<&'a str, String>,
    constructs: HashMap<(&'a str, &'a str), Declaration>,
    constraints: HashMap<&'a str, Vec<&'a Json>>,
}

#[implements("FR-064-AC-14", "FR-064-AC-19", "FR-064-AC-29")]
pub(super) fn resolve(bundle: &Json) -> Result<Model<'_>, ModelError<'_>> {
    let ir = bundle.get("ir").ok_or(ModelError::Invalid)?;
    let document = Document::read(bundle).ok_or(ModelError::Invalid)?;
    let definitions = ordered(array(ir, "types"));
    let constructs: HashMap<(&str, &str), Declaration> = array(ir, "constructs")
        .iter()
        .filter_map(|entry| {
            Some((
                construct_key(entry)?,
                Declaration::read(entry.get("construct")?).ok()?,
            ))
        })
        .collect();
    let emits_result = definitions.iter().any(|node| {
        kind_of(&constructs, node) == "interface"
            && array(node, "operations")
                .iter()
                .any(|operation| operation.get("fails").is_some())
    });
    let names = reserve(
        definitions
            .iter()
            .map(|node| (text(node, "identity"), text(node, "displayName")))
            .chain(emits_result.then_some(OPERATION_RESULT)),
    )
    .map_err(ModelError::Names)?;
    let mut constraints = HashMap::<&str, Vec<&Json>>::new();
    for definition in &definitions {
        for constraint in array(definition, "constraints") {
            let subject = constraint
                .get("appliesTo")
                .and_then(Json::as_str)
                .unwrap_or_else(|| text(definition, "identity"));
            constraints.entry(subject).or_default().push(constraint);
        }
    }
    let resolver = Resolver {
        document,
        names,
        constructs,
        constraints,
    };
    let field_names = definitions
        .iter()
        .flat_map(|entry| array(entry, "fields"))
        .map(|field| (text(field, "identity"), text(field, "name")))
        .collect();
    let types = Types::new(ir);
    let mut entries: Vec<Entry<'_>> = definitions
        .into_iter()
        .map(|entry| resolver.entry(entry))
        .collect::<Result<_, _>>()?;
    for entry in &mut entries {
        if let Form::Record {
            states: Some(states),
            ..
        } = &mut entry.form
        {
            *states = crate::enforcement::effective_states(&types, entry.authored)
                .into_iter()
                .map(|state| text(state, "name"))
                .collect();
        }
    }
    Ok(Model {
        entries,
        types,
        document: ir,
        constructs: resolver.constructs,
        semantic: resolver.document,
        field_names,
    })
}

impl<'a> Resolver<'a> {
    #[implements("FR-142-AC-20")]
    fn entry(&self, authored: &'a Json) -> Result<Entry<'a>, ModelError<'a>> {
        let identity = text(authored, "identity");
        let name = self.names[identity].clone();
        let kind = self.kind(authored);
        let validation = self.validation(identity, authored);
        let form = match kind {
            "scalar" => {
                let scalar = text(authored, "scalar");
                Form::Scalar {
                    scalar,
                    primitive: validation.primitive(scalar),
                }
            }
            "record" | "state_machine" => {
                let fields = self.fields(authored)?;
                let states = (kind == "state_machine").then(|| {
                    array(authored, "states")
                        .iter()
                        .map(|state| text(state, "name"))
                        .collect()
                });
                Form::Record { fields, states }
            }
            "alias" => match self.document.resolve(identity) {
                Some(Resolved::Node(node)) if text(node, "kind") == "scalar" => {
                    Form::Alias(validation.primitive(text(node, "scalar")).to_owned())
                }
                Some(Resolved::Native(scalar)) => {
                    Form::Alias(validation.primitive(scalar).to_owned())
                }
                _ => Form::Alias(self.element(text(authored, "target"))),
            },
            "enum" => Form::Enum(
                ordered(array(authored, "variants"))
                    .into_iter()
                    .map(|variant| text(variant, "name"))
                    .collect(),
            ),
            "union" => Form::Union {
                variants: ordered(array(authored, "variants"))
                    .into_iter()
                    .map(|variant| {
                        let type_ref = variant.get("payloadType").and_then(Json::as_str);
                        Variant {
                            name: text(variant, "name"),
                            payload: type_ref.map(|target| self.element(target)),
                            type_ref,
                        }
                    })
                    .collect(),
                untagged: extension(authored, WIRE_FORM)
                    .is_some_and(|payload| text(payload, "wireForm") == "untagged"),
            },
            "reference" => Form::Reference(text(authored, "target")),
            "sequence" => Form::Sequence(self.element(text(authored, "items"))),
            "map" => Form::Map(self.element(text(authored, "values"))),
            "interface" => Form::Interface {
                fields: self.fields(authored)?,
                operations: ordered(array(authored, "operations"))
                    .into_iter()
                    .map(|operation| Operation {
                        name: text(operation, "name"),
                        params: ordered(array(operation, "params"))
                            .into_iter()
                            .map(|parameter| self.member(parameter))
                            .collect(),
                        returns: operation.get("returns").map(|returns| self.member(returns)),
                        fails: operation
                            .get("fails")
                            .map(|fails| self.element(text(fails, "typeRef"))),
                    })
                    .collect(),
            },
            "namespace" => Form::Namespace,
            _ => return Err(ModelError::Unsupported { identity, kind }),
        };
        Ok(Entry {
            name,
            authored,
            form,
            validation,
        })
    }

    fn kind(&self, node: &'a Json) -> &'a str {
        kind_of(&self.constructs, node)
    }

    #[implements("FR-142-AC-20")]
    fn fields(&self, definition: &'a Json) -> Result<Vec<Member<'a>>, ModelError<'a>> {
        let mut nodes = vec![definition];
        let mut seen = BTreeSet::new();
        let mut fields = Vec::new();
        while let Some(parent) = nodes.pop() {
            if !seen.insert(text(parent, "identity")) {
                continue;
            }
            fields.extend(array(parent, "fields"));
            nodes.extend(
                array(parent, "supertypes")
                    .iter()
                    .filter_map(Json::as_str)
                    .filter_map(|identity| self.document.type_of(identity)),
            );
        }
        let redefined: BTreeSet<_> = fields
            .iter()
            .filter_map(|field| field.get("redefines").and_then(Json::as_str))
            .collect();
        fields.retain(|field| !redefined.contains(text(field, "identity")));
        fields.sort_unstable_by_key(|field| text(field, "identity"));
        let mut names = BTreeSet::new();
        if self.kind(definition) == "interface" {
            names.extend(
                array(definition, "operations")
                    .iter()
                    .map(|op| text(op, "name")),
            );
        }
        let mut members = Vec::new();
        for field in fields {
            let name = text(field, "name");
            if !names.insert(name) {
                return Err(ModelError::InheritedField {
                    identity: text(definition, "identity"),
                    name,
                });
            }
            members.push(self.member(field));
        }
        Ok(members)
    }

    fn member(&self, authored: &'a Json) -> Member<'a> {
        let bounds = authored.get("multiplicity");
        let target = text(authored, "typeRef");
        let local = self.local_validation(authored, target);
        let element = local.as_ref().filter(|local| local.own_wire).map_or_else(
            || self.element(target),
            |local| local.rules.primitive("integer").to_owned(),
        );
        Member {
            authored,
            name: text(authored, "name"),
            element,
            optional: text(authored, "presence") == "optional",
            nullable: authored.get("nullable").and_then(Json::as_bool) == Some(true),
            collection: bounds
                .and_then(|bounds| bounds.get("upper"))
                .and_then(Json::as_i64)
                .is_none_or(|upper| upper > 1),
            local,
        }
    }

    fn local_validation(&self, authored: &'a Json, target: &'a str) -> Option<LocalValidation<'a>> {
        let constraints = array(authored, "constraints");
        if constraints.is_empty() {
            return None;
        }
        let mut rules = self.validation(target, authored);
        let kind = match self.document.resolve(target) {
            Some(Resolved::Node(node)) => self.kind(node),
            Some(Resolved::Native(_)) => "scalar",
            _ => "",
        };
        let previous_wire = rules.wide();
        rules.constraints.extend(constraints);
        rules
            .constraints
            .sort_unstable_by_key(|constraint| text(constraint, "identity"));
        rules.bounds =
            (rules.scalar == Some("integer")).then(|| IntegerBounds::read(&rules.constraints));
        let own_wire = rules.wide() != previous_wire;
        if !own_wire {
            rules.constraints = constraints.iter().collect();
            rules
                .constraints
                .sort_unstable_by_key(|constraint| text(constraint, "identity"));
        }
        Some(LocalValidation {
            kind,
            rules,
            own_wire,
        })
    }

    fn element(&self, identity: &str) -> String {
        if let Some(name) = self.names.get(identity) {
            return name.clone();
        }
        match self.document.resolve(identity) {
            Some(Resolved::Native(scalar)) => primitive(scalar, false),
            _ => "never",
        }
        .to_owned()
    }

    fn validation(&self, mut identity: &'a str, node: &'a Json) -> Validation<'a> {
        let scalar = match self.document.resolve(identity) {
            Some(Resolved::Node(node)) if text(node, "kind") == "scalar" => {
                Some(text(node, "scalar"))
            }
            Some(Resolved::Native(scalar)) => Some(scalar),
            _ => None,
        };
        let decimal = node.get("decimal");
        let mut seen = BTreeSet::new();
        let mut constraints = Vec::new();
        while let Some(node) = self
            .document
            .type_of(identity)
            .filter(|_| seen.insert(identity))
        {
            constraints.extend(
                self.constraints
                    .get(identity)
                    .into_iter()
                    .flatten()
                    .copied(),
            );
            if self.kind(node) != "alias" {
                break;
            }
            identity = text(node, "target");
        }
        constraints.sort_unstable_by_key(|constraint| text(constraint, "identity"));
        let bounds = (scalar == Some("integer")).then(|| IntegerBounds::read(&constraints));
        Validation {
            scalar,
            constraints,
            decimal,
            bounds,
        }
    }
}

fn construct_key(node: &Json) -> Option<(&str, &str)> {
    let kind = node.get("kind")?;
    Some((kind.get("module")?.as_str()?, kind.get("name")?.as_str()?))
}

impl Validation<'_> {
    pub(super) fn wide(&self) -> bool {
        self.bounds.as_ref().is_some_and(IntegerBounds::wide)
    }

    fn primitive(&self, scalar: &str) -> &'static str {
        primitive(scalar, self.wide())
    }
}

fn primitive(scalar: &str, wide: bool) -> &'static str {
    match scalar {
        "integer" if wide => "string",
        "integer" | "float32" | "float64" => "number",
        "boolean" => "boolean",
        "decimal" | "string" | "bytes" | "date" | "datetime" | "duration" | "uuid" => "string",
        "any" => "unknown",
        _ => "never",
    }
}

pub(super) fn text<'a>(node: &'a Json, member: &str) -> &'a str {
    node.get(member).and_then(Json::as_str).unwrap_or_default()
}

fn ordered(nodes: &[Json]) -> Vec<&Json> {
    let mut nodes: Vec<_> = nodes.iter().collect();
    nodes.sort_unstable_by_key(|node| text(node, "identity"));
    nodes
}

pub(super) fn extension<'a>(node: &'a Json, identity: &str) -> Option<&'a Json> {
    array(node, "extensions")
        .iter()
        .find(|entry| text(entry, "identity") == identity)?
        .get("payload")
}

/// The declaration kind of a type: its construct shape, or the authored kind
/// when no construct declares it.
fn kind_of<'a>(constructs: &HashMap<(&'a str, &'a str), Declaration>, node: &'a Json) -> &'a str {
    construct_key(node)
        .and_then(|key| constructs.get(&key))
        .map_or_else(
            || text(node, "kind"),
            |declaration| match declaration.shape {
                Shape::Record | Shape::Sequence => "record",
                Shape::StateMachine => "state_machine",
                Shape::Enumeration => "enum",
                Shape::Interface => "interface",
                Shape::Namespace => "namespace",
                Shape::Alias => "alias",
                Shape::Tuple => "tuple",
            },
        )
}
