---
id: TC-2499
title: "Admit the indexed declaration profile"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-088"
    type: "verifies"
---
# TC-2499: Admit the indexed declaration profile

## Description

Verify the generic admission and index-specific checks in
[FR-088-AC-18](../functional/FR-088-ship-the-modular-kernel-json-schema.md).

## Test Procedure

Stage the approved companion from a new candidate archive. Repeat the checker
with the profile absent, then with a malformed profile. Use an otherwise
schema-valid profile and change only `unknownPolicy` to `preserve` or `surface`.
In separate schema-valid controls, change one scoped option at a time. Use a
different media type, a different discriminator, a different canonicalization
mode, and a different index path or package version. Hold the source and index
fixed. Establish generic admission for each schema-valid negative before
checking scoped validation.

## Expected Results

The approved profile admits with the specified authority and no allowed
omissions. The absent and malformed profiles hold at admission. Each
schema-valid negative holds at its altered policy or option. Each refusal
identifies the affected input and withholds a passing observation.
