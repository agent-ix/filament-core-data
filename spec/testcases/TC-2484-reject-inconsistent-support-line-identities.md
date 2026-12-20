---
id: TC-2484
title: "Reject inconsistent support-line identities"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-170"
    type: "verifies"
---
# TC-2484: Reject inconsistent support-line identities

## Description

Designed verification for [FR-170-AC-2](../functional/FR-170-resolve-the-supported-compiler-generation.md), [FR-170-AC-4](../functional/FR-170-resolve-the-supported-compiler-generation.md).

## Test Procedure

Begin with a valid, current branch fixture. Create one changed catalog per case: duplicate release ID, duplicate subjects under another ID, target already qualified, or first qualified ID different from the initial ID. Run both routes for the otherwise matching target.

## Expected Results

An invalid-catalog hold names the contradictory identity or ordering condition before any pair is selected or structural diff is credited.
