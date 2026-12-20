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

- A verified catalog snapshot supplied by the trusted launch stage of each
  command from the fixed path at the canonical repository's protected
  default branch.
- The staged candidate subjects and any proposed comparison evidence.

## Outputs

- An authority record with the resolved upstream commit and
  applicable boundary, or a hold with the unresolved authority check.

## Behavior

- At launch, each command's trusted Rust launcher SHALL resolve the canonical
  `agent-ix/filament-core-data` upstream protected `refs/heads/main`
  independently of the candidate, local refs and submitted evidence.
- When the launcher resolves the upstream commit, it SHALL load the fixed
  catalog path from that Git commit and pass the verified snapshot as an
  internal typed input to the shared offline resolver.
- The offline resolver SHALL use only that launch-time input for authority.
  The parity harness runs with network access denied. The extracted archive
  runs without checkout access.
- If launch-time authority cannot be established, then both routes SHALL
  report an authority hold and allow local observation collection.
- The catalog SHALL name one active generation, its initial release ID,
  an ordered list of qualified releases, and at most one reviewed
  qualification target.
- The catalog SHALL identify each named release by its release ID, version,
  source commit, compiler archive, admitted IR, schemas, targets, lock inputs
  and review record. Git-tracked inputs use their commit and repository path.
  Staged artifacts use the existing verified external artifact subjects.
- The catalog SHALL declare the required matrix rows and promised outcomes
  for the reviewed qualification target under
  [FR-171](./FR-171-qualify-the-supported-compiler-generation.md).
- If catalog identities are invalid, then the resolver SHALL hold before pair
  selection with an invalid-catalog reason. Release IDs
  and complete release subjects are unique. A target is absent from the
  qualified line. The first entry of a nonempty line matches the initial ID.
- When the line is empty and the reviewed target matches the initial release
  ID and all staged subjects, the shared resolver SHALL select an initial
  boundary without a predecessor.
- When the line has qualified entries, the shared resolver SHALL require the
  staged candidate to match the new reviewed target and select the last
  qualified entry in that generation as its predecessor.
- When a historical reproduction names a previously qualified entry, the
  shared resolver SHALL select its predecessor by its recorded position.
  The result is historical and does not qualify a current target.
- When the initial line is empty, the rehearsal SHALL allow an archive
  evidence-collection run before a qualification target has been reviewed.
  This run records staged subjects and its pending authority.
- When maintainers propose an initial target, they SHALL submit a separate
  catalog change naming the previously staged subjects. The subsequent
  qualification evaluates the same retained bytes against the reviewed
  catalog snapshot.
- When the candidate has passing technical and program results under
  [FR-171](./FR-171-qualify-the-supported-compiler-generation.md), authorized
  release maintainers SHALL use a separately approved catalog change to
  append that candidate to the qualified line and remove its target entry.
  That decision governs predecessor selection within the line.
  It confers no public version, publication route, freeze or migration
  approval.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-170-CON-1 | The resolver SHALL accept authority only from the trusted runner and canonical ref. Caller-selected files or refs, the staged source tree, and an earlier catalog snapshot confer no current authority. | Integrity | Test |
| FR-170-CON-2 | The release and compatibility routes SHALL use the same resolver. | Consistency | Test |
| FR-170-CON-3 | The resolver SHALL exclude semantic-kernel-v0.3.1 at aa03bc4cfb19773e037df979a43161fd8fa5491d from the supported generation. | Compatibility | Test |
| FR-170-CON-4 | The two commands SHALL leave the authoritative catalog unchanged. | Integrity | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-170-AC-1 | Both launchers hand off the resolved upstream commit's catalog and both commands establish the same pair with matching staged subjects. Parity runs with the network denied and archive checks run with the original checkout unavailable. Each route records the resolved commit. | Test |
| FR-170-AC-2 | Both routes hold and record local observations for absent authority, a stale or substituted catalog, a catalog with ambiguous releases, or a well-formed record about real artifacts outside the current catalog. | Test |
| FR-170-AC-3 | With an empty line, evidence collection stages the candidate before any reviewed target exists. A separately reviewed catalog change names the retained artifact. Both routes evaluate that artifact without rebuilding it, and final assessment reports each technical and program result. The commands leave the catalog unchanged. A technical pass with a program hold is ineligible for qualified append. A separate authorized catalog review appends an eligible target and makes it the predecessor for the next target. | Test |
| FR-170-AC-4 | Both routes select the immediate qualified predecessor for a subsequent target. A substituted earlier qualified release, the candidate itself, an initial claim, a different generation, or different subject bytes holds. | Test |
| FR-170-AC-5 | A previously qualified entry can reproduce its own recorded pair. That result carries the historical label and the current assessment remains held unless the current target has applicable evidence. | Test |

## Dependencies

- **Upstream**: [NFR-044](../non-functional/NFR-044-preserve-semantic-ir-revision-compatibility.md).
- **Downstream**: [FR-171](./FR-171-qualify-the-supported-compiler-generation.md),
  [FR-158](./FR-158-rehearse-the-semantic-compiler-release.md).
