---
id: FR-051
title: "Diff two semantic contracts into a compatibility report"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-010"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-025"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-026"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-050"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-019"
    type: "constrained_by"
---
# [FR-051] Diff two semantic contracts into a compatibility report

## Description

The compiler SHALL classify the difference between two semantic contracts into a
compatibility report, so that a revision's disposition is computed from the
artefacts rather than asserted in a pull-request description.

## Inputs

- Two semantic IR documents, old and new
- Optionally the old and new selected profile documents and their mapping documents, each valid against its published schema
- Optionally the identities each mapping is observed to drop, which no mapping document carries and which therefore arrives as its own input
- Optionally the old and new Protobuf field-number reservation registries
- Optionally consumer policy documents valid against `schema/semantic/v1/consumer-policy.schema.json`, and a `consumerEvidenceStatus` of `current`, `stale`, or `unknown`
- Optionally per-target dispositions supplied by a qualified backend
- Optionally the retained legacy bridges the new contract declares (FR-026)

## Outputs

- `crates/semantic-compiler/src/compatibility.rs`: `diff` returning a document valid against `schema/semantic/v1/compatibility-report.schema.json`
- `crates/semantic-compiler/data/compatibility-family-map.json`: the observed-change family to report family map, as data
- `test/fixtures/compiler/compatibility/cases/**`: one constructed input pair per case of `fixtures/semantic/v1/compatibility/cases.json`, which remains the read-only case index

## Behavior

### Classification

- The diff SHALL emit one change entry per differing identity, carrying `identity`, `family`, `surface`, `disposition`, `rationale`, `affectedConsumers`, and `targetResults`.
- Where a change has no owning node identity — a contract-version change, a constraint-vocabulary change, a kernel-scalar change — the diff SHALL use the new document's `source.identity` as the change identity, because the report schema requires one.
- The diff SHALL rank dispositions `patch` < `additive` < `conditional` < `unknown` < `breaking` < `invalid`, matching the ranking the issue #9 contract tests already assert.
- The diff SHALL set `aggregateDisposition` to the most restrictive entry disposition. For an identity-scoped entry, the diff SHALL combine its semantic disposition, consumer evidence freshness and target results keyed by that exact identity.
- When the supplied target results use the wildcard key `*`, the diff SHALL report them on a separate `generated-api` entry identified by the new document's `source.identity`. The entry's disposition is the most restrictive result supplied for the artifact.
- When a field is added, the diff SHALL read its authored `presence` independently of `multiplicity` (FR-106).
- For FR-146 graph observations, the diff SHALL read only the document's top-level `dimensions`, `units` and `dimensionEquivalences` arrays. Each entry is identified by its FR-146 `identity`; array position and `origin` do not supply identity. A `dimensionEquivalences` entry carries the representation FR-146 defines, including its ordered dimension pair and `rootScale`.
- The graph-specific dimension, unit-definition and dimension-equivalence rows below take precedence over the generic stable-identity row. A rename is represented by the removed old graph identity and added new graph identity, each with its actual identity; it is not reported as a change in the `identity` family. A dimension or unit rename therefore yields old `type`/`semantic` `breaking` and new `type`/`semantic` `additive` entries, with aggregate `breaking`. A changed dimension-equivalence pair is represented the same way because FR-146 mints its identity from the pair.
- The diff SHALL compare the `positions` of a tuple type (FR-147) by index and classify a changed count, identity or resolved type as `breaking` in the `tuple` observed family, which `family-map.json` maps to `type`/`semantic`.
- The diff SHALL take a position's resolved type to be the type its `typeRef` reaches through alias definitions alone. If an unchanged `typeRef` reaches a different type because an alias was retargeted, then the diff SHALL classify the position as `breaking`. If it reaches the same type, then the diff SHALL leave a changed constraint, decimal policy or unit on the way to the entry of the type that declares it.
- The diff SHALL classify by this closed table, whose observed-change families include those of `fixtures/semantic/v1/compatibility/cases.json` and the FR-146 dimension and unit graph observations, and whose report families are those of `compatibility-report.schema.json`:

