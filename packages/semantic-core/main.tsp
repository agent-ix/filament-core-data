import "@typespec/json-schema";

using TypeSpec.JsonSchema;

/**
 * Semantic-core L3 declaration grammar and kernel scalar library.
 *
 * Issue agent-ix/filament-core-data#35 (FR-031..034). Every Quire object module
 * imports this namespace; it declares what a field, type reference, constraint,
 * relation, operation, clause reference, and enum value *is*, and the closed set
 * of kernel scalars a declaration may bottom out in. It declares no domain
 * vocabulary (NFR-014). Cross-property rules that JSON Schema cannot express
 * are enforced by the semantic-core reader (FR-031, "Grammar rules the reader
 * enforces").
 */
@jsonSchema("https://schemas.agent-ix.org/semantic-core/0.4.4/")
namespace AgentIx.Semantic.Core;

// ---------------------------------------------------------------------------
// Support scalars (patterns aligned with the IR common.schema.json)
// ---------------------------------------------------------------------------

/** A declaration name: letters, digits, underscore; no leading digit. */
@pattern("^[A-Za-z_][A-Za-z0-9_]*$")
scalar Identifier extends string;

/** An enum member name may use single, internal hyphens for exact external spellings. */
@pattern("^[A-Za-z_][A-Za-z0-9_]*(?:-[A-Za-z0-9_]+)*$")
scalar EnumValueName extends string;

/** A stable semantic identity, same pattern as the IR `semanticIdentity`. */
@pattern("^ix://[a-z0-9][a-z0-9._-]*/[A-Za-z0-9][A-Za-z0-9._~:/-]*$")
scalar SemanticId extends string;

/** UCUM case-sensitive symbol charset: printable ASCII, no whitespace. Membership is a consumer concern (FR-034-AC-4). */
@pattern("^[!-~]+$")
scalar UnitSymbol extends string;

/** `filament` (checked by Filament), `ocl`, `sysml`, `fretish`, or a namespaced `<ns>:<name>` language (FR-028). */
@pattern("^(filament|ocl|sysml|fretish|[a-z0-9][a-z0-9.-]*:[A-Za-z0-9][A-Za-z0-9._-]*)$")
scalar ClauseLanguage extends string;

/**
 * An RFC 3339 `date-time` with an upper-case `T` and `Z` and a required offset,
 * for example `2026-11-01T00:00:00Z`. A pattern, because a consumer cannot rely
 * on a `format` assertion being enforced. Each component is bounded on its own,
 * so a day its month does not have is admitted.
 */
@pattern("^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:([0-5][0-9]|60)([.][0-9]+)?(Z|[+-]([01][0-9]|2[0-3]):[0-5][0-9])$")
scalar Rfc3339Instant extends string;

// ---------------------------------------------------------------------------
// Closed vocabularies
// ---------------------------------------------------------------------------

/** Kernel scalar library (FR-032); representations in kernel-scalars.json. */
enum KernelScalar {
  UUID,
  Boolean,
  Integer,
  Decimal,
  Float32,
  Float64,
  String,
  Timestamp,
  Duration,
  Bytes,
  JsonObject,
}

/** FR-040 edge categories; equal to the IR `relationship.category` set. */
enum EdgeCategory {
  structural,
  behavioral,
  dataflow,
  dependency,
  realization,
  governance,
  traceability,
}

/** FR-029 closed keyword set; equal to the IR `constraint.keyword` set. */
enum ConstraintKeyword {
  min,
  max,
  exclusiveMin,
  exclusiveMax,
  pattern,
  minLength,
  maxLength,
  enumValues,
  nonEmpty,
  unique,
  format,
}

/** IR `defaultKind` minus `none` (an absent default lowers to `none`). */
enum DefaultKind {
  semantic,
  representation,
  migration,
}

// ---------------------------------------------------------------------------
// Grammar models
// ---------------------------------------------------------------------------

/** FR-027 multiplicity; absent `upper` is unbounded. Reader: upper >= lower. Every emitted multiplicity carries both `ordered` and `unique`; a producer clamps both to `false` when `upper` is at most one (owner ruling 2026-09-19T15:39:32Z on FCD #199; FLAGS_ON_NON_COLLECTION is deleted, not enforced). */
model Multiplicity {
  @minValue(0) lower: int32;
  @minValue(0) upper?: int32;
  ordered: boolean;
  unique: boolean;
}

/** Precision and scale for a `Decimal` target (FR-032). */
model DecimalPolicy {
	@minValue(1) @maxValue(38) precision: int32;
	@minValue(0) @maxValue(38) scale: int32;
}

/** A reference to a kernel scalar or a semantic type. Reader: `decimal` iff target is Decimal; `unit` only on unit-allowed scalars. */
@oneOf
union TypeRefTarget {
  SemanticId: { kind: "SemanticId"; value: SemanticId },
  KernelScalar: { kind: "KernelScalar"; value: KernelScalar },
}

model TypeRef {
  target: TypeRefTarget;
  multiplicity?: Multiplicity;
  unit?: UnitSymbol;
  decimal?: DecimalPolicy;
}

/** A declared default; `value` shape is decided by the target scalar (FR-031-CON-2 exception). */
model DefaultDecl {
  kind: DefaultKind;
  value?: unknown;
}

