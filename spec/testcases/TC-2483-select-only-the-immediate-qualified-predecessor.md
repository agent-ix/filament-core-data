---
id: TC-2483
title: "Select only the immediate qualified predecessor"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-170"
    type: "verifies"
---
# TC-2483: Select only the immediate qualified predecessor

## Description

Designed verification for [FR-170-AC-4](../functional/FR-170-resolve-the-supported-compiler-generation.md), [FR-170-CON-3](../functional/FR-170-resolve-the-supported-compiler-generation.md).

## Test Procedure

Catalog two qualified entries and a third reviewed target. Invoke both routes against the immediate predecessor. For adverse controls substitute the older entry, the candidate itself, the excluded published tag, a different generation, an initial designation, or altered staged bytes.

## Expected Results

The exact adjacent pair is selected. Each substituted input holds with the mismatched release or subject identified. No test that supplies a different pair records qualification for the target.
