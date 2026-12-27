---
id: FR-192
title: "Version the published schema package"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-007"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-051"
    type: "references"
---
# FR-192: Version the published schema package

## Description

`@agent-ix/semantic-schema` publishes the documents of `schema/semantic/v1/`
and `schema/semantic/v2/`.
A consumer picks a package version and embeds the `$id` of the documents it
reads. The two move for different reasons: the package version tells the
consumer what changed, and the `$id` tells it which contract it reads.

## Inputs

- The schema bundles in the last published version and in the repository
- The ordered package version entries in the source changelog

## Outputs

- The version in `schema/package.json`
- The change record in `schema/CHANGELOG.md`

## Behavior

- The change record SHALL list each change to a published document since the
  preceding source changelog entry, with one class from [FR-007](./FR-007-compatibility-and-program-gates.md):
  - `breaking`: a document that the previous version accepts can be refused.
  - `additive`: every document that the previous version accepts is accepted,
    and further documents are.
  - `patch`: the same documents are accepted. A change to a description is one.
- The package version SHALL be a Semantic Versioning 2.0.0 version, higher
  than the immediately preceding source changelog version by the step that its highest change class requires.
  A prepared version reserves its source version even if it was never published.

  | Highest class | Major version 0 | Major version 1 or higher |
  |---|---|---|
  | `breaking` | minor | major |
  | `additive` | minor | minor |
  | `patch` | patch | patch |

- The `$id` of a published document SHALL be
  `https://schemas.agent-ix.org/filament-core-data/<segment>/<file name>`, where
  the segment is the document's directory name. Consumers embedding an ID in
  one segment keep that address when the package adds another segment.
- The package SHALL retain the v1 files from `@agent-ix/semantic-schema@0.6.0`
  byte for byte. The v2 segment carries the Filament clause language and
  native identities, along with the current compiler and module contracts.
- Consumers SHALL move a complete schema bundle at once. Deploy readers
  first. Keep each legacy reader and writer on the v1 bundle until the
  corresponding v2 reader has accepted the canary for that producer.
  Then switch its writer, checking the emitted documents against v2.
  Roll back the pair and its package locks together. Persisted v1
  documents remain on the v1 reader unless a consumer validates a
  separately qualified conversion.
- The IR field `contractVersion` remains `2.0.0` in both bundles.
- The consumer SHALL select the schema bundle identified in its pinned producer record.
- When the producer record supplies no bundle or conflicts with a supplied schema ID, the consumer SHALL hold the document for resolution.
- The version of the `agent-ix-semantic-schema` crate is separate. A consumer
  of the crate pins a commit.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-192-AC-1 | The first version in the change record equals the version in `schema/package.json`, each listed change has one of the three classes, and the version follows from the immediately preceding source changelog entry and the highest class. | Test (TC-2655) |
| FR-192-AC-2 | The `$id` of every published schema is the base address, its contract directory and its file name. The published v1 file names and bytes match 0.6.0. | Test (TC-2656) |

## Dependencies

- **Upstream**: [FR-007](./FR-007-compatibility-and-program-gates.md) (the change classes)
- **Referenced**: [FR-051](./FR-051-diff-and-evolve-the-semantic-ir.md) (the compatibility report of a compiler release)
