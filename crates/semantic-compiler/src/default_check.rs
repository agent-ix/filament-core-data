//! The generation-time check of every declared default.
//!
//! A semantic default is a value the reader admits as an instance of nothing in
//! particular: the reader does not test it against the member's spelling or the
//! constraints on the member's type. Each target would then fill it, refuse it
//! or fail on it in its own way, so one check decides it for all of them. A
//! default that does not read as its member's type, or that breaks a constraint
//! that applies to the member, raises the blocking
//! `agent-ix.rust-backend.UNREPRESENTABLE_DEFAULT_VALUE` at the default, and no
//! target writes a file.

use crate::enforcement::Subjects;
use crate::rust_serde::constraints::{lower, Bound, Check};
use crate::rust_serde::patterns::{Instruction, Pattern};
use agent_ix_semantic_ir::diag::{Located, Severity};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::rules::is_canonical_integer;
use ix_trace_rs::implements;
use std::collections::{BTreeMap, BTreeSet};

const CODE: &str = "agent-ix.rust-backend.UNREPRESENTABLE_DEFAULT_VALUE";
const NATIVE: &str = "ix://filament/native/";
/// The largest integer a JSON number and a TypeScript number hold exactly.
const SAFE: i128 = 9_007_199_254_740_991;

fn text<'a>(node: &'a Json, key: &str) -> &'a str {
    node.get(key).and_then(Json::as_str).unwrap_or_default()
}

fn list<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    node.get(key).and_then(Json::as_array).unwrap_or_default()
}

fn native(identity: &str) -> Option<&'static str> {
    Some(match identity.strip_prefix(NATIVE)? {
        "UUID" => "uuid",
        "Boolean" => "boolean",
        "Integer" => "integer",
        "Decimal" => "decimal",
        "Float32" => "float32",
        "Float64" => "float64",
        "String" => "string",
        "Timestamp" => "datetime",
        "Duration" => "duration",
        "Bytes" => "bytes",
        "JsonObject" => "any",
        _ => return None,
    })
}

/// What a member's type reads as: a scalar, an enumeration's members, or
/// something the check leaves to the targets.
enum Shape<'a> {
    Scalar(&'a str),
    Enumeration(Vec<&'a str>),
    /// A named sequence, map or record, whose default the targets read differently.
    Composite,
    Unchecked,
}

fn octets_canonical(text: &str) -> bool {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return false;
    }
    let groups = bytes.chunks(4).count();
    bytes.chunks(4).enumerate().all(|(at, group)| {
        let padding = group.iter().rev().take_while(|byte| **byte == b'=').count();
        let last = at + 1 == groups;
        let body = &group[..4 - padding.min(4)];
        (padding == 0 || (last && padding <= 2))
            && body.iter().all(|byte| ALPHABET.contains(byte))
            && match padding {
                1 => ALPHABET.iter().position(|s| s == &group[2]).unwrap_or(1) % 4 == 0,
                2 => ALPHABET.iter().position(|s| s == &group[1]).unwrap_or(1) % 16 == 0,
                _ => true,
            }
    })
}

