---
id: FR-182
title: "Preserve scoped native model identity"
type: FR
---

# FR-182: Preserve scoped native model identity

## Description

When the qualification maps an ISO FR, the qualification SHALL preserve its
corpus and artifact scope, the scoped criterion IDs and the authored relationship
targets, and report unsupported authored information with its source location.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-182-AC-1 | Lean FR-001 and the Quoin CLI FR-001 have different scoped identities. FR-135 retains both ordered extends relationships. An unknown scope or target refuses resolution even when the target suffix matches. | Test (TC-2513) |
| FR-182-AC-2 | FR-135 reports its unmapped Rationale and prose Constraints. The projection retains the original bytes separately and does not derive evidence from a verification cell. | Test (TC-2513) |

## Dependencies

FR-181 supplies the record mapping.
