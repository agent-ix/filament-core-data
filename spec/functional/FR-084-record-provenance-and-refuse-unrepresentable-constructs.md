---
id: FR-084
title: "Record kernel provenance and refuse an unrepresentable construct"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-014"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-082"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-028"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-029"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-030"
    type: "constrained_by"
---
# [FR-084] Record kernel provenance and refuse an unrepresentable construct

## Description

The kernel IR document SHALL carry `source` and `package` blocks naming its inputs and generated package. Representability losses require a registered row and diagnostic. An unsupported keyword or unregistered unrepresentable construct SHALL block generation.

The kernel document carries no source, manifest, or lock digest in these blocks. Those values belong to their source artifacts.

## Inputs

- `schema/semantic/v1/semantic-ir.schema.json`, whose root requires `contractVersion`, `source`, `package`, `types`, `occurrences`, and `extensions`, whose `source` requires `identity`, `version`, and `dialect`, and whose `package` requires `identity`, `version`, `mappingVersions`, and `profileVersions`, all under `additionalProperties: false`
- `schema/semantic/v1/common.schema.json#/$defs/frontendDialect`, whose enum is exactly `typespec` and `spec-bundle`; `#/$defs/sha256`, whose pattern is `^sha256:[0-9a-f]{64}$`; `#/$defs/packageIdentity`; and `#/$defs/semver`
- Every inventory-derived document of `packages/semantic-core/generated/json-schema/` and their gating target `make semantic-core-check`
- `packages/semantic-core/main.tsp`, the authored source, and `packages/semantic-core/inventory.json`, its declaration inventory
- `packages/semantic-core/kernel-scalars.json`, whose `JsonObject` row prescribes the `record` / `fields: []` / `unknownPolicy: preserve` lowering
- `src/compiler/diagnostics.mjs`, the closed `DIAGNOSTIC_CODES` registry [FR-049](./FR-049-emit-stable-source-located-diagnostics.md) owns, which every code this requirement emits must join
- `crates/semantic-ir/RULES.md`, which documents that contract `2.0.0` authors `presence` independently of `multiplicity.lower` (FR-106); no rule derives one from the other
- `spec/reviews/21-rust-serde-backend/failure-domain.md` FND-956, which records the adjacent gap that there is no way to say "optional, but non-empty when present"

## Outputs

- `src/compiler/frontend/json-schema/representability.mjs`, exporting `KERNEL_LOSSES`, the closed register, and `decide(construct)` returning either a register row or a refusal
- The matching `.d.mts` declarations
- The closed compiler diagnostic registry, including `UNSUPPORTED_SCHEMA_KEYWORD`
- The `source` and `package` blocks of the emitted kernel IR document at `packages/semantic-kernel/semantic-ir.json`
- `packages/semantic-kernel/losses.json`, the serialized closed loss register, carrying one row per declared loss with its code, its construct, its effect, and the number of the issue filed against the contract owner
- `scripts/build-semantic-kernel.mjs`, the orchestrating generator, whose `--check` verb regenerates and compares rather than writing
- `docs/semantic-data-system/compiler-diagnostics.md`, regenerated whenever the compiler registry changes

## Behavior

### The source block

- `source.identity` SHALL be `ix://agent-ix/semantic-core`, naming the semantic-core bundle the lowering read.
- `source.dialect` SHALL be `spec-bundle` under [FR-030](./FR-030-bind-source-dialect-and-manifest-targets.md). The lowering reads the committed JSON Schema bundle projected from the authored TypeSpec package.
- The emitted `source` SHALL omit `digest`, and the emitted `package` SHALL omit `manifestDigest` and `lockDigest`; the closed schema SHALL reject those members.

### The package block

- `package.identity` SHALL be `agent-ix/semantic-kernel`, which matches `common.schema.json#/$defs/packageIdentity`.
- `package.mappingVersions` and `package.profileVersions` SHALL be the empty array where the kernel declares no mapping and no profile, which `semantic-ir.schema.json` permits because neither array carries a `minItems`; the empty array SHALL be emitted rather than the member omitted, since both members are `required`.
- The emitted document SHALL declare `contractVersion` `2.0.0` and SHALL carry `occurrences` and `extensions` as empty arrays, because the root requires both and the kernel declares neither.

### The closed loss register

- `representability.mjs` SHALL export the frozen `KERNEL_LOSSES` register. The current bundle has no declared losses. `scripts/build-semantic-kernel.mjs` SHALL serialize the register to `packages/semantic-kernel/losses.json`.
- `DefaultDecl.value` and `OperationDecl.params` are represented faithfully under FR-082, FR-139 and FR-106. Their previous advisory diagnostics and register rows are retired.
- If a future change needs a declared loss, its closed register row SHALL name the construct, registered code, effect and owning issue. An unregistered loss SHALL refuse. The kernel register owns these rows.
- Diagnostic codes SHALL come from the FR-049 registry.

