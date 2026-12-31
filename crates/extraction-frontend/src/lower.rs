//! FR-093: lower each object-typed artifact to one IR `typeDefinition` —
//! from the engine's `FieldDecl`s, or through [`crate::enumeration`] for an
//! enumeration, then shaped into its FR-143 construct by
//! [`crate::constructs`] — with every field, multiplicity, constraint,
//! identity and nullability value taken from the engine's declaration and
//! never from a name.
//!
//! # What a record is a function of
//!
//! [`lower_record`] reads the `SemanticExtraction`, the FR-092 resolutions
//! of its fields, the row loci [`crate::rows`] re-read through the engine's
//! scanner, and an [`ArtifactContext`] (identity, path, display name, roles)
//! — and nothing else (FR-093-CON-1). `fields_form` is never consulted: the
//! table form and the fence form of one declaration lower to the same
//! nodes, and the field `origin.source` is the row's line at the column
//! where the declaration text begins (column 3 of a table row; the first
//! non-blank column of a fence line), which is the one locus both forms
//! share when a fixture aligns them. The field name reaches only `name`,
//! `identity` and `diagnosticCode` (FR-093-CON-2).
//!
//! # Constraints: inline on the field (gap 1 of FCD #199/#200)
//!
//! A field row carrying one or more constraints keeps them on the field
//! itself: `field.constraints[]` carries the row's keywords with
//! `appliesTo` the field's own identity, and `field.typeRef` stays the
//! field's resolved type — a kernel scalar's native reference or an
//! authored type's identity, never a synthetic alias. No extra
//! `typeDefinition` is minted for a constrained field. A field with no
//! constraints omits `constraints`, and a record's own `constraints[]` is
//! always empty.
//!
//! # Declared losses
//!
//! A `JsonObject` cell lowers to the native scalar `any` with no loss
//! (FR-139). A `0..*` collection with no authored presence defaults to
//! `optional` and emits `required-collection-presence` (FR-106-AC-5). An extraction with
//! `availability.fields.lossy` names `lossy-extraction`. Each row is
//! registered in `losses.json` ([`Loss`]).
//!
//! # Type names
//!
//! [`lower_bundle`] decides every artifact's `displayName` (frontmatter
//! `name` when it is an `Identifier`, else the `title`), raises
//! `UNNAMEABLE_ARTIFACT` when neither is an `Identifier`, and raises
//! `DUPLICATE_TYPE_NAME` at the second document in path order whose slug
//! equals an earlier one's (decision D8). A kernel scalar mints no package
//! node to collide with (gap 1): an artifact named after one only raises
//! pass one's `KERNEL_NAME_SHADOWED` warning, because a `Type` cell reading
//! that name still resolves to the kernel scalar first.
//!
//! # Relationships, operations and clauses (FR-094)
//!
//! A record's three lists are filled by [`lower_bundle`] after
//! [`lower_record`], through [`crate::edges::lower_relationships`],
//! [`crate::clauses::lower_clauses`] and
//! [`crate::clauses::lower_operations`]; a scalar or enumeration
//! definition carries none. The parameter fields of an operation share
//! `lower_field` with the record's rows.
//!
//! # Module short name
//!
//! FR-093 names roles `<module short name>:<object type>` with the example
//! `domain:entity` for `spec-objects-domain`, and defines the short name
//! nowhere; the engine surfaces no `nav.category.slug`. [`module_short_name`]
//! strips a leading `spec-objects-` from the manifest `name` and otherwise
//! keeps the name whole. Reported as a spec gap with Task-132.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use agent_ix_semantic_ir::vocabulary::{
    Declaration, Member, Presence as ConstructPresence, Shape, POPULATION_MEANING,
};
use ix_trace_rs::implements;
use quire_rs::semantic::decl::is_identifier;
use quire_rs::semantic::{
    AvailabilityState, Constraint, DecimalPolicy, FieldLinkDecl, Multiplicity, PopulationDecl,
    Presence as AuthoredPresence, SemanticExtraction, SemanticSeverity,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::bundle::{Bundle, Construct, ConstructKind, Document};
use crate::clauses::{lower_clauses, lower_operations, Clause, Operation};
use crate::constructs::{
    assign_owners, authored_state_field, bind_state_fields, refusal, shape, unlowered_declaration,
    ConstructMembers, Pending,
};
use crate::diagnostics::{Code, Diagnostic, Disposition, Locus, NotLoweredReason};
use crate::edges::{lower_relationship_rows, Relationship};
use crate::enumeration::{lower_enum, lower_tuple, positions_rows, stray_payloads, values_rows};
use crate::extract::Extractions;
use crate::identity::{alias_display_name, id_segment, slug, PackageIdentity};
use crate::limits::{check_bundle, check_extraction, Limits};
use crate::native_binding::lower_native_binding;
use crate::population::{Population, PopulationSource};
use crate::resolve::{ArtifactRef, Outcome, Resolution, Resolutions, Resolved, Site};
use crate::rows::{field_rows, locate, operation_rows, RowLocus};
/// `losses.json`, byte for byte.
const LOSSES: &str = include_str!("../losses.json");
/// The manifest-name prefix [`module_short_name`] strips.
const MODULE_PREFIX: &str = "spec-objects-";
/// The field extension FR-093 carries `FieldDecl.identity` as.
pub const IDENTITY_FIELD_EXTENSION: &str = "ix://agent-ix/semantic-core/ext/identity-field";
/// The field extension FR-093 carries `TypeRef.decimal` as.
pub const DECIMAL_POLICY_EXTENSION: &str = "ix://agent-ix/semantic-core/ext/decimal-policy";
/// The field extension FR-093 carries the links of a field as.
pub const FIELD_LINKS_EXTENSION: &str = "ix://agent-ix/semantic-core/ext/field-links";
/// The version of every field extension.
pub const FIELD_EXTENSION_VERSION: &str = "1.0.0";

// ---------------------------------------------------------------------------
// IR node shapes (`schema/semantic/v2/semantic-ir.schema.json`)
// ---------------------------------------------------------------------------

/// `typeDefinition.kind` as this frontend emits it: `alias` is minted for a
/// constrained field; `option` is the option value type of FR-148 (one
/// `inner` type reference); a module-declared construct kind is emitted for
/// an artifact whose object type declares one (FR-143).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// A type defined by a record of fields.
    Record,
    /// A named type that refers to a target type and can carry constraints.
    Alias,
    /// FR-148: the option value type `Option<T>`; carries `inner`.
    Option,
    /// `{module, name}`: the construct kind the artifact's object type
    /// declares.
    Construct(ConstructKind),
}

impl Serialize for Kind {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Kind::Record => serializer.serialize_str("record"),
            Kind::Alias => serializer.serialize_str("alias"),
            Kind::Option => serializer.serialize_str("option"),
            Kind::Construct(kind) => kind.serialize(serializer),
        }
    }
}

/// `common.schema.json#/$defs/unknownPolicy`, the two values emitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum UnknownPolicy {
    /// Keep unrecognized members when processing a value of the definition.
    Preserve,
    /// Refuse values that carry unrecognized members.
    Reject,
}

/// The presence of an emitted field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Presence {
    /// The field must be present in the value.
    Required,
    /// The field may be omitted from the value.
    Optional,
}

impl Presence {
    /// The legacy fallback where the engine supplies no authored presence.
    pub fn of(multiplicity: &Multiplicity) -> Self {
        if multiplicity.lower >= 1 {
            Presence::Required
        } else {
            Presence::Optional
        }
    }
}

/// `field.defaultKind`: this frontend lowers no defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DefaultKind {
    /// No default value is declared for the field.
    None,
}

/// `common.schema.json#/$defs/origin`, the `source` arm: this frontend
/// mints every node from a row it read, and generates none (gap 1 of FCD
/// #199/#200 removed the last generated node, the package-local kernel
/// scalar definition).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum Origin {
    /// A declaration's location in the source bundle.
    #[serde(rename = "source")]
    Source(Locus),
}

