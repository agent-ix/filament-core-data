---
id: TC-2490
title: "Keep pending deployed consumers visible after local checks"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-158"
    type: "verifies"
---
# TC-2490: Keep pending deployed consumers visible after local checks

## Description

Designed verification for [FR-171-AC-5 and FR-171-AC-9](../functional/FR-171-qualify-the-supported-compiler-generation.md) and [FR-158-AC-7](../functional/FR-158-rehearse-the-semantic-compiler-release.md).

## Test Procedure

Inspect the initial target's required consumer keys. Use passing local checks
and otherwise complete reviewed evidence. Mark an active consumer pending with
its exact lock input.

## Expected Results

The initial target requires applicable findings for Filament Contract
Codegen, Quire, Quoin and Business Spec Objects only. Both routes hold
program qualification for the pending consumer. The release assessment
names the consumer and holds publication.
