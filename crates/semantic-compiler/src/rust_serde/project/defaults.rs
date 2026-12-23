//! Canonical Rust expressions for admitted semantic defaults.

use super::{get, list, text, Context};
use crate::rust_serde::literals::{rust_string, width};
use crate::rust_serde::names::{derive, NameCase};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::number::ecma_number_to_string;
use agent_ix_semantic_ir::rules::is_canonical_integer;
use ix_trace_rs::implements;
use std::cell::{Cell, RefCell};

fn semantic_value(value: &Json) -> Option<String> {
    let path = "crate::support::SemanticValue";
    Some(match value {
        Json::Null => format!("{path}::Null"),
        Json::Bool(value) => format!("{path}::Bool({value})"),
        Json::Number(_) => {
            let number = value.as_f64().filter(|value| value.is_finite())?;
            format!(
                "{path}::Number(crate::support::NumberLexeme::new({}))",
                rust_string(&ecma_number_to_string(number))
            )
        }
        Json::Str(text) => format!("{path}::String(String::from({}))", rust_string(text)),
        Json::Array(items) => {
            let items: Vec<_> = items.iter().map(semantic_value).collect::<Option<_>>()?;
            format!("{path}::Array(vec![{}])", items.join(", "))
        }
        Json::Object(members) => {
            let mut members: Vec<_> = members.iter().collect();
            members.sort_by_key(|(key, _)| {
                key.parse::<u32>()
                    .ok()
                    .filter(|index| *index < u32::MAX && index.to_string() == *key)
                    .unwrap_or(u32::MAX)
            });
            let rendered: Option<Vec<_>> = members
                .into_iter()
                .map(|(key, value)| {
                    let value = semantic_value(value)?;
                    Some(format!("(String::from({}), {value})", rust_string(key)))
                })
                .collect();
            format!("{path}::Object(vec![{}])", rendered?.join(", "))
        }
    })
}

fn scalar(scalar: &str, value: &Json, representation: &str) -> Option<String> {
    match scalar {
        "any" => semantic_value(value),
        "boolean" => value.as_bool().map(|value| value.to_string()),
        "integer" => {
            if let Some(value) = value.as_str().filter(|value| is_canonical_integer(value)) {
                return Some(format!("{value}{representation}"));
            }
            value
                .as_i64()
                .map(|value| format!("{value}{representation}"))
        }
        "number" | "float32" | "float64" => {
            let value = value.as_f64().filter(|value| value.is_finite())?;
            let suffix = if scalar == "float32" { "f32" } else { "f64" };
            let text = ecma_number_to_string(value);
            if value.fract() == 0.0 && !text.contains('e') {
                Some(format!("{text}.0{suffix}"))
            } else {
                Some(format!("{text}{suffix}"))
            }
        }
        _ => value
            .as_str()
            .map(|value| format!("String::from({})", rust_string(value))),
    }
}

/// The octets a canonical padded standard base64 text spells.
fn octets(text: &str) -> Option<Vec<u8>> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::new();
    for group in bytes.chunks(4) {
        let padding = group.iter().rev().take_while(|byte| **byte == b'=').count();
        if padding > 2 {
            return None;
        }
        let mut bits = 0u32;
        for byte in &group[..4 - padding] {
            let at = ALPHABET.iter().position(|symbol| symbol == byte)?;
            bits = bits << 6 | u32::try_from(at).ok()?;
        }
        bits <<= 6 * padding;
        out.extend(&bits.to_be_bytes()[1..4 - padding]);
    }
    Some(out)
}

/// The expression that builds a value of the scalar `name` the way the generated
/// support types do, binding the constructor that can refuse it.
fn native(
    name: &str,
    value: &Json,
    primitive: &str,
    bind: &dyn Fn(&str, &str) -> String,
) -> Option<String> {
    match name {
        "datetime" | "date" | "duration" | "uuid" => {
            let support = match name {
                "datetime" => "DateTime",
                "date" => "Date",
                "duration" => "Duration",
                _ => "Uuid",
            };
            let literal = scalar("string", value, primitive)?;
            Some(bind(
                &format!("crate::support::{support}::try_new"),
                &literal,
            ))
        }
        "bytes" => {
            let octets = octets(value.as_str()?)?;
            let listed: Vec<_> = octets.iter().map(u8::to_string).collect();
            Some(format!(
                "crate::support::Bytes::new(vec![{}])",
                listed.join(", ")
            ))
        }
        other => scalar(other, value, primitive),
    }
}

