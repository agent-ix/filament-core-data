use agent_ix_semantic_ir::{json::Json, regex262};

use ix_trace_rs::implements;

use super::text;

/// Where a defect is reported, under the constraint object.
pub(super) enum Site {
    Constraint,
    Keyword,
    Operand(&'static str),
    /// One item of the `values` operand.
    Item(usize),
}

pub(super) struct Defect {
    pub(super) code: &'static str,
    pub(super) site: Site,
    pub(super) message: &'static str,
}

/// A decimal policy: `precision` and `scale`.
pub(super) type Policy = (i64, i64);

#[implements("FR-144-AC-29")]
pub(super) fn check(
    constraint: &Json,
    kind: Option<&str>,
    scalar: Option<&str>,
    policy: Option<Policy>,
) -> Option<Defect> {
    let keyword = text(constraint, "keyword")?;
    let applied = match keyword {
        "min" | "max" | "exclusiveMin" | "exclusiveMax" => scalar.is_some_and(ordered),
        "minLength" | "maxLength" => matches!(scalar, Some("string" | "bytes")),
        "pattern" | "format" => scalar == Some("string"),
        "enumValues" => scalar.is_some_and(|scalar| scalar != "any"),
        "nonEmpty" => {
            matches!(scalar, Some("string" | "bytes")) || matches!(kind, Some("sequence" | "map"))
        }
        "unique" => kind == Some("sequence"),
        _ => false,
    };
    if !applied {
        return Some(Defect {
            code: "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE",
            site: Site::Constraint,
            message: "a constraint keyword applies to the kind its subject resolves to",
        });
    }
    let operands = constraint.get("operands")?;
    let value = operands.get("value");
    let invalid = match keyword {
        "min" | "max" | "exclusiveMin" | "exclusiveMax" if !valid_bound(scalar?, value, policy) => {
            Some("value")
        }
        "minLength" | "maxLength"
            if !value.and_then(Json::as_i64).is_some_and(|value| value >= 0) =>
        {
            Some("value")
        }
        "enumValues"
            if !operands
                .get("values")
                .and_then(Json::as_array)
                .is_some_and(|values| !values.is_empty()) =>
        {
            Some("values")
        }
        _ => None,
    };
    if let Some(member) = invalid {
        // An integer bound spelled canonically but past i128 has its own code.
        let outside = scalar == Some("integer")
            && member == "value"
            && value
                .and_then(Json::as_str)
                .is_some_and(|text| integer_shape(text) && !integer(text));
        return Some(Defect {
            code: if outside {
                OUTSIDE_I128
            } else {
                INVALID_OPERAND
            },
            site: Site::Operand(member),
            message: "a bound operand is typed for the scalar its subject resolves to",
        });
    }
    if keyword == "pattern" && !regex262::compiles(text(operands, "regex").unwrap_or_default()) {
        return Some(Defect {
            code: "agent-ix.semantic-ir.INVALID_PATTERN",
            site: Site::Operand("regex"),
            message: "a pattern operand compiles under the declared dialect",
        });
    }
    None
}

fn ordered(scalar: &str) -> bool {
    matches!(
        scalar,
        "integer" | "number" | "decimal" | "float32" | "float64" | "date" | "datetime" | "duration"
    )
}

fn valid_bound(kind: &str, value: Option<&Json>, policy: Option<Policy>) -> bool {
    let Some(value) = value else {
        return false;
    };
    match kind {
        "integer" => value.as_str().is_some_and(integer),
        "decimal" => value
            .as_str()
            .is_some_and(|text| decimal(text) && policy.is_some_and(|p| within_policy(text, p))),
        "float32" | "float64" | "number" => value.as_f64().is_some_and(f64::is_finite),
        "date" | "datetime" | "duration" => value.as_str().is_some(),
        _ => false,
    }
}

/// Whether a canonical decimal string has at most `precision - scale` integer
/// digits and at most `scale` fraction digits, a leading `0` not counted.
fn within_policy(value: &str, (precision, scale): Policy) -> bool {
    let unsigned = value.strip_prefix('-').unwrap_or(value);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let integer_digits = if whole == "0" { 0 } else { whole.len() as i64 };
    integer_digits <= precision - scale && fraction.len() as i64 <= scale
}

/// Decides each item of an `enumValues` operand against the subject scalar: a
/// canonical integer string, a canonical decimal string within the policy, or
/// a finite JSON number (exactly a binary32 value on `float32`).
#[implements("FR-144-AC-30", "FR-144-AC-36")]
pub(super) fn enum_items(
    constraint: &Json,
    scalar: Option<&str>,
    policy: Option<Policy>,
) -> Vec<Defect> {
    let items = constraint
        .get("operands")
        .and_then(|operands| operands.get("values"))
        .and_then(Json::as_array)
        .unwrap_or_default();
    let mut found = Vec::new();
    for (position, item) in items.iter().enumerate() {
        let code = match scalar {
            Some("integer") => match item.as_str() {
                Some(text) if integer_shape(text) && integer(text) => continue,
                Some(text) if integer_shape(text) => OUTSIDE_I128,
                _ => INVALID_OPERAND,
            },
            Some("decimal") => {
                if item.as_str().is_some_and(|text| {
                    decimal(text) && policy.is_some_and(|p| within_policy(text, p))
                }) {
                    continue;
                }
                INVALID_OPERAND
            }
            Some("float32") => {
                if item
                    .as_f64()
                    .is_some_and(|number| number.is_finite() && f64::from(number as f32) == number)
                {
                    continue;
                }
                INVALID_OPERAND
            }
            Some("float64") => {
                if item.as_f64().is_some_and(f64::is_finite) {
                    continue;
                }
                INVALID_OPERAND
            }
            Some("boolean") => {
                if item.as_bool().is_some() {
                    continue;
                }
                INVALID_OPERAND
            }
            _ => continue,
        };
        found.push(Defect {
            code,
            site: Site::Item(position),
            message: "an enumerated value is spelled for the scalar its subject resolves to",
        });
    }
    found
}

fn integer(value: &str) -> bool {
    integer_shape(value) && value.parse::<i128>().is_ok()
}

/// Whether `value` is spelled as a canonical integer, whatever its magnitude.
fn integer_shape(value: &str) -> bool {
    if value == "0" {
        return true;
    }
    let digits = value.strip_prefix('-').unwrap_or(value);
    digits
        .as_bytes()
        .first()
        .is_some_and(|digit| digit.is_ascii_digit() && *digit != b'0')
        && digits.bytes().all(|digit| digit.is_ascii_digit())
}

fn decimal(value: &str) -> bool {
    let Some((whole, fraction)) = value.split_once('.') else {
        if value == "0" {
            return true;
        }
        let digits = value.strip_prefix('-').unwrap_or(value);
        return digits
            .as_bytes()
            .first()
            .is_some_and(|digit| digit.is_ascii_digit() && *digit != b'0')
            && digits.bytes().all(|digit| digit.is_ascii_digit());
    };
    let whole = whole.strip_prefix('-').unwrap_or(whole);
    (whole == "0"
        || (whole
            .as_bytes()
            .first()
            .is_some_and(|digit| digit.is_ascii_digit() && *digit != b'0')
            && whole.bytes().all(|digit| digit.is_ascii_digit())))
        && fraction
            .as_bytes()
            .last()
            .is_some_and(|digit| digit.is_ascii_digit() && *digit != b'0')
        && fraction.bytes().all(|digit| digit.is_ascii_digit())
}

/// Decides a constraint whose subject is a quantity or a clock: only `min` and
/// `max` state a bound, and the bound is a canonical rational string within
/// `i128`, non-negative for a clock.
pub(super) fn rational_bound(constraint: &Json, clock: bool) -> Option<Defect> {
    let keyword = text(constraint, "keyword")?;
    if !matches!(keyword, "min" | "max") {
        return Some(Defect {
            code: "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE",
            site: Site::Keyword,
            message: "only min and max state a bound on a quantity or a clock",
        });
    }
    let bound = constraint
        .get("operands")
        .and_then(|operands| operands.get("value"))
        .and_then(Json::as_str);
    let code = match bound.map_or(Err(INVALID_OPERAND), rational) {
        Ok(()) if clock && bound.is_some_and(|text| text.starts_with('-')) => INVALID_OPERAND,
        Ok(()) => return None,
        Err(code) => code,
    };
    Some(Defect {
        code,
        site: Site::Operand("value"),
        message: "a quantity or clock bound is a canonical rational string",
    })
}

/// Decides a quantity bound: `Ok` for a canonical rational within `i128`, otherwise the
/// code that refuses it, `INTEGER_OUTSIDE_I128` when a canonically spelled part is too large.
fn rational(value: &str) -> Result<(), &'static str> {
    let Some((numerator, denominator)) = value.split_once('/') else {
        return whole(value);
    };
    if [numerator, denominator]
        .into_iter()
        .any(|part| integer_shape(part) && !integer(part))
    {
        return Err(OUTSIDE_I128);
    }
    if !integer(numerator) || !integer(denominator) {
        return Err(INVALID_OPERAND);
    }
    let (Ok(numerator), Ok(denominator)) = (numerator.parse::<i128>(), denominator.parse::<i128>())
    else {
        return Err(INVALID_OPERAND);
    };
    let (mut left, mut right) = (numerator.unsigned_abs(), denominator.unsigned_abs());
    while right != 0 {
        (left, right) = (right, left % right);
    }
    if numerator != 0 && denominator >= 2 && left == 1 {
        Ok(())
    } else {
        Err(INVALID_OPERAND)
    }
}

