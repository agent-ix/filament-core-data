---
id: FR-161
title: "Bind Rust contracts to reviewed FSL"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-159"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-160"
    type: "depends_on"
---

# FR-161: Bind Rust contracts to reviewed FSL

## Description

The checked Rust path adapts generated native values to the FSL evaluator.
Application code decides when to check and owns execution of the operation.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-161-AC-1 | Checked claim selection rejects mismatched package, owner, operation or phase before evaluation. | Test (TC-2449) |
| FR-161-AC-2 | The reviewed binding rejects a mismatch in either revision or in the packaged content. | Test (TC-2450) |
| FR-161-AC-3 | A same-version Core Data clause or signature change produces a stale content-ID failure before launch. | Test (TC-2451) |

## Dependencies

FR-159 supplies the qualified FSL route. FR-160 supplies the generated descriptor.
