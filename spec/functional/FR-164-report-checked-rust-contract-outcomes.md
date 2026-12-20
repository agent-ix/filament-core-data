---
id: FR-164
title: "Report checked Rust contract outcomes"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-161"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-162"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-163"
    type: "depends_on"
---

# FR-164: Report checked Rust contract outcomes

## Description

The checked Rust path adapts generated native values to the FSL evaluator.
Application code decides when to check and owns execution of the operation.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-164-AC-1 | A missing or mistyped input produces a non-verdict with its clause locus and available FSL cause. | Test (TC-2458) |
| FR-164-AC-2 | A verdict requires a matching, active, completed, decisive item in a consistent successful or violating FSL outcome. | Test (TC-2459) |

## Dependencies

FR-161 supplies claim identity. FR-162 and FR-163 supply phase-specific invocation inputs.
