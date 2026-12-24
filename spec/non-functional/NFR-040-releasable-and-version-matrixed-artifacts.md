---
id: NFR-040
title: "Reproducible and attributable compiler release artifacts"
type: NFR
relationships:
  - target: "ix://agent-ix/filament-core-data/NFR-019"
    type: "depends_on"
---
# NFR-040: Reproducible and attributable compiler release artifacts

## Statement

The compiler release rehearsal SHALL preserve evidence of the exact artifacts, producer inputs, and tests the owner evaluated.

The compiler release process SHALL qualify Semantic IR 2.0.0 using the registered conformance corpus and installed language consumers.

## Scope

- Applies to the semantic compiler source release, the command line bundle
  built from it under
  [FR-190](../functional/FR-190-distribute-the-semantic-compiler-to-module-authors.md),
  and the generated target packages used as install canaries.
- Semantic IR 2.0.0 is the only supported contract in this rehearsal.
- Production publication, registry configuration and consumer migration are
  outside the rehearsal. The owner decides release readiness.

## Rationale

This requirement follows the September 18 scope amendment in
[PLAT-254](https://linear.app/agent-ix/issue/PLAT-254).
The historical IR contracts were retired. An earlier compiler artifact used
for a local rollback is rehearsal evidence, with no additional support claim.
Supported release identities and their applicable compatibility pair come
from [FR-170](../functional/FR-170-resolve-the-supported-compiler-generation.md).

The same-candidate corpus run establishes what the compiler did against the
contract. Install canaries exercise the delivered artifacts. A rollback that
reselects an earlier artifact must succeed without rebuilding or deleting it.
These tests give the owner separate evidence for installation, compatibility
and operational recovery.

## Measurement and Evaluation

| Metric | Target | Threshold | Method |
|--------|--------|-----------|--------|
| Rehearsed artifacts carrying verifiable provenance | All | All | Test |
| Supported IR contract versions qualified by a complete corpus run | One | One | Test |
| Byte differences between independent staging runs with equal declared inputs | 0 | 0 | Test |
| Successful restores of a previously staged artifact | One | One | Demonstration |
| External publishing actions in the rehearsal | 0 | 0 | Inspection |

## Verification

Run [FR-158](../functional/FR-158-rehearse-the-semantic-compiler-release.md)
in two different staging directories. Hold the source revision, canary input
bytes, backend and profile settings, target platform, toolchains, packagers,
and resolved generation and packaging dependencies constant. Record these
inputs. Compare the final compiler, bundle and canary package archives byte for byte,
including archive metadata. Verify the provenance against each used artifact.
Inspect the local rollback and release assessment. Keep the artifact results
together with the candidate's compatibility evidence.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| NFR-040-AC-1 | Each staged compiler, bundle or canary archive has a separately verified provenance subject and names its source revision, compiler version, IR contract, relevant backend and schema material. | Test |
| NFR-040-AC-2 | The support evidence names Semantic IR 2.0.0 and ties the complete corpus result to the executable built from the extracted compiler artifact under evaluation. Reported matrix rows carry the producer, backend, runtime and package identities specified by FR-171. | Test |
| NFR-040-AC-3 | Two staging runs with the same recorded inputs in different directories produce identical final compiler source archives, command line bundles and generated canary package archives, including metadata. | Test |
| NFR-040-AC-4 | After rehearsed local rollback, the earlier compatible compiler artifact can still be retrieved and run without rebuilding. | Demonstration |
| NFR-040-AC-5 | The rehearsal performs no registry publish or yank and requests no publication permissions. | Inspection |
| NFR-040-AC-6 | Each generated language's canary runs from its installed package artifact in an independent consumer environment. | Test |
| NFR-040-AC-7 | First supported compiler version and downstream canaries remain pending until a recorded human decision names them. | Inspection |

## Dependencies

- **Upstream**: [NFR-019](./NFR-019-deterministic-contract-compilation.md), without which "reproduce the artifact" is not a well-defined operation
- **Downstream**: [FR-158](../functional/FR-158-rehearse-the-semantic-compiler-release.md) and the owner decision before any downstream migration.
