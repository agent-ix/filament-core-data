//! SourceLocus
//!
//! Semantic identity: ix://agent-ix/semantic-core/SourceLocus.

use serde::{Deserialize, Serialize};

/// The fields of `SourceLocus`, in the order the contract declares them.
pub const FIELDS: &[crate::identity::FieldMeta] = &[
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/SourceLocus/sourceIdentity",
        name: "sourceIdentity",
        rust_name: "source_identity",
        type_ref: "ix://agent-ix/semantic-core/SemanticId",
        rust_type: "crate::SemanticId",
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
                path: "packages/semantic-core/generated/json-schema/SourceLocus.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/SourceLocus/path",
        name: "path",
        rust_name: "path",
        type_ref: "ix://agent-ix/semantic-core/SourceLocusPath",
        rust_type: "crate::SemanticCoreSourceLocusPath",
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
                path: "packages/semantic-core/generated/json-schema/SourceLocus.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/SourceLocus/startLine",
        name: "startLine",
        rust_name: "start_line",
        type_ref: "ix://agent-ix/semantic-core/SourceLocusStartLine",
        rust_type: "crate::SourceLocusStartLine",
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
                path: "packages/semantic-core/generated/json-schema/SourceLocus.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/SourceLocus/startColumn",
        name: "startColumn",
        rust_name: "start_column",
        type_ref: "ix://agent-ix/semantic-core/SourceLocusStartColumn",
        rust_type: "crate::SourceLocusStartColumn",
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
                path: "packages/semantic-core/generated/json-schema/SourceLocus.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/SourceLocus/endLine",
        name: "endLine",
        rust_name: "end_line",
        type_ref: "ix://agent-ix/semantic-core/SourceLocusEndLine",
        rust_type: "Option<crate::SourceLocusEndLine>",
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
                path: "packages/semantic-core/generated/json-schema/SourceLocus.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/SourceLocus/endColumn",
        name: "endColumn",
        rust_name: "end_column",
        type_ref: "ix://agent-ix/semantic-core/SourceLocusEndColumn",
        rust_type: "Option<crate::SourceLocusEndColumn>",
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
                path: "packages/semantic-core/generated/json-schema/SourceLocus.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
];

/// The pattern of ix://agent-ix/semantic-core/SemanticId/constraint/pattern, lowered to a matcher program.
const SOURCE_LOCUS_SOURCE_IDENTITY_PATTERN_0: &[crate::support::MatcherInst] = &[
    crate::support::MatcherInst::Bol,
    crate::support::MatcherInst::Char(105),
    crate::support::MatcherInst::Char(120),
    crate::support::MatcherInst::Char(58),
    crate::support::MatcherInst::Char(47),
    crate::support::MatcherInst::Char(47),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (97, 122)],
    },
    crate::support::MatcherInst::Split(8, 10),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(45, 46), (48, 57), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Jump(7),
    crate::support::MatcherInst::Char(47),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (65, 90), (97, 122)],
    },
    crate::support::MatcherInst::Split(13, 15),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(45, 58), (65, 90), (95, 95), (97, 122), (126, 126)],
    },
    crate::support::MatcherInst::Jump(12),
    crate::support::MatcherInst::Eol,
    crate::support::MatcherInst::Match,
];

/// SourceLocus
///
/// Semantic identity: ix://agent-ix/semantic-core/SourceLocus.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SourceLocus {
    /// sourceIdentity
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/SourceLocus/sourceIdentity.
    #[serde(rename = "sourceIdentity")]
    pub source_identity: crate::SemanticId,
    /// path
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/SourceLocus/path.
    pub path: crate::SemanticCoreSourceLocusPath,
    /// startLine
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/SourceLocus/startLine.
    #[serde(rename = "startLine")]
    pub start_line: crate::SourceLocusStartLine,
    /// startColumn
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/SourceLocus/startColumn.
    #[serde(rename = "startColumn")]
    pub start_column: crate::SourceLocusStartColumn,
    /// endLine
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/SourceLocus/endLine.
    #[serde(rename = "endLine", skip_serializing_if = "Option::is_none")]
    pub end_line: Option<crate::SourceLocusEndLine>,
    /// endColumn
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/SourceLocus/endColumn.
    #[serde(rename = "endColumn", skip_serializing_if = "Option::is_none")]
    pub end_column: Option<crate::SourceLocusEndColumn>,
}

