---
id: TC-2482
title: "Stage and review the initial release without rebuilding"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-170"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-158"
    type: "verifies"
---
# TC-2482: Stage and review the initial release without rebuilding

## Description

Designed verification for [FR-170-AC-3](../functional/FR-170-resolve-the-supported-compiler-generation.md), [FR-170-CON-4](../functional/FR-170-resolve-the-supported-compiler-generation.md), [FR-171-AC-1](../functional/FR-171-qualify-the-supported-compiler-generation.md), [FR-158-AC-7](../functional/FR-158-rehearse-the-semantic-compiler-release.md).

## Test Procedure

Start with the empty generation and stage the candidate, native canaries and rollback control. Publish a test catalog update only through the fixture maintainer route to name the retained subjects. Evaluate that run with and without complete program evidence. As the authorized maintainer, append only the eligible target, then stage a subsequent reviewed target.

## Expected Results

The first run holds and records the staged subjects. Both routes reuse those bytes and report technical and program outcomes separately. A technical pass with a program hold remains ineligible. Commands make no catalog edits. The reviewed append becomes the next target's immediate predecessor.
