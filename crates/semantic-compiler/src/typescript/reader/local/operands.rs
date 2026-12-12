use agent_ix_semantic_ir::{json::Json, regex262};

use super::text;

pub(super) struct Defect {
    pub(super) code: &'static str,
    pub(super) member: Option<&'static str>,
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
            member: None,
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
            member: Some(member),
            message: "a bound operand is typed for the scalar its subject resolves to",
        });
    }
    if keyword == "pattern" && !regex262::compiles(text(operands, "regex").unwrap_or_default()) {
        return Some(Defect {
            code: "agent-ix.semantic-ir.INVALID_PATTERN",
            member: Some("regex"),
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
    if value == "0" {
        return true;
    }
    let digits = value.strip_prefix('-').unwrap_or(value);
    digits
        .as_bytes()
        .first()
        .is_some_and(|digit| digit.is_ascii_digit() && *digit != b'0')
        && digits.bytes().all(|digit| digit.is_ascii_digit())
        && value.parse::<i128>().is_ok()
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
