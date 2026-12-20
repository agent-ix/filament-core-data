use std::fmt::Write;

use agent_ix_semantic_ir::json::{to_document_string, Json};
use ix_trace_rs::implements;

use super::model::{extension, text, Entry, Form, Member, Model, Operation, Variant};

const DOC: &str = "ix://agent-ix/semantic-core/ext/doc";

/// The outcome of an operation that declares a failure type.
const OPERATION_RESULT: &str = concat!(
    "\n/** The outcome of an operation that declares a failure type: a value, or the declared failure. */\n",
    "export type OperationResult<T, E> =\n",
    "\t| { readonly ok: true; readonly value: T }\n",
    "\t| { readonly ok: false; readonly error: E };\n",
);

#[implements(
    "FR-064-AC-1",
    "FR-064-AC-15",
    "FR-064-AC-16",
    "FR-064-AC-29",
    "FR-157-AC-11"
)]
pub(super) fn render(model: &Model<'_>) -> String {
    let mut aliases = std::collections::HashMap::new();
    for entry in &model.entries {
        let mut text = String::new();
        super::structural::aliases(&mut text, model, entry);
        if !text.is_empty() {
            aliases.insert(entry.name.as_str(), text);
        }
    }
    let mut source = String::from(concat!(
        "/**\n * The property that discriminates every generated union.\n",
        " * Exported as one constant so that a `switch` over it narrows the default arm to `never`, and so that the published wire form of a union value, an object whose `kind` member is the variant name and whose `value` member is the payload, is named by one declaration rather than by every union.\n",
        " */\nexport const UNION_DISCRIMINANT = \"kind\";\n",
    ));
    if model.entries.iter().any(|entry| match &entry.form {
        Form::Interface { operations, .. } => {
            operations.iter().any(|operation| operation.fails.is_some())
        }
        _ => false,
    }) {
        source.push_str(OPERATION_RESULT);
    }
    for entry in &model.entries {
        if !matches!(entry.form, Form::Namespace) {
            source.push('\n');
            declaration(&mut source, entry);
            if let Some(text) = aliases.get(entry.name.as_str()) {
                source.push_str(text);
            }
        }
    }
    source
}

#[implements("FR-142-AC-20")]
fn declaration(output: &mut String, entry: &Entry<'_>) {
    let name = &entry.name;
    let mut note = String::new();
    match &entry.form {
        Form::Scalar { scalar, .. } => note.push_str(match *scalar {
            "bytes" => "Canonical padded base64 as RFC 4648 §4 defines it, with the unused bits of the final group zero.",
            "date" => "An RFC 3339 full-date.",
            "datetime" => "An RFC 3339 date-time.",
            "duration" => "An ISO 8601 duration.",
            "uuid" => "A UUID in its canonical hyphenated form.",
            _ => "",
        }),
        Form::Reference(target) => write!(note, "An opaque reference to `{target}`. Construct one with `{name}Of`; a plain string is not assignable.").expect("write into String"),
        _ => {}
    }
    jsdoc(output, "", [doc(entry.authored), &note]);
    match &entry.form {
        Form::Scalar { primitive, .. } => writeln!(output, "export type {name} = {primitive};"),
        Form::Alias(target) => writeln!(output, "export type {name} = {target};"),
        Form::Enum(variants) => writeln!(
            output,
            "export type {name} = {};",
            alternatives(variants.iter().map(|variant| literal(variant)))
        ),
        Form::Union { variants, untagged } => {
            union(output, name, variants, *untagged);
            Ok(())
        }
        Form::Sequence(element) => writeln!(output, "export type {name} = readonly {element}[];"),
        Form::Map(value) => writeln!(
            output,
            "export type {name} = {{\n\treadonly [key: string]: {value};\n}};"
        ),
        Form::Reference(_) => reference(output, name),
        Form::Record { fields, states } => {
            record(output, entry, fields);
            if let Some(states) = states {
                writeln!(
                    output,
                    "\n/** The states of `{name}`. */\nexport type {name}State = {};",
                    alternatives(states.iter().map(|state| literal(state)))
                )
                .expect("write into String");
            }
            Ok(())
        }
        Form::Interface { fields, operations } => {
            let mut body = String::new();
            properties(&mut body, fields);
            for operation in operations {
                method(&mut body, operation);
            }
            interface(output, name, &body)
        }
        Form::Namespace => unreachable!("namespace has no TypeScript declaration"),
    }
    .expect("write into String");
    // A merged value export exposes declaration properties without requiring
    // those properties on instances or changing the JSON wire format.
    let mut members = crate::targets::structural_members(entry.authored).peekable();
    if members.peek().is_some() {
        let owner = entry
            .authored
            .get("owner")
            .map(|owner| ("owner", "OWNER", owner));
        let fields = members
            .chain(owner)
            .map(|(key, _, value)| (key, super::identity::value(value, "\t")));
        let value = super::identity::object(fields, "");
        writeln!(output, "export const {name} = {value} as const;").expect("write into String");
    }
}

