//! Embedded semantic contracts, semantic-core grammar and Quire records (FR-150).
//!
//! Every constant below is `include_str!`-ed directly from this repository's
//! own tree — the single canonical location for each family. There is no
//! second copy of these bytes anywhere in this workspace: a consumer that
//! adds this crate as a git dependency (see `Cargo.toml`) gets the exact
//! published contract, not a Rust-side transcription of it.
//!
//! `SCHEMAS` covers the filament-core-data v2 schema bundle. `SEMANTIC_CORE_SCHEMAS`
//! covers semantic-core's generated JSON Schema, which previously reached npm
//! (`@agent-ix/semantic-core`) but had no cargo route at all.

#![forbid(unsafe_code)]

/// Open Quire record schema. Enable format assertions for UUIDs and dates.
pub const CORE_RECORD: &str =
    include_str!("../../../packages/quire-record/generated/json-schema/CoreRecord.json");

/// Enterprise-owned classification profile 1.0.0 (`staff`, `leadership`).
/// Match owner, ID and version together. Kept so existing pins still resolve.
pub const ENTERPRISE_PROFILE: &str =
    include_str!("../../../packages/quire-record/profiles/enterprise.json");

/// Enterprise-owned classification profile 2.0.0: the generic information
/// classification levels `public`, `internal`, `confidential` and `restricted`.
pub const ENTERPRISE_PROFILE_V2: &str =
    include_str!("../../../packages/quire-record/profiles/enterprise-2.0.0.json");

/// `common.schema.json`: SemVer, digests, identities, origins, extensions,
/// diagnostics, and result states shared by every other document here.
pub const COMMON: &str = include_str!("../../../schema/semantic/v2/common.schema.json");

/// `compatibility-report.schema.json`.
pub const COMPATIBILITY_REPORT: &str =
    include_str!("../../../schema/semantic/v2/compatibility-report.schema.json");

/// `compiler-request.schema.json`.
pub const COMPILER_REQUEST: &str =
    include_str!("../../../schema/semantic/v2/compiler-request.schema.json");

/// `consumer-policy.schema.json`.
pub const CONSUMER_POLICY: &str =
    include_str!("../../../schema/semantic/v2/consumer-policy.schema.json");

/// `mapping.schema.json`.
pub const MAPPING: &str = include_str!("../../../schema/semantic/v2/mapping.schema.json");

/// `module-manifest.schema.json`: the filament module manifest contract
/// (moved here from agent-ix/filament-core-service; fcd is the contract
/// repo, fcs is a consumer of it like any other).
pub const MODULE_MANIFEST: &str =
    include_str!("../../../schema/semantic/v2/module-manifest.schema.json");

/// `module-semantic-block.schema.json`: the module manifest's optional
/// `semantic` block.
pub const MODULE_SEMANTIC_BLOCK: &str =
    include_str!("../../../schema/semantic/v2/module-semantic-block.schema.json");

/// `output-manifest.schema.json`.
pub const OUTPUT_MANIFEST: &str =
    include_str!("../../../schema/semantic/v2/output-manifest.schema.json");

/// `package-manifest.schema.json`.
pub const PACKAGE_MANIFEST: &str =
    include_str!("../../../schema/semantic/v2/package-manifest.schema.json");

/// `profile.schema.json`.
pub const PROFILE: &str = include_str!("../../../schema/semantic/v2/profile.schema.json");

/// `representation.schema.json`.
pub const REPRESENTATION: &str =
    include_str!("../../../schema/semantic/v2/representation.schema.json");

/// `semantic-ir.schema.json`.
pub const SEMANTIC_IR: &str = include_str!("../../../schema/semantic/v2/semantic-ir.schema.json");

/// `target-contract.schema.json`.
pub const TARGET_CONTRACT: &str =
    include_str!("../../../schema/semantic/v2/target-contract.schema.json");

/// Every embedded schema, keyed by its filename exactly as it appears under
/// `schema/semantic/v2/` — the same names `@agent-ix/semantic-schema`
/// publishes and the same names the census in `test/semantic-contract.test.ts`
/// enumerates.
pub const SCHEMAS: &[(&str, &str)] = &[
    ("common.schema.json", COMMON),
    ("compatibility-report.schema.json", COMPATIBILITY_REPORT),
    ("compiler-request.schema.json", COMPILER_REQUEST),
    ("consumer-policy.schema.json", CONSUMER_POLICY),
    ("mapping.schema.json", MAPPING),
    ("module-manifest.schema.json", MODULE_MANIFEST),
    ("module-semantic-block.schema.json", MODULE_SEMANTIC_BLOCK),
    ("output-manifest.schema.json", OUTPUT_MANIFEST),
    ("package-manifest.schema.json", PACKAGE_MANIFEST),
    ("profile.schema.json", PROFILE),
    ("representation.schema.json", REPRESENTATION),
    ("semantic-ir.schema.json", SEMANTIC_IR),
    ("target-contract.schema.json", TARGET_CONTRACT),
];

/// Looks up an embedded schema document by its filename (e.g.
/// `"module-manifest.schema.json"`).
pub fn by_name(name: &str) -> Option<&'static str> {
    SCHEMAS
        .iter()
        .find(|(schema_name, _)| *schema_name == name)
        .map(|(_, text)| *text)
}

