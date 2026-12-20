---
id: FR-181
title: "Project Quoin Markdown to ISO records"
type: FR
---

# FR-181: Project Quoin Markdown to ISO records

## Description

When the qualification reads a selected Quoin FR, the qualification SHALL derive
its ISO record using the pinned FR field mapping and validate it against the
pinned ISO release schemas.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-181-AC-1 | The Lean FR-001 and Quoin FR-135 projections preserve the authored section bytes and positions, criterion rows and verification, and source digest and relative path. | Test (TC-2511) |
| FR-181-AC-2 | A populated Markdown control preserves a snake-case safety-class alias, cardinality presence, and ordered verification test references and annotation. A colliding alias or malformed acceptance table refuses mapping. | Test (TC-2512) |

## Dependencies

FR-180 supplies the pinned input mapping and schemas.
