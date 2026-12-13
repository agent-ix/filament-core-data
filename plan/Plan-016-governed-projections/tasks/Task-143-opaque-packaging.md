---
id: Task-143
title: "Validate one-way SysML project archives"
type: Task
status: todo
track: D
priority: P1
relationships:
  - { target: "ix://agent-ix/filament-core-data/Task-140", type: depends_on }
  - { target: "ix://agent-ix/filament-core-data/FR-151", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-138", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-151-AC-9", type: verifies }
---
# Task-143: Validate one-way SysML project archives

## Scope

Consume successful SysML output without reimporting semantics. Stage a clean project whose identity comes from the selected package.

## Subtasks

- [ ] Use pinned Sysand to initialize the project, include the exact emitted members and build the archive. Inspect metadata, member paths and checksums before acceptance.
- [ ] Read back locally in a fresh directory with dependencies and indexes disabled. Compare the complete member set and bytes. Retain all declared source losses.

## Deliverables

A local archive path, native read-back test, stale metadata refusals and evidence that no semantic import was added.

## Notes

The textual emitter remains the only owner of notation. Never retrieve dependencies or publish an archive.
