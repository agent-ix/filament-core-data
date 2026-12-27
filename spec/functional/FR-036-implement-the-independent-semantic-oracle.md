---
id: FR-036
title: "Implement the independent JSON-level semantic oracle"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-008"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-035"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-029"
    type: "depends_on"
---
# [FR-036] Implement the independent JSON-level semantic oracle

## Description

The repository SHALL ship one JSON-level semantic oracle that decides, for any
conformance input bundle, the result state and the ordered diagnostic list the
published contract requires, implemented from the contract text and schemas and
from no implementation under test.

## Inputs

- A conformance input bundle (FR-035): `ir`, and optionally `manifest`, `packageGraph`, `profile`, `mappings`, and `consumerPolicy`
- The published schemas under `schema/semantic/v1/`
- `conformance/diagnostic-codes.json`: the corpus diagnostic-code register

## Outputs

- `conformance/oracle/oracle.mjs`: the verdict engine
- `conformance/oracle/schema-layer.mjs`: the pinned JSON Schema 2020-12 layer
- `conformance/oracle/index.mjs`: the stable import surface (FR-039)
- `conformance/diagnostic-codes.json`: one row per diagnostic code with its severity, rule, deciding layer, and the contract clause that obliges it
- A verdict object `{ contractVersion, resultState, diagnostics[], normalized }`
- A test-only Rust reference for state-field, state, transition, guard, and subset cross-field rules, driven by `conformance/oracle/rust-state-subset/index.json`; this supplement has no production API and does not change the canonical JavaScript oracle

## Behavior

