---
id: FR-162
title: "Evaluate generated invariants and preconditions"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-161"
    type: "depends_on"
---

# FR-162: Evaluate generated invariants and preconditions

## Description

The checked Rust path adapts generated native values to the FSL evaluator.
Application code decides when to check and owns execution of the operation.

To evaluate a singleton snapshot, the caller SHALL attest that the selected
receiver is the only member of the population at that observation. A partial
receiver observation SHALL yield a missing-input non-verdict before launch.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-162-AC-1 | A typed current snapshot produces the selected invariant verdict through FSL. | Test (TC-2452) |
| FR-162-AC-2 | The precondition accepts only the captured receiver, prior state and arguments. | Test (TC-2453) |
| FR-162-AC-3 | The projection retains exact supported values and refuses unsupported presence shapes before launch. | Test (TC-2454) |

## Dependencies

FR-161 supplies the verified claim. The pinned FSL driver owns snapshot and invocation admission.
