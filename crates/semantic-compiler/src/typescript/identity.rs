use std::collections::BTreeMap;
use std::fmt::Write;

use agent_ix_semantic_ir::json::{to_document_string, Json};
use agent_ix_semantic_ir::vocabulary::Identity;
use ix_trace_rs::implements;

use super::identity_header::HEADER;
use super::model::{text, Form, Model};
use super::types::{literal, property};
use crate::{array, NULL};

mod constructs;

type Table = BTreeMap<String, String>;

#[derive(Default)]
struct Tables {
    type_identity: Table,
    type_kind: Table,
    type_roles: Table,
    type_policy: Table,
    type_identity_fields: Table,
    type_extensions: Table,
    type_relationships: Table,
    type_operations: Table,
    type_clauses: Table,
    type_variants: Table,
    type_constraints: Table,
    field_identity: Table,
    field_extensions: Table,
    field_units: Table,
    field_defaults: Table,
}

#[implements(
    "FR-067-AC-1",
    "FR-067-AC-2",
    "FR-067-AC-3",
    "FR-067-AC-21",
    "FR-142-AC-20"
)]
pub(super) fn render(model: &Model<'_>) -> String {
    let mut tables = Tables::default();
    for entry in &model.entries {
        let id = entry.name.as_str();
        let authored = entry.authored;
        tables
            .type_identity
            .insert(id.to_owned(), literal(text(authored, "identity")));
        let kind = get(authored, "kind");
        let kind = if matches!(entry.form, Form::Alias(_)) {
            "alias"
        } else {
            kind.as_str().unwrap_or_else(|| text(kind, "name"))
        };
        tables.type_kind.insert(id.to_owned(), literal(kind));
        tables.type_roles.insert(
            id.to_owned(),
            string_list(array(authored, "roles").iter().filter_map(Json::as_str)),
        );
        tables
            .type_policy
            .insert(id.to_owned(), literal(text(authored, "unknownPolicy")));
        if let Form::Record { fields, .. } | Form::Interface { fields, .. } = &entry.form {
            if model
                .declaration(authored)
                .is_some_and(|declaration| declaration.identity == Identity::Identified)
            {
                let names = array(authored, "identityFields")
                    .iter()
                    .filter_map(Json::as_str)
                    .filter_map(|identity| model.field_names.get(identity).copied());
                tables
                    .type_identity_fields
                    .insert(id.to_owned(), string_list(names));
            }
            for field in fields {
                let key = format!("{id}.{}", field.name);
                tables
                    .field_identity
                    .insert(key.clone(), literal(text(field.authored, "identity")));
                tables.field_extensions.insert(
                    key.clone(),
                    list(array(field.authored, "extensions").iter(), "\t", extension),
                );
                if let Some(unit) = field.authored.get("unit").and_then(Json::as_str) {
                    tables.field_units.insert(key.clone(), literal(unit));
                }
                let kind = field
                    .authored
                    .get("defaultKind")
                    .and_then(Json::as_str)
                    .unwrap_or("none");
                let default = value(get(field.authored, "defaultValue"), "\t");
                tables.field_defaults.insert(
                    key,
                    format!("{{ kind: {}, value: {default} }}", literal(kind)),
                );
            }
        }
        tables.type_extensions.insert(
            id.to_owned(),
            list(array(authored, "extensions").iter(), "\t", extension),
        );
        tables.type_relationships.insert(
            id.to_owned(),
            list(ordered(authored, "relationships"), "\t", relationship),
        );
        tables.type_operations.insert(
            id.to_owned(),
            list(ordered(authored, "operations"), "\t", operation),
        );
        tables.type_clauses.insert(
            id.to_owned(),
            list(array(authored, "clauses").iter(), "\t", clause),
        );
        tables.type_variants.insert(
            id.to_owned(),
            list(ordered(authored, "variants"), "\t", variant),
        );
        tables.type_constraints.insert(
            id.to_owned(),
            list(
                entry.validation.constraints.iter().copied(),
                "\t",
                constraint,
            ),
        );
    }

    let mut output = HEADER.to_owned();
    union(
        &mut output,
        "ExportedTypeName",
        "Every type name this package exports.",
        tables.type_identity.keys(),
    );
    union(
        &mut output,
        "ExportedFieldKey",
        "Every `<Type>.<field>` key this package exports a field identity for.",
        tables.field_identity.keys(),
    );
    for (name, description, kind, values) in [
        (
            "TYPE_IDENTITY",
            "The semantic identity of each exported type.",
            "Record<ExportedTypeName, string>",
            tables.type_identity,
        ),
        (
            "TYPE_KIND",
            "The structural kind each exported type was lowered from.",
            "Record<ExportedTypeName, string>",
            tables.type_kind,
        ),
        (
            "TYPE_ROLES",
            "The namespaced roles each exported type declares, in document order.",
            "Record<ExportedTypeName, readonly string[]>",
            tables.type_roles,
        ),
        (
            "TYPE_UNKNOWN_POLICY",
            "The unknown-member policy each exported type declares.\n\n\
             It is carried for all eight kinds, including the seven on which it has no\n\
             validation effect, because it is contract data the document states and this\n\
             package declares nothing dropped.",
            "Record<ExportedTypeName, string>",
            tables.type_policy,
        ),
        (
            "TYPE_IDENTITY_FIELDS",
            "The names of the fields that tell an entity's instances apart, in declared\n\
             order. A type that is not an entity has no entry.",
            "Partial<Record<ExportedTypeName, readonly string[]>>",
            tables.type_identity_fields,
        ),
        (
            "TYPE_EXTENSIONS",
            "The extensions each exported type declares.",
            "Record<ExportedTypeName, readonly ExtensionDescriptor[]>",
            tables.type_extensions,
        ),
        (
            "TYPE_RELATIONSHIPS",
            "The relationships each exported type declares; empty where it declares none.",
            "Record<ExportedTypeName, readonly RelationshipDescriptor[]>",
            tables.type_relationships,
        ),
        (
            "FIELD_IDENTITY",
            "The semantic identity of each exported field.",
            "Record<ExportedFieldKey, string>",
            tables.field_identity,
        ),
        (
            "FIELD_EXTENSIONS",
            "The extensions each exported field declares.",
            "Record<ExportedFieldKey, readonly ExtensionDescriptor[]>",
            tables.field_extensions,
        ),
        (
            "FIELD_UNIT",
            "The unit each declaring field carries. A field declaring none has no entry.",
            "Partial<Record<ExportedFieldKey, string>>",
            tables.field_units,
        ),
    ] {
        map(&mut output, name, description, kind, values);
    }
    for (name, description, kind, values) in [
        (
            "DOCUMENT_EXTENSIONS",
            "The extensions the document declares at its top level.",
            "readonly ExtensionDescriptor[]",
            list(array(model.document, "extensions").iter(), "", extension),
        ),
        (
            "OCCURRENCES",
            "The occurrences the document carries; empty where it carries none.",
            "readonly OccurrenceDescriptor[]",
            list(array(model.document, "occurrences").iter(), "", occurrence),
        ),
    ] {
        declaration(&mut output, name, description, kind, &values);
    }
    for (name, description, kind, values) in [
        (
            "TYPE_OPERATIONS",
            "The operations each type declares, as data.\n\n\
             No executable function is generated for an operation. The generated surface\n\
             is data, and rendering an operation as a readonly descriptor is not the\n\
             degradation `contracts-v1.md` prohibits — that is a fall back to `any`, a\n\
             generic map, or an empty model, and this is none of those.",
            "Record<ExportedTypeName, readonly OperationDescriptor[]>",
            tables.type_operations,
        ),
        (
            "TYPE_CLAUSES",
            "The clauses each type declares, with their text carried opaquely.\n\n\
             The text is never parsed here: `agent-ix/filament-contract-ir#52` owns clause\n\
             semantics and the IR itself carries the text without parsing it.",
            "Record<ExportedTypeName, readonly ClauseDescriptor[]>",
            tables.type_clauses,
        ),
        (
            "TYPE_VARIANTS",
            "The enum and union members, including their semantic identities.",
            "Record<ExportedTypeName, readonly VariantDescriptor[]>",
            tables.type_variants,
        ),
        (
            "TYPE_CONSTRAINTS",
            "The constraints each type carries, including their semantic identities.",
            "Record<ExportedTypeName, readonly ConstraintDescriptor[]>",
            tables.type_constraints,
        ),
        (
            "FIELD_DEFAULT",
            "The declared default of each exported field.\n\n\
             A `representation` or `migration` default appears here even though the\n\
             generated validator applies only a `semantic` one, so a consumer can see a\n\
             default the semantic contract declines to substitute.",
            "Record<ExportedFieldKey, DefaultDescriptor>",
            tables.field_defaults,
        ),
    ] {
        map(&mut output, name, description, kind, values);
    }
    constructs::render(&mut output, model);
    output
}

