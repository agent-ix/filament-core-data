---
id: FR-188
title: "Report native contract verdict and diagnostic parity"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-164"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-187"
    type: "depends_on"
---

# FR-188: Report native contract verdict and diagnostic parity

## Description

Each companion SHALL expose the same decisive verdicts and non-verdicts
through the shared checked evaluator.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-188-AC-1 | Identical admitted native observations yield equivalent invariant, Before and After decisions, with owner, full clause, operation, phase, source span and available FSL cause. | Test (TC-2560) |
| FR-188-AC-2 | Unsupported languages, skipped or failed operations, missing input, binding or runtime failures, and malformed or mismatched bridge responses cannot yield a verdict. | Test (TC-2561) |

## Dependencies

FR-164 supplies checked outcome classification. FR-187 supplies the native inputs.