/// `common.schema.json#/$defs/extension` with an open payload.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Extension {
    /// Semantic identity naming the extension contract.
    pub identity: String,
    /// Version of the extension contract used by the payload.
    pub version: String,
    /// Whether a consumer must understand the extension.
    pub required: bool,
    /// JSON data interpreted according to the extension contract.
    pub payload: Value,
}

/// `semantic-ir.schema.json#/$defs/constraint`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConstraintNode {
    /// IR identity minted from the declaring artifact and constraint keyword,
    /// with the field name included for a constraint authored on a field.
    pub identity: String,
    /// IR keyword identifying the check to apply.
    pub keyword: String,
    /// Keyword-specific arguments in the IR's JSON representation.
    pub operands: serde_json::Map<String, Value>,
    /// IR identity of the field or type definition checked by the constraint.
    /// Constraints on Decimal fields target the synthesized alias definition.
    pub applies_to: String,
    /// Code a validator can report when the constraint fails.
    pub diagnostic_code: String,
    /// Source locus of the declaration carrying the constraint.
    pub origin: Origin,
}

/// `semantic-ir.schema.json#/$defs/field`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    /// IR identity minted for the record field or operation parameter.
    pub identity: String,
    /// Authored field or parameter name.
    pub name: String,
    /// IR type reference for values carried by the field.
    pub type_ref: String,
    /// Precision and scale when the declaration carries a decimal policy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimal: Option<DecimalPolicy>,
    /// Whether the field may be omitted, taken from the declaration or inferred from cardinality.
    pub presence: Presence,
    /// Whether the field can contain null, defaulting to false when unspecified.
    pub nullable: bool,
    /// Default-value classification. The frontend emits no default.
    pub default_kind: DefaultKind,
    /// Source locus of the field or parameter declaration.
    pub origin: Origin,
    /// Additional metadata, including the identity-field marker when authored.
    pub extensions: Vec<Extension>,
    /// Lower and upper bounds on the number of field values.
    pub multiplicity: Multiplicity,
    /// Authored unit of measure, when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The row's own constraints, `appliesTo` this field's identity (gap 1
    /// of FCD #199/#200: inline on the field, no synthetic alias). Absent
    /// for a field with none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<ConstraintNode>,
}

/// `semantic-ir.schema.json#/$defs/variant`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Variant {
    /// IR identity minted from the enumeration artifact and case name.
    pub identity: String,
    /// Authored value name of the enumeration case.
    pub name: String,
    /// FR-147: the identity of the case's single typed payload; absent on a
    /// nullary case.
    #[serde(rename = "payloadType", skip_serializing_if = "Option::is_none")]
    pub payload_type: Option<String>,
    /// Source locus of the enumeration value row.
    pub origin: Origin,
}

/// `semantic-ir.schema.json#/$defs/position` (FR-147): one position of a
/// tuple value type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Position {
    /// IR identity minted from the tuple artifact and position index.
    pub identity: String,
    /// IR reference to the type accepted at this position.
    #[serde(rename = "typeRef")]
    pub type_ref: String,
    /// Source locus of the tuple position row.
    pub origin: Origin,
}

/// `semantic-ir.schema.json#/$defs/typeDefinition`, the members this
/// frontend emits.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypeDefinition {
    /// Semantic identity of the type for references within the IR.
    pub identity: String,
    /// Presentation name derived from the source declaration.
    pub display_name: String,
    /// IR classification determining which definition members apply.
    pub kind: Kind,
    /// Qualified roles of the definition, including its declaring object type.
    pub roles: Vec<String>,
    /// Source locus of the declaration from which this type was minted.
    pub origin: Origin,
    /// Constraints attached to the definition itself.
    pub constraints: Vec<ConstraintNode>,
    /// Additional definition metadata governed by extension contracts.
    pub extensions: Vec<Extension>,
    /// How consumers handle unrecognized members in values of this type.
    pub unknown_policy: UnknownPolicy,
    /// IR scalar name when the definition carries a scalar classification.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scalar: Option<String>,
    /// Definition-level precision and scale when a decimal policy applies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimal: Option<DecimalPolicy>,
    /// The target of an alias or a value type bound to a native.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// FR-148: the one type reference an option value type wraps; absent on
    /// every other definition.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner: Option<String>,
    /// Lowered field declarations, present when the definition carries fields.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<Field>>,
    /// Enumeration cases, present on definitions with an enumeration shape.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variants: Option<Vec<Variant>>,
    /// FR-147: a tuple's positions in table order; absent on every other
    /// definition.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub positions: Option<Vec<Position>>,
    /// FR-094: a record's frontmatter edges; absent on scalars and enums.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relationships: Option<Vec<Relationship>>,
    /// FR-094: a record's `OperationDecl`s; absent on scalars and enums.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub operations: Option<Vec<Operation>>,
    /// FR-094: a record's located `ClauseRef`s; absent on scalars and enums.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clauses: Option<Vec<Clause>>,
    /// FR-143: the members of the construct `kind` names; all absent on a
    /// scalar, record or alias.
    #[serde(flatten)]
    pub construct: ConstructMembers,
}

impl TypeDefinition {
    /// FR-148: the `inner` type reference of an option value type; `None`
    /// for every other definition.
    pub fn option_inner(&self) -> Option<&str> {
        match self.kind {
            Kind::Option => self.inner.as_deref(),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// The loss register
// ---------------------------------------------------------------------------

/// The closed set of representability losses this frontend takes, one per
/// `losses.json` row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Loss {
    /// A collection with cardinality `0..*` defaults to optional when presence is unspecified.
    RequiredCollectionPresence,
    /// The engine marked field extraction as lossy, and lowering uses the fields it returned.
    LossyExtraction,
}

/// One row of `losses.json`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LossRow {
    /// Identifier used to look up this loss in the register.
    pub code: String,
    /// Source construct or distinction affected by the loss.
    pub construct: String,
    /// How the frontend represents the source after taking the loss.
    pub lowering: String,
    /// Component responsible for the declared loss.
    pub owner: String,
    /// Registry diagnostic code used to report the loss.
    pub diagnostic: String,
}

#[derive(Debug, Deserialize)]
struct LossRegister {
    losses: Vec<LossRow>,
}

impl Loss {
    /// Every loss, in register order.
    pub const ALL: [Loss; 2] = [Loss::RequiredCollectionPresence, Loss::LossyExtraction];

    /// The register row's `code`.
    pub fn row(self) -> &'static str {
        match self {
            Loss::RequiredCollectionPresence => "required-collection-presence",
            Loss::LossyExtraction => "lossy-extraction",
        }
    }

    /// The `DECLARED_LOSS` info naming this row at `locus`.
    pub fn diagnostic(self, what: &str, locus: Locus) -> Diagnostic {
        Diagnostic::frontend(
            Code::DeclaredLoss,
            format!("{what}: declared loss `{}` (losses.json)", self.row()),
            Some(locus),
        )
    }
}

/// The rows `losses.json` registers, in file order.
pub fn loss_register() -> Result<Vec<LossRow>, serde_json::Error> {
    serde_json::from_str::<LossRegister>(LOSSES).map(|r| r.losses)
}

// ---------------------------------------------------------------------------
// Names and roles
// ---------------------------------------------------------------------------

/// `<module short name>` of a manifest `name`: `domain` for
/// `spec-objects-domain`; a name without the prefix is its own short
/// name.
pub fn module_short_name(module: &str) -> &str {
    module.strip_prefix(MODULE_PREFIX).unwrap_or(module)
}

/// `roles` of a definition: `<short>:<object type>` followed by
/// `<short>:<role>` per manifest role, sorted and de-duplicated.
pub fn roles(module: &str, object: &str, manifest_roles: &[String]) -> Vec<String> {
    let short = module_short_name(module);
    let set: BTreeSet<String> = std::iter::once(object)
        .chain(manifest_roles.iter().map(String::as_str))
        .map(|r| format!("{short}:{r}"))
        .collect();
    set.into_iter().collect()
}

/// `UPPER_SNAKE`: the slug with `-` replaced by `_` and every letter
/// upper-cased. A camel-case boundary is not inserted.
pub fn screaming(name: &str) -> String {
    slug(name)
        .expect("diagnostic-code parts are validated before lowering")
        .replace('-', "_")
        .to_ascii_uppercase()
}

