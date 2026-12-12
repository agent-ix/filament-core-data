---
id: NFR-039
title: "Change-set gates measured from history"
type: NFR
relationships:
  - target: "ix://agent-ix/filament-core-data/NFR-021"
    type: "depends_on"
---
# NFR-039: Change-set gates measured from history

## Statement

When a change-set gate is in scope under NFR-043, the gate SHALL resolve both
ends of its range from history so it checks the same change before and after
merge.

## Scope

[NFR-043](./NFR-043-retire-the-per-ticket-changed-path-gates.md) retired the
per-ticket gates. No in-scope gate remains in this repository. TC-1578 records
the inspection for that disposition. The criteria below apply when an in-scope
gate exists.

## Rationale

This requirement answers [filament-core-data#51](https://github.com/agent-ix/filament-core-data/issues/51), which records
the non-disruption suites baselining their gates on a moving trunk.

A merged change's path set is a fixed historical fact. Encoding it as a live
computation against a moving reference degrades in four distinct ways, and this
repository has now been dragged back by every one of them:

- a **negative prohibition** over a range that empties on merge passes vacuously
  — the gate does not go red, it goes quiet, and a green suite is then evidence
  of nothing;
- a **positive assertion** over that same empty range fails immediately, on a
  branch that did nothing wrong;
- a **baseline read from the trunk at run time** compares the branch to itself;
- a range **fixed at its base but open at its head** annexes every later
  ticket's work and then fails the earlier ticket for it.

Issue #20 found a fifth: a *tree* diff over a range annexes the trunk when the
branch merged it. A sixth is recorded here, because it is the one a range fix
alone does not catch — a gate may pin its range correctly and still compare the
historical hunk against the **working tree**, which silently converts "this is
what the change did" into "no later ticket may edit these lines".

The cost is not theoretical. Six gates were repaired in one sitting, across two
languages, each red or vacuous for a reason unrelated to the change under test:
two suites resolving `main...HEAD`, one resolving `merge-base HEAD main`, one
comparing a frozen hunk to the working tree, and one reading a directory that no
commit contains. A gate that reds for an unrelated reason trains its readers to
discount it, which costs more than the gate was ever worth.

The retired implementation used the commit that added a sentinel artifact as
a history anchor. An artifact introduced by a change can still be found after
its branch is deleted or its commits are squashed.

## Measurement and Evaluation

For in-scope gates, evaluate the following metrics.

| Metric | Target | Threshold | Method |
|--------|--------|-----------|--------|
| Change-set gates resolving a moving ref | 0 | 0 | Analysis |
| Change-set gates comparing a historical fact to the working tree | 0 | 0 | Analysis |
| Change-set gates that pass over an empty set | 0 | 0 | Analysis |
| Gates failing on a clean checkout for a reason outside the change | 0 | 0 | Test |
| Duplicate implementations of the same range-resolution rule across in-scope gates | 0 | 0 | Inspection |

## Verification

While no gate is in scope, verify the retirement through NFR-043-AC-1.

For any in-scope gate, inspect both range endpoints and check where it reads
the sides of a historical comparison. Exercise the gate on a clean checkout,
with an unrelated later commit, and with a missing history anchor. When
multiple in-scope gates use the same range-resolution rule, verify that they
share its implementation.

## Acceptance Criteria

| ID | Criteria | Verification |
|----|----------|--------------|
| NFR-039-AC-1 | An in-scope gate resolves both endpoints from history and uses no moving ref as a range endpoint. | Analysis |
| NFR-039-AC-2 | When an in-scope gate cannot locate a declared history anchor, it fails and names that anchor. | Test |
| NFR-039-AC-3 | For an in-scope gate, a commit landing after the resolved range leaves the measured path set unchanged. | Test |
| NFR-039-AC-4 | When an in-scope gate compares a historical hunk, it reads the other side at that hunk's commit. | Analysis |
| NFR-039-AC-5 | If multiple in-scope gates use the same range-resolution rule, they share one implementation of that rule. | Inspection |
| NFR-039-AC-6 | An in-scope gate passes on a clean checkout of a conforming change without repository state beyond the commit under test. | Test |

## Dependencies

- **Upstream**: [NFR-021](./NFR-021-non-disruptive-compiler-core.md), the first of the per-ticket non-disruption requirements
- **Downstream**: [NFR-043](./NFR-043-retire-the-per-ticket-changed-path-gates.md), which retires per-ticket path measurements
