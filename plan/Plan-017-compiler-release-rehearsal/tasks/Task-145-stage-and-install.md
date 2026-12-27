---
id: Task-145
title: "Stage and install the compiler from an isolated archive"
type: Task
status: todo
track: Release
priority: P0
relationships:
  - { target: "ix://agent-ix/filament-core-data/Task-150", type: depends_on }
  - { target: "ix://agent-ix/filament-core-data/FR-158", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-088", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-190", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-158-AC-10", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/FR-190-AC-18", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/FR-190-AC-17", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-1422", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2440", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2606", type: verifies }
---
# Stage and install the compiler from an isolated archive

## Scope

Stage both revisions and retain their individual subjects. Build and exercise
the candidate through the extracted tree under the locked toolchain. For the
Linux x86-64 bundle, consume Task-150's 0.4.6 candidate schemas and the frozen
0.4.5 legacy set through the existing versioned asset/URI registry. Preserve
the locked pnpm Biome package link while staging the executable as an in-bundle
regular file.

## Subtasks

- Exercise archive substitution and the retired-version admissions.
- Compare repeated archive staging and keep the resolved inputs.
- Resolve semantic-core schema references by full versioned URI. Exercise all
  candidate 0.4.6 documents, frozen published 0.4.5 documents and offline
  references; accept `NotEnumValuesConstraint.json` at 0.4.6, refuse it at
  0.4.5, and keep an existing 0.4.5 module declaration working.
- Verify the copied Biome executable runs after the extracted source archive and
  its installed pnpm tree are unavailable; refuse an out-of-archive Biome link
  and an unrelated symlink input.
- Add Vitest's `--no-color` option to the archived TC-298 invocation and update
  the strict technical-log command binding and unit fixture. Under inherited
  color forcing, require one plain-text passing file and selected test while
  preserving absent, failed, duplicated and malformed-summary refusals.

## Deliverables

Local compiler artifacts and their build, digest and IR admission records;
versioned-reader and compatibility-summary regressions; and the Biome staging
observation for FR-190-AC-17 / TC-2606.

## Notes

The earlier compiler serves the local rollback exercise under IR 2.0.0. The
0.4.6 schema package is an unpublished candidate; the 0.4.5 package remains an
immutable legacy set. Run focused checks before the full Linux archive stage.
