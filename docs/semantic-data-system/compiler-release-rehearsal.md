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
Poetry, and Python 3.13. Keep rustup on `PATH` and leave `RUSTC` unset so each
archive uses the toolchain in its own `rust-toolchain.toml`. Use the same actual
Node version for the declaration-validator observation and the staged producer;
`pnpm-lock.yaml` does not pin a Node minor version. A bundle is staged on the
host it is for, and Linux x86-64 is the only one. Provision locked Cargo
packages for offline use. The rehearsal installs generator dependencies from
the archived Node and Python lockfiles. The Python canary installs its
dependencies with the hashes in the archived `poetry.lock`. The author workflow
builds `@agent-ix/semantic-core` from the candidate's archive with
`semantic-core-release`, at the version the author guide states, and downloads
it from a local server.

Set `CANDIDATE` and `ROLLBACK_BASELINE` to distinct Git revisions. Set
`REHEARSAL_OUT` to an unused directory outside the checkout with an existing
parent. Source archive staging, native artifacts, and restore checks run
before evaluation of the program evidence. The tracked
[evidence input copies](evidence/plat-254-293-1dcb/) are reproducible inputs,
not a complete run packet: they do not contain candidate packages,
`declaration-profile.json`, or the receipt. Assessment resolves artifact paths
from the parent directory of `program-evidence.json`, so copy these files into
the completed run directory before assessment and pass that copied file:

```sh
EVIDENCE_INPUTS=docs/semantic-data-system/evidence/plat-254-293-1dcb
DECLARATION_OBSERVATION="$EVIDENCE_INPUTS/ajv.json"
```

For another candidate, use its matching evidence inputs. Set
`DECLARATION_OBSERVATION` to the independent Ajv JSON observation for the exact
candidate archive. Its source revision and archive digest must match
`CANDIDATE` and the staged tar. The
[Declaration schema input contract](../../spec/functional/FR-088-ship-the-modular-kernel-json-schema.md)
defines the tracked producer, validator, and inventory that the rehearsal
records.

The retained run12 observation provides an example of the required binding.
These are its recorded summary fields:

```json
{
  "sourceRevision": "1dcb5e827020a8525c0f5265e1ec0477f170d0e1",
  "archiveSha256": "17c7268c0ab0931570129f2bea6e763e7ddd9902b7d5e9b3242822aa5b872784",
  "nodeVersion": "v26.15.1",
  "ajvVersion": "8.20.0",
  "compiledSchemaCount": 38,
  "socketAttempts": 0
}
```

The tracked `ajv.json` is the `DECLARATION_OBSERVATION` input. The staged run
records its resulting `declaration-profile.json`.

```sh
env -u RUSTC PATH="$HOME/.cargo/bin:$PATH" ix-build run \
  --ticket PLAT-254 --class block -- \
  cargo run --locked --offline -j 4 \
  -p agent-ix-semantic-compiler --bin release-rehearsal -- \
  "$CANDIDATE" "$ROLLBACK_BASELINE" "$REHEARSAL_OUT" \
  --declaration-validator-observation "$DECLARATION_OBSERVATION"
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
2. Copy the seven small tracked input files beside the receipt before
   assessment. The tracked folder is only a set of reproducible input copies;
   the run's package artifacts and declaration profile remain in
   `REHEARSAL_OUT`. Set `PROGRAM_EVIDENCE` to the copied file, never to the
   repository template path:

   ```sh
   cp "$EVIDENCE_INPUTS/program-evidence.json" "$REHEARSAL_OUT/program-evidence.json"
   cp "$EVIDENCE_INPUTS/initial-target-boundary.json" "$REHEARSAL_OUT/initial-target-boundary.json"
   cp "$EVIDENCE_INPUTS/profile-authority-gate.json" "$REHEARSAL_OUT/profile-authority-gate.json"
   cp "$EVIDENCE_INPUTS/consumer-census-refresh.md" "$REHEARSAL_OUT/consumer-census-refresh.md"
   cp "$EVIDENCE_INPUTS/business-1dcb-observation.md" "$REHEARSAL_OUT/business-1dcb-observation.md"
   cp "$EVIDENCE_INPUTS/ajv.json" "$REHEARSAL_OUT/ajv.json"
   cp "$EVIDENCE_INPUTS/decimal.json" "$REHEARSAL_OUT/decimal.json"
   PROGRAM_EVIDENCE="$REHEARSAL_OUT/program-evidence.json"
   ```

3. Submit a separate reviewed catalog change naming the exact staged
   commit, version, archive and receipt SHA-256 under the initial release ID.
   Record the review reference. Give the required matrix and family decisions
   their authoritative scope. Record the reviewed program evidence SHA-256
   when that file exists. The catalog can name an initial target with program
   evidence still pending.
4. Evaluate the retained run from both routes with the reviewed catalog
   available. Reassessment uses the retained archive and checked subjects.
   Keep the output directories fresh. Preserve the original run12 receipt,
   logs, and assessment unchanged; write any canonical-main reassessment to a
   new output directory such as `FRESH_OUT`.

```sh
env -u RUSTC PATH="$HOME/.cargo/bin:$PATH" ix-build run \
  --ticket PLAT-254 --class block -- \
  cargo run --locked --offline -j 4 \
  -p agent-ix-semantic-compiler --bin release-rehearsal -- \
  --assess "$REHEARSAL_OUT" "$ASSESSMENT_OUT" --program-evidence "$PROGRAM_EVIDENCE"

env -u RUSTC PATH="$HOME/.cargo/bin:$PATH" ix-build run \
  --ticket PLAT-254 --class block -- \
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

The compiler release route is
[`.github/workflows/compiler-release.yml`](../../.github/workflows/compiler-release.yml).
It runs from `main` and promotes the `semantic-compiler-v0.1.0` draft only
after the release metadata and the exact source, bundle and checksum assets
match the reviewed candidate manifest. The publish job requests only
`contents: write`. The workflow separately resolves
`refs/tags/semantic-compiler-v0.1.0^{commit}` from the full checkout, so an
annotated tag is peeled to its commit. Rust compares that resolved commit with
the archived candidate; GitHub release `targetCommitish` is retained only as
metadata and is not treated as the tag target. The versioned release manifest
lists the three asset names and digests. `release-rehearsal
--verify-publication-draft` checks the draft metadata, resolved tag commit,
asset set, file digests and `SHA256SUMS` before the workflow publishes it.

The [release decision record](evidence/plat-254-293-1dcb/release-decisions.json)
names compiler version `0.1.0`, Semantic IR `2.0.0`, the Linux x86-64 platform,
the `@agent-ix/semantic-core@0.4.6` prerequisite and four production canary
roles. It records the decision references. Canary execution and publication
remain pending until their evidence exists.

The optional `--publication-review FILE` must match an externally reviewed
subject in the catalog for the exact candidate. It records the `main` source
ref, workflow, GitHub Releases artifact, required `contents:write` operation,
effective permission and review reference. A missing route or unapproved
review holds publication.

The existing [`schema-release.yml`](../../.github/workflows/schema-release.yml)
name remains the npm Trusted Publisher identity. The `semantic-core` route
checks out the exact candidate commit, stages version `0.4.6`, verifies its
archive digest, and downloads the exact immutable workflow artifact by ID
with its files merged into the release directory. The workflow artifact zip
digest is not a release subject. The package file itself is rechecked against
the reviewed candidate digest before npm publication.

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
