//! Published Rust mapping rows and their composed field representations.

use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::rules::is_canonical_integer;
use ix_trace_rs::implements;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const TABLE: &str = include_str!("../../data/rust-serde/mapping-table.json");
const SAFE_INTEGER: i128 = agent_ix_semantic_ir::schema::MAX_SAFE_INTEGER as i128;

#[derive(Deserialize)]
struct Table {
    rows: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    row_key: String,
    rust_form: Option<String>,
    support_type: Option<String>,
    serde_attributes: Vec<String>,
}

fn row(key: &str) -> Option<&'static Row> {
    static ROWS: OnceLock<BTreeMap<String, Row>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let table: Table = serde_json::from_str(TABLE).expect("valid published Rust mapping rows");
        table
            .rows
            .into_iter()
            .map(|row| (row.row_key.clone(), row))
            .collect()
    })
    .get(key)
}

/// Finds the admitted row for a primitive kind or a declared construct shape.
#[implements("FR-054-AC-1", "FR-054-AC-12")]
pub fn kind_row(kind: &str, shape: Option<&str>) -> Option<&'static str> {
    let key = shape.map_or_else(|| format!("kind:{kind}"), |shape| format!("shape:{shape}"));
    row(&key).map(|row| row.row_key.as_str())
}

/// Returns the generated support path or the Rust primitive named by a scalar row.
#[implements("FR-054-AC-2")]
pub fn scalar_base(scalar: &str) -> Option<String> {
    let row = row(&format!("scalar:{scalar}"))?;
    let base = row.rust_form.as_deref()?;
    if let Some(support) = row
        .support_type
        .as_deref()
        .or((scalar == "any").then_some(base))
    {
        Some(format!("crate::support::{support}"))
    } else {
        Some(base.to_owned())
    }
}

/// The Rust primitive and JSON wire choice for an admitted integer range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IntegerStorage {
    /// Rust primitive that holds the effective interval.
    pub primitive: &'static str,
    /// Whether the interval requires the decimal-string wire adapter.
    pub wide: bool,
}

/// Resolves the storage envelope of the effective canonical integer bounds.
///
/// Admission already checks the i128 spelling and range of the operands.
/// Saturation at i128 extrema preserves the storage choice for an exclusive
/// endpoint. The validation layer retains the original exact operator.
#[implements("FR-054-AC-21")]
pub fn integer_storage<'a>(constraints: impl IntoIterator<Item = &'a Json>) -> IntegerStorage {
    let mut lower: Option<i128> = None;
    let mut upper: Option<i128> = None;
    for entry in constraints {
        let Some(value) = entry
            .get("operands")
            .and_then(|node| node.get("value"))
            .and_then(Json::as_str)
            .filter(|value| is_canonical_integer(value))
            .and_then(|value| value.parse::<i128>().ok())
        else {
            continue;
        };
        match entry.get("keyword").and_then(Json::as_str) {
            Some(keyword @ ("min" | "exclusiveMin")) => {
                let bound = if keyword == "exclusiveMin" {
                    value.saturating_add(1)
                } else {
                    value
                };
                lower = Some(lower.map_or(bound, |previous| previous.max(bound)));
            }
            Some(keyword @ ("max" | "exclusiveMax")) => {
                let bound = if keyword == "exclusiveMax" {
                    value.saturating_sub(1)
                } else {
                    value
                };
                upper = Some(upper.map_or(bound, |previous| previous.min(bound)));
            }
            _ => {}
        }
    }
    let lower = lower.unwrap_or(-SAFE_INTEGER);
    let upper = upper.unwrap_or(SAFE_INTEGER);
    let primitive = if lower >= i128::from(i64::MIN) && upper <= i128::from(i64::MAX) {
        "i64"
    } else if lower >= 0 && upper <= i128::from(u64::MAX) {
        "u64"
    } else {
        "i128"
    };
    let safe = -SAFE_INTEGER..=SAFE_INTEGER;
    IntegerStorage {
        primitive,
        wide: !safe.contains(&lower) || !safe.contains(&upper),
    }
}

/// How one field's axes compose at the Rust and Serde boundaries.
#[derive(Debug, Eq, PartialEq)]
pub struct FieldMapping {
    /// The published mapping row supporting the emitted representation.
    pub row: &'static str,
    /// The full member type, with the element and all wrapping axes.
    pub rust_type: String,
    /// Serde attributes in their generated order.
    pub serde_attributes: Vec<String>,
}

/// Field mapping refusal produced before source rendering.
#[derive(Debug, Eq, PartialEq)]
pub enum FieldRefusal {
    /// An upper bound of zero cannot be round-tripped by Serde.
    UpperZero,
    /// The published table lacks the required row or Rust form.
    MissingRow(String),
}