| Observed change | Report `family` | `surface` | Disposition |
|---|---|---|---|
| Documentation or rationale only, no semantic value changed | `documentation` | `semantic` | `patch` |
| Optional field added, consumer evidence current or stale, no more restrictive target result | `field` | `semantic` | `conditional` |
| Optional field added, consumer evidence unknown, no more restrictive target result | `field` | `semantic` | `unknown` |
| Optional field added, a field-scoped target result reports rejection | `field` | `semantic` | `breaking` |
| Required field added or any field removed | `field` | `semantic` | `breaking` |
| A field became required; became optional | `field` | `semantic` | `breaking`; `additive` |
| A field's `nullable` changed, in either direction, because each direction breaks one side of the contract ([FR-069](./FR-069-canonicalize-and-classify-the-ir-surface.md)) | `field` | `semantic` | `breaking` |
| A field's `defaultKind` or `defaultValue` changed | `field` | `semantic` | `conditional` |
| Type added; removed; its structural `kind` changed | `type` | `semantic` | `additive`; `breaking`; `breaking` |
| Stable identity changed outside the FR-146 dimension, unit-definition and dimension-equivalence graph observations | `identity` | `semantic` | `breaking` |
| Scalar domain widened | `type` | `semantic` | `conditional` |
| A subject's numeric scalar changed ([FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)): `float32` to `float64`; any other change among `integer`, `decimal`, `float32`, `float64` | `type` | `semantic` | `conditional`; `breaking` |
| A decimal policy changed: neither `precision - scale` nor `scale` decreased; either decreased | `type` | `semantic` | `conditional`; `breaking` |
| An `integer` subject moved between safe and wide ([FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)), in either direction and by any change (a widened or added bound can only move it safe to wide, a tightened or removed bound only wide to safe), which changes its instance wire form and generated types; this row takes precedence over "Scalar domain widened" | `type` | `semantic` | `breaking` |
| Union variant removed | `union` | `semantic` | `breaking` |
| Enum member removed | `enum` | `semantic` | `breaking` |
| Constraint operand corrected with no semantic value change | `constraint` | `semantic` | `patch` |
| Enum member or union variant added, no consumer policy supplied, evidence current | `enum` | `semantic` | `breaking` |
| Enum member or union variant added, a supplied policy's `unknownExtensions` `reject` | `enum` | `semantic` | `breaking` |
| Enum member or union variant added, every supplied policy's `unknownExtensions` `surface` or `preserve`, evidence current | `enum` | `semantic` | `additive` |
| Enum member or union variant added, evidence stale and no supplied policy's `unknownExtensions` rejects | `enum` | `semantic` | `conditional` |
| `unknownPolicy` changed to `reject`; changed in any other direction | `unknown-policy` | `semantic` | `breaking`; `conditional` |
| Multiplicity widened; narrowed; `ordered` or `unique` flipped | `field` | `semantic` | `additive`; `breaking`; `breaking` |
| `unit` changed | `field` | `semantic` | `breaking` |
| Dimension added; removed; or, under an unchanged identity, `name`, `base` or `terms` changed | `type` | `semantic` | `additive`; `breaking`; `breaking` |
| Unit definition added; removed; or, under an unchanged identity, `name`, `dimension`, `target`, `scale` or `offset` changed | `type` | `semantic` | `additive`; `breaking`; `breaking` |
| Dimension equivalence added; removed; or, under an unchanged identity, `dimensions` or `rootScale` changed | `type` | `semantic` | `additive`; `breaking`; `breaking` |
| Relationship added; removed; retargeted; `composite`, `category`, `direction` or an end changed | `type` | `semantic` | `conditional`; `breaking`; `breaking`; `breaking` |
| Operation added; removed; its `name`, `params`, `returns`, `fails`, `pre`, `post`, `frame` or `redefines` changed | `type` | `semantic` | `additive`; `breaking`; `breaking` |
| Clause added; removed; `language` or `clauseId` changed | `type` | `semantic` | `additive`; `breaking`; `breaking` |
| Clause `text` changed with identity and `language` unchanged | `type` | `semantic` | `unknown` |
| A `reference` or alias `target`, a sequence's `items` or a map's `values` changed, outside the numeric alias rows above | `type` | `semantic` | `breaking` |
| A document's `package.identity` changed | `type` | `semantic` | `breaking` |
| A document extension added with `required` true; removed; made required | `type` | `semantic` | `breaking` |
| A document extension added with `required` false | `type` | `semantic` | `additive` |
| A field, element, tuple position or payload type reference moved to a type that resolves through alias definitions alone to the same terminal type with equal constraints, decimal policy and unit | `type` | `semantic` | `patch` |
| A field, element, tuple position or payload type reference moved to an alias of the same terminal type whose accumulated constraints differ | `type` | `semantic` | `breaking` if the move refuses a formerly admitted value; `additive` if the move widens the supported domain or only drops constraints; `conditional` if it adds or replaces predicates with no proven domain change |
| A change to supported integer, fixed-policy decimal or string length bounds under the same constraint keyword | `constraint` | `semantic` | `breaking` if a previously admitted value is refused; `patch` if the effective domain is unchanged; a widened integer or decimal domain is `conditional`; a widened string length is `conditional` if an operand changed and `additive` if a bound was only removed |
| A constraint whose effect cannot be established from supported bounds added; its operands changed; removed | `constraint` | `semantic` | `conditional`; `conditional`; `additive` |
| A constraint's `keyword` changed | `constraint` | `semantic` | `breaking` |
| A package's `version`, `mappingVersions` or `profileVersions`; a document's `source`, `canonicalization` or `occurrences`; a constraint's `diagnosticCode`; `origin`, `sourceSpan` or a documentation extension at any depth; a type's, field's or population's `displayName` | `documentation` | `semantic` | `patch` |
| A member that no row above reads and that is not named by the positions and release metadata row | `type` | `semantic` | `unknown` |
| Constraint keyword added to the vocabulary; removed; operands retyped | `constraint` | `semantic` | `additive`; `breaking`; `breaking` |
| Kernel scalar member added; removed; re-represented | `type` | `semantic` | `additive`; `breaking`; `breaking` |
| A type's `supertypes` changed | `type` | `semantic` | `breaking` |
| A type's `stateField` added, removed, or retargeted at the same type identity | `type` | `semantic` | `breaking` |
| A type's `abstract` flag set; cleared | `type` | `semantic` | `breaking`; `additive` |
| A field's `subsets` changed | `field` | `semantic` | `breaking` |
| A field's `redefines` target changed | `field` | `semantic` | `breaking` |
| An operation's `frame` changed | `type` | `semantic` | `breaking` (classified with the owning operation; FR-013/FR-051 leave the frame's own body encoding and grant-range semantics to FSpec #101/#106) |
| A population added; removed; its `kind`, `members`, `extent` or `symmetric` changed | `type` | `semantic` | `additive`; `breaking`; `breaking` |
| A construct table entry added; removed; its `identity`, `shape`, `members`, `rules`, `references`, `immutable` or `meaning` changed | `type` | `semantic` | `additive`; `breaking`; `breaking` |
| Generated name changed with no semantic identity change | `generated-api` | `target` | `patch` |
| Profile `allowedOmissions` gained an identity | `profile` | `profile` | `breaking` |
| Profile `authority` changed with an unchanged structural shape | `authority` | `profile` | `breaking` |
| Mapping `editDirection` changed | `mapping` | `mapping` | `conditional` |
| An observed dropped identity absent from that mapping's `omittedIdentities` | `loss` | `representation` | `breaking` |
| A reserved Protobuf field name or number reused | `protobuf-reservation` | `target` | `invalid` |
| Any change whose consumer evidence is `unknown` | the observed family | its surface | `unknown` |

