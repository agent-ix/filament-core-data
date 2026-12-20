---
id: TC-2495
title: "Qualify the Sysand license through the native archive"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-151"
    type: "verifies"
---
# TC-2495: Qualify the Sysand license through the native archive

## Description

Designed verification for [FR-151-AC-9](../functional/FR-151-validate-governed-representation-projections.md), [FR-151-AC-10](../functional/FR-151-validate-governed-representation-projections.md), [FR-151-AC-11](../functional/FR-151-validate-governed-representation-projections.md).

## Test Procedure

Run a conforming SysML archive request through the configured Sysand init, build and clone commands and inspect the cloned project. Repeat with an unavailable or wrong-version tool.

## Expected Results

The valid run recovers the accepted project expression, exact license member and repository license bytes, named model members, checksums and bytes. Tool mismatch returns unavailable and leaves any prior archive intact.
