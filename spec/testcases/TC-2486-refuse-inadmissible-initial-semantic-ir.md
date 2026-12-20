---
id: TC-2486
title: "Refuse inadmissible initial Semantic IR"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/NFR-044"
    type: "verifies"
---
# TC-2486: Refuse inadmissible initial Semantic IR

## Description

Designed verification for [FR-171-AC-1](../functional/FR-171-qualify-the-supported-compiler-generation.md), [NFR-044-AC-1](../non-functional/NFR-044-preserve-semantic-ir-revision-compatibility.md).

## Test Procedure

Review an initial fixture target whose recorded IR subject exists but whose
2.0.0 document contains an unknown member. Compare each route with the admitted
initial-target control. In two further runs change only the admitted control's
`contractVersion` to `1.0.0` and `1.1.0`.

## Expected Results

Both routes record the initial boundary, retain `SCHEMA_VIOLATION` at the
expected schema site, and report hold with no strict comparison report.
The two retired versions report `SCHEMA_VIOLATION` at `contractVersion`.
The valid control reaches the applicable-family checks.
