use std::collections::{HashMap, HashSet};

use agent_ix_semantic_ir::diag::{child, index, is_source_locus, Located};
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

use super::{finding, finding_from, Limits, INVALID_MULTIPLICITY};
use crate::array;

const DUPLICATE_IDENTITY: &str = "agent-ix.semantic-ir.DUPLICATE_IDENTITY";
const DUPLICATE_FIELD_NAME: &str = "agent-ix.semantic-ir.DUPLICATE_FIELD_NAME";
const DUPLICATE_PARAM: &str = "agent-ix.semantic-ir.DUPLICATE_PARAM";
const DUPLICATE_CLAUSE_ID: &str = "agent-ix.semantic-ir.DUPLICATE_CLAUSE_ID";
const DANGLING_CLAUSE_REF: &str = "agent-ix.semantic-ir.DANGLING_CLAUSE_REF";
const MISSING_SOURCE_SPAN: &str = "agent-ix.semantic-ir.MISSING_SOURCE_SPAN";
const UNRESOLVED_TYPE_REF: &str = "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF";
const DECIMAL_POLICY_MISSING: &str = "agent-ix.semantic-ir.DECIMAL_POLICY_MISSING";
const DECIMAL_POLICY_CONFLICT: &str = "agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT";
const UNRESOLVED_ELEMENT_TYPE: &str = "agent-ix.semantic-ir.UNRESOLVED_ELEMENT_TYPE";
const UNRESOLVED_VARIANT_PAYLOAD: &str = "agent-ix.semantic-ir.UNRESOLVED_VARIANT_PAYLOAD";
const UNRESOLVED_OCCURRENCE: &str = "agent-ix.semantic-ir.UNRESOLVED_OCCURRENCE_DEFINITION";
const ALIAS_CYCLE: &str = "agent-ix.semantic-ir.ALIAS_CYCLE";
const DEPTH_LIMIT: &str = "agent-ix.semantic-ir.DEPTH_LIMIT_EXCEEDED";
const UNIT_ON_NON_SCALAR: &str = "agent-ix.semantic-ir.UNIT_ON_NON_SCALAR";
const UNRESOLVED_RELATIONSHIP_TARGET: &str = "agent-ix.semantic-ir.UNRESOLVED_RELATIONSHIP_TARGET";
const INVALID_RELATIONSHIP_SOURCE: &str = "agent-ix.semantic-ir.INVALID_RELATIONSHIP_SOURCE";
const COMPOSITE_CYCLE: &str = "agent-ix.semantic-ir.COMPOSITE_CYCLE";
const INVALID_CLOCK_MEMBER: &str = "agent-ix.semantic-ir.INVALID_CLOCK_MEMBER";
/// The native clock type reference: a clock place, never a document node.
const INVALID_DEFAULT_VALUE: &str = "agent-ix.semantic-ir.INVALID_DEFAULT_VALUE";
const CLOCK: &str = "ix://filament/native/Clock";

/// What carries a decimal policy: a field, parameter or type definition, an
/// operation result or an alias definition.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Holder {
    Member,
    Result,
    Alias,
}
/// The native value types a map key may be: each has a total canonical key.
const KEY_NATIVES: &[&str] = &[
    "Boolean",
    "Integer",
    "Float32",
    "Float64",
    "Text",
    "String",
    "UUID",
    "Timestamp",
    "Bytes",
    "Duration",
    "JsonObject",
];
const INVALID_MAP_KEY: &str = "agent-ix.semantic-ir.INVALID_MAP_KEY";
const UNRESOLVED_MAP_KEY: &str = "agent-ix.semantic-ir.UNRESOLVED_MAP_KEY";
const INVALID_OPTION_INNER: &str = "agent-ix.semantic-ir.INVALID_OPTION_INNER";
const UNRESOLVED_OPTION_INNER: &str = "agent-ix.semantic-ir.UNRESOLVED_OPTION_INNER";

mod operands;

#[derive(Clone, Copy)]
enum Subject<'a> {
    Defined(&'a Json),
    Native(&'static str),
    /// A well-formed `ix://filament/unit/<name>` reference: a quantity, which
    /// the document does not declare and the consumer resolves.
    Quantity,
    /// The native clock: a place that holds no value, which a constraint may bound.
    Clock,
    Missing,
    Cycle,
}

struct Symbols<'a> {
    types: HashMap<&'a str, &'a Json>,
    /// The position in `types` of the first definition of each identity.
    positions: HashMap<&'a str, usize>,
    fields: HashMap<&'a str, &'a Json>,
    /// The identities of every field and operation parameter.
    members: HashSet<&'a str>,
    exported: HashSet<&'a str>,
    resolution: HashMap<&'a str, (Subject<'a>, usize)>,
}

