//! Rendering constructor checks over the admitted field shapes.

use super::super::checks::{self, BoundDisposition};
use super::super::newtype::{impossible, integer_bounds};
use super::RecordField;
use crate::rust_serde::constraints::Check;
use crate::rust_serde::literals::{call, if_header, rust_string, width};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::schema::MAX_SAFE_INTEGER;
use ix_trace_rs::implements;

fn fail(
    field: &RecordField<'_>,
    indent: &str,
    identity: &str,
    keyword: &str,
    operand: &str,
) -> Vec<String> {
    call(
        indent,
        "return Err(crate::support::ValidationError::new",
        &[
            rust_string(identity),
            rust_string(keyword),
            rust_string(field.text("name")),
            rust_string(operand),
        ],
        ");",
    )
}

/// The `if let` that binds `items` to the vector of a collection field that
/// holds one, or nothing where the member is the vector itself.
fn collection_header(field: &RecordField<'_>) -> Option<Vec<String>> {
    let identifier = field.identifier;
    let binding = match (field.optional, field.nullable) {
        (false, false) => return None,
        (true, false) => "Some(items)",
        (false, true) => "crate::support::Nullable::Value(items)",
        (true, true) => "Some(crate::support::Nullable::Value(items))",
    };
    Some(if_let_header(binding, identifier))
}

/// The header of an `if let` over a borrowed member as rustfmt lays it out: on
/// one line, with the brace on a line of its own, or with the member on a line
/// of its own.
#[implements("FR-060-AC-3")]
fn if_let_header(binding: &str, identifier: &str) -> Vec<String> {
    let line = format!("        if let {binding} = &{identifier}");
    if width(&line) + 2 <= 100 {
        return vec![format!("{line} {{")];
    }
    if width(&line) <= 100 {
        return vec![line, "        {".to_owned()];
    }
    vec![
        format!("        if let {binding} ="),
        format!("            &{identifier}"),
        "        {".to_owned(),
    ]
}

fn collection_multiplicity(field: &RecordField<'_>, output: &mut Vec<String>) {
    let Some(bounds) = field.declaration.get("multiplicity") else {
        return;
    };
    let lower = bounds
        .get("lower")
        .and_then(Json::as_i64)
        .unwrap_or_default();
    let upper = bounds.get("upper").and_then(Json::as_i64);
    let unique = bounds.get("unique").and_then(Json::as_bool) == Some(true);
    if lower == 0 && upper.is_none() && !unique {
        return;
    }
    if let Some(header) = collection_header(field) {
        output.extend(header);
    } else {
        output.push("        {".to_owned());
        let line = format!("            let items = &{};", field.identifier);
        if width(&line) <= 100 {
            output.push(line);
        } else {
            output.push("            let items =".to_owned());
            output.push(format!("                &{};", field.identifier));
        }
    }
    let identity = field.text("identity");
    if lower > 0 {
        let condition = if lower == 1 {
            "items.is_empty()".to_owned()
        } else {
            format!("items.len() < {lower}usize")
        };
        output.push(format!("            if {condition} {{"));
        output.extend(fail(
            field,
            "                ",
            identity,
            "multiplicity.lower",
            &lower.to_string(),
        ));
        output.push("            }".to_owned());
    }
    if let Some(upper) = upper {
        output.push(format!("            if items.len() > {upper}usize {{"));
        output.extend(fail(
            field,
            "                ",
            identity,
            "multiplicity.upper",
            &upper.to_string(),
        ));
        output.push("            }".to_owned());
    }
    if unique {
        let equal = if field.scalar == Some("decimal") {
            let tail = if field.element == "crate::support::Decimal" {
                ".as_str()"
            } else {
                ".get().as_str()"
            };
            format!("matches!(crate::support::decimal_cmp(items[left]{tail}, items[right]{tail}), Some(std::cmp::Ordering::Equal))")
        } else {
            "items[left] == items[right]".to_owned()
        };
        output.push("            for left in 0..items.len() {".to_owned());
        output.push("                for right in (left + 1)..items.len() {".to_owned());
        output.extend(if_header("                    ", 20, &equal));
        output.extend(fail(
            field,
            "                        ",
            identity,
            "multiplicity.unique",
            "pairwise distinct items",
        ));
        output.push("                    }".to_owned());
        output.push("                }".to_owned());
        output.push("            }".to_owned());
    }
    output.push("        }".to_owned());
}

