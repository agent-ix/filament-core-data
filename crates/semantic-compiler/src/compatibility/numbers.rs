use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use agent_ix_semantic_ir::schema::MAX_SAFE_INTEGER;
use agent_ix_semantic_ir::{
    compat::{bounded_domain_change, Classification},
    json::{parse, Json},
    rules::{is_canonical_integer, NATIVE_PREFIX},
};
use ix_trace_rs::implements;
use serde_json::Value;

use super::{array, same, Disposition};

#[derive(Default)]
pub(super) struct Subject<'a> {
    pub(super) scalar: Option<&'a str>,
    pub(super) constraints: Vec<&'a Value>,
    pub(super) decimal: Option<&'a Value>,
}

impl<'a> Subject<'a> {
    #[implements("FR-051-AC-28")]
    pub(super) fn resolve(types: &BTreeMap<&str, &'a Value>, identity: Option<&str>) -> Self {
        let mut result = Self::default();
        let mut visited = BTreeSet::new();
        let mut current = identity;
        while let Some(identity) = current.filter(|name| visited.insert(*name)) {
            let Some(declaration) = types.get(identity) else {
                result.scalar = match identity.strip_prefix(NATIVE_PREFIX) {
                    Some("Integer") => Some("integer"),
                    Some("Decimal") => Some("decimal"),
                    Some("Float32") => Some("float32"),
                    Some("Float64") => Some("float64"),
                    _ => None,
                };
                break;
            };
            result
                .constraints
                .extend(array(&declaration["constraints"]));
            result.decimal = result
                .decimal
                .or_else(|| declaration.get("decimal").filter(|value| !value.is_null()));
            match declaration["kind"].as_str() {
                Some("scalar") => {
                    result.scalar = declaration["scalar"].as_str();
                    break;
                }
                Some("alias") => current = declaration["target"].as_str(),
                _ => break,
            }
        }
        result
    }

    pub(super) fn is_wide(&self, local: &Value) -> bool {
        integer_interval(self.with_local(local)).is_wide()
    }

    fn with_local(&self, local: &'a Value) -> impl Iterator<Item = &'a Value> + '_ {
        self.constraints
            .iter()
            .copied()
            .chain(array(&local["constraints"]))
    }
}

pub(super) fn bounds_change(
    before: &Subject<'_>,
    after: &Subject<'_>,
    original: &Value,
    changed: &Value,
) -> Option<Disposition> {
    let before_policy = original
        .get("decimal")
        .filter(|policy| !policy.is_null())
        .or(before.decimal);
    let after_policy = changed
        .get("decimal")
        .filter(|policy| !policy.is_null())
        .or(after.decimal);
    if before.scalar != after.scalar || before_policy != after_policy {
        return None;
    }
    let parse_constraints = |constraints: Vec<&Value>| -> Option<Vec<Json>> {
        constraints
            .iter()
            .map(|constraint| parse(&constraint.to_string()).ok())
            .collect()
    };
    let previous = parse_constraints(before.with_local(original).collect())?;
    let next = parse_constraints(after.with_local(changed).collect())?;
    let decimal = before_policy.and_then(|policy| parse(&policy.to_string()).ok());
    Some(
        match bounded_domain_change(
            before.scalar?,
            decimal.as_ref(),
            &previous.iter().collect::<Vec<_>>(),
            &next.iter().collect::<Vec<_>>(),
        )? {
            Classification::Breaking => Disposition::Breaking,
            Classification::Additive => Disposition::Additive,
            Classification::Patch => Disposition::Patch,
            _ => return None,
        },
    )
}

pub(super) fn scalar_change(before: Option<&str>, after: Option<&str>) -> Option<Disposition> {
    if before == after {
        return None;
    }
    Some(match (before, after) {
        (Some("date"), Some("datetime")) | (Some("float32"), Some("float64")) => {
            Disposition::Conditional
        }
        _ => Disposition::Breaking,
    })
}

