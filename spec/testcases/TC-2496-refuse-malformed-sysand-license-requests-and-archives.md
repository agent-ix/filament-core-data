---
id: TC-2496
title: "Refuse malformed Sysand license requests and archives"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-151"
    type: "verifies"
---
# TC-2496: Refuse malformed Sysand license requests and archives

## Description

Designed verification for [FR-151-AC-9](../functional/FR-151-validate-governed-representation-projections.md), [FR-151-AC-11](../functional/FR-151-validate-governed-representation-projections.md).

## Test Procedure

Start with a retained valid archive. Remove fixture.project.license and then substitute the former expression. For each valid request with adversarial clone output independently alter the expression, license path or license bytes.

## Expected Results

Each bad request returns invalid with a blocking diagnostic naming fixture.project.license and no Sysand invocation. Each altered clone fails read-back with no replacement of the retained archive.
