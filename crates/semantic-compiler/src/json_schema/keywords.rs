use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::number::ecma_number_to_string;
use agent_ix_semantic_ir::rules::is_canonical_integer;
use agent_ix_semantic_ir::schema::MAX_SAFE_INTEGER;
use ix_trace_rs::implements;

use super::{get, list, object, string, text, Object};
use crate::rust_serde::patterns::{code_point_reading, CodePointReading};

const SAFE: i128 = MAX_SAFE_INTEGER as i128;

pub(super) fn format(name: &str) -> Option<&'static str> {
    match name {
        "agent-ix:date" => Some("date"),
        "agent-ix:date-time" => Some("date-time"),
        _ => None,
    }
}

pub(super) fn native(reference: &str) -> Option<&'static str> {
    let name = reference.strip_prefix(agent_ix_semantic_ir::rules::NATIVE_PREFIX)?;
    Some(match name {
        "UUID" => "uuid",
        "Boolean" => "boolean",
        "Integer" => "integer",
        "Decimal" => "decimal",
        "Float32" => "float32",
        "Float64" => "float64",
        "String" => "string",
        "Timestamp" => "datetime",
        "Date" => "date",
        "Duration" => "duration",
        "Bytes" => "bytes",
        "JsonObject" => "any",
        _ => return None,
    })
}

pub(super) fn scalar(name: &str) -> Option<Object> {
    let shape = |kind| Object::new([("type", string(kind))]);
    Some(match name {
        "boolean" | "string" => shape(name),
        "integer" => integer(std::iter::empty()),
        "number" | "float64" => shape("number"),
        "float32" => Object::new([
            ("type", string("number")),
            ("exclusiveMinimum", number(float_boundary(-f32::MAX, true))),
            ("exclusiveMaximum", number(float_boundary(f32::MAX, false))),
        ]),
        "decimal" => Object::new([
            ("type", string("string")),
            ("pattern", string(r"^-?(0|[1-9][0-9]*)(\.[0-9]+)?$")),
        ]),
        // The Bytes wire form of FR-032: canonical padded base64, matched
        // exactly by the published ECMA-262 pattern. A bound over octets is not
        // yet rendered as a pattern, so a `minLength` or `maxLength` constraint
        // still lands as a character count.
        "bytes" => Object::new([
            ("type", string("string")),
            ("contentEncoding", string("base64")),
            ("pattern", string(BYTES_PATTERN)),
        ]),
        "duration" => Object::new([
            ("type", string("string")),
            ("pattern", string(crate::enforcement::DURATION)),
        ]),
        "date" | "uuid" | "datetime" => Object::new([
            ("type", string("string")),
            (
                "format",
                string(if name == "datetime" {
                    "date-time"
                } else {
                    name
                }),
            ),
        ]),
        _ => return None,
    })
}

fn number(value: f64) -> Json {
    Json::Number(ecma_number_to_string(value))
}

fn signed(value: i128) -> Json {
    Json::Number(value.to_string())
}

fn next_float(value: f32, direction: i8) -> f32 {
    if value == 0.0 {
        return if direction < 0 {
            -f32::from_bits(1)
        } else {
            f32::from_bits(1)
        };
    }
    let bits = if (direction < 0) == (value > 0.0) {
        value.to_bits() - 1
    } else {
        value.to_bits() + 1
    };
    f32::from_bits(bits)
}

fn float_boundary(value: f32, lower: bool) -> f64 {
    let next = f64::from(next_float(value, if lower { -1 } else { 1 }));
    let rounded = f64::from(value);
    if next.is_finite() {
        return (rounded + next) / 2.0;
    }
    let finite = f64::from(next_float(value, if lower { 1 } else { -1 }));
    rounded + (rounded - finite) / 2.0
}

fn float_constraint(schema: &mut Object, keyword: &str, value: f64) {
    let rounded = value as f32;
    let lower = is_lower(keyword);
    let accepted = match keyword {
        "exclusiveMin" => next_float(rounded, 1),
        "exclusiveMax" => next_float(rounded, -1),
        _ => rounded,
    };
    if !accepted.is_finite() {
        schema.set("not", object([]));
        return;
    }
    let boundary = float_boundary(accepted, lower);
    let (inclusive, exclusive) = if lower {
        ("minimum", "exclusiveMinimum")
    } else {
        ("maximum", "exclusiveMaximum")
    };
    let inclusive_new = boundary as f32 == accepted;
    let current = schema
        .get(inclusive)
        .and_then(Json::as_f64)
        .map(|x| (x, true))
        .or_else(|| {
            schema
                .get(exclusive)
                .and_then(Json::as_f64)
                .map(|x| (x, false))
        });
    if current.is_some_and(|(value, inclusive_old)| {
        !(if lower {
            boundary > value
        } else {
            boundary < value
        }) && !(boundary == value && inclusive_old && !inclusive_new)
    }) {
        return;
    }
    schema.remove(inclusive);
    schema.remove(exclusive);
    schema.set(
        if inclusive_new { inclusive } else { exclusive },
        number(boundary),
    );
}

