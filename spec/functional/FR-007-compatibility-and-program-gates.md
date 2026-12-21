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
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "depends_on"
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
- The compatibility record SHALL preserve previously observed retirement and
  compatibility results as historical evidence.
- When the gate evaluates release compatibility, it SHALL use the boundary
  selected under [FR-170](./FR-170-resolve-the-supported-compiler-generation.md).
- The gate SHALL apply the admission, structural and program qualification
  requirements of [FR-171](./FR-171-qualify-the-supported-compiler-generation.md).
- For an admitted pair, the gate SHALL retain the diff report in a fresh run
  directory and SHALL pass the structural check only for a patch or additive
  disposition.
- If the requested run directory already exists, then the gate SHALL refuse
  to run.
- The bounded structural result is one input to promotion. If applicable
  consumer evidence is missing or an applicable representation gate is open,
  then the program gate SHALL hold promotion.
- The compatibility record SHALL retain measured serialization size and codec
  latency for the named, locked candidate that produced the measurements.
- The evidence record SHALL name the payload, tool and runtime versions, and
  measurement procedure. Timing is observational.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-007-CON-1 | The release compatibility gate SHALL exclude retired Avro projection, bridge, persistence, and codec measurement checks. | Compatibility | Test |
| FR-007-CON-2 | A high corpus failure rate SHALL pause promotion rather than automatically weaken the contract. | Safety | Inspection |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-007-AC-1 | Compatibility rules cover required fields, removals, renames, enums, unknown fields, and Protobuf reservations. | Inspection (TC-025) |
| FR-007-AC-2 | The TypeSpec pass/fail criteria are explicit and the recorded decision (ADR-0005) cites them. | Inspection (TC-026) |
| FR-007-AC-3 | The review method accounts for every canonical repo, declared type, and repeated contract family in scope. | Analysis (TC-027) |
| FR-007-AC-4 | The bounded compatibility command checks live kernel agreement, published diff cases, stable negative verdicts, and the selected targets. It refuses inadmissible IR and reused run directories. A cataloged admitted pair leaves its report available even when the structural or program disposition calls for a hold. | Test |
| FR-007-AC-5 | The retained candidate record names the source and implementation revisions and locks, codec and runtime versions, sample and repeatable procedure, and observed wire bytes and encoding and decoding latency. The retained measurement records its criterion and measurement-input digests. | Test |

## Dependencies

- **Upstream**: [US-002](../usecase/US-002-plan-safe-adoption.md)
- **Downstream**: all feasibility, audit, compiler, publication, and migration tickets
