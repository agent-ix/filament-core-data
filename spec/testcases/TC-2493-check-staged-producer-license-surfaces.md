---
id: TC-2493
title: "Check staged producer license surfaces"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-024"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-056"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-065"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-085"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-086"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/NFR-024"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/NFR-025"
    type: "verifies"
---
# TC-2493: Check staged producer license surfaces

## Description

Designed verification for [FR-024-AC-9](../functional/FR-024-define-compilation-and-generated-target-contracts.md), [FR-056-AC-2](../functional/FR-056-emit-the-generated-rust-crate.md), [FR-065-AC-2](../functional/FR-065-generate-the-esm-package-and-export-surface.md), [FR-065-AC-10](../functional/FR-065-generate-the-esm-package-and-export-surface.md), [FR-085-AC-4](../functional/FR-085-generate-the-kernel-typescript-package.md), [FR-085-AC-11](../functional/FR-085-generate-the-kernel-typescript-package.md), [FR-086-AC-11](../functional/FR-086-generate-the-kernel-rust-crate.md), [NFR-024-AC-10](../non-functional/NFR-024-portable-deterministic-generated-typescript.md), [NFR-025-AC-9](../non-functional/NFR-025-non-disruptive-typescript-backend.md).

## Test Procedure

Generate through the active targets and inspect the emitted source and the actual staged Rust crate, npm and Python wheel. Read the installed manifest and core metadata, license artifacts, Python profile notices and JSON Schema index. For negative controls independently replace a declaration or included first-party license byte.

## Expected Results

Each required declaration matches the selected FR-024 target contract expression across the specified surfaces. The included first-party license bytes and third-party license terms and attribution are verified. Every substituted declaration or altered license subject is refused.