pub(super) fn decimal_policy_change(
    before: Option<&Value>,
    after: Option<&Value>,
) -> Option<Disposition> {
    if same(
        before.unwrap_or(&Value::Null),
        after.unwrap_or(&Value::Null),
    ) {
        return None;
    }
    let digits = |policy: &Value| -> Option<(u64, u64)> {
        let scale = policy["scale"].as_u64()?;
        let precision = policy["precision"].as_u64()?;
        Some((scale, precision.checked_sub(scale)?))
    };
    Some(match (before.and_then(digits), after.and_then(digits)) {
        (Some((old_scale, old_whole)), Some((new_scale, new_whole)))
            if new_scale >= old_scale && new_whole >= old_whole =>
        {
            Disposition::Conditional
        }
        _ => Disposition::Breaking,
    })
}

pub(super) fn reference_change(
    original: &Value,
    changed: &Value,
    old_subject: &Subject<'_>,
    new_subject: &Subject<'_>,
) -> Disposition {
    if let Some(disposition) = scalar_change(old_subject.scalar, new_subject.scalar) {
        return disposition;
    }
    match old_subject.scalar {
        Some("integer") => {
            let before = integer_interval(old_subject.with_local(original));
            let after = integer_interval(new_subject.with_local(changed));
            if before.is_wide() == after.is_wide()
                && before != after
                && after.lower <= before.lower
                && after.upper >= before.upper
            {
                return Disposition::Conditional;
            }
        }
        Some("decimal") => {
            let policy = decimal_policy_change(
                original
                    .get("decimal")
                    .filter(|value| !value.is_null())
                    .or(old_subject.decimal),
                changed
                    .get("decimal")
                    .filter(|value| !value.is_null())
                    .or(new_subject.decimal),
            );
            let before = decimal_interval(old_subject.with_local(original));
            let after = decimal_interval(new_subject.with_local(changed));
            let lower = compare_limit(after.0, before.0, true);
            let upper = compare_limit(after.1, before.1, false);
            let widened = lower != Ordering::Greater
                && upper != Ordering::Less
                && (lower != Ordering::Equal || upper != Ordering::Equal);
            let tightened = lower == Ordering::Greater || upper == Ordering::Less;
            if policy != Some(Disposition::Breaking)
                && !tightened
                && (widened || policy == Some(Disposition::Conditional))
            {
                return Disposition::Conditional;
            }
        }
        _ => {}
    }
    Disposition::Breaking
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum IntegerEndpoint {
    BelowMinimum,
    Finite(i128),
    AboveMaximum,
}

#[derive(Debug, Eq, PartialEq)]
struct IntegerInterval {
    lower: IntegerEndpoint,
    upper: IntegerEndpoint,
}

impl IntegerInterval {
    fn is_wide(&self) -> bool {
        let safe = IntegerEndpoint::Finite(-i128::from(MAX_SAFE_INTEGER))
            ..=IntegerEndpoint::Finite(i128::from(MAX_SAFE_INTEGER));
        !safe.contains(&self.lower) || !safe.contains(&self.upper)
    }
}

fn integer_bound(value: &Value) -> Option<i128> {
    let text = value.as_str().filter(|text| is_canonical_integer(text))?;
    text.parse().ok()
}

fn integer_interval<'a>(constraints: impl Iterator<Item = &'a Value>) -> IntegerInterval {
    use IntegerEndpoint::{AboveMaximum, BelowMinimum, Finite};
    let mut lower: Option<IntegerEndpoint> = None;
    let mut upper: Option<IntegerEndpoint> = None;
    for constraint in constraints {
        let Some(value) = integer_bound(&constraint["operands"]["value"]) else {
            continue;
        };
        match constraint["keyword"].as_str() {
            Some("min" | "exclusiveMin") => {
                let value = if constraint["keyword"] == "exclusiveMin" {
                    value.checked_add(1).map_or(AboveMaximum, Finite)
                } else {
                    Finite(value)
                };
                lower = Some(lower.map_or(value, |current| current.max(value)));
            }
            Some("max" | "exclusiveMax") => {
                let value = if constraint["keyword"] == "exclusiveMax" {
                    value.checked_sub(1).map_or(BelowMinimum, Finite)
                } else {
                    Finite(value)
                };
                upper = Some(upper.map_or(value, |current| current.min(value)));
            }
            _ => {}
        }
    }
    IntegerInterval {
        lower: lower.unwrap_or(Finite(-i128::from(MAX_SAFE_INTEGER))),
        upper: upper.unwrap_or(Finite(i128::from(MAX_SAFE_INTEGER))),
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Decimal<'a> {
    negative: bool,
    whole: &'a str,
    fraction: &'a str,
}

impl<'a> Decimal<'a> {
    fn read(value: &'a Value) -> Option<Self> {
        let text = value.as_str()?;
        let (negative, magnitude) = text
            .strip_prefix('-')
            .map_or((false, text), |tail| (true, tail));
        let (whole, fraction) = match magnitude.split_once('.') {
            Some((whole, fraction))
                if fraction.bytes().all(|digit| digit.is_ascii_digit())
                    && fraction
                        .as_bytes()
                        .last()
                        .is_some_and(|digit| *digit != b'0') =>
            {
                (whole, fraction)
            }
            Some(_) => return None,
            None => (magnitude, ""),
        };
        if !is_canonical_integer(whole)
            || whole.starts_with('-')
            || (negative && whole == "0" && fraction.is_empty())
        {
            return None;
        }
        Some(Self {
            negative,
            whole,
            fraction,
        })
    }

    fn compare(self, other: Self) -> Ordering {
        match (self.negative, other.negative) {
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            _ => {
                // Canonical fractions have no trailing zero. Lexical order
                // therefore compares them as though padded to the same scale.
                let magnitude = self
                    .whole
                    .len()
                    .cmp(&other.whole.len())
                    .then_with(|| self.whole.cmp(other.whole))
                    .then_with(|| self.fraction.cmp(other.fraction));
                if self.negative {
                    magnitude.reverse()
                } else {
                    magnitude
                }
            }
        }
    }
}

pub(super) fn is_bound(keyword: &Value) -> bool {
    matches!(
        keyword.as_str(),
        Some("min" | "max" | "exclusiveMin" | "exclusiveMax")
    )
}

pub(super) fn is_lower_bound(keyword: &Value) -> bool {
    matches!(keyword.as_str(), Some("min" | "exclusiveMin"))
}

#[derive(Clone, Copy)]
struct DecimalLimit<'a> {
    value: Decimal<'a>,
    exclusive: bool,
}

