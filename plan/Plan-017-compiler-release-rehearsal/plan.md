---
id: Plan-017
title: "Rehearse a local semantic compiler release"
type: Plan
status: active
relationships:
  - { target: "ix://agent-ix/filament-core-data/FR-158", type: references }
  - { target: "ix://agent-ix/filament-core-data/NFR-040", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-007", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-024", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-090", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-151", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-170", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-171", type: references }
---
# Rehearse a local semantic compiler release

## Requirements Summary

Stage and install the semantic compiler from a source archive, qualify its IR
2.0.0 behavior and installed canaries, and record a local rollback and the
publication recommendation. For the supported generation, bind the exact
candidate to canonical catalog authority and the complete evidence for the
applicable release boundary. Apply FR-024 to each generated artifact.

## Dependency Graph

Task-145 stages and installs the compiler. Task-146 uses the installed
candidate. Task-147 consumes both tasks' checks and demonstrates recovery.
Task-148 supplies the authoritative comparison boundary and Task-150
supplies corrected artifact declarations. Task-149 depends on both and
uses the archive and recovery observations already produced by the rehearsal.

## Quality Gates

Verify every archive's own digest before use. Run source builds in isolation.
Preserve the registered oracle comparisons and historical admission record.
Hold program qualification for unresolved authority or applicable evidence.
Record publication separately and keep PLAT-301 on HOLD.

## Execution Tracks

One release rehearsal track runs Tasks 145, 146 and 147 in dependency order.
The supported-generation extension can develop the resolver and license
checks independently before connecting them to both entry points.

## Test Plan

The original rehearsal evidence stays bound to its tests. TC-2480–2498
define the new launch, selection, qualification, license and publication
checks. The computed matrix records executable bindings. Retain passing
observations and the conditions that hold release.
