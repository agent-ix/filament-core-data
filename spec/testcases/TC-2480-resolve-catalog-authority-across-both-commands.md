---
id: TC-2480
title: "Resolve catalog authority across both commands"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-170"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-158"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-090"
    type: "verifies"
---
# TC-2480: Resolve catalog authority across both commands

## Description

Designed verification for [FR-170-AC-1](../functional/FR-170-resolve-the-supported-compiler-generation.md), [FR-170-CON-2](../functional/FR-170-resolve-the-supported-compiler-generation.md), [FR-158-AC-1](../functional/FR-158-rehearse-the-semantic-compiler-release.md), [FR-090-AC-21](../functional/FR-090-prove-cross-language-agreement.md).

## Test Procedure

Run the local rehearsal and compatibility gate with a fixture canonical branch and the same reviewed candidate. Observe the trusted launcher's resolution. Deny network access to the parity child and access to the original checkout to the extracted compiler. Put a different catalog in the candidate tree.

## Expected Results

Both commands record the canonical commit and select the same exact staged pair. The extracted compiler and parity child finish their local checks under isolation. The candidate catalog does not affect either assessment.
