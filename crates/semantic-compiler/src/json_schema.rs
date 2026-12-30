//! Pure JSON Schema Draft 2020-12 projection of admitted Semantic IR.

mod keywords;
#[cfg(test)]
mod tests;
mod view;

pub(crate) use keywords::{is_bound, unspellable_class};

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use crate::enforcement::Generated;
use crate::rust_serde::constraints::instant;
use agent_ix_semantic_ir::diag::{Located, Severity};
use agent_ix_semantic_ir::json::{write_string, Json};
use agent_ix_semantic_ir::number::ecma_number_to_string;
use ix_trace_rs::implements;

pub(crate) use keywords::BYTES_PATTERN;
use view::View;

/// The JSON Schema backend identity used in output manifests.
pub const IDENTITY: &str = "ix://agent-ix/filament-core-data/backend/json-schema";
const DRAFT: &str = "https://json-schema.org/draft/2020-12/schema";
const COMPILER: &str = "ix://agent-ix/filament-core-data/compiler";
static NULL: Json = Json::Null;

/// A UTF-8 schema or index file.
pub struct JsonSchemaFile {
    /// A generated sibling filename.
    pub path: String,
    /// Schema or index media type.
    pub media_type: &'static str,
    /// Semantic identities reconciled by this file.
    pub semantic_identities: Vec<String>,
    /// The exact generated text with a trailing newline.
    pub text: String,
}

/// Files and diagnostics from the native renderer.
pub struct JsonSchemaProjection {
    /// The complete file set, empty when projection is blocked.
    pub files: Vec<JsonSchemaFile>,
    /// Stable diagnostics associated with projection.
    pub diagnostics: Vec<Located>,
}

/// Projects an already admitted IR document into modular JSON Schema files.
///
/// This renderer does not read or write files. It reports unsupported inputs
/// before producing any output. The caller controls request admission.
#[implements(
    "FR-100-AC-1",
    "FR-100-AC-2",
    "FR-100-AC-3",
    "FR-100-AC-4",
    "FR-100-AC-5",
    "FR-100-AC-9",
    "FR-100-AC-10"
)]
pub fn project(ir: &Json) -> JsonSchemaProjection {
    projection(ir, Reader::Schema)
}

/// The same bundle for a target that adds its own check of a bound on a day,
/// which the schema leaves out: only a bound that names no day is reported.
#[implements("FR-032-AC-12")]
pub(crate) fn project_beside_day_bounds(ir: &Json) -> JsonSchemaProjection {
    projection(ir, Reader::DayBounds)
}

/// The same bundle for a target whose types enforce no constraint: a bound the
/// schema cannot state is reported without blocking, as it changes no type.
#[implements("FR-194-AC-8")]
pub fn project_shapes(ir: &Json) -> JsonSchemaProjection {
    projection(ir, Reader::Shapes)
}

/// Who reads the bundle, which decides what a bound it cannot state means.
#[derive(Clone, Copy, PartialEq)]
enum Reader {
    /// The bundle is the whole contract: such a bound is a loss.
    Schema,
    /// The reader checks a bound on a day itself.
    DayBounds,
    /// The reader takes the shapes alone and enforces no constraint.
    Shapes,
}

