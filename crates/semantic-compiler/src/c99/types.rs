//! The C types of a document, and the constant tables the runtime reads them by.

use super::bounds::{pattern_bytes, Bounds, Capacity};
use super::checks::bounded;
use super::json::{comment, get, identifier, list, member, text};
use crate::rust_serde::constraints::{lower, Bound, Check};
use crate::rust_serde::model::Types;
use crate::rust_serde::names::NameCase;
use crate::rust_serde::patterns::Pattern;
use crate::rust_serde::project::native_scalar;
use crate::rust_serde::rows::integer_storage;
use agent_ix_semantic_ir::json::{to_canonical_string, Json};
use agent_ix_semantic_ir::schema::MAX_SAFE_INTEGER;
use agent_ix_semantic_ir::vocabulary::{Identity, Shape};
use ix_trace_rs::implements;
use std::collections::{BTreeMap, BTreeSet};

/// A C type with its table and its layout.
#[derive(Clone)]
pub(super) struct Use {
    pub(super) ctype: String,
    pub(super) table: String,
    pub(super) size: u64,
    align: u64,
    /// The levels of JSON the value nests, without those of a pool or raw JSON.
    pub(super) nest: u64,
    /// The members that lead to the size, the outermost first.
    path: Vec<String>,
}

/// One type with functions of its own.
pub(super) struct Exported {
    pub(super) identity: String,
    pub(super) name: String,
    pub(super) table: String,
}

pub(super) struct Package<'a> {
    pub(super) types: Types<'a>,
    pub(super) prefix: String,
    pub(super) bounds: Bounds,
    claimed: BTreeSet<String>,
    done: BTreeMap<String, Use>,
    open: Vec<String>,
    pub(super) names: BTreeMap<String, String>,
    /// The deepest nesting of an exported type.
    pub(super) nest: u64,
    /// The recursive types, each with its pool.
    pub(super) pools: BTreeMap<String, Capacity>,
    /// The first member of unrestricted JSON.
    pub(super) raw: Option<String>,
    pub(super) programs: BTreeMap<String, String>,
    pub(super) ranges: BTreeMap<String, String>,
    pub(super) program_max: usize,
    pub(super) fields_max: usize,
    pub(super) declarations: Vec<String>,
    pub(super) data: Vec<String>,
    pub(super) tables: Vec<(String, String)>,
    pub(super) exported: Vec<Exported>,
}

/// One member of a generated record.
pub(super) struct Member {
    pub(super) wire: String,
    pub(super) name: String,
    pub(super) value: Use,
    pub(super) optional: bool,
    pub(super) nullable: bool,
    pub(super) default: Option<String>,
    pub(super) identity: bool,
    pub(super) note: String,
    pub(super) source: String,
}

fn aligned(size: u64, align: u64) -> u64 {
    size.div_ceil(align).saturating_mul(align)
}

/// The members of a struct laid out in order: size, alignment, largest member.
fn layout<'b>(
    parts: impl IntoIterator<Item = (u64, u64, Option<&'b Use>)>,
) -> (u64, u64, Vec<String>) {
    let (mut size, mut align, mut largest, mut path) = (0u64, 1, 0, Vec::new());
    for (bytes, step, value) in parts {
        size = aligned(size, step).saturating_add(bytes);
        align = align.max(step);
        if let Some(value) = value.filter(|_| bytes > largest) {
            largest = bytes;
            path.clone_from(&value.path);
        }
    }
    (aligned(size.max(1), align), align, path)
}

/// A declared default as the JSON the reader takes for the member.
fn wire_default(value: &Json, scalar: Option<&str>, wide: bool) -> String {
    if let Some(items) = value.as_array() {
        let items: Vec<_> = items
            .iter()
            .map(|item| wire_default(item, scalar, wide))
            .collect();
        return format!("[{}]", items.join(","));
    }
    let canonical = to_canonical_string(value);
    match (scalar, value.as_str()) {
        (Some("integer"), Some(digits)) if !wide => digits.to_owned(),
        (Some("integer"), None) if wide && !matches!(value, Json::Null) => {
            format!("\"{canonical}\"")
        }
        (Some("decimal"), None) if !matches!(value, Json::Null) => format!("\"{canonical}\""),
        _ => canonical,
    }
}