fn implicit_and_finite(field: &RecordField<'_>, expression: &str, indent: &str) -> Vec<String> {
    let mut output = Vec::new();
    let bare = expression.strip_prefix('&').unwrap_or(expression);
    let identity = field.text("identity");
    if field.scalar == Some("integer") && matches!(field.element, "i64" | "u64" | "i128") {
        let (lower, upper) = integer_bounds(field.constraints);
        for (needs_guard, word, operator, bound) in [
            (
                lower.is_none() && field.element != "u64",
                "min",
                "<",
                -MAX_SAFE_INTEGER,
            ),
            (upper.is_none(), "max", ">", MAX_SAFE_INTEGER),
        ] {
            if needs_guard {
                output.push(format!(
                    "{indent}if {bare} {operator} {bound}{} {{",
                    field.element
                ));
                output.extend(fail(
                    field,
                    &format!("{indent}    "),
                    identity,
                    word,
                    &bound.to_string(),
                ));
                output.push(format!("{indent}}}"));
            }
        }
    }
    if matches!(field.scalar, Some("number" | "float32" | "float64"))
        && matches!(field.element, "f32" | "f64")
    {
        output.push(format!("{indent}if !({expression}).is_finite() {{"));
        output.extend(fail(
            field,
            &format!("{indent}    "),
            identity,
            "finite",
            "a finite number",
        ));
        output.push(format!("{indent}}}"));
    }
    output
}

