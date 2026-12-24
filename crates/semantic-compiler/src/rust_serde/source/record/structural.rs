//! Rendering the subsets check of `try_new` and the receiver frame checks.

use super::RecordField;
use crate::enforcement::{FRAME_VIOLATION, SUBSET_VIOLATION};
use crate::rust_serde::literals::{call, if_header, rust_string, width};
use ix_trace_rs::implements;

const MAX_WIDTH: usize = 100;
/// The width past which rustfmt splits a chain of several calls.
const CHAIN_WIDTH: usize = 60;

/// One receiver frame check: the generated function, the operation it checks
/// and the identities of the fields it compares.
pub(crate) struct FrameCheck {
    /// The name of the generated function.
    pub function: String,
    /// The semantic identity of the operation.
    pub identity: String,
    /// The authored operation name.
    pub operation: String,
    /// The identities of the fields the check compares, in effective order.
    pub fields: Vec<String>,
}

/// A method chain, split one call per line when the line does not fit or the
/// chain of several calls is wider than rustfmt keeps on one line.
fn chain(indent: &str, head: &str, base: &str, calls: &[&str], tail: &str) -> Vec<String> {
    let inline = format!("{indent}{head}{base}{}{tail}", calls.concat());
    let chain_width = width(&format!("{base}{}", calls.concat()));
    if width(&inline) <= MAX_WIDTH && (calls.len() < 2 || chain_width <= CHAIN_WIDTH) {
        return vec![inline];
    }
    let mut lines = vec![format!("{indent}{head}{base}")];
    lines.extend(calls.iter().map(|call| format!("{indent}    {call}")));
    if let Some(last) = lines.last_mut() {
        last.push_str(tail);
    }
    lines
}

/// The base expression and calls that yield every element of a field by
/// reference, read from `owner` when the field is a member of a value.
fn element_calls(field: &RecordField<'_>, owner: Option<&str>) -> (String, Vec<&'static str>) {
    let place = match owner {
        Some(owner) => format!("{owner}.{}", field.identifier),
        None => field.identifier.to_owned(),
    };
    match (field.collection, field.optional) {
        (true, true) if field.nullable => (
            place,
            vec![
                ".iter()",
                ".filter_map(crate::support::Nullable::value)",
                ".flatten()",
            ],
        ),
        (true, false) if field.nullable => (place, vec![".value()", ".into_iter()", ".flatten()"]),
        (true, true) => (place, vec![".iter()", ".flatten()"]),
        (true, false) | (false, true) => (place, vec![".iter()"]),
        (false, false) => (format!("std::iter::once(&{place})"), Vec::new()),
    }
}

fn decimal_tail(field: &RecordField<'_>) -> &'static str {
    if field.element == "crate::support::Decimal" {
        ".as_str()"
    } else {
        ".get().as_str()"
    }
}

fn is_decimal(field: &RecordField<'_>) -> bool {
    field.scalar == Some("decimal")
}

/// The integer a reference to an element holds, widened to `i128`.
fn widened(field: &RecordField<'_>, element: &str) -> String {
    let value = format!("*{element}{}", ".get()".repeat(field.wrapper_depth));
    if field.primitive == Some("i128") {
        value
    } else {
        format!("i128::from({value})")
    }
}

/// Renders the refusal of a subsets violation inside a `try_new` loop body.
fn violation(
    subsetting: &RecordField<'_>,
    subsetted: &RecordField<'_>,
    indent: &str,
) -> Vec<String> {
    let name = subsetting.text("name");
    let path = if subsetting.collection {
        format!("&format!(\"{{}}.{{at}}\", {})", rust_string(name))
    } else {
        rust_string(name)
    };
    call(
        indent,
        "return Err(crate::support::ValidationError::new",
        &[
            rust_string(subsetting.text("identity")),
            rust_string(SUBSET_VIOLATION),
            path,
            rust_string(subsetted.text("name")),
        ],
        ");",
    )
}

/// Renders the check that every element of `subsetting` equals an
/// element of `subsetted`, in the scope of `try_new` where both are values.
#[implements(
    "FR-156-AC-1",
    "FR-156-AC-2",
    "FR-156-AC-5",
    "FR-156-AC-6",
    "FR-156-AC-31"
)]
pub(super) fn subset(
    subsetting: &RecordField<'_>,
    subsetted: &RecordField<'_>,
    output: &mut Vec<String>,
) {
    let (base, calls) = element_calls(subsetting, None);
    let mut calls: Vec<&str> = calls;
    let binding = if subsetting.collection {
        calls.push(".enumerate()");
        "(at, item)"
    } else {
        "item"
    };
    let mut header = chain("        ", &format!("for {binding} in "), &base, &calls, "");
    if header.len() == 1 {
        header[0].push_str(" {");
        output.extend(header);
    } else {
        output.extend(header);
        output.push("        {".to_owned());
    }
    if subsetting.nullable && !subsetting.collection {
        output.extend([
            "            let Some(item) = item.value() else {".to_owned(),
            "                continue;".to_owned(),
            "            };".to_owned(),
        ]);
    }
    let (held, mut held_calls) = element_calls(subsetted, None);
    if subsetted.nullable && !subsetted.collection {
        held_calls.push(".filter_map(crate::support::Nullable::value)");
    }
    output.extend(chain(
        "            ",
        "let mut held = ",
        &held,
        &held_calls,
        ";",
    ));
    if is_decimal(subsetting) {
        let tail = decimal_tail(subsetting);
        output.extend([
            "            if !held.any(|other| {".to_owned(),
            "                matches!(".to_owned(),
            format!("                    crate::support::decimal_cmp(other{tail}, item{tail}),"),
            "                    Some(std::cmp::Ordering::Equal)".to_owned(),
            "                )".to_owned(),
            "            }) {".to_owned(),
        ]);
    } else if subsetting.scalar == Some("integer") && subsetting.element != subsetted.element {
        // Each member's bounds choose its integer type.
        output.push(format!(
            "            if !held.any(|other| {} == {}) {{",
            widened(subsetted, "other"),
            widened(subsetting, "item")
        ));
    } else {
        output.push("            if !held.any(|other| other == item) {".to_owned());
    }
    output.extend(violation(subsetting, subsetted, "                "));
    output.extend(["            }".to_owned(), "        }".to_owned()]);
}