pub(super) fn is_bound(keyword: &str) -> bool {
    matches!(keyword, "min" | "max" | "exclusiveMin" | "exclusiveMax")
}

fn is_lower(keyword: &str) -> bool {
    matches!(keyword, "min" | "exclusiveMin")
}

fn unsigned_at_most(max: u128) -> String {
    let text = max.to_string();
    let mut alternatives = vec!["0".to_owned()];
    for length in 1..text.len() {
        alternatives.push(format!("[1-9][0-9]{{{}}}", length - 1));
    }
    for (position, digit) in text.bytes().enumerate() {
        let digit = digit - b'0';
        if digit == 0 || (position == 0 && digit == 1) {
            continue;
        }
        let start = usize::from(position == 0);
        alternatives.push(format!(
            "{}[{start}-{}][0-9]{{{}}}",
            &text[..position],
            digit - 1,
            text.len() - position - 1
        ));
    }
    alternatives.push(text);
    format!("(?:{})", alternatives.join("|"))
}

fn integer_pattern(lower: i128, upper: i128) -> String {
    let mut alternatives = Vec::new();
    if lower < 0 {
        let smallest = if upper < 0 { upper.unsigned_abs() } else { 1 };
        let excluded = unsigned_at_most(smallest - 1);
        let bounded = unsigned_at_most(lower.unsigned_abs());
        alternatives.push(format!("-(?!{excluded}$){bounded}"));
    }
    if upper >= 0 {
        let positive = unsigned_at_most(upper.unsigned_abs());
        if lower > 0 {
            let excluded = unsigned_at_most(lower.unsigned_abs() - 1);
            alternatives.push(format!("(?!(?:{excluded})$){positive}"));
        } else {
            alternatives.push(positive);
        }
    }
    format!("^(?:{})$", alternatives.join("|"))
}

pub(super) fn integer<'a>(constraints: impl Iterator<Item = &'a Json>) -> Object {
    let mut lower: Option<i128> = None;
    let mut upper: Option<i128> = None;
    for constraint in constraints {
        let Some(bound) = get(constraint, "operands")
            .get("value")
            .and_then(Json::as_str)
            .filter(|value| is_canonical_integer(value))
            .and_then(|value| value.parse::<i128>().ok())
        else {
            continue;
        };
        let keyword = get(constraint, "keyword").as_str().unwrap_or_default();
        match keyword {
            "min" | "exclusiveMin" => {
                let Some(bound) = bound.checked_add(i128::from(keyword == "exclusiveMin")) else {
                    return Object::new([("not", object([]))]);
                };
                lower = Some(lower.map_or(bound, |value| value.max(bound)));
            }
            "max" | "exclusiveMax" => {
                let Some(bound) = bound.checked_sub(i128::from(keyword == "exclusiveMax")) else {
                    return Object::new([("not", object([]))]);
                };
                upper = Some(upper.map_or(bound, |value| value.min(bound)));
            }
            _ => {}
        }
    }
    let lower = lower.unwrap_or(-SAFE);
    let upper = upper.unwrap_or(SAFE);
    if lower >= -SAFE && upper <= SAFE {
        Object::new([
            ("type", string("integer")),
            ("minimum", signed(lower)),
            ("maximum", signed(upper)),
        ])
    } else {
        Object::new([
            ("type", string("string")),
            ("pattern", string(integer_pattern(lower, upper))),
        ])
    }
}

