---
id: FR-165
title: "Admit QA analytical source records"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-023"
    type: "depends_on"
---
# [FR-165] Admit QA analytical source records

## Description

The analytical compiler route SHALL qualify local derived projections of retained QA records. Source systems own authored, transactional and producer records.

## Behavior

- The route SHALL require a named workload, explicit versioned source and projection profiles, and source bytes with repository identity, repository revision, relative path and raw file digest.
- The selected Quoin source contracts SHALL admit stored MeasurementCollection versions 1 and 2 and stored RunRecord and FindingRecord version 1 under the named Quoin contract revision.
- The projector SHALL preserve the source identity, observed revision, ordered entries and producer vocabulary. An observation identity SHALL include its collection key and source ordinal.
- The route SHALL validate stored v2 verification-stack attestations, including protected apparatus when supplied. V1 SHALL remain readable without a v2 attestation.
- Retained Quoin records SHALL pass the owner validation path of the released Quoin executable implementing the historical contract. The projection SHALL record the executable version and digest. A refusal or an ambiguous read of the private validation input SHALL block publication.
- The qualification operator SHALL verify the published release asset and supply the extracted executable's expected SHA-256 independently of its path. The compiler SHALL refuse a digest mismatch before executing the binary.
- Coverage SHALL use an operator-verified selection binding repository and revision, mapped ISO artifact and original source digests, the ISO schema files, and the scoped criterion identity. The compiler SHALL verify the pins and validate the artifact against the supplied ISO schema before joining matching bindings at that scope.
- Matching run entries SHALL retain their native outcome. Only pass and fail SHALL count as observed executions. A skipped entry or a producer error SHALL remain visible as a result without establishing execution.

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-165-AC-1 | Real v1 and v2 retained collections pass with their source metadata. A mismatched validator digest refuses before launch. Invalid source digests, unsupported source versions, duplicate scoped records and a missing or malformed v2 attestation refuse. | Test |
| FR-165-AC-2 | Run and finding records preserve distinct native states. The diagnostic query distinguishes clean, vacuous, unknown and absent scans. A scoped criterion with multiple bindings counts once. Swapping the ISO record or violating its schema prevents coverage. Matching skipped and error entries retain their outcome and contribute no executions. | Test |

## Dependencies

The [representation contracts](FR-023-specify-representation-contracts.md) and the [Project 18 ownership reconciliation](https://github.com/agent-ix/engineering-assurance/issues/5) govern source admission.