fn union<'a>(
    output: &mut String,
    name: &str,
    description: &str,
    values: impl Iterator<Item = &'a String>,
) {
    let mut values = values.map(|value| literal(value)).peekable();
    let variants = if values.peek().is_none() {
        "never".to_owned()
    } else {
        values.collect::<Vec<_>>().join(" | ")
    };
    writeln!(
        output,
        "/** {description} */\nexport type {name} = {variants};\n"
    )
    .expect("write into String");
}

fn map(output: &mut String, name: &str, description: &str, kind: &str, values: Table) {
    declaration(output, name, description, kind, &object(values, ""));
}

fn declaration(output: &mut String, name: &str, description: &str, kind: &str, values: &str) {
    if description.contains('\n') {
        output.push_str("/**\n");
        for line in description.lines() {
            if line.is_empty() {
                output.push_str(" *\n");
            } else {
                writeln!(output, " * {line}").expect("write into String");
            }
        }
        output.push_str(" */\n");
    } else {
        writeln!(output, "/** {description} */").expect("write into String");
    }
    writeln!(
        output,
        "export const {name} = {values} as const satisfies {kind};\n"
    )
    .expect("write into String");
}

fn get<'a>(node: &'a Json, key: &str) -> &'a Json {
    node.get(key).unwrap_or(&NULL)
}

