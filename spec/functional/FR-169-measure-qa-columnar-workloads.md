---
id: FR-169
title: "Measure QA columnar workloads"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-168"
    type: "depends_on"
---
# [FR-169] Measure QA columnar workloads

## Description

Measure the qualified formats against the retained reporting data before any production selection.

## Behavior

- The qualification SHALL compare full and selective query results in retained JSON, Arrow IPC and Parquet for separately pinned QA exporter and Quoin-native collections.
- Measure durable bytes, elapsed scan time and peak resident memory in fresh processes. Record the source population, predicates, output counts, environment, repetitions, codecs and exercised pruning. Record conversion separately. A lossy output comparison SHALL include an equal-content JSON baseline.
- The documentation SHALL identify suitable boundaries for IPC, Parquet, JSON and PostgreSQL. Production use requires a separate decision informed by workload evidence.

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-169-AC-1 | The independently counted QA and Quoin queries return equivalent non-empty answers across the formats on the pinned inputs. | Test (TC-2478) |
| FR-169-AC-2 | The reproducible workload report records measured bytes, scan time and peak memory, and states what the evidence supports for each boundary. | Analysis (TC-2479) |

## Dependencies

[Snapshot readback](FR-168-read-and-publish-qa-projection-generations.md) supplies the qualified projection input.