/// `ClauseLanguage.json`.
pub const SC_CLAUSE_LANGUAGE: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/ClauseLanguage.json");

/// `ClauseRef.json`.
pub const SC_CLAUSE_REF: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/ClauseRef.json");

/// `ConstraintDecl.json`.
pub const SC_CONSTRAINT_DECL: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/ConstraintDecl.json");

/// `ConstraintKeyword.json`.
pub const SC_CONSTRAINT_KEYWORD: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/ConstraintKeyword.json");

/// `DecimalPolicy.json`.
pub const SC_DECIMAL_POLICY: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/DecimalPolicy.json");

/// `DefaultDecl.json`.
pub const SC_DEFAULT_DECL: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/DefaultDecl.json");

/// `DefaultKind.json`.
pub const SC_DEFAULT_KIND: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/DefaultKind.json");

/// `EdgeCategory.json`.
pub const SC_EDGE_CATEGORY: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/EdgeCategory.json");

/// `EnumValue.json`.
pub const SC_ENUM_VALUE: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/EnumValue.json");

/// `EnumValueName.json`.
pub const SC_ENUM_VALUE_NAME: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/EnumValueName.json");

/// `EnumValuesConstraint.json`.
pub const SC_ENUM_VALUES_CONSTRAINT: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/EnumValuesConstraint.json");

/// `EnumValuesConstraintValues.json`.
pub const SC_ENUM_VALUES_CONSTRAINT_VALUES: &str = include_str!(
    "../../../packages/semantic-core/generated/json-schema/EnumValuesConstraintValues.json"
);

/// `ExclusiveMaxConstraint.json`.
pub const SC_EXCLUSIVE_MAX_CONSTRAINT: &str = include_str!(
    "../../../packages/semantic-core/generated/json-schema/ExclusiveMaxConstraint.json"
);

/// `ExclusiveMaxConstraintValue.json`.
pub const SC_EXCLUSIVE_MAX_CONSTRAINT_VALUE: &str = include_str!(
    "../../../packages/semantic-core/generated/json-schema/ExclusiveMaxConstraintValue.json"
);

/// `ExclusiveMinConstraint.json`.
pub const SC_EXCLUSIVE_MIN_CONSTRAINT: &str = include_str!(
    "../../../packages/semantic-core/generated/json-schema/ExclusiveMinConstraint.json"
);

/// `ExclusiveMinConstraintValue.json`.
pub const SC_EXCLUSIVE_MIN_CONSTRAINT_VALUE: &str = include_str!(
    "../../../packages/semantic-core/generated/json-schema/ExclusiveMinConstraintValue.json"
);

/// `FieldDecl.json`.
pub const SC_FIELD_DECL: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/FieldDecl.json");

/// `FormatConstraint.json`.
pub const SC_FORMAT_CONSTRAINT: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/FormatConstraint.json");

/// `Identifier.json`.
pub const SC_IDENTIFIER: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/Identifier.json");

/// `KernelScalar.json`.
pub const SC_KERNEL_SCALAR: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/KernelScalar.json");

/// `MaxConstraint.json`.
pub const SC_MAX_CONSTRAINT: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/MaxConstraint.json");

/// `MaxConstraintValue.json`.
pub const SC_MAX_CONSTRAINT_VALUE: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/MaxConstraintValue.json");

/// `MaxLengthConstraint.json`.
pub const SC_MAX_LENGTH_CONSTRAINT: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/MaxLengthConstraint.json");

/// `MinConstraint.json`.
pub const SC_MIN_CONSTRAINT: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/MinConstraint.json");

/// `MinConstraintValue.json`.
pub const SC_MIN_CONSTRAINT_VALUE: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/MinConstraintValue.json");

/// `MinLengthConstraint.json`.
pub const SC_MIN_LENGTH_CONSTRAINT: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/MinLengthConstraint.json");

/// `Multiplicity.json`.
pub const SC_MULTIPLICITY: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/Multiplicity.json");

/// `NonEmptyConstraint.json`.
pub const SC_NON_EMPTY_CONSTRAINT: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/NonEmptyConstraint.json");

/// `NotEnumValuesConstraint.json`.
pub const SC_NOT_ENUM_VALUES_CONSTRAINT: &str = include_str!(
    "../../../packages/semantic-core/generated/json-schema/NotEnumValuesConstraint.json"
);

/// `OperationDecl.json`.
pub const SC_OPERATION_DECL: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/OperationDecl.json");

/// `PatternConstraint.json`.
pub const SC_PATTERN_CONSTRAINT: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/PatternConstraint.json");

/// `RelationDecl.json`.
pub const SC_RELATION_DECL: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/RelationDecl.json");

/// `SemanticId.json`.
pub const SC_SEMANTIC_ID: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/SemanticId.json");

/// `SourceLocus.json`.
pub const SC_SOURCE_LOCUS: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/SourceLocus.json");

/// `TypeRef.json`.
pub const SC_TYPE_REF: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/TypeRef.json");

/// `TypeRefTarget.json`.
pub const SC_TYPE_REF_TARGET: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/TypeRefTarget.json");

/// `UniqueConstraint.json`.
pub const SC_UNIQUE_CONSTRAINT: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/UniqueConstraint.json");