fn ordered<'a>(node: &'a Json, key: &str) -> Vec<&'a Json> {
    let mut entries = array(node, key).iter().collect::<Vec<_>>();
    entries.sort_unstable_by_key(|entry| text(entry, "identity"));
    entries
}

pub(super) fn object<K: AsRef<str>>(
    values: impl IntoIterator<Item = (K, String)>,
    indent: &str,
) -> String {
    let mut result = String::from("{");
    for (key, value) in values {
        let key = key.as_ref();
        let key = if key == "__proto__" {
            "[\"__proto__\"]".to_owned()
        } else {
            property(key)
        };
        write!(result, "\n{indent}\t{key}: {value},").expect("write into String");
    }
    if result.len() > 1 {
        write!(result, "\n{indent}").expect("write into String");
    }
    result.push('}');
    result
}

fn list<'a>(
    values: impl IntoIterator<Item = &'a Json>,
    indent: &str,
    render: impl Fn(&Json, &str) -> String,
) -> String {
    let child_indent = format!("{indent}\t");
    let mut result = String::from("[");
    for fixture in values {
        write!(
            result,
            "\n{child_indent}{},",
            render(fixture, &child_indent)
        )
        .expect("write into String");
    }
    if result.len() > 1 {
        write!(result, "\n{indent}").expect("write into String");
    }
    result.push(']');
    result
}

fn string_list<'a>(values: impl Iterator<Item = &'a str>) -> String {
    format!("[{}]", values.map(literal).collect::<Vec<_>>().join(", "))
}

pub(super) fn value(node: &Json, indent: &str) -> String {
    if let Some(values) = node.as_array() {
        return list(values.iter(), indent, value);
    }
    if let Some(members) = node.as_object() {
        let mut members = members.iter().collect::<Vec<_>>();
        members.sort_unstable_by(|left, right| left.0.encode_utf16().cmp(right.0.encode_utf16()));
        let child_indent = format!("{indent}\t");
        return object(
            members
                .into_iter()
                .map(|(key, member)| (key, value(member, &child_indent))),
            indent,
        );
    }
    super::types::escape_hidden(to_document_string(node))
}

fn extension(node: &Json, indent: &str) -> String {
    let mut members = vec![
        ("identity", literal(text(node, "identity"))),
        ("version", literal(text(node, "version"))),
        (
            "required",
            get(node, "required").as_bool().unwrap_or(false).to_string(),
        ),
    ];
    if let Some(capability) = node.get("capability").and_then(Json::as_str) {
        members.push(("capability", literal(capability)));
    }
    members.push((
        "payload",
        value(get(node, "payload"), &format!("{indent}\t")),
    ));
    object(members, indent)
}