### Refusal

- A JSON Schema keyword outside the closed set FR-082 admits SHALL refuse generation under `agent-ix.compiler.UNSUPPORTED_SCHEMA_KEYWORD`, blocking, naming the keyword and the JSON pointer at which it occurs.
- An unrepresentable construct that no `KERNEL_LOSSES` row names SHALL refuse generation under `agent-ix.compiler.UNSUPPORTED_LOSS`, which `DIAGNOSTIC_CODES` already carries, naming the construct and the owning identity.
- A construct that would produce an identity outside `common.schema.json#/$defs/semanticIdentity` SHALL refuse under the same code rather than be escaped, transliterated, or truncated into a conforming string, which is the refusal FR-083 defers to here.
- A refusal SHALL emit no IR document and no generated file, so a partial artifact cannot be mistaken for a complete one; the answer is the diagnostic set alone.
- A refusal SHALL NOT be downgraded to a declared loss, to an advisory, or to a suppression, and SHALL NOT be silenced by a flag, an environment variable, or a caller-supplied option; there is no option that turns a refusal into an approximation.
- A keyword outside the closed set SHALL NOT be dropped silently, which is the specific failure this arm exists to prevent: a dropped `pattern` or `minimum` produces a generated validator that accepts values the contract forbids, and the package is then wrong rather than incomplete.
- Every diagnostic this requirement emits SHALL validate against `common.schema.json#/$defs/diagnostic` and SHALL be ordered by the `sortDiagnostics` of `src/compiler/diagnostics.mjs`, which compares by code point and not by a locale-sensitive collation.
- `representability.mjs` SHALL NOT throw for any bundle; a defect in a read document is a returned diagnostic.

### What is never edited

