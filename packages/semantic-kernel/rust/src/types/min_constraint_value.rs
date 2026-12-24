//! MinConstraintValue
//!
//! Semantic identity: ix://agent-ix/semantic-core/MinConstraintValue.

use serde::{Deserialize, Serialize};

/// MinConstraintValue
///
/// Semantic identity: ix://agent-ix/semantic-core/MinConstraintValue.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value")]
pub enum MinConstraintValue {
    /// number
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/MinConstraintValue/variant/number.
    #[serde(rename = "number")]
    Number(crate::MinConstraintValueNumber),
    /// string
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/MinConstraintValue/variant/string.
    #[serde(rename = "string")]
    String(crate::MinConstraintValueString),
}

const VARIANTS: &[&str] = &["number", "string"];

impl<'de> Deserialize<'de> for MinConstraintValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(MinConstraintValueVisitor)
    }
}

struct MinConstraintValueVisitor;

impl<'de> serde::de::Visitor<'de> for MinConstraintValueVisitor {
    type Value = MinConstraintValue;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("an adjacently tagged MinConstraintValue")
    }

    fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let Some(member) = access.next_key::<String>()? else {
            return Err(serde::de::Error::custom(
                "an adjacently tagged MinConstraintValue requires kind",
            ));
        };
        let (tag, mut buffered) = match member.as_str() {
            "kind" => (access.next_value::<String>()?, None),
            "value" => {
                let value = access.next_value::<crate::support::BufferedPayload>()?;
                let Some(member) = access.next_key::<String>()? else {
                    return Err(serde::de::Error::missing_field("kind"));
                };
                if member != "kind" {
                    return Err(serde::de::Error::unknown_field(&member, &["kind"]));
                }
                (access.next_value::<String>()?, Some(value))
            }
            _ => return Err(serde::de::Error::unknown_field(&member, &["kind", "value"])),
        };
        let value = match tag.as_str() {
            "number" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                MinConstraintValue::Number(payload)
            }
            "string" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                MinConstraintValue::String(payload)
            }
            _ => return Err(serde::de::Error::unknown_variant(&tag, VARIANTS)),
        };
        if let Some(member) = access.next_key::<String>()? {
            return Err(serde::de::Error::unknown_field(&member, &[]));
        }
        Ok(value)
    }
}

impl MinConstraintValue {
    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}
