---
id: Task-141
title: "Qualify the official schema and wire emitters"
type: Task
status: todo
track: B
priority: P1
relationships:
  - { target: "ix://agent-ix/filament-core-data/Task-140", type: depends_on }
  - { target: "ix://agent-ix/filament-core-data/FR-151", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-151-AC-3", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/FR-151-AC-4", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/FR-151-AC-5", type: verifies }
---
# Task-141: Qualify the official schema and wire emitters

## Scope

Invoke the locked TypeSpec compiler and official emitters on the selected source. Preserve raw bytes while validating a separate working set.

## Subtasks

- [ ] Compare raw output to independent direct emission. Apply the RecordString alias only to the two pinned schema bases and record the workaround owner, issue, regression and expiry.
- [ ] Parse wire descriptors, compare previous and current numbers, presence and types, and require cumulative name and number reservations. Reuse the existing compatibility checks.

## Deliverables

Executable official projections, alias and descriptor tests, and evidence for each tool pin.

## Notes

The feasibility experiment supplies a fixture and regression, never the production entry point. Leave the existing JSON Schema IR target intact.
