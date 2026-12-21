---
id: TC-2489
title: "Bind inapplicability decisions to the boundary and target"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "verifies"
---
# TC-2489: Bind inapplicability decisions to the boundary and target

## Description

Designed verification for [FR-171-AC-4](../functional/FR-171-qualify-the-supported-compiler-generation.md).

## Test Procedure

Use an authorized pair whose inventory excludes Protobuf and its independently reviewed inapplicability record. Retain the recorded decision while varying the boundary, artifact, target, family or inventory evidence.

For the initial target, verify that the catalog lists mapping and loss as
inapplicable for the declared target inventory. Assess an initial fixture
with the family inapplicable and submit a passing disposition in place of
the reviewed inapplicability disposition.

## Expected Results

The exact inapplicability decision resolves the family only for its own scope. Each changed run holds with the mismatched record identified.

The initial fixture holds and identifies the mapping and loss family when
the submitted disposition is a pass.
