---
id: NFR-032
title: "Non-disruptive extraction frontend"
type: NFR
quality_attribute: maintainability
relationships:
  - target: "ix://agent-ix/filament-core-data/US-015"
    type: "constrains"
  - target: "ix://agent-ix/filament-core-data/FR-095"
    type: "constrains"
  - target: "ix://agent-ix/filament-core-data/FR-096"
    type: "constrains"
  - target: "ix://agent-ix/filament-core-data/FR-098"
    type: "constrains"
  - target: "ix://agent-ix/filament-core-data/FR-099"
    type: "constrains"
  - target: "ix://agent-ix/filament-core-data/NFR-021"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-023"
    type: "depends_on"
---
# [NFR-032] Non-disruptive extraction frontend

## Statement

The extraction frontend SHALL land as one new workspace crate without changing
the TypeSpec frontend, the archetype packages, the independent Rust reader, a
published schema or fixture, the conformance corpus, a downstream consumer, or
any corpus repository it reads, and without publishing anything, so that a
defect found later can be backed out by reverting this work alone and so that
the crates whose agreement is evidence remain independent of it.

## Scope

- The permitted and prohibited paths guide review of the original extraction
  frontend change under [NFR-043](./NFR-043-retire-the-per-ticket-changed-path-gates.md).
- Permitted paths: `crates/extraction-frontend/**`, including the synthetic
  module fixtures under `crates/extraction-frontend/fixtures/modules/**`; the
  `members` line of the root `Cargo.toml` and the `Cargo.lock` entries that
  line adds, resolved under `cargo --locked` so that no other member's
  entry moves (NFR-033); one `extraction-frontend` block in the root
  `Makefile`; additive rows in the root `THIRD-PARTY-NOTICES.md` for exactly
  the crates this change adds to `Cargo.lock` — a row per newly locked package
  version, no line of the register removed or changed, no row for a crate the
  lock does not carry (CR-036-8); exactly one repository-root script,
  `scripts/extraction-frontend-harness.mjs` — the rest of the root `scripts/`
  stays prohibited
  (CR-036-8); the `spec-bundle` and `reason` members of
  each case in `test/fixtures/compiler/shared/cases.json` and its top-level
  `$comment`, whose sentence reserved the column for this ticket (FR-045) and
  is rewritten to say the column is filled,
  `test/fixtures/compiler/shared/spec-bundle/**`, and the new shared case
  `test/fixtures/compiler/shared/typespec/records-and-scalars/**` beside its
  `spec-bundle/records-and-scalars/**` twin, authored in both dialects for
  FR-098's structural parity;
  `docs/semantic-data-system/extraction-frontend-diagnostics.md`; and this
  ticket's own artifacts under `spec/**`, `plan/**`, and `reviews/**`.
- Prohibited paths, meaning this change changes no byte of them (reading them,
  and running a program under them, remain permitted and are how the FR-098
  parity evidence is produced): `src/compiler/**` — including the
  `spec-bundle` seam `src/compiler/frontend/spec-bundle/frontend.mjs`, which
  keeps returning `FRONTEND_NOT_IMPLEMENTED` until filament-core-data#86 wires
  the Rust binary into it — `packages/**`, `crates/semantic-ir/**`,
  `crates/conformance-adapter/**`, `crates/consumer-compile-time/**`,
  `crates/consumer-runtime/**`, `schema/**`, the repository-root `fixtures/**`,
  `conformance/**`, `spikes/**`, `package.json`, `pnpm-lock.yaml`,
  `rust-toolchain.toml`, the `rust-version` key of the root `Cargo.toml`,
  `.github/**`, `agent_ix_core_data/**`, the repository-root `tests/**`, every
  `test/*.test.ts`, the repository-root `scripts/**` other than
  `scripts/extraction-frontend-harness.mjs`, and every path of every other
  repository —
  `docs-service` and `quire-rs` are read-only. The `fixtures/**` and
  `tests/**` globs are anchored at the repository root and do not match
  `crates/extraction-frontend/fixtures/` or `crates/extraction-frontend/tests/`.
- `crates/semantic-ir/**` is prohibited for edits and permitted as a
  dependency: this crate depends on `agent-ix-semantic-ir` by `path` at run
  time (FR-097), and the reverse edge — from `crates/semantic-ir` or
  `crates/conformance-adapter` to this crate — is what the metric below
  forbids.

## Rationale