pub(super) fn decimal(policy: &Json) -> Object {
    let shape = Object::new([("type", string("string"))]);
    let (Some(precision), Some(scale)) = (
        get(policy, "precision").as_i64(),
        get(policy, "scale").as_i64(),
    ) else {
        return shape;
    };
    if precision < scale || scale < 0 {
        return shape;
    }
    let digits = precision - scale;
    let whole = if digits == 0 {
        "0".to_owned()
    } else {
        format!("(?:0|[1-9][0-9]{{0,{}}})", digits - 1)
    };
    let fraction = if scale > 0 {
        format!(r"(?:\.[0-9]{{1,{scale}}})?")
    } else {
        String::new()
    };
    let mut negative = Vec::new();
    if digits > 0 {
        negative.push(format!("[1-9][0-9]{{0,{}}}{fraction}", digits - 1));
    }
    if scale > 0 {
        negative.push(format!(r"0\.(?=[0-9]*[1-9])[0-9]{{1,{scale}}}"));
    }
    Object::new([
        ("type", string("string")),
        (
            "pattern",
            string(format!(
                "^(?:{whole}{fraction}|-(?:{}))$",
                negative.join("|")
            )),
        ),
    ])
}

fn decimal_enum(values: &Json, policy: &Json) -> Option<String> {
    let scale = get(policy, "scale")
        .as_i64()
        .and_then(|value| usize::try_from(value).ok())
        .unwrap_or(38);
    let mut patterns = Vec::new();
    for value in values.as_array().unwrap_or_default() {
        let Some(value) = value.as_str() else {
            continue;
        };
        let (sign, value) = value
            .strip_prefix('-')
            .map_or(("", value), |unsigned| ("-", unsigned));
        let (whole, fraction) = match value.split_once('.') {
            Some((whole, fraction))
                if !fraction.is_empty() && fraction.bytes().all(|digit| digit.is_ascii_digit()) =>
            {
                (whole, fraction.trim_end_matches('0'))
            }
            Some(_) => continue,
            None => (value, ""),
        };
        if !is_canonical_integer(whole)
            || whole.starts_with('-')
            || (sign == "-" && whole == "0" && fraction.is_empty())
            || fraction.len() > scale
        {
            continue;
        }
        let trailing = scale - fraction.len();
        let fraction_pattern = if !fraction.is_empty() {
            format!(r"\.{fraction}0{{0,{trailing}}}")
        } else if trailing > 0 {
            format!(r"(?:\.0{{1,{trailing}}})?")
        } else {
            String::new()
        };
        patterns.push(format!("{sign}{whole}{fraction_pattern}"));
    }
    (!patterns.is_empty()).then(|| format!("^(?:{})$", patterns.join("|")))
}

pub(super) fn constraint(
    schema: &mut Object,
    entry: &Json,
    kind: &str,
    scalar: Option<&str>,
    policy: &Json,
) {
    let keyword = get(entry, "keyword").as_str().unwrap_or_default();
    let operands = get(entry, "operands");
    let value = get(operands, "value");
    match keyword {
        "nonEmpty" => {
            let key = match kind {
                "sequence" => "minItems",
                "map" => "minProperties",
                _ => "minLength",
            };
            if schema
                .get(key)
                .and_then(Json::as_i64)
                .is_none_or(|value| value < 1)
            {
                schema.set(key, signed(1));
            }
        }
        "unique" => schema.set("uniqueItems", Json::Bool(true)),
        "notEnumValues" => {
            schema.set("not", object([("enum", get(operands, "values").clone())]));
        }
        "enumValues" => {
            let values = get(operands, "values");
            match scalar {
                Some("float32") => {
                    let branches: Vec<_> = values
                        .as_array()
                        .unwrap_or_default()
                        .iter()
                        .filter_map(|value| {
                            let value = match value {
                                Json::Number(_) => value.as_f64()?,
                                _ => return None,
                            };
                            let mut branch = Object::new([("type", string("number"))]);
                            float_constraint(&mut branch, "min", value);
                            float_constraint(&mut branch, "max", value);
                            Some(branch.into_json())
                        })
                        .collect();
                    if !branches.is_empty() {
                        schema.set("anyOf", Json::Array(branches));
                        schema.remove("enum");
                    }
                }
                Some("decimal") => {
                    if let Some(pattern) = decimal_enum(values, policy) {
                        schema.set("pattern", string(pattern));
                    } else {
                        schema.set("enum", values.clone());
                    }
                }
                Some("integer") if schema.get("type").and_then(Json::as_str) == Some("integer") => {
                    schema.set("enum", numeric_enum(list(operands, "values")));
                }
                _ => schema.set("enum", values.clone()),
            }
        }
        "pattern" => schema.set(
            "pattern",
            get(operands, "regex").as_str().map_or_else(
                || get(operands, "regex").clone(),
                |regex| string(portable_pattern(regex)),
            ),
        ),
        "format" => {
            let name = get(operands, "name").as_str().unwrap_or_default();
            if let Some(grammar) = crate::enforcement::grammar(name) {
                schema.set("pattern", string(grammar));
            } else if let Some(format) = format(name) {
                schema.set("format", string(format));
            }
        }
        "minLength" | "maxLength" => schema.set(keyword, value.clone()),
        keyword if is_bound(keyword) && scalar != Some("integer") => {
            let parsed = value
                .as_f64()
                .or_else(|| value.as_str().and_then(|text| text.parse().ok()));
            if let Some(parsed) = parsed {
                if scalar == Some("float32") {
                    float_constraint(schema, keyword, parsed);
                    return;
                }
                let key = match keyword {
                    "min" => "minimum",
                    "max" => "maximum",
                    "exclusiveMin" => "exclusiveMinimum",
                    _ => "exclusiveMaximum",
                };
                schema.set(key, number(parsed));
            }
        }
        _ => {}
    }
}