- No file under `schema/**` SHALL be edited to make a construct representable — not `semantic-ir.schema.json` to admit an any-type, not `common.schema.json#/$defs/frontendDialect` to add a `json-schema` value, and not `#/$defs/field` to admit an inline `typeRef`.
- No file under `packages/semantic-core/generated/json-schema/` SHALL be edited, and `packages/semantic-core/main.tsp` SHALL NOT be edited to remove a construct this lowering finds inconvenient; the bundle is the measured input and editing it would make the measurement describe a bundle nobody ships.
- Where the published contract and the kernel bundle disagree, the disagreement SHALL be recorded as a register row or a filed issue and SHALL remain visible; absorbing it into a schema edit is how a contract defect stops being visible, which `agent-ix/filament-core-data#57` already records for the committed target-contract licence.
- This requirement SHALL NOT edit any file under `conformance/` — `contract-gaps.json` and `divergences.json` included — nor under `fixtures/`, nor `src/compiler/cli.mjs`, nor `package.json`, nor any module under `src/compiler/backends/`.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-084-CON-1 | The kernel loss register is closed and has no active entries. It remains in bijection with the registered kernel loss codes. | Correctness | Test |
| FR-084-CON-2 | No file under `schema/**`, `fixtures/**`, `conformance/**`, `packages/semantic-core/**`, or `src/compiler/backends/**`, and neither `src/compiler/cli.mjs` nor `package.json`, SHALL appear in this requirement's change set; representability is achieved by refusing, never by widening a published contract. Its own artifacts are `src/compiler/frontend/json-schema/representability.mjs` with its `.d.mts` declarations, `packages/semantic-kernel/semantic-ir.json`, `packages/semantic-kernel/losses.json`, `scripts/build-semantic-kernel.mjs`, `src/compiler/diagnostics.mjs`, the regenerated `docs/semantic-data-system/compiler-diagnostics.md`, and `test/semantic-kernel.test.ts`. | Non-disruption | Change-set diff |
| FR-084-CON-3 | A refusal SHALL NOT be suppressible by any caller-supplied option, environment variable, or flag; a search for a bypass finds none. | Safety | Static |
| FR-084-CON-6 | The representability module SHALL NOT throw for any input, so a hostile or truncated document yields a diagnostic set rather than ending the run with no answer. | Safety | Fuzz |
| FR-084-CON-7 | The compiler diagnostics document matches the registered diagnostics. | Consistency | Generator check |
| FR-084-CON-8 | Each declared loss row SHALL name a filed issue against a live contract owner; a row whose issue member is empty fails the register's own test, so a loss cannot be declared and then left unowned. | Traceability | Test |
| FR-084-CON-9 | A declared kernel loss belongs in the kernel register with its owner and issue. | Traceability | Inspection |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-084-AC-1 | The emitted kernel IR validates against `schema/semantic/v1/semantic-ir.schema.json` at `contractVersion` `2.0.0`, carrying every required member of `source` and `package` and no member `additionalProperties: false` forbids. | Test |
| FR-084-AC-2 | `source.dialect` is `spec-bundle`, a member of `common.schema.json#/$defs/frontendDialect`. | Test |
| FR-084-AC-5 | `package.identity` is `agent-ix/semantic-kernel` and matches `common.schema.json#/$defs/packageIdentity`. | Unit |
| FR-084-AC-6 | `source.digest`, `package.manifestDigest` and `package.lockDigest` are absent, the schema rejects each when supplied, and `mappingVersions` and `profileVersions` are present as empty arrays. | Test |
| FR-084-AC-8 | Generating twice from the same bundle on two working directories with differing paths and cleared environments produces identical normalized bytes, and no generated file contains a timestamp, host name, or absolute path. | Integration |
| FR-084-AC-9 | The frozen `KERNEL_LOSSES` and generated kernel `losses.json` are empty and in bijection with the registered kernel loss codes. A test inserting a code without a row fails the bijection check. | Test |
| FR-084-AC-10 | The committed bundle emits `DefaultDeclValue` as a `scalar/any`, referenced by `DefaultDecl.value`, with no narrowing diagnostic. | Test |
| FR-084-AC-11 | The committed bundle emits `OperationDecl.params` as required at lower bound zero with no representability diagnostic. | Test |
| FR-084-AC-12 | The two formerly declared losses carry no active diagnostic code, and the resulting kernel IR generates the applicable packages. | Test |
| FR-084-AC-13 | A synthetic document carrying a keyword outside the closed set — `oneOf`, `additionalProperties`, `patternProperties`, `allOf`, `if`, `maxItems`, `multipleOf`, and `format`, exercised one at a time — refuses under `agent-ix.compiler.UNSUPPORTED_SCHEMA_KEYWORD` naming the keyword and its pointer, emits no IR document, and emits no generated file. | Test |
| FR-084-AC-14 | An unrepresentable construct refuses under `agent-ix.compiler.UNSUPPORTED_LOSS` when the register has no matching row. | Unit |
| FR-084-AC-15 | A synthetic enum member whose value carries a code point outside `common.schema.json#/$defs/semanticIdentity` refuses, and no emitted identity is escaped, transliterated, or truncated. | Unit |
| FR-084-AC-16 | No caller-supplied option, environment variable, or flag turns any refusal in AC-13, AC-14, or AC-15 into a document; every option surface is enumerated in the test and each is exercised. | Test |
| FR-084-AC-17 | Every diagnostic this requirement emits is a member access on `DIAGNOSTIC_CODES`; no module under `src/compiler/frontend/json-schema/` spells the literal prefix `agent-ix.`. | Static |
| FR-084-AC-18 | `docs/semantic-data-system/compiler-diagnostics.md` matches a fresh run of the diagnostics generator. | Analysis |
| FR-084-AC-19 | Over 512 mutated bundles `representability.mjs` does not throw, returns an answer, and leaves its argument byte-unchanged. | Fuzz |
| FR-084-AC-20 | Any declared loss row names a filed issue against a live contract owner. | Inspection |
| FR-084-AC-21 | Diagnostic order is byte-identical when the suite is re-run under `LC_ALL=tr_TR.UTF-8` and from a different working directory. | Integration |

## Dependencies

- **Upstream**: FR-081 (the kernel bundle declaration), FR-082 (the lowering whose document this requirement stamps and whose closed keyword set it enforces), [FR-083](./FR-083-mint-names-for-anonymous-constructs.md) (the minted identities the register rows and the refusals name), [FR-048](./FR-048-build-and-verify-the-lock-and-fingerprint.md), [FR-049](./FR-049-emit-stable-source-located-diagnostics.md), [FR-050](./FR-050-validate-and-normalize-the-emitted-ir.md)
- **Downstream**: FR-085, FR-086, FR-087, FR-088, and FR-090
- **Constrained by**: NFR-028, NFR-029, NFR-030
- **Verified by**: `test/kernel-presence.test.ts`, `test/semantic-kernel.test.ts`, and `scripts/build-semantic-kernel.mjs --check`
- **Read and never edited**: every document under `schema/**`, every file under `packages/semantic-core/**`, `fixtures/**`, `conformance/**`, `src/compiler/backends/**`, `src/compiler/cli.mjs`, and `package.json`
- **Representability repairs**: FR-106 and FR-139 own the previously narrowed collection and value domains.
