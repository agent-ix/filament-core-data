//! Generated constants for identities, origins and modeled behavior.

use super::envelope::Export;
use super::literals::{const_item, rust_string, Literal};
use agent_ix_semantic_ir::json::{to_canonical_string, Json};
use ix_trace_rs::implements;
use std::collections::BTreeMap;
use std::fmt::Write;

static NULL: Json = Json::Null;
const PRELUDE: &str = include_str!("templates/identity.rs.txt");

/// An admitted type and its resolved names for the identity module.
pub struct TypeMetadata<'a> {
    /// Names used in the crate's export table.
    pub export: Export<'a>,
    /// Original IR declaration.
    pub declaration: &'a Json,
    /// Derived name used in private metadata constants.
    pub constant_name: &'a str,
    /// Effective kind after admission.
    pub kind: &'a str,
    /// Whether the generated type module provides a field table.
    pub has_fields: bool,
}

fn string(value: &str) -> Literal {
    Literal::atom(rust_string(value))
}

fn text(node: &Json, key: &str) -> Literal {
    string(node.get(key).and_then(Json::as_str).unwrap_or_default())
}

fn keys<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    node.get(key).and_then(Json::as_array).unwrap_or_default()
}

fn strings(node: &Json, key: &str) -> Literal {
    Literal::Slice(
        keys(node, key)
            .iter()
            .filter_map(Json::as_str)
            .map(string)
            .collect(),
    )
}

fn boolean(node: &Json, key: &str) -> Literal {
    Literal::atom(
        node.get(key)
            .and_then(Json::as_bool)
            .unwrap_or(false)
            .to_string(),
    )
}

fn optional(node: &Json, key: &str, convert: impl Fn(&Json) -> Literal) -> Literal {
    Literal::option(
        node.get(key)
            .filter(|value| !matches!(value, Json::Null))
            .map(convert),
    )
}

fn opt_string(node: &Json, key: &str) -> Literal {
    Literal::option(node.get(key).and_then(Json::as_str).map(string))
}

fn token(value: &Json) -> Literal {
    Literal::atom(to_canonical_string(value))
}

