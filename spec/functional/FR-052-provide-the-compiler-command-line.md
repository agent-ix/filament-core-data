---
id: FR-052
title: "Provide the compile, inspect, and diff commands"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-010"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-046"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-047"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-048"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-049"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-050"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-051"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-021"
    type: "constrained_by"
---
# [FR-052] Provide the compile, inspect, and diff commands

## Description

The compiler SHALL expose its contract path through `semantic-compiler` and the
Make build interface. These routes serve package authors, conformance runs and
downstream generators.

## Inputs

- `compile --package <dir> [--entrypoint <file>] [--package-path <dir>]... [--module <dir>]... [--profile <name>] --out <file> [--diagnostics <file>] [--dialect <dialect>] [--limits <file>]`
- Native `compile --dialect spec-bundle --package <bundle root> --module <dir> [--module <dir>]... --out <file> [--diagnostics <file>]`
- `inspect --ir <file> [--json] [--package <dir>]`
- `diff --old <ir> --new <ir> --out <file> [--consumer-policy <file>]... [--consumer-evidence <status>] [--target-result <target>=<disposition>]...`
- A `--limits` file valid against `schema/semantic/v1/compiler-request.schema.json#/properties/limits`

## Outputs

- The `semantic-compiler` executable in `crates/semantic-compiler`.
- `crates/semantic-compiler/src/compile_cli.rs` orchestrates compilation.
- `crates/semantic-compiler/src/inspect.rs` renders the text and JSON inspections.
- `crates/semantic-compiler/src/diff_cli.rs` writes compatibility reports.
- `make compiler-compile`, `make compiler-inspect`, and `make compiler-diff` targets

## Behavior

### The pipeline

- TypeSpec compilation SHALL resolve the package graph (FR-047), canonicalize the resolved package data (FR-048), lower the checked source (FR-045 and FR-046), validate the document (FR-050), and write the outputs in that order.
- If a phase produces a blocking diagnostic, then compilation SHALL stop, report the diagnostics accumulated so far, and leave the output document unwritten.

### The commands