/// `UnitSymbol.json`.
pub const SC_UNIT_SYMBOL: &str =
    include_str!("../../../packages/semantic-core/generated/json-schema/UnitSymbol.json");

/// Every candidate semantic-core 0.4.6 schema, keyed by its filename exactly
/// as it appears under `packages/semantic-core/generated/json-schema/`.
pub const SEMANTIC_CORE_SCHEMAS_0_4_6: &[(&str, &str)] = &[
    ("ClauseLanguage.json", SC_CLAUSE_LANGUAGE),
    ("ClauseRef.json", SC_CLAUSE_REF),
    ("ConstraintDecl.json", SC_CONSTRAINT_DECL),
    ("ConstraintKeyword.json", SC_CONSTRAINT_KEYWORD),
    ("DecimalPolicy.json", SC_DECIMAL_POLICY),
    ("DefaultDecl.json", SC_DEFAULT_DECL),
    ("DefaultKind.json", SC_DEFAULT_KIND),
    ("EdgeCategory.json", SC_EDGE_CATEGORY),
    ("EnumValue.json", SC_ENUM_VALUE),
    ("EnumValueName.json", SC_ENUM_VALUE_NAME),
    ("EnumValuesConstraint.json", SC_ENUM_VALUES_CONSTRAINT),
    (
        "EnumValuesConstraintValues.json",
        SC_ENUM_VALUES_CONSTRAINT_VALUES,
    ),
    ("ExclusiveMaxConstraint.json", SC_EXCLUSIVE_MAX_CONSTRAINT),
    (
        "ExclusiveMaxConstraintValue.json",
        SC_EXCLUSIVE_MAX_CONSTRAINT_VALUE,
    ),
    ("ExclusiveMinConstraint.json", SC_EXCLUSIVE_MIN_CONSTRAINT),
    (
        "ExclusiveMinConstraintValue.json",
        SC_EXCLUSIVE_MIN_CONSTRAINT_VALUE,
    ),
    ("FieldDecl.json", SC_FIELD_DECL),
    ("FormatConstraint.json", SC_FORMAT_CONSTRAINT),
    ("Identifier.json", SC_IDENTIFIER),
    ("KernelScalar.json", SC_KERNEL_SCALAR),
    ("MaxConstraint.json", SC_MAX_CONSTRAINT),
    ("MaxConstraintValue.json", SC_MAX_CONSTRAINT_VALUE),
    ("MaxLengthConstraint.json", SC_MAX_LENGTH_CONSTRAINT),
    ("MinConstraint.json", SC_MIN_CONSTRAINT),
    ("MinConstraintValue.json", SC_MIN_CONSTRAINT_VALUE),
    ("MinLengthConstraint.json", SC_MIN_LENGTH_CONSTRAINT),
    ("Multiplicity.json", SC_MULTIPLICITY),
    ("NonEmptyConstraint.json", SC_NON_EMPTY_CONSTRAINT),
    (
        "NotEnumValuesConstraint.json",
        SC_NOT_ENUM_VALUES_CONSTRAINT,
    ),
    ("OperationDecl.json", SC_OPERATION_DECL),
    ("PatternConstraint.json", SC_PATTERN_CONSTRAINT),
    ("RelationDecl.json", SC_RELATION_DECL),
    ("SemanticId.json", SC_SEMANTIC_ID),
    ("SourceLocus.json", SC_SOURCE_LOCUS),
    ("TypeRef.json", SC_TYPE_REF),
    ("TypeRefTarget.json", SC_TYPE_REF_TARGET),
    ("UniqueConstraint.json", SC_UNIQUE_CONSTRAINT),
    ("UnitSymbol.json", SC_UNIT_SYMBOL),
];