fn relationship(node: &Json, indent: &str) -> String {
    let target = get(node, "targetEnd");
    let multiplicity = get(target, "multiplicity");
    object(
        [
            ("identity", literal(text(node, "identity"))),
            ("verb", literal(text(get(node, "sourceEnd"), "role"))),
            ("category", literal(text(node, "category"))),
            (
                "composite",
                get(node, "composite")
                    .as_bool()
                    .unwrap_or(false)
                    .to_string(),
            ),
            ("target", literal(text(target, "type"))),
            (
                "lower",
                get(multiplicity, "lower")
                    .as_i64()
                    .unwrap_or_default()
                    .to_string(),
            ),
            ("upper", to_document_string(get(multiplicity, "upper"))),
        ],
        indent,
    )
}

fn operation(node: &Json, indent: &str) -> String {
    let child = format!("{indent}\t");
    let returns = node.get("returns").map_or_else(
        || "null".to_owned(),
        |returns| field_description(returns, &child, true),
    );
    object(
        [
            ("identity", literal(text(node, "identity"))),
            ("name", literal(text(node, "name"))),
            (
                "params",
                list(ordered(node, "params"), &child, |node, at| {
                    field_description(node, at, false)
                }),
            ),
            ("returns", returns),
            (
                "pre",
                string_list(array(node, "pre").iter().filter_map(Json::as_str)),
            ),
            (
                "post",
                string_list(array(node, "post").iter().filter_map(Json::as_str)),
            ),
        ],
        indent,
    )
}

fn field_description(node: &Json, indent: &str, returns: bool) -> String {
    let multiplicity = get(node, "multiplicity");
    let upper = get(multiplicity, "upper");
    let mut members = Vec::new();
    if !returns {
        members.extend([
            ("identity", literal(text(node, "identity"))),
            ("name", literal(text(node, "name"))),
        ]);
    }
    members.push(("typeRef", literal(text(node, "typeRef"))));
    if !returns {
        members.push((
            "optional",
            (text(node, "presence") == "optional").to_string(),
        ));
    }
    members.push((
        "nullable",
        get(node, "nullable").as_bool().unwrap_or(false).to_string(),
    ));
    if !returns {
        members.push((
            "collection",
            upper.as_i64().is_none_or(|upper| upper > 1).to_string(),
        ));
    }
    members.extend([
        (
            "lower",
            get(multiplicity, "lower")
                .as_i64()
                .unwrap_or_default()
                .to_string(),
        ),
        ("upper", to_document_string(upper)),
    ]);
    object(members, indent)
}

fn clause(node: &Json, indent: &str) -> String {
    let span = get(node, "sourceSpan");
    let source = if span.as_object().is_some() {
        object(
            [
                ("path", literal(text(span, "path"))),
                (
                    "startLine",
                    get(span, "startLine")
                        .as_i64()
                        .unwrap_or_default()
                        .to_string(),
                ),
                (
                    "startColumn",
                    get(span, "startColumn")
                        .as_i64()
                        .unwrap_or_default()
                        .to_string(),
                ),
            ],
            &format!("{indent}\t"),
        )
    } else {
        "null".to_owned()
    };
    object(
        [
            ("identity", literal(text(node, "identity"))),
            ("language", literal(text(node, "language"))),
            ("clauseId", literal(text(node, "clauseId"))),
            ("text", literal(text(node, "text"))),
            ("sourceSpan", source),
        ],
        indent,
    )
}

fn variant(node: &Json, indent: &str) -> String {
    object(
        ["identity", "name", "payloadType"].map(|key| (key, literal(text(node, key)))),
        indent,
    )
}

fn constraint(node: &Json, indent: &str) -> String {
    let mut fields = ["identity", "keyword", "appliesTo", "diagnosticCode"]
        .map(|key| (key, literal(text(node, key))))
        .to_vec();
    fields.push((
        "operands",
        value(get(node, "operands"), &format!("{indent}\t")),
    ));
    object(fields, indent)
}

fn occurrence(node: &Json, indent: &str) -> String {
    let mut fields = ["identity", "definition", "observedAt"]
        .map(|key| (key, literal(text(node, key))))
        .to_vec();
    fields.push(("value", value(get(node, "value"), &format!("{indent}\t"))));
    object(fields, indent)
}
