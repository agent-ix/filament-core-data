//! Constraint checks lowered from an admitted Rust Serde target subject.

use super::patterns::{self, Pattern};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::rules::is_canonical_integer;
use ix_trace_rs::implements;

static NULL: Json = Json::Null;
/// Units of one second in an instant's key, which holds the first 18 fraction
/// digits; the digits after them are kept as text.
const FRACTION: i128 = 1_000_000_000_000_000_000;
/// Units of one UTC day, which holds 86401 seconds so that a leap second sorts
/// between 23:59:59 and the next midnight instead of equalling it.
const DAY: i128 = 86_401 * FRACTION;

/// An ordered bound's comparison with the subject.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Bound {
    /// A value may equal the lower bound.
    Min,
    /// A value may equal the upper bound.
    Max,
    /// A value must exceed the lower bound.
    ExclusiveMin,
    /// A value must be below the upper bound.
    ExclusiveMax,
}

/// A lowered constraint operand ready for the declaration renderer.
#[derive(Debug, PartialEq)]
pub enum Check<'a> {
    /// An exact integer bound retaining its canonical decimal spelling.
    Integer(Bound, &'a str),
    /// A finite numeric bound.
    Number(Bound, f64),
    /// A decimal bound retaining the exact operand.
    Decimal(Bound, &'a str),
    /// A temporal bound as the order key of its instant.
    Instant(Bound, &'a str, Instant),
    /// A nonnegative minimum (true) or maximum length.
    Length(bool, u64),
    /// The authored pattern and its target representation.
    Pattern(&'a str, Pattern),
    /// The ordered set of admitted scalar values.
    EnumValues(&'a [Json]),
    /// The ordered set of scalar values that are excluded.
    NotEnumValues(&'a [Json]),
    /// A nonempty scalar or collection.
    Nonempty,
    /// A sequence with pairwise distinct elements.
    Unique,
}

/// Why the Rust backend cannot lower a constraint.
#[derive(Debug, Eq, PartialEq)]
pub enum Refusal<'a> {
    /// The target does not recognize this keyword.
    UnknownKeyword,
    /// The resolved target subject cannot carry this constraint.
    NotApplicable,
    /// The library declares no ordering over this subject.
    UnorderedSubject,
    /// The value fails the declared operand shape.
    InvalidOperand,
    /// The target cannot render the authored regular expression.
    UnsupportedPattern(patterns::PatternRefusal),
    /// The target has no registered implementation of the named format.
    UnknownFormat(&'a str),
}

fn integer(value: &Json) -> Option<&str> {
    value
        .as_str()
        .filter(|text| is_canonical_integer(text) && text.parse::<i128>().is_ok())
}

fn number(value: &Json, scalar: &str) -> Option<f64> {
    value.as_f64().filter(|number| {
        number.is_finite() && (scalar != "float32" || f64::from(*number as f32) == *number)
    })
}

fn decimal(value: &Json) -> bool {
    let Some(text) = value.as_str() else {
        return false;
    };
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, fraction) = unsigned
        .split_once('.')
        .map_or((unsigned, None), |(left, right)| (left, Some(right)));
    if !is_canonical_integer(whole) || whole.starts_with('-') {
        return false;
    }
    match fraction {
        None => text != "-0",
        Some(fraction) => {
            fraction.bytes().all(|byte| byte.is_ascii_digit())
                && fraction.as_bytes().last().is_some_and(|last| *last != b'0')
        }
    }
}

fn digits(bytes: &[u8]) -> Option<i64> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(
        bytes
            .iter()
            .fold(0, |value, digit| value * 10 + i64::from(digit - b'0')),
    )
}

/// The order key of an instant: the seconds and the first 18 fraction digits as
/// a number, then the digits after them without trailing zeros. Two instants
/// order by the key and then by the tail as text, which is exact for every
/// number of fraction digits because a tail of digits orders as a fraction.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Instant {
    /// Seconds counted as 86401 per UTC day, scaled by 10^18, plus the first 18
    /// fraction digits.
    pub key: i128,
    /// The fraction digits after the eighteenth, trailing zeros removed.
    pub tail: String,
}

/// A full-date of the years 0001 to 9999, which FR-032 gives a date.
fn date(bytes: &[u8]) -> Option<Instant> {
    if bytes.starts_with(b"0000") {
        return None;
    }
    days(bytes).map(|days| Instant {
        key: i128::from(days) * DAY,
        tail: String::new(),
    })
}

fn days(bytes: &[u8]) -> Option<i64> {
    if !matches!(bytes, [_, _, _, _, b'-', _, _, b'-', _, _]) {
        return None;
    }
    let year = digits(&bytes[..4])?;
    let month = digits(&bytes[5..7])?;
    let day = digits(&bytes[8..10])?;
    if !(1..=12).contains(&month) {
        return None;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=days[(month - 1) as usize]).contains(&day) {
        return None;
    }
    // Howard Hinnant's Gregorian calendar conversion, including year zero.
    let adjusted_year = year - i64::from(month <= 2);
    let era = adjusted_year.div_euclid(400);
    let within_era = adjusted_year - era * 400;
    let month = month + if month > 2 { -3 } else { 9 };
    let year_day = (153 * month + 2) / 5 + day - 1;
    let era_day = within_era * 365 + within_era / 4 - within_era / 100 + year_day;
    Some(era * 146_097 + era_day - 719_468)
}

fn offset(bytes: &[u8]) -> Option<i128> {
    match bytes {
        b"Z" | b"z" => Some(0),
        [sign @ (b'+' | b'-'), _, _, b':', _, _] => {
            let hour = digits(&bytes[1..3])?;
            let minute = digits(&bytes[4..6])?;
            if hour > 23 || minute > 59 {
                return None;
            }
            let seconds = i128::from(hour * 3600 + minute * 60);
            Some(if *sign == b'+' { seconds } else { -seconds })
        }
        _ => None,
    }
}

#[implements("FR-100-AC-39")]
fn datetime(bytes: &[u8]) -> Option<Instant> {
    let time = bytes.get(10..19)?;
    if !matches!(time, [b'T' | b't', _, _, b':', _, _, b':', _, _]) {
        return None;
    }
    let days = days(&bytes[..10])?;
    let hour = digits(&time[1..3])?;
    let minute = digits(&time[4..6])?;
    let second = digits(&time[7..9])?;
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let mut rest = &bytes[19..];
    let mut fraction = 0;
    let mut tail = String::new();
    if let Some(digits_with_zone) = rest.strip_prefix(b".") {
        let count = digits_with_zone
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        let significant = count.min(18);
        fraction = i128::from(digits(&digits_with_zone[..significant])?)
            * 10i128.pow((18 - significant) as u32);
        tail = String::from_utf8_lossy(&digits_with_zone[significant..count])
            .trim_end_matches('0')
            .to_owned();
        rest = &digits_with_zone[count..];
    }
    let total =
        i128::from(days) * 86_400 + i128::from(hour * 3600 + minute * 60 + second) - offset(rest)?;
    // A leap second names the end of a UTC day.
    if second == 60 {
        if total.rem_euclid(86_400) != 0 {
            return None;
        }
        return Some(Instant {
            key: ((total / 86_400 - 1) * 86_401 + 86_400) * FRACTION + fraction,
            tail,
        });
    }
    let day = total.div_euclid(86_400);
    Some(Instant {
        key: (day * 86_401 + total.rem_euclid(86_400)) * FRACTION + fraction,
        tail,
    })
}

/// The order key of the instant an RFC 3339 date-time or full-date spells.
pub fn instant(text: &str, with_time: bool) -> Option<Instant> {
    if with_time {
        datetime(text.as_bytes())
    } else {
        date(text.as_bytes())
    }
}

fn bound<'a>(
    operator: Bound,
    scalar: Option<&str>,
    operand: &'a Json,
) -> Result<Check<'a>, Refusal<'a>> {
    let lowered = match scalar {
        Some("integer") => integer(operand).map(|value| Check::Integer(operator, value)),
        Some(scalar @ ("number" | "float32" | "float64")) => {
            number(operand, scalar).map(|value| Check::Number(operator, value))
        }
        Some("decimal") => operand
            .as_str()
            .map(|value| Check::Decimal(operator, value)),
        Some(scalar @ ("date" | "datetime")) => operand.as_str().and_then(|value| {
            let instant = if scalar == "date" {
                date(value.as_bytes())
            } else {
                datetime(value.as_bytes())
            };
            instant.map(|instant| Check::Instant(operator, value, instant))
        }),
        Some("duration") => return Err(Refusal::UnorderedSubject),
        _ => return Err(Refusal::NotApplicable),
    };
    lowered.ok_or(Refusal::InvalidOperand)
}

fn enumeration<'a>(scalar: Option<&str>, operands: &'a Json) -> Result<Check<'a>, Refusal<'a>> {
    let values = operands
        .get("values")
        .and_then(Json::as_array)
        .unwrap_or_default();
    let predicate: fn(&Json) -> bool = match scalar {
        Some("boolean") => |item| item.as_bool().is_some(),
        Some("integer") => |item| integer(item).is_some(),
        Some("number" | "float64") => |item| number(item, "float64").is_some(),
        Some("float32") => |item| number(item, "float32").is_some(),
        Some("decimal") => decimal,
        Some("date") => |item| {
            item.as_str()
                .is_some_and(|value| date(value.as_bytes()).is_some())
        },
        Some("string" | "bytes" | "datetime" | "duration" | "uuid") => {
            |item| item.as_str().is_some()
        }
        _ => return Err(Refusal::NotApplicable),
    };
    if values.iter().all(predicate) {
        Ok(Check::EnumValues(values))
    } else {
        Err(Refusal::InvalidOperand)
    }
}

