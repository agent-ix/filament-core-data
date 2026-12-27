---
id: TC-2619
title: "Publication inspection disclaims full producer verification"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-191"
    type: "verifies"
---
# TC-2619: Publication inspection disclaims full producer verification

## Description

Verify the `module-package inspect-publication` CLI output required by
[FR-191-AC-11](../functional/FR-191-package-and-verify-native-module-declarations.md).

## Test Procedure

Run publication inspection against a digest-bound staged `NativeRelease` with
the exact recorded package and codec assets.

## Expected Results

The command succeeds and states that this metadata inspection does not replace
full producer verification. It also states that package contents were not
installed or executed.