/// `agent-ix.<slug(package, lower-case)>.<SCREAMING_OWNER>_<KEYWORD>`.
pub fn diagnostic_code(
    package: &PackageIdentity,
    record: &str,
    field: &str,
    keyword: &str,
) -> String {
    format!(
        "agent-ix.{}.{}_{}",
        slug(package.name())
            .expect("validated package name")
            .to_ascii_lowercase(),
        screaming(&format!("{record}-{field}")),
        screaming(keyword)
    )
}

// ---------------------------------------------------------------------------
// Applicability (crates/semantic-ir/RULES.md)
// ---------------------------------------------------------------------------

/// The resolved kind a constraint is checked against: the IR `kind` and,
/// for a scalar, its `scalar` value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedKind<'a> {
    /// Kernel scalar matched by its IR scalar name.
    Scalar(&'a str),
    /// Resolved object reference checked with record applicability.
    Record,
    /// Resolved enumeration reference checked with enumeration applicability.
    Enum,
}

impl<'a> ResolvedKind<'a> {
    /// The kind a field's resolution lowers to; `None` for an unresolved
    /// token, which reaches no document.
    pub fn of(resolution: &Resolution) -> Option<Self> {
        match resolution {
            Resolution::KernelScalar(scalar) => scalar.ir_scalar().map(ResolvedKind::Scalar),
            Resolution::Object(_) => Some(ResolvedKind::Record),
            Resolution::Enumeration(_) => Some(ResolvedKind::Enum),
            Resolution::Unresolved(_) => None,
        }
    }

    /// The `(kind, scalar)` pair the reader's table is keyed by.
    pub fn pair(self) -> (&'static str, &'a str) {
        match self {
            ResolvedKind::Scalar(scalar) => ("scalar", scalar),
            ResolvedKind::Record => ("record", ""),
            ResolvedKind::Enum => ("enumeration", ""),
        }
    }
}

/// The FR-029 constraint keywords, one per variant of the engine's
/// `Constraint` (SR-169 FND-1499): the closed match domain of
/// [`applies_to`]. [`Keyword::of`] matches the engine's enum exhaustively,
/// so a variant the engine adds is a compile error here, never a keyword
/// deemed applicable to every kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Keyword {
    /// Inclusive lower bound on an ordered value.
    Min,
    /// Inclusive upper bound on an ordered value.
    Max,
    /// Lower bound that excludes the bound itself.
    ExclusiveMin,
    /// Upper bound that excludes the bound itself.
    ExclusiveMax,
    /// Inclusive minimum length for a string or byte sequence.
    MinLength,
    /// Inclusive maximum length for a string or byte sequence.
    MaxLength,
    /// Regular expression check on a string, with a declared dialect.
    Pattern,
    /// Membership in an explicit set of permitted values.
    EnumValues,
    /// Exclusion of an explicit set of values.
    NotEnumValues,
    /// A value must contain at least one unit, item, or entry.
    NonEmpty,
    /// A collection must have distinct members according to its IR kind.
    Unique,
    /// A string must conform to a named format.
    Format,
}

impl Keyword {
    /// The keyword of one engine constraint.
    pub fn of(constraint: &Constraint) -> Self {
        match constraint {
            Constraint::Min { .. } => Keyword::Min,
            Constraint::Max { .. } => Keyword::Max,
            Constraint::ExclusiveMin { .. } => Keyword::ExclusiveMin,
            Constraint::ExclusiveMax { .. } => Keyword::ExclusiveMax,
            Constraint::MinLength { .. } => Keyword::MinLength,
            Constraint::MaxLength { .. } => Keyword::MaxLength,
            Constraint::Pattern { .. } => Keyword::Pattern,
            Constraint::EnumValues { .. } => Keyword::EnumValues,
            Constraint::NotEnumValues { .. } => Keyword::NotEnumValues,
            Constraint::NonEmpty { .. } => Keyword::NonEmpty,
            Constraint::Unique { .. } => Keyword::Unique,
            Constraint::Format { .. } => Keyword::Format,
        }
    }

    /// The keyword spelled `name`, as the engine's `Constraint` tag and
    /// the IR `keyword` member spell it.
    pub fn from_name(name: &str) -> Option<Self> {
        KEYWORDS
            .iter()
            .zip(Self::ALL)
            .find(|(spelling, _)| **spelling == name)
            .map(|(_, keyword)| keyword)
    }

    /// Every keyword, in [`KEYWORDS`] order.
    pub const ALL: [Keyword; 12] = [
        Keyword::Min,
        Keyword::Max,
        Keyword::ExclusiveMin,
        Keyword::ExclusiveMax,
        Keyword::MinLength,
        Keyword::MaxLength,
        Keyword::Pattern,
        Keyword::EnumValues,
        Keyword::NotEnumValues,
        Keyword::NonEmpty,
        Keyword::Unique,
        Keyword::Format,
    ];
}

/// The IR `kind` of the type a constraint is checked against
/// (`semantic-ir.schema.json#/$defs/typeDefinition/kind`), the closed
/// domain of the RULES.md applicability table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IrKind {
    Scalar,
    Record,
    Enum,
    Union,
    Alias,
    Sequence,
    Map,
    Reference,
    /// FR-148: an option value type, which no constraint keyword applies to.
    Option,
    /// A construct kind whose declared shape is `enumeration`.
    Enumeration,
    /// A construct kind of any other shape, which no constraint keyword
    /// applies to.
    Construct,
}

impl IrKind {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "scalar" => IrKind::Scalar,
            "record" => IrKind::Record,
            "enum" => IrKind::Enum,
            "union" => IrKind::Union,
            "alias" => IrKind::Alias,
            "sequence" => IrKind::Sequence,
            "map" => IrKind::Map,
            "reference" => IrKind::Reference,
            "option" => IrKind::Option,
            "enumeration" => IrKind::Enumeration,
            "construct" => IrKind::Construct,
            _ => return None,
        })
    }
}

/// The RULES.md applicability table, keyword by resolved `(kind, scalar)`;
/// the reader (`agent_ix_semantic_ir::decide`) decides the same table, and
/// FR-093-CON-4 asserts the two agree over the full cross product. The
/// match is exhaustive over [`Keyword`] and `IrKind` with no catch-all
/// (SR-169 FND-1499): a keyword or kind outside either closed set is not
/// applicable, so it is refused at the row as `CONSTRAINT_NOT_APPLICABLE`
/// rather than reaching the reader.
pub fn applies_to(keyword: &str, kind: &str, scalar: &str) -> bool {
    let (Some(keyword), Some(kind)) = (Keyword::from_name(keyword), IrKind::from_name(kind)) else {
        return false;
    };
    let ordered = matches!(
        scalar,
        "integer" | "decimal" | "float32" | "float64" | "date" | "datetime" | "duration"
    );
    let sized = matches!(scalar, "string" | "bytes");
    match (keyword, kind) {
        (
            Keyword::Min | Keyword::Max | Keyword::ExclusiveMin | Keyword::ExclusiveMax,
            IrKind::Scalar,
        ) => ordered,
        (Keyword::MinLength | Keyword::MaxLength, IrKind::Scalar) => sized,
        (Keyword::Pattern | Keyword::Format, IrKind::Scalar) => scalar == "string",
        (Keyword::EnumValues | Keyword::NotEnumValues, IrKind::Scalar) => scalar != "any",
        (Keyword::NonEmpty, IrKind::Scalar) => sized,
        (Keyword::NonEmpty, IrKind::Sequence | IrKind::Map)
        | (Keyword::Unique, IrKind::Sequence) => true,
        (
            Keyword::Min
            | Keyword::Max
            | Keyword::ExclusiveMin
            | Keyword::ExclusiveMax
            | Keyword::MinLength
            | Keyword::MaxLength
            | Keyword::Pattern
            | Keyword::Format
            | Keyword::EnumValues
            | Keyword::NotEnumValues
            | Keyword::NonEmpty
            | Keyword::Unique,
            _,
        ) => false,
    }
}

