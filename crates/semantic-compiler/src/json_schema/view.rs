use std::collections::{BTreeMap, BTreeSet};

use agent_ix_semantic_ir::diag::{Located, Severity};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::vocabulary::{Declaration, Identity, Member, Presence, Shape};
use ix_trace_rs::implements;

use crate::enforcement::{Generated, Subjects};

use super::{
    compare_name, copy_nonempty, copy_present, get, keywords, list, loss, object, short_name,
    string, text, Object, COMPILER, DRAFT, NULL,
};

pub(super) struct View<'a> {
    authored_types: &'a [Json],
    types: BTreeMap<&'a str, &'a Json>,
    declarations: BTreeMap<(&'a str, &'a str), Declaration>,
    subjects: Subjects<'a>,
}

impl<'a> View<'a> {
    pub(super) fn new(ir: &'a Json) -> Self {
        let declarations = list(ir, "constructs")
            .iter()
            .filter_map(|entry| {
                Some((
                    kind_key(get(entry, "kind"))?,
                    Declaration::read(get(entry, "construct")).ok()?,
                ))
            })
            .collect();
        let authored_types = list(ir, "types");
        let types: BTreeMap<&str, &Json> = authored_types
            .iter()
            .map(|entry| (text(entry, "identity"), entry))
            .collect();
        Self {
            authored_types,
            types,
            declarations,
            subjects: Subjects::new(ir),
        }
    }

    pub(super) fn refused(&self) -> &[Located] {
        self.subjects.refused()
    }

    pub(super) fn default_refusals(&self, ir: &Json) -> Vec<Located> {
        crate::default_check::refused(ir, &self.subjects)
    }

    fn declaration(&self, node: &'a Json) -> Option<&Declaration> {
        let key = kind_key(get(node, "kind"))?;
        self.declarations.get(&key)
    }

    fn render_kind(&self, node: &'a Json) -> &'a str {
        if let Some(declaration) = self.declaration(node) {
            return match declaration.shape {
                Shape::Record | Shape::StateMachine | Shape::Sequence => "record",
                Shape::Enumeration => "enum",
                Shape::Interface => "interface",
                Shape::Namespace => "namespace",
                Shape::Alias => "alias",
                Shape::Tuple => "tuple",
            };
        }
        text(node, "kind")
    }

    fn is_alias(&self, node: &'a Json) -> bool {
        self.render_kind(node) == "alias"
    }

    fn reference(&self, identity: &str) -> Object {
        if let Some(native) = keywords::native(identity) {
            return keywords::scalar(native).unwrap_or_default();
        }
        self.types
            .get(identity)
            .map_or_else(Object::default, |target| {
                Object::new([("$ref", string(format!("./{}.json", short_name(target))))])
            })
    }

    pub(super) fn scalar(&self, identity: &str, native: Option<&str>) -> Option<&'a str> {
        let mut seen = BTreeSet::new();
        let mut current = identity;
        while seen.insert(current) {
            if let Some(name) = keywords::native(current) {
                return (name == "decimal" || native == Some(name)).then_some(name);
            }
            let node = self.types.get(current)?;
            if text(node, "kind") == "scalar" {
                return get(node, "scalar").as_str();
            }
            if !self.is_alias(node) && text(node, "kind") != "reference" {
                break;
            }
            current = get(node, "target").as_str()?;
        }
        None
    }