/// The check of a format the generated crate decides: the four it parses with its
/// support types, and the two it matches with a pattern program. Every other
/// name is refused, as in the other targets.
#[implements("FR-057-AC-10", "FR-156-CON-2")]
fn format(name: &str) -> Option<Check<'_>> {
    let proved =
        |validator: &str| Some(Check::Pattern(name, Pattern::Proved(validator.to_owned())));
    let program = |source: &'static str| {
        patterns::lower(source)
            .ok()
            .map(|pattern| Check::Pattern(source, pattern))
    };
    match name {
        "agent-ix:uuid" => proved("Uuid"),
        "agent-ix:date" => proved("Date"),
        "agent-ix:date-time" => proved("DateTime"),
        "agent-ix:duration" => proved("Duration"),
        "agent-ix:email" | "iana:email" => program(crate::enforcement::EMAIL),
        "agent-ix:uri" | "iana:uri" => program(crate::enforcement::URI),
        _ => None,
    }
}

/// Lowers a single declared constraint using the Rust target's subject rules.
///
/// IR admission and target support are separate. This preserves the target's
/// refusals even for operands the shared reader accepts.
#[implements("FR-057-AC-2", "FR-057-AC-14")]
pub fn lower<'a>(
    constraint: &'a Json,
    kind: &str,
    scalar: Option<&str>,
) -> Result<Check<'a>, Refusal<'a>> {
    let scalar = scalar.filter(|_| kind == "scalar");
    let keyword = constraint
        .get("keyword")
        .and_then(Json::as_str)
        .unwrap_or_default();
    let operands = constraint.get("operands").unwrap_or(&NULL);
    let value = operands.get("value").unwrap_or(&NULL);
    match keyword {
        "min" => bound(Bound::Min, scalar, value),
        "max" => bound(Bound::Max, scalar, value),
        "exclusiveMin" => bound(Bound::ExclusiveMin, scalar, value),
        "exclusiveMax" => bound(Bound::ExclusiveMax, scalar, value),
        "minLength" | "maxLength" if matches!(scalar, Some("string" | "bytes")) => {
            let length = value
                .as_i64()
                .and_then(|length| u64::try_from(length).ok())
                .ok_or(Refusal::InvalidOperand)?;
            Ok(Check::Length(keyword == "minLength", length))
        }
        "pattern" if scalar == Some("string") => {
            let source = operands
                .get("regex")
                .and_then(Json::as_str)
                .unwrap_or_default();
            patterns::lower(source)
                .map(|pattern| Check::Pattern(source, pattern))
                .map_err(Refusal::UnsupportedPattern)
        }
        "format" if scalar == Some("string") => {
            let name = operands
                .get("name")
                .and_then(Json::as_str)
                .unwrap_or("undefined");
            format(name).ok_or(Refusal::UnknownFormat(name))
        }
        "enumValues" => enumeration(scalar, operands),
        "notEnumValues" if scalar == Some("string") => {
            let values = operands
                .get("values")
                .and_then(Json::as_array)
                .ok_or(Refusal::InvalidOperand)?;
            if values.is_empty() || !values.iter().all(|value| value.as_str().is_some()) {
                return Err(Refusal::InvalidOperand);
            }
            Ok(Check::NotEnumValues(values))
        }
        "nonEmpty"
            if matches!(scalar, Some("string" | "bytes")) || matches!(kind, "sequence" | "map") =>
        {
            Ok(Check::Nonempty)
        }
        "unique" if kind == "sequence" => Ok(Check::Unique),
        "minLength" | "maxLength" | "pattern" | "format" | "nonEmpty" | "unique" => {
            Err(Refusal::NotApplicable)
        }
        _ => Err(Refusal::UnknownKeyword),
    }
}