/// The FR-029 keyword vocabulary, as the engine's `Constraint` spells it.
pub const KEYWORDS: [&str; 12] = [
    "min",
    "max",
    "exclusiveMin",
    "exclusiveMax",
    "minLength",
    "maxLength",
    "pattern",
    "enumValues",
    "notEnumValues",
    "nonEmpty",
    "unique",
    "format",
];

/// Project an admitted semantic-core constraint into Semantic IR's keyword and
/// primitive operands. The grammar model's adjacent wire wrappers do not become
/// IR nodes or operands (FR-034's lowering table).
fn keyword_and_operands(constraint: &Constraint) -> (String, serde_json::Map<String, Value>) {
    let one = |name: &str, value| serde_json::Map::from_iter([(name.to_string(), value)]);
    let (keyword, operands) = match constraint {
        Constraint::Min { value, .. } => ("min", one("value", value.to_json_value())),
        Constraint::Max { value, .. } => ("max", one("value", value.to_json_value())),
        Constraint::ExclusiveMin { value, .. } => {
            ("exclusiveMin", one("value", value.to_json_value()))
        }
        Constraint::ExclusiveMax { value, .. } => {
            ("exclusiveMax", one("value", value.to_json_value()))
        }
        Constraint::MinLength { value, .. } => ("minLength", one("value", Value::from(*value))),
        Constraint::MaxLength { value, .. } => ("maxLength", one("value", Value::from(*value))),
        Constraint::Pattern { regex, dialect, .. } => (
            "pattern",
            serde_json::Map::from_iter([
                ("regex".to_string(), Value::String(regex.clone())),
                ("dialect".to_string(), Value::String(dialect.clone())),
            ]),
        ),
        Constraint::EnumValues { values, .. } => (
            "enumValues",
            one(
                "values",
                Value::Array(values.iter().map(|value| value.to_json_value()).collect()),
            ),
        ),
        Constraint::NotEnumValues { values, .. } => (
            "notEnumValues",
            one(
                "values",
                Value::Array(values.iter().map(|value| value.to_json_value()).collect()),
            ),
        ),
        Constraint::NonEmpty { .. } => ("nonEmpty", serde_json::Map::new()),
        Constraint::Unique { .. } => ("unique", serde_json::Map::new()),
        Constraint::Format { name, .. } => ("format", one("name", Value::String(name.clone()))),
    };
    (keyword.to_string(), operands)
}

// ---------------------------------------------------------------------------
// Lowering one artifact
// ---------------------------------------------------------------------------

/// What a lowering needs to know about the artifact besides its
/// extraction: the identity root and the naming decisions
/// [`lower_bundle`] made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactContext<'a> {
    /// Package identity used to mint nodes and source loci for this artifact.
    pub package: &'a PackageIdentity,
    /// Frontmatter `id`.
    pub id: &'a str,
    /// Bundle-root-relative document path.
    pub path: &'a str,
    /// The FR-093 `displayName`, already an `Identifier`.
    pub display_name: &'a str,
    /// The definition's `roles`, sorted and de-duplicated.
    pub roles: Vec<String>,
    /// The construct the artifact's object type declares, if any.
    pub construct: Option<&'a Construct>,
}

impl<'a> ArtifactContext<'a> {
    /// The IR `kind` a definition of the artifact carries: its construct
    /// kind, or `record`.
    pub fn kind(&self) -> Kind {
        self.construct.map_or(Kind::Record, |construct| {
            Kind::Construct(construct.kind.clone())
        })
    }

    pub(crate) fn head(&self) -> Locus {
        Locus::head(&self.package.source(), self.path)
    }

    pub(crate) fn at(&self, line: usize, column: usize) -> Locus {
        Locus::new(&self.package.source(), self.path, line, column)
    }

    /// `type/<id>`: the definition's identity, minted from the artifact id
    /// verbatim. An id that mints no segment is `UNSLUGGABLE_NAME` at the
    /// head.
    pub(crate) fn type_identity(&self) -> Result<String, LowerError> {
        self.package
            .type_identity(self.id)
            .map_err(|unsluggable| LowerError::Blocked(vec![unsluggable.diagnostic(self.head())]))
    }
}

/// One lowered definition, its constrained-field aliases, and the
/// non-blocking diagnostics it raised (`DECLARED_LOSS`).
#[derive(Debug, Clone, PartialEq)]
pub struct Lowering {
    /// Primary IR type definition produced for the artifact.
    pub definition: TypeDefinition,
    /// Additional alias definitions minted for constrained fields where needed.
    pub aliases: Vec<TypeDefinition>,
    /// Non-blocking findings produced while lowering the artifact.
    pub diagnostics: Vec<Diagnostic>,
}

/// Why an artifact produced no definition.
#[derive(Debug, Clone, PartialEq)]
pub enum LowerError {
    /// `availability.fields.state` is `unavailable` or `missing`: FR-092
    /// pass one raised `ARTIFACT_NOT_LOWERED`, which is not re-raised here.
    NotLowered,
    /// A field's token has no definition behind it: FR-092 pass two raised
    /// the diagnostic, which is not re-raised here.
    Unresolved {
        /// Name of the field, parameter, or return site whose type could not be lowered.
        field: String,
    },
    /// The frontend's own blocking findings over the artifact, with any
    /// non-blocking ones raised before them.
    Blocked(Vec<Diagnostic>),
}

impl fmt::Display for LowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LowerError::NotLowered => f.write_str("the artifact's fields are unavailable"),
            LowerError::Unresolved { field } => write!(f, "field `{field}` has no resolution"),
            LowerError::Blocked(diagnostics) => {
                write!(f, "{} blocking diagnostic(s)", diagnostics.len())
            }
        }
    }
}

impl std::error::Error for LowerError {}

/// Collects diagnostics and remembers whether one of them blocks.
#[derive(Debug, Default)]
pub(crate) struct Sink {
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) blocked: bool,
}

impl Sink {
    pub(crate) fn push(&mut self, diagnostic: Diagnostic) {
        self.blocked |= diagnostic.blocking;
        self.diagnostics.push(diagnostic);
    }

    fn finish(
        self,
        definition: TypeDefinition,
        aliases: Vec<TypeDefinition>,
    ) -> Result<Lowering, LowerError> {
        if self.blocked {
            Err(LowerError::Blocked(self.diagnostics))
        } else {
            Ok(Lowering {
                definition,
                aliases,
                diagnostics: self.diagnostics,
            })
        }
    }

    /// `value` unless a diagnostic blocked, in which case the diagnostics.
    pub(crate) fn finish_with<T>(self, value: T) -> Result<T, LowerError> {
        if self.blocked {
            Err(LowerError::Blocked(self.diagnostics))
        } else {
            Ok(value)
        }
    }
}

/// The `origin` of a definition: the artifact's path at line 1, column 1.
fn head_origin(ctx: &ArtifactContext<'_>) -> Origin {
    Origin::Source(ctx.head())
}

