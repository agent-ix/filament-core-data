---
id: Task-149
title: "Qualify exact release evidence"
type: Task
status: todo
track: Release
priority: P0
relationships:
  - { target: "ix://agent-ix/filament-core-data/Task-145", type: depends_on }
  - { target: "ix://agent-ix/filament-core-data/Task-146", type: depends_on }
  - { target: "ix://agent-ix/filament-core-data/Task-147", type: depends_on }
  - { target: "ix://agent-ix/filament-core-data/Task-148", type: depends_on }
  - { target: "ix://agent-ix/filament-core-data/Task-150", type: depends_on }
  - { target: "ix://agent-ix/filament-core-data/FR-007", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-158", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-171", type: references }
  - { target: "ix://agent-ix/filament-core-data/NFR-040", type: references }
  - { target: "ix://agent-ix/filament-core-data/TC-2486", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2487", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2488", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2489", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2490", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2491", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2492", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/TC-2498", type: verifies }
---
# Qualify exact release evidence

## Scope

Combine current IR admission, existing diff results, family evidence, candidate measurements, and authoritative matrix expectations.

## Subtasks

- Keep structural, local technical, program, and publication assessments distinct.
- Evaluate retained artifacts without rebuilding them. Exercise missing, conflicting and mismatched evidence.
- Rehearse local archive qualification and rollback and retain the publication hold.
- For the initial release, review consumer release-impact dispositions against
  the ticket's deferred-migration scope. Retain future canary and rollback
  plans without claiming executed adoption. Reassess the retained run against
  the reviewed program and publication decisions on canonical main.

## Deliverables

Candidate-bound assessment, retained compatibility and rollback evidence, and release recommendation.
