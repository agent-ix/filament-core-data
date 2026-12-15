---
id: Task-145
title: "Stage and install the compiler from an isolated archive"
type: Task
status: todo
track: Release
priority: P0
relationships:
  - { target: "ix://agent-ix/filament-core-data/FR-158", type: references }
  - { target: "ix://agent-ix/filament-core-data/TC-1422", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2440", type: verifies }
---
# Stage and install the compiler from an isolated archive

## Scope

Stage both revisions and retain their individual subjects. Build and exercise
the candidate through the extracted tree under the locked toolchain.

## Subtasks

- Exercise archive substitution and the retired-version admissions.
- Compare repeated archive staging and keep the resolved inputs.

## Deliverables

Local compiler artifacts and their build, digest and IR admission records.

## Notes

The earlier compiler serves the local rollback exercise under IR 2.0.0.