/// Lower one object artifact to a `record` (FR-093 "The record", "The
/// fields", "Declared losses").
///
/// `resolutions` are the FR-092 classifications of this artifact's fields
/// (entries of other artifacts are ignored); `rows` are the declaration
/// rows [`crate::rows::field_rows`] re-read from the document.
#[implements("FR-093-AC-8")]
pub fn lower_record(
    extraction: &SemanticExtraction,
    resolutions: &[Resolved],
    rows: &[RowLocus],
    ctx: &ArtifactContext<'_>,
) -> Result<Lowering, LowerError> {
    let fields_state = &extraction.availability.fields;
    if matches!(
        fields_state.state,
        AvailabilityState::Unavailable | AvailabilityState::Missing
    ) {
        return Err(LowerError::NotLowered);
    }
    let type_identity = ctx.type_identity()?;
    let mut sink = Sink::default();
    if fields_state.lossy {
        sink.push(
            Loss::LossyExtraction
                .diagnostic(&format!("artifact {} ({})", ctx.id, ctx.path), ctx.head()),
        );
    }
    let decls = extraction.fields.as_deref().unwrap_or(&[]);
    let field_features = extraction
        .model
        .as_ref()
        .and_then(|model| model.field_features.as_deref())
        .unwrap_or_default();
    let mut fields = Vec::with_capacity(decls.len());
    let mut aliases = Vec::new();
    let mut codes: BTreeMap<String, Locus> = BTreeMap::new();
    for (index, decl) in decls.iter().enumerate() {
        let locus = locate(rows, index, &decl.name)
            .map(|r| ctx.at(r.line, r.column))
            .unwrap_or_else(|| ctx.head());
        let resolved = resolutions
            .iter()
            .find(|r| r.artifact == ctx.id && r.site == Site::Field && r.field == decl.name)
            .map(|r| &r.resolution);
        let identity = match ctx.package.field_identity(ctx.id, &decl.name) {
            Ok(identity) => identity,
            Err(unsluggable) => {
                sink.push(unsluggable.diagnostic(locus.clone()));
                continue;
            }
        };
        let feature = field_features
            .iter()
            .find(|feature| feature.field == decl.name);
        let authored_presence = feature.and_then(|feature| feature.presence);
        let mut field = lower_field(
            decl,
            authored_presence,
            resolved,
            identity,
            locus.clone(),
            ctx,
            &mut sink,
        )?;
        if let Some(links) = feature.and_then(|feature| feature.links.as_deref()) {
            field.extensions.push(field_links_extension(links));
        }
        if decl.constraints.as_deref().is_some_and(|c| !c.is_empty()) {
            let kind = resolved.and_then(ResolvedKind::of);
            let mut constraints = Vec::new();
            let decimal_alias = decl.type_ref.decimal.is_some();
            let applies_to = if decimal_alias {
                ctx.package
                    .alias_identity(ctx.id, &decl.name)
                    .map_err(|unsluggable| {
                        LowerError::Blocked(vec![unsluggable.diagnostic(locus.clone())])
                    })?
            } else {
                field.identity.clone()
            };
            lower_constraints(
                decl,
                &applies_to,
                kind,
                &locus,
                ctx,
                &mut codes,
                &mut constraints,
                &mut sink,
            );
            if decimal_alias {
                let alias_identity = applies_to;
                let target = field.type_ref.clone();
                let decimal = field.decimal.take();
                field.type_ref = alias_identity.clone();
                aliases.push(TypeDefinition {
                    identity: alias_identity,
                    display_name: alias_display_name(ctx.display_name, &decl.name),
                    kind: Kind::Alias,
                    roles: Vec::new(),
                    origin: Origin::Source(locus.clone()),
                    constraints,
                    extensions: Vec::new(),
                    unknown_policy: UnknownPolicy::Reject,
                    scalar: None,
                    decimal,
                    target: Some(target),
                    inner: None,
                    fields: None,
                    variants: None,
                    positions: None,
                    relationships: None,
                    operations: None,
                    clauses: None,
                    construct: ConstructMembers::default(),
                });
            } else {
                field.constraints = constraints;
            }
        }
        fields.push(field);
    }
    sink.finish(
        TypeDefinition {
            identity: type_identity,
            display_name: ctx.display_name.to_string(),
            kind: Kind::Record,
            roles: ctx.roles.clone(),
            origin: head_origin(ctx),
            // Every field constraint lives on its alias.
            constraints: Vec::new(),
            extensions: Vec::new(),
            unknown_policy: UnknownPolicy::Reject,
            scalar: None,
            decimal: None,
            target: None,
            inner: None,
            fields: Some(fields),
            variants: None,
            positions: None,
            // Filled by `lower_bundle`, which holds the document, the registry
            // and the index the three need; a record always carries the three
            // lists, an enumeration or scalar never does.
            relationships: Some(Vec::new()),
            operations: Some(Vec::new()),
            clauses: Some(Vec::new()),
            construct: ConstructMembers::default(),
        },
        aliases,
    )
}

/// The links of one field, by verb in column order, each with the identities
/// its cell names in cell order.
#[implements("FR-093-AC-15")]
fn field_links_extension(links: &[FieldLinkDecl]) -> Extension {
    let links: Vec<Value> = links
        .iter()
        .map(|link| serde_json::json!({ "verb": link.verb, "targets": link.targets }))
        .collect();
    Extension {
        identity: FIELD_LINKS_EXTENSION.to_string(),
        version: FIELD_EXTENSION_VERSION.to_string(),
        required: false,
        payload: serde_json::json!({ "links": links }),
    }
}

/// Lower one `FieldDecl` at `locus` to an IR `field` (FR-093 "The fields",
/// "Declared losses") under the already-minted `identity`: `typeRef` from
/// the FR-092 `resolved` classification, multiplicity default `{1,1}`,
/// authored or legacy presence, nullable default `false`, and `defaultKind: none`.
/// Both Properties rows and operation parameters use the same lowering.
#[implements("FR-093-AC-8")]
#[implements("FR-106-AC-5")]
pub(crate) fn lower_field(
    decl: &quire_rs::semantic::FieldDecl,
    authored_presence: Option<AuthoredPresence>,
    resolved: Option<&Resolution>,
    identity: String,
    locus: Locus,
    ctx: &ArtifactContext<'_>,
    sink: &mut Sink,
) -> Result<Field, LowerError> {
    let Some(type_ref) = resolved.and_then(|r| r.type_ref(ctx.package)) else {
        return Err(LowerError::Unresolved {
            field: decl.name.clone(),
        });
    };
    let multiplicity = crate::document::normalized_multiplicity(
        decl.type_ref
            .multiplicity
            .clone()
            .unwrap_or_else(Multiplicity::one),
    );
    if authored_presence.is_none() && multiplicity.lower == 0 && multiplicity.upper.is_none() {
        sink.push(Loss::RequiredCollectionPresence.diagnostic(
            &format!(
                "field {} is a 0..* collection with no authored presence and defaults to optional",
                decl.name
            ),
            locus.clone(),
        ));
    }
    let presence = match authored_presence {
        Some(AuthoredPresence::Required) => Presence::Required,
        Some(AuthoredPresence::Optional) => Presence::Optional,
        None => Presence::of(&multiplicity),
    };
    let mut extensions = Vec::new();
    if decl.identity == Some(true) {
        extensions.push(Extension {
            identity: IDENTITY_FIELD_EXTENSION.to_string(),
            version: FIELD_EXTENSION_VERSION.to_string(),
            required: false,
            payload: serde_json::json!({}),
        });
    }
    Ok(Field {
        identity,
        name: decl.name.clone(),
        type_ref,
        decimal: decl.type_ref.decimal.clone(),
        presence,
        nullable: decl.nullable.unwrap_or(false),
        default_kind: DefaultKind::None,
        origin: Origin::Source(locus),
        extensions,
        multiplicity,
        unit: decl.type_ref.unit.clone(),
        constraints: Vec::new(),
    })
}

