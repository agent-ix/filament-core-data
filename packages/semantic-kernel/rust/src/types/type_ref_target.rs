//! TypeRefTarget
//!
//! Semantic identity: ix://agent-ix/semantic-core/TypeRefTarget.

use serde::{Deserialize, Serialize};

/// TypeRefTarget
///
/// Semantic identity: ix://agent-ix/semantic-core/TypeRefTarget.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value")]
pub enum TypeRefTarget {
    /// SemanticId
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/TypeRefTarget/variant/SemanticId.
    SemanticId(crate::SemanticId),
    /// KernelScalar
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/TypeRefTarget/variant/KernelScalar.
    KernelScalar(crate::KernelScalar),
}

const VARIANTS: &[&str] = &["SemanticId", "KernelScalar"];

impl<'de> Deserialize<'de> for TypeRefTarget {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(TypeRefTargetVisitor)
    }
}

struct TypeRefTargetVisitor;

impl<'de> serde::de::Visitor<'de> for TypeRefTargetVisitor {
    type Value = TypeRefTarget;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("an adjacently tagged TypeRefTarget")
    }

    fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let Some(member) = access.next_key::<String>()? else {
            return Err(serde::de::Error::custom(
                "an adjacently tagged TypeRefTarget requires kind",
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
            "SemanticId" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                TypeRefTarget::SemanticId(payload)
            }
            "KernelScalar" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                TypeRefTarget::KernelScalar(payload)
            }
            _ => return Err(serde::de::Error::unknown_variant(&tag, VARIANTS)),
        };
        if let Some(member) = access.next_key::<String>()? {
            return Err(serde::de::Error::unknown_field(&member, &[]));
        }
        Ok(value)
    }
}

impl TypeRefTarget {
    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}