fn whole(value: &str) -> Result<(), &'static str> {
    match (integer_shape(value), integer(value)) {
        (_, true) => Ok(()),
        (true, false) => Err(OUTSIDE_I128),
        _ => Err(INVALID_OPERAND),
    }
}

const INVALID_OPERAND: &str = "agent-ix.semantic-ir.INVALID_OPERAND";
const OUTSIDE_I128: &str = "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128";

const INVALID_DEFAULT_VALUE: &str = "agent-ix.semantic-ir.INVALID_DEFAULT_VALUE";

/// Decides a field's `defaultValue` against the numeric scalar its subject
/// resolves to: `None` when it is spelled for the scalar and, for a decimal,
/// inside the policy; a collection default is judged item by item. A `null`
/// default and a default over a scalar that is not numeric are not judged.
#[implements("FR-144-AC-42", "FR-144-AC-43")]
pub(super) fn default_value(
    value: &Json,
    scalar: Option<&str>,
    policy: Option<Policy>,
) -> Option<&'static str> {
    if matches!(value, Json::Null) {
        return None;
    }
    let items = value
        .as_array()
        .map_or_else(|| std::slice::from_ref(value), |items| items);
    let mut found = None;
    for item in items {
        let code = match scalar? {
            "integer" => match item.as_str() {
                Some(text) if integer(text) => continue,
                Some(text) if integer_shape(text) => OUTSIDE_I128,
                _ => INVALID_DEFAULT_VALUE,
            },
            "decimal" => {
                if item.as_str().is_some_and(|text| {
                    decimal(text) && policy.is_some_and(|p| within_policy(text, p))
                }) {
                    continue;
                }
                INVALID_DEFAULT_VALUE
            }
            "float32" => {
                if item
                    .as_f64()
                    .is_some_and(|number| number.is_finite() && f64::from(number as f32) == number)
                {
                    continue;
                }
                INVALID_DEFAULT_VALUE
            }
            "float64" => {
                if item.as_f64().is_some_and(f64::is_finite) {
                    continue;
                }
                INVALID_DEFAULT_VALUE
            }
            _ => return None,
        };
        if code == OUTSIDE_I128 {
            return Some(code);
        }
        found = Some(code);
    }
    found
}
