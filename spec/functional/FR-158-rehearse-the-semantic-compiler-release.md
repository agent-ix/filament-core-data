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
  - target: "ix://agent-ix/filament-core-data/NFR-040"
    type: "constrained_by"
---
# FR-158: Rehearse the semantic compiler release

## Description

The release rehearsal SHALL qualify an installable semantic compiler source
artifact for Semantic IR 2.0.0 before an owner considers the first supported
compiler release. The September 18 owner amendment to
[PLAT-254](https://linear.app/agent-ix/issue/PLAT-254) limits the rehearsal to
the compiler release and its consumers.

## Inputs

- A candidate compiler source revision and a separate local rollback baseline
  revision. Both accept Semantic IR 2.0.0.
- The repository's locked compiler and generator dependencies and the
  installed Rust, npm, and Python toolchains used for the canaries.
- The registered conformance corpus and the compatibility report for the
  affected candidate boundary.

## Outputs

- A reproducible compiler source archive and install-from-artifact results.
- Locally generated Rust, npm, and Python canary packages from that compiler.
- A software bill of materials, verifiable rehearsal provenance, changes from the
  rehearsal baseline, and install and rollback evidence.
- An owner-facing release assessment with a recommendation, open blockers,
  affected consumers, and the decisions needed before release.

## Behavior

### Stage and install

- A local rehearsal command SHALL stage the named source revision as a
  compiler archive in caller-selected scratch storage.
- The rehearsal SHALL build and run the compiler from the extracted source
  artifact with the locked toolchain and dependencies.
- The rehearsal SHALL produce one native canary package for each of Rust,
  TypeScript and Python using the installed compiler.
- For each canary, the rehearsal SHALL install the staged artifact into an
  independent consumer environment and exercise a conforming value plus a
  contract refusal through the target's native API.
- The rehearsal SHALL run the complete registered differential corpus with the
  candidate compiler and send the run result to the release assessment.
- The rehearsal SHALL verify that the compiler refuses both historical IR
  versions 1.0.0 and 1.1.0 where the current compiler requires IR 2.0.0.

### Record the rehearsal

- The rehearsal SHALL derive its software bill of materials from the
  resolved build and package dependency data.
- The rehearsal SHALL record provenance that identifies the staged contents,
  source revision, compiler version, IR contract, schema material, relevant
  backend and toolchain.
- The rehearsal SHALL compare the recorded subject SHA-256 with the actual
  archive bytes before treating an artifact as install evidence.
- The rehearsal SHALL record the change range between its baseline and
  candidate from repository history.

### Exercise rollback

- The rehearsal SHALL install and run the baseline compiler through a local
  release selection before selecting the candidate in the same store.
- After exercising the candidate, the rehearsal SHALL restore the baseline
  selection and run the baseline canary again.
- The rehearsal SHALL withdraw the candidate from new selections in the
  local store while retaining its exact bytes for investigation.
- If the previous compatible artifact cannot be retrieved and run after
  rollback, then the rehearsal SHALL report a failed rollback.

### Report the publication decision

- The release assessment SHALL recommend hold when the applicable
  [PLAT-293](https://linear.app/agent-ix/issue/PLAT-293) compatibility
  evidence is missing, fails, or reports an unresolved breaking change.
- The release assessment SHALL recommend hold when a required conformance,
  install, provenance, security, or rollback check has no passing evidence.
- The release assessment SHALL describe the existing compiler publication
  controls and identify any route or trust scope that still needs review.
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
| FR-158-AC-1 | A compiler built and invoked from an extracted local archive compiles a representative package to IR 2.0.0. | Integration testing |
| FR-158-AC-2 | The installed compiler refuses equivalent fixture inputs labeled 1.0.0 and 1.1.0. | Test |
| FR-158-AC-3 | Each of the Rust, npm and Python canaries installs the staged package, accepts the expected value and reports the expected refusal from the installed package. | Integration testing |
| FR-158-AC-4 | The candidate compiler's complete registered differential run is recorded with its outcome and unresolved differences. | Integration testing |
| FR-158-AC-5 | The recorded artifact digest matches the staged bytes. Substituting the artifact yields a digest mismatch and the result is refused as install evidence. | Test |
| FR-158-AC-6 | After selecting the candidate and withdrawing it from fresh selection, the rehearsal selects and runs the previous artifact again. Both exact artifacts remain retrievable. | Integration testing |
| FR-158-AC-7 | The release assessment recommends hold for missing or breaking applicable compatibility evidence and for a failed technical check. | Test |
| FR-158-AC-8 | The release assessment states which publication permissions were checked, the local and planned downstream canaries, the rollback steps, and the owner decisions that remain pending. | Inspection |
| FR-158-AC-9 | The bill of materials names the compiler build dependencies and the dependencies of each packaged canary with the versions used in the rehearsal. | Test |

## Dependencies

- **Upstream**: [FR-052](./FR-052-provide-the-compiler-command-line.md), [FR-061](./FR-061-consume-the-generated-crate.md), [FR-037](./FR-037-run-the-differential-conformance-harness.md), [NFR-040](../non-functional/NFR-040-releasable-and-version-matrixed-artifacts.md), and [PLAT-293](https://linear.app/agent-ix/issue/PLAT-293).
- **Downstream**: the compiler publication decision and the first-major freeze in [FR-135](./FR-135-freeze-the-first-contract-major.md).
