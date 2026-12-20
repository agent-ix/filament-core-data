---
id: FR-185
title: "Generate opt-in native contract companions"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-160"
    type: "depends_on"
---

# FR-185: Generate opt-in native contract companions

## Description

The compiler SHALL emit separately importable typed contract companions on request
for Rust, TypeScript, Pydantic v2 and validating dataclasses.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-185-AC-1 | The native generation option lists companion artifacts in the manifest. Model-only generation and imports require no evaluator and optional calls retain the unenforced advisory. | Test (TC-2540) |
| FR-185-AC-2 | Each companion uses native receiver, argument and return types and their emitted names. A collision or missing native mapping is a located generation refusal. | Test (TC-2541) |

## Dependencies

FR-160 supplies the Rust generation path and independent model requirement.
