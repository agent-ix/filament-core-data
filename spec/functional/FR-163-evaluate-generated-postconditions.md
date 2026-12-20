---
id: FR-163
title: "Evaluate generated postconditions"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-161"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-162"
    type: "depends_on"
---

# FR-163: Evaluate generated postconditions

## Description

The checked Rust path adapts generated native values to the FSL evaluator.
Application code decides when to check and owns execution of the operation.

When evaluating a postcondition, the runtime SHALL require a separate
complete-singleton attestation for the final observation. A partial final
observation SHALL yield a missing-input non-verdict before launch.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-163-AC-1 | The checked postcondition uses the original capture with final state and successful result, including void. | Test (TC-2455) |
| FR-163-AC-2 | After refuses a discontinuous receiver, unavailable identity, skipped invocation or application failure with a distinct non-verdict. | Test (TC-2456) |
| FR-163-AC-3 | An integer result and its adjacent value above the binary64 exact range remain distinct through the checked route. | Test (TC-2457) |

## Dependencies

FR-161 supplies the verified claim. FR-162 defines the captured pre-state and arguments.
