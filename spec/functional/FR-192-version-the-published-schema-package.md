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

`@agent-ix/semantic-schema` publishes the documents of `schema/semantic/v1/`.
A consumer picks a package version and embeds the `$id` of the documents it
reads. The two move for different reasons: the package version tells the
consumer what changed, and the `$id` tells it which contract it reads.

## Inputs

- The documents of `schema/semantic/v1/` in the last published version and in
  the repository

## Outputs

- The version in `schema/package.json`
- The change record in `schema/CHANGELOG.md`

## Behavior

- The change record SHALL list each change to a published document since the
  previous version, with one class from [FR-007](./FR-007-compatibility-and-program-gates.md):
  - `breaking`: a document that the previous version accepts can be refused.
  - `additive`: every document that the previous version accepts is accepted,
    and further documents are.
  - `patch`: the same documents are accepted. A change to a description is one.
- The package version SHALL be a Semantic Versioning 2.0.0 version, higher
  than the previous one by the step that its highest change class requires:

  | Highest class | Major version 0 | Major version 1 or higher |
  |---|---|---|
  | `breaking` | minor | major |
  | `additive` | minor | minor |
  | `patch` | patch | patch |

- The `$id` of a published document SHALL be
  `https://schemas.agent-ix.org/filament-core-data/v1/<file name>`. The `v1`
  segment names the contract, not the package version. A content change of any
  class SHALL keep the `$id`, because consumers embed it.
- A new contract segment SHALL be introduced only by a requirement that states
  how consumers move to it.
- The version of the `agent-ix-semantic-schema` crate is separate. A consumer
  of the crate pins a commit.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-192-AC-1 | The first version in the change record equals the version in `schema/package.json`, each listed change has one of the three classes, and the version follows from the previous version and the highest class. | Test (TC-2655) |
| FR-192-AC-2 | The `$id` of every published document is the base address, `v1` and the file name, whatever the package version is. | Test (TC-2656) |

## Dependencies

- **Upstream**: [FR-007](./FR-007-compatibility-and-program-gates.md) (the change classes)
- **Referenced**: [FR-051](./FR-051-diff-and-evolve-the-semantic-ir.md) (the compatibility report of a compiler release)
