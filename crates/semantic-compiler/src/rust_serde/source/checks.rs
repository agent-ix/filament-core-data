//! Source for lowered constraint constants and executable checks.

use crate::rust_serde::constraints::{Bound, Check};
use crate::rust_serde::identity::metadata_json;
use crate::rust_serde::literals::{
    broken_call, call, const_item, if_header, rust_string, width, Literal,
};
use crate::rust_serde::patterns::Pattern;
use crate::rust_serde::support::instruction_literal;
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::number::ecma_number_to_string;
use ix_trace_rs::implements;

/// The authored diagnostic identity and lowered operand.
pub struct Constraint<'a> {
    /// The authored constraint's semantic identity.
    pub identity: &'a str,
    /// The authored constraint keyword.
    pub keyword: &'a str,
    /// The validated operand ready to render.
    pub check: Check<'a>,
}

/// Parts of the generated model that determine how a check reads its subject.
pub struct Subject<'a> {
    pub constant: &'a str,
    pub scalar: Option<&'a str>,
    pub inner: &'a str,
    pub value: &'a str,
    pub item_type: Option<&'a str>,
    pub item_scalar: Option<&'a str>,
    pub wrapper_depth: usize,
}

fn float_literal(value: f64, ty: &str) -> String {
    let literal = ecma_number_to_string(value);
    // An exponent already makes a Rust float token. Appending ".0" after it
    // would produce invalid Rust even when the represented value is integral.
    if value.fract() == 0.0 && !literal.contains('e') {
        format!("{literal}.0{ty}")
    } else {
        format!("{literal}{ty}")
    }
}

impl Subject<'_> {
    fn primitive(&self) -> &'static str {
        if self.inner.ends_with("i128") {
            "i128"
        } else if self.inner.ends_with("u64") {
            "u64"
        } else {
            "i64"
        }
    }

    fn float(&self) -> &'static str {
        if self.scalar == Some("float32") || self.inner.ends_with("f32") {
            "f32"
        } else {
            "f64"
        }
    }

    fn endpoints(&self) -> (i128, i128) {
        match self.primitive() {
            "i128" => (i128::MIN, i128::MAX),
            "u64" => (0, i128::from(u64::MAX)),
            _ => (i128::from(i64::MIN), i128::from(i64::MAX)),
        }
    }
}

pub enum BoundDisposition {
    Check,
    Outside,
    Redundant,
}

pub fn integer_disposition(
    subject: &Subject<'_>,
    operator: Bound,
    value: i128,
) -> BoundDisposition {
    use BoundDisposition::{Check, Outside, Redundant};
    let (low, high) = subject.endpoints();
    match operator {
        Bound::Min if value <= low => Redundant,
        Bound::ExclusiveMin if value < low => Redundant,
        Bound::Max if value >= high => Redundant,
        Bound::ExclusiveMax if value > high => Redundant,
        Bound::Min if value > high => Outside,
        Bound::ExclusiveMin if value >= high => Outside,
        Bound::Max if value < low => Outside,
        Bound::ExclusiveMax if value <= low => Outside,
        _ => Check,
    }
}

/// The `Ordering` predicate that holds when a value breaks the bound.
fn ordering(bound: Bound) -> &'static str {
    match bound {
        Bound::Min => "is_lt",
        Bound::Max => "is_gt",
        Bound::ExclusiveMin => "is_le",
        Bound::ExclusiveMax => "is_ge",
    }
}

fn comparison(bound: Bound) -> &'static str {
    match bound {
        Bound::Min => "<",
        Bound::Max => ">",
        Bound::ExclusiveMin => "<=",
        Bound::ExclusiveMax => ">=",
    }
}

pub fn failure(
    indent: &str,
    identity: &str,
    keyword: &str,
    operand: &str,
    input: Option<String>,
) -> Vec<String> {
    let mut arguments = vec![
        rust_string(identity),
        rust_string(keyword),
        rust_string(""),
        rust_string(operand),
    ];
    let function = if let Some(input) = input {
        arguments.push(input);
        "return Err(crate::support::ValidationError::with_input"
    } else {
        "return Err(crate::support::ValidationError::new"
    };
    call(indent, function, &arguments, ");")
}

