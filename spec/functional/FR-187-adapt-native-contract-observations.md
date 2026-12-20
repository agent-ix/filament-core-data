---
id: FR-187
title: "Adapt native contract observations"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-162"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-163"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-186"
    type: "depends_on"
---

# FR-187: Adapt native contract observations

## Description

Native companion calls SHALL adapt observations without evaluating clauses.
The application attests population coverage and owns operation execution.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-187-AC-1 | Invariant uses an explicitly complete current singleton. Before uses a bound capture of complete prior state and typed arguments. After reuses that capture and requires a complete final state of the same receiver and typed completion. | Test (TC-2552) |
| FR-187-AC-2 | Adaptation preserves exact integer values and distinguishes omission, null and values where the native observation provides that evidence. Unsupported shapes and inputs without required observation evidence yield non-verdicts. | Test (TC-2553) |

## Dependencies

FR-162 and FR-163 supply phase observation rules. FR-186 binds the native descriptors.
