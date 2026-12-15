---
id: FR-007
title: "Compatibility, feasibility, and review"
type: FR
verification_method: inspection
evidence:
  - kind: inspection_checklist
    ref: "spec/reviews/risk-complexity.md"
  - kind: test_case
    ref: "test/semantic-architecture.test.ts"
relationships:
  - target: "ix://agent-ix/filament-core-data/spec/usecase/US-002"
    type: "implements"
---
# [FR-007] Compatibility, feasibility, and review

## Description

The architecture record SHALL define compatibility rules, the TypeSpec
feasibility decision, and the corpus-review method that later tickets must
satisfy before disruptive changes merge.

## Behavior

- The compatibility policy SHALL classify patch, additive, and breaking changes
  across all generated targets.
- Until the owner records the decision, the TypeSpec decision SHALL remain
  provisional.
- The corpus-review method SHALL require machine-readable inventories,
  evidence-backed findings, type-fit dispositions, and repo impact bands.
- The compatibility gate SHALL require full agreement on the kernel instance
  corpus, the expected schema-diff classifications and negative diagnostics,
  and a passing check for each selected format projection.
- When a boundary is retired, the compatibility gate SHALL require the
  retirement evidence.
- When the gate compares the candidate with a baseline, the compatibility
  command SHALL retain the diff report and pass only a patch or additive
  disposition.
- The gate evidence SHALL retain serialization size and codec latency for a
  named, locked candidate.
- The evidence record SHALL name the payload, tool and runtime versions, and
  measurement procedure. Timing is observational.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-007-CON-1 | Until its known consumers pass cutover, the compatibility policy SHALL preserve Avro as a compatibility representation. | Compatibility | Inspection |
| FR-007-CON-2 | A high corpus failure rate SHALL pause promotion rather than automatically weaken the contract. | Safety | Inspection |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-007-AC-1 | Compatibility rules cover required fields, removals, renames, enums, unknown fields, and Protobuf reservations. | Inspection (TC-025) |
| FR-007-AC-2 | The TypeSpec pass/fail criteria are explicit and the recorded decision (ADR-0005) cites them. | Inspection (TC-026) |
| FR-007-AC-3 | The review method accounts for every canonical repo, declared type, and repeated contract family in scope. | Analysis (TC-027) |
| FR-007-AC-4 | The bounded compatibility command checks live kernel agreement, published diff cases, stable negative verdicts, the governed Avro projection, and the retired package boundary. The candidate diff leaves its report available when it blocks promotion. | Integration |
| FR-007-AC-5 | The retained candidate record names the source revision and locks, codec and runtime versions, sample and repeatable procedure, and observed wire bytes and encoding and decoding latency. | Measurement |

## Dependencies

- **Upstream**: [US-002](../usecase/US-002-plan-safe-adoption.md)
- **Downstream**: all feasibility, audit, compiler, publication, and migration tickets
