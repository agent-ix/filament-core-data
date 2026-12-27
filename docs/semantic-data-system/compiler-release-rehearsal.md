# Semantic compiler release rehearsal

[FR-158](../../spec/functional/FR-158-rehearse-the-semantic-compiler-release.md)
qualifies the archived compiler for Semantic IR 2.0.0, and the command line
bundle that a module author receives under
[FR-190](../../spec/functional/FR-190-distribute-the-semantic-compiler-to-module-authors.md).
The local recovery
control is an earlier runnable compiler. The supported comparison boundary
comes from the reviewed catalog and can name a different release.

## Stage the candidate

Use the compiler repository on a Linux x86-64 host with the pinned Rust
toolchain, Git, GNU tar, gzip, curl, readelf, Bubblewrap, Node 26, pnpm, npm,
Poetry, and Python 3.13. A bundle is staged on the host it is for, and Linux
x86-64 is the only one. Provision locked Cargo packages for offline use. The
rehearsal installs generator dependencies from the archived Node and Python
lockfiles. The Python canary installs its dependencies with the hashes in the
archived `poetry.lock`. The author workflow builds `@agent-ix/semantic-core` from
the candidate's archive with `semantic-core-release`, at the version the author
guide states, and downloads it from a local server.

Set `CANDIDATE` and `ROLLBACK_BASELINE` to distinct Git revisions. Set
`REHEARSAL_OUT` to an unused directory outside the checkout with an existing
parent. Source archive staging, native artifacts, and restore checks run
before evaluation of the program evidence.

```sh
ix-build run --class block --units 4 --memory 16GiB -- \
  cargo run --locked --offline -j 4 \
  -p agent-ix-semantic-compiler --bin release-rehearsal -- \
  "$CANDIDATE" "$ROLLBACK_BASELINE" "$REHEARSAL_OUT"
```

A successful staging exit reports local technical execution. Read
`assessment.json` for the separate program and publication results. An
unavailable catalog or absent reviewed candidate target holds program
qualification while leaving the staged evidence available.

## Stage the release directory

`candidate/release` in the output holds what an author downloads: the bundle,
the source archive and `SHA256SUMS`. The rehearsal builds both commands from the
extracted source archive, adds the TypeSpec, Biome and Python packages they
load, and writes a notice for each component. Staging fails and names the cause
when:

- the [author guide](../author-a-module.md) advertises another set of hosts
- a component has no licence text, or a licence outside the FR-190 table
- a native file needs a later glibc than the guide states
- a command contains a build path or the building user's name

A package that ships no licence file takes its text from
`crates/semantic-compiler/src/bin/release-rehearsal/licences`. The text is tied
to one package version, so a version change needs a new check of the package's
own repository.

Every candidate check runs the executable inside the unpacked bundle. The
rollback baseline runs from its source tree, because an earlier revision can
lack a bundle.

The rehearsal then follows the author guide on the bundle, using the commands in
the guide's named blocks. Keep each block name when you edit the guide. A failed
step is recorded in the receipt and holds the technical result.

## Review the first supported generation

The launchers load the [catalog](support-catalog.json) from the canonical
protected default branch before offline evaluation. Catalog edits on the
candidate branch and caller-supplied evidence cannot select authority.

1. Keep the completed run and its `qualification-inputs.json`. The receipt
   names the staged subjects, the compiler archive SHA-256, source commit,
   version and tracked input paths. Preserve the original bytes.
2. Submit a separate reviewed catalog change naming the exact staged
   commit, version, archive and receipt SHA-256 under the initial release ID.
   Record the review reference. Give the required matrix and family decisions
   their authoritative scope. Record the reviewed program evidence SHA-256
   when that file exists. The catalog can name an initial target with program
   evidence still pending.
3. Evaluate the retained run from both routes with the reviewed catalog
   available. Reassessment uses the retained archive and checked subjects.
   Keep the output directories fresh.