fn member(name: &str, fields: Vec<(&'static str, Literal)>) -> Literal {
    Literal::Struct(format!("crate::identity::{name}"), fields)
}

// Preserve the metadata renderer's object enumeration semantics. JavaScript
// enumerates index keys first, then keeps the relative insertion order of the
// remaining keys. The shared RFC 8785 serializer is used for scalar tokens.
pub(super) fn metadata_json(node: &Json) -> String {
    match node {
        Json::Object(members) => {
            let index = |key: &str| {
                key.parse::<u32>()
                    .ok()
                    .filter(|n| *n < u32::MAX && n.to_string() == key)
            };
            let mut keys: Vec<_> = members.iter().collect();
            keys.sort_by_key(|(key, _)| index(key).unwrap_or(u32::MAX));
            let body = keys
                .into_iter()
                .map(|(key, value)| {
                    let key =
                        serde_json::to_string(key).expect("a string can be serialized as JSON");
                    format!("{key}:{}", metadata_json(value))
                })
                .collect::<Vec<_>>()
                .join(",");
            format!("{{{body}}}")
        }
        Json::Array(items) => {
            let body = items
                .iter()
                .map(metadata_json)
                .collect::<Vec<_>>()
                .join(",");
            format!("[{body}]")
        }
        _ => to_canonical_string(node),
    }
}

fn locus(node: &Json) -> Literal {
    member(
        "SourceLocusMeta",
        vec![
            ("source_identity", text(node, "sourceIdentity")),
            ("path", text(node, "path")),
            (
                "start_line",
                node.get("startLine")
                    .map_or_else(|| Literal::atom("0"), token),
            ),
            (
                "start_column",
                node.get("startColumn")
                    .map_or_else(|| Literal::atom("0"), token),
            ),
            ("end_line", optional(node, "endLine", token)),
            ("end_column", optional(node, "endColumn", token)),
        ],
    )
}

fn origin(node: &Json) -> Literal {
    let origin = node.get("origin").unwrap_or(&NULL);
    member(
        "OriginMeta",
        vec![
            ("source", optional(origin, "source", locus)),
            (
                "generated",
                optional(origin, "generated", |node| {
                    member(
                        "GeneratedOriginMeta",
                        vec![
                            ("generator_identity", text(node, "generatorIdentity")),
                            ("generator_version", text(node, "generatorVersion")),
                            ("input_identities", strings(node, "inputIdentities")),
                        ],
                    )
                }),
            ),
        ],
    )
}

fn multiplicity(owner: &Json) -> Literal {
    let node = owner.get("multiplicity").unwrap_or(&NULL);
    member(
        "MultiplicityMeta",
        vec![
            (
                "lower",
                node.get("lower").map_or_else(|| Literal::atom("0"), token),
            ),
            ("upper", optional(node, "upper", token)),
            ("ordered", optional(node, "ordered", token)),
            ("unique", optional(node, "unique", token)),
        ],
    )
}

pub(super) fn field(node: &Json, identifier: &str, rust_type: &str, row: &str) -> Literal {
    member(
        "FieldMeta",
        vec![
            ("identity", text(node, "identity")),
            ("name", text(node, "name")),
            ("rust_name", string(identifier)),
            ("type_ref", text(node, "typeRef")),
            ("rust_type", string(rust_type)),
            ("row", string(row)),
            ("presence", text(node, "presence")),
            ("nullable", boolean(node, "nullable")),
            ("multiplicity", multiplicity(node)),
            ("unit", opt_string(node, "unit")),
            ("default_kind", text(node, "defaultKind")),
            (
                "default_value",
                Literal::option(
                    node.get("defaultValue")
                        .filter(|_| node.get("defaultKind").and_then(Json::as_str) != Some("none"))
                        .map(|value| string(&metadata_json(value))),
                ),
            ),
            ("origin", origin(node)),
        ],
    )
}

fn extension(node: &Json) -> Literal {
    member(
        "ExtensionMeta",
        vec![
            ("identity", text(node, "identity")),
            ("version", text(node, "version")),
            ("required", boolean(node, "required")),
            ("capability", opt_string(node, "capability")),
            (
                "payload",
                string(&metadata_json(node.get("payload").unwrap_or(&NULL))),
            ),
        ],
    )
}

fn relation_end(node: &Json) -> Literal {
    member(
        "RelationshipEndMeta",
        vec![
            ("role", opt_string(node, "role")),
            ("multiplicity", multiplicity(node)),
            ("type_ref", text(node, "type")),
        ],
    )
}

fn relationship(node: &Json) -> Literal {
    member(
        "RelationshipMeta",
        vec![
            ("identity", text(node, "identity")),
            ("category", text(node, "category")),
            ("composite", boolean(node, "composite")),
            ("direction", text(node, "direction")),
            (
                "source_end",
                relation_end(node.get("sourceEnd").unwrap_or(&NULL)),
            ),
            (
                "target_end",
                relation_end(node.get("targetEnd").unwrap_or(&NULL)),
            ),
            ("origin", origin(node)),
        ],
    )
}

fn metadata_type(node: &Json, names: &BTreeMap<&str, &str>) -> Literal {
    let base = node
        .get("typeRef")
        .and_then(Json::as_str)
        .and_then(|id| names.get(id));
    let bounds = node.get("multiplicity").unwrap_or(&NULL);
    let mut ty = base.map_or_else(|| "()".to_owned(), |name| format!("crate::{name}"));
    if node.get("nullable").and_then(Json::as_bool) == Some(true) {
        ty = format!("crate::support::Nullable<{ty}>");
    }
    if bounds
        .get("upper")
        .and_then(Json::as_i64)
        .is_none_or(|upper| upper > 1)
    {
        ty = format!("Vec<{ty}>");
    }
    if bounds.get("lower").and_then(Json::as_i64) == Some(0) {
        ty = format!("Option<{ty}>");
    }
    string(&ty)
}

// Operation constants predate the general Unicode declaration-name mapping.
fn operation_name(text: &str) -> String {
    let mut previous = None;
    let mut name = String::new();
    for character in text.chars() {
        if character.is_ascii_alphanumeric() {
            if character.is_ascii_uppercase()
                && previous.is_some_and(|ch: char| ch.is_ascii_lowercase() || ch.is_ascii_digit())
            {
                name.push('_');
            }
            name.push(character);
            previous = Some(character);
        } else {
            if previous != Some('_') {
                name.push('_');
            }
            previous = Some('_');
        }
    }
    name
}

fn param(node: &Json, names: &BTreeMap<&str, &str>) -> Literal {
    let name = node.get("name").and_then(Json::as_str).unwrap_or_default();
    member(
        "ParamMeta",
        vec![
            ("identity", text(node, "identity")),
            ("name", string(name)),
            (
                "rust_name",
                string(&operation_name(name).to_ascii_lowercase()),
            ),
            ("type_ref", text(node, "typeRef")),
            ("rust_type", metadata_type(node, names)),
            ("nullable", boolean(node, "nullable")),
            ("multiplicity", multiplicity(node)),
        ],
    )
}

fn operation(node: &Json, params: &str, names: &BTreeMap<&str, &str>) -> Literal {
    member(
        "OperationMeta",
        vec![
            ("identity", text(node, "identity")),
            ("name", text(node, "name")),
            ("params", Literal::atom(params)),
            (
                "returns",
                optional(node, "returns", |node| {
                    member(
                        "ReturnMeta",
                        vec![
                            ("type_ref", text(node, "typeRef")),
                            ("rust_type", metadata_type(node, names)),
                            ("nullable", boolean(node, "nullable")),
                            ("multiplicity", multiplicity(node)),
                        ],
                    )
                }),
            ),
            ("pre", strings(node, "pre")),
            ("post", strings(node, "post")),
            ("origin", origin(node)),
        ],
    )
}

fn clause(node: &Json) -> Literal {
    member(
        "ClauseMeta",
        vec![
            ("identity", text(node, "identity")),
            ("language", text(node, "language")),
            ("clause_id", text(node, "clauseId")),
            ("text", text(node, "text")),
            ("source_span", optional(node, "sourceSpan", locus)),
            ("origin", origin(node)),
        ],
    )
}

fn occurrence(node: &Json) -> Literal {
    member(
        "OccurrenceMeta",
        vec![
            ("identity", text(node, "identity")),
            ("definition", text(node, "definition")),
            ("observed_at", text(node, "observedAt")),
            (
                "value",
                string(&metadata_json(node.get("value").unwrap_or(&NULL))),
            ),
        ],
    )
}

fn metadata_entry(ty: &TypeMetadata<'_>) -> Literal {
    let node = ty.declaration;
    let named = |key: &str| {
        if keys(node, key).is_empty() {
            Literal::Slice(vec![])
        } else {
            Literal::atom(format!("{}_{key}", ty.constant_name).to_ascii_uppercase())
        }
    };
    let fields = if ty.has_fields {
        Literal::atom(format!("crate::types::{}::FIELDS", ty.export.module_name))
    } else {
        Literal::Slice(vec![])
    };
    member(
        "TypeMeta",
        vec![
            ("identity", string(ty.export.identity)),
            ("display_name", text(node, "displayName")),
            ("kind", string(ty.kind)),
            ("rust_name", string(ty.export.type_name)),
            ("roles", strings(node, "roles")),
            ("unknown_policy", text(node, "unknownPolicy")),
            ("origin", origin(node)),
            ("fields", fields),
            ("relationships", named("relationships")),
            ("operations", named("operations")),
            ("clauses", named("clauses")),
            ("extensions", named("extensions")),
        ],
    )
}

fn write_constant(
    output: &mut String,
    name: &str,
    ty: &str,
    visibility: &str,
    entries: Vec<Literal>,
) {
    let ty = format!("&[{ty}]");
    for line in const_item(visibility, name, &ty, &Literal::Slice(entries)) {
        let _ = writeln!(output, "{line}");
    }
}

fn write_type_constants(output: &mut String, ty: &TypeMetadata<'_>, names: &BTreeMap<&str, &str>) {
    let groups: [(&str, &str, fn(&Json) -> Literal); 3] = [
        ("relationships", "RelationshipMeta", relationship),
        ("clauses", "ClauseMeta", clause),
        ("extensions", "ExtensionMeta", extension),
    ];
    let write_group = |output: &mut String,
                       (key, kind, map): (&str, &str, fn(&Json) -> Literal)| {
        let entries = keys(ty.declaration, key);
        if !entries.is_empty() {
            let name = format!("{}_{}", ty.constant_name, key.to_ascii_uppercase());
            write_constant(output, &name, kind, "", entries.iter().map(map).collect());
            output.push('\n');
        }
    };
    write_group(output, groups[0]);

    let operations = keys(ty.declaration, "operations");
    let mut operation_entries = Vec::new();
    for node in operations {
        let name = node.get("name").and_then(Json::as_str).unwrap_or_default();
        let params = format!(
            "{}_OP_{}_PARAMS",
            ty.constant_name,
            operation_name(name).to_ascii_uppercase()
        );
        let entries = keys(node, "params")
            .iter()
            .map(|parameter| param(parameter, names))
            .collect();
        write_constant(output, &params, "ParamMeta", "", entries);
        output.push('\n');
        operation_entries.push(operation(node, &params, names));
    }
    if !operation_entries.is_empty() {
        let name = format!("{}_OPERATIONS", ty.constant_name);
        write_constant(output, &name, "OperationMeta", "", operation_entries);
        output.push('\n');
    }
    for group in &groups[1..] {
        write_group(output, *group);
    }
}

/// Renders the shared identity module for the admitted declarations and observations.
#[implements("FR-054-AC-8")]
pub fn render(ir: &Json, types: &[TypeMetadata<'_>]) -> String {
    let mut output = format!("{PRELUDE}\n");
    let names = types
        .iter()
        .map(|ty| (ty.export.identity, ty.export.type_name))
        .collect();
    for ty in types {
        write_type_constants(&mut output, ty, &names);
    }
    output.push_str("/// Every generated type, in the order the contract declares them.\n");
    write_constant(
        &mut output,
        "TYPES",
        "TypeMeta",
        "pub ",
        types.iter().map(metadata_entry).collect(),
    );
    output.push_str("\n/// Every occurrence the contract carried, in document order.\n");
    write_constant(
        &mut output,
        "OCCURRENCES",
        "OccurrenceMeta",
        "pub ",
        keys(ir, "occurrences").iter().map(occurrence).collect(),
    );
    output.push_str("\n/// Every extension the contract package carried, in document order.\n");
    write_constant(
        &mut output,
        "PACKAGE_EXTENSIONS",
        "ExtensionMeta",
        "pub ",
        keys(ir, "extensions").iter().map(extension).collect(),
    );
    output
}

#[cfg(test)]
mod tests {
    use super::{metadata_json, render, TypeMetadata};
    use crate::rust_serde::envelope::Export;
    use crate::rust_serde::names::{derive, NameCase};
    use agent_ix_semantic_ir::json::parse;
    use ix_trace_rs::trace;
    use std::path::Path;

    #[trace("FR-054-AC-8")]
    #[test]
    fn identity_matches_the_three_frozen_generated_crates() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for base in ["minimal-2-0", "core-2-0", "package-2-0"] {
            let source =
                std::fs::read_to_string(root.join(format!("conformance/bases/{base}.json")))
                    .unwrap();
            let source = parse(&source).unwrap();
            let ir = source.get("ir").unwrap();
            let declarations = ir.get("types").and_then(|types| types.as_array()).unwrap();
            let names: Vec<_> = declarations
                .iter()
                .map(|declaration| {
                    let identity = declaration
                        .get("identity")
                        .and_then(|value| value.as_str())
                        .unwrap();
                    let name = declaration
                        .get("displayName")
                        .and_then(|value| value.as_str())
                        .unwrap();
                    let kind = declaration
                        .get("kind")
                        .and_then(|value| value.as_str())
                        .unwrap();
                    (
                        identity,
                        kind,
                        derive(name, identity, NameCase::Snake).unwrap(),
                        derive(name, identity, NameCase::Pascal).unwrap(),
                        derive(name, identity, NameCase::Constant).unwrap(),
                    )
                })
                .collect();
            let types: Vec<_> = declarations
                .iter()
                .zip(&names)
                .map(
                    |(declaration, (identity, kind, module, ty, constant))| TypeMetadata {
                        export: Export {
                            identity,
                            module_name: module,
                            type_name: ty,
                            docs: &[],
                            extensions: &[],
                        },
                        declaration,
                        constant_name: constant,
                        kind,
                        has_fields: matches!(*kind, "record" | "entity"),
                    },
                )
                .collect();

            let expected = std::fs::read_to_string(root.join(format!(
                "test/fixtures/rust-serde/goldens/{base}/src/identity.rs"
            )))
            .unwrap();
            let actual = render(ir, &types);
            assert!(
                actual == expected,
                "{base}/src/identity.rs differs at {:?}",
                actual
                    .lines()
                    .zip(expected.lines())
                    .enumerate()
                    .find(|(_, (a, b))| a != b)
            );
        }
        let observed = parse(r#"{"z":1.0,"3":0,"1":2,"a":[{"4294967295":1,"01":0}]}"#).unwrap();
        assert_eq!(
            metadata_json(&observed),
            r#"{"1":2,"3":0,"z":1,"a":[{"4294967295":1,"01":0}]}"#
        );
    }
}
