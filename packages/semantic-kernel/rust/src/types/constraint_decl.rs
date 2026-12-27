//! ConstraintDecl
//!
//! Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl.

use serde::{Deserialize, Serialize};

/// ConstraintDecl
///
/// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value")]
pub enum ConstraintDecl {
    /// MinConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/MinConstraint.
    MinConstraint(crate::MinConstraint),
    /// MaxConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/MaxConstraint.
    MaxConstraint(crate::MaxConstraint),
    /// ExclusiveMinConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/ExclusiveMinConstraint.
    ExclusiveMinConstraint(crate::ExclusiveMinConstraint),
    /// ExclusiveMaxConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/ExclusiveMaxConstraint.
    ExclusiveMaxConstraint(crate::ExclusiveMaxConstraint),
    /// PatternConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/PatternConstraint.
    PatternConstraint(crate::PatternConstraint),
    /// MinLengthConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/MinLengthConstraint.
    MinLengthConstraint(crate::MinLengthConstraint),
    /// MaxLengthConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/MaxLengthConstraint.
    MaxLengthConstraint(crate::MaxLengthConstraint),
    /// EnumValuesConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/EnumValuesConstraint.
    EnumValuesConstraint(crate::EnumValuesConstraint),
    /// NotEnumValuesConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/NotEnumValuesConstraint.
    NotEnumValuesConstraint(crate::NotEnumValuesConstraint),
    /// NonEmptyConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/NonEmptyConstraint.
    NonEmptyConstraint(crate::NonEmptyConstraint),
    /// UniqueConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/UniqueConstraint.
    UniqueConstraint(crate::UniqueConstraint),
    /// FormatConstraint
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ConstraintDecl/variant/FormatConstraint.
    FormatConstraint(crate::FormatConstraint),
}

const VARIANTS: &[&str] = &[
    "MinConstraint",
    "MaxConstraint",
    "ExclusiveMinConstraint",
    "ExclusiveMaxConstraint",
    "PatternConstraint",
    "MinLengthConstraint",
    "MaxLengthConstraint",
    "EnumValuesConstraint",
    "NotEnumValuesConstraint",
    "NonEmptyConstraint",
    "UniqueConstraint",
    "FormatConstraint",
];

impl<'de> Deserialize<'de> for ConstraintDecl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_map(ConstraintDeclVisitor)
    }
}

struct ConstraintDeclVisitor;

impl<'de> serde::de::Visitor<'de> for ConstraintDeclVisitor {
    type Value = ConstraintDecl;

    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("an adjacently tagged ConstraintDecl")
    }

    fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>
    where
        A: serde::de::MapAccess<'de>,
    {
        let Some(member) = access.next_key::<String>()? else {
            return Err(serde::de::Error::custom(
                "an adjacently tagged ConstraintDecl requires kind",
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
            "MinConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::MinConstraint(payload)
            }
            "MaxConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::MaxConstraint(payload)
            }
            "ExclusiveMinConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::ExclusiveMinConstraint(payload)
            }
            "ExclusiveMaxConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::ExclusiveMaxConstraint(payload)
            }
            "PatternConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::PatternConstraint(payload)
            }
            "MinLengthConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::MinLengthConstraint(payload)
            }
            "MaxLengthConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::MaxLengthConstraint(payload)
            }
            "EnumValuesConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::EnumValuesConstraint(payload)
            }
            "NotEnumValuesConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::NotEnumValuesConstraint(payload)
            }
            "NonEmptyConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::NonEmptyConstraint(payload)
            }
            "UniqueConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::UniqueConstraint(payload)
            }
            "FormatConstraint" => {
                let payload = match buffered.take() {
                    Some(value) => value.read().map_err(serde::de::Error::custom)?,
                    None => crate::support::read_adjacent_payload(&mut access)?,
                };
                ConstraintDecl::FormatConstraint(payload)
            }
            _ => return Err(serde::de::Error::unknown_variant(&tag, VARIANTS)),
        };
        if let Some(member) = access.next_key::<String>()? {
            return Err(serde::de::Error::unknown_field(&member, &[]));
        }
        Ok(value)
    }
}

impl ConstraintDecl {
    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}