/// The expression that builds a value of the type `identity` from a declared
/// default, binding each constructor that can refuse it.
fn construct(
    context: &Context<'_>,
    identity: &str,
    value: &Json,
    primitive: &str,
    bound: &Cell<usize>,
    bindings: &RefCell<Vec<Step>>,
) -> Option<String> {
    let bind = |constructor: &str, argument: &str| {
        let name = format!("item{}", bound.get());
        bound.set(bound.get() + 1);
        bindings.borrow_mut().push(Step::Call {
            name: name.clone(),
            constructor: constructor.to_owned(),
            argument: argument.to_owned(),
        });
        name
    };
    let Some(target) = context.entry(identity) else {
        return native(super::native_scalar(identity)?, value, primitive, &bind);
    };
    match target.kind {
        "enum" | "enumeration" => {
            let wire = value.as_str()?;
            let variant = list(target.node, "variants")
                .iter()
                .find(|variant| text(variant, "name") == wire)?;
            let identifier = derive(wire, text(variant, "identity"), NameCase::Pascal).ok()?;
            Some(format!("crate::{}::{identifier}", target.name))
        }
        "scalar" => {
            let inner = native(text(target.node, "scalar"), value, primitive, &bind)?;
            Some(bind(&format!("crate::{}::try_new", target.name), &inner))
        }
        "alias" => {
            let inner = construct(
                context,
                text(target.node, "target"),
                value,
                primitive,
                bound,
                bindings,
            )?;
            Some(bind(&format!("crate::{}::try_new", target.name), &inner))
        }
        _ => None,
    }
}

pub(super) struct Axes {
    pub(super) collection: bool,
    pub(super) nullable: bool,
    pub(super) optional: bool,
}

#[implements("FR-054-AC-9", "FR-054-AC-28")]
pub(super) fn render(
    context: &Context<'_>,
    field: &Json,
    element: &str,
    element_scalar: Option<&str>,
    primitive: Option<&str>,
    Axes {
        collection,
        nullable,
        optional,
    }: Axes,
) -> Option<String> {
    let bound = Cell::new(0usize);
    let bindings: RefCell<Vec<Step>> = RefCell::new(Vec::new());
    let reference = text(field, "typeRef");
    let build = |value: &Json| -> Option<String> {
        if element == "crate::support::SemanticValue" {
            return semantic_value(value);
        }
        if let (Some(scalar_name), Some(primitive)) = (element_scalar, primitive) {
            if element == primitive {
                return scalar(scalar_name, value, primitive);
            }
        }
        if element_scalar == Some("decimal") && element == "crate::support::Decimal" {
            return scalar("decimal", value, element);
        }
        let primitive = primitive.unwrap_or("i64");
        construct(context, reference, value, primitive, &bound, &bindings)
    };
    let single = |value: &Json| {
        if nullable && matches!(value, Json::Null) {
            return Some("crate::support::Nullable::Null".to_owned());
        }
        let value = build(value)?;
        Some(if nullable {
            format!("crate::support::Nullable::Value({value})")
        } else {
            value
        })
    };
    let value = get(field, "defaultValue");
    let expression = if collection {
        if nullable && matches!(value, Json::Null) {
            "crate::support::Nullable::Null".to_owned()
        } else {
            let items: Vec<_> = value.as_array()?.iter().map(build).collect::<Option<_>>()?;
            let items = if bindings.borrow().is_empty() {
                format!("vec![{}]", items.join(", "))
            } else {
                let list = bind_list(&items);
                bindings.borrow_mut().push(Step::Lines(list));
                "items".to_owned()
            };
            if nullable {
                format!("crate::support::Nullable::Value({items})")
            } else {
                items
            }
        }
    } else {
        single(value)?
    };
    let expression = if optional {
        format!("Some({expression})")
    } else {
        expression
    };
    let mut steps = bindings.into_inner();
    let last = match steps.last() {
        Some(Step::Call {
            name,
            constructor,
            argument,
        }) if *name == expression => Some(tail(constructor, argument)),
        _ => None,
    };
    if last.is_some() {
        steps.pop();
    }
    let mut body: Vec<String> = steps
        .into_iter()
        .flat_map(|step| match step {
            Step::Call {
                name,
                constructor,
                argument,
            } => binding(&name, &constructor, &argument),
            Step::Lines(lines) => lines,
        })
        .collect();
    body.extend(last.unwrap_or_else(|| vec![format!("    {expression}")]));
    Some(body.join("\n"))
}

