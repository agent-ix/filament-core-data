---
id: Plan-016
title: "Governed representation projections"
type: Plan
status: active
relationships:
  - { target: "ix://agent-ix/filament-core-data/FR-151", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-138", type: references }
---
# Implementation Plan: Governed representation projections

## Requirements Summary

[PLAT-256](https://linear.app/agent-ix/issue/PLAT-256) delivers
[validated representations](../../spec/functional/FR-151-validate-governed-representation-projections.md)
for one named boundary at a time. The Rust compiler owns admission, diagnostics,
provenance and local output. The [SysML target](../../spec/functional/FR-138-emit-the-sysml-v2-textual-target.md)
owns notation. The packager treats its bytes as opaque. No consumer migration,
legacy package restoration, publishing or storage adoption is included.

## Dependency Graph

One admission and staging contract precedes three independent format tracks.
They converge on safe output replacement. The official emitter track has the
largest dependency surface and determines the expected critical path.

### Tools and dependencies

Use the root lock for TypeSpec compiler and JSON Schema 1.15.0, Protobuf
and versioning 0.85.0, AJV 8.20.0 with ajv-formats 3.0.1, protobufjs 8.8.0
and Apache Arrow 21.2.0. Invoke tools on local inputs only. Retain the
[alias evidence](https://linear.app/agent-ix/issue/PLAT-246) for the affected
bundle. Use the existing Quire parser for mapped Markdown. Qualify a pinned
Avro codec against supplied writer and reader fixtures. Review license,
lockfile and attribution before adopting any new dependency.

For macOS arm64, obtain the MIT OR Apache-2.0
[Sysand 0.2.1 release](https://github.com/sensmetry/sysand/releases/tag/v0.2.1)
with `gh release download v0.2.1 -R sensmetry/sysand --pattern sysand-macos-arm64.tar.gz`
in a private tools directory. Before extraction compare `shasum -a 256` to
`4e71a4e09841d2b01deec89eb5959010bfab6840570e06b9762b7c220f371090`.
Extract the executable locally and check `sysand --version`. Other platforms
require the corresponding verified asset of the same release. For the
[project metadata](https://docs.sysand.com/client/reference/metadata/),
use `init` with the selected publisher, name, version and license. Include
the license text and the emitted member set. Run `include`, `build` and
`clone --no-config --no-index --no-deps --path <archive> --target <empty-directory>`
with configuration discovery disabled throughout.

## Quality Gates

1. Reject unresolved identities and conflicting loss policy before tools run.
2. Verify each real format using an independent parser or native tool. Treat
   unavailable pins as explicit failures to qualify that path.
3. Compare every file and digest before promoting staged output. Preserve a
   previously valid destination on all refusals. Check criterion tags with
   `quire matrix` and run only the affected test filters under ix-build.

The highest risks are silent corruption, descriptor breakage and stale archive
metadata. Compare parsed results to source identities and prior versions, then
reject the entire proposed set on a mismatch. Medium risks include graph
cycles, ambiguous document loci and unavailable tools. Distinguish a back edge
from a shared descendant, reject ambiguity, and never substitute another tool.

## Execution Tracks

| Track | Work | Prerequisite |
|---|---|---|
| A | [Task-140](./tasks/Task-140-projection-contract.md) establishes the shared request and manifest. | Existing package and profile contracts |
| B | [Task-141](./tasks/Task-141-official-emitters.md) verifies official emission. | A |
| C | [Task-142](./tasks/Task-142-mapped-projections.md) checks the remaining mappings. | A |
| D | [Task-143](./tasks/Task-143-opaque-packaging.md) validates project archives. | A and successful SysML emission |
| E | [Task-144](./tasks/Task-144-publication-boundary.md) checks the integrated result. | B, C and D |

## Test Plan

Write the focused regression before each implementation change and bind it to
the listed criterion. The computed matrix is authoritative for actual coverage.

| Criterion | Positive control | Failure or edge case |
|---|---|---|
| FR-151-AC-1 | Project a package, independently recompute fingerprints and digests, change source and compare again. | Omit boundary or fixture, select an unknown export, or mismatch mapping. |
| FR-151-AC-2 | Record permitted omissions and provenance. | Reject undeclared loss, false losslessness and canonical claims. |
| FR-151-AC-3 | Compare official bytes with direct emission for both formats. | Omit any workaround field or change a pin. |
| FR-151-AC-4 | Resolve both exact aliases and validate the shared golden. | Invalid payload, absent helper, collision and third namespace. |
| FR-151-AC-5 | Parse the descriptor after reorder and compatible addition. | Renumber, change type, drop reservations, reuse historical names or numbers. |
| FR-151-AC-6 | Read Arrow metadata and allow a shared acyclic reference. | Reject direct and indirect cycles in all four paths and refuse unavailable writers. |
| FR-151-AC-7 | Resolve frontmatter, prose, headings, columns and relationships. | Detect absent and ambiguous required loci. |
| FR-151-AC-8 | Encode and decode through compatible supplied schemas. | Refuse incompatible reader and check retired exports remain absent. |
| FR-151-AC-9 | Read back the domain fixture archive, both metadata files, indexed members, bytes, checksums and losses. Inspect one-way authority under FR-138-AC-7. | Reject stale identity, stale checksums, extra or missing members, failed text emission and failed native read. |
| FR-151-AC-10 | Replace valid local output with a verified set. | Wrong pin, missing tool, parse failure and invalid descriptor leave the original bytes untouched. |