/// The deserialization shape of `SourceLocus`.
///
/// It exists so that `Deserialize` can route through `try_new`: serde has
/// no post-deserialization hook, and a value that skipped the constructor
/// would be a value the contract's constraints never saw.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceLocusWire {
    #[serde(rename = "sourceIdentity")]
    source_identity: crate::SemanticId,
    path: crate::SemanticCoreSourceLocusPath,
    #[serde(rename = "startLine")]
    start_line: crate::SourceLocusStartLine,
    #[serde(rename = "startColumn")]
    start_column: crate::SourceLocusStartColumn,
    #[serde(
        rename = "endLine",
        default,
        deserialize_with = "crate::support::present_or_absent"
    )]
    end_line: Option<crate::SourceLocusEndLine>,
    #[serde(
        rename = "endColumn",
        default,
        deserialize_with = "crate::support::present_or_absent"
    )]
    end_column: Option<crate::SourceLocusEndColumn>,
}

impl SourceLocus {
    /// Builds the record, enforcing every bound and uniqueness rule the
    /// contract declares on its members. Deserialization routes through
    /// this constructor.
    pub fn try_new(
        source_identity: crate::SemanticId,
        path: crate::SemanticCoreSourceLocusPath,
        start_line: crate::SourceLocusStartLine,
        start_column: crate::SourceLocusStartColumn,
        end_line: Option<crate::SourceLocusEndLine>,
        end_column: Option<crate::SourceLocusEndColumn>,
    ) -> Result<Self, crate::support::ValidationError> {
        if crate::support::matches_pattern(
            SOURCE_LOCUS_SOURCE_IDENTITY_PATTERN_0,
            (source_identity).get().as_str(),
        ) != crate::support::MatchOutcome::Matched
        {
            return Err(crate::support::ValidationError::with_input(
                "ix://agent-ix/semantic-core/SemanticId/constraint/pattern",
                "pattern",
                "",
                "^ix://[a-z0-9][a-z0-9._-]*/[A-Za-z0-9][A-Za-z0-9._~:/-]*$",
                (source_identity).get().as_str(),
            ));
        }
        if (path).get().chars().count() < 1usize {
            return Err(crate::support::ValidationError::with_input(
                "ix://agent-ix/semantic-core/SourceLocusPath/constraint/minLength",
                "minLength",
                "",
                "1",
                (path).get().as_str(),
            ));
        }
        if *(start_line).get() < 1i64 {
            return Err(crate::support::ValidationError::new(
                "ix://agent-ix/semantic-core/SourceLocusStartLine/constraint/min",
                "min",
                "",
                "1",
            ));
        }
        if *(start_line).get() > 2147483647i64 {
            return Err(crate::support::ValidationError::new(
                "ix://agent-ix/semantic-core/SourceLocusStartLine/constraint/max",
                "max",
                "",
                "2147483647",
            ));
        }
        if *(start_column).get() < 1i64 {
            return Err(crate::support::ValidationError::new(
                "ix://agent-ix/semantic-core/SourceLocusStartColumn/constraint/min",
                "min",
                "",
                "1",
            ));
        }
        if *(start_column).get() > 2147483647i64 {
            return Err(crate::support::ValidationError::new(
                "ix://agent-ix/semantic-core/SourceLocusStartColumn/constraint/max",
                "max",
                "",
                "2147483647",
            ));
        }
        if let Some(value) = &end_line {
            if *(*value).get() < 1i64 {
                return Err(crate::support::ValidationError::new(
                    "ix://agent-ix/semantic-core/SourceLocusEndLine/constraint/min",
                    "min",
                    "",
                    "1",
                ));
            }
            if *(*value).get() > 2147483647i64 {
                return Err(crate::support::ValidationError::new(
                    "ix://agent-ix/semantic-core/SourceLocusEndLine/constraint/max",
                    "max",
                    "",
                    "2147483647",
                ));
            }
        }
        if let Some(value) = &end_column {
            if *(*value).get() < 1i64 {
                return Err(crate::support::ValidationError::new(
                    "ix://agent-ix/semantic-core/SourceLocusEndColumn/constraint/min",
                    "min",
                    "",
                    "1",
                ));
            }
            if *(*value).get() > 2147483647i64 {
                return Err(crate::support::ValidationError::new(
                    "ix://agent-ix/semantic-core/SourceLocusEndColumn/constraint/max",
                    "max",
                    "",
                    "2147483647",
                ));
            }
        }
        Ok(Self {
            source_identity,
            path,
            start_line,
            start_column,
            end_line,
            end_column,
        })
    }

    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}

impl<'de> Deserialize<'de> for SourceLocus {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = SourceLocusWire::deserialize(deserializer)?;
        Self::try_new(
            wire.source_identity,
            wire.path,
            wire.start_line,
            wire.start_column,
            wire.end_line,
            wire.end_column,
        )
        .map_err(serde::de::Error::custom)
    }
}