- The compiler SHALL reject the retired `emit-ir` command with a usage error and preserve the committed spike evidence.
- `compile` SHALL write the IR to `--out` only when no diagnostic is blocking.
- `compile` SHALL write each output by creating a sibling temporary file `<path>.tmp` in the same directory and renaming it over the target, so a failed write cannot leave a half-written document; those temporary paths are the only paths the compiler creates beyond the ones the caller named.
- If a compile produces a blocking diagnostic, then `compile` SHALL leave a pre-existing `--out` file byte-unchanged and SHALL create no file at that path where none existed.
- `compile` SHALL write sorted diagnostics as a JSON array to `--diagnostics` when given, and to standard error as one line per diagnostic otherwise.
- `compile` SHALL default `--dialect` to `typespec` and `--profile` to the manifest's single profile.
- Native `compile --dialect spec-bundle` SHALL take a bundle directory as its `--package` and require at least one explicit `--module` root. It SHALL pass repeated module flags in command-line order and report the same byte outputs, refusals, diagnostics and status codes as the [FR-099](./FR-099-provide-the-extraction-frontend-command-line.md) lift. TypeSpec package profile, search-path, entrypoint and limits flags are inapplicable to this route.
- Native `compile --dialect typespec` SHALL accept explicit repeated `--module` roots for a module-backed state machine under FR-046. With no `@stateMachine` application the compiler SHALL produce the existing IR without introducing a construct. If `@stateMachine` names a construct no supplied root declares, compilation SHALL refuse the application at its authored locus.
- If the manifest declares more than one profile and the caller names none, then `compile` SHALL raise `agent-ix.compiler.AMBIGUOUS_PROFILE`.
- `compile` SHALL apply `DEFAULT_LIMITS` where `--limits` is absent, and the file's values where it is present.
- `inspect` SHALL print a deterministic summary — contract version, package identity and version, source dialect and per-kind type counts, followed by one line per type giving identity, kind, and the counts of its fields, constraints, relationships, operations, and clauses — sorted by identity.
- `inspect --json` SHALL print the same record as canonical JSON.
- `inspect` SHALL pass `importedExports` from `--package` where given, and the marker `unknown` otherwise, and SHALL print the suppressions the reader reports.
- If the native compiler cannot resolve the package supplied to `inspect`, then it SHALL report that failure and exit 1.
- `inspect` SHALL report a document's reader diagnostics rather than failing silently on an invalid document.
- `diff` SHALL write the compatibility report to `--out`.
- If the aggregate disposition is `breaking` or `invalid`, then `diff` SHALL exit non-zero.
- A command SHALL exit `0` when it produced no blocking diagnostic and no breaking or invalid aggregate.
- A command SHALL exit `1` when it produced a blocking diagnostic or a breaking or invalid aggregate.
- A command SHALL exit `2` when the caller named an unknown command, an unknown flag, a missing required flag, or an unreadable flag value.
- If the caller names an unknown command or flag, then the CLI SHALL print the usage text.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-052-CON-1 | The former JavaScript module export constraint is retired by PLAT-17. | Maintainability | Inspection |
| FR-052-CON-2 | This requirement SHALL leave `package.json` `exports`, `main`, `module`, `types`, and `files` unchanged; making the compiler a runtime entry point remains issue #11. | Non-disruption | Analysis |
| FR-052-CON-3 | The CLI SHALL read no environment variable to decide behavior; every input is a flag or a file. | Determinism | Static analysis |
| FR-052-CON-4 | The CLI SHALL be the one place that constructs the injected host, passing it down to every module below it. | Security | Static analysis |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-052-AC-2 | `compile` over the fixture package writes a valid `2.0.0` document and exits `0`; running it twice produces identical IR and diagnostic bytes. | Integration |
| FR-052-AC-3 | `compile` over a fixture with a blocking defect exits `1`, leaves a fresh `--out` absent, leaves a pre-existing `--out` byte-unchanged, and writes the sorted diagnostics to `--diagnostics`. | Integration |
| FR-052-AC-6 | A manifest with two profiles and no `--profile` yields `AMBIGUOUS_PROFILE` and exit `1`. | Unit |
| FR-052-AC-7 | `inspect` output is byte-identical across two runs and lists every type sorted by identity with its five node counts. | Snapshot |
| FR-052-AC-8 | `inspect --json` output parses, is canonical, and carries the same values as the text form. | Unit |
| FR-052-AC-9 | `inspect` over an invalid document prints its reader diagnostics and exits `1`; over a valid document with a cross-package relationship and no `--package` it prints the recorded suppression and exits `0`. | Unit |
| FR-052-AC-10 | `diff` writes a schema-valid report, exits `0` for an additive aggregate and `1` for a breaking one, and passes every `--consumer-policy` and `--target-result` through to the classification. | Integration |
| FR-052-AC-11 | An unknown command, an unknown flag, a missing required flag, and an unreadable `--limits` file each exit `2` and print the usage text. | Unit |
| FR-052-AC-12 | Retired with the JavaScript module export surface under PLAT-17. | Inspection |
| FR-052-AC-13 | `package.json` `exports`, `main`, `module`, `types`, and `files` are byte-unchanged from `origin/main`, and no dependency was added. | Analysis |
| FR-052-AC-14 | A compile with every environment variable cleared but `PATH` produces identical output. | Integration |
| FR-052-AC-15 | Compilation runs the declared phases in order and stops at the first blocking phase. `compiler-request.schema.json` has no `lockFingerprint` required or property member and refuses a request carrying it. | Test |
| FR-052-AC-16 | Every path the CLI creates during a fixture compile is a caller-named path or its `.tmp` sibling. | Integration |
| FR-052-AC-17 | Native inspect reports a schema-invalid document with a located diagnostic and exit 1. Unreadable or malformed JSON input reports the named file and exits 2. Successful text and canonical JSON inspections include every diagnostic suppression the reader reports. | Test |
| FR-052-AC-18 | Native `compile --dialect spec-bundle` forwards ordered repeated `--module` flags and preserves the FR-099 output and exit behavior. A missing module or a flag inapplicable to that route is a usage error. | Test |
| FR-052-AC-19 | Native `inspect --package` supplies the resolved graph's exports to admission. A valid package with no imports makes a foreign relationship fail instead of suppressing the check. A refused package reports its path and exits 1. | Test |
| FR-052-AC-20 | Native TypeSpec `compile` admits the checked records-and-scalars package and writes identical normalized IR bytes when the package is relocated and invoked by its relative path outside the repository. An authored empty identity slug reports `UNSLUGGABLE_NAME` at its source span and leaves the output unchanged. | Test |
| FR-052-AC-21 | Invoking native `emit-ir` exits 2 and writes no output. The committed `spikes/typespec-feasibility/generated/custom/semantic-ir.json` remains readable as the frozen 1.0 prototype artifact. | Test |
| FR-052-AC-22 | Public TypeSpec and spec-bundle compilation with the same released state-machine module emit identical normalized used `constructs` entries, including `kind`, `moduleVersion` and the complete declaration. Both entries reflect a valid test variation that changes the module version and stops selecting `min_operations`. Omitting the required module or selecting a different kind refuses at the decorator. An undecorated package compiled without module roots retains its previous IR. | Test (TC-2392) |

## PLAT-1205 retirement

`FR-052-AC-4` and `FR-052-AC-5` are retired with `--lock`, `--write-lock`, and digest-keyed lock verification. A package graph is resolved and canonicalized in memory; Cargo.lock remains the repository dependency lock.

`FR-052-AC-1` is retired with the feasibility prototype command under PLAT-17.

## Dependencies

- **Upstream**: [FR-045](./FR-045-define-the-frontend-seam.md), [FR-046](./FR-046-lower-typespec-to-contract-ir.md), [FR-047](./FR-047-resolve-the-package-graph.md), [FR-048](./FR-048-build-and-verify-the-lock-and-fingerprint.md), [FR-049](./FR-049-emit-stable-source-located-diagnostics.md), [FR-050](./FR-050-validate-and-normalize-the-emitted-ir.md), [FR-051](./FR-051-diff-and-evolve-the-semantic-ir.md)
- **Downstream**: issues #21, #22, #23, #11
- **Constrained by**: [NFR-021](../non-functional/NFR-021-non-disruptive-compiler-core.md)
