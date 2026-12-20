---
id: TC-2485
title: "Reproduce a historically qualified pair"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-170"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-158"
    type: "verifies"
---
# TC-2485: Reproduce a historically qualified pair

## Description

Designed verification for [FR-170-AC-5](../functional/FR-170-resolve-the-supported-compiler-generation.md), [FR-158-AC-7](../functional/FR-158-rehearse-the-semantic-compiler-release.md).

## Test Procedure

Use three qualified entries plus a separately reviewed current target. In each command request a reproduction for the second entry while the current target lacks evidence.

## Expected Results

Each command uses the first entry as predecessor and labels the reproduction historical. The current target remains held and receives no qualification credit.