/// The exact published semantic-core 0.4.5 documents. These bytes remain
/// available for installed modules that still name the released identifiers.
pub const SEMANTIC_CORE_SCHEMAS_0_4_5: &[(&str, &str)] = &[
    (
        "ClauseLanguage.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/ClauseLanguage.json"
        ),
    ),
    (
        "ClauseRef.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/ClauseRef.json"
        ),
    ),
    (
        "ConstraintDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/ConstraintDecl.json"
        ),
    ),
    (
        "ConstraintKeyword.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/ConstraintKeyword.json"
        ),
    ),
    (
        "DecimalPolicy.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/DecimalPolicy.json"
        ),
    ),
    (
        "DefaultDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/DefaultDecl.json"
        ),
    ),
    (
        "DefaultKind.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/DefaultKind.json"
        ),
    ),
    (
        "EdgeCategory.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/EdgeCategory.json"
        ),
    ),
    (
        "EnumValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/EnumValue.json"
        ),
    ),
    (
        "EnumValueName.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/EnumValueName.json"
        ),
    ),
    (
        "EnumValuesConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/EnumValuesConstraint.json"
        ),
    ),
    (
        "EnumValuesConstraintValues.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/EnumValuesConstraintValues.json"
        ),
    ),
    (
        "ExclusiveMaxConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/ExclusiveMaxConstraint.json"
        ),
    ),
    (
        "ExclusiveMaxConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/ExclusiveMaxConstraintValue.json"
        ),
    ),
    (
        "ExclusiveMinConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/ExclusiveMinConstraint.json"
        ),
    ),
    (
        "ExclusiveMinConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/ExclusiveMinConstraintValue.json"
        ),
    ),
    (
        "FieldDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/FieldDecl.json"
        ),
    ),
    (
        "FormatConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/FormatConstraint.json"
        ),
    ),
    (
        "Identifier.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/Identifier.json"
        ),
    ),
    (
        "KernelScalar.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/KernelScalar.json"
        ),
    ),
    (
        "MaxConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/MaxConstraint.json"
        ),
    ),
    (
        "MaxConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/MaxConstraintValue.json"
        ),
    ),
    (
        "MaxLengthConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/MaxLengthConstraint.json"
        ),
    ),
    (
        "MinConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/MinConstraint.json"
        ),
    ),
    (
        "MinConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/MinConstraintValue.json"
        ),
    ),
    (
        "MinLengthConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/MinLengthConstraint.json"
        ),
    ),
    (
        "Multiplicity.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/Multiplicity.json"
        ),
    ),
    (
        "NonEmptyConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/NonEmptyConstraint.json"
        ),
    ),
    (
        "OperationDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/OperationDecl.json"
        ),
    ),
    (
        "PatternConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/PatternConstraint.json"
        ),
    ),
    (
        "RelationDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/RelationDecl.json"
        ),
    ),
    (
        "SemanticId.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/SemanticId.json"
        ),
    ),
    (
        "SourceLocus.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/SourceLocus.json"
        ),
    ),
    (
        "TypeRef.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/TypeRef.json"
        ),
    ),
    (
        "TypeRefTarget.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/TypeRefTarget.json"
        ),
    ),
    (
        "UniqueConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/UniqueConstraint.json"
        ),
    ),
    (
        "UnitSymbol.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.5/generated/json-schema/UnitSymbol.json"
        ),
    ),
];

/// The exact published semantic-core 0.4.1 documents. These bytes remain
/// available for installed modules that still name the released identifiers.
pub const SEMANTIC_CORE_SCHEMAS_0_4_1: &[(&str, &str)] = &[
    (
        "ClauseLanguage.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/ClauseLanguage.json"
        ),
    ),
    (
        "ClauseRef.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/ClauseRef.json"
        ),
    ),
    (
        "ConstraintDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/ConstraintDecl.json"
        ),
    ),
    (
        "ConstraintKeyword.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/ConstraintKeyword.json"
        ),
    ),
    (
        "DecimalPolicy.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/DecimalPolicy.json"
        ),
    ),
    (
        "DefaultDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/DefaultDecl.json"
        ),
    ),
    (
        "DefaultKind.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/DefaultKind.json"
        ),
    ),
    (
        "EdgeCategory.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/EdgeCategory.json"
        ),
    ),
    (
        "EnumValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/EnumValue.json"
        ),
    ),
    (
        "EnumValueName.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/EnumValueName.json"
        ),
    ),
    (
        "EnumValuesConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/EnumValuesConstraint.json"
        ),
    ),
    (
        "EnumValuesConstraintValues.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/EnumValuesConstraintValues.json"
        ),
    ),
    (
        "ExclusiveMaxConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/ExclusiveMaxConstraint.json"
        ),
    ),
    (
        "ExclusiveMaxConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/ExclusiveMaxConstraintValue.json"
        ),
    ),
    (
        "ExclusiveMinConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/ExclusiveMinConstraint.json"
        ),
    ),
    (
        "ExclusiveMinConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/ExclusiveMinConstraintValue.json"
        ),
    ),
    (
        "FieldDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/FieldDecl.json"
        ),
    ),
    (
        "FormatConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/FormatConstraint.json"
        ),
    ),
    (
        "Identifier.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/Identifier.json"
        ),
    ),
    (
        "KernelScalar.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/KernelScalar.json"
        ),
    ),
    (
        "MaxConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/MaxConstraint.json"
        ),
    ),
    (
        "MaxConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/MaxConstraintValue.json"
        ),
    ),
    (
        "MaxLengthConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/MaxLengthConstraint.json"
        ),
    ),
    (
        "MinConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/MinConstraint.json"
        ),
    ),
    (
        "MinConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/MinConstraintValue.json"
        ),
    ),
    (
        "MinLengthConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/MinLengthConstraint.json"
        ),
    ),
    (
        "Multiplicity.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/Multiplicity.json"
        ),
    ),
    (
        "NonEmptyConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/NonEmptyConstraint.json"
        ),
    ),
    (
        "OperationDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/OperationDecl.json"
        ),
    ),
    (
        "PatternConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/PatternConstraint.json"
        ),
    ),
    (
        "RelationDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/RelationDecl.json"
        ),
    ),
    (
        "SemanticId.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/SemanticId.json"
        ),
    ),
    (
        "SourceLocus.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/SourceLocus.json"
        ),
    ),
    (
        "TypeRef.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/TypeRef.json"
        ),
    ),
    (
        "TypeRefTarget.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/TypeRefTarget.json"
        ),
    ),
    (
        "UniqueConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/UniqueConstraint.json"
        ),
    ),
    (
        "UnitSymbol.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.1/generated/json-schema/UnitSymbol.json"
        ),
    ),
];

