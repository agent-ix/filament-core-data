---
id: FR-166
title: "Encode one QA columnar mapping"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-165"
    type: "depends_on"
---
# [FR-166] Encode one QA columnar mapping

## Description

Qualify the analytical mapping through paired native representations and semantic readback.

## Behavior

- The selected mapping SHALL define ordered field identities, physical names, nullability, list element types, units and declared decimal precision/scale. The same Arrow schema and record batches SHALL supply IPC and Parquet writers.
- Named open JSON loci SHALL preserve uninterpreted semantic values. Nested typed lists SHALL preserve order, empty lists, and declared element nullability. Where a source schema distinguishes absence and explicit null, the physical mapping SHALL encode both.
- The exact fixed-scale control SHALL refuse overflow, precision or scale loss. A producer-native floating value SHALL retain its native meaning.
- Each format SHALL be read independently using its native reader before qualification. Both results SHALL preserve the expected physical schema and semantic JSON, including provenance.

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-166-AC-1 | Populated IPC and Parquet read back through the named compiler boundary with equal semantic values and the declared ordered physical schema. | Test (TC-2465..TC-2466) |
| FR-166-AC-2 | Round trips distinguish missing, explicit null and empty lists. An exact signed fractional decimal survives and incompatible scale or precision produces a refusal. | Test (TC-2467..TC-2468) |

## Dependencies

[Source admission](FR-165-admit-qa-analytical-source-records.md) selects the records that can reach the mapping.