fn projection(ir: &Json, reader: Reader) -> JsonSchemaProjection {
    let shapes_only = reader == Reader::Shapes;
    let view = View::new(ir);
    let mut diagnostics = view.inherited_collisions();
    diagnostics.extend(view.refused().iter().cloned());
    diagnostics.extend(view.default_refusals(ir));
    let mut unstated = Vec::new();
    if diagnostics.is_empty() {
        if let Some(extension) = required_extension(ir) {
            diagnostics.push(loss(
                String::new(),
                format!(
                    "JSON Schema backend has no mapping for required extension {}",
                    text(extension, "identity")
                ),
            ));
        } else {
            diagnostics = decimal_losses(&view, ir, reader);
            diagnostics.extend(repeated_losses(&view, ir));
            diagnostics.extend(restated_losses(&view, ir));
            if shapes_only {
                unstated = std::mem::take(&mut diagnostics);
                for finding in &mut unstated {
                    finding.blocking = false;
                    finding.severity = Severity::Warning;
                }
            }
            if diagnostics.is_empty() {
                diagnostics = file_collisions(ir);
            }
        }
    }
    if !diagnostics.is_empty() {
        return JsonSchemaProjection {
            files: Vec::new(),
            diagnostics,
        };
    }

    let package = text(get(ir, "package"), "identity");
    let mut types: Vec<_> = list(ir, "types").iter().collect();
    types.sort_by(|left, right| compare_name(left, right));
    let mut index = Vec::with_capacity(types.len());
    let mut files = Vec::with_capacity(types.len() + 1);
    for definition in types {
        let identity = text(definition, "identity");
        let path = format!("{}.json", short_name(definition));
        let id = format!("https://agent-ix.dev/schema/{package}/{path}");
        let schema = view.render_type(definition, &id);
        index.push(object([
            ("path", string(&path)),
            ("identity", string(identity)),
            ("$id", string(id)),
        ]));
        files.push(JsonSchemaFile {
            text: pretty(&schema),
            path,
            media_type: "application/schema+json",
            semantic_identities: vec![identity.to_owned()],
        });
    }
    let mut manifest = Object::new([
        ("$schema", string(DRAFT)),
        ("x-agent-ix-package", string(package)),
    ]);
    for (member, keyword) in [
        ("extensions", "x-agent-ix-extensions"),
        ("occurrences", "x-agent-ix-occurrences"),
    ] {
        copy_nonempty(&mut manifest, ir, member, keyword);
    }
    if !list(ir, "populations").is_empty() {
        let populations = list(ir, "populations")
            .iter()
            .map(|population| {
                let mut node = Object::default();
                for key in ["identity", "displayName", "kind", "members", "extent"] {
                    copy_present(&mut node, population, key, key);
                }
                node.into_json()
            })
            .collect();
        manifest.set("x-agent-ix-populations", Json::Array(populations));
    }
    manifest.set("schemas", Json::Array(index));
    files.push(JsonSchemaFile {
        path: "index.json".to_owned(),
        media_type: "application/json",
        semantic_identities: vec![format!("ix://{package}")],
        text: pretty(&manifest.into_json()),
    });
    diagnostics = advisories(ir, "JSON Schema", &Generated::default());
    if shapes_only {
        // The caller names itself in its own advisories.
        diagnostics = unstated;
    }
    JsonSchemaProjection { files, diagnostics }
}

pub(crate) use view::advisories;

fn required_extension(ir: &Json) -> Option<&Json> {
    let mut nodes = Vec::from([ir]);
    nodes.extend(list(ir, "types"));
    nodes.extend(list(ir, "occurrences"));
    for definition in list(ir, "types") {
        for collection in [
            "fields",
            "variants",
            "constraints",
            "relationships",
            "operations",
            "clauses",
        ] {
            nodes.extend(list(definition, collection));
        }
        for operation in list(definition, "operations") {
            nodes.extend(list(operation, "params"));
        }
    }
    nodes
        .into_iter()
        .flat_map(|node| list(node, "extensions"))
        .find(|extension| {
            get(extension, "required").as_bool() == Some(true)
                && text(extension, "identity")
                    != "ix://agent-ix/semantic-core/extension/json-schema-record-validation"
        })
}

/// The scalars whose bounds JSON Schema has no keyword for: it orders numbers only.
const UNORDERED: [&str; 3] = ["decimal", "date", "datetime"];

/// The temporal scalar a reference names, which `scalar` reports only when asked for it.
fn unordered<'a>(view: &View<'a>, identity: &str) -> Option<&'a str> {
    ["date", "datetime"]
        .into_iter()
        .find_map(|name| view.scalar(identity, Some(name)))
}

