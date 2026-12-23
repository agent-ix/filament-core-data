---
id: FR-031
title: "Define the semantic-core declaration grammar in TypeSpec"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-007"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-019"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-027"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-028"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-029"
    type: "depends_on"
---
# [FR-031] Define the semantic-core declaration grammar in TypeSpec

## Description

The semantic-core package SHALL define the L3 declaration grammar as TypeSpec
declarations in namespace `AgentIx.Semantic.Core`, so that every Quire object
module imports one authoritative definition of a field, type reference,
constraint, relation, operation, clause reference, and enum value.

## Inputs

- The IR node shapes (FR-027..030) and the IR `common.schema.json` patterns for `semanticIdentity` and `sourceLocus`
- The FR-040 edge categories, the FR-029 closed keyword set, and the FR-028 clause languages
- The TypeSpec compiler (`@typespec/compiler`, ADR-0005)

## Outputs

- `packages/semantic-core/main.tsp` declaring the grammar, plus `package.json` (`@agent-ix/semantic-core`, `tspMain`, `publishConfig` for the internal registry) and `tspconfig.yaml`
- `packages/semantic-core/inventory.json`: the exact allowed declaration inventory below, including public `unions` and the internal adjacent-envelope `wireUnions`, used by the kernel scope test
- A compiled program with zero diagnostics under the pinned compiler

## Behavior

