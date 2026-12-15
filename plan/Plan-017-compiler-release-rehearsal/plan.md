---
id: Plan-017
title: "Rehearse a local semantic compiler release"
type: Plan
status: active
relationships:
  - { target: "ix://agent-ix/filament-core-data/FR-158", type: references }
  - { target: "ix://agent-ix/filament-core-data/NFR-040", type: references }
---
# Rehearse a local semantic compiler release

## Requirements Summary

Stage and install the semantic compiler from a source archive, qualify its IR
2.0.0 behavior and installed canaries, and record a local rollback and the
publication recommendation. Produce evidence for the exact candidate.

## Dependency Graph

Task-145 stages and installs the compiler. Task-146 uses the installed
candidate. Task-147 consumes both tasks' checks and demonstrates recovery.

## Quality Gates

Verify every archive's own digest before use. Run source builds in isolation.
Preserve the registered oracle comparisons. Hold publication when the exact
comparison boundary lacks a passing PLAT-293 program disposition.

## Execution Tracks

One release rehearsal track runs Tasks 145, 146 and 147 in dependency order.

## Test Plan

The trace matrix in [spec/tests.md](../../spec/tests.md) owns the case IDs.
The run retains both successful evidence and the failures that block a release.