/// Composes the independent field axes for one admitted field.
///
/// An absent upper bound means unbounded. The caller supplies a wire adapter
/// only for a native integer without a generated wrapper of its own.
#[implements(
    "FR-054-AC-3",
    "FR-054-AC-4",
    "FR-054-AC-10",
    "FR-054-AC-12",
    "FR-054-AC-24",
    "FR-054-AC-25"
)]
pub fn field(
    element: &str,
    upper: Option<i64>,
    nullable: bool,
    optional: bool,
    wide_native_integer: Option<&str>,
) -> Result<FieldMapping, FieldRefusal> {
    if upper == Some(0) {
        return Err(FieldRefusal::UpperZero);
    }
    let collection = upper.is_none_or(|upper| upper > 1);
    let cardinality = if collection { "collection" } else { "single" };
    let nullability = if nullable { "nullable" } else { "non-null" };
    let presence = if optional { "optional" } else { "required" };
    let key = format!("field:{cardinality}/{nullability}/{presence}");
    let row = row(&key)
        .filter(|row| row.rust_form.is_some())
        .ok_or(FieldRefusal::MissingRow(key))?;

    let rust_type = row
        .rust_form
        .as_deref()
        .unwrap_or_default()
        .replace("Nullable<", "crate::support::Nullable<")
        .replace('T', element);
    let mut serde_attributes: Vec<String> = row
        .serde_attributes
        .iter()
        .filter(|attribute| {
            wide_native_integer.is_none() || !attribute.starts_with("deserialize_with")
        })
        .map(|attribute| {
            attribute.replace(
                "\"present_or_absent\"",
                "\"crate::support::present_or_absent\"",
            )
        })
        .collect();
    if let Some(primitive) = wide_native_integer {
        let mut module = String::from("wide");
        if optional {
            module.push_str("_option");
        }
        if nullable {
            module.push_str("_nullable");
        }
        if collection {
            module.push_str("_vec");
        }
        if !nullable && !optional {
            module.push('_');
            module.push_str(primitive);
        }
        serde_attributes.push(format!("with = \"crate::support::{module}\""));
    }
    Ok(FieldMapping {
        row: &row.row_key,
        rust_type,
        serde_attributes,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        field, integer_storage, kind_row, scalar_base, FieldRefusal, IntegerStorage, TABLE,
    };
    use agent_ix_semantic_ir::json::parse;
    use ix_trace_rs::trace;
    use serde_json::Value;
    use std::collections::BTreeSet;

    #[trace(
        "FR-054-AC-1",
        "FR-054-AC-2",
        "FR-054-AC-3",
        "FR-054-AC-4",
        "FR-054-AC-10"
    )]
    #[test]
    fn published_kind_scalar_and_field_rows_drive_the_mapping() {
        let table: Value = serde_json::from_str(TABLE).unwrap();
        let mut forms = BTreeSet::new();
        for row in table["rows"].as_array().unwrap() {
            let key = row["rowKey"].as_str().unwrap();
            let selector = &row["selector"];
            match row["axis"].as_str().unwrap() {
                "kind" => assert_eq!(kind_row(selector.as_str().unwrap(), None), Some(key)),
                "shape" => assert_eq!(kind_row("", selector.as_str()), Some(key)),
                "scalar" => assert!(scalar_base(selector.as_str().unwrap()).is_some()),
                "field" if selector["upper"] == 0 => assert_eq!(
                    field("T", Some(0), false, false, None),
                    Err(FieldRefusal::UpperZero)
                ),
                "field" => {
                    let collection = selector["collection"].as_bool().unwrap();
                    let nullable = selector["nullable"].as_bool().unwrap();
                    let optional = selector["presence"] == "optional";
                    let upper = if collection { None } else { Some(1) };
                    let mapping =
                        field("crate::types::PaymentID", upper, nullable, optional, None).unwrap();
                    assert_eq!(mapping.row, key);
                    assert!(mapping.rust_type.contains("crate::types::PaymentID"));
                    assert!(forms.insert(mapping.rust_type.clone()));
                    if collection {
                        assert_eq!(
                            field(
                                "crate::types::PaymentID",
                                Some(10),
                                nullable,
                                optional,
                                None
                            )
                            .unwrap(),
                            mapping
                        );
                    }
                }
                _ => {}
            }
        }
        assert_eq!(forms.len(), 8);
        assert_eq!(
            scalar_base("any").as_deref(),
            Some("crate::support::SemanticValue")
        );
        assert_eq!(
            scalar_base("bytes").as_deref(),
            Some("crate::support::Bytes")
        );
        assert_eq!(kind_row("unmapped", None), None);
        assert_eq!(
            field("u64", None, true, true, Some("u64"))
                .unwrap()
                .serde_attributes,
            [
                "default",
                "skip_serializing_if = \"Option::is_none\"",
                "with = \"crate::support::wide_option_nullable_vec\""
            ]
        );
        let required = field("u64", None, true, false, Some("u64")).unwrap();
        assert_eq!(required.rust_type, "crate::support::Nullable<Vec<u64>>");
        assert_eq!(
            required.serde_attributes,
            ["with = \"crate::support::wide_nullable_vec\""]
        );
    }

    #[trace("FR-054-AC-21")]
    #[test]
    fn canonical_integer_bounds_select_the_native_storage_and_wire_adapter() {
        let constraints = parse(
            r#"[
            {"keyword":"min","operands":{"value":"0"}},
            {"keyword":"exclusiveMax","operands":{"value":"18446744073709551616"}}
        ]"#,
        )
        .unwrap();
        assert_eq!(
            integer_storage(constraints.as_array().unwrap()),
            IntegerStorage {
                primitive: "u64",
                wide: true
            }
        );
        assert_eq!(
            integer_storage([]),
            IntegerStorage {
                primitive: "i64",
                wide: false
            }
        );
        let max = parse(
            r#"[{"keyword":"max","operands":{"value":"170141183460469231731687303715884105727"}}]"#,
        )
        .unwrap();
        assert_eq!(
            integer_storage(max.as_array().unwrap()),
            IntegerStorage {
                primitive: "i128",
                wide: true
            }
        );
    }
}