/// One step of a default function's body before the expression that returns it.
enum Step {
    /// A constructor call bound to `name` because it can refuse its argument.
    Call {
        name: String,
        constructor: String,
        argument: String,
    },
    /// Lines already laid out.
    Lines(Vec<String>),
}

const REJECTED: &str = ".expect(\"the contract declares a default its own constraints reject\")";

/// Binds `name` to a constructor call that must accept its own declared
/// default, in the layout rustfmt gives the chain, which it keeps under 100
/// columns rather than at them: on one line with the
/// constructor, after the `=`, or with the constructor arguments broken out.
fn binding(name: &str, constructor: &str, argument: &str) -> Vec<String> {
    let call = format!("{constructor}({argument})");
    let head = format!("    let {name} = {call}");
    if width(&head) < 100 {
        return vec![head, format!("        {REJECTED};")];
    }
    let next = format!("        {call}");
    if width(&next) < 100 {
        return vec![
            format!("    let {name} ="),
            next,
            format!("            {REJECTED};"),
        ];
    }
    let opened = format!("    let {name} = {constructor}(");
    let inner = format!("        {argument},");
    if width(&opened) < 100 {
        if width(&inner) > 100 {
            if let Some(literal) = argument
                .strip_prefix("String::from(")
                .and_then(|rest| rest.strip_suffix(')'))
            {
                return vec![
                    format!("    let {name} = {constructor}(String::from("),
                    format!("        {literal},"),
                    "    ))".to_owned(),
                    format!("    {REJECTED};"),
                ];
            }
        }
        return vec![
            opened,
            inner,
            "    )".to_owned(),
            format!("    {REJECTED};"),
        ];
    }
    vec![
        format!("    let {name} ="),
        format!("        {constructor}("),
        format!("            {argument},"),
        "        )".to_owned(),
        format!("        {REJECTED};"),
    ]
}

/// The constructor call that must accept its own declared default, as the
/// expression the function returns, laid out as rustfmt lays out a chain.
fn tail(constructor: &str, argument: &str) -> Vec<String> {
    let call = format!("    {constructor}({argument})");
    let joined = format!("{call}{REJECTED}");
    if width(&joined) <= 100 {
        return vec![joined];
    }
    if width(&call) <= 100 {
        return vec![call, format!("        {REJECTED}")];
    }
    let inner = format!("        {argument},");
    if width(&inner) > 100 {
        if let Some(literal) = argument
            .strip_prefix("String::from(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            return vec![
                format!("    {constructor}(String::from("),
                format!("        {literal},"),
                "    ))".to_owned(),
                format!("    {REJECTED}"),
            ];
        }
    }
    vec![
        format!("    {constructor}("),
        inner,
        "    )".to_owned(),
        format!("    {REJECTED}"),
    ]
}

/// Binds `items` to a vector of the bound element names, one line when the
/// elements fit in a short array and otherwise packed, as rustfmt packs short
/// elements.
fn bind_list(names: &[String]) -> Vec<String> {
    let joined = names.join(", ");
    let line = format!("    let items = vec![{joined}];");
    if width(&joined) <= 60 && width(&line) <= 100 {
        return vec![line];
    }
    let mut lines = vec!["    let items = vec![".to_owned()];
    let mut current = String::from("       ");
    for (at, name) in names.iter().enumerate() {
        let piece = format!(" {name},");
        let spare = usize::from(at + 1 < names.len());
        if width(&current) + width(&piece) + spare > 100 && current.trim() != "" {
            lines.push(std::mem::replace(&mut current, String::from("       ")));
        }
        current.push_str(&piece);
    }
    lines.push(current);
    lines.push("    ];".to_owned());
    lines
}
