---
id: TC-2481
title: "Hold for unavailable or substituted catalog authority"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-170"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-158"
    type: "verifies"
---
# TC-2481: Hold for unavailable or substituted catalog authority

## Description

Designed verification for [FR-170-AC-2](../functional/FR-170-resolve-the-supported-compiler-generation.md), [FR-170-CON-1](../functional/FR-170-resolve-the-supported-compiler-generation.md), [FR-158-AC-7](../functional/FR-158-rehearse-the-semantic-compiler-release.md).

## Test Procedure

Start with the authorized fixture used by TC-2480. In separate runs make the authoritative ref unavailable, provide a stale snapshot, substitute a different catalog at the staged path, and submit a consistent record whose real artifacts are absent from the canonical catalog.

## Expected Results

Both routes retain available local observations and report the authority hold with its reason. No supplied ref, catalog or record overrides authority. The rehearsal's publication result is held.