- `src/compiler/compat/family-map.json` SHALL carry that observed-family to report-family map as data, and the implementation SHALL read it rather than restating it.
- The map SHALL live under `src/compiler/`, which `package.json` `files` ships, rather than under a fixture tree it does not, so an installed package can open it.
- If an input the table needs is absent — no profile documents, no mapping documents, no reservation registry, no per-target dispositions — then the diff SHALL omit the families that need it rather than classifying them, and SHALL name each omitted family in `requiredGates`.
- The diff SHALL compare the normalized bytes of `before` and `after` from FR-050 and set `retainedBridges` from the bridges the caller declares the new contract still carries; it SHALL NOT emit old/new fingerprint fields.
- If the two documents have equal normalized bytes, then the diff SHALL emit exactly one `documentation` change of disposition `patch`, identified by the new document's `source.identity`, because the report schema requires a non-empty `changes` array.
- A difference confined to the members the positions and release metadata row names SHALL classify `patch`; a consumer's `unknownModules` SHALL NOT decide a member addition.
- A `reference`-kind definition in a type reference position is never alias-equivalent: only alias definitions are walked when two type references are compared.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-051-CON-1 | The diff SHALL NOT classify a family from an input it was not given; an absent input is a named gap, never a `patch`. | Honesty | Test |
| FR-051-CON-2 | The disposition rank SHALL be exactly `patch < additive < conditional < unknown < breaking < invalid`, matching the ranking already asserted by the issue #9 contract tests. | Consistency | Test |
| FR-051-CON-4 | The diff SHALL NOT import a target backend; per-target dispositions are an input. | Portability | Static analysis |
| FR-051-CON-5 | `fixtures/semantic/v1/compatibility/cases.json` SHALL change only by a recorded contract ruling (the `relationship-added` row, moved to `conditional`); it is the read-only case index, and the constructed pairs live under `test/fixtures/compiler/compatibility/cases/**`. | Non-disruption | Branch diff |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-051-AC-1 | Every case in `fixtures/semantic/v1/compatibility/cases.json` is reproduced by a constructed input pair whose diff yields the case's `expected` disposition. | Test |
| FR-051-AC-2 | Every family the report schema declares is produced by at least one such case, every observed family in the case index maps to a declared report family through `family-map.json`, and constructed FR-146 dimension, unit-definition and dimension-equivalence graph pairs exercise the three map entries to `type`/`semantic`; the distinct FR-027 field observation `unit` maps to `field`/`semantic`. Additions, removals, graph-specific identity changes and unchanged-identity member changes yield the entries and dispositions the classification rules specify. | Test |
| FR-051-AC-3 | The `target-disagreement` case yields the most restrictive of its `targetResults` in an artifact-level `generated-api` entry. Its field entry keeps the semantic disposition and carries an empty target-results list. | Test |
| FR-051-AC-4 | A diff run with no profile, mapping, reservation, or target-result inputs omits the `profile`, `authority`, `mapping`, `protobuf-reservation`, and `generated-api` families and names them in `requiredGates`. | Test |
| FR-051-AC-5 | Every produced report validates against `compatibility-report.schema.json`, whose required and property sets omit `oldFingerprint` and `newFingerprint`; reports carrying either member are refused. | Test |
| FR-051-AC-6 | Diffing a document against itself yields one `patch` change identified by `source.identity` and an aggregate of `patch`. | Test |
| FR-051-AC-11 | Two runs of the diff over the same inputs produce byte-identical reports. | Snapshot |
| FR-051-AC-15 | A revision that removes a member, retypes a member, or narrows a closed vocabulary is classified `breaking`. Widening a vocabulary alone does not classify as `breaking`. An optional field addition follows FR-051-AC-42. | Test |
| FR-051-AC-16 | A revision changing a type's `supertypes` (added or removed), a field's `subsets`, or a field's `redefines` target is classified `breaking`; one setting `abstract` is `breaking` and one clearing it is `additive`; a population or construct table entry added is `additive`, and one removed or changed is `breaking`; an operation's `frame` changed is classified `breaking`, with the owning operation (`type`), not as a family of its own. | Test (TC-1804) |
| FR-051-AC-17 | A construct table entry whose `identity`, `shape`, `members`, `rules`, `references`, or `immutable` changed, with `meaning` unchanged, is classified `breaking`; it is never absorbed into the document's own "equal normalized bytes" `patch`. | Test (TC-1804) |
| FR-051-AC-18 | A revision changing a subject from `float32` to `float64` is `conditional`, from `integer` to `decimal` or `float64` to `float32` is `breaking`, a decimal policy `(5, 2)` to `(7, 3)` is `conditional` and `(5, 2)` to `(5, 3)` is `breaking`, and integer and decimal bounds are compared by exact value, so `"18446744073709551615"` to `"18446744073709551614"` is a tightening. | Test |
| FR-051-AC-19 | A revision widening an `integer` subject's `max` from `"100"` to `"18446744073709551615"`, one removing the `max` `"18446744073709551615"` of a subject whose `min` is `"0"` (wide to safe), and one tightening a `max` from `"18446744073709551615"` to `"100"` on a subject with `min` `"0"` are each classified `breaking`; widening `max` from `"100"` to `"200"` is classified by the "Scalar domain widened" row. | Test |
| FR-051-AC-20 | Where no consumer policy is supplied and evidence is current, an added optional field is classified `conditional` and an added enum member or union variant is classified `breaking`. | Test |
| FR-051-AC-21 | Where every supplied policy's `unknownExtensions` is `preserve` or `surface` and evidence is current, an added enum member or union variant is classified `additive`. | Test |
| FR-051-AC-22 | Where a supplied policy's `unknownExtensions` is `reject`, an added enum member or union variant is classified `breaking`. | Test |
| FR-051-AC-23 | A policy whose `unknownModules` is `reject` and whose `unknownExtensions` is `surface` does not make an added enum member or union variant `breaking`. | Test |
| FR-051-AC-24 | If two documents' normalized bytes differ in a member of a population, dimension, unit, dimension equivalence, type, field, construct table entry or any other node that no classification row reads and that is not in the declared non-semantic set, then the diff records a change of disposition `unknown` and does not report `patch`. | Test |
| FR-051-AC-25 | A change to a `reference` or alias `target`, a sequence's `items` or a map's `values` is classified `breaking`, except where a numeric alias row applies, the move is alias-equivalent, or it is a move to a constrained alias of the same type that FR-051-AC-40 classifies. | Test |
| FR-051-AC-26 | A document extension added with `required` true, removed, or made required is classified `breaking`; one added with `required` false is classified `additive`. | Test |
| FR-051-AC-27 | A field, element, tuple-position or payload type reference moved to a type that resolves through alias definitions alone to the same terminal type with equal constraints, decimal policy and unit is classified `patch`. | Test |
| FR-051-AC-28 | A type reference moved through a `reference`-kind definition is not classified `patch`. | Test |
| FR-051-AC-29 | A clause whose `text` changed with its identity and `language` unchanged is classified `unknown`. | Test |
| FR-051-AC-30 | Adding or editing an opaque constraint is `conditional` when the report cannot establish loss of a formerly accepted value. | Test |
| FR-051-AC-31 | A constraint whose acceptance effect is opaque and was only removed is classified `additive`. | Test |
| FR-051-AC-32 | A constraint whose `keyword` changed is classified `breaking`. | Test |
| FR-051-AC-33 | An added relationship is classified `conditional`. | Test |
| FR-051-AC-34 | A difference confined to `origin`, `sourceSpan` or a documentation extension, at any depth of a member, is classified `patch`. | Test |
| FR-051-AC-35 | A difference confined to a package's `version`, `mappingVersions` or `profileVersions`, or to a document's `occurrences`, is classified `patch`. | Test |
| FR-051-AC-36 | A change to a document's `package.identity` is classified `breaking`. | Test |
| FR-051-AC-37 | A change to an operation's `name`, `params`, `returns`, `fails`, `pre`, `post`, `frame` or `redefines` is classified `breaking`, as one change of the operation. | Test |
| FR-051-AC-38 | A change to a relationship's `category`, `composite`, `direction`, `sourceEnd` or `targetEnd` is classified `breaking`. | Test |
| FR-051-AC-39 | A change to a clause's `language` or `clauseId` is classified `breaking`. | Test |
| FR-051-AC-40 | A field, element, tuple-position or payload reference move to an alias of the same terminal type classifies `breaking` when accumulated bounds prove a loss and `additive` when constraints only drop or the supported domain widens. Adding or replacing predicates with an equal supported interval or an unproven effect classifies `conditional`. | Test |
| FR-051-AC-41 | An unknown-member policy change to `reject` is `breaking` from either admitting policy. Other policy changes are `conditional`. | Test |
| FR-051-AC-42 | For the same optional field addition, any extension-only policy leaves a `conditional` result when consumer evidence is current or stale. Unknown evidence yields `unknown`. A `breaking` target result for that field makes the result `breaking`. An `additive` target result alone does not establish complete payload acceptance. | Test |
| FR-051-AC-43 | Adding, removing or retargeting `stateField` on the same type yields one breaking semantic type change. Adding a new state-machine type with a binding follows the type-addition rule. An unchanged binding contributes no change. | Test (TC-2391) |
| FR-051-AC-44 | Tightening integer, fixed-policy decimal, or string length bounds classifies `breaking` when the old domain contains a value the new one refuses. An edit to a redundant supported bound that leaves the domain unchanged classifies `patch`. An opaque predicate that prevents the comparison leaves the assessment `conditional`. | Test |
| FR-051-AC-45 | A field whose `nullable` changed in either direction, or that became required, is classified `breaking`. One that became optional is classified `additive`, and one whose `defaultKind` or `defaultValue` changed is classified `conditional`. | Test (TC-2630) |
| FR-051-AC-46 | A tuple position whose unchanged `typeRef` reaches a different type after an alias is retargeted is classified `breaking` under the position's identity, also where the alias's own entry is `conditional`. A position whose `typeRef` still reaches the same type has no entry of its own. | Test (TC-2631) |
| FR-051-AC-47 | Raising a string `maxLength` or lowering a `minLength` is classified `conditional`. Removing a string length bound is classified `additive`. | Test (TC-2633) |

## Dependencies

- **Upstream**: [FR-025](./FR-025-classify-semantic-and-target-compatibility.md), [FR-026](./FR-026-preserve-dynamic-and-legacy-boundaries.md), [FR-050](./FR-050-validate-and-normalize-the-emitted-ir.md)
- **Downstream**: [FR-052](./FR-052-provide-the-compiler-command-line.md), issue #11 publication
- **Constrained by**: [NFR-019](../non-functional/NFR-019-deterministic-contract-compilation.md)