fn interface(output: &mut String, name: &str, body: &str) -> std::fmt::Result {
    if body.is_empty() {
        writeln!(output, "export interface {name} {{}}")
    } else {
        writeln!(output, "export interface {name} {{\n{body}}}")
    }
}

fn record(output: &mut String, entry: &Entry<'_>, fields: &[Member<'_>]) {
    let policy = text(entry.authored, "unknownPolicy");
    let open = matches!(policy, "preserve" | "surface");
    let mut body = String::new();
    if open {
        let note = format!(
            "Unknown members are admitted: this record declares `unknownPolicy: \"{policy}\"`."
        );
        jsdoc(&mut body, "\t", [note.as_str()]);
        writeln!(
            body,
            "\treadonly __unknownPolicy?: {policy};",
            policy = literal(policy)
        )
        .expect("write into String");
    }
    properties(&mut body, fields);
    if open {
        body.push_str("\treadonly [key: string]: unknown;\n");
    }
    interface(output, &entry.name, &body).expect("write into String");
}

#[implements("FR-142-AC-20")]
fn properties(body: &mut String, fields: &[Member<'_>]) {
    for field in fields {
        let unit = field
            .authored
            .get("unit")
            .and_then(Json::as_str)
            .map_or_else(String::new, |unit| format!("Unit: {unit}."));
        let default_kind = text(field.authored, "defaultKind");
        let default = if default_kind.is_empty() || default_kind == "none" {
            String::new()
        } else {
            let value =
                to_document_string(field.authored.get("defaultValue").unwrap_or(&Json::Null));
            format!("Default ({default_kind}): {value}.")
        };
        jsdoc(body, "\t", [doc(field.authored), &unit, &default]);
        writeln!(
            body,
            "\treadonly {}{}: {};",
            property(field.name),
            optional(field),
            member_type(field, false)
        )
        .expect("write into String");
    }
}

fn union(output: &mut String, name: &str, variants: &[Variant<'_>], untagged: bool) {
    if variants.is_empty() || untagged {
        let items = variants
            .iter()
            .map(|variant| variant.payload.as_deref().unwrap_or("never").to_owned());
        writeln!(output, "export type {name} = {};", alternatives(items))
            .expect("write into String");
        return;
    }
    write!(output, "export type {name} =").expect("write into String");
    for variant in variants {
        write!(output, "\n\t| {{ readonly kind: {}", literal(variant.name))
            .expect("write into String");
        if let Some(payload) = &variant.payload {
            write!(output, "; readonly value: {payload}").expect("write into String");
        }
        output.push_str(" }");
    }
    output.push_str(";\n");
}

fn reference(output: &mut String, name: &str) -> std::fmt::Result {
    writeln!(output, "declare const {name}Brand: unique symbol;")?;
    writeln!(
        output,
        "export type {name} = string & {{ readonly [{name}Brand]: never }};"
    )?;
    writeln!(output, "function {name}Is(value: string): value is {name} {{\n\treturn typeof value === \"string\";\n}}")?;
    writeln!(output, "export function {name}Of(value: string): {name} {{\n\tif ({name}Is(value)) return value;\n\tthrow new Error(\"unreachable: every string brands as {name}\");\n}}")
}

#[implements("FR-157-AC-10")]
fn method(output: &mut String, operation: &Operation<'_>) {
    let params = operation
        .params
        .iter()
        .map(|param| {
            format!(
                "{}{}: {}",
                property(param.name),
                optional(param),
                member_type(param, false)
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let value = operation
        .returns
        .as_ref()
        .map_or_else(|| "void".to_owned(), |result| member_type(result, true));
    let returns = match &operation.fails {
        Some(failure) => format!("OperationResult<{value}, {failure}>"),
        None => value,
    };
    writeln!(
        output,
        "\t{}({params}): {returns};",
        property(operation.name)
    )
    .expect("write into String");
}

fn member_type(member: &Member<'_>, returns: bool) -> String {
    member_type_with(member, returns, &member.element)
}

pub(super) fn member_type_with(member: &Member<'_>, returns: bool, element: &str) -> String {
    let mut result = if member.collection {
        format!("readonly {element}[]")
    } else {
        element.to_owned()
    };
    let lower = member
        .authored
        .get("multiplicity")
        .and_then(|multiplicity| multiplicity.get("lower"))
        .and_then(Json::as_i64);
    if returns && !member.collection && lower == Some(0) {
        result.push_str(" | undefined");
    }
    if member.nullable {
        result.push_str(" | null");
    }
    result
}

fn optional(member: &Member<'_>) -> &'static str {
    if member.optional {
        "?"
    } else {
        ""
    }
}

pub(super) fn property(name: &str) -> String {
    let mut characters = name.chars();
    let starts = characters
        .next()
        .is_some_and(|character| character.is_ascii_alphabetic() || matches!(character, '_' | '$'));
    if starts
        && characters
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '$'))
    {
        name.to_owned()
    } else {
        literal(name)
    }
}

/// A JavaScript string literal for `value`. A character that is invisible or reorders
/// the text around it is written as its escape, so a name cannot hide in source.
#[implements("FR-066-AC-46")]
pub(super) fn literal(value: &str) -> String {
    escape_hidden(serde_json::to_string(value).expect("encode JSON string"))
}

/// Whether `character` is invisible or reorders the text around it.
fn is_hidden(character: char) -> bool {
    matches!(
        character,
        '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '\u{061c}'
            | '\u{feff}'
    )
}

/// Writes each zero-width, direction-marking, bidirectional-control and byte-order
/// character of `text` as its `\u` escape.
#[implements("FR-066-AC-46")]
pub(super) fn escape_hidden(text: String) -> String {
    let hidden = is_hidden;
    if !text.chars().any(hidden) {
        return text;
    }
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if hidden(character) {
            write!(escaped, "\\u{:04x}", u32::from(character)).expect("write into String");
        } else {
            escaped.push(character);
        }
    }
    escaped
}

fn alternatives(items: impl Iterator<Item = String>) -> String {
    let items = items.collect::<Vec<_>>();
    if items.is_empty() {
        "never".to_owned()
    } else {
        items.join(" | ")
    }
}

fn doc(node: &Json) -> &str {
    extension(node, DOC).map_or("", |payload| text(payload, "text"))
}

/// `text` as the body of a comment: `*/` cannot close the comment, and a hidden or
/// reordering character is written as the visible text `\uXXXX`, so the comment
/// shows what it holds.
#[implements("FR-066-AC-46")]
pub(super) fn comment_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.replace("*/", "*\\/").chars() {
        if is_hidden(character) {
            write!(escaped, "\\u{:04x}", u32::from(character)).expect("write into String");
        } else {
            escaped.push(character);
        }
    }
    escaped
}

fn jsdoc<'a>(output: &mut String, indent: &str, lines: impl IntoIterator<Item = &'a str>) {
    let mut lines = lines.into_iter().filter(|line| !line.is_empty()).peekable();
    if lines.peek().is_none() {
        return;
    }
    writeln!(output, "{indent}/**").expect("write into String");
    for line in lines.flat_map(|line| line.split('\n')) {
        let content = format!("{indent} * {}", comment_text(line));
        writeln!(output, "{}", content.trim_end()).expect("write into String");
    }
    writeln!(output, "{indent} */").expect("write into String");
}
