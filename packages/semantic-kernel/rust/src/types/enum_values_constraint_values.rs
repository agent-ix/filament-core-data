//! EnumValuesConstraintValues
//!
//! Semantic identity: ix://agent-ix/semantic-core/EnumValuesConstraintValues.

use serde::{Deserialize, Serialize};

/// EnumValuesConstraintValues
///
/// Semantic identity: ix://agent-ix/semantic-core/EnumValuesConstraintValues.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value")]
pub enum EnumValuesConstraintValues {
    /// string
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/EnumValuesConstraintValues/variant/string.
    #[serde(rename = "string")]
    String(crate::EnumValuesConstraintValuesString),
    /// number
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/EnumValuesConstraintValues/variant/number.
    #[serde(rename = "number")]
    Number(crate::EnumValuesConstraintValuesNumber),
    /// boolean
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/EnumValuesConstraintValues/variant/boolean.
    #[serde(rename = "boolean")]
    Boolean(crate::EnumValuesConstraintValuesBoolean),
}

const VARIANTS: &[&str] = &["string", "number", "boolean"];

impl<'de> Deserialize<'de> for EnumValuesConstraintValues {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(EnumValuesConstraintValuesVisitor)
    }
}

struct EnumValuesConstraintValuesVisitor;

impl<'de> serde::de::Visitor<'de> for EnumValuesConstraintValuesVisitor {
    type Value = EnumValuesConstraintValues;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("an adjacently tagged EnumValuesConstraintValues")
    }

    fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let Some(member) = access.next_key::<String>()? else {
            return Err(serde::de::Error::custom(
                "an adjacently tagged EnumValuesConstraintValues requires kind",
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
            "string" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                EnumValuesConstraintValues::String(payload)
            }
            "number" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                EnumValuesConstraintValues::Number(payload)
            }
            "boolean" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                EnumValuesConstraintValues::Boolean(payload)
            }
            _ => return Err(serde::de::Error::unknown_variant(&tag, VARIANTS)),
        };
        if let Some(member) = access.next_key::<String>()? {
            return Err(serde::de::Error::unknown_field(&member, &[]));
        }
        Ok(value)
    }
}

impl EnumValuesConstraintValues {
    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}
