---
id: FR-068
title: "Decide and report the admissibility of an IR document"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-012"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-063"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-029"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-036"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-024"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-025"
    type: "constrained_by"
---
# [FR-068] Decide and report the admissibility of an IR document

## Description

The TypeScript backend SHALL decide, from the published contract and its own
declared readings, whether a semantic IR document is admissible for generation,
and SHALL report every reason it is not as a stable diagnostic located by a JSON
pointer, so that the backend's answer can be compared with an oracle that never
saw its code.

This is the backend's own reader, and it is deliberately a second implementation
beside `src/compiler/ir/reader.mjs` rather than a call into it. A backend that
asks the compiler whether the compiler's own output is valid produces agreement
and no evidence: the two would fail together on every rule the compiler gets
wrong, and the conformance run would report a pass. The corpus of issue #20 is
an independent yardstick only for as long as the thing it measures was written
independently of it, and the same is true one layer down.

Two decisions are separated here and must not be conflated. *Admissibility* is a
contract-level judgement about the document — the judgement the oracle also
makes, in the vocabulary the corpus registers, and the only one an adapter
answer carries. *Representability* is a target-level judgement about TypeScript
— whether this backend can render an admissible document — and it is carried in
this backend's own diagnostic namespace and never mixed into an admissibility
answer. A document can be admissible and unrepresentable; that is a refusal to
generate, not a claim that the document is invalid.

Independence is claimed here and cannot be proved by an import ban alone. An
import ban is checkable and transcription is not, and
`conformance/diagnostic-codes.json` marks some of its codes
`provenance: "minted"` — spellings the corpus introduced, whose rules no
published clause states. So this requirement asks for two disclosures instead of
one assertion: a per-code derivation ledger saying where each rule was read
from, and a committed first-run divergence count. Neither makes independence
certain. Both make the claim falsifiable, which the import ban on its own does
not.

## Inputs

- A semantic IR document at `contractVersion` `2.0.0`
- The input bundle members that carry package context: `manifest`, `packageGraph`, `profile`, `mappings`, and `consumerPolicy`, each of which `conformance/schema/input-bundle.schema.json` makes optional, so only `ir` is guaranteed present
- `schema/semantic/v1/semantic-ir.schema.json` and `schema/semantic/v1/common.schema.json`
- `conformance/diagnostic-codes.json`, the corpus's closed register of the registered codes an admissibility answer may carry, read by a test rather than by the backend
- `docs/semantic-data-system/contracts-v1.md`, the prose contract the rules are read from
- The declared limits of `schema/semantic/v1/compiler-request.schema.json#/properties/limits`

## Outputs

- `src/compiler/backends/typescript-v1/admit.mjs`: `admitIr(bundle, { limits, referencePolicy })` returning `{ resultState, diagnostics, suppressions }`. Each diagnostic is `{ pointer, diagnostic }`, and each suppression names the rule and its missing context. A node or collection stop also returns `resourceLimit: { kind, limit }`. A truncated answer also returns `diagnosticsOmitted`, the count of omitted diagnostics.
- `src/compiler/backends/typescript-v1/admit.d.mts` declaring that surface
- `src/compiler/backends/typescript-v1/loss.mjs`: `representability(ir)` returning the declared target losses, and `REFERENCE_POLICY`, the single named reference policy constant
- `src/compiler/backends/typescript-v1/loss.d.mts` declaring that surface

## Behavior

### The structural layer