pub(super) fn numeric_enum(values: &[Json]) -> Json {
    Json::Array(
        values
            .iter()
            .map(|value| {
                let number_value = value
                    .as_f64()
                    .or_else(|| value.as_str().and_then(|text| text.parse().ok()));
                number_value.map_or(Json::Null, number)
            })
            .collect(),
    )
}

/// The ECMA-262 pattern that matches exactly the canonical padded base64
/// strings of the Bytes wire form.
pub(crate) const BYTES_PATTERN: &str =
    r"^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/][AQgw]==|[A-Za-z0-9+/]{2}[AEIMQUYcgkosw048]=)?$";

/// Replaces a `minLength` or `maxLength` over a base64 `bytes` schema with a
/// pattern over octets, because those keywords count characters and the
/// bound counts octets.
///
/// A string of `g` whole groups and a tail of `t` octets holds `3g + t`
/// octets, so each tail length gets the whole-group range that keeps the count
/// inside the bound.
#[implements("FR-100-AC-16")]
pub(super) fn octet_bounds(schema: &mut Object) {
    let is_bytes = schema.get("contentEncoding").and_then(Json::as_str) == Some("base64");
    let bound = |schema: &Object, key: &str| {
        schema
            .get(key)
            .and_then(Json::as_f64)
            .map(|value| value as usize)
    };
    let (lower, upper) = (bound(schema, "minLength"), bound(schema, "maxLength"));
    if !is_bytes || (lower.is_none() && upper.is_none()) {
        return;
    }
    schema.remove("minLength");
    schema.remove("maxLength");
    let lower = lower.unwrap_or(0);
    let group = "(?:[A-Za-z0-9+/]{4})";
    let tails = [
        "",
        "[A-Za-z0-9+/][AQgw]==",
        "[A-Za-z0-9+/]{2}[AEIMQUYcgkosw048]=",
    ];
    let mut alternatives = Vec::new();
    for (octets, tail) in tails.iter().enumerate() {
        let least = lower.saturating_sub(octets).div_ceil(3);
        let most = match upper {
            Some(upper) if upper < octets => continue,
            Some(upper) => Some((upper - octets) / 3),
            None => None,
        };
        if most.is_some_and(|most| most < least) {
            continue;
        }
        let repeat = match (least, most) {
            (0, Some(0)) => String::new(),
            (least, Some(most)) if least == most => format!("{group}{{{least}}}"),
            (least, Some(most)) => format!("{group}{{{least},{most}}}"),
            (least, None) => format!("{group}{{{least},}}"),
        };
        alternatives.push(format!("{repeat}{tail}"));
    }
    let pattern = if alternatives.is_empty() {
        r"^[^\s\S]$".to_owned()
    } else {
        format!("^(?:{})$", alternatives.join("|"))
    };
    schema.set("pattern", string(pattern));
}

/// An integer default as the JSON number it spells, written digit for digit
/// so a value past the exact range of a binary64 is not rounded; anything that
/// is not a whole-number spelling is returned as it is.
pub(super) fn exact_integer(value: &Json) -> Json {
    let spelled = match value {
        Json::Str(text) | Json::Number(text) => text.parse::<i128>().ok(),
        _ => None,
    };
    spelled.map_or_else(|| value.clone(), signed)
}

