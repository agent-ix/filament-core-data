//! FormatConstraint
//!
//! Semantic identity: ix://agent-ix/semantic-core/FormatConstraint.

use serde::{Deserialize, Serialize};

/// The fields of `FormatConstraint`, in the order the contract declares them.
pub const FIELDS: &[crate::identity::FieldMeta] = &[
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/FormatConstraint/keyword",
        name: "keyword",
        rust_name: "keyword",
        type_ref: "ix://agent-ix/semantic-core/FormatConstraintKeyword",
        rust_type: "crate::FormatConstraintKeyword",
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
                path: "packages/semantic-core/generated/json-schema/FormatConstraint.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/FormatConstraint/name",
        name: "name",
        rust_name: "name",
        type_ref: "ix://agent-ix/semantic-core/FormatConstraintName",
        rust_type: "crate::FormatConstraintName",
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
                path: "packages/semantic-core/generated/json-schema/FormatConstraint.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
];

/// The pattern of ix://agent-ix/semantic-core/FormatConstraintName/constraint/pattern, lowered to a matcher program.
const FORMAT_CONSTRAINT_NAME_PATTERN_0: &[crate::support::MatcherInst] = &[
    crate::support::MatcherInst::Bol,
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (97, 122)],
    },
    crate::support::MatcherInst::Split(3, 5),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(45, 46), (48, 57), (97, 122)],
    },
    crate::support::MatcherInst::Jump(2),
    crate::support::MatcherInst::Char(58),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (65, 90), (97, 122)],
    },
    crate::support::MatcherInst::Split(8, 10),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(45, 46), (48, 57), (65, 90), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Jump(7),
    crate::support::MatcherInst::Eol,
    crate::support::MatcherInst::Match,
];

/// FormatConstraint
///
/// Semantic identity: ix://agent-ix/semantic-core/FormatConstraint.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FormatConstraint {
    /// keyword
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/FormatConstraint/keyword.
    pub keyword: crate::FormatConstraintKeyword,
    /// name
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/FormatConstraint/name.
    pub name: crate::FormatConstraintName,
}

/// The deserialization shape of `FormatConstraint`.
///
/// It exists so that `Deserialize` can route through `try_new`: serde has
/// no post-deserialization hook, and a value that skipped the constructor
/// would be a value the contract's constraints never saw.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormatConstraintWire {
    keyword: crate::FormatConstraintKeyword,
    name: crate::FormatConstraintName,
}

impl FormatConstraint {
    /// Builds the record, enforcing every bound and uniqueness rule the
    /// contract declares on its members. Deserialization routes through
    /// this constructor.
    pub fn try_new(
        keyword: crate::FormatConstraintKeyword,
        name: crate::FormatConstraintName,
    ) -> Result<Self, crate::support::ValidationError> {
        if crate::support::matches_pattern(FORMAT_CONSTRAINT_NAME_PATTERN_0, (name).get().as_str())
            != crate::support::MatchOutcome::Matched
        {
            return Err(crate::support::ValidationError::with_input(
                "ix://agent-ix/semantic-core/FormatConstraintName/constraint/pattern",
                "pattern",
                "",
                "^[a-z0-9][a-z0-9.-]*:[A-Za-z0-9][A-Za-z0-9._-]*$",
                (name).get().as_str(),
            ));
        }
        Ok(Self { keyword, name })
    }

    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}

impl<'de> Deserialize<'de> for FormatConstraint {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = FormatConstraintWire::deserialize(deserializer)?;
        Self::try_new(wire.keyword, wire.name).map_err(serde::de::Error::custom)
    }
}