- The package SHALL declare exactly this inventory and nothing else: grammar models `Multiplicity`, `TypeRef`, `DecimalPolicy`, `DefaultDecl`, `FieldDecl`, the eleven per-keyword constraint models `MinConstraint`, `MaxConstraint`, `ExclusiveMinConstraint`, `ExclusiveMaxConstraint`, `PatternConstraint`, `MinLengthConstraint`, `MaxLengthConstraint`, `EnumValuesConstraint`, `NonEmptyConstraint`, `UniqueConstraint`, `FormatConstraint`, `RelationDecl`, `OperationDecl`, `ClauseRef`, `EnumValue`, `SourceLocus`; public union `ConstraintDecl`; internal adjacent-envelope helper unions `EnumValuesConstraintValues`, `ExclusiveMaxConstraintValue`, `ExclusiveMinConstraintValue`, `MaxConstraintValue`, `MinConstraintValue`, `TypeRefTarget`; enums `KernelScalar`, `EdgeCategory`, `ConstraintKeyword`, `DefaultKind`; scalars `Identifier`, `EnumValueName`, `SemanticId`, `UnitSymbol`, `ClauseLanguage`, `Rfc3339Instant`.
- `ConstraintDecl` SHALL be reported under `inventory.json`'s public `unions` bucket. The six real generated wire-format helpers SHALL be reported under its `wireUnions` bucket, and nowhere else: `TypeRefTarget` tags a `SemanticId` or `KernelScalar` payload for `TypeRef.target`; `MinConstraintValue`, `MaxConstraintValue`, `ExclusiveMinConstraintValue`, and `ExclusiveMaxConstraintValue` tag their numeric or string operand; `EnumValuesConstraintValues` tags each string, number, or boolean value. These helpers encode the adjacent `{kind, value}` wire form required by FR-054; they are not undeclared generator artifacts.
- `Multiplicity` SHALL be `{ lower: int32; upper?: int32; ordered?: boolean; unique?: boolean }` with `@minValue(0)` on both bounds; an absent `upper` means unbounded.
- `TypeRef` SHALL be `{ target: TypeRefTarget; multiplicity?: Multiplicity; unit?: UnitSymbol; decimal?: DecimalPolicy }` where `TypeRefTarget` is the adjacent helper union for `SemanticId` or `KernelScalar`, and `DecimalPolicy` is `{ precision: int32; scale: int32 }` with `@minValue(1)` and `@maxValue(38)` on `precision` and `@minValue(0)` on `scale`, the ranges [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md) gives the IR's decimal policy.
- `FieldDecl` SHALL be `{ name: Identifier; type: TypeRef; identity?: boolean; nullable?: boolean; default?: DefaultDecl; doc?: string; constraints?: ConstraintDecl[] }` where `DefaultDecl` is `{ kind: DefaultKind; value?: unknown }` and `DefaultKind` enumerates `semantic`, `representation`, `migration`.
- Each per-keyword constraint model SHALL carry `keyword: ConstraintKeyword.<member>` and exactly the FR-029 operands for that keyword, so the emitted schema closes both the keyword set and each operand shape.
- The active `0.4.4` `RelationDecl` SHALL be `{ verb: Identifier; category: EdgeCategory; composite?: boolean; target: SemanticId; multiplicity?: Multiplicity }`.
- `OperationDecl` SHALL be `{ name: Identifier; params: FieldDecl[]; returns?: TypeRef; pre?: ClauseRef[]; post?: ClauseRef[] }`.
- `ClauseRef` SHALL be `{ language: ClauseLanguage; clauseId: Identifier; sourceSpan?: SourceLocus }`.
- `EnumValue` SHALL be `{ value: EnumValueName; doc?: string }`. An enum member name SHALL start with a letter or underscore; it MAY contain letters, digits and underscores, with single hyphens between nonempty name segments.
- `SemanticId` SHALL carry the IR `semanticIdentity` pattern (`^ix://[a-z0-9][a-z0-9._-]*/[A-Za-z0-9][A-Za-z0-9._~:/-]*$`).
- When a `SemanticId` names an authored record, it SHALL be that record's address as Quire's record identity rule defines it ([quire-rs FR-100](https://github.com/agent-ix/quire-rs/blob/main/spec/functional/FR-100-record-identity.md)): `ix://<org>/<repo>/<id>`, where `<org>/<repo>` is the repository the record is loaded from and `<id>` is the record's own frontmatter `id`. A record's frontmatter `id` is a local id and is never itself a `SemanticId`, and a record's type is read from its `object` or `type`, never from a segment of the address. The `semanticIdentity` pattern stays wider than this, because it also names types, packages and other non-record identities (for example `ix://agent-ix/semantic-core/SemanticId`); this package does not define a second record identity encoding.
- `SourceLocus` SHALL have the IR `sourceLocus` shape (`sourceIdentity`, `path`, `startLine`, `startColumn`, `endLine?`, `endColumn?`).
- `Identifier` SHALL carry the pattern `^[A-Za-z_][A-Za-z0-9_]*$`.
- `EnumValueName` SHALL carry the pattern `^[A-Za-z_][A-Za-z0-9_]*(?:-[A-Za-z0-9_]+)*$`, so exact externally specified kebab-case enum values remain valid while leading, trailing and repeated hyphens are refused.
- `UnitSymbol` SHALL carry the UCUM case-sensitive symbol charset pattern `^[!-~]+$` (printable ASCII, no whitespace).
- `ClauseLanguage` SHALL carry the pattern `^(filament|ocl|sysml|fretish|[a-z0-9][a-z0-9.-]*:[A-Za-z0-9][A-Za-z0-9._-]*)$`.
- `Rfc3339Instant` SHALL carry the pattern `^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])T([01][0-9]|2[0-3]):[0-5][0-9]:([0-5][0-9]|60)([.][0-9]+)?(Z|[+-]([01][0-9]|2[0-3]):[0-5][0-9])$`, the RFC 3339 `date-time` form with an upper-case `T` and `Z` and a required offset. It is a pattern and not a `format`, because a consumer cannot rely on a `format` assertion being enforced. The pattern bounds each component on its own: it admits a day that its month does not have and a leap second in any minute, and a module that needs the calendar check SHALL add it where it uses the scalar.
- `Rfc3339Instant` SHALL be the string type a module gives an authored timestamp, so that modules share one spelling. It adds no time semantics to the grammar: a declaration that types a field as an instant still names `KernelScalar.Timestamp` (FR-032).
- `EdgeCategory`, `ConstraintKeyword`, and `ClauseLanguage` SHALL equal the IR schema's `relationship.category`, `constraint.keyword`, and clause-language sets respectively.
- The package SHALL carry its version in `package.json` as semver, where a grammar addition is a minor version and a removal a major version.
- The package SHALL be publishable to the internal registry (`publishConfig.registry`) and SHALL NOT be marked `private`, because the Quire object modules resolve `@agent-ix/semantic-core` as a versioned dependency rather than a repository path; FR-031-CON-1 governs where the grammar lives and who imports it, not whether it ships.
- The compiled package SHALL produce zero TypeSpec diagnostics under the pinned compiler.
- The package SHALL NOT declare a domain archetype (`Entity`, `Endpoint`, `Process`, `Requirement`, or any other module vocabulary) or an `Any`/`Unknown` scalar.

### Selectable relationship carrier

- The `0.5.0` relationship carrier SHALL be independently selectable from `packages/semantic-core/relation-carrier/` and the Rust schema crate. The required relationship members are a breaking pre-1.0 carrier change. The TypeSpec package, embedded default bundle, and generated kernel targets retain the published `0.4.4` shape until the producer adopts the new carrier.
- Its `RelationDecl` SHALL be `{ name: Identifier; verb: Identifier; category: EdgeCategory; composite?: boolean; target: SemanticId; sourceMultiplicity: Multiplicity; multiplicity: Multiplicity; sourceSpan: RelationSourceSpan }`.
- The `0.5.0` carrier SHALL reference the existing `0.4.4` definitions of `Identifier`, `EdgeCategory`, `SemanticId`, and `Multiplicity`.
- The `multiplicity` member carries the target bound. Both bounds are required in the carrier. When the authored source bound is absent, the row producer supplies lower zero with no upper bound and with both flags false. The authored target bound is required. The producer SHALL refuse an inverted bound at either end.
- `RelationSourceSpan` SHALL have the `SourceLocus` coordinates with both end coordinates required. For a Markdown relationship row, the producer SHALL carry its bundle-relative path and 1-based whole-row span ending one byte past the row.
- The `0.5.0` producer SHALL enforce uniqueness by exact `name` within the declaration set. Distinct names may share the same verb and target.

### Grammar rules the reader enforces

JSON Schema 2020-12 cannot express cross-property rules, so the semantic-core
reader (a test-scoped module beside the IR reader) SHALL enforce them and each
rule SHALL have a negative fixture:

- `Multiplicity.upper` SHALL be at least `lower`.
- `ordered`/`unique` SHALL appear only when `upper` is absent or greater than 1.
- A `TypeRef` whose `target` is `KernelScalar.Decimal` SHALL carry `decimal`.
- A `TypeRef` whose `target` is not `KernelScalar.Decimal` SHALL NOT carry `decimal`.
- A `DecimalPolicy.scale` SHALL be at most its `precision`.
- `TypeRef.unit` SHALL appear only when `target` is a `KernelScalar` other than `Boolean`, `Bytes`, `JsonObject`, `String`, `UUID`.
- `OperationDecl.returns` SHALL NOT carry `unit`.
- Within one declaration set, `FieldDecl` and `OperationDecl` SHALL be unique by `name`, `params` by `name`, the `0.4.4` `RelationDecl` by (`verb`, `target`), `EnumValue` by `value`, and `ClauseRef` by `clauseId`, where a `clauseId` shared between `pre` and `post` names one clause.
- `FieldDecl.identity: true` SHALL appear only on a field whose multiplicity is `1..1` and whose target is not `JsonObject`.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-031-CON-1 | The grammar SHALL live under `packages/semantic-core/` in this repository, compiled with the root-installed TypeSpec toolchain, separate from `spikes/`, which never imports it. | Integrity | Changed-path and import inspection |
| FR-031-CON-2 | Every model property SHALL bottom out in a kernel scalar, a declared model, or `SemanticId`, never in `unknown`, `Record<unknown>`, or an untyped `object`, with the single exception of `DefaultDecl.value`, whose shape the target scalar decides. | Integrity | Static scan of the compiled program |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-031-AC-1 | `pnpm exec tsp compile packages/semantic-core` under the pinned compiler exits 0 with zero diagnostics. | Test |
| FR-031-AC-2 | The compiled program's models, unions, enums and scalars equal the corresponding `inventory.json` sets exactly: `ConstraintDecl` is reported under `unions`, and each of the six named helpers is reported under `wireUnions` and nowhere under `unions`. The helpers have the purposes stated above; adding `Entity`, `Any`, or another helper to the source makes the scope test fail naming the undeclared declaration. | Test |
| FR-031-AC-3 | `ConstraintKeyword` and the eleven constraint models match the FR-029 keyword set and operand shapes, and the emitted schema rejects a twelfth keyword. | Test |
| FR-031-AC-4 | `EdgeCategory`, `ConstraintKeyword`, and `ClauseLanguage` equal the IR schema's enumerations in a contract test. | Test |
| FR-031-AC-5 | No property in the compiled program resolves to `unknown` or an untyped record except `DefaultDecl.value`. | Analysis |
| FR-031-AC-6 | Adding one independent model at a new minor version changes only that model's emitted schema and the bundle index; every previously emitted schema is byte-identical. A deliberate wire-form change to an existing model may change that model's schema and schemas for its newly referenced helper unions, while every unrelated prior schema remains byte-identical. | Test |
| FR-031-AC-7 | Each reader-enforced grammar rule has one negative fixture the reader rejects at the declaration's locus, and the FR-006 declaration set reads clean. | Test |
| FR-031-AC-8 | The emitted schema rejects a `DecimalPolicy` with `precision` 0 or 39 or a negative `scale`, and the semantic-core reader rejects `(2, 3)`; `(1, 0)` and `(38, 38)` are accepted. | Test |
| FR-031-AC-9 | The emitted `EnumValue` schema accepts an exact kebab-case name and refuses a leading digit, leading hyphen, trailing hyphen, or repeated hyphens. | Test |
| FR-031-AC-10 | The independently selectable `0.5.0` `RelationDecl` schema requires the authored name, both normalized bounds, and a source span with start and end coordinates. It refuses malformed bounds and incomplete spans. | Test (TC-1933) |
| FR-031-AC-11 | Quire's current default embedded bundle resolves existing semantic-core references and admits a legacy relation and aggregate member record. The independently selected `0.5.0` carrier refuses the legacy relation with missing required members. | Test (TC-1933) |
| FR-031-AC-12 | The producer of the `0.5.0` carrier refuses an inverted range at either end and duplicate exact names, and accepts distinct names with the same verb and target. | Quire extraction test |
| FR-031-AC-13 | A module that imports the package can type a property as `Rfc3339Instant` and its emitted schema references `Rfc3339Instant.json`. That schema accepts an instant with `Z` or a numeric offset, any number of fraction digits, and second 60. It refuses month 00 and 13, day 00 and 32, hour 24, minute 60, second 61, offset hour 24, offset minute 60, a missing offset, missing seconds, an empty fraction, a space separator, lower-case `t` or `z`, a bare date, surrounding text and a non-string. | Test (TC-2634) |

## Dependencies

- **Upstream**: [FR-019](./FR-019-select-v1-structural-source-and-ir.md), [FR-027](./FR-027-declare-field-multiplicity-and-units.md), [FR-028](./FR-028-represent-relationships-operations-and-clauses.md), [FR-029](./FR-029-close-the-constraint-keyword-vocabulary.md)
- **Downstream**: [FR-032](./FR-032-define-the-kernel-scalar-library.md), [FR-033](./FR-033-emit-semantic-core-json-schema.md), [FR-034](./FR-034-lower-semantic-core-declarations-to-ir.md), Quoin issue #293, module tickets
