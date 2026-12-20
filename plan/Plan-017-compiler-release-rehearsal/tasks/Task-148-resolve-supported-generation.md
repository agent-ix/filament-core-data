---
id: Task-148
title: "Resolve the supported compiler generation"
type: Task
status: todo
track: Release
priority: P0
relationships:
  - { target: "ix://agent-ix/filament-core-data/FR-170", type: references }
  - { target: "ix://agent-ix/filament-core-data/TC-2480", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2481", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2482", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2483", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2484", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2485", type: verifies }
---
# Resolve the supported compiler generation

## Scope

Share one authoritative launcher snapshot and boundary resolver across the compiler release assessment and the compatibility gate.

## Subtasks

- Resolve the canonical protected branch before entering offline checking phases.
- Validate catalog invariants and stage the initial candidate before the separate catalog proposal.
- Exercise exact initial, adjacent, and historical boundaries in both entry points.

## Deliverables

An independently established support boundary and authority-hold evidence.
