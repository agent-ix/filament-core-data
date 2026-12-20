---
id: FR-167
title: "Qualify QA projection lineage"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-166"
    type: "depends_on"
---
# [FR-167] Qualify QA projection lineage

## Description

Make source provenance and declared loss independently verifiable from both formats.

## Behavior

- The manifest and physical records SHALL bind the source contract, producer record, source repository and observed revisions, source bytes, target mapping, workload and supplied materialization time. Each artifact SHALL have a verified digest.
- The profile SHALL explicitly permit every actual omission by source field identity and reason. Every loss SHALL retain the omitted locus and source record digest. An unapproved omission SHALL refuse. Unknown source structure SHALL either use a declared open locus or refuse.
- Analytical qualification SHALL identify itself as derived. It SHALL preserve historically absent optional source lineage as absent.

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-167-AC-1 | Both formats retain record-dependent lineage; manifest, artifact, and physical metadata disagreements fail readback. | Test (TC-2469..TC-2470) |
| FR-167-AC-2 | The full profile preserves all modeled values and the approved narrower profile records each omission. Unauthorized loss or an unsupported profile is refused. | Test (TC-2471..TC-2472) |

## Dependencies

The [shared columnar mapping](FR-166-encode-one-qa-columnar-mapping.md) carries row metadata into both outputs.
