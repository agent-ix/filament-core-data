---
id: FR-193
title: "Pin the typed export toolchain"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-022"
    type: "implements"
---
# FR-193: Pin the typed export toolchain

## Description

The Java and C# exports run a JDK, a .NET SDK, generator archives and runtime
packages that this repository does not build. Each is named by version and
sha256 in one committed lock.

## Inputs

- `crates/export-toolchain/export-toolchain.lock`
- The operating system and architecture of the host

## Outputs

- A cache directory per artifact, named by its sha256, under
  `${XDG_CACHE_HOME:-$HOME/.cache}/filament-core-data/export-toolchain/`

## Behavior

- The lock SHALL name each artifact with its version, platform, URL and sha256,
  for `darwin-arm64` and `linux-x64`. Any other host SHALL be refused.
- `export-toolchain fetch` SHALL download each artifact of the host platform,
  compare its sha256 with the lock, and place it in the cache only when they
  are equal. An entry SHALL appear in the cache whole or not at all.
- `export-toolchain verify` SHALL refuse an artifact that is missing from the
  cache or whose file does not have the locked sha256.
- `make export-toolchain` SHALL run the fetch.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-193-AC-1 | The lock pins one file of each tool version, by `https` URL and sha256, for both platforms. | Test |
| FR-193-AC-2 | A missing artifact, an altered file and a download with another sha256 are each refused, and no partial cache entry remains. | Test |

## Dependencies

- `curl`, `tar` and `unzip` on the path of the host that fetches.
