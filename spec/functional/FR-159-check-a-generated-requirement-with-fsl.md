---
id: FR-159
title: "Check a generated Requirement with an admitted FSL invariant"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-006"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-046"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-156"
    type: "depends_on"
---

# FR-159: Check a generated Requirement with an admitted FSL invariant

## Description

The Rust reference consumer SHALL offer a separate check of the generated
Requirement against the checked FSL rule that a verified requirement has at
least one test. This pilot qualifies one binding and one imported state model.

## Inputs

- The admitted TypeSpec IR, its package identity and version, declaring type,
  full clause identity, language, short ID and source span.
- The reviewed FSL model and invariant unit, a local FSL driver, and the
  checked handoff produced together for this binding.
- A verification decision and the resolved test references for that criterion.
  A missing lookup differs from a complete lookup with no matches.

## Behavior

- The consumer SHALL derive the integer test count from the resolved references before constructing the generated value.
- When preparing a call, the consumer SHALL bind the package revision, declaring type and full clause identity to the single checked invariant in the matching handoff.
- If the lookup is unavailable or the binding is stale, ambiguous, foreign or unsupported, then the consumer SHALL return a non-verdict without running the rule.
- The consumer SHALL pass the generated value as a typed snapshot to the FSL package route. The IR text is metadata. Only the independently authored FSL unit enters the FSL compiler.
- When the evaluator reports one active, completed, decisive result for the selected clause, the consumer SHALL return its verdict with the original clause identity and source span.
- If the evaluator is unavailable, stops, refuses the call, returns an indeterminate result or produces an inconsistent response, then the consumer SHALL preserve a non-verdict distinct from violation.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-159-AC-1 | A generated Rust Requirement is usable without FSL. A verified value with zero tests constructs successfully and the clause advisory remains. The Rust model depends only on Serde. | Test (TC-2444) |
| FR-159-AC-2 | Checked handoff and source evaluation agree on verified with one test, verified with none, and unverified with none. Only the second violates HasTest. The result names the Requirement clause and its TypeSpec location. | Test (TC-2444) |
| FR-159-AC-3 | Reusing HasTest on Other, substituting a package revision, an unsupported language or a second claim, and omitting the evidence lookup each prevent a verdict. | Test (TC-2444) |
| FR-159-AC-4 | Missing driver, refusal, indeterminate, incomplete, skipped, malformed and contradictory outcomes yield no verdict. Exit code zero with no matching completed item cannot establish satisfaction. | Test (TC-2445) |

## Dependencies

FR-046 supplies the identities. FR-156 governs optional checks. The FSL driver
owns admission and evaluation. The caller owns resolution of test references.
A passing rule neither verifies test execution nor establishes evidence trust.
