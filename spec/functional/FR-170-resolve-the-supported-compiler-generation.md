---
id: FR-170
title: "Resolve the supported compiler generation"
type: FR
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/US-009"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/NFR-044"
    type: "depends_on"
---
# FR-170: Resolve the supported compiler generation

## Description

The release and compatibility commands SHALL derive the applicable Semantic
IR 2.0.0 release pair from one release-maintainer-reviewed support catalog.
[PLAT-254](https://linear.app/agent-ix/issue/PLAT-254) and
[PLAT-293](https://linear.app/agent-ix/issue/PLAT-293) govern this decision.

## Inputs

- The fixed catalog path at the authoritative default branch of
  `agent-ix/filament-core-data`, resolved from the protected upstream
  `refs/heads/main` by the trusted runner.
- The staged candidate subjects and any proposed comparison evidence.

## Outputs

- An authority record with the resolved branch commit, catalog digest, and
  applicable boundary, or a hold with the unresolved authority check.

## Behavior

- The trusted runner SHALL resolve the current authoritative ref from the
  canonical remote independently of the candidate source and submitted evidence.
- When the trusted runner resolves the ref, it SHALL read the fixed catalog
  path from that immutable commit for the duration of the run.
- If the authoritative ref or corresponding catalog cannot be verified,
  then both routes SHALL record an authority hold. Local evidence collection
  may continue in the rehearsal.
- The catalog SHALL name one active generation, its initial release ID,
  an ordered list of qualified releases, and at most one reviewed
  qualification target.
- Each named release SHALL identify its release ID and version, source
  commit, compiler archive, admitted IR, schemas, target/backend/profile,
  dependency locks, and review record. Archive, IR, schema, target
  artifacts and lock subjects carry exact SHA-256 values.
- When the line is empty and the reviewed target matches the initial release
  ID and all staged subjects, the shared resolver SHALL select an initial
  boundary without a predecessor.
- When the line has qualified entries, the shared resolver SHALL require the
  staged candidate to match the new reviewed target and select the last
  qualified entry in that generation as its predecessor.
- When a historical reproduction names a previously qualified entry, the
  shared resolver SHALL select its predecessor by its recorded position.
  The result is historical and does not qualify a current target.
- When maintainers establish the initial target, they SHALL stage its exact
  subjects before separately reviewing its catalog entry. Review evaluates
  the retained bytes without changing the staged revision. The catalog
  records a qualified entry only after technical acceptance under
  [FR-171](./FR-171-qualify-the-supported-compiler-generation.md).

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-170-CON-1 | The resolver SHALL accept authority only from the trusted runner and canonical ref. Caller-selected files or refs, the staged source tree, and an earlier catalog snapshot confer no current authority. | Integrity | Test |
| FR-170-CON-2 | The release and compatibility routes SHALL use the same resolver. | Consistency | Test |
| FR-170-CON-3 | The resolver SHALL exclude semantic-kernel-v0.3.1 at aa03bc4cfb19773e037df979a43161fd8fa5491d from the supported generation. | Compatibility | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-170-AC-1 | Both routes establish the same generation and pair from the current catalog. Each records the resolved catalog commit and digest and matches the staged subjects. | Test |
| FR-170-AC-2 | Both routes hold for absent authority, stale or substituted catalog bytes, or a well-formed record about real artifacts outside the current catalog. | Test |
| FR-170-AC-3 | An evidence-collection run with an empty line and no approved target records local subjects and holds. Both routes accept the initial boundary only after independent catalog review pins those exact subjects. | Test |
| FR-170-AC-4 | Both routes select the immediate qualified predecessor for a subsequent target. A substituted earlier qualified release, the candidate itself, an initial claim, a different generation, or different subject bytes holds. | Test |
| FR-170-AC-5 | A previously qualified entry can reproduce its own recorded pair. That result carries the historical label and the current assessment remains held unless the current target has applicable evidence. | Test |

## Dependencies

- **Upstream**: [NFR-044](../non-functional/NFR-044-preserve-semantic-ir-revision-compatibility.md).
- **Downstream**: [FR-171](./FR-171-qualify-the-supported-compiler-generation.md),
  [FR-158](./FR-158-rehearse-the-semantic-compiler-release.md).