/// Applies every constraint of a subject, so that all of them hold.
///
/// Two entries that bound the same keyword are combined into the one bound
/// that satisfies both: the larger of two lower bounds, the smaller of two
/// upper bounds. [`repeated`] names the keywords that have no such bound.
#[implements("FR-100-AC-23")]
pub(super) fn constrain<'a>(
    schema: &mut Object,
    entries: impl IntoIterator<Item = &'a Json>,
    kind: &str,
    scalar: Option<&str>,
    policy: &Json,
) {
    for entry in entries {
        let before = schema.0.clone();
        constraint(schema, entry, kind, scalar, policy);
        let changed: Vec<(String, Json)> = schema
            .0
            .iter()
            .filter(|pair| !before.contains(pair))
            .cloned()
            .collect();
        for (key, value) in changed {
            let lower = key.starts_with("min") || key.starts_with("exclusiveMin");
            let upper = key.starts_with("max") || key.starts_with("exclusiveMax");
            let Some((_, old)) = before
                .iter()
                .find(|(name, _)| *name == key)
                .filter(|_| lower || upper)
            else {
                continue;
            };
            let kept = match (old.as_f64(), value.as_f64()) {
                (Some(old_bound), Some(new_bound))
                    if (lower && new_bound > old_bound) || (upper && new_bound < old_bound) =>
                {
                    value
                }
                _ => old.clone(),
            };
            schema.set(&key, kept);
        }
    }
    if scalar == Some("float32") {
        fold_float32_bounds(schema);
    }
}

/// Moves the bounds that stand beside the intervals of a `float32` enumeration
/// into each interval, so that the union is the whole of the schema: a bound
/// beside a union is a restriction the Python producer cannot attach to it.
#[implements("FR-100-AC-54")]
fn fold_float32_bounds(schema: &mut Object) {
    let Some(branches) = schema
        .get("anyOf")
        .and_then(Json::as_array)
        .map(<[Json]>::to_vec)
    else {
        return;
    };
    let bounds: Vec<(&str, Json)> = ["minimum", "exclusiveMinimum", "maximum", "exclusiveMaximum"]
        .into_iter()
        .filter_map(|key| Some((key, schema.get(key)?.clone())))
        .collect();
    if bounds.is_empty() {
        return;
    }
    let folded = branches
        .into_iter()
        .map(|branch| {
            let Some(entries) = branch.as_object() else {
                return branch;
            };
            let mut branch = Object(entries.to_vec());
            for (key, bound) in &bounds {
                let lower = key.starts_with("min") || key.starts_with("exclusiveMin");
                let kept = match (branch.get(key).and_then(Json::as_f64), bound.as_f64()) {
                    (Some(own), Some(other))
                        if (lower && own >= other) || (!lower && own <= other) =>
                    {
                        None
                    }
                    _ => Some(bound.clone()),
                };
                if let Some(kept) = kept {
                    branch.set(key, kept);
                }
            }
            Json::Object(branch.0)
        })
        .collect();
    schema.set("anyOf", Json::Array(folded));
    for (key, _) in bounds {
        schema.remove(key);
    }
}

/// The keywords a subject's entries repeat that no single bound satisfies at
/// once: a second `pattern`, `format` or `enumValues` entry.
pub(super) fn repeated<'a>(entries: &[&'a Json]) -> Vec<&'a str> {
    let mut seen: Vec<&str> = Vec::new();
    let mut repeats: Vec<&str> = Vec::new();
    for entry in entries {
        let keyword = match get(entry, "keyword").as_str().unwrap_or_default() {
            "format"
                if crate::enforcement::grammar(
                    get(get(entry, "operands"), "name")
                        .as_str()
                        .unwrap_or_default(),
                )
                .is_some() =>
            {
                "pattern"
            }
            other => other,
        };
        if !matches!(
            keyword,
            "pattern" | "format" | "enumValues" | "notEnumValues"
        ) {
            continue;
        }
        if seen.contains(&keyword) && !repeats.contains(&keyword) {
            repeats.push(keyword);
        }
        seen.push(keyword);
    }
    repeats
}

/// What a string entry restricts, for deciding whether one schema object holds
/// it beside another.
#[derive(Clone, Copy, PartialEq)]
enum Restriction<'a> {
    Enumeration,
    Exclusion,
    Pattern,
    Format(&'a str),
    Length,
    Bound,
}

fn restriction(entry: &Json) -> Option<Restriction<'_>> {
    if writes_pattern(entry) {
        return Some(Restriction::Pattern);
    }
    match get(entry, "keyword").as_str().unwrap_or_default() {
        "format" => Some(Restriction::Format(
            get(get(entry, "operands"), "name")
                .as_str()
                .unwrap_or_default(),
        )),
        "enumValues" => Some(Restriction::Enumeration),
        "notEnumValues" => Some(Restriction::Exclusion),
        "minLength" | "maxLength" | "nonEmpty" => Some(Restriction::Length),
        "min" | "max" | "exclusiveMin" | "exclusiveMax" => Some(Restriction::Bound),
        _ => None,
    }
}

