//! RelationDecl
//!
//! Semantic identity: ix://agent-ix/semantic-core/RelationDecl.

use serde::{Deserialize, Serialize};

/// The fields of `RelationDecl`, in the order the contract declares them.
pub const FIELDS: &[crate::identity::FieldMeta] = &[
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/RelationDecl/verb",
        name: "verb",
        rust_name: "verb",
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
                path: "packages/semantic-core/generated/json-schema/RelationDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/RelationDecl/category",
        name: "category",
        rust_name: "category",
        type_ref: "ix://agent-ix/semantic-core/EdgeCategory",
        rust_type: "crate::EdgeCategory",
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
                path: "packages/semantic-core/generated/json-schema/RelationDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/RelationDecl/composite",
        name: "composite",
        rust_name: "composite",
        type_ref: "ix://agent-ix/semantic-core/RelationDeclComposite",
        rust_type: "Option<crate::RelationDeclComposite>",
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
                path: "packages/semantic-core/generated/json-schema/RelationDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/RelationDecl/target",
        name: "target",
        rust_name: "target",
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
                path: "packages/semantic-core/generated/json-schema/RelationDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/RelationDecl/multiplicity",
        name: "multiplicity",
        rust_name: "multiplicity",
        type_ref: "ix://agent-ix/semantic-core/Multiplicity",
        rust_type: "Option<crate::Multiplicity>",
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
                path: "packages/semantic-core/generated/json-schema/RelationDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
];

/// The pattern of ix://agent-ix/semantic-core/Identifier/constraint/pattern, lowered to a matcher program.
const RELATION_DECL_VERB_PATTERN_0: &[crate::support::MatcherInst] = &[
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

/// The pattern of ix://agent-ix/semantic-core/SemanticId/constraint/pattern, lowered to a matcher program.
const RELATION_DECL_TARGET_PATTERN_0: &[crate::support::MatcherInst] = &[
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

/// RelationDecl
///
/// Semantic identity: ix://agent-ix/semantic-core/RelationDecl.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RelationDecl {
    /// verb
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/RelationDecl/verb.
    pub verb: crate::Identifier,
    /// category
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/RelationDecl/category.
    pub category: crate::EdgeCategory,
    /// composite
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/RelationDecl/composite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub composite: Option<crate::RelationDeclComposite>,
    /// target
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/RelationDecl/target.
    pub target: crate::SemanticId,
    /// multiplicity
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/RelationDecl/multiplicity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub multiplicity: Option<crate::Multiplicity>,
}

/// The deserialization shape of `RelationDecl`.
///
/// It exists so that `Deserialize` can route through `try_new`: serde has
/// no post-deserialization hook, and a value that skipped the constructor
/// would be a value the contract's constraints never saw.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RelationDeclWire {
    verb: crate::Identifier,
    category: crate::EdgeCategory,
    #[serde(default, deserialize_with = "crate::support::present_or_absent")]
    composite: Option<crate::RelationDeclComposite>,
    target: crate::SemanticId,
    #[serde(default, deserialize_with = "crate::support::present_or_absent")]
    multiplicity: Option<crate::Multiplicity>,
}

impl RelationDecl {
    /// Builds the record, enforcing every bound and uniqueness rule the
    /// contract declares on its members. Deserialization routes through
    /// this constructor.
    pub fn try_new(
        verb: crate::Identifier,
        category: crate::EdgeCategory,
        composite: Option<crate::RelationDeclComposite>,
        target: crate::SemanticId,
        multiplicity: Option<crate::Multiplicity>,
    ) -> Result<Self, crate::support::ValidationError> {
        if crate::support::matches_pattern(RELATION_DECL_VERB_PATTERN_0, (verb).get().as_str())
            != crate::support::MatchOutcome::Matched
        {
            return Err(crate::support::ValidationError::with_input(
                "ix://agent-ix/semantic-core/Identifier/constraint/pattern",
                "pattern",
                "",
                "^[A-Za-z_][A-Za-z0-9_]*$",
                (verb).get().as_str(),
            ));
        }
        if crate::support::matches_pattern(RELATION_DECL_TARGET_PATTERN_0, (target).get().as_str())
            != crate::support::MatchOutcome::Matched
        {
            return Err(crate::support::ValidationError::with_input(
                "ix://agent-ix/semantic-core/SemanticId/constraint/pattern",
                "pattern",
                "",
                "^ix://[a-z0-9][a-z0-9._-]*/[A-Za-z0-9][A-Za-z0-9._~:/-]*$",
                (target).get().as_str(),
            ));
        }
        Ok(Self {
            verb,
            category,
            composite,
            target,
            multiplicity,
        })
    }

    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}

impl<'de> Deserialize<'de> for RelationDecl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = RelationDeclWire::deserialize(deserializer)?;
        Self::try_new(
            wire.verb,
            wire.category,
            wire.composite,
            wire.target,
            wire.multiplicity,
        )
        .map_err(serde::de::Error::custom)
    }
}
