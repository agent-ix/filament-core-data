---
id: FR-158
title: "Rehearse the semantic compiler release"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-009"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-052"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-061"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-037"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-007"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-136"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-044"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-040"
    type: "constrained_by"
---
# FR-158: Rehearse the semantic compiler release

## Description

The release rehearsal SHALL qualify an installable semantic compiler source
artifact, and the command line bundle built from it, for Semantic IR 2.0.0
before an owner considers the first supported compiler release. The September
18 owner amendment to [PLAT-254](https://linear.app/agent-ix/issue/PLAT-254)
limits the rehearsal to the compiler release and its consumers.

## Inputs

- A candidate compiler source revision and a separate local rollback baseline
  revision. Both accept Semantic IR 2.0.0.
- The repository's locked compiler and generator dependencies and the
  installed Rust, npm, and Python toolchains used for the canaries.
- The registered conformance corpus, independently resolved support catalog,
  and candidate evidence for the program disposition under
  [FR-171](./FR-171-qualify-the-supported-compiler-generation.md).

## Outputs

- A reproducible compiler source archive and install-from-artifact results.
- A reproducible command line bundle for each advertised host, built from that
  archive, and the outcome of the author workflow under
  [FR-190](./FR-190-distribute-the-semantic-compiler-to-module-authors.md).
- Locally generated Rust, npm, and Python canary packages from that compiler.
- A software bill of materials, verifiable rehearsal provenance, changes from the
  rehearsal baseline, and install and rollback evidence.
- An owner-facing release assessment with a recommendation, open blockers,
  affected consumers, and the decisions needed before release.

## Behavior

### Stage and install

- The rehearsal SHALL collect archive, install and rollback observations
  before requiring any program qualification result. A stage-only run may
  gather those observations with no reviewed catalog target.
- When the rehearsal evaluates a retained initial-candidate run, it SHALL
  verify the retained subjects against the reviewed initial target before
  asking the shared assessor for a program disposition.

- A local rehearsal command SHALL stage the named source revision as a
  compiler archive in caller-selected scratch storage.
- The rehearsal SHALL build the compiler from the extracted source artifact
  with the locked toolchain and dependencies. The extracted tree supplies the
  required workspace crates, schemas, and generator sources to the build.
  The original checkout is unavailable to the build and generation commands.
- The rehearsal SHALL assemble the candidate's command line bundle from that
  build under [FR-190](./FR-190-distribute-the-semantic-compiler-to-module-authors.md).
- The rehearsal SHALL run every candidate check with the compiler executable
  carried in the bundle, which is the one an author receives. It compiles and
  generates with the bundle's own support files.
- The rehearsal SHALL run the author workflow on the bundle and record its
  outcome in the candidate receipt.
- The rehearsal SHALL use the installed compiler's public generation command
  to produce one canary per target. The staged artifacts are a Rust crate
  archive, an npm tarball carrying the TypeScript package, and a Python wheel.
  The Python route uses
  `semantic-compiler generate --target python-pydantic-v2` with the qualified
  producer and its registered profile under [FR-136](./FR-136-register-the-python-backends-in-the-generation-seam.md).
- For each canary, the rehearsal SHALL install the staged artifact into an
  independent consumer environment and exercise a conforming value plus a
  contract refusal through the target's native API. Imports and package
  paths resolve through the installed artifact and its declared dependencies.
- The rehearsal SHALL run the complete registered differential corpus with the
  candidate compiler. Each compiler-dependent adapter calls the executable
  installed from the extracted candidate archive. The run records each of
  these adapter invocations with the executable's path and SHA-256 and the
  source archive's SHA-256. An unavailable or failed required adapter leaves
  the corpus run incomplete.
- The archived compatibility-check command SHALL invoke the pinned Vitest
  conformance case with its `--no-color` option, so its selected-test summary
  is plain text even when the process inherits color forcing. The exact logged
  invocation SHALL remain bound to the compatibility parser. The check SHALL
  preserve its strict single-file, single-passing-test summary requirement and
  SHALL refuse a missing, failed, duplicated or malformed summary.
- The rehearsal SHALL verify that the compiler refuses both historical IR
  versions 1.0.0 and 1.1.0 under [NFR-044](../non-functional/NFR-044-preserve-semantic-ir-revision-compatibility.md).

### Record the rehearsal

- The rehearsal SHALL derive its software bill of materials from the
  resolved build and package dependency data, and list every component that
  the bundle redistributes from outside this repository, including the Rust
  standard library of the pinned toolchain.
- The rehearsal SHALL record provenance that identifies the staged contents,
  source revision, compiler version, IR contract, schema material, relevant
  backend and toolchain.
- Before extraction or installation, the rehearsal SHALL verify each
  compiler, bundle and canary archive against its own retained staging-time
  SHA-256.
  The baseline archive is checked again before rollback. A mismatch blocks
  use of that artifact and fails the rehearsal check.
- The rehearsal SHALL record the change range between its baseline and
  candidate from repository history.

### Exercise rollback

- The rehearsal SHALL install and run the baseline compiler through a local
  release selection before selecting the candidate in the same store.
- When the candidate's check completes or fails after selection, the rehearsal
  SHALL restore the previous selection and run the baseline canary again from
  the retained artifact. Candidate and rollback outcomes are recorded separately.
- The rehearsal SHALL withdraw the candidate from new selections in the
  local store and clear any active candidate selection during recovery while
  retaining its exact bytes for investigation.
- If the previous compatible artifact cannot be retrieved and run after
  rollback, then the rehearsal SHALL report a failed rollback.

### Report the publication decision

- The release assessment SHALL check the exact staged candidate's program
  disposition against the authoritative initial or successive boundary under
  [FR-171](./FR-171-qualify-the-supported-compiler-generation.md).
  The rehearsal's local rollback baseline serves a separate purpose.
- When the authority or applicable program disposition is missing, stale,
  failed or unresolved, the assessment SHALL recommend hold.
- When the compiler publication route is absent, the assessment SHALL
  identify that missing route in the publication hold.
- When a required conformance, install, author workflow, provenance or rollback
  check has no passing evidence, the release assessment SHALL recommend hold.
- For an owner-approved compiler publication route, the release assessment
  SHALL compare the operations needed to publish with the route's effective
  permissions and trust scope. If the route or its least-privilege review is
  pending, the publication recommendation is hold. Local staging can proceed.
- When the applicable PLAT-293 program disposition and all required technical
  checks pass and the approved publication route passes least-privilege
  review, the release assessment SHALL recommend go for the owner's decision.
- The release assessment SHALL mark the first supported compiler version and
  production downstream canaries as pending until the owner records them.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-158-CON-1 | The rehearsal SHALL write only local staging and evidence artifacts. | Safety | Inspection |
| FR-158-CON-2 | The release assessment SHALL distinguish a local rollback or withdrawal from a registry operation. | Integrity | Inspection |
| FR-158-CON-3 | The rehearsal SHALL use the registered conformance comparisons without modifying their expected results. | Integrity | Inspection |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-158-AC-1 | With the original checkout unavailable, the compiler and its bundle are built from the extracted archive and locked dependencies. The bundled compiler compiles a representative package to IR 2.0.0. Compilation and generation, including the qualified Python producer, use the bundle's own support files. | Test |
| FR-158-AC-2 | The installed compiler admits an IR 2.0.0 input. With only `contractVersion` changed to `1.0.0` or `1.1.0`, it reports `SCHEMA_VIOLATION` at `contractVersion` for each input. | Test |
| FR-158-AC-3 | Independent consumers install the Rust crate archive, npm tarball and Pydantic wheel. Each accepts the expected value and reports the expected refusal through the installed API. The consumers have no access to the generator output tree. | Test |
| FR-158-AC-4 | The recorded corpus run accounts for every registered comparison and required adapter. Each compiler-dependent adapter uses the extracted candidate's installed executable, whose path and SHA-256 match the rehearsal record. That SHA-256 equals the one of the executable inside the candidate's bundle archive. A checkout-built stand-in is refused and an unavailable required adapter yields an incomplete result. | Test |
| FR-158-AC-5 | Candidate and baseline compiler archives, the candidate bundle and all three canary archives are checked against their separate staging-time SHA-256 subjects before use. Swapping each archive in turn refuses extraction or installation. Swapping the baseline before rollback refuses that restore. | Test |
| FR-158-AC-6 | After a successful candidate check and again after a failed check following candidate selection, rollback reselects and runs the original baseline without rebuilding or deleting either artifact. Both exact archives remain retrievable and fresh selection of the withdrawn candidate is refused. A failed restore reports rollback failure separately from the candidate outcome. | Test |
| FR-158-AC-7 | The assessment reports separate technical, program and publication results. An accepted authoritative boundary, a passing applicable program disposition, passing technical checks and approved least-privilege publication route evidence are each necessary for a go recommendation to the owner. The assessment holds for missing or mismatched authority or subjects, unresolved program evidence, an absent route, a failed technical check, or a failed or missing author workflow. The rehearsal runs no registry operation. | Test |
| FR-158-AC-8 | The assessment records the proposed publication route, required operations, effective permissions and trust scope, and the least-privilege review or explicit publication hold. It lists the local canaries, downstream decisions and rollback steps. | Inspection |
| FR-158-AC-9 | The bill of materials names the compiler build dependencies, the dependencies of each packaged canary, and every component the bundle redistributes from outside this repository, including the Rust standard library, with the versions used in the rehearsal. | Test |
| FR-158-AC-10 | With inherited color-forcing enabled, the exact logged pinned Vitest invocation includes `--no-color` and records exactly one passing file and one passing selected conformance case without ANSI control sequences. The existing parser continues to reject an absent, failed, duplicated or malformed summary. | Test |

## Dependencies

- **Upstream**: [FR-052](./FR-052-provide-the-compiler-command-line.md), [FR-061](./FR-061-consume-the-generated-crate.md), [FR-037](./FR-037-run-the-differential-conformance-harness.md), [FR-007](./FR-007-compatibility-and-program-gates.md), [FR-136](./FR-136-register-the-python-backends-in-the-generation-seam.md), [NFR-040](../non-functional/NFR-040-releasable-and-version-matrixed-artifacts.md), [NFR-044](../non-functional/NFR-044-preserve-semantic-ir-revision-compatibility.md), and [PLAT-293](https://linear.app/agent-ix/issue/PLAT-293).
- **Downstream**: [FR-190](./FR-190-distribute-the-semantic-compiler-to-module-authors.md), the compiler publication decision and the first-major freeze in [FR-135](./FR-135-freeze-the-first-contract-major.md).
