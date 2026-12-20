---
id: TC-2497
title: "Validate every blocked kernel publication entry"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-090"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-085"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-086"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-088"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/NFR-030"
    type: "verifies"
---
# TC-2497: Validate every blocked kernel publication entry

## Description

Designed verification for [FR-090-AC-19](../functional/FR-090-prove-cross-language-agreement.md), [FR-085-AC-18](../functional/FR-085-generate-the-kernel-typescript-package.md), [FR-086-AC-18](../functional/FR-086-generate-the-kernel-rust-crate.md), [FR-088-AC-15](../functional/FR-088-ship-the-modular-kernel-json-schema.md), [NFR-030-AC-8](../non-functional/NFR-030-non-disruptive-kernel-packaging.md), [NFR-030-AC-9](../non-functional/NFR-030-non-disruptive-kernel-packaging.md).

## Test Procedure

Validate the active four-target record and run the affected package checks. For each package remove its blocked state and separately set it to complete. Replace the historical reference disposition with a live approval. Inspect the generated manifest and schema index guards.

## Expected Results

The valid record names the separate owner decision and keeps quoin#290 historical. Kernel checks report blocked publication. Each mutation is refused, the Rust non-publishable marker and other registry exclusions remain in force, and no publication action or tag push occurs.
