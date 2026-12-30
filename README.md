# Filament Core Data

[![Discord](https://img.shields.io/badge/Discord-Join%20us-5865F2?logo=discord&logoColor=white)](https://discord.gg/k8DVhuYBR2)

`filament-core-data` owns the semantic contract compiler and generated kernel
packages. The retired Avro compatibility boundary had zero in-scope readers at
its final census; it is no longer exported, generated, or released.

The durable design record is the
[semantic data system architecture](docs/semantic-data-system/index.md). It
defines authority, ownership, metamodel and package boundaries, projections,
compatibility, feasibility gates, and the staged non-disruptive roadmap.

The generated kernel packages under `packages/semantic-kernel/` are the
supported consumer surface. Their deterministic build and parity gates are
available through the repository Make targets.

## Reconciling shared artifacts during a merge or rebase

The person resolving the merge or rebase owns regeneration. Reconcile the
source registry in `crates/semantic-compiler/data/diagnostics.json` first.
Never combine the generated rows in
`docs/semantic-data-system/compiler-diagnostics.md` by hand. From the
repository root, regenerate from the combined registry and verify the result.

```sh
node scripts/build-compiler-docs.mjs
node scripts/build-compiler-docs.mjs --check
```

Stage the regenerated document alongside the registry. The conformance runner
derives coverage from the active adapters at check time. The compiler file
inventory and computed test matrix summary have been retired. Preserve the
authored rows in `spec/tests.md` and leave those three outputs untracked.

## Running tests locally

Install Node 26, Poetry and pnpm, then run `make install` from the repository
root. This creates the repository's `.venv` and installs the Node dependencies. Run
`make test` for the default test gate or `make test-all` when the Rust toolchain
is also available. Both commands check for Poetry and an executable
`.venv/bin/python` before running tests; the Node tests use that interpreter
for Python subprocesses. The named Node, Python, Rust, and SysML test targets
use the same prerequisite check. The SysML pilot check also requires the pinned
pilot and JRE under `SYSML_PILOT_CACHE` and reports any missing artifacts.

For kernel qualification, use Python 3.13 with the locked Poetry `dev` and
`python-backend` groups. The latter pins msgspec 0.21.1 and the exact
datamodel-code-generator Git revision. A cold install needs access to the
package index and GitHub. The generator and its advisory checks run offline
against installed distribution metadata and the checked-in advisory ranges.

The Python tests compare two temporary kernel generations with the committed
packages. The Rust suite runs the emitter CLI in a temporary repository to
check drift, regeneration and missing tooling. To repeat that check alone,
run `cargo test --locked -j 4 -p agent-ix-semantic-compiler --test kernel_emission -- --test-threads=4`
after `make install`.

The Rust workflow runs `make state-field-authoring` on both platforms. To
run it locally, set `FCD_STATE_FIELD_BUSINESS_MODULE` to the
`spec_objects_business/` directory of a business checkout at its current `main`
and `FCD_STATE_FIELD_PROCESS_MODULE` to `spec_artifacts_process/` of a process
checkout at its current `main`. The Rust workflow checks out both and prints
their commits.

## Quire record

The [Quire record package](packages/quire-record/README.md) carries shared
metadata and domain profiles independently of semantic-core. After
`pnpm install --frozen-lockfile`, regenerate its schema with
`pnpm exec tsp compile packages/quire-record` and
`pnpm exec biome format --write packages/quire-record/generated`.
Run `cargo run --offline --locked -j 4 -p agent-ix-semantic-schema --features release-tools --bin quire-record-release -- 0.1.0 target/record`
to verify and stage the npm archive locally. The release tool checks the
committed 0.1.0 baseline and sets the requested stable npm version in a
temporary directory. The record version stays at 1.0.0, and the enterprise
profile ships as 1.0.0 and 2.0.0.

The release owner dispatches **Quire Record Release** on main. This workflow
publishes a checked subpackage archive like the sibling schema release.
The shared module workflow expects a package at the repository root.
It publishes to the internal npm unless `npmjs` is picked for that run. The steps
below are for `npmjs`.

1. For the first publication, grant the repository access to the organization
   `NPM_TOKEN` secret. Enter `0.1.0` and enable **bootstrap**. Confirm that
   npm reports `0.1.0` as `latest`.
2. Peter configures the package's GitHub trusted publisher on npmjs.com for
   `agent-ix/filament-core-data`, workflow `quire-record-release.yml`, without
   an environment.
3. Once Peter confirms that setup, dispatch again with `0.1.1` and
   **bootstrap** off. Verify the trusted publication on npm. Leave
   **bootstrap** off for all subsequent stable versions.

Neither staging nor publication creates Git tags.
