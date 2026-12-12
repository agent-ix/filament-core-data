---
id: FR-034
title: "Lower semantic-core declarations to IR 2.0.0 nodes"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-007"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-031"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-032"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-027"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-028"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-029"
    type: "depends_on"
---
# [FR-034] Lower semantic-core declarations to IR 2.0.0 nodes

## Description

The semantic-core package SHALL define the lowering from one archetype
instance's declarations to IR `2.0.0` nodes as a table plus a test-scoped
reference lowerer, with zero declared loss, proven on the FR-006
`ConfigVersion` declarations.

## Rationale

The identity, alias, and `diagnosticCode` rules in Behavior are the origin of
the identity-minting rule; `docs/semantic-data-system/contracts-v1.md`
§Identity minting and FR-053 are its complete statement and supersede this
section's shorter form where they differ — the case-preserving `slug` applied
to every part, the `variant` slot, the package-identity root, and the slugged
and lower-cased code namespace (issue #87, CR-087-2). FR-053 and FR-095 are
the two implementations of that statement.

## Inputs

- One archetype instance: `{ name, kind: record | enum, fields: FieldDecl[], relations: RelationDecl[], operations: OperationDecl[], clauses: ClauseRef[], enumValues: EnumValue[] }` supplied by a module
- A lowering context: the package identity `<org>/<repo>`, a `SourceLocus` per declaration, and a clause-text map `clauseId → text` (supplied by the extraction frontend in issue #36, and by the fixture author for this ticket)
- The IR `2.0.0` schema and both IR readers (FR-027..030, issue #34)

## Outputs

- `packages/semantic-core/lowering.json`: one row per grammar-model property (model, property, IR node, IR property, `loss`)
- `test/semantic-core-lowerer.ts`: the reference lowerer used by the tests
- `fixtures/semantic-core/positive/config-version-lowered.json`: the `contractVersion: "2.0.0"` document the lowerer produces from the FR-006 declaration set

## Behavior

- FR-031 helper unions are source representation envelopes, not IR nodes. The lowerer SHALL select the union branch by `kind`, unwrap its `value`, and apply the owning model-property row; a helper envelope SHALL not mint a type, field, constraint, or extension of its own, and unwrapping SHALL record no loss.
- The spec-bundle reference lowerer SHALL mint type, field, operation, parameter, clause, relationship, constraint, and kernel scalar identities using the spec-bundle forms in [Identity minting](../../docs/semantic-data-system/contracts-v1.md#identity-minting-issue-87) and [FR-095](./FR-095-mint-package-identity-and-provenance.md).
- The lowerer SHALL emit one kernel scalar type definition per `KernelScalar` member the instance uses, package-local, carrying the extension `ix://agent-ix/semantic-core/ext/kernel-scalar` (version `1.0.0`, `required: false`, payload `{ name }`) so cross-package equivalence is by kernel name.
- The lowerer SHALL set every node's `origin` from the declaration's `SourceLocus`.
- `Multiplicity` SHALL lower property-for-property to `field.multiplicity`, `relationship.multiplicity`, and `returns.multiplicity`, where an absent `TypeRef.multiplicity` lowers to `1..1`, an absent `RelationDecl.multiplicity` to `0..1`, and an absent `composite` to `false`.
- `TypeRef.target` SHALL lower to `field.typeRef` after unwrapping `TypeRefTarget`: the `SemanticId` branch's `value` verbatim, or the `KernelScalar` branch's `value` to that package-local kernel definition's identity.
- `ConstraintDecl` SHALL select its constraint model from the adjacent `kind` tag and unwrap its `value`; `MinConstraintValue`, `MaxConstraintValue`, `ExclusiveMinConstraintValue`, and `ExclusiveMaxConstraintValue` SHALL unwrap their tagged numeric or string operand; `EnumValuesConstraintValues` SHALL unwrap its tagged string, number, or boolean member. The resulting constraint keyword and operands SHALL match the unwrapped declarations.
- `TypeRef.unit` SHALL lower to `field.unit` verbatim.
- `TypeRef.decimal` SHALL lower to the `decimal` member `{ precision, scale }` ([FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)) of the alias a constrained field mints, or of the field itself when it carries no constraint; the package-local `Decimal` kernel definition carries no policy, and no decimal extension is emitted.
- `FieldDecl.nullable` SHALL lower to `field.nullable` (default `false`).
- `FieldDecl.default` SHALL lower to `defaultKind`/`defaultValue` (absent → `none`).
- `FieldDecl.identity` SHALL lower to the extension `ix://agent-ix/semantic-core/ext/identity` (version `1.0.0`, `required: false`, payload `{ identity: true }`).
- `FieldDecl.doc` SHALL lower to `ix://agent-ix/semantic-core/ext/doc` (version `1.0.0`, `required: false`, payload `{ text }`) on the field.
- `EnumValue.doc` SHALL lower to the same `doc` extension on the enum type definition with payload `{ value, text }`, because an IR `variant` carries no extensions.
- A `FieldDecl` with `constraints` SHALL lower its field's `typeRef` to a minted `alias` type definition `ix://<org>/<repo>/<Name><Field>` targeting the declared type, and each constraint to a `constraint` on that alias with `appliesTo` set to the alias identity, `diagnosticCode` `agent-ix.<repo>.<NAME>_<FIELD>_<KEYWORD>`, and the same keyword and operands.
- `RelationDecl` SHALL lower to `relationships[]` with `verb`, `category`, `composite`, `target`, and `multiplicity` verbatim.
- `OperationDecl` SHALL lower to `operations[]` with params lowered as fields, `returns` lowered with `nullable: false`, and `pre[]`/`post[]` set to the referenced `clauseId` values.
- Nodes whose declaration carries no `SourceLocus` in the lowering context (operations, params, variants, kernel definitions, spanless clauses) SHALL carry a generated origin naming the lowerer.
- Every `ClauseRef` reachable from the instance SHALL lower to one `clauses[]` entry with `language`, `clauseId`, `sourceSpan` when declared, `text` from the clause-text map, and origin from the span or, absent a span, a generated origin naming the lowerer.
- `EnumValue` SHALL lower to `variant` on an `enum`-kind type definition.
- `KernelScalar.JsonObject` SHALL lower to an open record definition with `unknownPolicy: preserve`.
- If a lowering row would drop a declared property, then the table SHALL record it as `loss`.
- If any lowering row records `loss`, then the fixture gate SHALL fail.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-034-CON-1 | The lowering table SHALL cover every property of every grammar model in `inventory.json`; an uncovered property fails the completeness check. Each property typed by a `wireUnion` SHALL specify its branch selection and payload unwrapping in that row, and no helper union shall create an IR node. | Integrity | Table-vs-program comparison |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-034-AC-1 | `lowering.json` has one row per grammar-model property, including the `kind` branch and `value` unwrapping for properties typed by a `wireUnion`; every row's `loss` is `none`, no helper union creates an IR node, and a row recording `loss` fails the gate. | Test |
| FR-034-AC-2 | The lowered FR-006 document, produced from adjacent `{ kind, value }` source envelopes, validates against `semantic-ir.schema.json` as `2.0.0` and both IR readers return zero diagnostics. | Test |
| FR-034-AC-3 | After helper-union tags and envelopes are unwrapped, the lowered FR-006 document's fields (name, multiplicity, unit, nullable), relationships (verb, category, target, multiplicity), constraints (keyword, operands), and clauses (language, clauseId, text) equal those of `fixtures/semantic/v1/positive/config-version-v2.json` in a structural comparison that ignores minted identities and semantic-core extensions. | Test |
| FR-034-AC-4 | `UnitSymbol` rejects the empty string, `k g`, and `kg²` and accepts `kg`, `m/s`, `ms`, `10*3.m`; UCUM membership beyond the charset is a consumer concern and is not claimed. | Test |
| FR-034-AC-5 | An unconstrained `Decimal` field lowers with a `decimal` member carrying `precision` and `scale` on the field, a constrained one with that member on its minted alias and none on the field, no node carries an `ext/decimal` extension, the lowered document raises no `DECIMAL_POLICY_MISSING` or `DECIMAL_POLICY_CONFLICT`, and the lowering table records no loss for `TypeRef.decimal`. | Test |

## Dependencies

- **Upstream**: [FR-031](./FR-031-define-the-semantic-core-declaration-grammar.md), [FR-032](./FR-032-define-the-kernel-scalar-library.md), [FR-027](./FR-027-declare-field-multiplicity-and-units.md), [FR-028](./FR-028-represent-relationships-operations-and-clauses.md), [FR-029](./FR-029-close-the-constraint-keyword-vocabulary.md)
- **Downstream**: [FR-053](./FR-053-declare-the-typespec-semantic-vocabulary.md), [FR-095](./FR-095-mint-package-identity-and-provenance.md) (extraction frontend, issue #36), `agent-ix/filament-contract-ir#53`
