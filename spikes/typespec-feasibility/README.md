# TypeSpec feasibility spike

> **Historical evidence (2026-08-30).** The decision this spike informed is
> recorded in
> [ADR-0005](../../docs/semantic-data-system/adr/0005-typespec-structural-source.md):
> TypeSpec is selected as the structural schema source. `report.md` and
> `evidence/capabilities.json` are frozen outputs of `run-experiment.mjs`; their
> "hold" recommendation and the "unfunded compensation" pass rule were authored
> during the spike, are not the ADR rule, and were rejected by the owner on
> [issue #4](https://github.com/agent-ix/filament-core-data/issues/4).

PLAT-17 retired the `emit-ir` command. The replay uses the committed 1.0
prototype IR, TypeScript and Rust source, and the original record in
`evidence/custom.json`. It still compiles the archived TypeScript and Rust
outputs, runs their consumers, and regenerates the official emitter and
Python outputs. The supported `compile` command writes Semantic IR 2.0.0.

This directory is an isolated, unpublished experiment for
[`filament-core-data#4`](https://github.com/agent-ix/filament-core-data/issues/4).
It may contain pinned TypeSpec sources, a disposable custom emitter, generated
experimental packages, native consumers, fixtures, raw outputs, and normalized
evidence. Nothing here is a current shared contract or production package.
All original Agent IX source and generated source in this spike is licensed
AGPL-3.0-only under the repository license; third-party tools retain their
upstream licenses.

The experiment must preserve four evidence layers:

1. `packages/` — modular authored TypeSpec sources and explicit mappings.
2. `generated/official/` — immutable output from official TypeSpec emitters.
3. `generated/custom/` — semantic IR and disposable native/projection output.
4. `evidence/` — exact tools, commands, results, limitations, compatibility,
   clean-run fingerprint, recommendation inputs, and validation.

From the repository root, install the Node dependencies from `pnpm-lock.yaml`
and provision the repository-local Python 3.13 environment from `poetry.lock`:

```sh
pnpm install --frozen-lockfile
POETRY_VIRTUALENVS_IN_PROJECT=true poetry env use python3.13
POETRY_VIRTUALENVS_IN_PROJECT=true poetry install
```

The Rust compiler and the crates named in `generated/custom/rust/Cargo.lock`
must be available in the local Cargo cache for the offline Rust checks. The
runner uses the repository's `.venv` for Python generation and consumers.

Run `pnpm run spike:typespec:check` from the repository root to regenerate in a
temporary directory and compare the results with the checked-in evidence.
`pnpm run spike:typespec` updates the retained output in this directory.

The acceptance report classifies every capability as `pass`, `partial`,
`fail`, or `not-applicable`. The spike never publishes, updates a catalog,
replaces Avro, changes a consumer, or promotes an ADR.
