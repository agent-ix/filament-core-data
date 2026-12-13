use agent_ix_semantic_ir::{json::Json, regex262};

use super::text;

/// Where a defect is reported, under the constraint object.
pub(super) enum Site {
    Constraint,
    Keyword,
    Operand(&'static str),
}

pub(super) struct Defect {
    pub(super) code: &'static str,
    pub(super) site: Site,
    pub(super) message: &'static str,
}

pub(super) fn check(constraint: &Json, kind: Option<&str>, scalar: Option<&str>) -> Option<Defect> {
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
        "min" | "max" | "exclusiveMin" | "exclusiveMax" if !valid_bound(scalar?, value) => {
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
        return Some(Defect {
            code: "agent-ix.semantic-ir.INVALID_OPERAND",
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

fn valid_bound(kind: &str, value: Option<&Json>) -> bool {
    let Some(value) = value else {
        return false;
    };
    match kind {
        "integer" => value.as_str().is_some_and(integer),
        "decimal" => value.as_str().is_some_and(decimal),
        "float32" | "float64" | "number" => value.as_f64().is_some_and(f64::is_finite),
        "date" | "datetime" | "duration" => value.as_str().is_some(),
        _ => false,
    }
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

/// Decides a constraint whose subject is a quantity: only `min` and `max` state
/// a bound, and the bound is a canonical rational string within `i128`.
pub(super) fn quantity_bound(constraint: &Json) -> Option<Defect> {
    let keyword = text(constraint, "keyword")?;
    if !matches!(keyword, "min" | "max") {
        return Some(Defect {
            code: "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE",
            site: Site::Keyword,
            message: "only min and max state a bound on a quantity",
        });
    }
    let bound = constraint
        .get("operands")
        .and_then(|operands| operands.get("value"))
        .and_then(Json::as_str);
    let code = match bound.map_or(Err(INVALID_OPERAND), rational) {
        Ok(()) => return None,
        Err(code) => code,
    };
    Some(Defect {
        code,
        site: Site::Operand("value"),
        message: "a quantity bound is a canonical rational string",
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
