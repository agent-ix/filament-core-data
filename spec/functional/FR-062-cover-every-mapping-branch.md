---
id: FR-062
title: "Cover every mapping branch with property and mutation tests"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-011"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-054"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-058"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-059"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-022"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-023"
    type: "constrained_by"
---
# FR-062: Cover every mapping branch with property and mutation tests

## Description

The Rust backend SHALL carry a fixed outcome table that reaches every row of its
mapping table and every code of its diagnostics register, seeded property tests
over generated inputs, and a native mutation run over its emitted source and the
published data it reads, so that a green suite means the mapping was tested
rather than that the tests were written around it.

## Inputs

- The mapping table of
  [FR-054](./FR-054-map-the-semantic-ir-to-rust-serde-declarations.md),
  `crates/semantic-compiler/data/rust-serde/mapping-table.json`, and the
  diagnostic registry of
  [FR-058](./FR-058-refuse-unsupported-constructs-with-stable-diagnostics.md),
  `crates/semantic-compiler/data/rust-serde/diagnostics.json`
- The corpus bases `conformance/bases/*.json` and the contract `2.0.0`
  constructs fixture `fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json`
- `conformance/thresholds.json`, which records the measured mutation detection
  score

## Outputs

- `crates/semantic-compiler/tests/mapping_outcomes.rs` and
  `crates/semantic-compiler/tests/mapping_outcomes/table.rs`: the outcome table,
  one input per row or code with the outcome it reaches, run by `cargo test`
  and so by `make test-rust`
- `crates/semantic-compiler/tests/rust_backend_deep.rs`: the seeded property
  tests, the mutation operators with their detectors, and the compiled-crate
  probes, run by `make rust-deep`
- `crates/semantic-compiler/tests/fixtures/rust-backend-wire.rs` and
  `crates/semantic-compiler/tests/fixtures/rust-backend-constrained-text.rs`:
  the wire probes a compiled mutant of a generated crate must fail
- `crates/semantic-compiler/tests/fixtures/rust-backend-roundtrip.rs`: the
  probes of a crate built from a seeded document, which deserializes a valid
  payload and serializes it back to the same JSON and refuses a payload with one
  constraint broken

## Behavior

### The outcome table

- The outcome table SHALL be fixed and use no randomness. Each input names the
  mapping row keys and register codes it reaches and asserts the outcome it
  reaches: the emitted shape markers, or the exact diagnostic code and pointer
  with no file written.
- The table SHALL fail when a mapping row or a register code has no input that
  reaches it, when an input names a row or code that does not exist, when a
  row's `diagnosticCode` is not raised by an input that claims the row, and when
  a code is raised with a severity or blocking flag the register does not
  declare.
- Markers for the scalar and field rows SHALL state the expected Rust text
  literally, so a row of `mapping-table.json` that changes what the generator
  emits fails the table. A marker that begins with `!` asserts the file lacks
  that text.
- A register code that no input can raise SHALL be removed from the register
  rather than kept unreached.

### Property tests

- The properties SHALL include, over generated documents: generation is
  deterministic; the mapping model is invariant under key and identity-set
  reordering; a generated crate's serialization of a value round-trips; the
  identifier derivation is injective or raises `NAME_COLLISION`; no generated
  declaration carries a degraded type outside its declared row; generation
  either emits a compiling crate or emits zero files with a blocking diagnostic
  and never a third outcome; the eight combinations of the three field axes
  produce eight pairwise distinct Rust member types; the boxed edge set a
  document produces is identical across two runs; and the identifier derivation
  is locale-independent, producing identical identifiers under `LANG=C` and
  `LANG=tr_TR.UTF-8`.
- Each property SHALL run at least 256 generated documents, with the seed fixed
  and printed on failure so a counter-example is reproducible.
- Each generated document SHALL carry six structural variants beside the
  eight-axis record: a union with a payload arm, a map, a constrained integer
  and a constrained decimal, an enum with seeded members, an alias of an alias,
  and a bumped package version. Every sixteenth of the 256 documents SHALL have
  its generated crate built offline and probed with a payload its seed states
  valid, which SHALL deserialize and serialize back to the same JSON, and with
  the same payload broken in one constraint, which SHALL be refused. Both
  payloads SHALL also be checked against the generated JSON Schema, which SHALL
  accept the valid one and refuse the broken one, so the two targets are compared
  with each other and with the intent of the seed. The JSON Schema target
  refuses a decimal bound it cannot enforce; the comparison then runs on the
  document without its decimal member and the refusal is asserted by its message.

### Mutations

- Each mutation SHALL be a single, semantics-changing edit to one of: the
  emitted source of a seeded document; a generated support routine of a
  compiled scratch crate; or a field the backend does not read: a row's
  `diagnosticCode` in `mapping-table.json`, or a severity or blocking flag of
  `diagnostics.json`.
- The mutation operator set SHALL be declared and closed in
  `rust_backend_deep.rs`, and SHALL contain at least: drop an `Option` wrapper;
  drop a `skip_serializing_if`; drop a `deserialize_with`; invert a bound
  comparison; flip `deny_unknown_fields`; drop a `serde(rename)`; substitute
  `String` for a mapped newtype; drop a `Box` at a cycle edge.
- The pattern classification, applicability and blocking decisions are covered
  by the outcome table's refusal inputs and the register flag mutants, not by
  operators.
- An operator SHALL apply to every site it finds, in a deterministic order, and
  to at most eight sites.
