//! EnumValue
//!
//! Semantic identity: ix://agent-ix/semantic-core/EnumValue.

use serde::{Deserialize, Serialize};

/// The fields of `EnumValue`, in the order the contract declares them.
pub const FIELDS: &[crate::identity::FieldMeta] = &[
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/EnumValue/value",
        name: "value",
        rust_name: "value",
        type_ref: "ix://agent-ix/semantic-core/EnumValueName",
        rust_type: "crate::EnumValueName",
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
                path: "packages/semantic-core/generated/json-schema/EnumValue.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/EnumValue/doc",
        name: "doc",
        rust_name: "doc",
        type_ref: "ix://agent-ix/semantic-core/EnumValueDoc",
        rust_type: "Option<crate::EnumValueDoc>",
        row: "field:single/non-null/optional",
        presence: "optional",
        nullable: false,
        multiplicity: crate::identity::MultiplicityMeta {
            lower: 0,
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
                path: "packages/semantic-core/generated/json-schema/EnumValue.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
];

/// The pattern of ix://agent-ix/semantic-core/EnumValueName/constraint/pattern, lowered to a matcher program.
const ENUM_VALUE_VALUE_PATTERN_0: &[crate::support::MatcherInst] = &[
    crate::support::MatcherInst::Bol,
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(65, 90), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Split(3, 5),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (65, 90), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Jump(2),
    crate::support::MatcherInst::Split(6, 10),
    crate::support::MatcherInst::Char(45),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (65, 90), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Split(7, 9),
    crate::support::MatcherInst::Jump(5),
    crate::support::MatcherInst::Eol,
    crate::support::MatcherInst::Match,
];

/// EnumValue
///
/// Semantic identity: ix://agent-ix/semantic-core/EnumValue.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EnumValue {
    /// value
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/EnumValue/value.
    pub value: crate::EnumValueName,
    /// doc
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/EnumValue/doc.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc: Option<crate::EnumValueDoc>,
}

/// The deserialization shape of `EnumValue`.
///
/// It exists so that `Deserialize` can route through `try_new`: serde has
/// no post-deserialization hook, and a value that skipped the constructor
/// would be a value the contract's constraints never saw.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnumValueWire {
    value: crate::EnumValueName,
    #[serde(default, deserialize_with = "crate::support::present_or_absent")]
    doc: Option<crate::EnumValueDoc>,
}

impl EnumValue {
    /// Builds the record, enforcing every bound and uniqueness rule the
    /// contract declares on its members. Deserialization routes through
    /// this constructor.
    pub fn try_new(
        value: crate::EnumValueName,
        doc: Option<crate::EnumValueDoc>,
    ) -> Result<Self, crate::support::ValidationError> {
        if crate::support::matches_pattern(ENUM_VALUE_VALUE_PATTERN_0, (value).get().as_str())
            != crate::support::MatchOutcome::Matched
        {
            return Err(crate::support::ValidationError::with_input(
                "ix://agent-ix/semantic-core/EnumValueName/constraint/pattern",
                "pattern",
                "",
                "^[A-Za-z_][A-Za-z0-9_]*(?:-[A-Za-z0-9_]+)*$",
                (value).get().as_str(),
            ));
        }
        Ok(Self { value, doc })
    }

    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}

impl<'de> Deserialize<'de> for EnumValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = EnumValueWire::deserialize(deserializer)?;
        Self::try_new(wire.value, wire.doc).map_err(serde::de::Error::custom)
    }
}