fn uuid(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(at, byte)| {
            if matches!(at, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

fn components(text: &str, designators: &[u8]) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut at = 0;
    let mut next = 0;
    let mut count = 0;
    while at < bytes.len() {
        let start = at;
        while at < bytes.len() && bytes[at].is_ascii_digit() {
            at += 1;
        }
        if at == start {
            return None;
        }
        if at < bytes.len() && bytes[at] == b'.' {
            at += 1;
            let fraction = at;
            while at < bytes.len() && bytes[at].is_ascii_digit() {
                at += 1;
            }
            if at == fraction {
                return None;
            }
        }
        let designator = *bytes.get(at)?;
        let position = designators.iter().position(|one| *one == designator)?;
        if position < next {
            return None;
        }
        next = position + 1;
        count += 1;
        at += 1;
    }
    Some(count)
}

fn duration(text: &str) -> bool {
    let Some(rest) = text.strip_prefix('P') else {
        return false;
    };
    let (date, time) = match rest.split_once('T') {
        Some((date, time)) => (date, Some(time)),
        None => (rest, None),
    };
    let Some(mut count) = components(date, b"YMWD") else {
        return false;
    };
    if let Some(time) = time {
        match components(time, b"HMS") {
            Some(more) if !time.is_empty() => count += more,
            _ => return false,
        }
    }
    count > 0
}

/// Whether the pattern's lowered program accepts some part of `subject`.
fn matches(program: &[Instruction], subject: &str) -> bool {
    let units: Vec<u16> = subject.encode_utf16().collect();
    let mut seen = BTreeSet::new();
    let mut stack: Vec<(usize, usize)> = (0..=units.len()).rev().map(|at| (0, at)).collect();
    while let Some((counter, at)) = stack.pop() {
        if !seen.insert((counter, at)) {
            continue;
        }
        match program.get(counter) {
            Some(Instruction::Match) => return true,
            Some(Instruction::Char(unit)) => {
                if units.get(at) == Some(unit) {
                    stack.push((counter + 1, at + 1));
                }
            }
            Some(Instruction::Any) => {
                if units
                    .get(at)
                    .is_some_and(|unit| !matches!(unit, 0x0a | 0x0d | 0x2028 | 0x2029))
                {
                    stack.push((counter + 1, at + 1));
                }
            }
            Some(Instruction::Class { negated, ranges }) => {
                if let Some(unit) = units.get(at) {
                    let inside = ranges.iter().any(|(low, high)| low <= unit && unit <= high);
                    if inside != *negated {
                        stack.push((counter + 1, at + 1));
                    }
                }
            }
            Some(Instruction::Bol) => {
                if at == 0 {
                    stack.push((counter + 1, at));
                }
            }
            Some(Instruction::Eol) => {
                if at == units.len() {
                    stack.push((counter + 1, at));
                }
            }
            Some(Instruction::Split(first, second)) => {
                stack.push((*second, at));
                stack.push((*first, at));
            }
            Some(Instruction::Jump(target)) => stack.push((*target, at)),
            None => {}
        }
    }
    false
}

/// Whether two of the items are the same value, a decimal by its numeric value.
fn repeats(shape: &Shape<'_>, items: &[&Json]) -> bool {
    let decimal = matches!(shape, Shape::Scalar("decimal"));
    let same = |left: &Json, right: &Json| {
        if decimal {
            if let (Some(left), Some(right)) = (
                left.as_str().and_then(decimal_parts),
                right.as_str().and_then(decimal_parts),
            ) {
                return left == right;
            }
        }
        left == right
    };
    items
        .iter()
        .enumerate()
        .any(|(at, left)| items[at + 1..].iter().any(|right| same(left, right)))
}

/// A decimal's sign, integer digits without leading zeros and fraction digits
/// without trailing zeros, when its text is a plain decimal.
fn decimal_parts(text: &str) -> Option<(bool, String, String)> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (whole, fraction) = rest.split_once('.').unwrap_or((rest, ""));
    let plain = |digits: &str| digits.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty()
        || !plain(whole)
        || !plain(fraction)
        || (rest.contains('.') && fraction.is_empty())
    {
        return None;
    }
    let whole = whole.trim_start_matches('0').to_owned();
    let fraction = fraction.trim_end_matches('0').to_owned();
    let zero = whole.is_empty() && fraction.is_empty();
    Some((negative && !zero, whole, fraction))
}

/// Orders two decimals exactly, by sign, integer length, then digits.
fn compare_decimals(
    left: &(bool, String, String),
    right: &(bool, String, String),
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let magnitude = |one: &(bool, String, String), other: &(bool, String, String)| {
        one.1
            .len()
            .cmp(&other.1.len())
            .then_with(|| one.1.cmp(&other.1))
            .then_with(|| one.2.cmp(&other.2))
    };
    match (left.0, right.0) {
        (false, true) => Ordering::Greater,
        (true, false) => Ordering::Less,
        (false, false) => magnitude(left, right),
        (true, true) => magnitude(right, left),
    }
}

fn ordered(operator: Bound, order: std::cmp::Ordering) -> bool {
    use std::cmp::Ordering::{Greater, Less};
    match operator {
        Bound::Min => order != Less,
        Bound::Max => order != Greater,
        Bound::ExclusiveMin => order == Greater,
        Bound::ExclusiveMax => order == Less,
    }
}

fn integer_of(value: &Json) -> Option<i128> {
    match value.as_str() {
        Some(digits) if is_canonical_integer(digits) => digits.parse().ok(),
        Some(_) => None,
        None => value.as_i64().map(i128::from),
    }
}

/// Why one value is not a default of the scalar under the constraints, if so.
fn scalar_defect(scalar: &str, value: &Json, checks: &[Check<'_>], wide: bool) -> Option<String> {
    let not = |what: &str| Some(format!("is not {what}"));
    match scalar {
        "boolean" => {
            if value.as_bool().is_none() {
                return not("a boolean");
            }
        }
        "string" => {
            if value.as_str().is_none() {
                return not("a string");
            }
        }
        "integer" => {
            let Some(number) = integer_of(value) else {
                return not("an integer");
            };
            if !wide && number.abs() > SAFE {
                return Some(
                    "is outside the safe integer range, which a TypeScript number cannot hold exactly"
                        .to_owned(),
                );
            }
        }
        "decimal" => {
            let Some(digits) = value.as_str() else {
                return not("a decimal string");
            };
            if decimal_parts(digits).is_none() {
                return not("a decimal string");
            }
        }
        "number" | "float32" | "float64" => {
            if !value.as_f64().is_some_and(f64::is_finite) {
                return not("a finite number");
            }
        }
        "datetime" => {
            if !value
                .as_str()
                .is_some_and(|text| crate::rust_serde::constraints::instant(text, true).is_some())
            {
                return not("an RFC 3339 date-time");
            }
        }
        "date" => {
            if !value
                .as_str()
                .is_some_and(|text| crate::rust_serde::constraints::instant(text, false).is_some())
            {
                return not("an RFC 3339 full-date");
            }
        }
        "duration" => {
            if !value.as_str().is_some_and(duration) {
                return not("an ISO 8601 duration");
            }
        }
        "uuid" => {
            if !value.as_str().is_some_and(uuid) {
                return not("an 8-4-4-4-12 UUID");
            }
        }
        "bytes" => {
            if !value.as_str().is_some_and(octets_canonical) {
                return not("canonical padded base64");
            }
        }
        _ => return None,
    }
    for check in checks {
        let broken = match (check, scalar) {
            (Check::Integer(operator, bound), "integer") => {
                match (
                    integer_of(value),
                    integer_of(&Json::Str((*bound).to_owned())),
                ) {
                    (Some(number), Some(limit)) => !ordered(*operator, number.cmp(&limit)),
                    _ => false,
                }
            }
            (Check::Number(operator, limit), _) => value
                .as_f64()
                .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
                .is_some_and(|number| {
                    number
                        .partial_cmp(limit)
                        .is_some_and(|order| !ordered(*operator, order))
                }),
            (Check::Decimal(operator, limit), _) => {
                match (value.as_str().and_then(decimal_parts), decimal_parts(limit)) {
                    (Some(number), Some(limit)) => {
                        !ordered(*operator, compare_decimals(&number, &limit))
                    }
                    _ => false,
                }
            }
            (Check::Instant(operator, _, limit), _) => value
                .as_str()
                .and_then(|text| {
                    crate::rust_serde::constraints::instant(text, scalar == "datetime")
                })
                .is_some_and(|instant| !ordered(*operator, instant.cmp(limit))),
            (Check::Length(minimum, length), _) => value.as_str().is_some_and(|text| {
                let count = if scalar == "bytes" {
                    text.trim_end_matches('=').len() * 3 / 4
                } else {
                    text.chars().count()
                };
                let count = u64::try_from(count).unwrap_or(u64::MAX);
                if *minimum {
                    count < *length
                } else {
                    count > *length
                }
            }),
            (Check::Pattern(_, Pattern::Program(program)), _) => {
                value.as_str().is_some_and(|text| !matches(program, text))
            }
            (Check::EnumValues(values), _) => !values.iter().any(|member| {
                member == value
                    || member
                        .as_str()
                        .zip(value.as_str())
                        .is_some_and(|(left, right)| {
                            left.parse::<f64>()
                                .ok()
                                .zip(right.parse::<f64>().ok())
                                .is_some_and(|(left, right)| left == right)
                        })
                    || member
                        .as_f64()
                        .zip(integer_of(value).map(|n| n as f64))
                        .is_some_and(|(left, right)| left == right)
            }),
            (Check::NotEnumValues(values), _) => values.iter().all(|member| {
                !(member == value
                    || member
                        .as_str()
                        .zip(value.as_str())
                        .is_some_and(|(left, right)| {
                            left.parse::<f64>()
                                .ok()
                                .zip(right.parse::<f64>().ok())
                                .is_some_and(|(left, right)| left == right)
                        })
                    || member
                        .as_f64()
                        .zip(integer_of(value).map(|n| n as f64))
                        .is_some_and(|(left, right)| left == right))
            }),
            (Check::Nonempty, _) => value.as_str().is_some_and(str::is_empty),
            _ => false,
        };
        if broken {
            return Some("breaks a constraint on its member".to_owned());
        }
    }
    None
}

/// The defaults no target can read as their member's type, each at its pointer.
#[implements("FR-100-AC-27")]
pub(crate) fn refused(ir: &Json, subjects: &Subjects<'_>) -> Vec<Located> {
    let types: BTreeMap<&str, &Json> = list(ir, "types")
        .iter()
        .map(|node| (text(node, "identity"), node))
        .collect();
    let mut found = Vec::new();
    for (position, node) in list(ir, "types").iter().enumerate() {
        for (at, field) in list(node, "fields").iter().enumerate() {
            if text(field, "defaultKind") != "semantic" || !field.has("defaultValue") {
                continue;
            }
            let mut entries: Vec<&Json> = list(field, "constraints").iter().collect();
            let mut shape = Shape::Unchecked;
            let mut seen = BTreeSet::new();
            let mut current = text(field, "typeRef");
            let mut kind = "scalar";
            while seen.insert(current) {
                entries.extend(subjects.of(current));
                if let Some(scalar) = native(current) {
                    shape = Shape::Scalar(scalar);
                    break;
                }
                let Some(definition) = types.get(current) else {
                    break;
                };
                match text(definition, "kind") {
                    "alias" | "reference" => current = text(definition, "target"),
                    "scalar" => {
                        shape = Shape::Scalar(text(definition, "scalar"));
                        break;
                    }
                    "enum" | "enumeration" => {
                        shape = Shape::Enumeration(
                            list(definition, "variants")
                                .iter()
                                .map(|variant| text(variant, "name"))
                                .collect(),
                        );
                        kind = "enum";
                        break;
                    }
                    "sequence" | "map" | "record" => {
                        shape = Shape::Composite;
                        break;
                    }
                    _ => break,
                }
            }
            let scalar = match &shape {
                Shape::Scalar(scalar) => Some(*scalar),
                _ => None,
            };
            let checks: Vec<Check<'_>> = entries
                .iter()
                .filter_map(|entry| lower(entry, kind, scalar).ok())
                .collect();
            let wide = entries.iter().any(|entry| {
                matches!(
                    text(entry, "keyword"),
                    "min" | "max" | "exclusiveMin" | "exclusiveMax"
                ) && integer_of(
                    entry
                        .get("operands")
                        .and_then(|o| o.get("value"))
                        .unwrap_or(&Json::Null),
                )
                .is_some_and(|bound| bound.abs() > SAFE)
            });
            let multiplicity = field.get("multiplicity");
            let upper = multiplicity
                .and_then(|bounds| bounds.get("upper"))
                .and_then(Json::as_i64);
            let collection = upper.is_none_or(|upper| upper > 1);
            let nullable = field.get("nullable").and_then(Json::as_bool) == Some(true);
            let value = &field.get("defaultValue").cloned().unwrap_or(Json::Null);
            let mut defect = None;
            let unchecked = scalar == Some("string")
                && entries.iter().any(|entry| {
                    text(entry, "keyword") == "pattern"
                        && !matches!(
                            lower(entry, kind, scalar),
                            Ok(Check::Pattern(_, Pattern::Program(_)))
                        )
                });
            if matches!(value, Json::Null) && nullable {
                continue;
            }
            let elements: Vec<&Json> = if collection {
                match value.as_array() {
                    Some(items) => {
                        let lower_bound = multiplicity
                            .and_then(|bounds| bounds.get("lower"))
                            .and_then(Json::as_i64)
                            .unwrap_or(0);
                        let count = i64::try_from(items.len()).unwrap_or(i64::MAX);
                        if count < lower_bound || upper.is_some_and(|upper| count > upper) {
                            defect = Some("is outside the member's multiplicity".to_owned());
                        }
                        items.iter().collect()
                    }
                    None => {
                        defect = Some("is not an array".to_owned());
                        Vec::new()
                    }
                }
            } else {
                vec![value]
            };
            let unique = multiplicity
                .and_then(|bounds| bounds.get("unique"))
                .and_then(Json::as_bool)
                == Some(true);
            if defect.is_none() && collection && unique && repeats(&shape, &elements) {
                defect = Some("repeats an item of a collection that states unique".to_owned());
            }
            if defect.is_none() {
                for element in elements {
                    defect = match &shape {
                        Shape::Scalar(scalar) => scalar_defect(scalar, element, &checks, wide),
                        Shape::Enumeration(names) => match element.as_str() {
                            Some(name) if names.contains(&name) => None,
                            _ => Some("names no member of its enumeration".to_owned()),
                        },
                        Shape::Composite => {
                            (!matches!(element, Json::Null)).then(|| {
                                "is typed by a named sequence, map or record, which no target reads alike"
                                    .to_owned()
                            })
                        }
                        Shape::Unchecked => None,
                    };
                    if defect.is_some() {
                        break;
                    }
                }
            }
            if defect.is_none() && unchecked {
                defect = Some(
                    "meets a pattern the generator cannot evaluate, so it cannot be checked"
                        .to_owned(),
                );
            }
            if let Some(reason) = defect {
                let pointer = format!("/ir/types/{position}/fields/{at}/defaultValue");
                found.push(Located {
                    message: format!(
                        "{pointer}: the default of {} {reason}, so no target can fill it",
                        text(field, "identity")
                    ),
                    pointer,
                    code: CODE,
                    severity: Severity::Error,
                    owner: text(node, "identity").to_owned(),
                    blocking: true,
                    locus: None,
                });
            }
        }
    }
    found
}