/// Whether a value of the type `identity` holds a decimal or a float32 member at
/// any depth: through aliases, sequences, map values, union variants and the
/// fields of a record.
#[implements("FR-100-AC-35")]
fn holds_by_value(view: &View<'_>, ir: &Json, identity: &str, seen: &mut BTreeSet<String>) -> bool {
    if !seen.insert(identity.to_owned()) {
        return false;
    }
    if matches!(
        view.scalar(identity, Some("float32")),
        Some("decimal" | "float32")
    ) {
        return true;
    }
    let Some(node) = list(ir, "types")
        .iter()
        .find(|node| text(node, "identity") == identity)
    else {
        return false;
    };
    match text(node, "kind") {
        "alias" | "reference" => holds_by_value(view, ir, text(node, "target"), seen),
        "sequence" => holds_by_value(view, ir, text(node, "items"), seen),
        "map" => holds_by_value(view, ir, text(node, "values"), seen),
        "union" => list(node, "variants")
            .iter()
            .any(|variant| holds_by_value(view, ir, text(variant, "payloadType"), seen)),
        _ => view
            .effective_fields(node)
            .iter()
            .any(|field| holds_by_value(view, ir, text(field, "typeRef"), seen)),
    }
}

fn decimal_losses(view: &View<'_>, ir: &Json, reader: Reader) -> Vec<Located> {
    // JSON Schema compares the wire text of two items, and Rust and TypeScript
    // compare their values (FR-144), so uniqueness over an item that holds a
    // decimal or a float32 is a loss.
    let mut diagnostics = Vec::new();
    for definition in list(ir, "types") {
        if text(definition, "kind") == "sequence"
            && (get(get(definition, "multiplicity"), "unique").as_bool() == Some(true)
                || view
                    .constraints_of(definition)
                    .iter()
                    .any(|entry| text(entry, "keyword") == "unique"))
            && holds_by_value(view, ir, text(definition, "items"), &mut BTreeSet::new())
        {
            diagnostics.push(decimal_refusal(
                "decimal or float32",
                definition,
                "uniqueness",
            ));
        }
        if let Some(scalar) = view
            .scalar(text(definition, "identity"), None)
            .or_else(|| unordered(view, text(definition, "identity")))
            .filter(|scalar| UNORDERED.contains(scalar))
        {
            decimal_bounds(
                reader,
                scalar,
                definition,
                &view.constraints_of(definition),
                &mut diagnostics,
            );
        }
        for field in view.effective_fields(definition) {
            let unique = get(get(field, "multiplicity"), "unique").as_bool() == Some(true)
                || list(field, "constraints")
                    .iter()
                    .any(|entry| text(entry, "keyword") == "unique");
            if unique && holds_by_value(view, ir, text(field, "typeRef"), &mut BTreeSet::new()) {
                diagnostics.push(decimal_refusal("decimal or float32", field, "uniqueness"));
            }
            let Some(scalar) = view
                .scalar(text(field, "typeRef"), None)
                .or_else(|| unordered(view, text(field, "typeRef")))
                .filter(|scalar| UNORDERED.contains(scalar))
            else {
                continue;
            };
            decimal_bounds(
                reader,
                scalar,
                field,
                &list(field, "constraints").iter().collect::<Vec<_>>(),
                &mut diagnostics,
            );
        }
    }
    diagnostics
}

/// A subject whose entries repeat a keyword that no single bound satisfies: the
/// generated schema would keep one of them and drop the other.
fn repeated_losses(view: &View<'_>, ir: &Json) -> Vec<Located> {
    list(ir, "types")
        .iter()
        .flat_map(|definition| {
            keywords::repeated(&view.chain_constraints(text(definition, "identity")))
                .into_iter()
                .map(|keyword| {
                    loss(
                        String::new(),
                        format!(
                            "JSON Schema cannot hold two {keyword} constraints on {} at once",
                            text(definition, "identity")
                        ),
                    )
                })
        })
        .collect()
}

