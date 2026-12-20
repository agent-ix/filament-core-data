---
id: TC-2487
title: "Classify admitted pairs and retain refusal evidence"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-007"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "verifies"
---
# TC-2487: Classify admitted pairs and retain refusal evidence

## Description

Designed verification for [FR-007-AC-4](../functional/FR-007-compatibility-and-program-gates.md), [FR-171-AC-2](../functional/FR-171-qualify-the-supported-compiler-generation.md).

## Test Procedure

Evaluate locked pairs for equal/patch, proven additive and a required field or numeric narrowing that is breaking. Substitute one inadmissible operand each time without changing the command route under test.

## Expected Results

Each admitted pair retains the strict report with its expected disposition. Breaking holds and leaves its report available. An inadmissible operand leaves the expected diagnostic and no strict report. Reusing the evidence directory refuses before overwriting it.