/// The exact published semantic-core 0.4.4 documents. These bytes remain
/// available for installed modules that still name the released identifiers.
pub const SEMANTIC_CORE_SCHEMAS_0_4_4: &[(&str, &str)] = &[
    (
        "ClauseLanguage.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/ClauseLanguage.json"
        ),
    ),
    (
        "ClauseRef.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/ClauseRef.json"
        ),
    ),
    (
        "ConstraintDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/ConstraintDecl.json"
        ),
    ),
    (
        "ConstraintKeyword.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/ConstraintKeyword.json"
        ),
    ),
    (
        "DecimalPolicy.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/DecimalPolicy.json"
        ),
    ),
    (
        "DefaultDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/DefaultDecl.json"
        ),
    ),
    (
        "DefaultKind.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/DefaultKind.json"
        ),
    ),
    (
        "EdgeCategory.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/EdgeCategory.json"
        ),
    ),
    (
        "EnumValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/EnumValue.json"
        ),
    ),
    (
        "EnumValueName.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/EnumValueName.json"
        ),
    ),
    (
        "EnumValuesConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/EnumValuesConstraint.json"
        ),
    ),
    (
        "EnumValuesConstraintValues.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/EnumValuesConstraintValues.json"
        ),
    ),
    (
        "ExclusiveMaxConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/ExclusiveMaxConstraint.json"
        ),
    ),
    (
        "ExclusiveMaxConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/ExclusiveMaxConstraintValue.json"
        ),
    ),
    (
        "ExclusiveMinConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/ExclusiveMinConstraint.json"
        ),
    ),
    (
        "ExclusiveMinConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/ExclusiveMinConstraintValue.json"
        ),
    ),
    (
        "FieldDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/FieldDecl.json"
        ),
    ),
    (
        "FormatConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/FormatConstraint.json"
        ),
    ),
    (
        "Identifier.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/Identifier.json"
        ),
    ),
    (
        "KernelScalar.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/KernelScalar.json"
        ),
    ),
    (
        "MaxConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/MaxConstraint.json"
        ),
    ),
    (
        "MaxConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/MaxConstraintValue.json"
        ),
    ),
    (
        "MaxLengthConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/MaxLengthConstraint.json"
        ),
    ),
    (
        "MinConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/MinConstraint.json"
        ),
    ),
    (
        "MinConstraintValue.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/MinConstraintValue.json"
        ),
    ),
    (
        "MinLengthConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/MinLengthConstraint.json"
        ),
    ),
    (
        "Multiplicity.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/Multiplicity.json"
        ),
    ),
    (
        "NonEmptyConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/NonEmptyConstraint.json"
        ),
    ),
    (
        "OperationDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/OperationDecl.json"
        ),
    ),
    (
        "PatternConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/PatternConstraint.json"
        ),
    ),
    (
        "RelationDecl.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/RelationDecl.json"
        ),
    ),
    (
        "SemanticId.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/SemanticId.json"
        ),
    ),
    (
        "SourceLocus.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/SourceLocus.json"
        ),
    ),
    (
        "TypeRef.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/TypeRef.json"
        ),
    ),
    (
        "TypeRefTarget.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/TypeRefTarget.json"
        ),
    ),
    (
        "UniqueConstraint.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/UniqueConstraint.json"
        ),
    ),
    (
        "UnitSymbol.json",
        include_str!(
            "../../../packages/semantic-core/legacy/0.4.4/generated/json-schema/UnitSymbol.json"
        ),
    ),
];

/// Stable default for existing callers that consumed the published 0.4.5 set.
pub const SEMANTIC_CORE_SCHEMAS: &[(&str, &str)] = SEMANTIC_CORE_SCHEMAS_0_4_5;

/// Looks up a published semantic-core 0.4.5 schema document by filename.
pub fn semantic_core_by_name(name: &str) -> Option<&'static str> {
    SEMANTIC_CORE_SCHEMAS
        .iter()
        .find(|(schema_name, _)| *schema_name == name)
        .map(|(_, text)| *text)
}

/// Looks up a semantic-core document by its absolute reference.
///
/// Each version has its own closed schema set. An identifier from one version
/// never resolves to a document embedded only under another version. A fragment
/// remains available to the caller after the document lookup.
pub fn semantic_core_by_uri(identifier: &str) -> Option<&'static str> {
    const BASE: &str = "https://schemas.agent-ix.org/semantic-core/";
    let (document, fragment) = identifier.split_once('#').unwrap_or((identifier, ""));
    if fragment.contains('#') {
        return None;
    }
    let versioned_name = document.strip_prefix(BASE)?;
    let (version, name) = versioned_name.split_once('/')?;
    if name.is_empty() || name.contains(['/', '?']) {
        return None;
    }
    let schemas = match version {
        "0.4.1" => SEMANTIC_CORE_SCHEMAS_0_4_1,
        "0.4.4" => SEMANTIC_CORE_SCHEMAS_0_4_4,
        "0.4.5" => SEMANTIC_CORE_SCHEMAS_0_4_5,
        "0.4.6" => SEMANTIC_CORE_SCHEMAS_0_4_6,
        _ => return None,
    };
    schemas
        .iter()
        .find(|(schema_name, _)| *schema_name == name)
        .map(|(_, text)| *text)
}

