---
id: TC-2491
title: "Preserve the excluded historical admission failure"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-170"
    type: "verifies"
---
# TC-2491: Preserve the excluded historical admission failure

## Description

Designed verification for [FR-171-AC-6](../functional/FR-171-qualify-the-supported-compiler-generation.md), [FR-171-CON-2](../functional/FR-171-qualify-the-supported-compiler-generation.md), [FR-170-CON-3](../functional/FR-170-resolve-the-supported-compiler-generation.md).

## Test Procedure

Load the retained strict evidence and compare its official excluded tag, full commit, digest, exit and report absence with the recorded case. Inspect the exploratory output separately and evaluate a support catalog that includes the published excluded generation.

## Expected Results

The historical evidence retains two digest-member and five number-scalar diagnostics, exit 1 and no strict report. Exploratory findings retain the exploratory label and input revision, and a supported-line claim for the excluded release holds.