fn element_checks(
    field: &RecordField<'_>,
    constant: &str,
    expression: &str,
    indentation: &str,
    error: Option<(&super::super::Constraint<'_>, &str)>,
) -> Vec<String> {
    let mut output = implicit_and_finite(field, expression, indentation);
    if let Some((constraint, operand)) = error {
        output.extend(fail(
            field,
            indentation,
            constraint.identity,
            constraint.keyword,
            operand,
        ));
        return output;
    }
    let subject = field.subject(constant, expression);
    for (index, constraint) in field.constraints.iter().enumerate() {
        if let Check::Integer(bound, text) = constraint.check {
            let value = text.parse::<i128>().expect("admitted integer bound");
            if matches!(
                checks::integer_disposition(&subject, bound, value),
                BoundDisposition::Redundant
            ) {
                continue;
            }
        }
        output.extend(
            checks::render(&subject, constraint, index, indentation.len())
                .into_iter()
                .map(|line| match indentation.len() {
                    8 => line.strip_prefix("    ").unwrap_or(&line).to_owned(),
                    12 => line,
                    _ => format!("    {line}"),
                }),
        );
    }
    output
}

/// Emit field checks in the only scope where the optional and nullable values
/// are present. Returns whether required construction cannot succeed.
#[implements("FR-144-AC-24", "FR-057-AC-1", "FR-060-AC-16")]
pub(super) fn render(constant: &str, field: &RecordField<'_>, output: &mut Vec<String>) -> bool {
    let constant = field.field_constant(constant);
    let identifier = field.identifier;
    let subject = field.subject(&constant, "");
    let error = if field.scalar == Some("integer") {
        impossible(&subject, field.constraints)
    } else {
        None
    };
    if field.collection {
        collection_multiplicity(field, output);
        let item_binding = if error.is_some() { "_item" } else { "item" };
        let expression = format!("*{item_binding}");
        let header = collection_header(field);
        let held = header.is_some();
        let (indent, body) = if held {
            ("            ", "                ")
        } else {
            ("        ", "            ")
        };
        let element = element_checks(field, &constant, &expression, body, error);
        if element.is_empty() {
            return false;
        }
        let source = if held {
            "items".to_owned()
        } else {
            format!("&{identifier}")
        };
        output.extend(header.into_iter().flatten());
        let header = format!("{indent}for {item_binding} in {source}");
        if width(&format!("{header} {{")) <= 100 {
            output.push(format!("{header} {{"));
        } else if width(&header) <= 100 {
            output.push(header);
            output.push(format!("{indent}{{"));
        } else {
            output.push(format!("{indent}for {item_binding} in"));
            output.push(format!("{indent}    {source}"));
            output.push(format!("{indent}{{"));
        }
        output.extend(element);
        output.push(format!("{indent}}}"));
        if held {
            output.push("        }".to_owned());
        }
        return false;
    }
    if field.optional || field.nullable {
        let element = element_checks(field, &constant, "*value", "            ", error);
        if element.is_empty() {
            return false;
        }
        let binding = if field.optional && field.nullable {
            "Some(crate::support::Nullable::Value(value))"
        } else if field.optional {
            "Some(value)"
        } else {
            "crate::support::Nullable::Value(value)"
        };
        output.extend(if_let_header(binding, identifier));
        output.extend(element);
        output.push("        }".to_owned());
        return false;
    }
    output.extend(element_checks(
        field,
        &constant,
        &format!("&{identifier}"),
        "        ",
        error,
    ));
    error.is_some()
}

/// Applies a Decimal policy before checking or retaining the wire value.
#[implements("FR-144-AC-18")]
pub(super) fn normalize_decimal(field: &RecordField<'_>, index: usize, output: &mut Vec<String>) {
    let Some((precision, scale)) = field
        .decimal
        .filter(|_| field.scalar == Some("decimal") && field.element == "crate::support::Decimal")
    else {
        return;
    };
    let member = field.identifier;
    let normalize = format!("normalize_decimal_{index}");
    output.push(format!("        let {normalize} = |value: String| {{"));
    output.push(format!(
        "            crate::support::decimal_normalize(&value, {precision}usize, {scale}usize).ok_or_else(|| {{"
    ));
    let args = [
        rust_string(field.text("identity")),
        rust_string("decimal"),
        rust_string(field.text("name")),
        rust_string("the declared decimal policy"),
        "&value".to_owned(),
    ];
    output.extend(call(
        "                ",
        "crate::support::ValidationError::with_input",
        &args,
        "",
    ));
    output.push("            })".to_owned());
    output.push("        };".to_owned());

    let normalizer = if field.nullable && !field.collection {
        let nullable = format!("normalize_nullable_decimal_{index}");
        output.push(format!("        let {nullable} = |value| match value {{"));
        output.push(
            "            crate::support::Nullable::Null => Ok(crate::support::Nullable::Null),"
                .to_owned(),
        );
        output.push("            crate::support::Nullable::Value(value) => {".to_owned());
        output.push(format!(
            "                {normalize}(value).map(crate::support::Nullable::Value)"
        ));
        output.push("            }".to_owned());
        output.push("        };".to_owned());
        nullable
    } else {
        normalize
    };

    if field.collection {
        if field.nullable {
            let pattern = if field.optional {
                "Some(crate::support::Nullable::Value(items))"
            } else {
                "crate::support::Nullable::Value(items)"
            };
            output.push(format!("        let {member} = match {member} {{"));
            output.push(format!("            {pattern} => {{"));
            output.push("                let items = items".to_owned());
            output.push("                    .into_iter()".to_owned());
            output.push(format!("                    .map({normalizer})"));
            output.push("                    .collect::<Result<Vec<_>, _>>()?;".to_owned());
            output.push(format!("                {pattern}"));
            output.push("            }".to_owned());
            output.push("            other => other,".to_owned());
            output.push("        };".to_owned());
        } else if field.optional {
            output.push(format!("        let {member} = match {member} {{"));
            output.push("            Some(items) => Some(".to_owned());
            output.push("                items".to_owned());
            output.push("                    .into_iter()".to_owned());
            output.push(format!("                    .map({normalizer})"));
            output.push("                    .collect::<Result<Vec<_>, _>>()?,".to_owned());
            output.push("            ),".to_owned());
            output.push("            None => None,".to_owned());
            output.push("        };".to_owned());
        } else {
            output.push(format!("        let {member} = {member}"));
            output.push("            .into_iter()".to_owned());
            output.push(format!("            .map({normalizer})"));
            output.push("            .collect::<Result<Vec<_>, _>>()?;".to_owned());
        }
    } else if field.optional {
        output.push(format!(
            "        let {member} = {member}.map({normalizer}).transpose()?;"
        ));
    } else {
        output.push(format!("        let {member} = {normalizer}({member})?;"));
    }
}