Two of the prohibited paths carry more than the usual non-disruption argument.
`crates/semantic-ir` is the independent Rust reader of FR-059. It has no runtime
dependencies and uses a compile-time trace annotation macro. Its agreement
with the issue #20 oracle is *evidence*
precisely because nothing it reads is shared with the thing it judges. A
dependency from that crate to this one — or a shared module extracted from
both — would turn the evidence into a shared implementation and prove nothing.
This crate may depend on the reader — it does, by `path`, for validation and
canonical bytes — but the reader may never depend on this crate, and this
change edits no byte of it. `src/compiler/frontend/typespec/**` is the other frontend; FR-098's
parity criterion is only a criterion while the two frontends share nothing but
the IR they emit.

The corpus repositories are prohibited for a reason this ticket measured. The
Phase 0 gate found that the live `docs-service` FR-006 predates the
typed-table contract and lifts to nothing, and that no `object: entity`
artifact anywhere under the authoring host's checkouts is yet in the typed form.
The temptation to "fix the fixture" is exactly the corpus migration the program
has deferred (filament-contract-ir#52); the fixture this ticket lifts is the
provenance-tracked re-authoring `quire-rs` vendors, and every test run ends with
`git status --porcelain` empty in every repository it read.

No publication follows from the issue #21 safety gate, which has not moved:
every crate manifest this work produces carries `publish = false`, and no step
contacts a registry. No consumer is migrated because a domain package is a
build-time derivation of a spec bundle, not a replacement for it; the day a
consumer reads a generated domain package instead of its own model is a
migration ticket, not this one.

## Measurement and Evaluation

| Metric | Target | Threshold | Method |
|---|---|---|---|
| Dependencies from `crates/semantic-ir` or `crates/conformance-adapter` to `crates/extraction-frontend` | 0 | 0 | `cargo metadata` inspection |
| Third-party crates in the workspace `Cargo.lock` without a row in the root `THIRD-PARTY-NOTICES.md` | 0 | 0 | `test/rust-backend.test.ts` TC-742 (NFR-023-AC-7) |
| Changes to the published package surface | 0 | 0 | Manifest and release inspection |
| Files in any corpus repository changed or created by a test run | 0 | 0 | `git status --porcelain` in each after every run |
| Crates published by this work | 0 | 0 | Registry inspection and command inspection |
| Crate manifests without `publish = false` | 0 | 0 | Manifest inspection |
| Downstream repositories changed | 0 | 0 | Inspection |
| Regressions in pre-existing behavior affected by extraction | 0 | 0 | Focused regression tests |
| Test cases failing after an isolated revert of the extraction frontend when a reviewer requests a rehearsal | 0 | 0 | Restore rehearsal |
| Added manifests without `AGPL-3.0-or-later` | 0 | 0 | Licence inspection |

## Verification

Use `cargo metadata` to verify the dependency edges in TC-1311. Confirm that
TC-742 covers locked third-party crates in the notices register. Use TC-1314 to
verify fixture directories stay clean after the crate suite. Inspect manifests
for `publish = false` and the required licence, and inspect package metadata
and release state for unchanged public surface and zero publications. Check
corpus and consumer repositories for changes. Run focused regression tests for
affected pre-existing behavior. A reviewer may request an isolated
revert rehearsal to verify rollback.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| NFR-032-AC-2 | `cargo metadata` shows no dependency edge from `agent-ix-semantic-ir` or `agent-ix-conformance-adapter` to the extraction frontend crate. The frontend declares and resolves `agent-ix-semantic-ir` as its sole production path dependency. Its sole dev path dependency is `agent-ix-semantic-schema` for the relationship carrier tests, and it resolves only as a dev edge. | Test (TC-1311) |
| NFR-032-AC-5 | After the full crate suite runs, `git status --porcelain` is empty in this repository's fixture directories. | Test (TC-1314) |

## Dependencies

- **Upstream**: [NFR-021](./NFR-021-non-disruptive-compiler-core.md), [NFR-023](./NFR-023-non-disruptive-rust-backend.md), [NFR-016](./NFR-016-isolated-conformance-corpus.md)
- **Downstream**: [FR-095](../functional/FR-095-mint-package-identity-and-provenance.md), [FR-098](../functional/FR-098-prove-fixture-goldens-and-cross-frontend-parity.md), [FR-099](../functional/FR-099-provide-the-extraction-frontend-command-line.md), issue #37
