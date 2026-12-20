---
id: TC-2498
title: "Preserve the publication hold despite complete local evidence"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-158"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/NFR-040"
    type: "verifies"
---
# TC-2498: Preserve the publication hold despite complete local evidence

## Description

Designed verification for [FR-158-AC-7](../functional/FR-158-rehearse-the-semantic-compiler-release.md), [FR-158-AC-8](../functional/FR-158-rehearse-the-semantic-compiler-release.md), [FR-171-CON-1](../functional/FR-171-qualify-the-supported-compiler-generation.md), [NFR-040-AC-7](../non-functional/NFR-040-releasable-and-version-matrixed-artifacts.md).

## Test Procedure

Run the local assessment with full authorized technical and program results. First omit the compiler publication route, then supply a route review for a different artifact or broader effective scope than required.

## Expected Results

Each case reports a publication hold naming the missing or mismatched route while leaving technical and program observations visible. The first public version and downstream canaries remain pending and no external action runs.