pub fn constants(subject: &Subject<'_>, checks: &[Constraint<'_>]) -> Vec<String> {
    let mut lines = Vec::new();
    for (index, check) in checks.iter().enumerate() {
        match &check.check {
            Check::Pattern(_, Pattern::Program(program)) => {
                let path = "crate::support::MatcherInst";
                let name = format!("{}_PATTERN_{index}", subject.constant);
                let entries = program
                    .iter()
                    .cloned()
                    .map(|op| instruction_literal(path, op))
                    .collect();
                lines.push(format!(
                    "/// The pattern of {}, lowered to a matcher program.",
                    check.identity
                ));
                lines.extend(const_item(
                    "",
                    &name,
                    &format!("&[{path}]"),
                    &Literal::Slice(entries),
                ));
                lines.push(String::new());
            }
            Check::EnumValues(values) | Check::NotEnumValues(values) => {
                let name = format!("{}_ENUM_{index}", subject.constant);
                let ty = match subject.scalar {
                    Some("boolean") => "bool",
                    Some("integer") => subject.primitive(),
                    Some("float32" | "float64" | "number") => subject.float(),
                    _ => "&str",
                };
                let values = values
                    .iter()
                    .map(|value| {
                        let literal = match value {
                            Json::Str(value) if ty != "&str" => format!("{value}{ty}"),
                            Json::Str(value) => rust_string(value),
                            Json::Bool(value) => value.to_string(),
                            number => float_literal(number.as_f64().unwrap_or_default(), ty),
                        };
                        Literal::atom(literal)
                    })
                    .collect();
                lines.push(format!("/// The values {} admits.", check.identity));
                lines.extend(const_item(
                    "",
                    &name,
                    &format!("&[{ty}]"),
                    &Literal::Slice(values),
                ));
                lines.push(String::new());
            }
            _ => {}
        }
    }
    lines
}

fn condition_at(
    indentation: usize,
    check: &Constraint<'_>,
    test: String,
    operand: &str,
    input: Option<String>,
) -> Vec<String> {
    let mut lines = if_header("            ", indentation, &test);
    // The call is laid out at the column it ends up in, and written at the
    // column the caller shifts from.
    let layout = " ".repeat(indentation + 4);
    lines.extend(
        failure(&layout, check.identity, check.keyword, operand, input)
            .into_iter()
            .map(|line| format!("                {}", &line[layout.len()..])),
    );
    lines.push("            }".to_owned());
    lines
}

#[implements("FR-060-AC-3")]
fn matcher_condition(program: &str, expression: &str, indentation: usize) -> Vec<String> {
    let call = format!("if crate::support::matches_pattern({program}, {expression})");
    if indentation + width(&call) <= 100 {
        vec![
            format!("            {call}"),
            "                != crate::support::MatchOutcome::Matched".to_owned(),
        ]
    } else {
        vec![
            "            if crate::support::matches_pattern(".to_owned(),
            format!("                {program},"),
            format!("                {expression},"),
            "            ) != crate::support::MatchOutcome::Matched".to_owned(),
        ]
    }
}

/// How rustfmt lays out `let x = parse(input).ok_or_else(|| { ... })?;`.
enum InstantLayout {
    Inline,
    NextLine,
    Chain,
    ChainHugging,
    NextLineChain,
    NextLineChainHugging,
    ArgsBroken,
}

/// The layout rustfmt chooses for the statement at `column` whose parsing call
/// is `parsed` columns wide. It keeps the chain on one line while the first
/// line is at most 93 columns, moves the call to its own line while that line
/// is at most 90, breaks before `.ok_or_else` up to a call line of 99 columns,
/// moves the call to its own line again, breaking the chain under it, while the
/// call line is under 112, and puts the argument of the call on a line of its
/// own beyond that.
#[implements("FR-060-AC-3")]
fn instant_layout(column: usize, parsed: usize) -> InstantLayout {
    let call_line = column + 16 + parsed;
    if call_line + 16 <= 93 {
        InstantLayout::Inline
    } else if call_line <= 86 {
        InstantLayout::NextLine
    } else if call_line == 97 {
        InstantLayout::ChainHugging
    } else if call_line <= 99 {
        InstantLayout::Chain
    } else if call_line == 109 {
        InstantLayout::NextLineChainHugging
    } else if call_line <= 111 {
        InstantLayout::NextLineChain
    } else {
        InstantLayout::ArgsBroken
    }
}