/// Whether one schema object cannot hold both restrictions with the Python
/// producer keeping each: two patterns, two enumerations and two formats of
/// different names replace one another, an enumeration is the only restriction
/// the producer keeps beside a pattern, a format or a length, and a date or
/// date-time format refuses a pattern or a length when the model is built.
fn unholdable(own: Restriction<'_>, chain: Restriction<'_>) -> bool {
    use Restriction::{Bound, Enumeration, Exclusion, Format, Length, Pattern};
    let temporal = |name: &str| matches!(name, "agent-ix:date" | "agent-ix:date-time");
    match (own, chain) {
        (Enumeration, Exclusion) | (Exclusion, Enumeration) => false,
        (Enumeration, _) | (_, Enumeration) | (Exclusion, Exclusion) => true,
        (Bound, _) | (_, Bound) => false,
        (Pattern, Pattern) => true,
        (Format(left), Format(right)) => left != right,
        (Format(name), Pattern | Length) | (Pattern | Length, Format(name)) => temporal(name),
        (Length, Length) | (Pattern, Length) | (Length, Pattern) => false,
        (Exclusion, _) | (_, Exclusion) => false,
    }
}

/// The pairs of keywords a member's own entries and the entries of its type's
/// chain state that one schema object cannot hold (`unholdable`), as the
/// member's keyword and the type's.
pub(super) fn unholdable_pairs(own: &[Json], chain: &[&Json]) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    for entry in own {
        let Some(mine) = restriction(entry) else {
            continue;
        };
        for other in chain {
            let Some(theirs) = restriction(other) else {
                continue;
            };
            if unholdable(mine, theirs) {
                let pair = (
                    text(entry, "keyword").to_owned(),
                    text(other, "keyword").to_owned(),
                );
                if !pairs.contains(&pair) {
                    pairs.push(pair);
                }
            }
        }
    }
    pairs
}

/// Whether a constraint entry writes the `pattern` member of a schema: a
/// `pattern`, or a `format` whose grammar is a pattern.
pub(super) fn writes_pattern(entry: &Json) -> bool {
    match get(entry, "keyword").as_str().unwrap_or_default() {
        "pattern" => true,
        "format" => crate::enforcement::grammar(
            get(get(entry, "operands"), "name")
                .as_str()
                .unwrap_or_default(),
        )
        .is_some(),
        _ => false,
    }
}

/// The characters outside the Basic Multilingual Plane, which a pattern that
/// stands where one character is consumed leaves out of a negated set, and
/// which a class that spans the surrogate block takes in.
const ASTRAL: &str = "\u{10000}-\u{10FFFF}";

/// The characters ECMA-262 `\s` matches.
const ECMA_SPACE: &str =
    "\\t\\n\\v\\f\\r \\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000\\ufeff";