impl<'a> Package<'a> {
    pub(super) fn new(ir: &'a Json, prefix: String, bounds: Bounds) -> Self {
        Self {
            types: Types::new(ir),
            prefix,
            bounds,
            claimed: BTreeSet::new(),
            done: BTreeMap::new(),
            open: Vec::new(),
            names: BTreeMap::new(),
            nest: 1,
            pools: BTreeMap::new(),
            raw: None,
            programs: BTreeMap::new(),
            ranges: BTreeMap::new(),
            program_max: 1,
            fields_max: 1,
            declarations: Vec::new(),
            data: Vec::new(),
            tables: Vec::new(),
            exported: Vec::new(),
        }
    }

    /// Takes a name of the package's one C namespace, numbered where it is taken.
    pub(super) fn claim(&mut self, name: &str) -> String {
        let mut free = name.to_owned();
        let mut next = 2;
        while !self.claimed.insert(free.clone()) {
            free = format!("{name}_{next}");
            next += 1;
        }
        free
    }

    /// Takes the names of the functions and the node table of a type, which are
    /// written after its member types are named.
    pub(super) fn claim_functions(&mut self, name: &str) {
        for suffix in ["decode", "validate", "encode", "decide", "node"] {
            self.claimed.insert(format!("{name}_{suffix}"));
        }
    }

