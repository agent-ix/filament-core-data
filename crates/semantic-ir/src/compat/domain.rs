use std::collections::BTreeSet;

use ix_trace_rs::implements;

use crate::{
    json::{to_canonical_string, Json},
    rules::{is_canonical_integer, native_scalar},
    schema::MAX_SAFE_INTEGER,
};

use super::Classification;

struct Interval {
    lower: i128,
    upper: i128,
    wide: bool,
}

/// A constraint keyword change retains its own compatibility rule even if
/// the new predicate admits exactly the same values.
pub fn constraint_keyword_changed(before: &[Json], after: &[Json]) -> bool {
    before.iter().any(|old| {
        let Some(identity) = old.get("identity").and_then(Json::as_str) else {
            return false;
        };
        after.iter().any(|new| {
            new.get("identity").and_then(Json::as_str) == Some(identity)
                && old.get("keyword") != new.get("keyword")
        })
    })
}

/// Compares the complete constraint sets for a supported scalar. An unknown
/// predicate can exclude the apparent witness, so it leaves the change undecided.
#[implements("FR-051-AC-44")]
pub fn bounded_domain_change(
    scalar: &str,
    decimal: Option<&Json>,
    before: &[&Json],
    after: &[&Json],
) -> Option<Classification> {
    let before = interval(scalar, decimal, before)?;
    let after = interval(scalar, decimal, after)?;
    let before_empty = before.lower > before.upper;
    let after_empty = after.lower > after.upper;
    Some(if before_empty && after_empty {
        Classification::Patch
    } else if before_empty {
        Classification::Additive
    } else if after_empty
        || before.wide != after.wide
        || after.lower > before.lower
        || after.upper < before.upper
    {
        Classification::Breaking
    } else if after.lower < before.lower || after.upper > before.upper {
        Classification::Additive
    } else {
        Classification::Patch
    })
}

fn interval(scalar: &str, decimal: Option<&Json>, constraints: &[&Json]) -> Option<Interval> {
    let safe = i128::from(MAX_SAFE_INTEGER);
    let (scale, limit) = match scalar {
        "decimal" => {
            let policy = decimal?;
            let precision = u32::try_from(policy.get("precision")?.as_i64()?).ok()?;
            let scale = u32::try_from(policy.get("scale")?.as_i64()?).ok()?;
            if !(1..=38).contains(&precision) || scale > precision {
                return None;
            }
            (scale, 10_i128.checked_pow(precision)?.checked_sub(1)?)
        }
        "integer" => (0, safe),
        "string" => (0, i128::MAX),
        _ => return None,
    };
    let mut lower = None::<i128>;
    let mut upper = None::<i128>;
    let mut empty = false;
    for constraint in constraints {
        let keyword = constraint.get("keyword")?.as_str()?;
        let operands = constraint.get("operands")?;
        let operand = operands.get("value");
        let operand_count = operands.as_object()?.len();
        if operand_count != usize::from(keyword != "nonEmpty") {
            return None;
        }
        let (minimum, value) = match (scalar, keyword) {
            ("string", "nonEmpty") => (true, 1),
            ("string", "minLength" | "maxLength") => {
                (keyword == "minLength", i128::from(operand?.as_i64()?))
            }
            ("integer" | "decimal", "min" | "max" | "exclusiveMin" | "exclusiveMax") => {
                let text = operand?.as_str()?;
                let value = if scalar == "integer" {
                    if !is_canonical_integer(text) {
                        return None;
                    }
                    text.parse().ok()?
                } else {
                    scaled_decimal(text, scale)?
                };
                match keyword {
                    "min" => (true, value),
                    "max" => (false, value),
                    "exclusiveMin" => {
                        let Some(successor) = value.checked_add(1) else {
                            empty = true;
                            continue;
                        };
                        (true, successor)
                    }
                    _ => {
                        let Some(predecessor) = value.checked_sub(1) else {
                            empty = true;
                            continue;
                        };
                        (false, predecessor)
                    }
                }
            }
            _ => return None,
        };
        if minimum {
            lower = Some(lower.map_or(value, |bound| bound.max(value)));
        } else {
            upper = Some(upper.map_or(value, |bound| bound.min(value)));
        }
    }
    if empty {
        return Some(Interval {
            lower: 1,
            upper: 0,
            wide: scalar == "integer",
        });
    }
    let wide = scalar == "integer"
        && [lower, upper]
            .into_iter()
            .flatten()
            .any(|bound| !(-safe..=safe).contains(&bound));
    let (lower, upper) = match scalar {
        "integer" => (lower.unwrap_or(-safe), upper.unwrap_or(safe)),
        "string" => (lower.unwrap_or(0).max(0), upper.unwrap_or(limit)),
        _ => (
            lower.unwrap_or(-limit).max(-limit),
            upper.unwrap_or(limit).min(limit),
        ),
    };
    Some(Interval { lower, upper, wide })
}

fn scaled_decimal(text: &str, scale: u32) -> Option<i128> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let whole = whole.strip_prefix('-').unwrap_or(whole);
    let remaining = usize::try_from(scale).ok()?.checked_sub(fraction.len())?;
    let coefficient: i128 = format!("{whole}{fraction}{}", "0".repeat(remaining))
        .parse()
        .ok()?;
    Some(if text.starts_with('-') {
        -coefficient
    } else {
        coefficient
    })
}

