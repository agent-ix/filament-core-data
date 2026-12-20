---
id: Task-150
title: "Align and qualify generated artifact license and publication guards"
type: Task
status: todo
track: Release
priority: P0
relationships:
  - { target: "ix://agent-ix/filament-core-data/FR-024", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-056", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-065", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-081", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-085", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-086", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-087", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-088", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-090", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-151", type: references }
  - { target: "ix://agent-ix/filament-core-data/NFR-024", type: references }
  - { target: "ix://agent-ix/filament-core-data/NFR-025", type: references }
  - { target: "ix://agent-ix/filament-core-data/NFR-030", type: references }
  - { target: "ix://agent-ix/filament-core-data/TC-2493", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2494", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2495", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2496", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2497", type: verifies }
---
# Align and qualify generated artifact license and publication guards

## Scope

Use the FR-024 declaration in the existing production and packaging routes. Keep the kernel publication record blocked pending a separate owner decision.

## Subtasks

- Update active emitter declarations and regenerate generated outputs and fixtures.
- Validate real native archive metadata and Sysand request, package and read-back behavior.
- Reject old declarations, damaged archives and invalid publication states.

## Deliverables

Consistent generated declarations and trace-bound rejection tests.