impl<'a> Symbols<'a> {
    fn new(bundle: &'a Json, ir: &'a Json) -> Self {
        let mut types = HashMap::new();
        let mut positions = HashMap::new();
        let mut fields = HashMap::new();
        let mut members = HashSet::new();
        for (position, definition) in array(ir, "types").iter().enumerate() {
            if let Some(identity) = text(definition, "identity") {
                types.entry(identity).or_insert(definition);
                positions.entry(identity).or_insert(position);
            }
            for field in array(definition, "fields") {
                if let Some(identity) = text(field, "identity") {
                    fields.entry(identity).or_insert(field);
                    members.insert(identity);
                }
            }
            for param in array(definition, "operations")
                .iter()
                .flat_map(|operation| array(operation, "params"))
            {
                members.extend(text(param, "identity"));
            }
        }
        let mut exported = HashSet::new();
        if let Some(graph) = bundle.get("packageGraph") {
            for entry in array(graph, "packages") {
                exported.extend(array(entry, "exports").iter().filter_map(Json::as_str));
            }
        }
        Self {
            types,
            positions,
            fields,
            members,
            exported,
            resolution: HashMap::new(),
        }
    }

    /// The decimal policy of the first node on the resolution walk from `start`
    /// that carries one: a field through its `typeRef`, an alias through its
    /// `target`.
    fn decimal_policy(&self, start: &str) -> Option<operands::Policy> {
        let mut seen = HashSet::new();
        let mut current = start;
        while seen.insert(current) {
            let next = if let Some(field) = self.fields.get(current).filter(|_| current == start) {
                if let Some(policy) = field.get("decimal").and_then(policy_of) {
                    return Some(policy);
                }
                text(field, "typeRef")?
            } else {
                let definition = self.types.get(current)?;
                if let Some(policy) = definition.get("decimal").and_then(policy_of) {
                    return Some(policy);
                }
                if text(definition, "kind") != Some("alias") {
                    return None;
                }
                text(definition, "target")?
            };
            current = next;
        }
        None
    }

    /// The `decimal` members the resolution walk from `start` passes, nearest
    /// first, as the pointer of each (`None` for a field the walk crosses), or
    /// `None` when the walk does not end at a decimal scalar. `owner` is the
    /// field or parameter that starts the walk and its pointer.
    fn decimal_walk(
        &self,
        start: &str,
        owner: Option<(&Json, &str)>,
    ) -> Option<Vec<Option<String>>> {
        let mut policies = Vec::new();
        if let Some((node, at)) = owner {
            if node.get("decimal").is_some() {
                policies.push(Some(child(at, "decimal")));
            }
        }
        let mut seen = HashSet::new();
        let mut current = start;
        while seen.insert(current) {
            if let Some(scalar) = native(current) {
                return (scalar == "decimal").then_some(policies);
            }
            if let Some(field) = self.fields.get(current).filter(|_| current == start) {
                if field.get("decimal").is_some() {
                    policies.push(None);
                }
                current = text(field, "typeRef")?;
                continue;
            }
            let definition = self.types.get(current)?;
            if definition.get("decimal").is_some() {
                policies.push(
                    self.positions
                        .get(current)
                        .map(|position| child(&index("/ir/types", *position), "decimal")),
                );
            }
            if text(definition, "kind") == Some("alias") {
                current = text(definition, "target")?;
                continue;
            }
            return (text(definition, "kind") == Some("scalar")
                && text(definition, "scalar") == Some("decimal"))
            .then_some(policies);
        }
        None
    }

    /// Whether a member type or an alias or reference target names something:
    /// a declared type or field, a native type, or the native clock.
    fn holds(&self, name: &str) -> bool {
        self.names(name) || name == CLOCK
    }

    /// Whether the alias chain from `start` returns to `start`.
    fn closes_cycle(&self, start: &str) -> bool {
        let mut seen = HashSet::new();
        let mut current = start;
        loop {
            let Some(definition) = self.types.get(current) else {
                return false;
            };
            if text(definition, "kind") != Some("alias") {
                return false;
            }
            let Some(next) = text(definition, "target") else {
                return false;
            };
            if next == start {
                return true;
            }
            if !seen.insert(next) {
                return false;
            }
            current = next;
        }
    }

    /// Whether an alias or reference target names a type: a declared type, a
    /// native type or the native clock. A field or parameter is no type.
    fn declares(&self, name: &str) -> bool {
        self.types.contains_key(name) || native(name).is_some() || name == CLOCK
    }

    fn names(&self, name: &str) -> bool {
        self.types.contains_key(name) || self.fields.contains_key(name) || native(name).is_some()
    }

    /// Whether a map `keys` reference names a type: a unit, a native type or a
    /// declared type.
    fn names_key_type(&self, keys: &str) -> bool {
        quantity(keys) || keys.starts_with("ix://filament/native/") || self.types.contains_key(keys)
    }

    /// Whether a map `keys` reference reaches a scalar key type: a native value
    /// type with a total canonical key, a unit, a declared scalar of `integer` or
    /// `string`, an enumeration, or a union none of whose cases carries a
    /// payload. A chain that ends at no declared type, and a closed alias chain,
    /// pass here: the first is reported by `names_key_type` when it is the
    /// `keys` itself and by the alias rule otherwise.
    fn scalar_key(&self, start: &str) -> bool {
        let mut seen = HashSet::new();
        let mut current = start;
        loop {
            if quantity(current) {
                return true;
            }
            if let Some(name) = current.strip_prefix("ix://filament/native/") {
                return KEY_NATIVES.contains(&name);
            }
            let Some(definition) = self.types.get(current) else {
                return true;
            };
            if !seen.insert(current) {
                return true;
            }
            return match text(definition, "kind") {
                Some("alias") => match text(definition, "target") {
                    Some(next) => {
                        current = next;
                        continue;
                    }
                    None => true,
                },
                Some("scalar") => matches!(text(definition, "scalar"), Some("integer" | "string")),
                Some("enum") => true,
                Some("union") => array(definition, "variants")
                    .iter()
                    .all(|case| case.get("payloadType").is_none()),
                _ => false,
            };
        }
    }

