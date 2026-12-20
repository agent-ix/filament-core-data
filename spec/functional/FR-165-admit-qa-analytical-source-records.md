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

## Acceptance Criteria

| ID | Criteria | Verification |
| --- | --- | --- |
| FR-165-AC-1 | Real v1 and v2 retained collections pass with their source metadata. Invalid digests, unsupported source versions, duplicate scoped records and a missing or malformed v2 attestation refuse. | Test (TC-2460..TC-2462) |
| FR-165-AC-2 | Run and finding records preserve distinct native states. The diagnostic query distinguishes clean, vacuous, unknown and absent scans. A scoped criterion with two bindings counts once. Only matching retained entries count as observed executions. | Test (TC-2463..TC-2464) |

## Dependencies

The [representation contracts](FR-023-specify-representation-contracts.md) and the [Project 18 ownership reconciliation](https://github.com/agent-ix/engineering-assurance/issues/5) govern source admission.
