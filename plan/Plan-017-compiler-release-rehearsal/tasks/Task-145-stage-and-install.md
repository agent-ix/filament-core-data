---
id: Task-145
title: "Stage and install the compiler from an isolated archive"
type: Task
status: todo
track: Release
priority: P0
relationships:
  - { target: "ix://agent-ix/filament-core-data/FR-158", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-190", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-190-AC-17", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-1422", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2440", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2606", type: verifies }
---
# Stage and install the compiler from an isolated archive

## Scope

Stage both revisions and retain their individual subjects. Build and exercise
the candidate through the extracted tree under the locked toolchain. For the
Linux x86-64 bundle, preserve the locked pnpm Biome package link while staging
the executable as an in-bundle regular file.

## Subtasks

- Exercise archive substitution and the retired-version admissions.
- Compare repeated archive staging and keep the resolved inputs.
- Verify the copied Biome executable runs after the extracted source archive and
  its installed pnpm tree are unavailable; refuse an out-of-archive Biome link
  and an unrelated symlink input.

## Deliverables

Local compiler artifacts and their build, digest and IR admission records, plus
the Biome staging regression observation for FR-190-AC-17 / TC-2606.

## Notes

The earlier compiler serves the local rollback exercise under IR 2.0.0.