    fn resolve(&mut self, start: &'a str) -> (Subject<'a>, usize) {
        let mut path = Vec::new();
        let mut current = start;
        let mut seen = HashSet::new();
        let (subject, mut distance) = loop {
            // Only the walk start may be a field or parameter: an alias or a
            // reference target naming one is no declared type.
            if current != start
                && self.fields.contains_key(current)
                && !self.types.contains_key(current)
            {
                break (Subject::Missing, 0);
            }
            if let Some(answer) = self.resolution.get(current) {
                break *answer;
            }
            if !seen.insert(current) {
                break (Subject::Cycle, 0);
            }
            if let Some(scalar) = native(current) {
                break (Subject::Native(scalar), 0);
            }
            if quantity(current) {
                break (Subject::Quantity, 0);
            }
            if current == CLOCK {
                break (Subject::Clock, 0);
            }
            let edge = if let Some(field) = self.fields.get(current).filter(|_| current == start) {
                text(field, "typeRef")
            } else if let Some(definition) = self.types.get(current) {
                if matches!(text(definition, "kind"), Some("alias" | "reference")) {
                    text(definition, "target")
                } else {
                    break (Subject::Defined(definition), 0);
                }
            } else {
                break (Subject::Missing, 0);
            };
            let Some(next) = edge else {
                break (Subject::Missing, 0);
            };
            path.push(current);
            current = next;
        };
        for identity in path.into_iter().rev() {
            distance += 1;
            self.resolution.insert(identity, (subject, distance));
        }
        self.resolution.insert(start, (subject, distance));
        (subject, distance)
    }
}

fn policy_of(node: &Json) -> Option<operands::Policy> {
    Some((
        node.get("precision")?.as_i64()?,
        node.get("scale")?.as_i64()?,
    ))
}

/// Whether `identity` is a well-formed unit reference: segments joined by `/`, the
/// last a unit name and each earlier one a unit name or a package-identity segment.
fn quantity(identity: &str) -> bool {
    let Some(name) = identity.strip_prefix("ix://filament/unit/") else {
        return false;
    };
    let name_form = |part: &str| {
        let mut bytes = part.bytes();
        bytes
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    };
    let package_form = |part: &str| {
        let mut bytes = part.bytes();
        bytes
            .next()
            .is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
            && bytes.all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'.' | b'_' | b'-')
            })
    };
    let mut parts = name.rsplit('/');
    parts.next().is_some_and(name_form) && parts.all(|part| name_form(part) || package_form(part))
}

fn native(identity: &str) -> Option<&'static str> {
    Some(match identity.strip_prefix("ix://filament/native/")? {
        "UUID" => "uuid",
        "Boolean" => "boolean",
        "Integer" => "integer",
        "Decimal" => "decimal",
        "Float32" => "float32",
        "Float64" => "float64",
        "String" | "Text" | "Rational" => "string",
        "Timestamp" => "datetime",
        "Duration" => "duration",
        "Bytes" => "bytes",
        "JsonObject" => "any",
        _ => return None,
    })
}

struct Check<'a> {
    bundle: &'a Json,
    limits: &'a Limits,
    symbols: Symbols<'a>,
    seen: HashSet<&'a str>,
    findings: Vec<Located>,
}

#[implements("FR-068-AC-30")]
pub(super) fn checks(bundle: &Json, ir: &Json, limits: &Limits) -> Vec<Located> {
    let mut check = Check {
        bundle,
        limits,
        symbols: Symbols::new(bundle, ir),
        seen: HashSet::new(),
        findings: Vec::new(),
    };
    for (position, definition) in array(ir, "types").iter().enumerate() {
        check.definition(definition, &index("/ir/types", position));
    }
    for (position, occurrence) in array(ir, "occurrences").iter().enumerate() {
        let at = index("/ir/occurrences", position);
        check.claim(occurrence, &at);
        if text(occurrence, "definition")
            .is_some_and(|identity| !check.symbols.types.contains_key(identity))
        {
            check.emit(
                UNRESOLVED_OCCURRENCE,
                child(&at, "definition"),
                "an occurrence names a definition a type declares",
            );
        }
    }
    check.extensions(ir, "/ir");
    check.composite_cycles(ir);
    check.findings
}

impl<'a> Check<'a> {
    fn emit(&mut self, code: &'static str, pointer: String, message: &str) {
        self.findings
            .push(finding(self.bundle, code, pointer, message));
    }

    fn claim(&mut self, node: &'a Json, at: &str) {
        if text(node, "identity").is_some_and(|identity| !self.seen.insert(identity)) {
            self.emit(
                DUPLICATE_IDENTITY,
                child(at, "identity"),
                "a semantic identity is declared once in one document",
            );
        }
        self.extensions(node, at);
    }

