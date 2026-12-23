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
The current contract is 1.1.0, which adds the optional `owner` and `sourcing`
members. The 1.0.0 schema SHALL stay in the package and in the Rust crate with
unchanged bytes, so an existing exact pin keeps the rules it was written for.
The declaration grammar, its relationship carrier and its lowering inventory
stay separate.

The npm package starts at 0.1.0. A release dispatch supplies an exact stable
major.minor.patch at or above that baseline. Staging sets the requested npm
version in a temporary package without changing the source manifest, the
schema ID, the profile version or module pins. Publication uses no Git tags.

The engine resolves the exact profile tuple offline and rejects unknown
pins. The pin's `version` selects the record schema of that exact version. An
object profile takes precedence over the artifact profile. Unpinned modules
use the current embedded v1 record with their local constraints.
The engine diagnoses metadata `audience` only on migration and preserves
explicit payload ownership of `classification`.

### Owner

`owner` says who answers for the record. It SHALL accept a nonempty string, or
an open object with a required nonempty string `owner` and an optional nonempty
string `steward`. Each of these strings is either a record reference, written
like a `relationships` target, or a plain name. The schema SHALL accept both and
SHALL NOT decide which one a string is, so a record that gives a plain name
stays valid.

The member constrains the record's own metadata only. A module can still declare
a typed `owner` of its own. Where an archetype maps another frontmatter path to
that property, the engine SHALL check the mapped value against the module's type
and the top-level `owner` against this record, and SHALL NOT compare the two.

The engine SHALL provide a check that owners resolve, and the check SHALL be off
unless the caller of a corpus validation requests it. A module manifest, a
`core_record` pin and a profile SHALL NOT turn it on. When it is on:

- the engine SHALL resolve the scalar `owner`, or the object's `owner` and its
  `steward` when present, by the rule it uses for a `relationships` target;
- each string that does not resolve to exactly one record SHALL be an error that
  names the file, the field path and the string;
- a record without `owner` SHALL raise no finding;
- the type of the resolved record SHALL NOT matter. Which types can own a record
  is domain vocabulary, and a module can narrow it.

### Sourcing

`sourcing` says how far the record's content can be relied on. It SHALL accept an
open object with a required `state` and an optional nonempty string `source`.
The states are closed:

| State | Meaning |
|---|---|
| `sourced` | The content was taken from the source named in `source`. |
| `proposed` | The content was designed or inferred and nobody has confirmed it. |
| `confirmed` | A person who can answer for the content has confirmed it. |

`source` is a record reference, a URL or a citation. A `sourced` record without a
`source` SHALL be refused: the claim cannot be checked, and no existing record
carries the member. `source` stays optional for `proposed` and `confirmed`.
A record without `sourcing` makes no claim, and a reader SHALL NOT infer a state.

The member is not named `provenance`. Modules already use that payload key for
the origin of one declaration: a closed shape that requires a source identity
and has no state. A proposed record has no source to name, so the two shapes
cannot be merged without weakening the module's.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-150-AC-1 | The open record requires only a nonempty string `type`. Optional `id`, `title`, `classification` and `status` accept strings. Optional `uuid` and `updated` accept UUID and calendar date strings respectively. A wrong type or format fails. | Test |
| FR-150-AC-2 | Optional `relationships` accepts an array of open objects. Each requires a nonempty string `target`. Omission of `type` is valid and every supplied `type` must be a nonempty string. | Test |
| FR-150-AC-3 | The manifest accepts an omitted `core_record` or a closed object with exactly `version` and `profile`. The closed profile requires nonblank `owner` and `id`, and `version`. Both versions are exact major.minor.patch strings. The separate `agent-ix/spec-objects-enterprise` profile `enterprise` version 2.0.0 admits `public`, `internal`, `confidential` and `restricted`, and version 1.0.0 still admits `staff` and `leadership`. | Test |
| FR-150-AC-4 | The npm archive exports the TypeSpec source, the current schema with identifier `https://schemas.agent-ix.org/quire-record/1.1.0/CoreRecord.json`, the retained schema with identifier `https://schemas.agent-ix.org/quire-record/1.0.0/CoreRecord.json` and both enterprise profile versions. Regeneration, the archive and the Rust embedding agree byte for byte on the current schema. The retained schema and each profile match their embedded bytes. Staging refuses an incorrect source baseline, mismatched archive version, wrong schema ID or stale projection. | Test |
| FR-150-AC-5 | Only a manual dispatch on main can publish the checked archive. The first publish uses the organization npm token exclusively for stable 0.1.0 on the default latest channel. Later stable versions, including 0.1.1, use OIDC without that token. Staging refuses a prerelease, an inexact version or a version below 0.1.0. | Test and inspection |
| FR-150-AC-6 | Optional `owner` accepts a nonempty plain name, a nonempty record reference, and an open object with a nonempty string `owner` and an optional nonempty string `steward`. An empty string, null, a boolean, a number, an array, an object without `owner` and an object with an empty or non-string `owner` or `steward` fail. | Test |
| FR-150-AC-7 | Optional `sourcing` accepts an open object whose `state` is `sourced`, `proposed` or `confirmed`. `sourced` requires a nonempty string `source`; the other states accept one or none. A missing, unknown or differently cased state, an empty, null or non-string `source` in any state, a bare string and a non-object fail. | Test |
| FR-150-AC-8 | The retained 1.0.0 schema declares neither `owner` nor `sourcing`. Every other member has the same constraints in 1.0.0 and 1.1.0, so a record that uses neither name gets the same verdict from both. | Test |
| FR-150-AC-9 | A corpus validation reports no owner finding by default. With the owner check requested, a plain name and an ambiguous or absent reference in a scalar `owner`, an object's `owner` or its `steward` are errors at that field, and resolving references and records without `owner` raise none. An archetype with its own typed `owner` keeps its verdicts in both modes. | Quire corpus test |

## Dependencies

- [FR-149](./FR-149-type-the-module-manifest-registry-and-traceability-keys.md) defines the manifest boundary.
- [FR-031](./FR-031-define-the-semantic-core-declaration-grammar.md) defines the separate declaration grammar.
