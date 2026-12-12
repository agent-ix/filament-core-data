---
id: FR-033
title: "Emit the semantic-core JSON Schema projection"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-007"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-031"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-032"
    type: "depends_on"
---
# [FR-033] Emit the semantic-core JSON Schema projection

## Description

The semantic-core build SHALL emit the package to JSON Schema 2020-12 with the
official TypeSpec emitter, apply the pinned issue #31 `$id` normalization, and
commit the result so modules can reference `FieldDecl.json` and its siblings
from `data_schema`.

## Inputs

- The compiled semantic-core program
- The official `@typespec/json-schema` emitter
- The issue #31 normalization step (rewrites any relative `$id` to an absolute one under the package base)

## Outputs

- `packages/semantic-core/generated/json-schema/*.json`, one file per inventory model, union (including internal `wireUnions`) and enum, with absolute `$id` values under `https://schemas.agent-ix.org/semantic-core/<package.json version>/`
- `fixtures/semantic-core/positive/config-version-field-decls.json` (the FR-006 rows as a `FieldDecl[]` declaration set, with each adjacent union represented by its `{ kind, value }` envelope) and `fixtures/semantic-core/negative/<declaration>-*.json` (at least one per grammar model and union)
- A `check` script (`make semantic-core-check`) that regenerates and fails on any byte difference

## Behavior

- The build SHALL run only the official `@typespec/json-schema` emitter with `seal-object-schemas: true`, with no custom emitter.
- The emitted bundle SHALL carry an absolute `$id` for every emitted schema after the pinned #31 normalization.
- The normalization SHALL be a named post-processing step with one definition and one call site.
- The emitted `FieldDecl.json` SHALL validate every element of the FR-006 `FieldDecl[]` fixture with Ajv 2020 in strict mode without any further alias; `TypeRef.target` and constraint union values SHALL use their declared adjacent `{ kind, value }` envelope.
- The emitted model and union schemas SHALL reject every negative fixture at its named schema, where negative fixtures exercise shape errors (missing required property, unknown property, wrong type, keyword or category outside the closed set, or a malformed adjacent-union envelope).
- The sealing option SHALL close every emitted object schema, emitting either `unevaluatedProperties: {not: {}}` or `additionalProperties: false`, and the test accepts either form.
- If regeneration produces bytes that differ from the committed output, then the `check` script SHALL exit non-zero naming the first differing file.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-033-CON-1 | The emitted output SHALL be reproducible byte-for-byte from the pinned toolchain. | Reproducibility | Determinism test |
| FR-033-CON-2 | When issue #31 is fixed upstream, the maintainer SHALL remove the normalization step from the semantic-core build and from the projection backend (issue #24) in one change rather than weaken it. | Integrity | Issue #31 acceptance |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-033-AC-1 | One schema file exists per inventory model, public union, `wireUnion`, and enum with an absolute `$id` under the package base. | Analysis |
| FR-033-AC-2 | Every element of the FR-006 `FieldDecl[]` fixture validates against `FieldDecl.json` under Ajv strict mode with no alias, with `TypeRef.target` and constraint union values in their adjacent `{ kind, value }` form. | Test |
| FR-033-AC-3 | Each negative fixture fails against its named model or union schema, and at least one exists per grammar model and union; the adjacent union fixtures include malformed and untagged forms. | Test |
| FR-033-AC-4 | Regenerating twice yields byte-identical output; a mutated byte makes the `check` script fail naming the file. | Test |
| FR-033-AC-5 | A staged semantic-core npm archive declares the release version in its package manifest and its TypeSpec namespace. It contains one JSON Schema per inventory declaration, each with a release-versioned `$id`. Every schema compiles under Draft 2020-12 with a local registry and every reference resolves through its full fragment. Staging leaves committed input and output bytes unchanged and excludes the independently versioned relationship carrier. | Test (TC-1914) |

## Dependencies

- **Upstream**: [FR-031](./FR-031-define-the-semantic-core-declaration-grammar.md), [FR-032](./FR-032-define-the-kernel-scalar-library.md), issue #31
- **Downstream**: Quoin issue #293 (`data_schema` by emitted-schema path), issue #11 publication, issue #24 projection backend
