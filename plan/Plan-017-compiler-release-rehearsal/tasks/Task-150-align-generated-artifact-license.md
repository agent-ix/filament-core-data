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
  - { target: "ix://agent-ix/filament-core-data/FR-033", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-085", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-086", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-087", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-088", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-090", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-151", type: references }
  - { target: "ix://agent-ix/filament-core-data/NFR-024", type: references }
  - { target: "ix://agent-ix/filament-core-data/NFR-025", type: references }
  - { target: "ix://agent-ix/filament-core-data/NFR-030", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-088-AC-12", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/FR-088-AC-19", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2493", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2494", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2495", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2496", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2497", type: verifies }
---
# Align and qualify generated artifact license and publication guards

## Scope

Use the FR-024 declaration in the existing production and packaging routes.
Prepare the local semantic-core 0.4.6 candidate with matching package version,
TypeSpec base, regenerated schema IDs/references, FR-088 index and declaration
profile. Preserve the exact published 0.4.5 package as a separate frozen
37-document legacy fixture. Keep publication blocked pending a separate owner
decision.

## Subtasks

- Update active emitter declarations and regenerate generated outputs and fixtures.
- Set the candidate package/namespace/index to 0.4.6 and verify all 38 candidate
  schemas and references use that version. Keep the existing 0.4.5 published
  package, its 37 schema bytes and IDs, and its legacy behavior unchanged.
- Retain the exact registry artifact at its verified integrity as the legacy
  fixture; verify it is not confused with the local 0.4.6 candidate or exposed
  under a 0.4.5 URI.
- Validate real native archive metadata and Sysand request, package and read-back behavior.
- Reject old declarations, damaged archives and invalid publication states.

## Deliverables

Consistent 0.4.6 generated declarations/index/profile, the frozen 0.4.5 legacy
fixture, and trace-bound version and rejection tests. No package publication or
public version approval is part of this task.