    fn extensions(&mut self, node: &Json, at: &str) {
        let mut local = HashSet::new();
        for (position, extension) in array(node, "extensions").iter().enumerate() {
            if text(extension, "identity").is_some_and(|identity| !local.insert(identity)) {
                let site = child(&index(&child(at, "extensions"), position), "identity");
                self.findings.push(finding_from(
                    self.bundle,
                    DUPLICATE_IDENTITY,
                    site,
                    at,
                    "an extension identity is declared once by one node",
                ));
            }
        }
    }

    /// A resolution walk that ends at a decimal scalar passes exactly one node
    /// carrying `decimal`: none raises the missing policy at `site`, two raise
    /// the conflict at the `decimal` of the nearer, once however many walks
    /// share that node.
    #[implements(
        "FR-144-AC-31",
        "FR-144-AC-32",
        "FR-144-AC-33",
        "FR-144-AC-34",
        "FR-144-AC-35",
        "FR-144-AC-37",
        "FR-144-AC-38",
        "FR-144-AC-39"
    )]
    fn decimal_policy_site(&mut self, start: &str, owner: Option<(&Json, &str)>, site: &str) {
        let Some(policies) = self.symbols.decimal_walk(start, owner) else {
            return;
        };
        match policies.as_slice() {
            [] => self.emit(
                DECIMAL_POLICY_MISSING,
                site.to_string(),
                "a decimal subject carries a decimal policy",
            ),
            [first, _, ..] => {
                let pointer = first.clone().unwrap_or_else(|| site.to_string());
                let said = self
                    .findings
                    .iter()
                    .any(|found| found.code == DECIMAL_POLICY_CONFLICT && found.pointer == pointer);
                if !said {
                    self.emit(
                        DECIMAL_POLICY_CONFLICT,
                        pointer,
                        "a decimal resolution walk carries more than one policy",
                    );
                }
            }
            _ => {}
        }
    }

    /// A node that carries `decimal` applies it only to a decimal subject: when
    /// its own walk resolves to anything but a decimal scalar the policy raises
    /// `DECIMAL_POLICY_CONFLICT` at its own `decimal`. A walk that ends at
    /// nothing or in a cycle is not judged here. A field or parameter over the
    /// clock or a unit is the member's code, a result over a unit is the
    /// quantity member's, and an operation result or an alias over the clock, and
    /// an alias over a unit, is this rule's alone.
    #[implements("FR-144-AC-48", "FR-144-AC-49", "FR-144-AC-52", "FR-144-AC-53")]
    fn stray_decimal(&mut self, subject: Subject<'a>, node: &Json, at: &str, holder: Holder) {
        if node.get("decimal").is_none() {
            return;
        }
        let stray = match subject {
            Subject::Native(scalar) => scalar != "decimal",
            Subject::Defined(definition) => text(definition, "scalar") != Some("decimal"),
            Subject::Clock => holder != Holder::Member,
            Subject::Quantity => holder == Holder::Alias,
            Subject::Missing | Subject::Cycle => false,
        };
        if stray {
            self.emit(
                DECIMAL_POLICY_CONFLICT,
                child(at, "decimal"),
                "a decimal policy applies only to a decimal subject",
            );
        }
    }

    #[implements(
        "FR-146-AC-29",
        "FR-146-AC-30",
        "FR-146-AC-31",
        "FR-068-AC-55",
        "FR-148-AC-10",
        "FR-148-AC-11",
        "FR-148-AC-12",
        "FR-144-AC-50",
        "FR-144-AC-51"
    )]
    fn definition(&mut self, node: &'a Json, at: &str) {
        self.claim(node, at);
        if node.get("decimal").is_some() {
            if text(node, "kind") == Some("alias") {
                if let Some(owner) = text(node, "identity") {
                    let (subject, distance) = self.symbols.resolve(owner);
                    if distance <= self.limits.max_alias_depth {
                        self.stray_decimal(subject, node, at, Holder::Alias);
                    }
                }
            } else {
                self.stray_decimal(Subject::Defined(node), node, at, Holder::Member);
            }
        }
        if text(node, "kind") == Some("sequence") {
            if let Some(items) = text(node, "items") {
                self.decimal_policy_site(items, None, &child(at, "items"));
            }
        }
        match text(node, "kind") {
            Some("alias" | "reference") => self.alias(node, at),
            Some("sequence") => self.named(
                node,
                at,
                "items",
                UNRESOLVED_ELEMENT_TYPE,
                "a sequence item type resolves to a declared type",
                true,
            ),
            Some("map") => self.named(
                node,
                at,
                "values",
                UNRESOLVED_ELEMENT_TYPE,
                "a map value type resolves to a declared type",
                true,
            ),
            _ => {}
        }
        if text(node, "kind") == Some("map") {
            if let Some(keys) = text(node, "keys") {
                if !self.symbols.names_key_type(keys) {
                    self.emit(
                        UNRESOLVED_MAP_KEY,
                        child(at, "keys"),
                        "the map key resolves to no declared type",
                    );
                } else if !self.symbols.scalar_key(keys) {
                    self.emit(
                        INVALID_MAP_KEY,
                        child(at, "keys"),
                        "a map key is a scalar key type with a total canonical key",
                    );
                }
            }
        }
        if text(node, "kind") == Some("option") {
            if let Some(inner) = text(node, "inner") {
                if !self.symbols.declares(inner) && !quantity(inner) {
                    // FR-148 "Inner resolution": a native name outside the library
                    // is invalid, a malformed unit is an unresolved type reference,
                    // and a package identity naming no type is an unresolved inner.
                    if inner.starts_with("ix://filament/native/") {
                        self.emit(
                            INVALID_OPTION_INNER,
                            child(at, "inner"),
                            "an option inner names a native name outside the library",
                        );
                    } else if inner.starts_with("ix://filament/unit/") {
                        self.emit(
                            UNRESOLVED_TYPE_REF,
                            child(at, "inner"),
                            "a unit type reference must be well formed",
                        );
                    } else {
                        self.emit(
                            UNRESOLVED_OPTION_INNER,
                            child(at, "inner"),
                            "the option inner resolves to no declared type",
                        );
                    }
                } else {
                    match self.symbols.resolve(inner).0 {
                        Subject::Clock => self.emit(
                            INVALID_OPTION_INNER,
                            child(at, "inner"),
                            "an option inner is no clock",
                        ),
                        Subject::Defined(definition)
                            if text(definition, "kind") == Some("option") =>
                        {
                            self.emit(
                                INVALID_OPTION_INNER,
                                child(at, "inner"),
                                "an option inner is no option",
                            )
                        }
                        _ => {}
                    }
                }
            }
        }
        for (position, entry) in array(node, "positions").iter().enumerate() {
            if let Some(start) = text(entry, "typeRef") {
                let at = index(&child(at, "positions"), position);
                self.decimal_policy_site(start, None, &child(&at, "typeRef"));
            }
        }
        for (kind, member) in [("map", "values"), ("reference", "target")] {
            if text(node, "kind") == Some(kind) {
                if let Some(start) = text(node, member) {
                    self.decimal_policy_site(start, None, &child(at, member));
                }
            }
        }
        for (position, variant) in array(node, "variants").iter().enumerate() {
            let at = index(&child(at, "variants"), position);
            self.claim(variant, &at);
            if let Some(start) = text(variant, "payloadType") {
                self.decimal_policy_site(start, None, &child(&at, "payloadType"));
            }
            self.named(
                variant,
                &at,
                "payloadType",
                UNRESOLVED_VARIANT_PAYLOAD,
                "a variant payload type resolves to a declared type",
                true,
            );
        }
        self.constraints(node, at);
        let mut names = HashSet::new();
        for (position, field) in array(node, "fields").iter().enumerate() {
            let at = index(&child(at, "fields"), position);
            if text(field, "name").is_some_and(|name| !names.insert(name)) {
                self.emit(
                    DUPLICATE_FIELD_NAME,
                    child(&at, "name"),
                    "field names are unique within a record",
                );
            }
            self.field(field, &at);
        }
        for (position, relationship) in array(node, "relationships").iter().enumerate() {
            let at = index(&child(at, "relationships"), position);
            self.claim(relationship, &at);
            if relationship
                .get("targetEnd")
                .and_then(|end| text(end, "type"))
                .is_some_and(|target| {
                    !self.symbols.types.contains_key(target)
                        && !self.symbols.exported.contains(target)
                })
            {
                self.emit(
                    UNRESOLVED_RELATIONSHIP_TARGET,
                    child(&child(&at, "targetEnd"), "type"),
                    "a relationship target resolves to a document type or a lock export",
                );
            }
            if relationship
                .get("sourceEnd")
                .and_then(|end| text(end, "type"))
                .is_some_and(|source| Some(source) != text(node, "identity"))
            {
                self.emit(
                    INVALID_RELATIONSHIP_SOURCE,
                    child(&child(&at, "sourceEnd"), "type"),
                    "a relationship's source end names the type declaring it",
                );
            }
        }
        let declared: HashSet<_> = array(node, "clauses")
            .iter()
            .filter_map(|clause| text(clause, "clauseId"))
            .collect();
        for (position, operation) in array(node, "operations").iter().enumerate() {
            self.operation(
                operation,
                &index(&child(at, "operations"), position),
                &declared,
            );
        }
        let mut clauses = HashSet::new();
        for (position, clause) in array(node, "clauses").iter().enumerate() {
            let at = index(&child(at, "clauses"), position);
            self.claim(clause, &at);
            if text(clause, "clauseId").is_some_and(|identity| !clauses.insert(identity)) {
                self.emit(
                    DUPLICATE_CLAUSE_ID,
                    child(&at, "clauseId"),
                    "a clauseId is declared once per type",
                );
            }
            if clause
                .get("origin")
                .and_then(|origin| origin.get("source"))
                .is_some()
                && !clause.get("sourceSpan").is_some_and(is_source_locus)
            {
                self.emit(
                    MISSING_SOURCE_SPAN,
                    child(&at, "sourceSpan"),
                    "a source-originated clause carries a source span",
                );
            }
        }
    }

    #[implements("FR-050-AC-28", "FR-050-AC-29", "FR-050-AC-30")]
    fn alias(&mut self, node: &'a Json, at: &str) {
        let (Some(owner), Some(target)) = (text(node, "identity"), text(node, "target")) else {
            return;
        };
        let (subject, distance) = self.symbols.resolve(owner);
        let pointer = child(at, "target");
        // Only an alias that closes the cycle is at fault: one that leads into
        // it, or whose target names a field that names it, raises nothing here.
        let cycle = matches!(subject, Subject::Cycle);
        if cycle && text(node, "kind") == Some("alias") && self.symbols.closes_cycle(owner) {
            self.emit(
                ALIAS_CYCLE,
                pointer,
                "an alias chain closes on itself and resolves to nothing",
            );
        } else if !cycle && distance > self.limits.max_alias_depth {
            self.emit(
                DEPTH_LIMIT,
                pointer,
                "alias expansion is bounded at the declared finite depth",
            );
        } else if (text(node, "kind") == Some("reference") && matches!(subject, Subject::Quantity))
            || (!self.symbols.declares(target)
                && !(text(node, "kind") == Some("alias") && quantity(target))
                && !(text(node, "kind") == Some("reference")
                    && self.symbols.exported.contains(target)))
        {
            self.emit(
                UNRESOLVED_TYPE_REF,
                pointer,
                "the alias target resolves to no declared type",
            );
        }
    }

    /// Reports a member that names nothing; `clock` admits the native clock too.
    fn named(
        &mut self,
        node: &Json,
        at: &str,
        member: &str,
        code: &'static str,
        message: &str,
        clock: bool,
    ) {
        let holds = |target: &str| {
            if clock {
                self.symbols.holds(target)
            } else {
                self.symbols.names(target)
            }
        };
        if text(node, member).is_some_and(|target| !holds(target)) {
            self.emit(code, child(at, member), message);
        }
    }

    #[implements(
        "FR-142-AC-19",
        "FR-050-AC-20",
        "FR-050-AC-21",
        "FR-050-AC-23",
        "FR-050-AC-26",
        "FR-050-AC-30",
        "FR-050-AC-31",
        "FR-146-AC-27"
    )]
    fn constraints(&mut self, node: &'a Json, at: &str) {
        // A clock member holds no constraint of its own: its one finding is the
        // member's, and no constraint rule applies to its list.
        let clock_member = !array(node, "constraints").is_empty()
            && text(node, "typeRef")
                .is_some_and(|target| matches!(self.symbols.resolve(target).0, Subject::Clock));
        if clock_member {
            self.emit(
                INVALID_CLOCK_MEMBER,
                child(at, "constraints"),
                "a clock member carries no constraints",
            );
        }
        for (position, constraint) in array(node, "constraints").iter().enumerate() {
            let site = index(&child(at, "constraints"), position);
            self.claim(constraint, &site);
            if clock_member {
                continue;
            }
            // Filament interprets the value type's own constraints. The schema
            // has checked their envelopes and claim still checks uniqueness.
            if text(node, "scalar") == Some("rational") {
                continue;
            }
            let Some(identity) = text(constraint, "appliesTo") else {
                continue;
            };
            if self.symbols.members.contains(identity) && text(node, "identity") != Some(identity) {
                self.emit(
                    UNRESOLVED_TYPE_REF,
                    child(&site, "appliesTo"),
                    "a constraint naming a field or parameter sits in that member's own list",
                );
                continue;
            }
            // A member's own constraint is decided over the member's type, which
            // the symbol table reaches for a parameter as well as for a field.
            let subject_ref = if text(node, "identity") == Some(identity) {
                text(node, "typeRef").unwrap_or(identity)
            } else {
                identity
            };
            let (subject, hops) = self.symbols.resolve(subject_ref);
            let own = text(node, "identity") == Some(identity);
            if matches!(subject, Subject::Cycle)
                || (matches!(subject, Subject::Missing)
                    && (own
                        || self
                            .symbols
                            .types
                            .get(identity)
                            .is_some_and(|definition| text(definition, "kind") == Some("alias"))))
            {
                // The alias `target` that ends the chain at nothing, or the
                // alias that closes the cycle, carries the finding; the keyword
                // is judged over nothing, and a member typed by such a chain
                // reports nothing at its own constraint.
                continue;
            }
            if matches!(subject, Subject::Missing) && !own {
                self.emit(
                    UNRESOLVED_TYPE_REF,
                    child(&site, "appliesTo"),
                    "a constraint subject resolves to a declared type, field, parameter or native type",
                );
                continue;
            }
            if matches!(subject, Subject::Quantity | Subject::Clock) {
                let clock = matches!(subject, Subject::Clock);
                if let Some(defect) = operands::rational_bound(constraint, clock) {
                    let pointer = self.defect_site(&site, &defect);
                    self.emit(defect.code, pointer, defect.message);
                }
                continue;
            }
            if own && node.get("typeRef").is_some() {
                self.decimal_policy_site(subject_ref, Some((node, at)), &site);
            } else {
                self.decimal_policy_site(subject_ref, None, &site);
            }
            let (kind, scalar) = if hops > self.limits.max_alias_depth {
                (None, None)
            } else {
                match subject {
                    Subject::Native(scalar) => (Some("scalar"), Some(scalar)),
                    Subject::Defined(definition) => {
                        (text(definition, "kind"), text(definition, "scalar"))
                    }
                    _ => (None, None),
                }
            };
            let policy = if own {
                node.get("decimal")
                    .and_then(policy_of)
                    .or_else(|| text(node, "typeRef").and_then(|r| self.symbols.decimal_policy(r)))
            } else {
                self.symbols.decimal_policy(identity)
            };
            let mut defects: Vec<_> = operands::check(constraint, kind, scalar, policy)
                .into_iter()
                .collect();
            if defects.is_empty() && text(constraint, "keyword") == Some("enumValues") {
                defects = operands::enum_items(constraint, scalar, policy);
            }
            for defect in defects {
                let pointer = self.defect_site(&site, &defect);
                self.emit(defect.code, pointer, defect.message);
            }
        }
    }

    fn defect_site(&self, constraint_at: &str, defect: &operands::Defect) -> String {
        match defect.site {
            operands::Site::Constraint => constraint_at.to_string(),
            operands::Site::Keyword => child(constraint_at, "keyword"),
            operands::Site::Operand(member) => child(&child(constraint_at, "operands"), member),
            operands::Site::Item(position) => index(
                &child(&child(constraint_at, "operands"), "values"),
                position,
            ),
        }
    }

    #[implements("FR-146-AC-32", "FR-146-AC-33")]
    fn field(&mut self, node: &'a Json, at: &str) {
        self.claim(node, at);
        if node.get("multiplicity").is_some_and(inverted) {
            self.emit(
                INVALID_MULTIPLICITY,
                child(&child(at, "multiplicity"), "upper"),
                "a multiplicity upper bound is not below its lower bound",
            );
        }
        let clock = text(node, "typeRef")
            .is_some_and(|target| matches!(self.symbols.resolve(target).0, Subject::Clock));
        if clock {
            self.clock_shape(node, at);
        }
        if node.get("unit").is_some() && !clock {
            if let Some(target) = text(node, "typeRef") {
                let (subject, distance) = self.symbols.resolve(target);
                let scalar = match subject {
                    Subject::Native(scalar) => Some(scalar),
                    Subject::Defined(definition) => text(definition, "scalar"),
                    _ => None,
                };
                // A type reference that ends at nothing or closes a cycle is
                // reported where it is at fault, not by its unit.
                let reported = matches!(subject, Subject::Missing | Subject::Cycle);
                if !reported && (scalar.is_none() || distance > self.limits.max_alias_depth) {
                    self.emit(
                        UNIT_ON_NON_SCALAR,
                        child(at, "unit"),
                        "a unit appears only on a field resolving to a scalar",
                    );
                }
            }
        }
        self.named(
            node,
            at,
            "typeRef",
            UNRESOLVED_TYPE_REF,
            "a field type reference resolves to a declared type",
            true,
        );
        if let Some(target) = text(node, "typeRef") {
            self.decimal_policy_site(target, Some((node, at)), at);
            self.default_value(node, target, at);
            let (subject, distance) = self.symbols.resolve(target);
            if distance <= self.limits.max_alias_depth {
                self.stray_decimal(subject, node, at, Holder::Member);
            }
        }
        self.constraints(node, at);
    }

    /// A numeric `defaultValue` is spelled for the scalar the member resolves to
    /// and, for a decimal, lies inside the policy the walk carries.
    #[implements("FR-144-AC-42", "FR-144-AC-43")]
    fn default_value(&mut self, node: &'a Json, target: &'a str, at: &str) {
        let Some(default) = node.get("defaultValue") else {
            return;
        };
        let (subject, distance) = self.symbols.resolve(target);
        if distance > self.limits.max_alias_depth {
            return;
        }
        let scalar = match subject {
            Subject::Native(scalar) => Some(scalar),
            Subject::Defined(definition) => text(definition, "scalar"),
            _ => None,
        };
        let policy = node
            .get("decimal")
            .and_then(policy_of)
            .or_else(|| self.symbols.decimal_policy(target));
        // The shape of a default is the member's whatever its subject: a member
        // whose upper bound is absent or above 1 holds an array of values none of
        // which is null, and a single-valued member holds no array. A null default
        // is not judged here.
        let resolved = matches!(subject, Subject::Native(_) | Subject::Defined(_));
        let collection = node
            .get("multiplicity")
            .and_then(|multiplicity| multiplicity.get("upper"))
            .is_none_or(|upper| upper.as_i64().is_none_or(|value| value > 1));
        // A member typed by a sequence or tuple holds an array as its one value.
        let shape_broken = resolved
            && match default {
                Json::Null => false,
                Json::Array(items) => {
                    (!collection && scalar.is_some())
                        || (collection && items.iter().any(|item| matches!(item, Json::Null)))
                }
                _ => collection,
            };
        let code = match operands::default_value(default, scalar, policy) {
            Some(code) => Some(code),
            None if shape_broken => Some(INVALID_DEFAULT_VALUE),
            None => None,
        };
        if let Some(code) = code {
            self.emit(
                code,
                child(at, "defaultValue"),
                "a default value is spelled for the scalar its member resolves to",
            );
        }
    }

    /// A clock member is not nullable and carries no default, unit, decimal policy
    /// or text profile; each breaking member is refused at its own site.
    #[implements("FR-146-AC-32", "FR-146-AC-33")]
    fn clock_shape(&mut self, node: &Json, at: &str) {
        let mut broken = Vec::new();
        if node.get("nullable").and_then(Json::as_bool) == Some(true) {
            broken.push("nullable");
        }
        if text(node, "defaultKind").is_some_and(|kind| kind != "none") {
            broken.push("defaultKind");
        }
        for member in ["defaultValue", "unit", "decimal", "textProfile"] {
            if node.get(member).is_some() {
                broken.push(member);
            }
        }
        for member in broken {
            self.emit(
                INVALID_CLOCK_MEMBER,
                child(at, member),
                "a clock member does not carry this member",
            );
        }
    }

    #[implements("FR-157-AC-3", "FR-157-AC-26", "FR-146-AC-32")]
    fn operation(&mut self, node: &'a Json, at: &str, clauses: &HashSet<&str>) {
        self.claim(node, at);
        let mut names = HashSet::new();
        for (position, param) in array(node, "params").iter().enumerate() {
            let at = index(&child(at, "params"), position);
            if text(param, "name").is_some_and(|name| !names.insert(name)) {
                self.emit(
                    DUPLICATE_PARAM,
                    child(&at, "name"),
                    "operation parameter names are unique within an operation",
                );
            }
            self.field(param, &at);
        }
        for list in ["pre", "post"] {
            for (position, declaration) in array(node, list).iter().enumerate() {
                if declaration
                    .as_str()
                    .is_some_and(|clause| !clauses.contains(clause))
                {
                    self.emit(
                        DANGLING_CLAUSE_REF,
                        index(&child(at, list), position),
                        "a precondition names a clauseId the type declares",
                    );
                }
            }
        }
        if let Some(returns) = node.get("returns") {
            let at = child(at, "returns");
            if let Some(start) = text(returns, "typeRef") {
                self.decimal_policy_site(start, Some((returns, &at)), &at);
                let (subject, distance) = self.symbols.resolve(start);
                if distance <= self.limits.max_alias_depth {
                    self.stray_decimal(subject, returns, &at, Holder::Result);
                }
            }
            self.named(
                returns,
                &at,
                "typeRef",
                UNRESOLVED_TYPE_REF,
                "an operation return type resolves to a declared type",
                true,
            );
            if returns.get("nullable").and_then(Json::as_bool) == Some(true)
                && text(returns, "typeRef")
                    .is_some_and(|target| matches!(self.symbols.resolve(target).0, Subject::Clock))
            {
                self.emit(
                    INVALID_CLOCK_MEMBER,
                    child(&at, "nullable"),
                    "a clock result is not nullable",
                );
            }
        }
        if let Some(fails) = node.get("fails") {
            let at = child(at, "fails");
            self.named(
                fails,
                &at,
                "typeRef",
                UNRESOLVED_TYPE_REF,
                "an operation failure type resolves to a declared type",
                false,
            );
        }
    }

    fn composite_cycles(&mut self, ir: &'a Json) {
        let mut edges = HashMap::<&str, Vec<(&str, String)>>::new();
        let mut starts = Vec::new();
        for (position, node) in array(ir, "types").iter().enumerate() {
            let Some(identity) = text(node, "identity") else {
                continue;
            };
            starts.push(identity);
            let at = child(&index("/ir/types", position), "relationships");
            edges.entry(identity).or_insert_with(|| {
                array(node, "relationships")
                    .iter()
                    .enumerate()
                    .filter_map(|(position, relationship)| {
                        if relationship.get("composite").and_then(Json::as_bool) != Some(true) {
                            return None;
                        }
                        let target = text(relationship.get("targetEnd")?, "type")?;
                        Some((
                            target,
                            child(&child(&index(&at, position), "targetEnd"), "type"),
                        ))
                    })
                    .collect()
            });
        }
        let mut state = HashMap::new();
        let mut reported = HashSet::new();
        for start in starts {
            if state.contains_key(start) {
                continue;
            }
            state.insert(start, true);
            let mut stack = vec![(start, 0_usize)];
            while let Some((source, position)) = stack.last_mut() {
                let Some((next, at)) = edges[*source].get(*position) else {
                    state.insert(*source, false);
                    stack.pop();
                    continue;
                };
                *position += 1;
                match state.get(next) {
                    Some(true) if reported.insert((*source, *next)) => self.emit(
                        COMPOSITE_CYCLE,
                        at.clone(),
                        "the graph of composite relationships is acyclic",
                    ),
                    None if edges.contains_key(next) => {
                        state.insert(*next, true);
                        stack.push((*next, 0));
                    }
                    _ => {}
                }
            }
        }
    }
}

fn text<'a>(node: &'a Json, key: &str) -> Option<&'a str> {
    node.get(key).and_then(Json::as_str)
}

fn inverted(node: &Json) -> bool {
    node.get("lower")
        .and_then(Json::as_i64)
        .zip(node.get("upper").and_then(Json::as_i64))
        .is_some_and(|(lower, upper)| lower > upper)
}
