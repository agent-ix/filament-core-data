---
id: TC-2620
title: "Keep the Rust supplemental index outside the JavaScript corpus"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-035"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-037"
    type: "verifies"
---
# TC-2620: Keep the Rust supplemental index outside the JavaScript corpus

## Description

Verify the boundary between the test-only Rust state/subset index and the
canonical manifest that supplies JavaScript oracle and differential cases.

## Test Procedure

Compare every id in `conformance/oracle/rust-state-subset/index.json` with the
case ids in `conformance/corpus.json`.

## Expected Results

No supplemental id appears in the canonical case list. Any overlap fails and
names the supplemental id.
