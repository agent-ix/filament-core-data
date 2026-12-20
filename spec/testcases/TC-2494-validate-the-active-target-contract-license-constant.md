---
id: TC-2494
title: "Validate the active target contract license constant"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-024"
    type: "verifies"
---
# TC-2494: Validate the active target contract license constant

## Description

Designed verification for [FR-024-AC-8](../functional/FR-024-define-compilation-and-generated-target-contracts.md).

## Test Procedure

Validate each target fixture, including JSON Schema, with the current target schema. Change only customSourceLicense to the old expression in each fixture and validate again.

## Expected Results

The current expression is admitted. The former expression is refused at customSourceLicense on each otherwise valid fixture.