/// The constraints of one field row under FR-029, each with `appliesTo`
/// the row's own field identity (gap 1 of FCD #199/#200: inline on the
/// field, no synthetic alias), with `DUPLICATE_CONSTRAINT` on a repeated
/// keyword or a colliding `diagnosticCode` and `CONSTRAINT_NOT_APPLICABLE`
/// from the RULES.md table — the frontend's own gate, raised at the row
/// before the reader could see the field.
#[allow(clippy::too_many_arguments)]
fn lower_constraints(
    decl: &quire_rs::semantic::FieldDecl,
    field_identity: &str,
    kind: Option<ResolvedKind<'_>>,
    locus: &Locus,
    ctx: &ArtifactContext<'_>,
    codes: &mut BTreeMap<String, Locus>,
    out: &mut Vec<ConstraintNode>,
    sink: &mut Sink,
) {
    let mut row_keywords: BTreeSet<String> = BTreeSet::new();
    for constraint in decl.constraints.as_deref().unwrap_or(&[]) {
        let (keyword, mut operands) = keyword_and_operands(constraint);
        if !row_keywords.insert(keyword.clone()) {
            sink.push(Diagnostic::frontend(
                Code::DuplicateConstraint,
                format!(
                    "field {} carries the constraint keyword `{keyword}` twice",
                    decl.name
                ),
                Some(locus.clone()),
            ));
            continue;
        }
        let code = diagnostic_code(ctx.package, ctx.display_name, &decl.name, &keyword);
        if let Some(first) = codes.get(&code) {
            sink.push(
                Diagnostic::frontend(
                    Code::DuplicateConstraint,
                    format!(
                        "constraint `{keyword}` of field {} yields diagnosticCode {code}, already minted at line {}",
                        decl.name, first.start_line
                    ),
                    Some(locus.clone()),
                )
                .with_related(first.clone()),
            );
            continue;
        }
        if let Some(kind) = kind {
            let (k, s) = kind.pair();
            if !applies_to(&keyword, k, s) {
                let resolved = if s.is_empty() {
                    k.to_string()
                } else {
                    format!("{k} {s}")
                };
                sink.push(Diagnostic::frontend(
                    Code::ConstraintNotApplicable,
                    format!(
                        "constraint `{keyword}` does not apply to field {}, whose type resolves to {resolved} (crates/semantic-ir/RULES.md applicability table)",
                        decl.name
                    ),
                    Some(locus.clone()),
                ));
                continue;
            }
        }
        // FR-144:97-99 carries Decimal bounds in the exact decimal-string
        // domain. The engine may deserialize an authored `min: 0` as a JSON
        // number, so normalize numeric bound operands before the IR reader
        // checks the exact wire spelling.
        if matches!(kind, Some(ResolvedKind::Scalar("decimal")))
            && matches!(
                keyword.as_str(),
                "min" | "max" | "exclusiveMin" | "exclusiveMax"
            )
        {
            if let Some(value) = operands.get("value").and_then(Value::as_number) {
                let value = value.to_string();
                operands.insert("value".to_string(), Value::String(value));
            }
        }
        // FR-144: integer bounds are exact decimal strings on the IR wire,
        // including values that happen to fit in a JSON number. Keeping the
        // spelling as a string prevents a later reader from treating the
        // authored bound as an already-rounded JavaScript number.
        if matches!(kind, Some(ResolvedKind::Scalar("integer")))
            && matches!(
                keyword.as_str(),
                "min" | "max" | "exclusiveMin" | "exclusiveMax"
            )
        {
            if let Some(value) = operands.get("value").and_then(Value::as_number) {
                let value = value.to_string();
                operands.insert("value".to_string(), Value::String(value));
            }
        }
        let identity = match ctx
            .package
            .constraint_identity(ctx.id, &decl.name, &keyword)
        {
            Ok(identity) => identity,
            Err(unsluggable) => {
                sink.push(unsluggable.diagnostic(locus.clone()));
                continue;
            }
        };
        codes.insert(code.clone(), locus.clone());
        out.push(ConstraintNode {
            identity,
            keyword,
            operands,
            applies_to: field_identity.to_string(),
            diagnostic_code: code,
            origin: Origin::Source(locus.clone()),
        });
    }
}

// ---------------------------------------------------------------------------
// Lowering the bundle
// ---------------------------------------------------------------------------

/// Every definition of one lift and the diagnostics of this stage.
///
/// `types` holds the lowered artifact in document path order — a kernel
/// scalar mints no entry here (gap 1 of FCD #199/#200); FR-097 sorts by
/// identity.
/// `diagnostics` holds FR-092's diagnostics followed by this stage's own;
/// the engine's stay in [`Extractions::diagnostics`].
#[derive(Debug, Clone, Default)]
pub struct Lowered {
    /// IR type definitions and any aliases emitted for the bundle.
    pub types: Vec<TypeDefinition>,
    /// Population nodes emitted beside the type definitions.
    pub populations: Vec<Population>,
    /// Resolution and lowering findings, or only bundle limit findings after an early stop.
    pub diagnostics: Vec<Diagnostic>,
    /// The construct kinds `types` use, each once, sorted by kind.
    pub constructs: Vec<Construct>,
}