fn decimal_interval<'a>(
    constraints: impl Iterator<Item = &'a Value>,
) -> (Option<DecimalLimit<'a>>, Option<DecimalLimit<'a>>) {
    let mut lower = None;
    let mut upper = None;
    for constraint in constraints.filter(|constraint| is_bound(&constraint["keyword"])) {
        let Some(value) = Decimal::read(&constraint["operands"]["value"]) else {
            continue;
        };
        let exclusive = matches!(
            constraint["keyword"].as_str(),
            Some("exclusiveMin" | "exclusiveMax")
        );
        let next = Some(DecimalLimit { value, exclusive });
        if is_lower_bound(&constraint["keyword"]) {
            if compare_limit(next, lower, true) == Ordering::Greater {
                lower = next;
            }
        } else if compare_limit(next, upper, false) == Ordering::Less {
            upper = next;
        }
    }
    (lower, upper)
}

fn compare_limit(
    left: Option<DecimalLimit<'_>>,
    right: Option<DecimalLimit<'_>>,
    lower: bool,
) -> Ordering {
    let compare_exclusivity = |order: Ordering| {
        if lower {
            order
        } else {
            order.reverse()
        }
    };
    match (left, right) {
        (Some(left), Some(right)) => left
            .value
            .compare(right.value)
            .then_with(|| compare_exclusivity(left.exclusive.cmp(&right.exclusive))),
        (Some(_), None) => compare_exclusivity(Ordering::Greater),
        (None, Some(_)) => compare_exclusivity(Ordering::Less),
        (None, None) => Ordering::Equal,
    }
}
