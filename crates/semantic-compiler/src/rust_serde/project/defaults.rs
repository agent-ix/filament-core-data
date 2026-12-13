//! Canonical Rust expressions for admitted semantic defaults.

use super::{get, list, text, Context};
use crate::rust_serde::literals::rust_string;
use crate::rust_serde::names::{derive, NameCase};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::number::ecma_number_to_string;
use agent_ix_semantic_ir::rules::is_canonical_integer;
use ix_trace_rs::implements;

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

pub(super) struct Axes {
    pub(super) collection: bool,
    pub(super) nullable: bool,
    pub(super) optional: bool,
}

#[implements("FR-054-AC-9")]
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
    let target = context.entry(text(field, "typeRef"));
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
        let target = target?;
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
                let representation = primitive.unwrap_or("i64");
                let literal = scalar(text(target.node, "scalar"), value, representation)?;
                Some(format!("crate::{}::try_new({literal})\n        .expect(\"the contract declares a default its own constraints reject\")", target.name))
            }
            _ => None,
        }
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
            let items = format!("vec![{}]", items.join(", "));
            if nullable {
                format!("crate::support::Nullable::Value({items})")
            } else {
                items
            }
        }
    } else {
        single(value)?
    };
    Some(if optional {
        format!("Some({expression})")
    } else {
        expression
    })
}
