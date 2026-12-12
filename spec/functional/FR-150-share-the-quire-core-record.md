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
additional fields. Domain owners choose classification values.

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

The package starts at 1.0.0 and uses `quire-record-vX.Y.Z` release tags.
Optional fields require a minor version and tighter constraints require a
major version. The declaration grammar, its relationship carrier and its
lowering inventory stay separate.

The engine resolves the exact profile tuple offline and rejects unknown
pins. An object profile takes precedence over the artifact profile.
Unpinned modules use the embedded v1 record with their local constraints.
The engine diagnoses metadata `audience` only on migration and preserves
explicit payload ownership of `classification`.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-150-AC-1 | The open record requires only a nonempty string `type`. Optional `id`, `title`, `classification` and `status` accept strings. Optional `uuid` and `updated` accept UUID and calendar date strings respectively. A wrong type or format fails. | Test (TC-1922) |
| FR-150-AC-2 | Optional `relationships` accepts an array of open objects. Each requires a nonempty string `target`. Omission of `type` is valid and every supplied `type` must be a nonempty string. | Test (TC-1923) |
| FR-150-AC-3 | The manifest accepts an omitted `core_record` or a closed object with exactly `version` and `profile`. The closed profile requires nonblank `owner` and `id`, and `version`. Both versions are exact major.minor.patch strings. The separate `agent-ix/spec-objects-enterprise` profile `enterprise` version 1.0.0 admits `staff` and `leadership`. | Test (TC-1924) |
| FR-150-AC-4 | The npm archive exports the TypeSpec source, the schema with identifier `https://schemas.agent-ix.org/quire-record/<version>/CoreRecord.json` and the profile. Regeneration, the archive and the Rust embedding agree byte for byte on the schema. The profile matches the embedded bytes. A version mismatch or stale projection fails staging. | Test (TC-1925) |
| FR-150-AC-5 | Only a manual dispatch on main can publish the checked archive. For the first release only, a 1.0.0 source can stage npm version 1.0.0-rc.0 under the `bootstrap` dist-tag with the organization token. This exception changes only the package version. The schema ID remains at 1.0.0. OIDC publishes the stable version from the same source without that token. | Test (TC-1926, TC-1397) and inspection |

## Dependencies

- [FR-149](./FR-149-type-the-module-manifest-registry-and-traceability-keys.md) defines the manifest boundary.
- [FR-031](./FR-031-define-the-semantic-core-declaration-grammar.md) defines the separate declaration grammar.
