---
id: TC-2492
title: "Require every expected matrix row and direction"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/NFR-040"
    type: "verifies"
---
# TC-2492: Require every expected matrix row and direction

## Description

Designed verification for [FR-171-AC-7](../functional/FR-171-qualify-the-supported-compiler-generation.md), [NFR-040-AC-2](../non-functional/NFR-040-releasable-and-version-matrixed-artifacts.md).

## Test Procedure

Run both routes with the complete trusted inventory including installed consumers and a declared pinned validator, agreed tool and artifact identities, governed projection and codec evidence. Independently remove a required target, profile and reader/writer direction, then alter the outcome and diagnostic of a negative fixture. Preserve all other evidence.

## Expected Results

The complete inventory records every promised row and direction. Each adverse case holds and names the missing row, missing direction or wrong outcome while the other rows and structural result pass.