/// The Rust expression, over `before` and `after`, that is true where the
/// field's value changed.
fn changed(field: &RecordField<'_>) -> String {
    let identifier = field.identifier;
    if is_decimal(field) {
        let tail = decimal_tail(field);
        let value = if field.nullable && !field.collection {
            format!(".map(|value| value.value().map(|value| value{tail}))")
        } else {
            format!(".map(|value| Some(value{tail}))")
        };
        let side = |owner: &str| {
            let (base, calls) = element_calls(field, Some(owner));
            format!("{base}{}{value}", calls.concat())
        };
        let elements = format!("!same_decimals({}, {})", side("before"), side("after"));
        let state = |owner: &str| {
            let place = format!("{owner}.{identifier}");
            match (field.optional, field.nullable) {
                (true, true) => Some(format!(
                    "{place}.as_ref().map(crate::support::Nullable::is_null)"
                )),
                (true, false) => Some(format!("{place}.is_some()")),
                (false, true) => Some(format!("{place}.is_null()")),
                (false, false) => None,
            }
        };
        return match field.collection.then(|| state("before")).flatten() {
            Some(before) => format!("{before} != {} || {elements}", state("after").unwrap()),
            None => elements,
        };
    }
    format!("before.{identifier} != after.{identifier}")
}

/// Renders one frame check as a method of the record.
#[implements("FR-156-AC-17", "FR-156-AC-18")]
pub(super) fn frame(
    model_fields: &[RecordField<'_>],
    check: &FrameCheck,
    output: &mut Vec<String>,
) {
    output.push(format!(
        "    /// Refuses a change to a field the frame of \x60{}\x60 does not grant.",
        check.operation
    ));
    let compared: Vec<&RecordField<'_>> = check
        .fields
        .iter()
        .filter_map(|identity| {
            model_fields
                .iter()
                .find(|field| field.text("identity") == identity)
        })
        .collect();
    let (before, after) = if compared.is_empty() {
        ("_before", "_after")
    } else {
        ("before", "after")
    };
    output.extend(call(
        "    ",
        &format!("pub fn {}", check.function),
        &[format!("{before}: &Self"), format!("{after}: &Self")],
        " -> Result<(), crate::support::ValidationError> {",
    ));
    for field in compared {
        output.extend(if_header("        ", 8, &changed(field)));
        output.extend(call(
            "            ",
            "return Err(crate::support::ValidationError::new",
            &[
                rust_string(&check.identity),
                rust_string(FRAME_VIOLATION),
                rust_string(field.text("name")),
                rust_string(&check.operation),
            ],
            ");",
        ));
        output.push("        }".to_owned());
    }
    output.push("        Ok(())".to_owned());
    output.push("    }".to_owned());
}

/// Whether a frame check compares a decimal field, which needs the helper.
pub(super) fn needs_decimal_helper(
    model_fields: &[RecordField<'_>],
    frames: &[FrameCheck],
) -> bool {
    frames.iter().any(|check| {
        check.fields.iter().any(|identity| {
            model_fields
                .iter()
                .any(|field| field.text("identity") == identity && is_decimal(field))
        })
    })
}

/// The private helper a frame check over decimal fields calls: two element
/// sequences are the same when they have one length and pairwise equal values.
pub(super) fn decimal_helper(output: &mut Vec<String>) {
    for line in [
        "/// Whether two decimal element sequences hold equal values, a null equal to a null.",
        "fn same_decimals<'a>(",
        "    before: impl Iterator<Item = Option<&'a str>>,",
        "    after: impl Iterator<Item = Option<&'a str>>,",
        ") -> bool {",
        "    let (mut before, mut after) = (before, after);",
        "    loop {",
        "        match (before.next(), after.next()) {",
        "            (None, None) => return true,",
        "            (Some(None), Some(None)) => {}",
        "            (Some(Some(left)), Some(Some(right))) => {",
        "                let equal = crate::support::decimal_cmp(left, right);",
        "                if equal != Some(std::cmp::Ordering::Equal) {",
        "                    return false;",
        "                }",
        "            }",
        "            _ => return false,",
        "        }",
        "    }",
        "}",
        "",
    ] {
        output.push(line.to_owned());
    }
}