/// A decimal member, or an integer member whose wire form differs from its
/// type's (a safe number beside a wide string), that states a restriction over a type whose chain states
/// one that one schema object cannot hold beside it
/// (`keywords::unholdable_pairs`): the decimal wire text is a pattern, so the
/// pair stays a declared loss, reported once per member with its pairs joined.
/// Only the declared members of a type are walked, so an inherited member is
/// reported once.
#[implements("FR-100-AC-46", "FR-100-AC-48", "FR-100-AC-51")]
fn restated_losses(view: &View<'_>, ir: &Json) -> Vec<Located> {
    let mut diagnostics = Vec::new();
    for definition in list(ir, "types") {
        for field in list(definition, "fields") {
            let reference = text(field, "typeRef");
            let own = list(field, "constraints");
            let integer = view.scalar(reference, Some("integer")) == Some("integer")
                && view.integer_forms_differ(reference, own);
            if view.scalar(reference, None) != Some("decimal") && !integer {
                continue;
            }
            let chain = view.chain_constraints(reference);
            let pairs = keywords::unholdable_pairs(own, &chain);
            if pairs.is_empty() {
                continue;
            }
            let joined: Vec<String> = pairs
                .iter()
                .map(|(own, inherited)| format!("the member's {own} with the type's {inherited}"))
                .collect();
            diagnostics.push(loss(
                String::new(),
                format!(
                    "JSON Schema cannot hold {} of {} over its type {} at once",
                    joined.join(", "),
                    text(field, "identity"),
                    reference
                ),
            ));
        }
    }
    diagnostics
}

fn decimal_bounds(
    reader: Reader,
    scalar: &str,
    node: &Json,
    entries: &[&Json],
    diagnostics: &mut Vec<Located>,
) {
    for entry in entries {
        let keyword = text(entry, "keyword");
        if !is_bound(keyword) {
            continue;
        }
        if reader != Reader::DayBounds || scalar != "date" {
            diagnostics.push(decimal_refusal(scalar, node, keyword));
        } else if instant(text(get(entry, "operands"), "value"), false).is_none() {
            diagnostics.push(Located {
                code: "agent-ix.semantic-ir.INVALID_OPERAND",
                ..loss(
                    String::new(),
                    format!(
                        "the constraint {} carries an invalid operand for {keyword}",
                        text(entry, "identity")
                    ),
                )
            });
        }
    }
}

fn decimal_refusal(scalar: &str, node: &Json, keyword: &str) -> Located {
    loss(
        String::new(),
        format!(
            "JSON Schema cannot enforce {scalar} {keyword} on {}",
            text(node, "identity")
        ),
    )
}

fn file_collisions(ir: &Json) -> Vec<Located> {
    let mut types: Vec<_> = list(ir, "types").iter().collect();
    types.sort_by(|left, right| compare_text(text(left, "identity"), text(right, "identity")));
    let mut claims: BTreeMap<String, (BTreeSet<String>, Vec<&str>)> = BTreeMap::new();
    for definition in types {
        let name = format!("{}.json", short_name(definition));
        let (paths, identities) = claims.entry(name.to_ascii_lowercase()).or_default();
        paths.insert(name);
        identities.push(text(definition, "identity"));
    }
    claims.into_iter().filter_map(|(key, (paths, identities))| {
        let paths = paths.into_iter().collect::<Vec<_>>().join(" and ");
        let named = identities.join(" and ");
        let message = if key == "index.json" {
            format!("{paths}: JSON Schema backend derives a file name for {named} that collides with the backend's index.json")
        } else if identities.len() > 1 {
            format!("{paths}: JSON Schema backend derives one file name, compared case-insensitively, for {named}")
        } else {
            return None;
        };
        Some(loss(String::new(), message))
    }).collect()
}

fn loss(pointer: String, message: String) -> Located {
    Located {
        pointer,
        code: "agent-ix.compiler.UNDECLARED_LOSS",
        message,
        owner: COMPILER.to_owned(),
        blocking: true,
        severity: Severity::Error,
        locus: None,
    }
}

fn short_name(definition: &Json) -> String {
    let name = definition
        .get("displayName")
        .and_then(Json::as_str)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            text(definition, "identity")
                .rsplit('/')
                .next()
                .unwrap_or_default()
        });
    // This matches the legacy ASCII replacement once per UTF-16 code unit.
    name.encode_utf16()
        .map(|unit| {
            u8::try_from(unit)
                .ok()
                .filter(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(byte))
                .map_or('-', char::from)
        })
        .collect()
}