#[cfg(test)]
mod tests {
    use super::{lower, Bound, Check, Instant, Refusal};
    use agent_ix_semantic_ir::json::parse;
    use ix_trace_rs::trace;

    #[trace("FR-057-AC-2", "FR-057-AC-10", "FR-057-AC-14")]
    #[test]
    fn exact_bounds_and_backend_refusals_preserve_subject_semantics() {
        let shifted =
            parse(r#"{"keyword":"max","operands":{"value":"2019-12-31T23:00:00-05:00"}}"#).unwrap();
        let utc =
            parse(r#"{"keyword":"max","operands":{"value":"2020-01-01T00:00:00Z"}}"#).unwrap();
        assert_eq!(
            lower(&shifted, "scalar", Some("datetime")),
            Ok(Check::Instant(
                Bound::Max,
                "2019-12-31T23:00:00-05:00",
                Instant {
                    key: 1_577_869_462_000_000_000_000_000_000,
                    tail: String::new()
                }
            ))
        );
        assert_eq!(
            lower(&utc, "scalar", Some("datetime")),
            Ok(Check::Instant(
                Bound::Max,
                "2020-01-01T00:00:00Z",
                Instant {
                    key: 1_577_855_062_000_000_000_000_000_000,
                    tail: String::new()
                }
            ))
        );
        assert_eq!(
            lower(&shifted, "scalar", Some("duration")),
            Err(Refusal::UnorderedSubject)
        );
        let exact =
            parse(r#"{"keyword":"exclusiveMax","operands":{"value":"18446744073709551615"}}"#)
                .unwrap();
        assert_eq!(
            lower(&exact, "scalar", Some("integer")),
            Ok(Check::Integer(Bound::ExclusiveMax, "18446744073709551615"))
        );
        let range = parse(r#"{"keyword":"min","operands":{"value":0.1}}"#).unwrap();
        assert_eq!(
            lower(&range, "scalar", Some("float32")),
            Err(Refusal::InvalidOperand)
        );
        let day = |value: &str| {
            parse(&format!(
                r#"{{"keyword":"min","operands":{{"value":"{value}"}}}}"#
            ))
            .unwrap()
        };
        for value in ["0001-01-01", "2024-02-29", "9999-12-31"] {
            assert!(
                lower(&day(value), "scalar", Some("date")).is_ok(),
                "{value}"
            );
        }
        for value in [
            "0000-01-01",
            "2025-02-29",
            "2024-01-01T00:00:00Z",
            "2024-01-01Z",
        ] {
            assert_eq!(
                lower(&day(value), "scalar", Some("date")),
                Err(Refusal::InvalidOperand),
                "{value}"
            );
            let listed = parse(&format!(
                r#"{{"keyword":"enumValues","operands":{{"values":["2024-02-29","{value}"]}}}}"#
            ))
            .unwrap();
            assert_eq!(
                lower(&listed, "scalar", Some("date")),
                Err(Refusal::InvalidOperand),
                "{value}"
            );
        }
        let unique = parse(r#"{"keyword":"unique","operands":{}}"#).unwrap();
        assert_eq!(lower(&unique, "map", None), Err(Refusal::NotApplicable));
        assert_eq!(lower(&unique, "sequence", None), Ok(Check::Unique));
        let format =
            parse(r#"{"keyword":"format","operands":{"name":"agent-ix:plain-text"}}"#).unwrap();
        assert_eq!(
            lower(&format, "scalar", Some("string")),
            Err(Refusal::UnknownFormat("agent-ix:plain-text"))
        );
    }
}
