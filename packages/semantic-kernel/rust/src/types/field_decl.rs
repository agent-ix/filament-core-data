//! FieldDecl
//!
//! Semantic identity: ix://agent-ix/semantic-core/FieldDecl.

use serde::{Deserialize, Serialize};

/// The fields of `FieldDecl`, in the order the contract declares them.
pub const FIELDS: &[crate::identity::FieldMeta] = &[
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/FieldDecl/name",
        name: "name",
        rust_name: "name",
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
                path: "packages/semantic-core/generated/json-schema/FieldDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/FieldDecl/type",
        name: "type",
        rust_name: "r#type",
        type_ref: "ix://agent-ix/semantic-core/TypeRef",
        rust_type: "crate::TypeRef",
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
                path: "packages/semantic-core/generated/json-schema/FieldDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/FieldDecl/identity",
        name: "identity",
        rust_name: "identity",
        type_ref: "ix://agent-ix/semantic-core/FieldDeclIdentity",
        rust_type: "Option<crate::FieldDeclIdentity>",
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
                path: "packages/semantic-core/generated/json-schema/FieldDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/FieldDecl/nullable",
        name: "nullable",
        rust_name: "nullable",
        type_ref: "ix://agent-ix/semantic-core/FieldDeclNullable",
        rust_type: "Option<crate::FieldDeclNullable>",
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
                path: "packages/semantic-core/generated/json-schema/FieldDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/FieldDecl/default",
        name: "default",
        rust_name: "default",
        type_ref: "ix://agent-ix/semantic-core/DefaultDecl",
        rust_type: "Option<crate::DefaultDecl>",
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
                path: "packages/semantic-core/generated/json-schema/FieldDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/FieldDecl/doc",
        name: "doc",
        rust_name: "doc",
        type_ref: "ix://agent-ix/semantic-core/FieldDeclDoc",
        rust_type: "Option<crate::FieldDeclDoc>",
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
                path: "packages/semantic-core/generated/json-schema/FieldDecl.json",
                start_line: 1,
                start_column: 1,
                end_line: None,
                end_column: None,
            }),
            generated: None,
        },
    },
    crate::identity::FieldMeta {
        identity: "ix://agent-ix/semantic-core/FieldDecl/constraints",
        name: "constraints",
        rust_name: "constraints",
        type_ref: "ix://agent-ix/semantic-core/ConstraintDecl",
        rust_type: "Option<Vec<crate::ConstraintDecl>>",
        row: "field:collection/non-null/optional",
        presence: "optional",
        nullable: false,
        multiplicity: crate::identity::MultiplicityMeta {
            lower: 0,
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
                path: "packages/semantic-core/generated/json-schema/FieldDecl.json",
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
const FIELD_DECL_NAME_PATTERN_0: &[crate::support::MatcherInst] = &[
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

/// FieldDecl
///
/// Semantic identity: ix://agent-ix/semantic-core/FieldDecl.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FieldDecl {
    /// name
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/FieldDecl/name.
    pub name: crate::Identifier,
    /// type
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/FieldDecl/type.
    pub r#type: crate::TypeRef,
    /// identity
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/FieldDecl/identity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<crate::FieldDeclIdentity>,
    /// nullable
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/FieldDecl/nullable.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nullable: Option<crate::FieldDeclNullable>,
    /// default
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/FieldDecl/default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<crate::DefaultDecl>,
    /// doc
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/FieldDecl/doc.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc: Option<crate::FieldDeclDoc>,
    /// constraints
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/FieldDecl/constraints.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub constraints: Option<Vec<crate::ConstraintDecl>>,
}

/// The deserialization shape of `FieldDecl`.
///
/// It exists so that `Deserialize` can route through `try_new`: serde has
/// no post-deserialization hook, and a value that skipped the constructor
/// would be a value the contract's constraints never saw.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldDeclWire {
    name: crate::Identifier,
    r#type: crate::TypeRef,
    #[serde(default, deserialize_with = "crate::support::present_or_absent")]
    identity: Option<crate::FieldDeclIdentity>,
    #[serde(default, deserialize_with = "crate::support::present_or_absent")]
    nullable: Option<crate::FieldDeclNullable>,
    #[serde(default, deserialize_with = "crate::support::present_or_absent")]
    default: Option<crate::DefaultDecl>,
    #[serde(default, deserialize_with = "crate::support::present_or_absent")]
    doc: Option<crate::FieldDeclDoc>,
    #[serde(default, deserialize_with = "crate::support::present_or_absent")]
    constraints: Option<Vec<crate::ConstraintDecl>>,
}

impl FieldDecl {
    /// Builds the record, enforcing every bound and uniqueness rule the
    /// contract declares on its members. Deserialization routes through
    /// this constructor.
    pub fn try_new(
        name: crate::Identifier,
        r#type: crate::TypeRef,
        identity: Option<crate::FieldDeclIdentity>,
        nullable: Option<crate::FieldDeclNullable>,
        default: Option<crate::DefaultDecl>,
        doc: Option<crate::FieldDeclDoc>,
        constraints: Option<Vec<crate::ConstraintDecl>>,
    ) -> Result<Self, crate::support::ValidationError> {
        if crate::support::matches_pattern(FIELD_DECL_NAME_PATTERN_0, (name).get().as_str())
            != crate::support::MatchOutcome::Matched
        {
            return Err(crate::support::ValidationError::with_input(
                "ix://agent-ix/semantic-core/Identifier/constraint/pattern",
                "pattern",
                "",
                "^[A-Za-z_][A-Za-z0-9_]*$",
                (name).get().as_str(),
            ));
        }
        Ok(Self {
            name,
            r#type,
            identity,
            nullable,
            default,
            doc,
            constraints,
        })
    }

    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}

impl<'de> Deserialize<'de> for FieldDecl {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let wire = FieldDeclWire::deserialize(deserializer)?;
        Self::try_new(
            wire.name,
            wire.r#type,
            wire.identity,
            wire.nullable,
            wire.default,
            wire.doc,
            wire.constraints,
        )
        .map_err(serde::de::Error::custom)
    }
}