/// Lower every artifact of `bundle` under `limits` (FR-093, NFR-031).
///
/// A breach of `maxDocuments`, `maxDocumentBytes` or `maxDepth` terminates
/// the lowering with those diagnostics alone; a breach of
/// `maxFieldsPerRecord` or `maxClauseBytes` skips the offending artifact.
/// Every node this frontend mints carries a `source` origin (gap 1 of FCD
/// #199/#200 removed the last generated one), so no generator version is
/// taken.
#[implements("FR-143-AC-13")]
#[implements("FR-143-AC-14")]
#[implements("FR-094-AC-18")]
#[implements("FR-143-AC-17")]
pub fn lower_bundle(
    bundle: &Bundle,
    extractions: &Extractions,
    resolutions: &Resolutions,
    limits: &Limits,
) -> Lowered {
    let bundle_breaches = check_bundle(bundle, limits);
    if !bundle_breaches.is_empty() {
        return Lowered {
            diagnostics: bundle_breaches,
            ..Lowered::default()
        };
    }
    let package = PackageIdentity::from(bundle.package());
    let source_identity = package.source();
    let mut own: Vec<Diagnostic> = Vec::new();
    let mut types: Vec<TypeDefinition> = Vec::new();

    // `names` holds the declared display names; `taken` the id slugs that
    // mint `type/` identities — both against a second artifact colliding
    // with the first.
    let mut names: BTreeMap<String, Locus> = BTreeMap::new();
    let mut taken: BTreeMap<String, (String, Locus)> = BTreeMap::new();
    let mut pending: Vec<Pending> = Vec::new();
    let mut population_sources = Vec::new();
    // The `type/` identities of artifacts whose lowering failed: an edge
    // naming one is refused with its source (`assign_owners`).
    let mut lowered_to_nothing: BTreeSet<String> = BTreeSet::new();
    // The IR roles of every object-typed artifact of the bundle, by id: what
    // a construct reference names and is admitted by (FR-143).
    let artifact_roles: BTreeMap<String, Vec<String>> = bundle
        .documents()
        .iter()
        .filter_map(|d| {
            let object = d.object()?;
            let object_type = bundle.object_type(object)?;
            Some((
                d.id().to_string(),
                roles(&object_type.module, object, object_type.archetype.roles()),
            ))
        })
        .collect();

    for document in bundle.documents() {
        let Some(object) = document.object() else {
            continue;
        };
        let Some(extracted) = extractions.artifacts.get(document.id()) else {
            continue;
        };
        if !matches!(
            resolutions.outcomes.get(document.id()),
            Some(Outcome::Definition)
        ) {
            continue;
        }
        let head = Locus::head(&source_identity, document.path());
        let artifact = ArtifactRef::of(document);
        if !is_identifier(&artifact.display_name) {
            own.push(Diagnostic::frontend(
                Code::UnnameableArtifact,
                format!(
                    "artifact {} ({}) has neither a frontmatter `name` nor a `title` that is an Identifier; no definition name can be taken from `{}`",
                    document.id(),
                    document.path(),
                    artifact.display_name
                ),
                Some(head),
            ));
            continue;
        }
        // The identity is `type/<id>`: the id verbatim, so an id carrying a
        // character `semanticIdentity` does not admit, or no ASCII
        // alphanumeric at all, mints no identity, whatever the declared name.
        let id_slug = match id_segment(document.id()) {
            Ok(s) => s,
            Err(unsluggable) => {
                own.push(unsluggable.diagnostic(head));
                continue;
            }
        };
        // Contract case (a): two declarations of one verbatim `displayName`.
        if let Some(first) = names.get(&artifact.display_name) {
            own.push(
                Diagnostic::frontend(
                    Code::DuplicateTypeName,
                    format!(
                        "artifact {} ({}) lowers to type name `{}`, already declared by {}",
                        document.id(),
                        document.path(),
                        artifact.display_name,
                        first.path
                    ),
                    Some(head),
                )
                .with_related(first.clone()),
            );
            continue;
        }
        // Contract case (b): two distinct ids whose slugs coincide mint one
        // `type/` identity.
        if let Some((first_id, first)) = taken.get(&id_slug) {
            own.push(
                Diagnostic::frontend(
                    Code::UnsluggableName,
                    format!(
                        "artifact {} ({}) id and earlier id `{first_id}` both mint the identity segment `{id_slug}`; no distinct identity segment can be minted",
                        document.id(),
                        document.path()
                    ),
                    Some(head),
                )
                .with_related(first.clone()),
            );
            continue;
        }
        names.insert(artifact.display_name.clone(), head.clone());
        taken.insert(id_slug, (document.id().to_string(), head.clone()));

        let extraction_breaches = check_extraction(extracted, &source_identity, limits);
        if !extraction_breaches.is_empty() {
            own.extend(extraction_breaches);
            continue;
        }

        let Some(object_type) = bundle.object_type(object) else {
            // FR-091 raised `UNKNOWN_OBJECT_TYPE`; nothing was extracted.
            continue;
        };
        if let Some(construct) = object_type
            .construct
            .as_ref()
            .filter(|construct| construct.declaration.meaning == POPULATION_MEANING)
        {
            // A population does not define a type for any of the other
            // declarations to reference.
            lowered_to_nothing.extend(package.type_identity(document.id()).ok());
            if extracted
                .extraction
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.severity == SemanticSeverity::Error)
            {
                continue;
            }
            match population_declaration(&extracted.extraction, &construct.declaration) {
                Ok(declaration) => population_sources.push(PopulationSource {
                    artifact,
                    construct,
                    declaration,
                }),
                Err(rule) => own.push(refusal(document.id(), document.path(), object, &rule, head)),
            }
            continue;
        }
        let ctx = ArtifactContext {
            package: &package,
            id: document.id(),
            path: document.path(),
            display_name: &artifact.display_name,
            roles: roles(&object_type.module, object, object_type.archetype.roles()),
            construct: object_type.construct.as_ref(),
        };
        let declaration = ctx.construct.map(|construct| &construct.declaration);
        let mut projections = Vec::new();
        let outcome = if declaration.is_some_and(|d| d.shape == Shape::Enumeration) {
            if let Some(rule) = unlowered_declaration(declaration, &extracted.extraction) {
                own.push(refusal(document.id(), document.path(), object, &rule, head));
                lowered_to_nothing.extend(package.type_identity(document.id()).ok());
                continue;
            }
            match values_rows(document, object_type) {
                Ok(rows) => {
                    let stray = stray_payloads(document, &rows);
                    if stray.is_empty() {
                        lower_enum(
                            &rows,
                            &resolutions.resolutions,
                            extracted.extraction.model.as_ref(),
                            &artifact_roles,
                            &ctx,
                            object,
                        )
                    } else {
                        // FR-147: a payload binds the variant its row names.
                        Err(LowerError::Blocked(
                            stray
                                .into_iter()
                                .map(|row| {
                                    Diagnostic::with_disposition(
                                        Code::ArtifactNotLowered,
                                        Disposition::NotLowered(NotLoweredReason::Other),
                                        format!(
                                            "artifact {} ({}) lowers to no enumeration: its `## Payloads` row `{}` names no `## Values` row or repeats an earlier row",
                                            document.id(),
                                            document.path(),
                                            row.value
                                        ),
                                        Some(ctx.at(row.line, row.column)),
                                    )
                                })
                                .collect(),
                        ))
                    }
                }
                Err(unsatisfied) => {
                    own.push(Diagnostic::with_disposition(
                        Code::ArtifactNotLowered,
                        Disposition::NotLowered(NotLoweredReason::Other),
                        format!(
                            "artifact {} ({}) lowers to no definition: the `values` locator is unsatisfied ({unsatisfied})",
                            document.id(),
                            document.path()
                        ),
                        Some(head),
                    ));
                    continue;
                }
            }
        } else if declaration.is_some_and(|d| d.shape == Shape::Tuple) {
            // FR-147: a tuple lowers from its `## Positions` table.
            if let Some(rule) = unlowered_declaration(declaration, &extracted.extraction) {
                own.push(refusal(document.id(), document.path(), object, &rule, head));
                lowered_to_nothing.extend(package.type_identity(document.id()).ok());
                continue;
            }
            match positions_rows(document) {
                Ok(rows) => lower_tuple(&rows, &resolutions.resolutions, &ctx),
                Err(unsatisfied) => Err(LowerError::Blocked(vec![Diagnostic::with_disposition(
                    Code::ArtifactNotLowered,
                    Disposition::NotLowered(NotLoweredReason::Other),
                    format!(
                        "artifact {} ({}) lowers to no tuple: its `## Positions` table is unsatisfied ({unsatisfied})",
                        document.id(),
                        document.path()
                    ),
                    Some(head.clone()),
                )])),
            }
        } else {
            let rows = field_rows(document.raw());
            lower_record(&extracted.extraction, &resolutions.resolutions, &rows, &ctx).and_then(
                |mut lowering| {
                    // FR-094: the record's edges, clauses and operations.
                    let relationships = lower_relationship_rows(
                        document,
                        object_type,
                        bundle,
                        &resolutions.outcomes,
                        &ctx,
                        &extracted.extraction,
                    )
                    .map_err(LowerError::Blocked)?;
                    let clauses = lower_clauses(&extracted.extraction, &ctx)?;
                    let (operations, operation_diagnostics) = lower_operations(
                        &extracted.extraction,
                        &resolutions.resolutions,
                        &operation_rows(
                            document.raw(),
                            extracted.extraction.operations.as_deref().unwrap_or(&[]),
                        ),
                        &ctx,
                    )?;
                    lowering.definition.relationships = Some(relationships.navigation);
                    projections = relationships.projections;
                    lowering.definition.clauses = Some(clauses);
                    lowering.definition.operations = Some(operations);
                    lowering.diagnostics.extend(operation_diagnostics);
                    // FR-143: the construct the object type names.
                    shape(
                        object,
                        &extracted.extraction,
                        &artifact_roles,
                        &mut lowering.definition,
                        &resolutions.resolutions,
                        &ctx,
                        &projections,
                    )?;
                    lower_native_binding(document, object_type, &mut lowering.definition, &ctx)?;
                    Ok(lowering)
                },
            )
        };
        if outcome.is_err() {
            if let Ok(identity) = package.type_identity(document.id()) {
                lowered_to_nothing.insert(identity);
            }
        }
        match outcome {
            Ok(lowering) => {
                let owner_from_model = lowering.definition.construct.owner.is_some();
                pending.push(Pending {
                    id: document.id().to_string(),
                    path: document.path().to_string(),
                    object: object.to_string(),
                    head,
                    lowering,
                    construct: object_type.construct.clone(),
                    projections,
                    owner_from_model,
                    state_field: authored_state_field(&extracted.extraction),
                });
            }
            Err(LowerError::Blocked(diagnostics)) => own.extend(diagnostics),
            Err(LowerError::NotLowered) | Err(LowerError::Unresolved { .. }) => {}
        }
    }
    own.extend(bind_state_fields(&mut pending, &mut lowered_to_nothing));
    let of_the_bundle = format!("ix://{}/", package.package());
    let refusals = assign_owners(&mut pending, lowered_to_nothing, &of_the_bundle);
    let mut constructs: BTreeMap<ConstructKind, Construct> = BTreeMap::new();
    for construct in pending.iter().filter_map(|item| item.construct.as_ref()) {
        constructs
            .entry(construct.kind.clone())
            .or_insert_with(|| construct.clone());
    }
    for item in pending {
        own.extend(item.lowering.diagnostics);
        types.push(item.lowering.definition);
        types.extend(item.lowering.aliases);
    }
    own.extend(refusals);
    let emitted_types = types.iter().map(|node| node.identity.as_str()).collect();
    let mut populations = Vec::new();
    for source in population_sources {
        match source.lower(bundle, &package, &resolutions.outcomes, &emitted_types) {
            Ok(population) => {
                constructs
                    .entry(population.kind.clone())
                    .or_insert_with(|| source.construct.clone());
                populations.push(population);
            }
            Err(diagnostic) => own.push(*diagnostic),
        }
    }

    own.extend(identity_collisions(&types, &populations));
    let mut diagnostics: Vec<Diagnostic> = resolutions.diagnostics.clone();
    diagnostics.extend(own);
    Lowered {
        types,
        populations,
        diagnostics,
        constructs: constructs.into_values().collect(),
    }
}

