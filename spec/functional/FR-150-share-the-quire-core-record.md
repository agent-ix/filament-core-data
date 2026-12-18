---
id: FR-150
title: "Share the Quire core record"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-149"
    type: "references"
  - target: "ix://agent-ix/filament-core-data/FR-031"
    type: "references"
---
# [FR-150] Share the Quire core record

## Description

Quire modules share record metadata independently of the semantic-core
declaration grammar. A module can narrow the shared contract and require
additional fields. Domain owners choose classification values. The
enterprise domain's current profile uses the generic information
classification levels, so every business shares one list.

## Inputs

- The `CoreRecord` TypeSpec model, an exact package version and the domain profiles
- An optional module manifest `core_record` pin

## Outputs

- The npm package `@agent-ix/quire-record` and the matching offline Rust
  constants in `agent-ix-semantic-schema`
- The module manifest schema with an optional record and profile selection

## Behavior

The package SHALL generate one open Draft 2020-12 schema from TypeSpec.
The engine requires `type` for routing and can waive its presence for an
explicit archetype override. Validators shall assert formats. Filament
requires the edge verb. Document and corpus readers can default an omitted
verb to `references` when local rules allow omission.

The record contract starts at 1.0.0. Optional fields require a minor
contract version and tighter constraints require a major contract version.
The declaration grammar, its relationship carrier and its lowering inventory
stay separate.

The npm package starts at 0.1.0. A release dispatch supplies an exact stable
major.minor.patch at or above that baseline. Staging sets the requested npm
version in a temporary package without changing the source manifest, the
schema ID, the profile version or module pins. Publication uses no Git tags.

The engine resolves the exact profile tuple offline and rejects unknown
pins. An object profile takes precedence over the artifact profile.
Unpinned modules use the embedded v1 record with their local constraints.
The engine diagnoses metadata `audience` only on migration and preserves
explicit payload ownership of `classification`.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-150-AC-1 | The open record requires only a nonempty string `type`. Optional `id`, `title`, `classification` and `status` accept strings. Optional `uuid` and `updated` accept UUID and calendar date strings respectively. A wrong type or format fails. | Test |
| FR-150-AC-2 | Optional `relationships` accepts an array of open objects. Each requires a nonempty string `target`. Omission of `type` is valid and every supplied `type` must be a nonempty string. | Test |
| FR-150-AC-3 | The manifest accepts an omitted `core_record` or a closed object with exactly `version` and `profile`. The closed profile requires nonblank `owner` and `id`, and `version`. Both versions are exact major.minor.patch strings. The separate `agent-ix/spec-objects-enterprise` profile `enterprise` version 2.0.0 admits `public`, `internal`, `confidential` and `restricted`, and version 1.0.0 still admits `staff` and `leadership`. | Test |
| FR-150-AC-4 | The npm archive exports the TypeSpec source, the schema with identifier `https://schemas.agent-ix.org/quire-record/1.0.0/CoreRecord.json` and both enterprise profile versions. Regeneration, the archive and the Rust embedding agree byte for byte on the schema. Each profile matches its embedded bytes. Staging refuses an incorrect source baseline, mismatched archive version, wrong schema ID or stale projection. | Test |
| FR-150-AC-5 | Only a manual dispatch on main can publish the checked archive. The first publish uses the organization npm token exclusively for stable 0.1.0 on the default latest channel. Later stable versions, including 0.1.1, use OIDC without that token. Staging refuses a prerelease, an inexact version or a version below 0.1.0. | Test and inspection |

## Dependencies

- [FR-149](./FR-149-type-the-module-manifest-registry-and-traceability-keys.md) defines the manifest boundary.
- [FR-031](./FR-031-define-the-semantic-core-declaration-grammar.md) defines the separate declaration grammar.