#[implements("FR-057-AC-1", "FR-060-AC-16")]
pub fn render(
    subject: &Subject<'_>,
    check: &Constraint<'_>,
    index: usize,
    indentation: usize,
) -> Vec<String> {
    let expression = subject.value;
    let mut value = expression
        .strip_prefix('&')
        .unwrap_or_else(|| {
            if subject.wrapper_depth == 0 {
                expression.strip_prefix('*').unwrap_or(expression)
            } else {
                expression
            }
        })
        .to_owned();
    for _ in 0..subject.wrapper_depth {
        value = format!("({value}).get()");
    }
    let owned = if subject.wrapper_depth > 0 {
        format!("*{value}")
    } else if expression == "value" || expression.starts_with('*') {
        expression.to_owned()
    } else if let Some(unborrowed) = expression.strip_prefix('&') {
        unborrowed.to_owned()
    } else {
        format!("*{expression}")
    };
    let string = || format!("{value}.as_str()");
    let condition = |check: &Constraint<'_>, test: String, operand: &str, input: Option<String>| {
        condition_at(indentation, check, test, operand, input)
    };
    match &check.check {
        Check::Integer(operator, limit) => {
            let primitive = subject.primitive();
            match integer_disposition(
                subject,
                *operator,
                limit.parse().expect("admitted integer bound"),
            ) {
                BoundDisposition::Redundant => Vec::new(),
                BoundDisposition::Outside => failure(
                    "                ",
                    check.identity,
                    check.keyword,
                    limit,
                    None,
                ),
                BoundDisposition::Check => condition(
                    check,
                    format!("{owned} {} {limit}{primitive}", comparison(*operator)),
                    limit,
                    None,
                ),
            }
        }
        Check::Number(operator, limit) => {
            let literal = float_literal(*limit, subject.float());
            condition(
                check,
                format!("{owned} {} {literal}", comparison(*operator)),
                &ecma_number_to_string(*limit),
                None,
            )
        }
        Check::Length(true, 0) => Vec::new(),
        Check::Length(minimum, limit) => {
            let op = if *minimum { "<" } else { ">" };
            let bytes = subject.scalar == Some("bytes");
            let violation = match (bytes, minimum, limit) {
                (true, false, 0) => format!("!{value}.as_slice().is_empty()"),
                (true, true, 1) => format!("{value}.as_slice().is_empty()"),
                (true, _, _) => format!("{value}.as_slice().len() {op} {limit}usize"),
                (false, _, _) => format!("{value}.chars().count() {op} {limit}usize"),
            };
            condition(check, violation, &limit.to_string(), (!bytes).then(string))
        }
        Check::Decimal(operator, limit) => {
            let order = match operator {
                Bound::Min => "Less",
                Bound::Max => "Greater",
                Bound::ExclusiveMin => "Less | std::cmp::Ordering::Equal",
                Bound::ExclusiveMax => "Greater | std::cmp::Ordering::Equal",
            };
            let command = format!(
                "crate::support::decimal_cmp({}, {})",
                string(),
                rust_string(limit)
            );
            condition(
                check,
                format!("matches!({command}, Some(std::cmp::Ordering::{order}))"),
                limit,
                Some(string()),
            )
        }
        Check::Instant(operator, literal, limit) => {
            let parser = if subject.scalar == Some("date") {
                "date_instant"
            } else {
                "date_time_instant"
            };
            let parsed = format!("crate::support::{parser}({})", string());
            let layout = instant_layout(indentation, width(&parsed));
            let (mut lines, indent, end) = match layout {
                InstantLayout::Inline => (
                    vec![format!(
                        "            let instant_{index} = {parsed}.ok_or_else(|| {{"
                    )],
                    "                ",
                    "            })?;",
                ),
                InstantLayout::NextLine => (
                    vec![
                        format!("            let instant_{index} ="),
                        format!("                {parsed}.ok_or_else(|| {{"),
                    ],
                    "                    ",
                    "                })?;",
                ),
                InstantLayout::Chain => (
                    vec![
                        format!("            let instant_{index} = {parsed}"),
                        "                .ok_or_else(|| {".to_owned(),
                    ],
                    "                    ",
                    "                })?;",
                ),
                // A call line of exactly 97 columns leaves the closure body at the
                // column of the `.ok_or_else` that opens it.
                InstantLayout::ChainHugging => (
                    vec![
                        format!("            let instant_{index} = {parsed}"),
                        "                .ok_or_else(|| {".to_owned(),
                    ],
                    "                ",
                    "            })?;",
                ),
                InstantLayout::NextLineChain => (
                    vec![
                        format!("            let instant_{index} ="),
                        format!("                {parsed}"),
                        "                    .ok_or_else(|| {".to_owned(),
                    ],
                    "                        ",
                    "                    })?;",
                ),
                // A call line of 112 columns or more leaves no room for the call after
                // the `let`, so the argument takes its own line and the chain
                // continues from the closing bracket.
                InstantLayout::ArgsBroken => {
                    let lines = broken_call(
                        &" ".repeat(indentation),
                        &format!("let instant_{index} = crate::support::{parser}"),
                        &[string()],
                        "",
                    )
                    .into_iter()
                    .map(|line| format!("            {}", &line[indentation..]))
                    .chain(["            .ok_or_else(|| {".to_owned()])
                    .collect();
                    (lines, "                ", "            })?;")
                }
                InstantLayout::NextLineChainHugging => (
                    vec![
                        format!("            let instant_{index} ="),
                        format!("                {parsed}"),
                        "                    .ok_or_else(|| {".to_owned(),
                    ],
                    "                    ",
                    "                })?;",
                ),
            };
            let args = [
                rust_string(check.identity),
                rust_string(check.keyword),
                rust_string(""),
                rust_string(literal),
                string(),
            ];
            let layout = " ".repeat(indent.len() + indentation - 12);
            lines.extend(
                call(
                    &layout,
                    "crate::support::ValidationError::with_input",
                    &args,
                    "",
                )
                .into_iter()
                .map(|line| format!("{indent}{}", &line[layout.len()..])),
            );
            lines.push(end.to_owned());
            let test = if subject.scalar == Some("date") {
                format!(
                    "instant_{index} {} {}i128",
                    comparison(*operator),
                    limit.key
                )
            } else {
                format!(
                    "instant_{index}.cmp_to({}i128, {}).{}()",
                    limit.key,
                    rust_string(&limit.tail),
                    ordering(*operator)
                )
            };
            lines.extend(condition(check, test, literal, Some(string())));
            lines
        }
        Check::Pattern(regex, pattern) => {
            let mut lines = match pattern {
                Pattern::Program(_) => matcher_condition(
                    &format!("{}_PATTERN_{index}", subject.constant),
                    &string(),
                    indentation,
                ),
                Pattern::Proved(validator) => vec![
                    format!(
                        "            if crate::support::{validator}::try_new({value}.to_string())"
                    ),
                    "                .is_err()".to_owned(),
                ],
            };
            lines.push("            {".to_owned());
            lines.extend(failure(
                "                ",
                check.identity,
                check.keyword,
                regex,
                Some(string()),
            ));
            lines.push("            }".to_owned());
            lines
        }
        Check::EnumValues(values) | Check::NotEnumValues(values) => {
            let constant = format!("{}_ENUM_{index}", subject.constant);
            let not_enumeration = matches!(check.check, Check::NotEnumValues(_));
            let test = match subject.scalar {
                Some("decimal") => {
                    let prefix = if not_enumeration { "" } else { "!" };
                    format!("{prefix}{constant}.iter().any(|member| matches!(crate::support::decimal_cmp({}, member), Some(std::cmp::Ordering::Equal)))", string())
                }
                Some("bytes") => {
                    let prefix = if not_enumeration { "" } else { "!" };
                    format!("{prefix}{constant}.contains(&{value}.to_base64().as_str())")
                }
                Some("integer" | "number" | "float32" | "float64" | "boolean") => {
                    let borrowed = owned
                        .strip_prefix('*')
                        .map_or_else(|| format!("&{owned}"), str::to_owned);
                    let prefix = if not_enumeration { "" } else { "!" };
                    format!("{prefix}{constant}.contains({borrowed})")
                }
                _ => {
                    let prefix = if not_enumeration { "" } else { "!" };
                    format!("{prefix}{constant}.contains(&{})", string())
                }
            };
            let values = values
                .iter()
                .map(metadata_json)
                .collect::<Vec<_>>()
                .join(",");
            let operand = format!("[{values}]");
            condition(check, test, &operand, None)
        }
        Check::Nonempty => condition(
            check,
            format!("{value}.is_empty()"),
            "a non-empty value",
            None,
        ),
        Check::Unique => {
            let left = format!("{value}[left]");
            let right = format!("{value}[right]");
            let equals = if subject.item_scalar == Some("decimal") {
                let method = if subject.item_type == Some("crate::support::Decimal") {
                    ".as_str()"
                } else {
                    ".get().as_str()"
                };
                format!("matches!(crate::support::decimal_cmp({left}{method}, {right}{method}), Some(std::cmp::Ordering::Equal))")
            } else {
                format!("{left} == {right}")
            };
            let mut lines = vec![
                format!("            for left in 0..{value}.len() {{"),
                format!("                for right in (left + 1)..{value}.len() {{"),
            ];
            lines.extend(if_header("                    ", indentation + 8, &equals));
            lines.extend(failure(
                "                        ",
                check.identity,
                check.keyword,
                "pairwise distinct items",
                None,
            ));
            lines.extend(
                [
                    "                    }",
                    "                }",
                    "            }",
                ]
                .into_iter()
                .map(str::to_owned),
            );
            lines
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{matcher_condition, render, Check, Constraint, Subject};
    use ix_trace_rs::trace;

    #[trace("FR-060-AC-16", "TC-1941")]
    #[test]
    fn byte_bounds_distinguish_empty_nonempty_and_larger_limits() {
        let subject = Subject {
            constant: "PAYLOAD",
            scalar: Some("bytes"),
            inner: "crate::support::Bytes",
            value: "value",
            item_type: None,
            item_scalar: None,
            wrapper_depth: 0,
        };
        let bound = |minimum, limit| {
            let constraint = Constraint {
                identity: "ix://example/constraint",
                keyword: if minimum { "minLength" } else { "maxLength" },
                check: Check::Length(minimum, limit),
            };
            render(&subject, &constraint, 0, 12)
        };
        assert!(bound(true, 0).is_empty());
        for (minimum, limit, predicate) in [
            (true, 1, "value.as_slice().is_empty()"),
            (false, 0, "!value.as_slice().is_empty()"),
            (true, 2, "value.as_slice().len() < 2usize"),
            (false, 1, "value.as_slice().len() > 1usize"),
        ] {
            assert_eq!(
                bound(minimum, limit)[0].trim(),
                format!("if {predicate} {{")
            );
        }
    }

    #[trace("FR-060-AC-3")]
    #[test]
    fn matcher_call_wraps_at_the_rendered_fields_indentation() {
        let cases = [
            (
                "CLAUSE_REF_LANGUAGE_PATTERN_0",
                "(language).get().as_str()",
                8,
                2,
            ),
            (
                "CLAUSE_REF_CLAUSE_ID_PATTERN_0",
                "(clause_id).get().as_str()",
                8,
                4,
            ),
            (
                "CLAUSE_REF_LANGUAGE_PATTERN_0",
                "(language).get().as_str()",
                12,
                4,
            ),
        ];
        for (program, expression, indentation, expected) in cases {
            let lines = matcher_condition(program, expression, indentation);
            assert_eq!(lines.len(), expected);
            if expected == 4 {
                assert_eq!(
                    lines[3],
                    "            ) != crate::support::MatchOutcome::Matched"
                );
            }
        }
    }
}