/// A member of a character class, as the pattern writes it.
enum Member {
    /// Text that stands as written: a character, a range, an escape.
    Raw(String),
    /// The characters a `\d`, `\w` or `\s` stands for.
    Positive(&'static str),
    /// The characters a `\D`, `\W` or `\S` leaves out.
    Negative(&'static str),
}

/// The `\xHH` spelling of the control character `\cX` names.
fn control_escape(letter: char) -> String {
    format!("\\x{:02X}", u32::from(letter) % 32)
}

fn class_members(escape: char) -> &'static str {
    match escape {
        'd' | 'D' => "0-9",
        'w' | 'W' => "A-Za-z0-9_",
        _ => ECMA_SPACE,
    }
}

/// The character class that starts at `start` (the index after the `[`):
/// whether it is negated, its members and the index after its `]`.
fn read_class(characters: &[char], start: usize) -> Option<(bool, Vec<Member>, usize)> {
    let mut at = start;
    let negated = characters.get(at) == Some(&'^');
    if negated {
        at += 1;
    }
    let mut members = Vec::new();
    while let Some(&character) = characters.get(at) {
        at += 1;
        match character {
            ']' => return Some((negated, members, at)),
            '\\' => {
                let escape = *characters.get(at)?;
                at += 1;
                members.push(match escape {
                    'd' | 'w' | 's' => Member::Positive(class_members(escape)),
                    'D' | 'W' | 'S' => Member::Negative(class_members(escape)),
                    'b' => Member::Raw("\\x08".to_owned()),
                    '0' => Member::Raw("\\x00".to_owned()),
                    'c' if characters.get(at).is_some_and(char::is_ascii_alphabetic) => {
                        let letter = characters[at];
                        at += 1;
                        Member::Raw(control_escape(letter))
                    }
                    '&' => Member::Raw("\\x26".to_owned()),
                    '~' => Member::Raw("\\x7e".to_owned()),
                    bare if is_plain_punctuation(bare) && !"]^-[/\\".contains(bare) => {
                        Member::Raw(bare.to_string())
                    }
                    _ => Member::Raw(format!("\\{escape}")),
                });
                // A dash after a class escape is a member, not a range operator.
                if matches!(
                    members.last(),
                    Some(Member::Positive(_) | Member::Negative(_))
                ) && characters.get(at) == Some(&'-')
                    && characters.get(at + 1).is_some_and(|next| *next != ']')
                {
                    at += 1;
                    members.push(Member::Raw("\\-".to_owned()));
                }
            }
            '[' => members.push(Member::Raw("\\[".to_owned())),
            '&' => members.push(Member::Raw("\\x26".to_owned())),
            '~' => members.push(Member::Raw("\\x7e".to_owned())),
            other => members.push(Member::Raw(other.to_string())),
        }
    }
    None
}

/// A class whose members hold a negated class escape and that no pattern
/// spelling of the same characters can express alike in every engine: a
/// negated class with such an escape beside another member, and an empty
/// class, which ECMA-262 reads as matching nothing and the Python and Rust
/// engines as holding a closing bracket.
#[implements("FR-100-AC-57")]
pub(crate) fn unspellable_class(pattern: &str) -> Option<String> {
    let characters: Vec<char> = pattern.chars().collect();
    let mut at = 0;
    while at < characters.len() {
        match characters[at] {
            '\\' => at += 2,
            '[' => {
                let (negated, members, end) = read_class(&characters, at + 1)?;
                let negative = members
                    .iter()
                    .filter(|member| matches!(member, Member::Negative(_)))
                    .count();
                if !negated && members.is_empty() {
                    return Some("an empty character class".to_owned());
                }
                if negated && negative > 0 && members.len() > 1 {
                    return Some(
                        "a negated character class that holds a negated class escape beside another member".to_owned(),
                    );
                }
                at = end;
            }
            _ => at += 1,
        }
    }
    None
}

/// An ECMA-262 pattern with the classes whose meaning depends on the engine
/// written out: `\d`, `\w`, `\s` and `.` (and `\D`, `\W`, `\S`) become the
/// characters ECMA-262 gives them, which are the same in every engine, where
/// the Python `re` module and the Rust `regex` crate read `\d` and `\w` as
/// Unicode, `\s` with a different set, and `.` as matching a carriage return,
/// U+2028 and U+2029. A class that holds a negated escape beside other members
/// is written as an alternation of the class and the complement of the escape;
/// a negated class that holds only one negated escape is the escape's own set.
/// A negated class holding a negated escape beside another member stays as
/// written, and the shared refusal path refuses it (`unspellable_class`).
#[implements("FR-100-AC-52")]
pub(super) fn portable_pattern(pattern: &str) -> String {
    let outside = if code_point_reading(pattern) == CodePointReading::BmpOnly {
        ASTRAL
    } else {
        ""
    };
    let characters: Vec<char> = pattern.chars().collect();
    let mut output = String::new();
    let mut at = 0;
    while at < characters.len() {
        let character = characters[at];
        at += 1;
        match character {
            '\\' => match characters.get(at).copied() {
                Some(escape @ ('d' | 'w' | 's')) => {
                    at += 1;
                    output.push_str(&format!("[{}]", class_members(escape)));
                }
                Some(escape @ ('D' | 'W' | 'S')) => {
                    at += 1;
                    output.push_str(&format!("[^{}{outside}]", class_members(escape)));
                }
                Some('0') => {
                    at += 1;
                    output.push_str("\\x00");
                }
                Some('c')
                    if characters
                        .get(at + 1)
                        .is_some_and(char::is_ascii_alphabetic) =>
                {
                    output.push_str(&control_escape(characters[at + 1]));
                    at += 2;
                }
                Some(other)
                    if is_plain_punctuation(other) && !"^$\\.*+?()[]{}|/".contains(other) =>
                {
                    at += 1;
                    output.push(other);
                }
                Some(other) => {
                    at += 1;
                    output.push(character);
                    output.push(other);
                }
                None => output.push(character),
            },
            '[' => match read_class(&characters, at) {
                Some((negated, members, end)) => {
                    let span: String = characters[at - 1..end].iter().collect();
                    output.push_str(&portable_class(negated, &members, span, outside));
                    at = end;
                }
                None => output.push(character),
            },
            '.' => output.push_str(&format!("[^\\n\\r\\u2028\\u2029{outside}]")),
            '{' if opens_quantifier(&characters, at) => {
                output.push(character);
                while let Some(&inner) = characters.get(at) {
                    at += 1;
                    output.push(inner);
                    if inner == '}' {
                        break;
                    }
                }
            }
            '{' => output.push_str("\\{"),
            '}' => output.push_str("\\}"),
            ']' => output.push_str("\\]"),
            _ => output.push(character),
        }
    }
    output
}

/// Whether an escaped character is ASCII punctuation, which the schema writes as
/// the bare character when it stands for itself, because the regex crate reads
/// some escaped punctuation (`\<`, `\>`) as an assertion.
fn is_plain_punctuation(character: char) -> bool {
    character.is_ascii_punctuation()
}

/// Whether the `{` just read opens a `{m}`, `{m,}` or `{m,n}` quantifier; any
/// other `{` is a character of the pattern.
fn opens_quantifier(characters: &[char], after: usize) -> bool {
    let mut at = after;
    let digits = |at: &mut usize| {
        let start = *at;
        while characters.get(*at).is_some_and(char::is_ascii_digit) {
            *at += 1;
        }
        *at > start
    };
    if !digits(&mut at) {
        return false;
    }
    if characters.get(at) == Some(&',') {
        at += 1;
        digits(&mut at);
    }
    characters.get(at) == Some(&'}')
}

/// A character class, with the escapes of its members spelled out.
fn portable_class(negated: bool, members: &[Member], written: String, outside: &str) -> String {
    let body: String = members
        .iter()
        .map(|member| match member {
            Member::Raw(text) => text.as_str(),
            Member::Positive(set) => set,
            Member::Negative(_) => "",
        })
        .collect();
    let complements: Vec<&str> = members
        .iter()
        .filter_map(|member| match member {
            Member::Negative(set) => Some(*set),
            _ => None,
        })
        .collect();
    let caret = if negated { "^" } else { "" };
    let body = if outside.is_empty() && spans_surrogates(&body) {
        format!("{body}{ASTRAL}")
    } else {
        body
    };
    if negated && members.is_empty() && !outside.is_empty() {
        return format!("[^{outside}]");
    }
    if negated && members.is_empty() {
        return format!("(?:[{ECMA_SPACE}]|[^{ECMA_SPACE}])");
    }
    // A leading caret of the remaining members would negate the new class.
    let body = match body.strip_prefix('^') {
        Some(rest) => format!("\\^{rest}"),
        None => body,
    };
    match (negated, complements.as_slice()) {
        (_, []) => format!("[{caret}{body}{}]", if negated { outside } else { "" }),
        (false, _) => {
            let mut alternatives = Vec::new();
            if !body.is_empty() {
                alternatives.push(format!("[{body}]"));
            }
            alternatives.extend(complements.iter().map(|set| format!("[^{set}{outside}]")));
            format!("(?:{})", alternatives.join("|"))
        }
        (true, [set]) if body.is_empty() => format!("[{set}]"),
        (true, _) => written,
    }
}

/// Whether the members of a class written as `body` hold a range from before
/// the surrogate block to after it (`\x20-\uffff`), which a code-point engine
/// reads as the characters of the Basic Multilingual Plane only.
fn spans_surrogates(body: &str) -> bool {
    enum Token {
        Character(u32),
        Dash,
    }
    let characters: Vec<char> = body.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < characters.len() {
        let character = characters[at];
        at += 1;
        if character == '-' {
            tokens.push(Token::Dash);
            continue;
        }
        if character != '\\' {
            tokens.push(Token::Character(u32::from(character)));
            continue;
        }
        let Some(&escape) = characters.get(at) else {
            break;
        };
        at += 1;
        let digits = match escape {
            'u' => 4,
            'x' => 2,
            _ => 0,
        };
        let value = characters
            .get(at..at + digits)
            .filter(|_| digits > 0)
            .map(|text| text.iter().collect::<String>())
            .and_then(|text| u32::from_str_radix(&text, 16).ok());
        tokens.push(Token::Character(match value {
            Some(value) => {
                at += digits;
                value
            }
            None => u32::from(escape),
        }));
    }
    tokens.windows(3).any(|window| {
        matches!(
            window,
            [Token::Character(lower), Token::Dash, Token::Character(upper)]
                if *lower < 0xd800 && *upper > 0xdfff
        )
    })
}
