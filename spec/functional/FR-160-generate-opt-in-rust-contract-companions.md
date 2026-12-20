---
id: FR-160
title: "Generate opt-in Rust contract companions"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-011"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-156"
    type: "depends_on"
---

# FR-160: Generate opt-in Rust contract companions

## Description

The checked Rust path adapts generated native values to the FSL evaluator.
Application code decides when to check and owns execution of the operation.

In opt-in generation, an unrenderable or colliding Rust operation or
argument identifier SHALL produce a blocking diagnostic at the offending
declaration. A failed argument or return projection SHALL refuse companion
generation at that member.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-160-AC-1 | Opt-in Rust generation emits a manifested companion derived from the same Rust projection. | Test (TC-2446) |
| FR-160-AC-2 | Every operation check names the full owner-local clause identity, its phase and source span. | Test (TC-2447) |
| FR-160-AC-3 | The companion compiles separately from the Serde-only model and preserves the optional-call advisories. | Test (TC-2448) |

## Dependencies

US-011 establishes the native Rust consumer path. FR-156 governs advisory diagnostics.
