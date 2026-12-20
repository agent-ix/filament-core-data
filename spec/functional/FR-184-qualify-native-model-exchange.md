---
id: FR-184
title: "Qualify native model exchange"
type: FR
---

# FR-184: Qualify native model exchange

## Description

When a native qualification writer emits a payload, the qualification SHALL
validate the writer's source and declaration bindings against the staged
inventory and verify the receiving native model preserves semantic values and
scoped identities on serialization.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-184-AC-1 | Each of the 12 directed pairs reads actual bytes from the writing profile and preserves semantic values, collection order, key presence, exact values and scoped identities. | Test (TC-2516) |
| FR-184-AC-2 | Swapped payloads, metadata or complete envelopes between the real FRs and stale Quoin, ISO or provider commits fail even when native payloads validate. | Test (TC-2517) |

## Dependencies

FR-180 supplies the pinned revision inventory. FR-182 supplies scope and FR-183
supplies the native writer and reader profiles.
