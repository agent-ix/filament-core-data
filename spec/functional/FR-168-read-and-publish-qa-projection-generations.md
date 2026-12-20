---
id: FR-168
title: "Read and publish QA projection generations"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-167"
    type: "depends_on"
---
# [FR-168] Read and publish QA projection generations

## Description

Support immutable local analytical snapshots across registered schema and partition revisions.

## Behavior

- The reader SHALL validate manifest-listed partitions under each shard's declared daily or monthly UTC rules and its own schema revision. The reader SHALL keep unparseable historical dates outside time-filtered results. Time pruning SHALL reapply the predicate to matching rows.
- A registered additive optional field SHALL read as absent in the earlier layout. The reader SHALL reject incompatible schema, unknown versions, duplicate scoped record identities and invalid shard membership.
- UTC query bounds SHALL be canonical YYYY-MM-DD dates. Readers SHALL gate on supported persisted revisions and preserve the original transformer version as provenance.
- The writer SHALL close and verify an immutable generation before atomically replacing the local CURRENT pointer. A reader SHALL pin one pointer and verify its manifest digest. Readers of a previous generation SHALL remain able to complete.
- The writer SHALL refuse overlapping source and output roots and any existing CURRENT it cannot identify as a valid QA dataset pointer.

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-168-AC-1 | Physically mixed schema and partition versions produce the expected full and selective results. Older rows retain absence, and mismatched partition metadata or schema refuses. | Test |
| FR-168-AC-2 | Failure at pointer publication leaves a previous snapshot readable and leaves no pointer on first publication. A later success can publish the complete new generation while an earlier reader remains pinned. | Test |

## Dependencies

[Lineage qualification](FR-167-qualify-qa-projection-lineage.md) supplies artifact and source identities.