/// Independently selected semantic-core 0.5.0 relationship schemas. Load these
/// by their full identifiers alongside their 0.4.5 shared dependencies.
pub const RELATION_CARRIER_SCHEMAS: &[(&str, &str)] = &[
    (
        "RelationDecl.json",
        include_str!(
            "../../../packages/semantic-core/relation-carrier/generated/json-schema/RelationDecl.json"
        ),
    ),
    (
        "RelationSourceSpan.json",
        include_str!(
            "../../../packages/semantic-core/relation-carrier/generated/json-schema/RelationSourceSpan.json"
        ),
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;
    use sha2::{Digest, Sha256};

    #[test]
    fn every_generated_semantic_core_document_is_embedded_byte_exact() {
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/semantic-core/generated/json-schema");
        let mut generated = std::collections::BTreeSet::new();
        let mut missing = Vec::new();
        for entry in std::fs::read_dir(directory).expect("generated schema directory") {
            let path = entry.expect("generated schema entry").path();
            if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                let name = path.file_name().unwrap().to_str().unwrap().to_owned();
                generated.insert(name.clone());
                match SEMANTIC_CORE_SCHEMAS_0_4_6
                    .iter()
                    .find(|(schema_name, _)| *schema_name == name)
                    .map(|(_, text)| *text)
                {
                    Some(embedded) => assert_eq!(
                        embedded.as_bytes(),
                        std::fs::read(path).expect("generated schema bytes"),
                        "{name} differs from its generated source"
                    ),
                    None => missing.push(name),
                }
            }
        }
        missing.sort();
        assert!(
            missing.is_empty(),
            "unshipped generated schemas: {missing:?}"
        );
        let embedded: std::collections::BTreeSet<_> = SEMANTIC_CORE_SCHEMAS_0_4_6
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect();
        assert_eq!(
            embedded.len(),
            SEMANTIC_CORE_SCHEMAS_0_4_6.len(),
            "duplicate names"
        );
        assert_eq!(generated, embedded, "generated and embedded schema census");
        assert_eq!(generated.len(), 38, "candidate schema inventory");
    }

    #[test]
    #[trace("FR-192-AC-2", "TC-2656")]
    fn schema_namespaces_are_distinct_and_v1_matches_the_published_bundle() {
        use std::{fs, path::Path};

        let legacy = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schema/semantic/v1");
        let mut files = fs::read_dir(legacy)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect::<Vec<_>>();
        files.sort();
        let mut digest = Sha256::new();
        for path in files {
            let name = path.file_name().unwrap().to_str().unwrap();
            let bytes = fs::read(&path).unwrap();
            if name.ends_with(".schema.json") {
                let document: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(
                    document["$id"],
                    format!("https://schemas.agent-ix.org/filament-core-data/v1/{name}")
                );
            }
            digest.update(name.as_bytes());
            digest.update([0]);
            digest.update(bytes);
            digest.update([0]);
        }
        assert_eq!(
            format!("{:x}", digest.finalize()),
            "9c9eae69a61b49e80c6fe16fc45c3f6823d65e05f036b013ed05e300f011c7bc"
        );

        for (name, text) in SCHEMAS {
            let document: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(
                document["$id"],
                format!("https://schemas.agent-ix.org/filament-core-data/v2/{name}")
            );
        }
    }

    #[test]
    fn by_name_finds_module_manifest() {
        assert_eq!(
            by_name("module-manifest.schema.json"),
            Some(MODULE_MANIFEST)
        );
        assert_eq!(by_name("does-not-exist.schema.json"), None);
    }

    #[test]
    fn every_embedded_semantic_core_schema_is_well_formed_json_with_a_matching_id() {
        for (version, schemas) in [
            ("0.4.1", SEMANTIC_CORE_SCHEMAS_0_4_1),
            ("0.4.4", SEMANTIC_CORE_SCHEMAS_0_4_4),
            ("0.4.5", SEMANTIC_CORE_SCHEMAS_0_4_5),
            ("0.4.6", SEMANTIC_CORE_SCHEMAS_0_4_6),
        ] {
            for (name, text) in schemas {
                let document: serde_json::Value = serde_json::from_str(text).unwrap();
                assert_eq!(
                    document["$id"],
                    format!("https://schemas.agent-ix.org/semantic-core/{version}/{name}"),
                    "{version}/{name} id"
                );
            }
        }
    }

    #[test]
    fn semantic_core_by_name_finds_a_known_type() {
        assert_eq!(
            semantic_core_by_name("ClauseLanguage.json"),
            Some(SEMANTIC_CORE_SCHEMAS_0_4_5[0].1)
        );
        assert_eq!(semantic_core_by_name("does-not-exist.json"), None);
        assert_eq!(semantic_core_by_name("NotEnumValuesConstraint.json"), None);
    }

    #[test]
    #[trace("FR-190-AC-18")]
    fn exact_uri_resolution_keeps_each_schema_version_closed() {
        const BASE: &str = "https://schemas.agent-ix.org/semantic-core/";
        for (schemas, version) in [
            (SEMANTIC_CORE_SCHEMAS_0_4_1, "0.4.1"),
            (SEMANTIC_CORE_SCHEMAS_0_4_4, "0.4.4"),
            (SEMANTIC_CORE_SCHEMAS_0_4_5, "0.4.5"),
            (SEMANTIC_CORE_SCHEMAS_0_4_6, "0.4.6"),
        ] {
            for (name, text) in schemas {
                for (at, _) in text.match_indices("\"$ref\"") {
                    let rest = &text[at..];
                    let Some(start) = rest.find(BASE) else {
                        continue;
                    };
                    let after = &rest[start..];
                    let end = after.find('"').expect("a $ref string is terminated");
                    let reference = &after[..end];
                    assert!(
                        reference.starts_with(&format!("{BASE}{version}/")),
                        "{version}/{name} crosses into {reference}"
                    );
                    assert!(
                        semantic_core_by_uri(reference).is_some(),
                        "{version}/{name} refs unembedded {reference}"
                    );
                }
            }
        }
        assert!(semantic_core_by_uri(
            "https://schemas.agent-ix.org/semantic-core/0.4.6/NotEnumValuesConstraint.json"
        )
        .is_some());
        assert!(semantic_core_by_uri(
            "https://schemas.agent-ix.org/semantic-core/0.4.5/NotEnumValuesConstraint.json"
        )
        .is_none());
        assert!(semantic_core_by_uri(
            "https://schemas.agent-ix.org/semantic-core/0.4.1/NotEnumValuesConstraint.json"
        )
        .is_none());
        assert!(semantic_core_by_uri(
            "https://schemas.agent-ix.org/semantic-core/0.4.4/NotEnumValuesConstraint.json"
        )
        .is_none());
        assert!(semantic_core_by_uri(
            "https://schemas.agent-ix.org/semantic-core/0.4.5/FieldDecl.json"
        )
        .is_some());
        assert!(semantic_core_by_uri(
            "https://schemas.agent-ix.org/semantic-core/0.4.6/FieldDecl.json"
        )
        .is_some());
        assert!(semantic_core_by_uri(
            "https://schemas.agent-ix.org/semantic-core/0.4.6/FieldDecl.json/extra"
        )
        .is_none());
        assert!(semantic_core_by_uri(
            "https://schemas.agent-ix.org/semantic-core/0.4.6/FieldDecl.json#/$defs/field"
        )
        .is_some());
        assert!(semantic_core_by_uri(
            "https://schemas.agent-ix.org/semantic-core/0.4.2/FieldDecl.json"
        )
        .is_none());
        assert_eq!(SEMANTIC_CORE_SCHEMAS, SEMANTIC_CORE_SCHEMAS_0_4_5);
    }

    #[test]
    #[trace("FR-088-AC-19", "FR-190-AC-18")]
    fn published_045_fixture_matches_its_per_document_checksums() {
        const CHECKSUMS: &str =
            include_str!("../../../packages/semantic-core/legacy/0.4.5/SHA256SUMS");
        const SOURCE_CHECKSUMS: &str =
            include_str!("../../../packages/semantic-core/legacy/0.4.5/SOURCE.SHA256");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/semantic-core/legacy/0.4.5");
        let checksums: Vec<_> = CHECKSUMS.lines().collect();
        assert_eq!(checksums.len(), 37, "published 0.4.5 checksum inventory");
        let mut checked = std::collections::BTreeSet::new();
        for line in checksums {
            let (expected, relative) = line.split_once("  ").expect("checksum line has a filename");
            let name = relative
                .strip_prefix("generated/json-schema/")
                .expect("checksum is scoped to the legacy schema set");
            assert!(checked.insert(name), "duplicate checksum for {name}");
            let bytes = std::fs::read(root.join(relative)).expect("published schema bytes");
            assert_eq!(format!("{:x}", Sha256::digest(&bytes)), expected, "{name}");
            let embedded = semantic_core_by_uri(&format!(
                "https://schemas.agent-ix.org/semantic-core/0.4.5/{name}"
            ))
            .expect("published schema is embedded");
            assert_eq!(embedded.as_bytes(), bytes, "embedded {name}");
        }
        assert_eq!(checked.len(), SEMANTIC_CORE_SCHEMAS_0_4_5.len());
        let source_checksums: Vec<_> = SOURCE_CHECKSUMS.lines().collect();
        assert_eq!(
            source_checksums.len(),
            2,
            "published source input inventory"
        );
        for line in source_checksums {
            let (expected, relative) = line
                .split_once("  ")
                .expect("source checksum line has a filename");
            assert!(matches!(relative, "main.tsp" | "package.json"));
            let bytes = std::fs::read(root.join(relative)).expect("published source input");
            assert_eq!(
                format!("{:x}", Sha256::digest(&bytes)),
                expected,
                "{relative}"
            );
        }
    }

    #[test]
    #[trace("FR-190-AC-18")]
    fn published_041_fixture_matches_its_per_document_checksums() {
        const CHECKSUMS: &str =
            include_str!("../../../packages/semantic-core/legacy/0.4.1/SHA256SUMS");
        const SOURCE_CHECKSUMS: &str =
            include_str!("../../../packages/semantic-core/legacy/0.4.1/SOURCE.SHA256");
        const SOURCE: &str =
            include_str!("../../../packages/semantic-core/legacy/0.4.1/PUBLISHED-SOURCE.md");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/semantic-core/legacy/0.4.1");
        let checksums: Vec<_> = CHECKSUMS.lines().collect();
        assert_eq!(checksums.len(), 37, "published 0.4.1 checksum inventory");
        let mut checked = std::collections::BTreeSet::new();
        for line in checksums {
            let (expected, relative) = line.split_once("  ").expect("checksum line has a filename");
            let name = relative
                .strip_prefix("generated/json-schema/")
                .expect("checksum is scoped to the legacy schema set");
            assert!(checked.insert(name), "duplicate checksum for {name}");
            let bytes = std::fs::read(root.join(relative)).expect("published schema bytes");
            assert_eq!(format!("{:x}", Sha256::digest(&bytes)), expected, "{name}");
            let embedded = semantic_core_by_uri(&format!(
                "https://schemas.agent-ix.org/semantic-core/0.4.1/{name}"
            ))
            .expect("published schema is embedded");
            assert_eq!(embedded.as_bytes(), bytes, "embedded {name}");
        }
        assert_eq!(checked.len(), SEMANTIC_CORE_SCHEMAS_0_4_1.len());
        let source_checksums: Vec<_> = SOURCE_CHECKSUMS.lines().collect();
        assert_eq!(
            source_checksums.len(),
            2,
            "published source input inventory"
        );
        for line in source_checksums {
            let (expected, relative) = line
                .split_once("  ")
                .expect("source checksum line has a filename");
            assert!(matches!(relative, "main.tsp" | "package.json"));
            let bytes = std::fs::read(root.join(relative)).expect("published source input");
            assert_eq!(
                format!("{:x}", Sha256::digest(&bytes)),
                expected,
                "{relative}"
            );
        }
        assert!(SOURCE.contains("d7586d1075483d3a4ed895c39e7d7723fae8f33e"));
        assert!(SOURCE.contains(
            "sha512-y0DlSGBJpHQoN2P/Q0KB3x+BK2AxXc0p2WpTjRg0djeIaR3Hml3p4mQu608ZvbStoj+/zIz6Wg4Tiak6RMhOrA=="
        ));
        assert!(SOURCE.contains("26fedc7ea1f55bcc28139375eb3d3852073205a9bf161f509f2958120cab9eec"));
    }

    #[test]
    #[trace("FR-190-AC-18")]
    fn published_044_fixture_matches_its_per_document_checksums() {
        const CHECKSUMS: &str =
            include_str!("../../../packages/semantic-core/legacy/0.4.4/SHA256SUMS");
        const SOURCE_CHECKSUMS: &str =
            include_str!("../../../packages/semantic-core/legacy/0.4.4/SOURCE.SHA256");
        const SOURCE: &str =
            include_str!("../../../packages/semantic-core/legacy/0.4.4/PUBLISHED-SOURCE.md");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/semantic-core/legacy/0.4.4");
        let checksums: Vec<_> = CHECKSUMS.lines().collect();
        assert_eq!(checksums.len(), 37, "published 0.4.4 checksum inventory");
        let mut checked = std::collections::BTreeSet::new();
        for line in checksums {
            let (expected, relative) = line.split_once("  ").expect("checksum line has a filename");
            let name = relative
                .strip_prefix("generated/json-schema/")
                .expect("checksum is scoped to the legacy schema set");
            assert!(checked.insert(name), "duplicate checksum for {name}");
            let bytes = std::fs::read(root.join(relative)).expect("published schema bytes");
            assert_eq!(format!("{:x}", Sha256::digest(&bytes)), expected, "{name}");
            let embedded = semantic_core_by_uri(&format!(
                "https://schemas.agent-ix.org/semantic-core/0.4.4/{name}"
            ))
            .expect("published schema is embedded");
            assert_eq!(embedded.as_bytes(), bytes, "embedded {name}");
        }
        assert_eq!(checked.len(), SEMANTIC_CORE_SCHEMAS_0_4_4.len());
        let source_checksums: Vec<_> = SOURCE_CHECKSUMS.lines().collect();
        assert_eq!(
            source_checksums.len(),
            6,
            "published source input inventory"
        );
        for line in source_checksums {
            let (expected, relative) = line
                .split_once("  ")
                .expect("source checksum line has a filename");
            assert!(matches!(
                relative,
                "README.md"
                    | "inventory.json"
                    | "kernel-scalars.json"
                    | "lowering.json"
                    | "main.tsp"
                    | "package.json"
            ));
            let bytes = std::fs::read(root.join(relative)).expect("published source input");
            assert_eq!(
                format!("{:x}", Sha256::digest(&bytes)),
                expected,
                "{relative}"
            );
        }
        assert!(SOURCE.contains("655275118fad2a0419be248754bbdf99730b75a2"));
        assert!(SOURCE.contains(
            "sha512-gM5CSbaVUhGf16MAf/P/VY8nqpyc9HQ+NtVozug2AkoItuNnL9bNvD+byla9mb/bKx4VugH9bXjlmQgF5s0HLg=="
        ));
        assert!(SOURCE.contains("8c8acba6fdf72e1ddc3fa2a85be31eb317848f52bdaf6ef2a988bdedadf3b507"));
    }
}
