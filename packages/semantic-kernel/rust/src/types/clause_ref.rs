//! ClauseRef
//!
//! Semantic identity: ix://agent-ix/semantic-core/ClauseRef.

use serde::{Deserialize, Serialize};

/// The fields of `ClauseRef`, in the order the contract declares them.
pub const FIELDS: &[crate::identity::FieldMeta] = &[
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/ClauseRef/language",
        name: "language",
        rust_name: "language",
        type_ref: "ix://agent-ix/semantic-core/ClauseLanguage",
        rust_type: "crate::ClauseLanguage",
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
                path: "packages/semantic-core/generated/json-schema/ClauseRef.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/ClauseRef/clauseId",
        name: "clauseId",
        rust_name: "clause_id",
        type_ref: "ix://agent-ix/semantic-core/Identifier",
        rust_type: "crate::Identifier",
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
                path: "packages/semantic-core/generated/json-schema/ClauseRef.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/ClauseRef/sourceSpan",
        name: "sourceSpan",
        rust_name: "source_span",
        type_ref: "ix://agent-ix/semantic-core/SourceLocus",
        rust_type: "Option<crate::SourceLocus>",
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
                path: "packages/semantic-core/generated/json-schema/ClauseRef.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
];

/// The pattern of ix://agent-ix/semantic-core/ClauseLanguage/constraint/pattern, lowered to a matcher program.
const CLAUSE_REF_LANGUAGE_PATTERN_0: &[crate::support::MatcherInst] = &[
    crate::support::MatcherInst::Bol,
    crate::support::MatcherInst::Split(2, 11),
    crate::support::MatcherInst::Char(102),
    crate::support::MatcherInst::Char(105),
    crate::support::MatcherInst::Char(108),
    crate::support::MatcherInst::Char(97),
    crate::support::MatcherInst::Char(109),
    crate::support::MatcherInst::Char(101),
    crate::support::MatcherInst::Char(110),
    crate::support::MatcherInst::Char(116),
    crate::support::MatcherInst::Jump(41),
    crate::support::MatcherInst::Split(12, 16),
    crate::support::MatcherInst::Char(111),
    crate::support::MatcherInst::Char(99),
    crate::support::MatcherInst::Char(108),
    crate::support::MatcherInst::Jump(41),
    crate::support::MatcherInst::Split(17, 23),
    crate::support::MatcherInst::Char(115),
    crate::support::MatcherInst::Char(121),
    crate::support::MatcherInst::Char(115),
    crate::support::MatcherInst::Char(109),
    crate::support::MatcherInst::Char(108),
    crate::support::MatcherInst::Jump(41),
    crate::support::MatcherInst::Split(24, 32),
    crate::support::MatcherInst::Char(102),
    crate::support::MatcherInst::Char(114),
    crate::support::MatcherInst::Char(101),
    crate::support::MatcherInst::Char(116),
    crate::support::MatcherInst::Char(105),
    crate::support::MatcherInst::Char(115),
    crate::support::MatcherInst::Char(104),
    crate::support::MatcherInst::Jump(41),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (97, 122)],
    },
    crate::support::MatcherInst::Split(34, 36),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(45, 46), (48, 57), (97, 122)],
    },
    crate::support::MatcherInst::Jump(33),
    crate::support::MatcherInst::Char(58),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (65, 90), (97, 122)],
    },
    crate::support::MatcherInst::Split(39, 41),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(45, 46), (48, 57), (65, 90), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Jump(38),
    crate::support::MatcherInst::Eol,
    crate::support::MatcherInst::Match,
];

/// The pattern of ix://agent-ix/semantic-core/Identifier/constraint/pattern, lowered to a matcher program.
const CLAUSE_REF_CLAUSE_ID_PATTERN_0: &[crate::support::MatcherInst] = &[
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
    crate::support::MatcherInst::Eol,
    crate::support::MatcherInst::Match,
];

/// ClauseRef
///
/// Semantic identity: ix://agent-ix/semantic-core/ClauseRef.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClauseRef {
    /// language
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ClauseRef/language.
    pub language: crate::ClauseLanguage,
    /// clauseId
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ClauseRef/clauseId.
    #[serde(rename = "clauseId")]
    pub clause_id: crate::Identifier,
    /// sourceSpan
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/ClauseRef/sourceSpan.
    #[serde(rename = "sourceSpan", skip_serializing_if = "Option::is_none")]
    pub source_span: Option<crate::SourceLocus>,
}

/// The deserialization shape of `ClauseRef`.
///
/// It exists so that `Deserialize` can route through `try_new`: serde has
/// no post-deserialization hook, and a value that skipped the constructor
/// would be a value the contract's constraints never saw.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClauseRefWire {
    language: crate::ClauseLanguage,
    #[serde(rename = "clauseId")]
    clause_id: crate::Identifier,
    #[serde(
        rename = "sourceSpan",
        default,
        deserialize_with = "crate::support::present_or_absent"
    )]
    source_span: Option<crate::SourceLocus>,
}

impl ClauseRef {
    /// Builds the record, enforcing every bound and uniqueness rule the
    /// contract declares on its members. Deserialization routes through
    /// this constructor.
    pub fn try_new(
        language: crate::ClauseLanguage,
        clause_id: crate::Identifier,
        source_span: Option<crate::SourceLocus>,
    ) -> Result<Self, crate::support::ValidationError> {
        if crate::support::matches_pattern(CLAUSE_REF_LANGUAGE_PATTERN_0, (language).get().as_str())
            != crate::support::MatchOutcome::Matched
        {
            return Err(crate::support::ValidationError::with_input(
                "ix://agent-ix/semantic-core/ClauseLanguage/constraint/pattern",
                "pattern",
                "",
                "^(filament|ocl|sysml|fretish|[a-z0-9][a-z0-9.-]*:[A-Za-z0-9][A-Za-z0-9._-]*)$",
                (language).get().as_str(),
            ));
        }
        if crate::support::matches_pattern(
            CLAUSE_REF_CLAUSE_ID_PATTERN_0,
            (clause_id).get().as_str(),
        ) != crate::support::MatchOutcome::Matched
        {
            return Err(crate::support::ValidationError::with_input(
                "ix://agent-ix/semantic-core/Identifier/constraint/pattern",
                "pattern",
                "",
                "^[A-Za-z_][A-Za-z0-9_]*$",
                (clause_id).get().as_str(),
            ));
        }
        Ok(Self {
            language,
            clause_id,
            source_span,
        })
    }

    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}

impl<'de> Deserialize<'de> for ClauseRef {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = ClauseRefWire::deserialize(deserializer)?;
        Self::try_new(wire.language, wire.clause_id, wire.source_span)
            .map_err(serde::de::Error::custom)
    }
}
