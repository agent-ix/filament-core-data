//! NotEnumValuesConstraint
//!
//! Semantic identity: ix://agent-ix/semantic-core/NotEnumValuesConstraint.

use serde::{Deserialize, Serialize};

/// The fields of `NotEnumValuesConstraint`, in the order the contract declares them.
pub const FIELDS: &[crate::identity::FieldMeta] = &[
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/NotEnumValuesConstraint/keyword",
        name: "keyword",
        rust_name: "keyword",
        type_ref: "ix://agent-ix/semantic-core/NotEnumValuesConstraintKeyword",
        rust_type: "crate::NotEnumValuesConstraintKeyword",
        row: "field:single/non-null/required",
        presence: "required",
        nullable: false,
        multiplicity: crate::identity::MultiplicityMeta {
            lower: 1,
            upper: Some(1),
            ordered: Some(false),
            unique: Some(false),
        },
        unit: None,
        default_kind: "none",
        default_value: None,
        origin: crate::identity::OriginMeta {
            source: Some(crate::identity::SourceLocusMeta {
                source_identity: "ix://agent-ix/semantic-core",
                path: "packages/semantic-core/generated/json-schema/NotEnumValuesConstraint.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/NotEnumValuesConstraint/values",
        name: "values",
        rust_name: "values",
        type_ref: "ix://agent-ix/semantic-core/EnumValuesConstraintValues",
        rust_type: "Vec<crate::EnumValuesConstraintValues>",
        row: "field:collection/non-null/required",
        presence: "required",
        nullable: false,
        multiplicity: crate::identity::MultiplicityMeta {
            lower: 1,
            upper: None,
            ordered: Some(false),
            unique: Some(false),
        },
        unit: None,
        default_kind: "none",
        default_value: None,
        origin: crate::identity::OriginMeta {
            source: Some(crate::identity::SourceLocusMeta {
                source_identity: "ix://agent-ix/semantic-core",
                path: "packages/semantic-core/generated/json-schema/NotEnumValuesConstraint.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
];

/// NotEnumValuesConstraint
///
/// Semantic identity: ix://agent-ix/semantic-core/NotEnumValuesConstraint.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct NotEnumValuesConstraint {
    /// keyword
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/NotEnumValuesConstraint/keyword.
    pub keyword: crate::NotEnumValuesConstraintKeyword,
    /// values
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/NotEnumValuesConstraint/values.
    pub values: Vec<crate::EnumValuesConstraintValues>,
}

/// The deserialization shape of `NotEnumValuesConstraint`.
///
/// It exists so that `Deserialize` can route through `try_new`: serde has
/// no post-deserialization hook, and a value that skipped the constructor
/// would be a value the contract's constraints never saw.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NotEnumValuesConstraintWire {
    keyword: crate::NotEnumValuesConstraintKeyword,
    values: Vec<crate::EnumValuesConstraintValues>,
}

impl NotEnumValuesConstraint {
    /// Builds the record, enforcing every bound and uniqueness rule the
    /// contract declares on its members. Deserialization routes through
    /// this constructor.
    pub fn try_new(
        keyword: crate::NotEnumValuesConstraintKeyword,
        values: Vec<crate::EnumValuesConstraintValues>,
    ) -> Result<Self, crate::support::ValidationError> {
        {
            let items = &values;
            if items.is_empty() {
                return Err(crate::support::ValidationError::new(
                    "ix://agent-ix/semantic-core/NotEnumValuesConstraint/values",
                    "multiplicity.lower",
                    "values",
                    "1",
                ));
            }
        }
        Ok(Self { keyword, values })
    }

    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}

impl<'de> Deserialize<'de> for NotEnumValuesConstraint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = NotEnumValuesConstraintWire::deserialize(deserializer)?;
        Self::try_new(wire.keyword, wire.values).map_err(serde::de::Error::custom)
    }
}