    pub(super) fn type_name(&mut self, identity: &str) -> String {
        if let Some(name) = self.names.get(identity) {
            return name.clone();
        }
        let node = self.types.get(identity);
        let display = node
            .map(|node| text(node, "displayName"))
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| identity.rsplit('/').next().unwrap_or(identity))
            .to_owned();
        let pascal = identifier(&display, identity, NameCase::Pascal);
        let name = self.claim(&format!("{}_{pascal}", self.prefix));
        self.claim_functions(&name);
        self.names.insert(identity.to_owned(), name.clone());
        name
    }

    /// Whether a value of the type exists in JSON.
    pub(super) fn has_values(&self, node: &'a Json) -> bool {
        get(node, "abstract").as_bool() != Some(true)
            && !matches!(
                self.types.shape(node),
                Some(Shape::Interface | Shape::Namespace)
            )
    }

    fn table(&mut self, name: &str, body: String) -> String {
        let table = self.claim(&format!("{name}_table"));
        self.tables.push((table.clone(), body));
        format!("&{table}")
    }

    /// The type of a declared identity, or an index into its pool where it is open.
    #[implements("FR-197-AC-2")]
    pub(super) fn named(&mut self, identity: &str) -> Use {
        if let Some(value) = self.done.get(identity) {
            return value.clone();
        }
        if self.open.iter().any(|open| open == identity) {
            return self.node(identity);
        }
        let Some(node) = self.types.get(identity) else {
            unreachable!("the Rust projection refuses an unresolved type");
        };
        self.open.push(identity.to_owned());
        let name = self.type_name(identity);
        let value = self.declared(identity, node, &name);
        self.open.pop();
        if self
            .bounds
            .struct_limit()
            .is_some_and(|limit| value.size > limit)
        {
            let path = value.path.join(" > ");
            let limit = self.bounds.struct_limit().unwrap_or_default();
            self.bounds.report(
                "agent-ix.c99.STRUCT_TOO_LARGE",
                identity,
                format!("{identity} takes {} bytes, above maxStructBytes {limit}; its size comes from {path}", value.size),
            );
        }
        self.done.insert(identity.to_owned(), value.clone());
        self.export(identity, &name, &value);
        value
    }

    fn node(&mut self, identity: &str) -> Use {
        let name = self.type_name(identity);
        if !self.pools.contains_key(identity) {
            let capacity = self.bounds.capacity(identity, "nodes", None);
            self.pools.insert(identity.to_owned(), capacity);
        }
        Use {
            ctype: "uint32_t".to_owned(),
            table: format!("&{name}_node"),
            size: 4,
            align: 4,
            nest: 0,
            path: vec![identity.to_owned()],
        }
    }

    fn declared(&mut self, identity: &str, node: &'a Json, name: &str) -> Use {
        let shape = self.types.shape(node);
        let kind = self.types.kind(node);
        let alias = shape == Some(Shape::Alias) || (shape.is_none() && kind == "alias");
        let display = comment(text(node, "displayName"));
        let title = format!("/* {display}\n   {} */", comment(identity));
        if shape.is_none() && kind == "reference" {
            self.declarations.push(title);
            return self.scalar(name, identity, "reference", &[], None);
        }
        if alias || (shape.is_none() && matches!(kind, "scalar" | "sequence" | "map")) {
            self.declarations.push(title);
            return self.transparent(name, identity, identity, &[], get(node, "decimal"));
        }
        if matches!(kind, "enum" | "union") && shape.is_none() || shape == Some(Shape::Enumeration)
        {
            return self.variants(identity, node, name, &title);
        }
        self.record(identity, node, name, &title)
    }

    /// A type reached through aliases, with the constraints of the chain and `own`.
    fn transparent(
        &mut self,
        name: &str,
        owner: &str,
        reference: &str,
        own: &'a [Json],
        decimal: &'a Json,
    ) -> Use {
        let types = &self.types;
        let subject = types
            .get(reference)
            .and_then(|node| types.subject(text(node, "identity")));
        let (terminal, target, mut constraints) = match subject {
            Some(subject) => (subject.terminal, subject.reference, subject.constraints),
            None => (&NULL, reference, Vec::new()),
        };
        constraints.extend(own);
        let scalar = get(terminal, "scalar")
            .as_str()
            .or_else(|| native_scalar(target));
        if let Some(scalar) = scalar {
            let own_policy = get(terminal, "decimal");
            let policy = if reference == owner && decimal.as_object().is_some()
                || own_policy.as_object().is_none()
            {
                decimal
            } else {
                own_policy
            };
            let policy = get(policy, "precision")
                .as_i64()
                .zip(get(policy, "scale").as_i64());
            let behind = !self.bounds.overrides(owner) && self.bounds.overrides(reference);
            let sized = if behind { reference } else { owner };
            return self.scalar(name, sized, scalar, &constraints, policy);
        }
        let kind = types.kind(terminal);
        let shaped = types.shape(terminal).is_some();
        let target = text(terminal, "identity");
        if shaped || !matches!(kind, "sequence" | "map") {
            let value = self.named(target);
            self.declarations
                .push(format!("typedef {} {name};", value.ctype));
            return Use {
                ctype: name.to_owned(),
                ..value
            };
        }
        let mut checks = Vec::new();
        for constraint in &constraints {
            if let Ok(check) = lower(constraint, kind, None) {
                checks.extend(self.check(owner, &check, &mut "AGX_TEXT_PLAIN"));
            }
        }
        // The type's own override stands behind that of a member of the type.
        let sized = if self.bounds.overrides(owner) {
            owner
        } else {
            target
        };
        if kind == "map" {
            let value = self.reference(
                &format!("{name}_value"),
                sized,
                text(terminal, "values"),
                &[],
                &NULL,
            );
            let capacity = self.bounds.capacity(sized, "mapEntries", None);
            let key = self.scalar(&format!("{name}_key"), sized, "string", &[], None);
            return self.map(name, sized, &key, &value, capacity, &checks);
        }
        let item = self.reference(
            &format!("{name}_item"),
            sized,
            text(terminal, "items"),
            &[],
            &NULL,
        );
        let capacity = self.bounds.capacity(sized, "items", None);
        self.sequence(name, sized, &item, capacity, 0, &checks)
    }

    /// The C type of a reference: that of the named type, or one of its own where
    /// the member states more than its type does.
    fn reference(
        &mut self,
        name: &str,
        owner: &str,
        reference: &str,
        own: &'a [Json],
        decimal: &'a Json,
    ) -> Use {
        let declared = self.types.get(reference).is_some();
        let policy = declared && decimal.as_object().is_some();
        if declared && own.is_empty() && !policy && !self.bounds.overrides(owner) {
            return self.named(reference);
        }
        if declared {
            let subject = self.types.subject(
                self.types
                    .get(reference)
                    .map_or("", |node| text(node, "identity")),
            );
            let plain = subject.is_some_and(|subject| {
                let terminal = subject.terminal;
                get(terminal, "scalar")
                    .as_str()
                    .or_else(|| native_scalar(subject.reference))
                    .is_none()
                    && !(self.types.shape(terminal).is_none()
                        && matches!(self.types.kind(terminal), "sequence" | "map"))
            });
            if plain || self.open.iter().any(|open| open == reference) {
                return self.named(reference);
            }
        }
        self.transparent(name, owner, reference, own, decimal)
    }

    fn text(
        &mut self,
        name: &str,
        identity: &str,
        capacity: Capacity,
        kind: &str,
        rest: &str,
    ) -> Use {
        let count = capacity.count;
        self.declarations.push(format!(
            "/* {}: {count} bytes, {}. */\ntypedef struct {{ uint32_t len; char data[{}]; }} {name};",
            comment(identity),
            capacity.source,
            count + 1
        ));
        let table = self.table(name, format!(
            "{{.kind = AGX_KIND_{kind}, .size = sizeof({name}), .capacity = {count}u, .exact = {}{rest}}}",
            capacity.exact
        ));
        Use {
            ctype: name.to_owned(),
            table,
            size: aligned(count + 5, 4),
            align: 4,
            nest: 0,
            path: vec![identity.to_owned()],
        }
    }

    pub(super) fn raw_json(&mut self, name: &str, identity: &str) -> Use {
        self.raw.get_or_insert_with(|| identity.to_owned());
        let capacity = self.bounds.capacity(identity, "rawJsonBytes", None);
        self.text(name, identity, capacity, "RAW", "")
    }

    /// A scalar with the checks of its type and its member in one table.
    #[implements("FR-198-AC-4")]
    pub(super) fn scalar(
        &mut self,
        name: &str,
        identity: &str,
        scalar: &str,
        constraints: &[&'a Json],
        policy: Option<(i64, i64)>,
    ) -> Use {
        let lowered: Vec<Check<'a>> = constraints
            .iter()
            .filter_map(|constraint| lower(constraint, "scalar", Some(scalar)).ok())
            .collect();
        let mut form = match scalar {
            "date" => "AGX_TEXT_DATE",
            "datetime" => "AGX_TEXT_DATE_TIME",
            "decimal" => "AGX_TEXT_DECIMAL",
            "integer" => "AGX_TEXT_INTEGER",
            _ => "AGX_TEXT_PLAIN",
        };
        let mut checks = match scalar {
            "uuid" => vec![self.matcher(crate::enforcement::UUID)],
            "duration" => vec![self.matcher(crate::enforcement::DURATION)],
            "reference" => vec![self.matcher(&crate::rust_serde::support::semantic_identity())],
            _ => Vec::new(),
        };
        let mut limits: [Option<&str>; 2] = [None, None];
        for check in &lowered {
            if let Check::Integer(bound, limit) = check {
                let side = usize::from(matches!(bound, Bound::Max | Bound::ExclusiveMax));
                let longer = limits[side].is_none_or(|known| known.len() < limit.len());
                if longer {
                    limits[side] = Some(limit);
                }
            }
        }
        let safe = [
            (-MAX_SAFE_INTEGER).to_string(),
            MAX_SAFE_INTEGER.to_string(),
        ];
        if scalar == "integer" {
            for (side, kind) in [(0, Bound::Min), (1, Bound::Max)] {
                if limits[side].is_none() {
                    checks.push(bounded(kind, &safe[side]));
                }
            }
        }
        for check in &lowered {
            checks.extend(self.check(identity, check, &mut form));
        }
        let storage = integer_storage(constraints.iter().copied());
        let fixed = match scalar {
            "boolean" => Some(("bool", "BOOL", 1)),
            "integer" if storage.primitive == "i64" => Some(("int64_t", "INT64", 8)),
            "float32" => Some(("float", "FLOAT32", 4)),
            "number" | "float64" => Some(("double", "FLOAT64", 8)),
            _ => None,
        };
        let checked = self.check_table(&checks);
        if let Some((ctype, kind, size)) = fixed {
            self.declarations.push(format!("typedef {ctype} {name};"));
            let wire = if kind == "INT64" && storage.wide {
                ", .wire_text = true"
            } else {
                ""
            };
            let table = self.table(
                name,
                format!("{{.kind = AGX_KIND_{kind}, .size = sizeof({name}){wire}{checked}}}"),
            );
            return Use {
                ctype: name.to_owned(),
                table,
                size,
                align: size,
                nest: 0,
                path: vec![identity.to_owned()],
            };
        }
        if scalar == "any" {
            return self.raw_json(name, identity);
        }
        if scalar == "bytes" {
            let model = lowered
                .iter()
                .filter_map(|check| match check {
                    Check::Length(false, length) => Some((*length).max(1)),
                    _ => None,
                })
                .min();
            let capacity = self.bounds.capacity(identity, "bytes", model);
            let count = capacity.count;
            self.declarations.push(format!(
                "/* {}: {count} bytes, {}. */\ntypedef struct {{ uint32_t len; uint8_t data[{count}]; }} {name};",
                comment(identity), capacity.source
            ));
            let table = self.table(name, format!(
                "{{.kind = AGX_KIND_BYTES, .size = sizeof({name}), .capacity = {count}u, .exact = {}{checked}}}",
                capacity.exact
            ));
            return Use {
                ctype: name.to_owned(),
                table,
                size: aligned(count + 4, 4),
                align: 4,
                nest: 0,
                path: vec![identity.to_owned()],
            };
        }
        let mut rest = checked;
        let mut model: Vec<u64> = Vec::new();
        match form {
            "AGX_TEXT_DATE" => model.push(10),
            "AGX_TEXT_INTEGER" => {
                let longest = (0..2)
                    .map(|side| limits[side].map_or(safe[side].len(), str::len))
                    .max();
                model.push(longest.unwrap_or(40) as u64);
            }
            _ => {}
        }
        if let Some((precision, scale)) = policy.filter(|_| scalar == "decimal") {
            // The sign, the point and a zero before it.
            model.push(precision.unsigned_abs().saturating_add(3));
            rest.push_str(&format!(", .precision = {precision}u, .scale = {scale}u"));
        }
        if scalar == "uuid" {
            model.push(36);
        }
        for check in &lowered {
            match check {
                Check::Length(false, length) => model.push(length.saturating_mul(4).max(1)),
                Check::EnumValues(values) if scalar != "decimal" => {
                    model.extend(
                        values
                            .iter()
                            .filter_map(Json::as_str)
                            .map(|text| text.len().max(1) as u64)
                            .max(),
                    );
                }
                Check::NotEnumValues(values) if scalar != "decimal" => {
                    model.extend(
                        values
                            .iter()
                            .filter_map(Json::as_str)
                            .map(|text| text.len().max(1) as u64)
                            .max(),
                    );
                }
                Check::Pattern(_, Pattern::Program(program)) => {
                    model.extend(pattern_bytes(program))
                }
                Check::Pattern(_, Pattern::Proved(name)) if name == "Uuid" => model.push(36),
                _ => {}
            }
        }
        let capacity = self
            .bounds
            .capacity(identity, "stringBytes", model.into_iter().min());
        self.text(
            name,
            identity,
            capacity,
            "TEXT",
            &format!(", .form = {form}{rest}"),
        )
    }

    fn check_table(&mut self, checks: &[String]) -> String {
        if checks.is_empty() {
            return String::new();
        }
        let name = self.claim(&format!("{}_checks", self.prefix));
        self.data.push(format!(
            "static const agx_check {name}[] = {{\n  {}\n}};",
            checks.join(",\n  ")
        ));
        format!(", .checks = {name}, .check_count = {}", checks.len())
    }

    fn sequence(
        &mut self,
        name: &str,
        identity: &str,
        item: &Use,
        capacity: Capacity,
        lower: i64,
        checks: &[String],
    ) -> Use {
        let count = capacity.count;
        self.declarations.push(format!(
            "/* {}: {count} items, {}. */\ntypedef struct {{ uint32_t len; {} items[{count}]; }} {name};",
            comment(identity), capacity.source, item.ctype
        ));
        let checked = self.check_table(checks);
        let table = self.table(name, format!(
            "{{.kind = AGX_KIND_SEQUENCE, .size = sizeof({name}), .capacity = {count}u, .exact = {}, .lower = {lower}u, .item = {}, .items = offsetof({name}, items), .stride = sizeof({}){checked}}}",
            capacity.exact, item.table, item.ctype
        ));
        self.container(
            name,
            identity,
            table,
            item,
            item.size.saturating_mul(count),
            item.align,
        )
    }

    fn map(
        &mut self,
        name: &str,
        identity: &str,
        key: &Use,
        value: &Use,
        capacity: Capacity,
        checks: &[String],
    ) -> Use {
        let count = capacity.count;
        let entry = self.claim(&format!("{name}_entry"));
        self.declarations.push(format!(
            "typedef struct {{ {} key; {} value; }} {entry};\n/* {}: {count} entries, {}. */\ntypedef struct {{ uint32_t len; {entry} items[{count}]; }} {name};",
            key.ctype, value.ctype, comment(identity), capacity.source
        ));
        let checked = self.check_table(checks);
        let table = self.table(name, format!(
            "{{.kind = AGX_KIND_MAP, .size = sizeof({name}), .capacity = {count}u, .exact = {}, .key = {}, .item = {}, .items = offsetof({name}, items), .stride = sizeof({entry}), .value = offsetof({entry}, value){checked}}}",
            capacity.exact, key.table, value.table
        ));
        let (size, align, _) =
            layout([(key.size, key.align, None), (value.size, value.align, None)]);
        self.container(
            name,
            identity,
            table,
            value,
            size.saturating_mul(count),
            align,
        )
    }

    fn container(
        &self,
        name: &str,
        identity: &str,
        table: String,
        item: &Use,
        bytes: u64,
        step: u64,
    ) -> Use {
        let (size, align, _) = layout([(4, 4, None), (bytes, step, None)]);
        let mut path = vec![identity.to_owned()];
        path.extend(item.path.iter().filter(|part| *part != identity).cloned());
        Use {
            ctype: name.to_owned(),
            table,
            size,
            align,
            nest: item.nest + 1,
            path,
        }
    }

    fn variants(&mut self, identity: &str, node: &'a Json, name: &str, title: &str) -> Use {
        let union = self.types.shape(node).is_none() && self.types.kind(node) == "union";
        let open = text(node, "unknownPolicy") != "reject";
        let mut constants = Vec::new();
        let mut names = Vec::new();
        let mut rows = Vec::new();
        let mut parts = Vec::new();
        let mut members = BTreeSet::new();
        for (index, variant) in list(node, "variants").iter().enumerate() {
            let wire = text(variant, "name");
            let owner = text(variant, "identity");
            let upper = identifier(wire, owner, NameCase::Constant);
            let constant = self.claim(&format!("{}_{upper}", name.to_uppercase()));
            constants.push(format!("  {constant} = {index}"));
            names.push(self.constant(wire));
            let payload = get(variant, "payloadType").as_str().map(|reference| {
                let own = identifier(wire, owner, NameCase::Pascal);
                let own = self.claim(&format!("{name}_{own}"));
                self.reference(&own, owner, reference, &[], &NULL)
            });
            rows.push(format!(
                "{{{}, {}}}",
                names[index],
                payload.as_ref().map_or("NULL", |payload| &payload.table)
            ));
            if let Some(payload) = payload {
                let field = free(&mut members, member(wire, owner));
                parts.push((field, payload));
            }
        }
        if open {
            let own = self.claim(&format!("{name}_Unknown"));
            let unknown = if union {
                self.raw_json(&own, identity)
            } else {
                self.scalar(&own, identity, "string", &[], None)
            };
            let constant = self.claim(&format!("{}_UNKNOWN", name.to_uppercase()));
            constants.push(format!("  {constant} = {}", rows.len()));
            rows.push(format!("{{NULL, {}}}", unknown.table));
            parts.push((free(&mut members, "unknown".to_owned()), unknown));
        }
        self.declarations.push(title.to_owned());
        if !constants.is_empty() {
            self.declarations
                .push(format!("enum {{\n{}\n}};", constants.join(",\n")));
        }
        if !union && !open {
            self.declarations.push(format!("typedef int32_t {name};"));
            let table = self.claim(&format!("{name}_names"));
            let count = names.len();
            self.data.push(format!(
                "static const char *const {table}[] = {{{}}};",
                if names.is_empty() {
                    "NULL".to_owned()
                } else {
                    names.join(", ")
                }
            ));
            let table = self.table(name, format!("{{.kind = AGX_KIND_ENUM, .size = sizeof({name}), .names = {table}, .name_count = {count}}}"));
            return Use {
                ctype: name.to_owned(),
                table,
                size: 4,
                align: 4,
                nest: 0,
                path: vec![identity.to_owned()],
            };
        }
        let mut body: Vec<_> = parts
            .iter()
            .map(|(field, value)| format!("    {} {field};", value.ctype))
            .collect();
        if body.is_empty() {
            body.push("    char none;".to_owned());
        }
        self.declarations.push(format!(
            "typedef struct {{\n  int32_t kind;\n  union {{\n{}\n  }} as;\n}} {name};",
            body.join("\n")
        ));
        let table = self.claim(&format!("{name}_variants"));
        self.data.push(format!(
            "static const agx_variant {table}[] = {{{}}};",
            if rows.is_empty() {
                "{NULL, NULL}".to_owned()
            } else {
                rows.join(", ")
            }
        ));
        let table = self.table(name, format!(
            "{{.kind = AGX_KIND_UNION, .size = sizeof({name}), .items = offsetof({name}, as), .variants = {table}, .variant_count = {}, .bare = {}}}",
            rows.len(), !union
        ));
        let bytes = parts.iter().map(|(_, value)| value.size).max().unwrap_or(1);
        let step = parts
            .iter()
            .map(|(_, value)| value.align)
            .max()
            .unwrap_or(1);
        let (size, align, _) = layout([(4, 4, None), (aligned(bytes, step), step, None)]);
        let mut path = vec![identity.to_owned()];
        path.extend(
            parts
                .iter()
                .max_by_key(|(_, value)| value.size)
                .into_iter()
                .flat_map(|(_, value)| value.path.clone()),
        );
        let nest = parts.iter().map(|(_, value)| value.nest).max().unwrap_or(0);
        Use {
            ctype: name.to_owned(),
            table,
            size,
            align,
            nest: nest + u64::from(union),
            path,
        }
    }

    fn record(&mut self, identity: &str, node: &'a Json, name: &str, title: &str) -> Use {
        let compared: Vec<_> = if self
            .types
            .declaration(node)
            .is_some_and(|declaration| declaration.identity == Identity::Identified)
        {
            list(node, "identityFields")
                .iter()
                .filter_map(Json::as_str)
                .collect()
        } else {
            Vec::new()
        };
        let fields = self.types.fields(node);
        let mut members = Vec::new();
        for field in &fields {
            members.push(self.field(field, name, &compared));
        }
        let at = |target: &Json| {
            fields
                .iter()
                .position(|field| text(field, "identity") == text(target, "identity"))
        };
        let subsets: Vec<_> = crate::enforcement::subset_checks(&self.types, node)
            .iter()
            .filter_map(|check| at(check.subsetting).zip(at(check.subsetted)))
            .collect();
        let extra = (text(node, "unknownPolicy") != "reject").then(|| {
            let own = self.claim(&format!("{name}_Extra"));
            self.raw_json(&own, identity)
        });
        self.finish_record(
            identity,
            name,
            title,
            &members,
            extra.as_ref(),
            &subsets,
            !compared.is_empty(),
        )
    }

    #[implements("FR-197-AC-2")]
    fn field(&mut self, field: &'a Json, record: &str, compared: &[&str]) -> Member {
        let identity = text(field, "identity");
        let wire = text(field, "name");
        let snake = member(wire, identity);
        let own = self.claim(&format!("{record}_{snake}"));
        let bounds = get(field, "multiplicity");
        let upper = get(bounds, "upper").as_i64();
        let reference = text(field, "typeRef");
        let constraints = list(field, "constraints");
        let decimal = get(field, "decimal");
        let value = if upper.is_none_or(|upper| upper > 1) {
            let item = self.claim(&format!("{own}_item"));
            let item = self.reference(&item, identity, reference, constraints, decimal);
            let model = upper.and_then(|upper| u64::try_from(upper).ok());
            let capacity = self.bounds.capacity(identity, "items", model);
            let unique = get(bounds, "unique").as_bool() == Some(true);
            let checks = if unique {
                vec!["{.kind = AGX_CHECK_UNIQUE}".to_owned()]
            } else {
                Vec::new()
            };
            let lower = get(bounds, "lower").as_i64().unwrap_or(0);
            self.sequence(&own, identity, &item, capacity, lower, &checks)
        } else {
            self.reference(&own, identity, reference, constraints, decimal)
        };
        let node = self
            .types
            .get(reference)
            .map_or("", |node| text(node, "identity"));
        let subject = self.types.subject(node);
        let scalar = subject
            .as_ref()
            .and_then(|subject| {
                get(subject.terminal, "scalar")
                    .as_str()
                    .or_else(|| native_scalar(subject.reference))
            })
            .or_else(|| native_scalar(reference));
        let default = (text(field, "defaultKind") == "semantic").then(|| {
            let all = subject
                .iter()
                .flat_map(|subject| subject.constraints.iter().copied())
                .chain(constraints);
            wire_default(
                get(field, "defaultValue"),
                scalar,
                integer_storage(all).wide,
            )
        });
        Member {
            wire: wire.to_owned(),
            name: snake,
            value,
            optional: text(field, "presence") == "optional",
            nullable: get(field, "nullable").as_bool() == Some(true),
            default,
            identity: compared.contains(&identity),
            note: text(field, "unit").to_owned(),
            source: identity.to_owned(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish_record(
        &mut self,
        identity: &str,
        name: &str,
        title: &str,
        members: &[Member],
        extra: Option<&Use>,
        subsets: &[(usize, usize)],
        by_identity: bool,
    ) -> Use {
        let mut taken = BTreeSet::new();
        let mut body = Vec::new();
        let mut rows = Vec::new();
        let mut parts = Vec::new();
        for entry in members {
            let field = free(&mut taken, entry.name.clone());
            let mut row = format!(
                "{{.name = {}, .type = {}, .offset = offsetof({name}, {field})",
                self.constant(&entry.wire),
                entry.value.table
            );
            if entry.optional || entry.nullable {
                let presence = free(&mut taken, format!("{field}_presence"));
                body.push(format!("  agx_presence {presence};"));
                parts.push((4, 4, None));
                row.push_str(&format!(", .presence = offsetof({name}, {presence}), .has_presence = true, .optional = {}, .nullable = {}", entry.optional, entry.nullable));
            }
            if let Some(default) = &entry.default {
                row.push_str(&format!(", .default_json = {}", self.constant(default)));
            }
            if entry.identity {
                row.push_str(", .identity = true");
            }
            rows.push(format!("{row}}}"));
            let note = if entry.note.is_empty() {
                String::new()
            } else {
                format!(" /* unit: {} */", comment(&entry.note))
            };
            body.push(format!("  {} {field};{note}", entry.value.ctype));
            parts.push((entry.value.size, entry.value.align, Some(&entry.value)));
        }
        let mut rest = String::new();
        if let Some(extra) = extra {
            let field = free(&mut taken, "extra".to_owned());
            body.push(format!(
                "  {} {field}; /* the unknown members, as one JSON object */",
                extra.ctype
            ));
            parts.push((extra.size, extra.align, Some(extra)));
            rest.push_str(&format!(
                ", .extra = {}, .extra_offset = offsetof({name}, {field})",
                extra.table
            ));
        }
        if body.is_empty() {
            body.push("  char none;".to_owned());
        }
        self.declarations.push(format!(
            "{title}\ntypedef struct {{\n{}\n}} {name};",
            body.join("\n")
        ));
        if !rows.is_empty() {
            let fields = self.claim(&format!("{name}_fields"));
            self.data.push(format!(
                "static const agx_field {fields}[] = {{\n  {}\n}};",
                rows.join(",\n  ")
            ));
            rest.push_str(&format!(
                ", .fields = {fields}, .field_count = {}",
                rows.len()
            ));
        }
        if !subsets.is_empty() {
            let table = self.claim(&format!("{name}_subsets"));
            let pairs: Vec<_> = subsets
                .iter()
                .map(|(part, whole)| format!("{{{part}, {whole}}}"))
                .collect();
            self.data.push(format!(
                "static const agx_subset {table}[] = {{{}}};",
                pairs.join(", ")
            ));
            rest.push_str(&format!(
                ", .subsets = {table}, .subset_count = {}",
                pairs.len()
            ));
        }
        if by_identity {
            rest.push_str(", .by_identity = true");
        }
        self.fields_max = self.fields_max.max(members.len());
        let table = self.table(
            name,
            format!("{{.kind = AGX_KIND_RECORD, .size = sizeof({name}){rest}}}"),
        );
        let (size, align, inner) = layout(parts);
        let mut path = vec![identity.to_owned()];
        // The member that leads to the size, then what leads to the member's.
        let largest = members.iter().max_by_key(|entry| entry.value.size);
        path.extend(largest.map(|entry| entry.source.clone()));
        path.extend(
            inner
                .into_iter()
                .filter(|part| !path.contains(part))
                .collect::<Vec<_>>(),
        );
        let nest = members
            .iter()
            .map(|entry| entry.value.nest)
            .max()
            .unwrap_or(0)
            + 1;
        Use {
            ctype: name.to_owned(),
            table,
            size,
            align,
            nest,
            path,
        }
    }
}

static NULL: Json = Json::Null;

fn free(taken: &mut BTreeSet<String>, name: String) -> String {
    let mut free = name.clone();
    let mut next = 2;
    while !taken.insert(free.clone()) {
        free = format!("{name}_{next}");
        next += 1;
    }
    free
}