- `admitIr` SHALL validate the document against the published `semantic-ir.schema.json` with a JSON Schema 2020-12 implementation.
- The TypeScript admission SHALL report one `SCHEMA_VIOLATION` per site of the contracts-v1 [schema-violation site rule](../../docs/semantic-data-system/contracts-v1.md#schema-violation-sites).
- `admitIr` SHALL report a schema failure as `agent-ix.semantic-ir.SCHEMA_VIOLATION`.
- If the bundle carries no `ir` object, then `admitIr` SHALL emit one `agent-ix.semantic-ir.INVALID_DOCUMENT` at the pointer `""`.
- If the structural layer emits any diagnostic, then `admitIr` SHALL NOT consult the cross-field rules, so that a structurally invalid document yields one explanation rather than a cascade.

### The cross-field rules

- Where a rule in the table below does not hold of the document, `admitIr` SHALL emit one diagnostic under the code named beside that rule; where a rule holds, `admitIr` SHALL emit nothing for it.

| Rule that must hold | Code reported where it does not |
|---|---|
| A `typeRef` resolves, through aliases, to a declared definition | `UNRESOLVED_TYPE_REF` |
| A `sequence`'s `items` and a `map`'s `values` resolve to a declared definition | `UNRESOLVED_ELEMENT_TYPE` |
| A variant's `payloadType` resolves to a declared definition | `UNRESOLVED_VARIANT_PAYLOAD` |
| An occurrence's `definition` resolves to a declared definition | `UNRESOLVED_OCCURRENCE_DEFINITION` |
| An alias chain revisits no definition already on the chain | `ALIAS_CYCLE` |
| A resolution walk stays within the declared depth bound | `DEPTH_LIMIT_EXCEEDED` |
| Node identities are unique within each list; an extension `identity` is unique per node — within one node's `extensions[]` and within the document-level `extensions[]` — and is never entered into the declaration-identity set, so two definitions each carrying `ix://agent-ix/semantic-core/ext/kernel-scalar` are admissible | `DUPLICATE_IDENTITY` |
| Field names are unique within a record | `DUPLICATE_FIELD_NAME` |
| Operation parameter names are unique within an operation | `DUPLICATE_PARAM` |
| `clauseId` is unique within a type | `DUPLICATE_CLAUSE_ID` |
| An operation's `pre` and `post` name a `clauseId` declared on the same type | `DANGLING_CLAUSE_REF` |
| A source-originated clause carries a `sourceSpan` | `MISSING_SOURCE_SPAN` |
| A constraint keyword applies to the scalar its subject resolves to | `CONSTRAINT_NOT_APPLICABLE` |
| A bound operand is typed and ranged for its resolved scalar | `INVALID_OPERAND` |
| A `pattern` regex compiles under ECMA-262 | `INVALID_PATTERN` |
| A relationship target resolves to a document type or a selected package graph export | `UNRESOLVED_RELATIONSHIP_TARGET` |
| A relationship's `sourceEnd.type`, where present, names the type declaring the relationship | `INVALID_RELATIONSHIP_SOURCE` |
| The graph of `composite: true` relationships is acyclic | `COMPOSITE_CYCLE` |
| `multiplicity.upper`, where present, is not less than `lower` | `INVALID_MULTIPLICITY` |
| `unit` appears only on a field resolving to a `scalar` | `UNIT_ON_NON_SCALAR` |
| Every manifest import resolves to a package the selected package graph carries | `UNRESOLVED_IMPORT` |
| The package import graph is acyclic | `PACKAGE_CYCLE` |
| A mapping names a target the published target vocabulary declares | `UNKNOWN_MAPPING_TARGET` |
| A mapping that loses information declares that loss | `UNDECLARED_LOSS` |
| A `required: true` extension names a capability the consumer policy admits | `UNKNOWN_REQUIRED_EXTENSION` |

- `admitIr` SHALL decide the uniqueness of an extension `identity` against a set local to the node that carries the `extensions[]` list, so that two entries of one node's `extensions[]`, or two entries of the document-level `extensions[]`, sharing an `identity` raise `DUPLICATE_IDENTITY` at the second entry's `identity` pointer.
- `admitIr` SHALL NOT enter an extension `identity` into the declaration-identity set it decides `DUPLICATE_IDENTITY` over for `types`, `fields`, `variants`, `operations`, `relationships`, `clauses`, and `occurrences`, because an extension identity names a capability the node carries and not a declaration the document makes; a document whose several definitions each carry `ix://agent-ix/semantic-core/ext/kernel-scalar` is admissible (agent-ix/filament-core-data#88, owner ruling of 2026-09-09).
- A `map` whose `keys` names a type that is no scalar key type SHALL raise `INVALID_MAP_KEY` at the map's `keys` in the Rust IR reader, the Rust TypeScript admission and the independent oracle, and no generation target SHALL accept such a map; the scalar key types are those of the contracts-v1 map-type rule. A `keys` that names no declared type raises `UNRESOLVED_MAP_KEY` in the same three. A `keys` that names a declared alias whose chain ends at nothing or closes a cycle raises neither: the alias `target` at fault raises its own code.
- The TypeScript v1-1 reader and the standalone Python reader decide a map's `keys` as the PLAT-2324 divergence registers: they raise neither map-key code.
- Every code in the table SHALL be written with the `agent-ix.semantic-ir.` prefix the register publishes.
- If an alias chain is both cyclic and deeper than the bound, then `admitIr` SHALL report `ALIAS_CYCLE`, because a cycle is the more specific fact and a depth report would hide it.
- `admit.mjs` SHALL declare its own closed code register as an exported frozen object, in the manner of `DIAGNOSTIC_CODES`, and SHALL spell a code nowhere else.
- That register SHALL stand in exact bijection with the `agent-ix.semantic-ir.` codes of `conformance/diagnostic-codes.json`, asserted in both directions by a test rather than by an import, because a module under `src/` that reads the corpus at run time makes the corpus a dependency of the thing it judges.
- `admitIr` SHALL mint no code outside that register.

### Absent inputs and suppression

- Five of the rules above read `manifest`, `packageGraph`, `mappings`, or `consumerPolicy`, and `conformance/schema/input-bundle.schema.json` requires none of them, so a bundle carrying only `ir` cannot decide them.

- Where a rule's declared input is absent from the bundle, `admitIr` SHALL record a suppression naming the rule and the missing input, and SHALL emit no diagnostic for that rule.
- `admitIr` SHALL NOT decide a rule whose input is absent by assuming a value for that input, because a guess that happens to agree is indistinguishable from a decision that was made.
- `admitIr` SHALL NOT drop a suppression silently, so that a rule which never ran is visible rather than being reported as a rule that passed.
- The suppressions channel SHALL be separate from `diagnostics`, so that a suppression contributes nothing to `resultState` and nothing to the adapter's comparison with the oracle.
- This mirrors the `suppressions` channel `src/compiler/ir/reader.mjs` already carries, and the shape is copied deliberately while the implementation is not.

### PLAT-1205 retirement

The `STALE_LOCK` cross-field rule and its diagnostic are retired. It compared a
manifest digest and a lock fingerprint, which constituted the second,
digest-keyed lock-staleness check retired by PLAT-1205. The remaining package
context rules still decide identities, imports, exports, and graph cycles from
their actual bundle members. Remove the `STALE_LOCK` code from
`conformance/diagnostic-codes.json`, its derivation-ledger entry, and the
`PKG-006` case and case file from the corpus. Recalculate published case counts
and adapter expectations from the remaining case index.

### Severity, locus, and owner

- `admitIr` SHALL use each code's severity from `conformance/diagnostic-codes.json` and SHALL derive `blocking` and `locus` by the published [Semantic IR diagnostic severity and locus](../../docs/semantic-data-system/contracts-v1.md#semantic-ir-diagnostic-severity-and-locus) rules.
- Each diagnostic's `owner` SHALL be the nearest enclosing node's `identity`, and the backend's own identity where no ancestor carries one.
- The locus rule SHALL apply the published `sourceLocus` shape, including the relative path language in [FR-057](./FR-057-enforce-constraints-in-generated-rust.md).
- A diagnostic's `locus` SHALL be the first valid candidate of this ordered list, copied verbatim: the addressed node's `origin.source`; the `origin.source` of the nearest ancestor that carries a valid one; the `sourceSpan` of the nearest enclosing clause, the addressed node included.
- A clause SHALL be defined by its members, not by its position in the schema: a node carrying a string `language` and a string `text`. A `sourceSpan` is a candidate only on the addressed node when it is a clause, or on the nearest enclosing clause; on any other node it SHALL NOT be a candidate.
- A candidate SHALL be valid exactly when it satisfies the whole published `sourceLocus` schema: a `semanticIdentity` `sourceIdentity`, a non-empty relative `path` with no drive prefix, backslash, line terminator, NUL or `..` segment, integer `startLine` and `startColumn` of at least 1, integer `endLine` and `endColumn` of at least 1 when present, and no other member.
- If a candidate is invalid, then the reader SHALL skip it and take the next candidate; if every candidate is invalid or absent, then the diagnostic SHALL carry no `locus` member.
- Every reader of the IR and the independent oracle SHALL apply this one precedence and this one validity test.

### The result state

- When evaluation completes, `admitIr` SHALL return `resultState` `success` if the uncapped diagnostic list is empty.
- When evaluation completes with any `error` in the uncapped diagnostic list, `admitIr` SHALL return `invalid`, even if the reported list is empty.
- When evaluation completes with a nonempty uncapped diagnostic list containing no `error`, `admitIr` SHALL return `lossy`.
- Completed answers currently return `success` or `invalid`. The `lossy` state remains available for a future non-error code.
- All 111 committed corpus cases expect `success` or `invalid` and none expects `lossy`, which is the observable evidence for the paragraph above rather than a claim about the oracle's code.
- When a node-count or collection-size limit stops validation, `admitIr` SHALL return `unavailable` with the exceeded limit as documented below. It SHALL NOT return `partial` or `unsupported`.
- A `lossy` admissibility answer SHALL NOT refuse generation; a document whose only diagnostics are non-error is generated from, and the output manifest carries `state: "lossy"` with its files.
- A representability loss SHALL refuse generation, emitting zero files under `state: "unsupported"`, because the committed `typescript` target contract sets `unsupportedFeaturePolicy` to `fail`.

### Diagnostic form and order

- Every emitted diagnostic SHALL validate against `common.schema.json#/$defs/diagnostic`.
- `admitIr` SHALL carry the RFC 6901 pointer beside the diagnostic rather than inside it, because the published diagnostic is sealed against an in-document location, which `conformance/contract-gaps.json` records as GAP-003.
- `admitIr` SHALL order diagnostics by pointer, then code, then message, then canonical form, comparing every one of them by code point.
- `admitIr` SHALL NOT order diagnostics by any locale-sensitive comparison, so that the answer does not move with the host's ICU data.

### The derivation ledger

- `admit.mjs` SHALL export a `derivations` ledger carrying one entry for every code in its register.
- Each ledger entry SHALL record whether the rule behind its code was read from a published contract clause or from the corpus's own register.
- A ledger entry recording a published clause SHALL name the artifact and quote the clause it was read from.
- A ledger entry recording the corpus register SHALL say so plainly, because `conformance/diagnostic-codes.json` marks some registered codes `provenance: "minted"` and a rule read from the yardstick is not a rule read from the contract.
- The ledger SHALL be complete over the register, so a code with no entry fails the backend's own contract test.
- The ledger SHALL be data rather than prose, so that a reviewer counts the two provenances instead of reading for them.

### Target representability

- `representability` SHALL report a construct the TypeScript target has no representation for as a declared loss naming the owning type's identity and the construct.
- `representability` SHALL NOT treat an `operation` as declared loss; an operation is rendered as readonly descriptor data by [FR-067](./FR-067-generate-identity-and-fingerprint-metadata.md), which is neither generating behaviour nor degrading the construct.
- `representability` SHALL NOT treat a `clause` as declared loss; a clause is rendered as readonly descriptor data by FR-067, with its text carried opaquely, because the IR itself never parses clause text and `agent-ix/filament-contract-ir#52` owns clause semantics.
- The distinction this requirement draws is between a construct the target cannot *represent* and one the target does not *execute*. An operation and a clause are contract data that the generated package hands a consumer, exactly as a relationship, a role, a unit, an extension and an occurrence are; refusing to generate for them would refuse every real document. This was measured rather than reasoned: with an operation and a clause treated as loss, 66 of the 70 corpus cases the reader admits refuse to generate, which is a target contract no consumer could use.
- `representability` SHALL reserve declared loss for a construct whose omission would make the generated package *silently wrong* — a check the validator would skip, or a value it would substitute — which is what `docs/semantic-data-system/contracts-v1.md` means by never degrading to `any`, a generic map, or an empty model.
- `representability` SHALL treat a `format` constraint whose name this backend implements no check for as declared loss.
- `representability` SHALL NOT treat a `defaultKind` of `representation` or `migration` as declared loss; the field's `defaultKind` and `defaultValue` are rendered as readonly metadata by FR-067 and the generated validator applies only a `semantic` default, which [FR-066](./FR-066-generate-runtime-validators.md) already states.
- `representability` SHALL treat a `min`, `max`, `exclusiveMin`, or `exclusiveMax` constraint whose subject resolves to the `duration` scalar as declared loss, because ISO-8601 designators admit no total order — `P1M` and `P30D` are not comparable without a calendar — and an invented ordering would be a silent wrong answer rather than a declared missing one.
- `representability` SHALL report every loss under the `agent-ix.typescript-backend.` prefix.
- `representability` SHALL declare its own closed register of loss codes under that prefix, so the two prefixes are two registers and neither leaks into the other.
- `representability` SHALL NOT contribute a diagnostic to an admissibility answer, because a target's inability to render a document is not a statement that the document is invalid.
- `representability` SHALL treat `unknownPolicy` on a kind other than `record` as neither loss nor defect, because the committed bases carry a `union` at `surface` and a `map` at `preserve` and the policy has no rendering or validation effect on those kinds.

### The reference policy

- `REFERENCE_POLICY` SHALL be the one place the backend decides whether a `reference` kind's unresolvable `target` is a defect, admitting exactly the two settings `strict` and `open`.
- `REFERENCE_POLICY` SHALL default to `strict`, under which an unresolvable `reference` target yields `UNRESOLVED_TYPE_REF` at `/ir/types/<index>/target`.
- The default SHALL be recorded as conformance with the contract's published reading, which cases REF-001..004 pin.
- `docs/semantic-data-system/contracts-v1.md` and ADR-0009 state the resolution rule for a `reference` target, and `strict` is that rule's reading.
- A `reference` target may name an identity an imported package exports rather than one the document declares, so resolution can depend on the imported-export set the bundle's `packageGraph` and `manifest` carry.
- Where the bundle carries no `packageGraph` and no `manifest`, `REFERENCE_POLICY` SHALL treat the imported-export set as unknown, and `admitIr` SHALL decide the reference against the document's own declarations alone under the `strict` default while recording a suppression naming the missing input.
- Changing this backend to a different reading SHALL be one edit to `REFERENCE_POLICY`, requiring no change elsewhere in the backend.

### Independence, bounds, and purity

- `admit.mjs` and `loss.mjs` SHALL NOT import `src/compiler/ir/reader.mjs`, `src/compiler/ir/schema.mjs`, `src/compiler/ir/applicability.mjs`, or `src/compiler/compat/diff.mjs`.
- `admit.mjs` and `loss.mjs` SHALL NOT import any module under `conformance/`.
- Admission SHALL default to 256 alias or reference links, matching the conformance corpus's `depthLimit`.
- The compiler reader's `maxDepth` of 128 bounds JSON nesting. TypeScript and JSON Schema generation use the `maxDepth` supplied by their generation request as the alias or reference expansion budget. The normal `generate` CLI supplies 128 unless its `--limits` file overrides that value. The TypeScript conformance adapter uses the admission default.
- `admitIr` SHALL take a caller-supplied `limits` and SHALL apply its own declared bounds where the caller supplies none, so the bound is never read from an ambient default that belongs to another component.
- `admitIr` SHALL report cyclic references and exceeded graph-depth bounds through the existing Semantic IR diagnostics. After confirming the bundle and its IR are objects, it SHALL check `maxNodes` and `maxCollectionItems` in that order before schema validation. When either bound is exceeded, it SHALL return `unavailable` with `resourceLimit.kind` naming the bound and `resourceLimit.limit` giving its configured value. A resource stop emits no Semantic IR diagnostic.
- `admitIr` SHALL compute a completed verdict from all diagnostics before limiting the report to `maxDiagnostics`. It SHALL return the number of omitted diagnostics whenever the cap shortens the report.
- The TypeScript and JSON Schema generation callers SHALL pass the request limits to admission. A JSON Schema caller without a schema-reading host SHALL check the same node and collection limits before rendering. A resource stop SHALL yield an unavailable output with zero files and the corresponding existing compiler limit diagnostic. When a completed admission omits diagnostics, append `agent-ix.compiler.DIAGNOSTIC_LIMIT_REACHED` to the output report.
- The conformance adapter SHALL return `support: "unavailable"` when admission stops or omits diagnostics. A compatibility case SHALL report unavailable when either input has either outcome.
- `admitIr` SHALL read no clock, no environment variable, and no network.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-068-CON-1 | The backend's reader is deliberately a second implementation beside the compiler's; it SHALL NOT import the compiler's reader, its schema layer, or its applicability table, so that agreement between them is evidence rather than a tautology. | Correctness | Static analysis |
| FR-068-CON-2 | The admissibility code vocabulary SHALL stand in bijection with the `agent-ix.semantic-ir.` half of `conformance/diagnostic-codes.json`, so a rule with no registered code is reported as target representability under the backend's own prefix rather than minted into `agent-ix.semantic-ir.`. The bijection is asserted by a test; no module under `src/` imports or reads a file under `conformance/`. | Integrity | Test |
| FR-068-CON-3 | `REFERENCE_POLICY` SHALL be the only place in the backend that decides reference-target resolution, so a search for that decision elsewhere finds nothing. | Maintainability | Static analysis |
| FR-068-CON-4 | This requirement SHALL NOT edit any file under `conformance/cases/`, `conformance/bases/`, or `conformance/oracle/`; a disagreement with the oracle is recorded, never absorbed. | Non-disruption | Change-set diff |
| FR-068-CON-5 | `admitIr` SHALL leave its argument byte-identical, so the bundle a caller passes is never mutated by the decision made about it. | Correctness | Property test |
| FR-068-CON-6 | Neither module SHALL throw for any input, so every refusal is a returned diagnostic and a hostile document cannot end a conformance run. | Safety | Fuzz |
| FR-068-CON-7 | The published contract and diagnostic register SHALL be the authority for the severity and locus rules applied by `admit.mjs`. | Integrity | Inspection |
| FR-068-CON-8 | `admitIr` SHALL record a suppression for a rule whose declared input the bundle omits, never reporting that rule as satisfied, because a rule that never ran is not a rule that passed. | Correctness | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-068-AC-1 | Every positive fixture under `fixtures/semantic/v1/positive/` and every conformance base yields `resultState` `success` and zero diagnostics. | Test |
| FR-068-AC-2 | Every rule of the code table fires on a constructed document that violates it and produces exactly its named code at a hand-computed pointer. | Test |
| FR-068-AC-3 | A document with three schema errors at one instance location yields one `SCHEMA_VIOLATION` at the deepest failing location, not three. | Unit |
| FR-068-AC-4 | A structurally invalid document yields only structural diagnostics; no cross-field code appears in its answer. | Unit |
| FR-068-AC-5 | A document that is both alias-cyclic and over the depth bound yields `ALIAS_CYCLE` and not `DEPTH_LIMIT_EXCEEDED`. | Unit |
| FR-068-AC-6 | A completed evaluation with no diagnostic returns `success` and one with an error diagnostic returns `invalid`; a register entry temporarily set to severity `warning` returns `lossy`. | Test |
| FR-068-AC-7 | Diagnostic order is byte-identical when the suite is re-run under `LC_ALL=tr_TR.UTF-8` and from a different working directory. | Integration |
| FR-068-AC-8 | Every diagnostic the module emits over the whole corpus validates against `common.schema.json#/$defs/diagnostic`, and no diagnostic object carries a pointer member. | Property |
| FR-068-AC-9 | Every code the module can emit is present in `conformance/diagnostic-codes.json`, every code that register carries is present in the module's register, and a deliberately minted code fails the check. | Static |
| FR-068-AC-10 | An IR carrying an unimplemented `format` name and a `min` on a `duration` subject yields exactly two declared losses naming those constructs and their owning type identities, both under the `agent-ix.typescript-backend.` prefix; the same IR carrying an operation, a clause and a `migration` default yields no further loss, and every one of the 70 corpus cases the reader admits generates. | Test |
| FR-068-AC-11 | A declared loss blocks generation and contributes no member to the admissibility answer for the same document. | Test |
| FR-068-AC-12 | With `REFERENCE_POLICY` at `strict`, an unresolvable `reference` target yields `UNRESOLVED_TYPE_REF` at `/ir/types/<index>/target`; with it at `open`, the same document yields no diagnostic; no other line of the backend changes between the two runs. | Test |
| FR-068-AC-13 | `admit.mjs` and `loss.mjs` contain no import of the compiler's reader, schema layer, applicability table, or diff module, and none of any module under `conformance/`. | Static |
| FR-068-AC-14 | A document at the node and collection caps completes admission. The same document with either cap reduced by one returns `unavailable` and names the exceeded cap. A completed invalid evaluation truncated to zero diagnostics still returns `invalid` and reports its omitted count. The graph-depth bound keeps its existing diagnostic. | Test |
| FR-068-AC-15 | Over 512 mutated documents the module returns an answer, never throws, and leaves its input byte-unchanged. | Fuzz |
| FR-068-AC-16 | A run with every environment variable cleared but `PATH` produces an identical answer for every corpus case. | Integration |
| FR-068-AC-17 | Every diagnostic the module emits carries its registered severity and has `blocking` true exactly for `error`. When a valid ancestor `origin.source` and a clause `sourceSpan` are both available, `locus` equals the ancestor's origin. When only the clause span is valid, `locus` equals that span. When no candidate is valid, the diagnostic has no `locus` member. | Test |
| FR-068-AC-18 | A bundle carrying only `ir` records one suppression for each of the five rules whose input is absent, emits no diagnostic for any of them, and returns the same `resultState` as the same document with those inputs supplied and satisfied. | Test |
| FR-068-AC-19 | Suppressions contribute no member to `diagnostics`, no change to `resultState`, and no member to the adapter result the harness compares. | Unit |
| FR-068-AC-20 | The derivation ledger carries one entry per registered code, each naming either a quoted published clause that occurs verbatim in the named artifact or the corpus register; a code with no entry, and a quoted clause that does not occur, each fail the check. | Test |
| FR-068-AC-21 | The count of ledger entries derived from the corpus register is reported alongside the conformance figures, so a reader sees how much of the rule set was read from the yardstick rather than from the contract. | Analysis |
| FR-068-AC-22 | `admitIr` applies a declared depth bound of 256 where the caller supplies no `limits`, and does not read `DEFAULT_LIMITS` from `src/compiler/diagnostics.mjs`. | Static |
| FR-068-AC-23 | A document whose only diagnostics are non-error generates, and its output manifest carries `state: "lossy"` with a non-empty `files` array; a document carrying a representability loss emits zero files under `state: "unsupported"`. | Test |
| FR-068-AC-24 | An IR carrying a `union` at `unknownPolicy: "surface"` and a `map` at `unknownPolicy: "preserve"` — both of which the committed bases carry — yields neither a diagnostic nor a declared loss for the policy. | Unit |
| FR-068-AC-25 | A document declaring three `kind: scalar` definitions each carrying one extension with `identity` `ix://agent-ix/semantic-core/ext/kernel-scalar` yields `resultState` `success` and zero diagnostics; the same document with two extensions both at `identity` `ix://agent-ix/semantic-core/ext/doc` on one field yields exactly one `DUPLICATE_IDENTITY` at `/ir/types/N/fields/M/extensions/1/identity` and no diagnostic at any type's `extensions` pointer. | Unit (TC-1355) |
| FR-068-AC-26 | `node src/compiler/cli.mjs generate --target typescript` over the lifted `config-version-table` IR — whose definitions carry the kernel-scalar extension more than once — exits zero with zero diagnostics and writes a non-empty file set. | Integration (TC-1356) |
| FR-068-AC-27 | On a resource stop, both generation callers return zero files with state `unavailable` and the corresponding compiler limit code. A standalone or compatibility conformance case stopped by a limit or missing diagnostics reports unavailable and omits its normalized comparison data. | Test |
| FR-068-AC-28 | Native TypeScript generation returns zero files for an unknown format, a duration ordering constraint, an abstract type used as a value, or a collision with a derived public identifier. Each target diagnostic carries its registered code, owning identity, and input locus when present. References may point at abstract types. | Test |
| FR-068-AC-29 | The independent Rust TypeScript admission implementation validates the published input bundle schema before deciding the relationship rules. An inverted bound on either relationship end reports `INVALID_MULTIPLICITY` on that end's `upper` member with the relationship identity and locus. A structural violation prevents the relationship decision. | Test |
| FR-068-AC-30 | Independent native TypeScript declaration checks report duplicate declaration identities, unresolved declared-name uses, duplicate field names, and dangling operation clause references at their published input pointers. A closed alias cycle takes precedence over the configured alias expansion limit. | Test |
| FR-068-AC-31 | Independent native TypeScript constraint and package checks report inapplicable keywords, malformed operands and patterns, missing imports, package cycles, unresolved mappings, undeclared losses, and unknown required extensions at the pointers stated by the published cases. A missing package input records a suppression. | Test |
| FR-068-AC-32 | The native TypeScript generation API and default generate command decide admission through the same independent reader as the TypeScript conformance process. Invalid IR and resource stops emit no target files. An admitted document proceeds to TypeScript representability checks and the target formatter. | Integration |
| FR-068-AC-33 | When the addressed node carries a valid `origin.source`, `locus` equals it, whatever its nearest ancestor's `origin.source` and a clause `sourceSpan` carry. | Test |
| FR-068-AC-34 | When the addressed node carries no `origin.source` and an ancestor carries a valid one, `locus` equals that ancestor's `origin.source`, even when the addressed clause carries a valid `sourceSpan`. | Test |
| FR-068-AC-35 | When no node on the path carries an `origin.source` and the addressed node is a clause carrying a valid `sourceSpan`, `locus` equals that span. | Test |
| FR-068-AC-36 | When no node on the path carries a valid `origin.source` and the addressed node is not a clause but carries a valid `sourceSpan`, and no enclosing clause carries a valid `sourceSpan`, the diagnostic has no `locus` member. | Test |
| FR-068-AC-37 | When the addressed node's `origin.source` is invalid and an ancestor's is valid, `locus` equals the ancestor's. | Test |
| FR-068-AC-38 | When the nearest ancestor's `origin.source` is invalid and a farther ancestor's is valid, `locus` equals the farther ancestor's. | Test |
| FR-068-AC-39 | When at least one `origin.source` is present on the path, none is valid, and the addressed clause carries a valid `sourceSpan`, `locus` equals that span. | Test |
| FR-068-AC-40 | When every candidate, a clause `sourceSpan` included, is invalid, the diagnostic has no `locus` member. | Test |
| FR-068-AC-41 | When no node on the path carries an `origin.source` or a clause `sourceSpan`, the diagnostic has no `locus` member. | Test |
| FR-068-AC-42 | A `sourceLocus` with a drive-prefixed, absolute, backslashed, line-terminated, `..`-bearing or empty `path`, a non-identity `sourceIdentity`, a line or column below 1, or an extra member is invalid in the Rust IR reader, the Rust TypeScript admission and the oracle alike. | Test |
| FR-068-AC-43 | For each row of the shared locus table the Rust IR reader, the Rust TypeScript admission and the oracle each return the row's expected locus, and for each locus-precedence corpus case no registered adapter diverges from the oracle's `[pointer, code, severity, locus]`. | Test |
| FR-068-AC-44 | When no node on the path carries an `origin.source` and the addressed node lies inside a clause carrying a valid `sourceSpan`, `locus` equals that clause's span. | Test |
| FR-068-AC-45 | For every row of `fixtures/semantic/v1/reader-contract/schema-sites.json` and every generated bundle, the Rust TypeScript admission's `SCHEMA_VIOLATION` pointers equal the oracle's. | Test |
| FR-068-AC-46 | For every row of `fixtures/semantic/v1/reader-contract/schema-sites.json` and every generated bundle, the Rust IR reader's `SCHEMA_VIOLATION` pointers equal the oracle's. | Test |
| FR-068-AC-47 | A `sourceLocus` whose `sourceIdentity` ends in a line feed is invalid in the Rust IR reader, the Rust TypeScript admission and the oracle alike. | Test |
| FR-068-AC-48 | A `sourceLocus` whose `startLine`, `startColumn`, `endLine` or `endColumn` is an integer of 2^53 or more is a valid locus candidate in the Rust IR reader, the Rust TypeScript admission and the oracle alike. | Test |
| FR-068-AC-49 | The Rust IR reader refuses a manifest whose `sourceRoots` breaks `package-manifest.schema.json`, at the failing member. | Test |
| FR-068-AC-50 | The Rust IR reader refuses a manifest whose `profiles[]` `name`, `exports`, `mappings` or `options` breaks `package-manifest.schema.json`, at the failing member. | Test |
| FR-068-AC-51 | The Rust IR reader refuses a `format: date-time` value that is not an RFC 3339 `date-time`, at that value. | Test |
| FR-068-AC-52 | The Rust TypeScript admission refuses a `packageGraph` whose `rootPackage` names no entry of `packages`, or more than one, with `SCHEMA_VIOLATION` at `/packageGraph/rootPackage`, when the bundle has no schema-violation site. | Test (TC-2142) |
| FR-068-AC-53 | The Rust TypeScript admission refuses a `packageGraph` entry whose `identity` does not follow its predecessor's in code-unit order, with `SCHEMA_VIOLATION` at `/packageGraph/packages/<i>/identity`, when the bundle has no schema-violation site. | Test (TC-2142) |
| FR-068-AC-54 | The Rust TypeScript admission refuses an `imports` or `exports` item that does not follow its predecessor in code-unit order, with `SCHEMA_VIOLATION` at `/packageGraph/packages/<i>/<imports or exports>/<j>`, when the bundle has no schema-violation site. | Test (TC-2142) |
| FR-068-AC-55 | The Rust TypeScript admission refuses a `map` whose `keys` names a type that is no scalar key type (contracts-v1, "Structural model detail"), a declared `uuid` or `duration` scalar included, with `INVALID_MAP_KEY` at the map's `keys`, as the Rust IR reader does. | Test (TC-2223) |
| FR-068-AC-56 | A map keyed by a declared `uuid` scalar, a declared `duration` scalar or a declared `bytes` scalar that carries a constraint is refused once with `INVALID_MAP_KEY` at the map's `keys` by every generation target, and none writes a file. | Test (TC-2224) |
| FR-068-AC-57 | The Rust TypeScript admission refuses a `map` whose `keys` names no declared type, native type or unit with `UNRESOLVED_MAP_KEY` at the map's `keys`, as the Rust IR reader does. | Test (TC-2239) |
| FR-068-AC-58 | A `map` whose `keys` names a declared alias that ends at nothing raises nothing at its `keys` and the alias `target` raises `UNRESOLVED_TYPE_REF`, in the Rust IR reader, the Rust TypeScript admission and the independent oracle. | Test (TC-2273) |
| FR-068-AC-59 | The independent oracle raises `UNRESOLVED_MAP_KEY` at the `keys` of a map whose `keys` names no declared type, native type or unit, a field included. | Test (TC-2274) |
| FR-068-AC-60 | The independent oracle raises `INVALID_MAP_KEY` at the `keys` of a map whose `keys` is a declared type or native that is no scalar key type, and admits one that is. | Test (TC-2275) |
| FR-068-AC-61 | A sequence `items`, a map `values` and a variant `payloadType` that name no declared type raise `UNRESOLVED_ELEMENT_TYPE` and `UNRESOLVED_VARIANT_PAYLOAD` at the member in the TypeScript v1-1 reader and the Python reader, as in the Rust IR reader, the Rust TypeScript admission and the independent oracle. | Test (TC-2278) |

## Dependencies

- **Upstream**: [FR-029](./FR-029-close-the-constraint-keyword-vocabulary.md), [FR-036](./FR-036-implement-the-independent-semantic-oracle.md), [FR-063](./FR-063-declare-the-generation-backend-seam.md)
- **Downstream**: [FR-064](./FR-064-lower-ir-type-definitions-to-typescript.md), [FR-066](./FR-066-generate-runtime-validators.md), [FR-070](./FR-070-run-the-typescript-conformance-adapter.md), [FR-071](./FR-071-provide-the-generate-command-and-surface-fixtures.md)
- **Constrained by**: [NFR-024](../non-functional/NFR-024-portable-deterministic-generated-typescript.md), [NFR-025](../non-functional/NFR-025-non-disruptive-typescript-backend.md)
- **Open contract questions**: the Python adapter accepts a `sourceIdentity` ending in a line feed because both validation engines search the `pattern` and Python's `$` also matches before a final line feed, so FR-068-AC-47 holds for the Rust readers and the oracle and not for that adapter; this is owned by PLAT-2294. GAP-003 (the sealed diagnostic carries no in-document location) and GAP-006 (`resultState` admits values no rule assigns) are recorded in `conformance/contract-gaps.json` under a live Linear owner, and this requirement cites the gap rows rather than treating them as decided.
