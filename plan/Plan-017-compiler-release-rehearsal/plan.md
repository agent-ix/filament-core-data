---
id: Plan-017
title: "Rehearse a local semantic compiler release"
type: Plan
status: active
relationships:
  - { target: "ix://agent-ix/filament-core-data/FR-033", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-088", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-158", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-190", type: references }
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

### Functional Requirements

- [ ] **FR-033**: Emit versioned semantic-core schemas from the official TypeSpec source.
- [ ] **FR-088**: Index the 0.4.6 candidate schema set while preserving the published 0.4.5 set as immutable legacy data.
- [ ] **FR-158**: Rehearse the exact compiler source archive, bundle, canaries, corpus, rollback and assessment.
- [ ] **FR-190**: Give module authors a bundle whose versioned semantic-core references resolve offline.
- [ ] **FR-007, FR-024, FR-090, FR-151, FR-170, FR-171**: Preserve compatibility, artifact declarations, cross-language evidence and the authoritative release boundary.

### Non-Functional Requirements

- [ ] **NFR-040**: Bind each release artifact and observation to its exact source, toolchain and digest.

The local 0.4.6 candidate does not approve a public package version, compiler
release, tag, publication, canary or consumer migration.

## Dependency Graph

- `Task-150 -> Task-145`
  Reason: the compiler bundle must consume the frozen 0.4.6 candidate package, index and profile while retaining the exact 0.4.5 legacy set.
- `Task-145 -> Task-146 -> Task-147 -> Task-149`
  Reason: candidate qualification needs the staged archive, and release assessment needs both candidate and rollback observations.
- `Task-148 + Task-150 -> Task-149`
  Reason: final evidence assessment needs the authoritative boundary and the corrected, version-aligned artifact declarations.
- `Task-148` runs independently of `Task-150`, `Task-145`, `Task-146` and `Task-147` until its result joins Task-149.

## Quality Gates

Run focused regressions before the expensive archive rehearsal. Require the
candidate 0.4.6 package, namespace, generated IDs/references and index to agree;
preserve the published 0.4.5 package's exact 37 documents and semantics in a
separate versioned set. Require full-URI offline resolution without
cross-version aliasing. Keep the compatibility parser's single-file,
single-passing-test and malformed/multiple-report refusals strict while making
the pinned Vitest summary color-independent. Then retain the actual Linux x86-64
release evidence and all technical holds. Program qualification, publication,
canary and migration approvals remain separate owner decisions.

## Test Plan

### Unit Tests

- [ ] **Versioned semantic-core index and package checks** (FR-033, FR-088-AC-12, FR-088-AC-19): verify the 0.4.6 package, namespace, all 38 regenerated document IDs/references and index; compare the separate published 0.4.5 fixture's 37 documents byte-for-byte and by ID.
- [ ] **Versioned embedded-reader checks** (FR-190-AC-18): exercise exact-URI lookup for both sets, full offline references, a 0.4.6 `NotEnumValuesConstraint` positive case, a 0.4.5 negative case and an existing 0.4.5 declaration.
- [ ] **Compatibility summary parser checks** (FR-158-AC-10): require the updated exact `--no-color` invocation and one passing file/test under inherited `FORCE_COLOR`; continue rejecting absent, failed, duplicated or malformed reports.
- [ ] **Biome staging regression** (FR-190-AC-17): preserve pnpm path containment, copied regular-file layout and execution after source removal.

### Integration Tests

- [ ] **Candidate rehearsal** (FR-158, FR-190): run candidate and baseline from exact archives; exercise the real Linux bundle and author workflow; retain all stage outputs and holds.
- [ ] **AC16 corpus comparison** (FR-190-AC-16): compare every IR 2.0.0 fixture document for both Python targets against the complete locked environment, preserving fixture inventory and exact result statuses.
- [ ] **Consumer and rollback evidence** (FR-158, FR-171, NFR-040): bind canary packages, recovery, provenance and program assessments to exact subjects without treating owner decisions as technical evidence.

### Verification

- [ ] Validate the typed plan bundle and its requirement/task edges with Quire.
- [ ] Retain exact commands, candidate/baseline revisions, archive hashes, tool versions, logs and outputs for each rehearsal attempt.

## Remaining Work

### Track A: Critical Path (serial)
- **A1 = Task-150** Align candidate and legacy semantic-core artifact versions — exit: the 0.4.6 index and candidate schemas agree while published 0.4.5 remains frozen.
- **A2 = Task-145** Stage and install the compiler from an isolated archive — exit: the embedded reader resolves both version sets correctly and the color-stable author/corpus checks produce retained outcomes.
- **A3 = Task-146** Qualify the installed candidate and native archives — exit: candidate canaries and compiler-dependent comparisons are recorded against the staged candidate.
- **A4 = Task-147** Restore the local baseline and assess publication readiness — exit: rollback evidence is retained and the assessment separates technical results from owner decisions.
- **A5 = Task-149** Qualify exact release evidence — exit: exact-boundary and applicable evidence are reconciled into the final hold/go recommendation.

### Track B: Parallel (independent agent, can start now)
- **B1 = Task-148** Resolve the supported compiler generation — exit: an authoritative boundary is available for the final evidence assessment.

## Parallel Execution Summary

```text
Track A: Task-150 -> Task-145 -> Task-146 -> Task-147 -> Task-149
Track B: Task-148 -----------------------------------------> Task-149
```

## Task File Mapping

| Task | Track | Owns (references) | Verified by (verifies) | Status |
|---|---|---|---|---|
| Task-145 | A | FR-088, FR-158, FR-190 | FR-158-AC-10, FR-190-AC-17, FR-190-AC-18, TC-1422, TC-2440, TC-2606 | todo |
| Task-146 | A | FR-158 | TC-1423, TC-1425, TC-2442 | todo |
| Task-147 | A | FR-158 | TC-1424, TC-2441 | todo |
| Task-148 | B | FR-170 | TC-2480, TC-2481, TC-2482, TC-2483, TC-2484, TC-2485 | todo |
| Task-149 | A | FR-007, FR-158, FR-171, NFR-040 | TC-2486, TC-2487, TC-2488, TC-2489, TC-2490, TC-2491, TC-2492, TC-2498 | todo |
| Task-150 | A | FR-024, FR-033, FR-056, FR-065, FR-081, FR-085, FR-086, FR-087, FR-088, FR-090, FR-151, NFR-024, NFR-025, NFR-030 | FR-088-AC-12, FR-088-AC-19, TC-2493, TC-2494, TC-2495, TC-2496, TC-2497 | todo |

## Coordination Rules

Freeze the candidate source after the reviewed versioned-schema and embedded
reader fixes. Run focused tests once before the new full archive rehearsal. Keep
all failed historical runs and their bindings intact. Use one build slot at a
time and preserve outputs on the Linux execution host. Do not change the
catalog's qualified set or publication approval, publish a package, create a
release tag, or accept owner dispositions in this plan.