#[implements("FR-143-AC-14")]
fn population_declaration<'a>(
    extraction: &'a SemanticExtraction,
    construct: &Declaration,
) -> Result<&'a PopulationDecl, String> {
    if let Some(rule) = construct
        .rules
        .iter()
        .find(|rule| rule.requires().1 == ConstructPresence::Required)
    {
        return Err(format!(
            "it selects the `{}` rule, which requires a type-definition member",
            rule.name()
        ));
    }
    if let Some(member) = Member::ALL
        .iter()
        .find(|&&member| construct.presence(member) == ConstructPresence::Required)
    {
        return Err(format!(
            "it requires the type-definition member `{}`",
            member.name()
        ));
    }
    if let Some(rule) = unlowered_declaration(Some(construct), extraction) {
        return Err(rule);
    }
    if extraction
        .fields
        .as_ref()
        .is_some_and(|fields| !fields.is_empty())
        || extraction
            .operations
            .as_ref()
            .is_some_and(|operations| !operations.is_empty())
        || extraction
            .clauses
            .as_ref()
            .is_some_and(|clauses| !clauses.is_empty())
    {
        return Err(
            "it declares fields, operations or clauses that a population cannot carry".to_owned(),
        );
    }
    extraction
        .model
        .as_ref()
        .and_then(|model| model.population.as_ref())
        .ok_or_else(|| "it declares no typed population extent and members".to_owned())
}

/// Check every node the frontend admitted after the name-level pass. Name
/// collisions are intentionally handled earlier as `DUPLICATE_TYPE_NAME`;
/// this pass catches cross-kind collisions such as an authored `NoteRevision`
/// type whose no-slot identity a field or operation elsewhere in the bundle
/// also mints (FCD #199/#200 gap 2: none of these kinds mints its own
/// `NodeKind` segment, so two different kinds can land on the same
/// identity).
#[implements("FR-143-AC-14")]
#[implements("FR-095-AC-14", "FR-095-AC-20")]
fn identity_collisions(types: &[TypeDefinition], populations: &[Population]) -> Vec<Diagnostic> {
    let mut seen: BTreeMap<String, Locus> = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut nodes: Vec<_> = types
        .iter()
        .flat_map(identities_of)
        .chain(
            populations
                .iter()
                .map(|node| (node.identity.clone(), source_locus(&node.origin))),
        )
        .collect();
    // One artifact owns each path. Stable ordering keeps the member-kind
    // precedence of identities_of within each artifact, including its aliases.
    nodes.sort_by(|(_, left), (_, right)| left.path.cmp(&right.path));
    for (identity, locus) in nodes {
        if let Some(first) = seen.get(&identity) {
            let diagnostic = Diagnostic::frontend(
                Code::DuplicateIdentity,
                format!("identity `{identity}` is already minted by an earlier node"),
                Some(locus.clone()),
            )
            .with_related(first.clone());
            diagnostics.push(diagnostic);
        } else {
            seen.insert(identity, locus);
        }
    }
    diagnostics
}

fn source_locus(origin: &Origin) -> Locus {
    let Origin::Source(locus) = origin;
    locus.clone()
}

fn identities_of(definition: &TypeDefinition) -> Vec<(String, Locus)> {
    let mut out = vec![(
        definition.identity.clone(),
        source_locus(&definition.origin),
    )];
    out.extend(
        definition
            .constraints
            .iter()
            .map(|node| (node.identity.clone(), source_locus(&node.origin))),
    );
    for field in definition.fields.iter().flatten() {
        out.push((field.identity.clone(), source_locus(&field.origin)));
        out.extend(
            field
                .constraints
                .iter()
                .map(|node| (node.identity.clone(), source_locus(&node.origin))),
        );
    }
    out.extend(
        definition
            .variants
            .iter()
            .flatten()
            .map(|variant| (variant.identity.clone(), source_locus(&variant.origin))),
    );
    out.extend(
        definition
            .positions
            .iter()
            .flatten()
            .map(|position| (position.identity.clone(), source_locus(&position.origin))),
    );
    out.extend(
        definition
            .relationships
            .iter()
            .flatten()
            .map(|relationship| {
                (
                    relationship.identity.clone(),
                    source_locus(&relationship.origin),
                )
            }),
    );
    for operation in definition.operations.iter().flatten() {
        out.push((operation.identity.clone(), source_locus(&operation.origin)));
        out.extend(
            operation
                .params
                .iter()
                .map(|param| (param.identity.clone(), source_locus(&param.origin))),
        );
    }
    out.extend(
        definition
            .clauses
            .iter()
            .flatten()
            .map(|clause| (clause.identity.clone(), source_locus(&clause.origin))),
    );
    let construct = &definition.construct;
    out.extend(
        construct
            .states
            .iter()
            .flatten()
            .map(|state| (state.identity.clone(), source_locus(&state.origin))),
    );
    out.extend(construct.transitions.iter().flatten().map(|transition| {
        (
            transition.identity.clone(),
            source_locus(&transition.origin),
        )
    }));
    out.extend(
        construct
            .steps
            .iter()
            .flatten()
            .map(|step| (step.identity.clone(), source_locus(&step.origin))),
    );
    out
}

/// The document of `bundle` at `path`.
pub fn document_at<'a>(bundle: &'a Bundle, path: &str) -> Option<&'a Document> {
    bundle.documents().iter().find(|d| d.path() == path)
}

#[cfg(test)]
mod adjacent_constraint_tests {
    use super::keyword_and_operands;
    use ix_trace_rs::trace;
    use quire_rs::semantic::Constraint;
    use serde_json::{json, Value};

    fn assert_projection(kind: &str, keyword: &str, wire_operands: Value, operands: Value) {
        let mut payload = wire_operands.as_object().unwrap().clone();
        payload.insert("keyword".to_string(), json!(keyword));
        let constraint: Constraint = serde_json::from_value(json!({
            "kind": kind,
            "value": payload,
        }))
        .expect("published semantic-core adjacent constraint");
        let (actual_keyword, actual_operands) = keyword_and_operands(&constraint);
        assert_eq!(actual_keyword, keyword, "{kind}");
        assert_eq!(Value::Object(actual_operands), operands, "{kind}");
    }

    #[trace("TC-1223", "FR-093-AC-4")]
    #[test]
    fn tc_1223_adjacent_numeric_constraint_values_lower_to_exact_ir_primitives() {
        for (kind, keyword) in [
            ("MinConstraint", "min"),
            ("MaxConstraint", "max"),
            ("ExclusiveMinConstraint", "exclusiveMin"),
            ("ExclusiveMaxConstraint", "exclusiveMax"),
        ] {
            for (value_kind, value) in [
                ("number", json!(7)),
                ("string", json!("170141183460469231731687303715884105728")),
            ] {
                assert_projection(
                    kind,
                    keyword,
                    json!({"value": {"kind": value_kind, "value": value}}),
                    json!({"value": value}),
                );
            }
        }
    }

    #[trace("TC-1223", "FR-093-AC-4")]
    #[test]
    fn tc_1223_adjacent_remaining_constraints_keep_ir_operands_without_wire_wrappers() {
        for (kind, keyword, operands) in [
            ("MinLengthConstraint", "minLength", json!({"value": 2})),
            ("MaxLengthConstraint", "maxLength", json!({"value": 17})),
            (
                "PatternConstraint",
                "pattern",
                json!({"regex": "^[a-z]+$", "dialect": "ecma-262"}),
            ),
            ("NonEmptyConstraint", "nonEmpty", json!({})),
            ("UniqueConstraint", "unique", json!({})),
            (
                "FormatConstraint",
                "format",
                json!({"name": "acme:identifier"}),
            ),
        ] {
            assert_projection(kind, keyword, operands.clone(), operands);
        }
        for (kind, keyword) in [
            ("EnumValuesConstraint", "enumValues"),
            ("NotEnumValuesConstraint", "notEnumValues"),
        ] {
            assert_projection(
                kind,
                keyword,
                json!({"values": [
                    {"kind": "string", "value": "active"},
                    {"kind": "number", "value": 3},
                    {"kind": "boolean", "value": false},
                ]}),
                json!({"values": ["active", 3, false]}),
            );
        }
    }
}