```sh
ix-build run --class block --units 4 --memory 16GiB -- \
  cargo run --locked --offline -j 4 \
  -p agent-ix-semantic-compiler --bin release-rehearsal -- \
  --assess "$REHEARSAL_OUT" "$ASSESSMENT_OUT" --program-evidence "$PROGRAM_EVIDENCE"

ix-build run --class block --units 4 --memory 16GiB -- \
  make compatibility-gate CANDIDATE_RUN="$REHEARSAL_OUT" \
  RUN_DIR="$COMPATIBILITY_OUT" PROGRAM_EVIDENCE="$PROGRAM_EVIDENCE"
```

A subsequent target uses `--predecessor-run` or the equivalent
`PREDECESSOR_RUN` Make variable. Its receipt must match the last qualified
entry. Use `--historical` in either Rust command to reproduce an already
qualified entry without granting current qualification. An authorized
maintainer appends a candidate to the qualified list through a separate
catalog change after both technical and program results pass.

A catalog release entry carries `id`, `sourceRevision`, `compilerVersion`,
`archiveSha256`, `receiptSha256`, `reviewRecord`, optional
`programSha256` and `publicationSha256`, `requiredGates` and
`requiredMatrix`. Program evidence names `generation`, `candidateReceipt`,
`predecessorReceipt` (null for the initial target), `gates`, `matrix` and
`diffInputs` in the existing FR-051 evidence format. Every gate names its
family, affected target and applicability in the catalog. The program
observation supplies the reviewed disposition and exact retained artifact
subject. An inapplicable gate requires a reviewed `not-applicable`
observation supported by the exact release inventory. For the initial
target this applies to mapping and loss and Protobuf reservations. Every
matrix entry records the fixture and direction, expected
outcome or diagnostic, tools, profile, the exact artifact and locks.
Missing, mismatched and contradictory evidence holds.

The optional `--publication-review FILE` must match an externally reviewed
subject in the catalog for the exact candidate. It records required
operations, effective permissions, and required and effective scope
including issuer, source repository, source ref, workflow, registry and
artifact. A missing compiler route or unapproved review holds publication.
There is no compiler publication workflow in this qualification path.

## Retained evidence

- `provenance.json` identifies the staged subjects, installed executables
  and build inputs. `bill-of-materials.json` lists the resolved inputs
  and every component the bundle redistributes.
- The candidate's `corpus-bindings.json`, `differential.json`, native
  consumer logs and `schema-sites.json` record observations on installed
  artifacts. `compatibility-checks.log` records the archive's offline
  parity, schema-diff and generated-target checks. Retained logs from earlier
  rehearsals also record the Avro checks run by those source archives.
- The candidate's `python-route.json` has one row for each IR 2.0.0 document of
  `fixtures/semantic/v1` and Python target. It compares the bundle's Python
  packages with the complete locked environment. A model that needs a package the
  bundle leaves out is a difference, and its message names the package.
- `author-workflow.log` has the output of each author command. The outcome is in
  the receipt under `authorWorkflows`, bound to the bundle's SHA-256.
- `reproducibility.json` compares the five archive pairs after equal-input
  checks. `rollback.json` records two local restores and refusal to restore
  a substituted baseline. Both original archive subjects remain retrievable.
- `qualification.json` records catalog authority, structural result,
  release and runtime observations, and technical and program holds. A
  technical pass requires the checked receipt subjects and affirmative
  observations from the archived compatibility checks, native consumers,
  corpus, both schema sites, the Python comparison, reproducibility, and
  rollback. Missing or mismatched retained evidence is named in the hold. A
  strict report is present for an admitted adjacent pair only.
- `excluded-generation.json` carries the historical
  `semantic-kernel-v0.3.1` admission refusal and seven diagnostics. The
  historical exploratory diff is identified in
  [the compatibility record](compatibility-gate.md).

The archive and install test runs the same rehearsal. Set
`FCD_REHEARSAL_CANDIDATE`, `FCD_REHEARSAL_BASELINE` and
`FCD_REHEARSAL_OUTPUT` to the matching run inputs, then run the Cargo
`release_rehearsal` test with `--ignored --test-threads=4` through ix-build.
Set `FCD_REHEARSAL_VERIFY_RETAINED=1` to verify an already completed run's
result and subjects without repeating installation or builds.

The owner authorized migration under
[PLAT-301](https://linear.app/agent-ix/issue/PLAT-301). Publication and the
first-major freeze require the qualification evidence for the selected release.
