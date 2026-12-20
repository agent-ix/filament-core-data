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
- The QA workload recipe SHALL compare the owner-reported decisions for pinned reporting cases for definition, configuration and population change, incomplete populations and not-computed results. It SHALL also exercise a separately labeled changed corpus revision. It SHALL use the same Quoin reporter over the original JSON and each format's semantic readback.
- Measure durable bytes, elapsed scan time and peak resident memory in fresh processes. Record the source population, predicates, output counts, environment, repetitions, codecs and exercised pruning. Record conversion separately. A lossy output comparison SHALL include an equal-content JSON baseline.
- The documentation SHALL identify suitable boundaries for IPC, Parquet, JSON and PostgreSQL. Production use requires a separate decision informed by workload evidence.

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-169-AC-1 | The pinned workload recipe verifies equivalent non-empty query results and matching Quoin report comparisons through JSON, IPC and Parquet, including the labeled corpus-revision control. | Analysis |
| FR-169-AC-2 | The reproducible workload report records measured bytes, scan time and peak memory, and states what the evidence supports for each boundary. | Analysis |

## Dependencies

[Snapshot readback](FR-168-read-and-publish-qa-projection-generations.md) supplies the qualified projection input.

## Verification evidence

The [QA workload recipe and captured results](../../docs/semantic-data-system/qa-analytical-projections.md#measured-qualification) record the two pinned populations, five pinned queries and six untimed report comparisons. The Rust example qa_workload refuses a wrong pinned population, result digest or report decision.