    fn decimal_policy(&self, identity: &str) -> &'a Json {
        if self.scalar(identity, None) != Some("decimal") {
            return &NULL;
        }
        let mut seen = BTreeSet::new();
        let mut current = identity;
        while seen.insert(current) {
            let Some(node) = self.types.get(current) else {
                break;
            };
            if let Some(policy) = node.get("decimal") {
                return policy;
            }
            if !self.is_alias(node) && text(node, "kind") != "reference" {
                break;
            }
            current = text(node, "target");
        }
        &NULL
    }

    /// The constraints whose subject is `node`: those of any type list whose
    /// `appliesTo` names it, and those of its own list that name no other type.
    #[implements("FR-100-AC-19")]
    pub(super) fn constraints_of(&self, node: &'a Json) -> Vec<&'a Json> {
        self.subjects.of(text(node, "identity"))
    }

    pub(super) fn chain_constraints(&self, identity: &str) -> Vec<&'a Json> {
        let mut chain = Vec::new();
        let mut seen = BTreeSet::new();
        let mut current = identity;
        while seen.insert(current) {
            let Some(node) = self.types.get(current) else {
                break;
            };
            chain.push(self.constraints_of(node));
            if !self.is_alias(node) && text(node, "kind") != "reference" {
                break;
            }
            current = text(node, "target");
        }
        chain.into_iter().rev().flatten().collect()
    }

    /// Whether an integer member's own restrictions and its type's chain
    /// would be written in different wire forms (a safe number beside a wide
    /// interval string): no value satisfies both branches of the `allOf`.
    #[implements("FR-100-AC-51")]
    pub(super) fn integer_forms_differ(&self, reference: &str, own: &[Json]) -> bool {
        let chain = self.chain_constraints(reference);
        let form = |entries: Vec<&Json>| {
            keywords::integer(entries.into_iter())
                .get("type")
                .and_then(Json::as_str)
                .map(str::to_owned)
        };
        let combined = form(chain.iter().copied().chain(own).collect());
        form(chain) != combined || form(own.iter().collect()) != combined
    }

    /// The schema of a member whose own restriction and its type's chain
    /// state a pair that one schema object cannot hold (`unholdable_pairs`):
    /// the type's schema and the member's own restrictions as two branches of
    /// one `allOf`, so a validator asserts both.
    #[implements(
        "FR-100-AC-36",
        "FR-100-AC-41",
        "FR-100-AC-42",
        "FR-100-AC-43",
        "FR-100-AC-44"
    )]
    fn restated_apart(
        &self,
        reference: &str,
        own: &[Json],
        kind: &str,
        subject: Option<&str>,
        policy: &Json,
    ) -> Object {
        let mut member = if subject == Some("integer") {
            keywords::integer(own.iter())
        } else {
            Object::default()
        };
        keywords::constrain(&mut member, own, kind, subject, policy);
        Object::new([(
            "allOf",
            Json::Array(vec![
                self.reference(reference).into_json(),
                member.into_json(),
            ]),
        )])
    }

    /// The schema of a string, `float32` or `float64` member that states a
    /// constraint of its own over a type whose chain states any: the chain
    /// written first and the member's over it, so that one schema object holds
    /// both sets, the tighter of each pair of bounds is the one kept, and no
    /// `$ref` hides the type's constraints from the Python models.
    #[implements("FR-100-AC-37", "FR-100-AC-38", "FR-100-AC-45")]
    fn restated_chain(&self, reference: &str, own: &[Json]) -> Option<Object> {
        let scalar = [
            "string", "float32", "float64", "boolean", "uuid", "bytes", "date", "datetime",
            "duration",
        ]
        .into_iter()
        .find(|name| self.scalar(reference, Some(name)) == Some(*name))?;
        let inherited = self.chain_constraints(reference);
        if own.is_empty() || inherited.is_empty() {
            return None;
        }
        let mut schema = keywords::scalar(scalar)?;
        keywords::constrain(&mut schema, inherited, "alias", Some(scalar), &Json::Null);
        Some(schema)
    }

    /// The native string, number, boolean, uuid, bytes, date, timestamp or duration
    /// type an alias of another alias resolves to: the schema of such a chain
    /// is written inline with the constraints of every alias along it, as one
    /// over a declared scalar is,
    /// because the Python producer reads a chain of single `$ref` aliases as an
    /// empty model.
    #[implements("FR-100-AC-49")]
    fn chained_native(&self, node: &'a Json) -> Option<&'a str> {
        self.types
            .get(text(node, "target"))
            .filter(|target| self.is_alias(target))?;
        [
            "string", "float32", "float64", "boolean", "uuid", "bytes", "date", "datetime",
            "duration",
        ]
        .into_iter()
        .find(|name| self.scalar(text(node, "identity"), Some(name)) == Some(*name))
    }

    fn alias_scalar_schema(&self, node: &'a Json) -> Object {
        let identity = text(node, "identity");
        let target = text(node, "target");
        let scalar = self
            .scalar(identity, None)
            .or_else(|| self.chained_native(node));
        let inline = scalar
            .filter(|scalar| *scalar != "decimal")
            .and_then(keywords::scalar);
        let Some(mut schema) = inline else {
            return Object::new([(
                "allOf",
                Json::Array(vec![self.reference(target).into_json()]),
            )]);
        };
        let mut seen = BTreeSet::from([identity]);
        let mut ancestor = self.types.get(target).copied();
        while let Some(current) = ancestor.filter(|entry| seen.insert(text(entry, "identity"))) {
            keywords::constrain(
                &mut schema,
                self.constraints_of(current),
                text(current, "kind"),
                scalar,
                &Json::Null,
            );
            ancestor = self
                .is_alias(current)
                .then(|| self.types.get(text(current, "target")).copied())
                .flatten();
        }
        schema
    }

    fn ancestors(&self, node: &'a Json) -> Vec<&'a Json> {
        let root = text(node, "identity");
        let mut seen = BTreeSet::new();
        let mut next = vec![(node, false)];
        let mut ordered = Vec::new();
        while let Some((node, returning)) = next.pop() {
            let identity = text(node, "identity");
            if returning {
                ordered.push(node);
                continue;
            }
            if !seen.insert(identity) {
                continue;
            }
            if identity != root {
                next.push((node, true));
            }
            for parent in list(node, "supertypes")
                .iter()
                .rev()
                .filter_map(Json::as_str)
            {
                if let Some(candidate) = self.types.get(parent) {
                    next.push((candidate, false));
                }
            }
        }
        ordered
    }

    fn declared_fields(&self, node: &'a Json) -> Vec<&'a Json> {
        self.ancestors(node)
            .into_iter()
            .chain([node])
            .flat_map(|entry| list(entry, "fields"))
            .collect()
    }

    #[implements("FR-142-AC-20")]
    pub(super) fn effective_fields(&self, node: &'a Json) -> Vec<&'a Json> {
        if !matches!(self.render_kind(node), "record" | "interface")
            || list(node, "supertypes").is_empty()
        {
            return list(node, "fields").iter().collect();
        }
        let declared = self.declared_fields(node);
        let redefined: BTreeSet<_> = declared
            .iter()
            .filter_map(|field| get(field, "redefines").as_str())
            .collect();
        let mut seen = BTreeSet::new();
        declared
            .into_iter()
            .filter(|field| {
                let identity = text(field, "identity");
                !redefined.contains(identity) && seen.insert(identity)
            })
            .collect()
    }

    #[implements("FR-142-AC-20")]
    pub(super) fn inherited_collisions(&self) -> Vec<Located> {
        let mut diagnostics = Vec::new();
        // The author's type order controls the source indices in the diagnostic.
        for (index, definition) in self.authored_types.iter().enumerate() {
            let interface = self.render_kind(definition) == "interface";
            if !interface
                && (self.render_kind(definition) != "record"
                    || list(definition, "supertypes").is_empty())
            {
                continue;
            }
            let mut seen = BTreeSet::new();
            if interface {
                seen.extend(
                    list(definition, "operations")
                        .iter()
                        .map(|operation| text(operation, "name")),
                );
            }
            for field in self.effective_fields(definition) {
                let name = text(field, "name");
                if !seen.insert(name) {
                    let pointer = format!("/ir/types/{index}/fields");
                    let what = if interface { "members" } else { "fields" };
                    let message = format!("{pointer}: two effective {what} are named {name}; one would be dropped, since neither redefines the other");
                    diagnostics.push(loss(pointer, message));
                }
            }
        }
        diagnostics
    }

    #[implements("FR-100-AC-50", "FR-100-AC-54")]
    pub(super) fn render_type(&self, node: &'a Json, id: &str) -> Json {
        let kind = self.render_kind(node);
        let identity = text(node, "identity");
        let facts = self.declaration(node);
        let mut schema = match kind {
            "scalar" => match text(node, "scalar") {
                "integer" => keywords::integer(self.constraints_of(node).into_iter()),
                "decimal" if node.has("decimal") => keywords::decimal(get(node, "decimal")),
                scalar => keywords::scalar(scalar).unwrap_or_default(),
            },
            "record" => self.record(node),
            "enum" => {
                let mut variants: Vec<_> = list(node, "variants").iter().collect();
                variants.sort_by(|left, right| compare_name(left, right));
                Object::new([
                    ("type", string("string")),
                    (
                        "enum",
                        Json::Array(
                            variants
                                .iter()
                                .map(|variant| get(variant, "name").clone())
                                .collect(),
                        ),
                    ),
                ])
            }
            "interface" | "namespace" => Object::new([("not", object([]))]),
            "union" => {
                let mut variants: Vec<_> = list(node, "variants").iter().collect();
                variants.sort_by(|left, right| compare_name(left, right));
                if text(node, "representation") == "untagged" {
                    Object::new([(
                        "anyOf",
                        Json::Array(
                            variants
                                .into_iter()
                                .filter_map(|variant| get(variant, "payloadType").as_str())
                                .map(|identity| self.reference(identity).into_json())
                                .collect(),
                        ),
                    )])
                } else {
                    Object::new([(
                        "oneOf",
                        Json::Array(
                            variants
                                .into_iter()
                                .map(|variant| self.union_variant(variant))
                                .collect(),
                        ),
                    )])
                }
            }
            "alias" => {
                if self.scalar(identity, Some("integer")) == Some("integer") {
                    let chain = self.chain_constraints(identity);
                    let mut integer = keywords::integer(chain.iter().copied());
                    for entry in chain.iter().filter(|entry| {
                        matches!(text(entry, "keyword"), "enumValues" | "notEnumValues")
                    }) {
                        keywords::constrain(
                            &mut integer,
                            [*entry],
                            "alias",
                            Some("integer"),
                            &NULL,
                        );
                    }
                    integer
                } else if node.has("decimal") {
                    keywords::decimal(get(node, "decimal"))
                } else {
                    self.alias_scalar_schema(node)
                }
            }
            "sequence" => Object::new([
                ("type", string("array")),
                ("items", self.reference(text(node, "items")).into_json()),
            ]),
            "map" => Object::new([
                ("type", string("object")),
                (
                    "additionalProperties",
                    self.reference(text(node, "values")).into_json(),
                ),
            ]),
            "reference" => Object::new([
                ("type", string("string")),
                ("x-agent-ix-reference-target", get(node, "target").clone()),
            ]),
            _ => Object::default(),
        };

        if kind == "record" {
            if facts.is_some_and(|declaration| declaration.immutable) {
                schema.set("readOnly", Json::Bool(true));
            }
            let states = self.state_names(node);
            if states.as_array().is_some_and(|values| !values.is_empty()) {
                schema.set(
                    "$defs",
                    object([(
                        &format!("{}State", short_name(node)),
                        object([("type", string("string")), ("enum", states)]),
                    )]),
                );
            }
        }

        let scalar = self.scalar(identity, None).or_else(|| {
            (text(node, "kind") == "alias")
                .then(|| {
                    self.scalar(identity, Some("integer"))
                        .or_else(|| self.scalar(identity, Some("float32")))
                        .filter(|name| matches!(*name, "integer" | "float32"))
                })
                .flatten()
        });
        let policy = self.decimal_policy(identity);
        keywords::constrain(
            &mut schema,
            self.constraints_of(node),
            text(node, "kind"),
            scalar,
            policy,
        );
        annotated(&mut schema, node);
        self.construct_annotations(&mut schema, node);
        let mut head = Object::new([("$schema", string(DRAFT)), ("$id", string(id))]);
        copy_present(&mut head, node, "displayName", "title");
        for (key, value) in schema.0 {
            head.set(&key, value);
        }
        head.into_json()
    }

    #[implements("FR-155-AC-15")]
    fn record(&self, node: &'a Json) -> Object {
        let mut fields = self.effective_fields(node);
        fields.sort_by(|left, right| compare_name(left, right));
        let mut properties = Object::default();
        let mut required = Vec::new();
        for field in fields {
            properties.set(text(field, "name"), self.field(field));
            if text(field, "presence") == "required" {
                required.push(get(field, "name").clone());
            }
        }
        let mut schema = Object::new([
            ("type", string("object")),
            ("properties", properties.into_json()),
        ]);
        if !required.is_empty() {
            schema.set("required", Json::Array(required));
        }
        if text(node, "unknownPolicy") == "reject" {
            schema.set("additionalProperties", Json::Bool(false));
        }
        if let Some(validation) = list(node, "extensions")
            .iter()
            .find(|extension| {
                text(extension, "identity")
                    == "ix://agent-ix/semantic-core/extension/json-schema-record-validation"
            })
            .map(|extension| get(get(extension, "payload"), "schema"))
        {
            for key in ["anyOf", "oneOf", "not"] {
                if let Some(value) = validation.get(key) {
                    schema.set(key, value.clone());
                }
            }
        }
        annotated(&mut schema, node);
        schema
    }

    #[implements("FR-100-AC-17")]
    fn union_variant(&self, variant: &'a Json) -> Json {
        let mut properties =
            Object::new([("kind", object([("const", get(variant, "name").clone())]))]);
        let mut required = vec![string("kind")];
        if let Some(payload) = get(variant, "payloadType").as_str() {
            properties.set("value", self.reference(payload).into_json());
            required.push(string("value"));
        }
        let mut schema = Object::new([
            ("type", string("object")),
            ("properties", properties.into_json()),
            ("required", Json::Array(required)),
            ("additionalProperties", Json::Bool(false)),
        ]);
        annotated(&mut schema, variant);
        schema.into_json()
    }

    #[implements("FR-100-AC-18", "FR-100-AC-20", "FR-100-AC-21", "FR-100-AC-54")]
    fn field(&self, field: &'a Json) -> Json {
        let reference = text(field, "typeRef");
        let mut schema = field
            .get("decimal")
            .map_or_else(|| self.reference(reference), keywords::decimal);
        let scalar = self.scalar(reference, None);
        let is_integer = self.scalar(reference, Some("integer")) == Some("integer");
        let inherited = if is_integer {
            self.chain_constraints(reference)
        } else {
            Vec::new()
        };
        let policy = field
            .get("decimal")
            .unwrap_or_else(|| self.decimal_policy(reference));
        let target = self.types.get(reference).copied();
        let own = list(field, "constraints");
        let held_apart = scalar != Some("decimal")
            && !keywords::unholdable_pairs(own, &self.chain_constraints(reference)).is_empty();
        if !held_apart
            && is_integer
            && (!inherited.is_empty()
                || own
                    .iter()
                    .any(|entry| keywords::is_bound(text(entry, "keyword"))))
        {
            let enumerations: Vec<&Json> = inherited
                .iter()
                .copied()
                .filter(|entry| matches!(text(entry, "keyword"), "enumValues" | "notEnumValues"))
                .collect();
            let mut integer = keywords::integer(inherited.into_iter().chain(own));
            keywords::constrain(&mut integer, enumerations, "alias", Some("integer"), &NULL);
            schema = integer;
        }
        let subject = if is_integer {
            Some("integer")
        } else {
            scalar
                .filter(|value| *value == "decimal")
                .or_else(|| keywords::native(reference))
                .or_else(|| {
                    self.scalar(reference, Some("float32"))
                        .filter(|name| *name == "float32")
                })
                .or_else(|| target.and_then(|target| get(target, "scalar").as_str()))
        };
        let kind = target.map_or("undefined", |node| text(node, "kind"));
        if held_apart {
            schema = self.restated_apart(reference, own, kind, subject, policy);
        } else {
            if let Some(inline) = self.restated_chain(reference, own) {
                schema = inline;
            }
            keywords::constrain(&mut schema, own, kind, subject, policy);
        }
        let integer_element = if held_apart {
            is_integer
                && keywords::integer(self.chain_constraints(reference).into_iter().chain(own))
                    .get("type")
                    .and_then(Json::as_str)
                    == Some("integer")
        } else {
            schema.get("type").and_then(Json::as_str) == Some("integer")
        };
        if let Some(multiplicity) = field.get("multiplicity") {
            let upper = get(multiplicity, "upper").as_i64();
            if upper.is_none_or(|value| value > 1) {
                schema = Object::new([("type", string("array")), ("items", schema.into_json())]);
                if get(multiplicity, "lower")
                    .as_i64()
                    .is_some_and(|lower| lower > 0)
                {
                    copy_present(&mut schema, multiplicity, "lower", "minItems");
                }
                copy_present(&mut schema, multiplicity, "upper", "maxItems");
                if get(multiplicity, "unique").as_bool() == Some(true) {
                    schema.set("uniqueItems", Json::Bool(true));
                }
            }
        }
        if get(field, "nullable").as_bool() == Some(true) {
            schema = Object::new([(
                "anyOf",
                Json::Array(vec![schema.into_json(), object([("type", string("null"))])]),
            )]);
        }
        if text(field, "defaultKind") == "semantic"
            && field.has("defaultValue")
            && self.fills_default(reference, own)
        {
            let scale = (scalar == Some("decimal"))
                .then(|| get(policy, "scale").as_i64())
                .flatten()
                .and_then(|scale| usize::try_from(scale).ok());
            let spelled = crate::enforcement::at_scale(get(field, "defaultValue"), scale);
            let default = &spelled;
            let wire = match default {
                Json::Array(items) if integer_element => {
                    Json::Array(items.iter().map(keywords::exact_integer).collect())
                }
                Json::Str(_) if integer_element => keywords::exact_integer(default),
                other => other.clone(),
            };
            schema.set("default", wire);
        }
        annotated(&mut schema, field);
        schema.into_json()
    }

    /// Whether a Python model built from this schema reads a member's `default`
    /// as the member's own type: a plain string, integer, decimal, boolean,
    /// number or enumeration does, while a member whose schema carries a
    /// `format` is read as a richer type than the text the default spells.
    fn fills_default(&self, reference: &str, own: &[Json]) -> bool {
        let format = |entries: &[&Json]| {
            entries
                .iter()
                .any(|entry| text(entry, "keyword") == "format")
        };
        if format(&own.iter().collect::<Vec<_>>()) {
            return false;
        }
        let mut seen = BTreeSet::new();
        let mut current = reference;
        while seen.insert(current) {
            if let Some(name) = keywords::native(current) {
                return matches!(
                    name,
                    "string" | "integer" | "decimal" | "boolean" | "float32" | "float64"
                );
            }
            let Some(node) = self.types.get(current) else {
                return false;
            };
            if format(&self.constraints_of(node)) {
                return false;
            }
            match self.render_kind(node) {
                "enum" => return true,
                "alias" | "reference" => current = text(node, "target"),
                _ => {
                    return matches!(
                        text(node, "scalar"),
                        "string"
                            | "integer"
                            | "decimal"
                            | "boolean"
                            | "number"
                            | "float32"
                            | "float64"
                    )
                }
            }
        }
        false
    }

    fn state_names(&self, node: &'a Json) -> Json {
        let names = list(node, "states")
            .iter()
            .map(|state| get(state, "name").clone())
            .collect();
        Json::Array(names)
    }

    #[implements("FR-142-AC-20")]
    fn construct_annotations(&self, schema: &mut Object, node: &'a Json) {
        let declaration = self.declaration(node);
        if declaration.is_some() {
            copy_present(schema, get(node, "kind"), "name", "x-agent-ix-kind");
        }
        copy_nonempty(schema, node, "supertypes", "x-agent-ix-supertypes");
        if get(node, "abstract").as_bool() == Some(true) {
            schema.set("x-agent-ix-abstract", Json::Bool(true));
        }
        let Some(declaration) = declaration else {
            return;
        };
        let structure: Vec<_> = crate::targets::structural_members(node)
            .map(|(key, _, value)| (key.to_owned(), value.clone()))
            .collect();
        if !structure.is_empty() {
            schema.set("x-agent-ix-structure", Json::Object(structure));
        }
        if declaration.shape == Shape::Interface {
            let fields = self.effective_fields(node);
            if !fields.is_empty() {
                schema.set(
                    "x-agent-ix-interface-fields",
                    Json::Array(fields.into_iter().cloned().collect()),
                );
            }
            if !schema
                .0
                .iter()
                .any(|(key, _)| key == "x-agent-ix-operations")
            {
                schema.set("x-agent-ix-operations", Json::Array(Vec::new()));
            }
        }
        let fields = self.declared_fields(node);
        let mut by_id: BTreeMap<_, _> = list(node, "fields")
            .iter()
            .map(|field| (text(field, "identity"), field))
            .collect();
        for inherited in self
            .ancestors(node)
            .into_iter()
            .flat_map(|parent| list(parent, "fields"))
        {
            by_id.insert(text(inherited, "identity"), inherited);
        }
        let name_of = |identity: &str| -> Option<&str> {
            fields
                .iter()
                .find(|field| text(field, "identity") == identity)
                .and_then(|field| get(field, "name").as_str())
        };

        if declaration.identity == Identity::Identified {
            let names = list(node, "identityFields")
                .iter()
                .filter_map(Json::as_str)
                .filter_map(|identity| {
                    by_id
                        .get(identity)
                        .and_then(|field| get(field, "name").as_str())
                })
                .map(string)
                .collect();
            schema.set("x-agent-ix-identity-fields", Json::Array(names));
        }
        let admits = |member| declaration.presence(member) != Presence::Forbidden;
        if admits(Member::Owner) {
            copy_present(schema, node, "owner", "x-agent-ix-owner");
        }
        if admits(Member::Members) {
            schema.set(
                "x-agent-ix-members",
                Json::Array(list(node, "members").to_vec()),
            );
        }
        if admits(Member::OccurrenceField) {
            if let Some(identity) = get(node, "occurrenceField").as_str() {
                schema.set(
                    "x-agent-ix-occurrence-field",
                    string(name_of(identity).unwrap_or(identity)),
                );
            }
        }
        if declaration.identity == Identity::Value {
            schema.set("x-agent-ix-equality", string("value"));
        }
        if admits(Member::States) {
            schema.set("x-agent-ix-states", self.state_names(node));
        }
        if admits(Member::Transitions) {
            schema.set("x-agent-ix-transitions", transitions(node));
        }
        if admits(Member::Steps) {
            let steps = list(node, "steps")
                .iter()
                .map(|step| {
                    let mut projected = Object::default();
                    for key in ["identity", "name", "stepKind"] {
                        copy_present(&mut projected, step, key, key);
                    }
                    for key in ["consumes", "emits"] {
                        projected.set(key, Json::Array(list(step, key).to_vec()));
                    }
                    projected.into_json()
                })
                .collect();
            schema.set("x-agent-ix-steps", Json::Array(steps));
        }
        if admits(Member::Persists) {
            schema.set(
                "x-agent-ix-persists",
                Json::Array(list(node, "persists").to_vec()),
            );
        }
        if admits(Member::Vocabulary) {
            let terms = list(node, "vocabulary")
                .iter()
                .map(|term| {
                    let mut projected = Object::default();
                    for key in ["term", "doc"] {
                        copy_present(&mut projected, term, key, key);
                    }
                    projected.into_json()
                })
                .collect();
            schema.set("x-agent-ix-vocabulary", Json::Array(terms));
        }
    }
}

fn kind_key(node: &Json) -> Option<(&str, &str)> {
    Some((get(node, "module").as_str()?, get(node, "name").as_str()?))
}

fn transitions(node: &Json) -> Json {
    let states: BTreeMap<_, _> = list(node, "states")
        .iter()
        .map(|state| (text(state, "identity"), get(state, "name")))
        .collect();
    let operations: BTreeMap<_, _> = list(node, "operations")
        .iter()
        .map(|operation| (text(operation, "identity"), get(operation, "name")))
        .collect();
    Json::Array(
        list(node, "transitions")
            .iter()
            .map(|transition| {
                let mut projected = Object::default();
                copy_present(&mut projected, transition, "identity", "identity");
                for (member, names) in
                    [("from", &states), ("to", &states), ("trigger", &operations)]
                {
                    if let Some(value) = transition.get(member) {
                        projected.set(
                            member,
                            names
                                .get(value.as_str().unwrap_or_default())
                                .copied()
                                .unwrap_or(value)
                                .clone(),
                        );
                    }
                }
                projected.set("emits", Json::Array(list(transition, "emits").to_vec()));
                copy_present(&mut projected, transition, "guard", "guard");
                projected.into_json()
            })
            .collect(),
    )
}

fn annotated(schema: &mut Object, node: &Json) {
    for (key, keyword) in [
        ("identity", "x-agent-ix-semantic-id"),
        ("unknownPolicy", "x-agent-ix-unknown-policy"),
    ] {
        copy_present(schema, node, key, keyword);
    }
    copy_nonempty(schema, node, "roles", "x-agent-ix-roles");
    copy_present(schema, node, "origin", "x-agent-ix-origin");
    copy_present(schema, node, "unit", "x-agent-ix-unit");
    for (key, keyword) in [
        ("relationships", "x-agent-ix-relationships"),
        ("operations", "x-agent-ix-operations"),
        ("clauses", "x-agent-ix-clauses"),
        ("occurrences", "x-agent-ix-occurrences"),
        ("extensions", "x-agent-ix-extensions"),
        ("subsets", "x-agent-ix-subsets"),
    ] {
        copy_nonempty(schema, node, key, keyword);
    }
    copy_present(schema, node, "redefines", "x-agent-ix-redefines");
    copy_nonempty(schema, node, "constraints", "x-agent-ix-constraints");
}

/// The one advisory per member kind a backend leaves unenforced at admission.
///
/// The advisory sits at the first occurrence of the kind that no generated
/// check covers. When every occurrence admission does not enforce has a
/// callable check, it sits at the first such occurrence and names that check.
#[implements("FR-142-AC-8", "FR-156-AC-26", "FR-156-AC-49")]
pub(crate) fn advisories(ir: &Json, backend: &str, generated: &Generated) -> Vec<Located> {
    let mut occurrences: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut add = |member: &'static str, pointer: String| {
        occurrences.entry(member).or_default().push(pointer);
    };
    for (index, ty) in list(ir, "types").iter().enumerate() {
        let at = format!("/ir/types/{index}");
        if !list(ty, "clauses").is_empty() {
            add("clauses", format!("{at}/clauses"));
        }
        for (index, operation) in list(ty, "operations").iter().enumerate() {
            for member in ["pre", "post"] {
                if list(operation, member)
                    .iter()
                    .any(|value| value.as_object().is_some())
                {
                    add("clauses", format!("{at}/operations/{index}/{member}"));
                }
            }
            if get(operation, "frame").as_object().is_some() {
                add("frames", format!("{at}/operations/{index}/frame"));
            }
        }
        for (index, transition) in list(ty, "transitions").iter().enumerate() {
            add("transitions", format!("{at}/transitions/{index}"));
            if get(transition, "guard").as_str().is_some() {
                add("guards", format!("{at}/transitions/{index}/guard"));
            }
        }
        for (index, field) in list(ty, "fields").iter().enumerate() {
            if !list(field, "subsets").is_empty() {
                add("subsets", format!("{at}/fields/{index}/subsets"));
            }
        }
    }
    if !list(ir, "populations").is_empty() {
        add("populations", "/ir/populations".to_owned());
    }
    ["clauses", "guards", "transitions", "subsets", "frames", "populations"].into_iter()
        .enumerate().filter_map(|(offset, member)| {
            let open: Vec<&String> = occurrences
                .get(member)?
                .iter()
                .filter(|pointer| !generated.admitted.contains(*pointer))
                .collect();
            let bare = open.iter().find(|pointer| !generated.callable.contains_key(**pointer));
            let pointer = (*bare.or(open.first())?).clone();
            let issue = 159 + offset;
            let message = match (bare, generated.callable.get(&pointer)) {
                (None, Some(check)) => format!("{pointer}: the {backend} backend carries {member} as data and enforces none at admission; the generated check `{check}` refuses a violation only when called (declared loss, agent-ix/filament-core-data#{issue})"),
                _ => format!("{pointer}: the {backend} backend carries {member} as data and enforces none (declared loss, agent-ix/filament-core-data#{issue})"),
            };
            Some(Located { pointer, code: "agent-ix.compiler.CONSTRUCT_MEMBER_UNENFORCED", message, owner: COMPILER.to_owned(), blocking: false, severity: Severity::Info, locus: None })
        }).collect()
}