fn compare_text(left: &str, right: &str) -> std::cmp::Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

fn compare_name(left: &Json, right: &Json) -> std::cmp::Ordering {
    let name = |node| {
        get(node, "name")
            .as_str()
            .unwrap_or_else(|| text(node, "identity"))
    };
    compare_text(name(left), name(right))
}

fn get<'a>(node: &'a Json, key: &str) -> &'a Json {
    node.get(key).unwrap_or(&NULL)
}

fn text<'a>(node: &'a Json, key: &str) -> &'a str {
    get(node, key).as_str().unwrap_or("undefined")
}

fn list<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    get(node, key).as_array().unwrap_or_default()
}

fn string(value: impl Into<String>) -> Json {
    Json::Str(value.into())
}

#[derive(Default)]
struct Object(Vec<(String, Json)>);

impl Object {
    fn new<const N: usize>(entries: [(&str, Json); N]) -> Self {
        Self(
            entries
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
    }

    fn set(&mut self, key: &str, value: Json) {
        if let Some((_, old)) = self.0.iter_mut().find(|entry| entry.0 == key) {
            *old = value;
        } else {
            self.0.push((key.to_owned(), value));
        }
    }

    fn get(&self, key: &str) -> Option<&Json> {
        self.0
            .iter()
            .find(|entry| entry.0 == key)
            .map(|entry| &entry.1)
    }

    fn remove(&mut self, key: &str) {
        self.0.retain(|entry| entry.0 != key);
    }

    fn into_json(mut self) -> Json {
        keywords::octet_bounds(&mut self);
        Json::Object(self.0)
    }
}

fn object<const N: usize>(entries: [(&str, Json); N]) -> Json {
    Object::new(entries).into_json()
}

fn copy_present(schema: &mut Object, node: &Json, member: &str, keyword: &str) {
    if let Some(value) = node.get(member) {
        schema.set(keyword, value.clone());
    }
}

fn copy_nonempty(schema: &mut Object, node: &Json, member: &str, keyword: &str) {
    if !list(node, member).is_empty() {
        copy_present(schema, node, member, keyword);
    }
}

fn pretty(value: &Json) -> String {
    fn indent(out: &mut String, depth: usize) {
        out.push('\n');
        out.extend(std::iter::repeat_n('\t', depth));
    }

    fn write(out: &mut String, value: &Json, depth: usize) {
        match value {
            Json::Null => out.push_str("null"),
            Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Json::Str(value) => write_string(out, value),
            Json::Number(value) if agent_ix_semantic_ir::rules::is_canonical_integer(value) => {
                out.push_str(value)
            }
            Json::Number(value) => match value.parse::<f64>() {
                Ok(number) if number.is_finite() => out.push_str(&ecma_number_to_string(number)),
                _ => out.push_str("null"),
            },
            Json::Array(entries) => {
                out.push('[');
                for (index, entry) in entries.iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    indent(out, depth + 1);
                    write(out, entry, depth + 1);
                }
                if !entries.is_empty() {
                    indent(out, depth);
                }
                out.push(']');
            }
            Json::Object(entries) => {
                out.push('{');
                let mut order: Vec<_> = entries.iter().collect();
                // ECMAScript enumerates array-index object keys first.
                let as_index = |key: &str| {
                    key.parse::<u32>()
                        .ok()
                        .filter(|value| *value < u32::MAX && value.to_string() == key)
                };
                order.sort_by_key(|(key, _)| as_index(key).unwrap_or(u32::MAX));
                for (index, (key, entry)) in order.into_iter().enumerate() {
                    if index > 0 {
                        out.push(',');
                    }
                    indent(out, depth + 1);
                    write_string(out, key);
                    out.push_str(": ");
                    write(out, entry, depth + 1);
                }
                if !entries.is_empty() {
                    indent(out, depth);
                }
                out.push('}');
            }
        }
    }
    let mut out = String::new();
    write(&mut out, value, 0);
    let _ = writeln!(out);
    out
}