/** Source span of a declaration or clause, same shape as the IR `sourceLocus`. */
model SourceLocus {
  sourceIdentity: SemanticId;
  @minLength(1) path: string;
  @minValue(1) startLine: int32;
  @minValue(1) startColumn: int32;
  @minValue(1) endLine?: int32;
  @minValue(1) endColumn?: int32;
}

/** `min`: an exact numeric literal or ISO 8601 string for temporal scalars. */
@oneOf
union MinConstraintValue {
  number: { kind: "number"; value: float64 },
  string: { kind: "string"; value: string },
}

@oneOf
union MaxConstraintValue {
  number: { kind: "number"; value: float64 },
  string: { kind: "string"; value: string },
}

@oneOf
union ExclusiveMinConstraintValue {
  number: { kind: "number"; value: float64 },
  string: { kind: "string"; value: string },
}

@oneOf
union ExclusiveMaxConstraintValue {
  number: { kind: "number"; value: float64 },
  string: { kind: "string"; value: string },
}

model MinConstraint {
  keyword: ConstraintKeyword.min;
  value: MinConstraintValue;
}

model MaxConstraint {
  keyword: ConstraintKeyword.max;
  value: MaxConstraintValue;
}

model ExclusiveMinConstraint {
  keyword: ConstraintKeyword.exclusiveMin;
  value: ExclusiveMinConstraintValue;
}

model ExclusiveMaxConstraint {
  keyword: ConstraintKeyword.exclusiveMax;
  value: ExclusiveMaxConstraintValue;
}

model PatternConstraint {
  keyword: ConstraintKeyword.pattern;
  @minLength(1) regex: string;
  dialect: "ecma-262";
}

model MinLengthConstraint {
  keyword: ConstraintKeyword.minLength;
  @minValue(0) value: int32;
}

model MaxLengthConstraint {
  keyword: ConstraintKeyword.maxLength;
  @minValue(0) value: int32;
}

@oneOf
union EnumValuesConstraintValues {
  string: { kind: "string"; value: string },
  number: { kind: "number"; value: float64 },
  boolean: { kind: "boolean"; value: boolean },
}

model EnumValuesConstraint {
  keyword: ConstraintKeyword.enumValues;
  @minItems(1) values: EnumValuesConstraintValues[];
}

model NonEmptyConstraint {
  keyword: ConstraintKeyword.nonEmpty;
}

model UniqueConstraint {
  keyword: ConstraintKeyword.unique;
}

model FormatConstraint {
  keyword: ConstraintKeyword.format;
  @pattern("^[a-z0-9][a-z0-9.-]*:[A-Za-z0-9][A-Za-z0-9._-]*$") name: string;
}

/** FR-029 constraint declaration, tagged by `kind` with its record in `value`. */
@oneOf
union ConstraintDecl {
  MinConstraint: { kind: "MinConstraint"; value: MinConstraint },
  MaxConstraint: { kind: "MaxConstraint"; value: MaxConstraint },
  ExclusiveMinConstraint: { kind: "ExclusiveMinConstraint"; value: ExclusiveMinConstraint },
  ExclusiveMaxConstraint: { kind: "ExclusiveMaxConstraint"; value: ExclusiveMaxConstraint },
  PatternConstraint: { kind: "PatternConstraint"; value: PatternConstraint },
  MinLengthConstraint: { kind: "MinLengthConstraint"; value: MinLengthConstraint },
  MaxLengthConstraint: { kind: "MaxLengthConstraint"; value: MaxLengthConstraint },
  EnumValuesConstraint: { kind: "EnumValuesConstraint"; value: EnumValuesConstraint },
  NonEmptyConstraint: { kind: "NonEmptyConstraint"; value: NonEmptyConstraint },
  UniqueConstraint: { kind: "UniqueConstraint"; value: UniqueConstraint },
  FormatConstraint: { kind: "FormatConstraint"; value: FormatConstraint },
}

/** A field declaration (one typed Properties row). Reader: unique by name; identity only on 1..1 non-JsonObject. */
model FieldDecl {
  name: Identifier;
  type: TypeRef;
  identity?: boolean;
  nullable?: boolean;
  default?: DefaultDecl;
  doc?: string;
  constraints?: ConstraintDecl[];
}

/** A relationship declaration (FR-028). Absent multiplicity lowers to 0..1; absent composite to false. */
model RelationDecl {
  verb: Identifier;
  category: EdgeCategory;
  composite?: boolean;
  target: SemanticId;
  multiplicity?: Multiplicity;
}

/** A clause reference: language, id, and where the clause text lives. Text itself is never parsed here. */
model ClauseRef {
  language: ClauseLanguage;
  clauseId: Identifier;
  sourceSpan?: SourceLocus;
}

/** An operation declaration (FR-028). Reader: params unique by name; returns carries no unit. */
model OperationDecl {
  name: Identifier;
  params: FieldDecl[];
  returns?: TypeRef;
  pre?: ClauseRef[];
  post?: ClauseRef[];
}

/** An enum member declaration; lowers to an IR variant. */
model EnumValue {
  value: EnumValueName;
  doc?: string;
}
