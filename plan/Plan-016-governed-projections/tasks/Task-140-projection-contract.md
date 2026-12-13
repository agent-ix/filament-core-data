---
id: Task-140
title: "Bind projections to source packages"
type: Task
status: todo
track: A
priority: P1
relationships:
  - { target: "ix://agent-ix/filament-core-data/FR-151", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-151-AC-1", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/FR-151-AC-2", type: verifies }
---
# Task-140: Bind projections to source packages

## Scope

Resolve the named source export, consuming boundary, mapping, profile and compatibility fixture in the Rust semantic compiler.

## Subtasks

- [ ] Reject missing and inconsistent inputs before invoking a tool. Bind the source digest and allowed omissions to the resolved identities.
- [ ] Stage files away from the destination. Keep exact input provenance, actual loss and validation diagnostics in a separate projection manifest.

## Deliverables

A projection request, manifest round trip and admission tests.

## Notes

Keep the existing generated-target manifest stable. A format never grants source authority.
