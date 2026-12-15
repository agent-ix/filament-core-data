# Semantic compiler release rehearsal

[FR-158](../../spec/functional/FR-158-rehearse-the-semantic-compiler-release.md)
qualifies the compiler for Semantic IR 2.0.0. Use a candidate source revision,
an earlier compatible compiler revision for local recovery, and the published
predecessor for compatibility comparison. These refs can identify different
commits.

## Run

Use the compiler repository on a host with Rustup, the pinned Rust toolchain,
Git, tar, Node, pnpm, npm, Poetry, and Python 3.13. The extraction, build and
generation processes use macOS `sandbox-exec` or Linux Bubblewrap to deny access
to the source checkout. The command stops if it cannot establish isolation.
Provision the Cargo dependency cache for offline builds. The rehearsal installs
the Node and Python generator dependencies from the archived lockfiles.

Run from the compiler checkout. Set `CANDIDATE`, `ROLLBACK_BASELINE`, and
`PUBLISHED_PREDECESSOR` to Git refs. Set `REHEARSAL_OUT` to a new directory whose
parent exists outside the checkout.

```sh
ix-build run --class point --units 4 --memory 16GiB -- \
  rustup run 1.100.0 cargo run --locked --offline -j 4 \
  -p agent-ix-semantic-compiler --bin release-rehearsal -- \
  "$CANDIDATE" "$ROLLBACK_BASELINE" "$PUBLISHED_PREDECESSOR" "$REHEARSAL_OUT"
```

The exit status reports local check execution. Read `assessment.json` for the
publication recommendation, including holds when local checks pass. The
rehearsal neither publishes nor removes registry artifacts.

The optional `--program-evidence FILE` takes the reviewed PLAT-293 disposition
as JSON. Use `candidateRevision`, `candidateIrSha256`, `publishedPredecessor`,
and `predecessorIrSha256` from the actual comparison boundary, a `disposition`
of `pass`, `hold`, `conditional` or `unknown`, an `openFindings` array, and the
`reviewRecord` reference. A compiler structural diff supplies only one part of
that program disposition.

The optional `--publication-review FILE` takes a `candidateRevision`, `route`,
`neededOperations` and `effectivePermissions` arrays, `trustScope`, `approved`
boolean, and `reviewRecord` reference. Use the recorded review of the compiler
publication route. The schema and kernel release workflows serve separate
artifacts. Without the compiler route and its permissions review, release
remains on hold.

## Evidence

- `provenance.json` records each staged source and native archive subject, the
  installed executables, the compiler and backend identities, and build input
  fingerprints. `bill-of-materials.json` carries the resolved dependency data.
- `candidate/corpus-bindings.json` identifies the binaries the registered
  adapters ran. `candidate/differential.json` and `candidate/schema-sites.json`
  carry the independent comparisons.
- `reproducibility.json` compares the final compiler source archive, Rust
  crate, npm tarball and Pydantic wheel across two staging directories. Native
  consumer logs live under each candidate package's `consumer/` directory.
- `rollback.json` records restoration after both candidate checks, including
  the forced command failure. The selection records end at the runnable
  baseline. Withdrawal prevents fresh candidate selection and keeps both
  archive subjects available.
- `changes.txt` captures the Git change range across the local release pair.
  `strict-comparison.stderr` records predecessor admission errors when the
  current reader refuses the published artifact.