- The oracle SHALL validate each present bundle member against its published schema with a JSON Schema 2020-12 implementation pinned in `devDependencies`.
- The oracle SHALL report a schema violation as one `SCHEMA_VIOLATION` per site of the [schema-violation site rule](../../docs/semantic-data-system/contracts-v1.md#schema-violation-sites), computed by its own walk of the published schemas and not from the validator's error list. The validator decides only whether the bundle is valid.
- The oracle SHALL return only the schema layer's diagnostics when that layer produced any, so that a schema-decided case is decided once.
- The oracle SHALL decide the cross-field rules the schema cannot express: presence derived from multiplicity; `ordered` and `unique` only on a collection; `unit` only where `typeRef` resolves through aliases to a scalar; the closed constraint keyword vocabulary with its per-keyword operand types and applicability table; a `pattern` operand that compiles under ECMA-262; clause id uniqueness per type; a `sourceSpan` on a source-originated clause; `pre` and `post` binding to a declared `clauseId`; relationship target resolution to a document type or a manifest export; the declared edge-category set; acyclic composite relationship graphs; and duplicate field and parameter names.
- The oracle SHALL decide the rules that no reader in this repository decides at the merge base of this branch: document-wide identity uniqueness across types, fields, variants, constraints, relationships, operations, clauses, and occurrences; alias cycles; `occurrences[].definition` resolution; `union` variant `payloadType` resolution; and `sequence.items` and `map.values` resolution.
- The oracle SHALL decide the package-context rules when the bundle supplies the member each needs: an import the package graph does not resolve; a cycle in the package graph; a mapping naming an identity no declaration owns; an entity-role type that the manifest neither exports nor the profile declares an allowed omission; and a `required: true` extension whose identity the consumer policy does not list while that policy rejects unknown extensions.
- The oracle does not model a type of a construct of the alias shape (it reads such a kind as no alias) and does not judge the member shape of a unit-typed member (`INVALID_QUANTITY_MEMBER`); only the Rust IR reader decides those, and no corpus case depends on either.
- The oracle SHALL emit no diagnostic for a package-context rule whose bundle member is absent, so that a document-only case is decided by the document rules alone.
- The oracle SHALL reuse verbatim every diagnostic code that `fixtures/semantic/v1/negative/reader-cases.json` already froze.
- The oracle SHALL mint a new diagnostic code only with a `conformance/diagnostic-codes.json` row naming the contract clause that obliges the rule.
- The oracle SHALL emit every diagnostic as a `common.schema.json#/$defs/diagnostic` document, with `owner` set to the identity of the nearest owning declaration. It SHALL use the registered severity and the published locus and blocking rules in [Semantic IR diagnostic severity and locus](../../docs/semantic-data-system/contracts-v1.md#semantic-ir-diagnostic-severity-and-locus).
- The oracle SHALL return `resultState` `success` when it emits no diagnostic, `invalid` when it emits at least one diagnostic of severity `error`, and `lossy` when it emits at least one diagnostic and none of severity `error`, so that the three states are exhaustive and disjoint.
- The oracle SHALL never return `unsupported`, `unavailable`, or `partial`, which are adapter states and not verdicts.
- The oracle SHALL order diagnostics by `pointer` under a code-point comparison, then by `code`, then by `message`, then by the canonical form of the diagnostic, so that no two diagnostics tie.
- The oracle SHALL apply no locale-sensitive comparison when it orders diagnostics or sorts object keys.
- The oracle SHALL compute `normalized` as the FR-027 normalized serialization in the `rfc8785-v1` corpus form, materializing `nullable` as a literal boolean on every field and operation parameter and the `canonicalization` descriptor `{ "algorithm": "rfc8785-v1" }`. `nullable` materializes `true` only where the authored member is the JSON literal `true`; every other value or its absence — `null`, `false`, a number, a string, an array, or an object, or no member at all — materializes `false` (fcd#187), matching the rule FR-050, FR-059, FR-069 and FR-145 state for the three adapters, so a schema-invalid document's `normalized` stays comparable across the oracle and every adapter. `multiplicity` and `presence` are schema-required and independently authored (FR-027, FR-106); the oracle never materializes either.
- The oracle SHALL detect a cycle in an alias chain, a composite relationship graph, and a selected package graph before any depth bound applies.
- The oracle SHALL report each detected cycle under that cycle's own diagnostic code.
- The oracle SHALL bound acyclic reference expansion, composite-relationship expansion, and package-graph expansion at the finite depth the corpus manifest declares as `depthLimit` (256), a configuration the corpus is authored under and not a limit of the contract, and emit `agent-ix.semantic-ir.DEPTH_LIMIT_EXCEEDED` at the node that exceeds it. The oracle keeps that bound for a composite or package ring too: a ring longer than 256 types reports `DEPTH_LIMIT_EXCEEDED` at the node that reaches depth 257, where the Rust reader (FR-059) reports the cycle whatever its length (`contracts-v1.md`, "Safety and reproducibility").
- The oracle SHALL classify a pair of bundles for a `compatibility` case over the IR surface only, as `patch`, `additive`, `conditional`, `breaking`, `unknown`, or `invalid`, taking a required field addition, any removal, a resolved-type change, a nullability change, a structural-kind change, a stable identity change, and an unknown-policy tightening as `breaking`; a removed constraint as `additive`, an added or changed constraint as `conditional`, and a widened integer, decimal or string length domain as `conditional` except where a string length bound was only removed, which is `additive`; a display-name or documentation-only change as `patch`; and an unclassifiable change as `unknown`.
- The oracle SHALL assess changes to integer, fixed-policy decimal, and string length bounds by comparing the greatest lower and least upper bounds on each side. A loss of an admitted value is `breaking`; an unchanged interval is `patch` for the same constraint keywords. If a constraint keeps its identity and changes its keyword, then the oracle SHALL classify it as `breaking` under [FR-051](./FR-051-diff-and-evolve-the-semantic-ir.md). An opaque predicate that prevents the comparison leaves tightening `conditional`.
- When a field's type reference moves through aliases to the same terminal type, the oracle SHALL include the accumulated constraints in the comparison. Alias equivalence requires equal constraints, decimal policy, and unit.
- When an enum or union gains a variant, the oracle SHALL classify the addition as `additive` if the after bundle's consumer policy sets `unknownExtensions` to `preserve` or `surface`, and as `breaking` if the policy is absent or sets `unknownExtensions` to `reject`, following [ARCH-008](../../docs/semantic-data-system/compatibility.md#required-evolution-rules).
- When a field is added, the oracle SHALL use its authored `presence` independently of `multiplicity` (FR-106). The oracle SHALL classify an optional field addition as `conditional` on the IR surface. The bundle's extension policy carries no payload-field acceptance evidence.
- The oracle SHALL rank classifications, most restrictive first, as `invalid`, `breaking`, `unknown`, `conditional`, `additive`, `patch`, and report the most restrictive classification any change produced.
- The oracle SHALL name every change that contributed to a reported classification, with its pointer.
- The oracle SHALL record in `conformance/README.md` that its classification covers the IR surface only, and that `compatibility-report.schema.json` and FR-025 remain the authority for the profile, mapping, representation, generated-target, and consumer-evidence surfaces.
- The oracle SHALL execute no code from the bundle, open no network connection, read no clock, read no environment variable, read no path outside `conformance/` and `schema/`, and write no file.
- If the oracle is asked for a verdict on a value that is not an input bundle, then it SHALL return `invalid` with exactly one `agent-ix.semantic-ir.INVALID_DOCUMENT` diagnostic at pointer `""`.
- If a `negative` case yields other than exactly one oracle diagnostic, then the corpus gate SHALL fail and name that case.
- If an expected diagnostic addresses a node under an `origin.source` and its `locus` differs from the locus the oracle emits, then the corpus gate SHALL fail and name that diagnostic.
- The oracle SHALL NOT import, execute, or read the output of `spikes/typespec-feasibility/`, `src/`, or any adapter under `conformance/adapters/`.
- The supplemental Rust reference SHALL decide only the indexed state/subset rules from raw JSON using the published contract and schema. It SHALL share no code with a generator or producer, and its indexed cases SHALL be compared separately with the Rust semantic IR reader as the system under test. It SHALL NOT be represented as a verdict of the canonical JavaScript oracle or of the differential harness.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-036-CON-1 | The oracle SHALL depend on no package outside the JSON Schema validator and format package already pinned in `devDependencies`. | Portability | Analysis |
| FR-036-CON-2 | The oracle SHALL be pure with respect to a bundle, so that two verdicts for one input are byte-identical including diagnostic order. | Determinism | Test |
| FR-036-CON-3 | The oracle SHALL emit only codes that `conformance/diagnostic-codes.json` declares, with every declared row exercised by at least one case. | Traceability | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-036-AC-1 | For every corpus case, the oracle's verdict equals the case's authored `expected` block, including diagnostic codes, order, pointers, severities, and loci. | Test |
| FR-036-AC-2 | Two oracle runs over the corpus produce byte-identical output, and the diagnostic order is unchanged under `LC_ALL=tr_TR.UTF-8`. | Test |
| FR-036-AC-3 | A self-referential alias yields exactly one `ALIAS_CYCLE` diagnostic and a mutually recursive alias pair one at the `target` of each of its two aliases; an acyclic alias chain longer than 256 links yields `DEPTH_LIMIT_EXCEEDED` at the node that exceeds it. | Test |
| FR-036-AC-4 | Document-wide duplicate identity, alias cycle, unresolved occurrence definition, unresolved union payload, and unresolved sequence or map element are five distinct diagnostic codes. | Test |
| FR-036-AC-5 | A static check reports zero imports of a path under `spikes/`, `src/`, `test/`, `tests/`, or `conformance/adapters/` from `conformance/oracle/`, and zero clock, network, or environment reads. | Analysis |
| FR-036-AC-6 | For every `2.0.0` document in the corpus, `normalized` is byte-identical to the `rfc8785-v1` form of the input after materializing the `canonicalization` descriptor and `nullable`; the supplementary-plane vector at `test/fixtures/compiler/rfc8785/normalized-supplementary-plane.json` proves UTF-16 object-key ordering. | Test |
| FR-036-AC-7 | A pair carrying both an optional and a required addition classifies `breaking` and names both changes. The same optional addition alone classifies `conditional` with no policy or with a policy that surfaces or rejects unknown extensions. Authored `presence` determines the required and optional cases for either lower multiplicity. | Test |
| FR-036-AC-8 | Every diagnostic the oracle emits validates against `common.schema.json#/$defs/diagnostic` and carries the `owner`, `blocking`, `causes`, and `related` members that schema requires. | Test |
| FR-036-AC-9 | Each of the five package-context rules fires on a bundle that supplies the member it needs, and none fires on a bundle that omits it. | Test |
| FR-036-AC-10 | Every negative schema-decided corpus case yields one `SCHEMA_VIOLATION` per site the contracts-v1 schema-violation site rule defines, and no other diagnostic. | Test |
| FR-036-AC-11 | Every code the oracle emits has a `conformance/diagnostic-codes.json` row citing a contract clause, and the sixteen codes frozen in `reader-cases.json` are reused verbatim. | Test |
| FR-036-AC-12 | The oracle resolves a `reference`-kind definition's target to a document type or a selected package graph export, and accepts a target that only a package graph export provides ([ADR-0009](../../docs/semantic-data-system/adr/0009-reference-target-resolution.md)). | Test |
| FR-036-AC-13 | The oracle resolves a relationship target to a document type or a selected package graph export. | Test |
| FR-036-AC-14 | The oracle resolves an alias target against document types only, so an alias whose target only a package graph export provides is refused with `UNRESOLVED_TYPE_REF`. | Test |
| FR-036-AC-15 | The oracle refuses a `reference` target that no document type or package graph export provides with `UNRESOLVED_TYPE_REF` at the target pointer, including beside a declared manifest import that does not name it, and accepts one that an export of an imported package in the graph provides whether or not that import names it (REF-005); an export of the root package provides none, so a target equal to one that the document does not declare is refused (REF-012). | Test |
| FR-036-AC-16 | The oracle refuses a relationship target that no document type or package graph export provides with `UNRESOLVED_RELATIONSHIP_TARGET` at the target type pointer, including beside a declared manifest import that does not name it, and accepts one that import names and its package exports (REL-011); an export of the root package provides none, so a target equal to one that the document does not declare is refused (REL-012). | Test |
| FR-036-AC-17 | A schema-decided case with violations in two separate `origin.source` members at different depths, neither location a strict prefix of the other, yields one diagnostic at each location. | Test |
| FR-036-AC-18 | For every row of `fixtures/semantic/v1/reader-contract/schema-sites.json`, the oracle's `SCHEMA_VIOLATION` pointers equal the row's `sites`. | Test |
| FR-036-AC-19 | For every corpus case, table row and generated bundle, the oracle's site walk yields at least one site exactly when the pinned validator refuses the bundle. | Test |
| FR-036-AC-20 | A bundle that differs from a valid base only by a `pure` transformation with non-empty `externalReads` and `externalWrites` yields exactly two `SCHEMA_VIOLATION`, at those two members, and none at the transformation. | Test |
| FR-036-AC-21 | A bundle that differs from a valid base only by a constraint whose `origin.source.startLine` is 0, including a rational bound, yields one `SCHEMA_VIOLATION`, at that `startLine`. | Test |
| FR-036-AC-22 | A bundle that differs from a valid base only by a constraint with no `operands` member yields one `SCHEMA_VIOLATION`, at the constraint. | Test |
| FR-036-AC-23 | A bundle that differs from a valid base only by an `origin.source` with one undeclared member and `startLine` and `startColumn` 0 yields one `SCHEMA_VIOLATION` at each position and none at the `origin.source`. | Test |
| FR-036-AC-24 | A bundle that differs from a valid base only by a record type whose `kind` is replaced by `enum` yields one `SCHEMA_VIOLATION` at each of its `operations` and `relationships` and none at the type. | Test |
| FR-036-AC-25 | A rational bound with a defect inside it is reported at the defect, and the same site is reported when the schema's nested `oneOf` is flattened into its parent `anyOf`. | Test |
| FR-036-AC-26 | A bundle with a schema-violation site is refused with the sites alone: the construct-obligation, 2^53, rational value-type and package-graph `order` rules add no diagnostic to it. | Test |
| FR-036-AC-27 | The oracle refuses a `format: date-time` value that is not an RFC 3339 `date-time`, at that value. | Test |
| FR-036-AC-28 | The oracle refuses a `mappings` member that is not an array at `/mappings`. | Test |
| FR-036-AC-29 | The oracle admits a `date-time` with a leap second at 23:59:60 UTC (with `Z` or with an offset), with a fraction, in the year 0000, and with a lower-case `t` or `z`. | Test |
| FR-036-AC-30 | No corpus case builds a bundle whose `constructs` declare a construct of the alias shape, the one construct shape the oracle does not model, so no case depends on it. | Test |
| FR-036-AC-31 | An added enum or union variant classifies `breaking` with no after-bundle consumer policy or with `unknownExtensions: reject`, and `additive` with `unknownExtensions: preserve` or `surface`. | Test |
| FR-036-AC-32 | The oracle rejects formerly admitted payloads after supported bounds narrow, classifies that change `breaking`, and keeps a redundant length edit `patch`. Moving between equivalent aliases is `patch`; moving to a stricter alias that rejects the same payload is `breaking`. | Test |
| FR-036-AC-33 | The test-only Rust reference derives the indexed state-field, state-reference, transition-trigger, guard, and subset-reference decisions from raw JSON and the published contract, without importing generator or producer code, and each reference result is compared with the Rust semantic IR reader. | Test |

## Dependencies

- **Upstream**: [FR-035](./FR-035-define-the-conformance-corpus.md), [FR-027](./FR-027-declare-field-multiplicity-and-units.md), [FR-029](./FR-029-close-the-constraint-keyword-vocabulary.md), [FR-025](./FR-025-classify-semantic-and-target-compatibility.md)
- **Downstream**: [FR-037](./FR-037-run-the-differential-conformance-harness.md), [FR-039](./FR-039-account-for-corpus-coverage-and-import.md)
