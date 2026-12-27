---
id: TC-2606
title: "Stage locked Biome and refuse untrusted links"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-190"
    type: "verifies"
---
# TC-2606: Stage locked Biome and refuse untrusted links

## Description

Verify the locked pnpm package layout and symlink boundary required by
[FR-190-AC-17](../functional/FR-190-distribute-the-semantic-compiler-to-module-authors.md).

## Test Procedure

Use the archived candidate source with its locked pnpm dependencies. Confirm the
platform-specific Biome package link created by pnpm resolves to the executable
inside the archive's installed dependency tree. Stage the release bundle,
confirm the bundled Biome executable is a regular file, then make the extracted
source archive and installed pnpm tree unavailable and run the bundled
executable. Repeat staging with the Biome link resolving outside the extracted
source archive, and with an unrelated bundle input replaced by a symlink.

## Expected Results

Staging succeeds for the normal locked pnpm layout. The bundled Biome path is a
regular file and runs when neither the source archive nor its installed pnpm
tree is available. Staging refuses both altered cases and does not follow the
unrelated symlink. The acceptance is limited to the locked platform Biome
package link; all other bundle inputs retain the regular-file requirement.
