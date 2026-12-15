---
id: Task-146
title: "Qualify the installed candidate and native archives"
type: Task
status: todo
track: Release
priority: P0
relationships:
  - { target: "ix://agent-ix/filament-core-data/Task-145", type: depends_on }
  - { target: "ix://agent-ix/filament-core-data/FR-158", type: references }
  - { target: "ix://agent-ix/filament-core-data/TC-1423", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-1425", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2442", type: verifies }
---
# Qualify the installed candidate and native archives

## Scope

Use the installed candidate for compiler-bearing corpus adapters and native
package generation. Verify the packages in separate consumer environments.

## Subtasks

- Verify that the registry commands bind to the installed compiler.
- Package and install the crate, npm tarball and wheel. Run each admission and refusal.
- Record resolved dependency versions and test package reproducibility.

## Deliverables

Differential results, package install logs and the dependency inventory.

## Notes

The independent oracle and its expected outcomes remain unchanged.