- Every mutant SHALL be caught by exactly one named detector, and with that
  detector suppressed the mutant SHALL be uncaught. The detection score is the
  fraction of mutants caught by their detector and SHALL be 1.0; a mutant no
  detector catches SHALL be reported as a gap and closed by adding a detector or
  an input, never by removing the mutant.
- The measured score SHALL be recorded as `mutationDetectionScore` for the
  `rust-backend` adapter in `conformance/thresholds.json`.

### The degradation scan and its negative control

- The degradation scan of
  [NFR-022](../non-functional/NFR-022-deterministic-and-hermetic-rust-generation.md)
  SHALL have a negative control among the mutants: the mutation that
  substitutes `String` for a constrained scalar SHALL make the scan fail, naming
  the degraded declaration.
- A scan that stays green under that mutation SHALL fail the run, because a
  scan that cannot fail is not evidence.

### Wiring the checks

- `make test-rust` runs `mapping_outcomes` with the other native tests.
- `make rust-deep` runs `rust_backend_deep` with `--include-ignored`, which
  carries the property tests, the mutation run and the compiled-crate probes.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-062-CON-1 | An outcome table input SHALL NOT be satisfied by a test that asserts the bytes it just produced; the asserting test SHALL compare against an independently stated expectation. | Correctness | Inspection |
| FR-062-CON-2 | The mutation run SHALL apply mutations to scratch copies and SHALL leave the working tree unchanged. | Non-disruption | Test |
| FR-062-CON-3 | A property test SHALL fail, never skip, when its generator or its seed cannot be resolved. | Honesty | Test |
| FR-062-CON-4 | Withdrawn (the branch register and mutation catalogue gates were deleted; see FR-062-AC-16 and FR-062-AC-3). | - | - |
| FR-062-CON-5 | Withdrawn (no catalogue is generated; operators and sites are declared in `rust_backend_deep.rs`). | - | - |
| FR-062-CON-6 | Withdrawn (see FR-062-CON-4). | - | - |
| FR-062-CON-7 | Withdrawn (see FR-062-CON-4). | - | - |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-062-AC-1 | Withdrawn (the branch register was deleted; see FR-062-AC-16). | - |
| FR-062-AC-2 | Withdrawn (the branch register was deleted; see FR-062-AC-16). | - |
| FR-062-AC-3 | Every mutant is caught by exactly one named detector; the detection score is 1.0. | Test (TC-727) |
| FR-062-AC-4 | Suppressing the detector that catches a given mutant leaves the mutant uncaught and names it. | Test (TC-727) |
| FR-062-AC-5 | Each declared property holds over at least 256 generated documents, with the seed printed; the properties that build a crate hold over every sixteenth of them (FR-062-AC-18). | Test (TC-728) |
| FR-062-AC-6 | A deliberately broken emitter — one that emits `String` for a constrained scalar — is caught by at least one property and by at least one mutation row. | Test (TC-729) |
| FR-062-AC-7 | The mutation run leaves `git status --porcelain` empty. | Test (TC-730) |
| FR-062-AC-8 | Withdrawn (the branch register was deleted; see FR-062-AC-16). | - |
| FR-062-AC-9 | Withdrawn (the mutation catalogue was deleted; see FR-062-AC-3). | - |
| FR-062-AC-10 | The mutation that substitutes `String` for a constrained scalar makes the degradation scan fail naming the degraded declaration, and a scan that stays green under it fails the run. | Test (TC-729) |
| FR-062-AC-11 | The eight combinations of collection, nullability, and presence produce eight pairwise distinct Rust member types over at least 256 generated documents. | Test (TC-728) |
| FR-062-AC-12 | The boxed edge set a document produces is identical across two runs over at least 256 generated documents. | Test (TC-728) |
| FR-062-AC-13 | The identifier derivation produces identical identifiers under `LANG=C` and `LANG=tr_TR.UTF-8` over at least 256 generated documents. | Test (TC-728) |
| FR-062-AC-14 | Withdrawn (`make lint` reaches no register or catalogue check; see FR-062-AC-16). | - |
| FR-062-AC-15 | Withdrawn (the register's `support-type` rows were deleted with it; the scalar rows of the mapping table are reached by FR-062-AC-16). | - |
| FR-062-AC-16 | Every row of `mapping-table.json` and every code of `diagnostics.json` has an outcome table input that reaches it, and each input asserts the outcome it reaches; removing a row or code from the table, or adding one without an input, fails the table. | Test (TC-725) |
| FR-062-AC-17 | Every mutant of a mapping-table row's `diagnosticCode` or of a diagnostics-register severity or blocking flag is caught by exactly one detector of the outcome table. | Test (TC-726) |
| FR-062-AC-18 | Over every sixteenth of the 256 seeded documents, 16 builds, the generated crate deserializes a seeded valid payload and serializes it back to the same JSON, refuses the payload with one constraint broken (a union arm, a map value, an integer, a decimal, an enum member, a nested alias, or a text), and the generated JSON Schema, which refuses a decimal bound rather than dropping it, accepts the valid payload and refuses each broken payload that does not break the decimal, within 10 minutes of wall time in `make rust-deep`. | Test |

## Dependencies

- **Upstream**: [FR-054](./FR-054-map-the-semantic-ir-to-rust-serde-declarations.md), [FR-058](./FR-058-refuse-unsupported-constructs-with-stable-diagnostics.md), [FR-059](./FR-059-answer-the-conformance-corpus-from-rust.md)
- **Downstream**: issue #25
- **Constrained by**: [NFR-022](../non-functional/NFR-022-deterministic-and-hermetic-rust-generation.md), [NFR-023](../non-functional/NFR-023-non-disruptive-rust-backend.md)
