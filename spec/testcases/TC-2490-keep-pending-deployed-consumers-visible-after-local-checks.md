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

Designed verification for [FR-171-AC-5](../functional/FR-171-qualify-the-supported-compiler-generation.md), [FR-158-AC-7](../functional/FR-158-rehearse-the-semantic-compiler-release.md).

## Test Procedure

Use passing local checks and otherwise complete reviewed evidence. Mark a consumer pending with exact lock input and identify one excluded-generation exposure and one distinct retired-Avro exposure.

## Expected Results

Both routes hold program qualification. The release assessment names the pending consumer and holds publication. The retained consumer findings distinguish the two exposures.
