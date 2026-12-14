---
id: FR-132
title: "Answer the conformance corpus from Python"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-013"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-059"
    type: "depends_on"
---
# FR-132: Answer the conformance corpus from Python

## Description

Withdrawn: the Python reader was retired; the Rust IR reader is the reader.

This requirement answers
[filament-core-data#65](https://github.com/agent-ix/filament-core-data/issues/65).

A Python IR reader SHALL answer every conformance case with a result state, a
diagnostic list carrying registry codes, and a normalized form, so the corpus's
`python-backend` adapter slot reports a verdict rather than remaining
unavailable.

The slot has been unavailable since issue #23, and the cause is a shape mismatch
rather than a scheduling one. A package of generated types decides whether a
value satisfies its own shape. The oracle's readings — `UNRESOLVED_TYPE_REF` and
`COMPOSITE_CYCLE` — are cross-field
judgements over a resolved document, which no generated type can make. The
artifact the slot needs is a *reader*, and a reader is a different thing from the
types issue #23 qualified.

This requirement therefore specifies the reader. It does not force the generated
package into the adapter's shape, which is the move that would make the slot
report something while measuring nothing.

## Inputs

- A semantic IR document, in either contract version the corpus carries
- The published diagnostic registry, which the reader's codes are drawn from

## Outputs

- One `adapter-result.schema.json` document per case, carrying a result state, a
  diagnostic list, and a normalized form

## Behavior

Withdrawn (retired in PLAT-2337): the Python reader and the `python-backend` adapter were deleted. The Rust IR reader and the independent oracle answer the corpus.

## Constraints

| ID | Constraint | Type | Validation |
|----|------------|------|------------|
| FR-132-CON-1 | Withdrawn (retired in PLAT-2337). | - | - |
| FR-132-CON-2 | Withdrawn (retired in PLAT-2337). | - | - |
| FR-132-CON-3 | Withdrawn (retired in PLAT-2337). | - | - |

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| FR-132-AC-1 | Withdrawn (retired in PLAT-2337). | - |
| FR-132-AC-2 | Withdrawn (retired in PLAT-2337). | - |
| FR-132-AC-3 | Withdrawn (retired in PLAT-2337). | - |
| FR-132-AC-4 | Withdrawn (retired in PLAT-2337). | - |
| FR-132-AC-5 | Withdrawn (retired in PLAT-2337). | - |
| FR-132-AC-6 | Withdrawn (retired in PLAT-2337). | - |
| FR-132-AC-7 | Withdrawn (retired in PLAT-2337). | - |

## Dependencies

- **Upstream**: [FR-059](./FR-059-answer-the-conformance-corpus-from-rust.md), the same obligation discharged from Rust; the published diagnostic registry
- **Downstream**: the cross-language agreement gate, which cannot claim four-language agreement while two of four adapter slots report nothing
