//! ExclusiveMaxConstraintValue
//!
//! Semantic identity: ix://agent-ix/semantic-core/ExclusiveMaxConstraintValue.

use serde::{Deserialize, Serialize};

/// ExclusiveMaxConstraintValue
///
/// Semantic identity: ix://agent-ix/semantic-core/ExclusiveMaxConstraintValue.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value")]
pub enum ExclusiveMaxConstraintValue {
    /// number
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ExclusiveMaxConstraintValue/variant/number.
    #[serde(rename = "number")]
    Number(crate::ExclusiveMaxConstraintValueNumber),
    /// string
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ExclusiveMaxConstraintValue/variant/string.
    #[serde(rename = "string")]
    String(crate::ExclusiveMaxConstraintValueString),
}

const VARIANTS: &[&str] = &["number", "string"];

impl<'de> Deserialize<'de> for ExclusiveMaxConstraintValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(ExclusiveMaxConstraintValueVisitor)
    }
}

struct ExclusiveMaxConstraintValueVisitor;

impl<'de> serde::de::Visitor<'de> for ExclusiveMaxConstraintValueVisitor {
    type Value = ExclusiveMaxConstraintValue;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("an adjacently tagged ExclusiveMaxConstraintValue")
    }

    fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let Some(member) = access.next_key::<String>()? else {
            return Err(serde::de::Error::custom(
                "an adjacently tagged ExclusiveMaxConstraintValue requires kind",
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
                ExclusiveMaxConstraintValue::Number(payload)
            }
            "string" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ExclusiveMaxConstraintValue::String(payload)
            }
            _ => return Err(serde::de::Error::unknown_variant(&tag, VARIANTS)),
        };
        if let Some(member) = access.next_key::<String>()? {
            return Err(serde::de::Error::unknown_field(&member, &[]));
        }
        Ok(value)
    }
}

impl ExclusiveMaxConstraintValue {
    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}