struct Alias<'a> {
    terminal: &'a str,
    scalar: Option<&'a str>,
    constraints: Vec<&'a Json>,
    unit: Option<&'a Json>,
    decimal: Option<&'a Json>,
}

fn alias<'a>(start: &'a str, lookup: impl Fn(&str) -> Option<&'a Json>) -> Option<Alias<'a>> {
    let mut result = Alias {
        terminal: start,
        scalar: None,
        constraints: Vec::new(),
        unit: None,
        decimal: None,
    };
    let mut visited = BTreeSet::new();
    while visited.insert(result.terminal) {
        let Some(node) = lookup(result.terminal) else {
            if result.terminal == "ix://filament/native/Rational" {
                return Some(result);
            }
            result.scalar = native_scalar(result.terminal);
            return result.scalar.map(|_| result);
        };
        if let Some(constraints) = node.get("constraints").and_then(Json::as_array) {
            result.constraints.extend(constraints);
        }
        result.unit = result.unit.or_else(|| node.get("unit"));
        result.decimal = result.decimal.or_else(|| node.get("decimal"));
        match node.get("kind").and_then(Json::as_str) {
            Some("alias") => result.terminal = node.get("target")?.as_str()?,
            Some("reference") => return None,
            _ => {
                result.scalar = node.get("scalar").and_then(Json::as_str);
                return Some(result);
            }
        }
    }
    None
}

/// The disposition of an edited constraint list, from the change of its domain.
///
/// `prior` and `next` are the lists the edited node declares. A widened domain
/// is `conditional`, except that a string length bound which was only removed
/// is `additive`.
#[implements("FR-051-AC-44", "FR-051-AC-47")]
pub fn edited_bounds_change<'a>(
    before: &'a str,
    after: &'a str,
    old_lookup: impl Fn(&str) -> Option<&'a Json>,
    new_lookup: impl Fn(&str) -> Option<&'a Json> + Copy,
    before_local: &[&'a Json],
    after_local: &[&'a Json],
    (prior, next): (&[Json], &[Json]),
) -> Option<Classification> {
    let change = referenced_bounds_change(
        before,
        after,
        old_lookup,
        new_lookup,
        before_local,
        after_local,
    )?;
    if change != Classification::Additive {
        return Some(change);
    }
    let content = |constraint: &Json| {
        ["identity", "keyword", "operands"]
            .map(|member| constraint.get(member).map(to_canonical_string))
    };
    let kept: BTreeSet<_> = prior.iter().map(content).collect();
    let only_removed = next.iter().all(|entry| kept.contains(&content(entry)));
    let string = alias(after, new_lookup)?.scalar == Some("string");
    Some(if string && only_removed {
        Classification::Additive
    } else {
        Classification::Conditional
    })
}

/// Compares supported bounds including constraints inherited through aliases.
pub fn referenced_bounds_change<'a>(
    before: &'a str,
    after: &'a str,
    old_lookup: impl Fn(&str) -> Option<&'a Json>,
    new_lookup: impl Fn(&str) -> Option<&'a Json>,
    before_local: &[&'a Json],
    after_local: &[&'a Json],
) -> Option<Classification> {
    let mut before = alias(before, old_lookup)?;
    let mut after = alias(after, new_lookup)?;
    if before.scalar != after.scalar || before.decimal != after.decimal {
        return None;
    }
    before.constraints.extend(before_local);
    after.constraints.extend(after_local);
    bounded_domain_change(
        before.scalar?,
        before.decimal,
        &before.constraints,
        &after.constraints,
    )
}

/// Classifies a changed reference when both sides resolve through aliases to
/// the same terminal type. Other references stay with the caller's rules.
#[implements("FR-051-AC-27", "FR-051-AC-40")]
pub fn alias_domain_change<'a>(
    before: &'a str,
    after: &'a str,
    old_lookup: impl Fn(&str) -> Option<&'a Json>,
    new_lookup: impl Fn(&str) -> Option<&'a Json>,
    before_local: &[&'a Json],
    after_local: &[&'a Json],
) -> Option<Classification> {
    let mut before = alias(before, old_lookup)?;
    let mut after = alias(after, new_lookup)?;
    if before.terminal != after.terminal
        || before.scalar != after.scalar
        || before.unit != after.unit
        || before.decimal != after.decimal
    {
        return None;
    }
    before.constraints.extend(before_local);
    after.constraints.extend(after_local);
    let keys = |constraints: &[&Json]| {
        constraints
            .iter()
            .map(|constraint| {
                [
                    constraint.get("keyword").map(to_canonical_string),
                    constraint.get("operands").map(to_canonical_string),
                ]
            })
            .collect::<BTreeSet<_>>()
    };
    let old_keys = keys(&before.constraints);
    let new_keys = keys(&after.constraints);
    if old_keys == new_keys {
        return Some(Classification::Patch);
    }
    let bounded = before.scalar.and_then(|scalar| {
        bounded_domain_change(
            scalar,
            before.decimal,
            &before.constraints,
            &after.constraints,
        )
    });
    Some(match bounded {
        Some(Classification::Breaking) => Classification::Breaking,
        Some(Classification::Additive) => Classification::Additive,
        _ if old_keys.is_superset(&new_keys) => Classification::Additive,
        _ => Classification::Conditional,
    })
}
