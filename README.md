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

Install Poetry and pnpm, then run `make install` from the repository root. This
creates the repository's `.venv` and installs the Node dependencies. Run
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

## Quire record

The [Quire record package](packages/quire-record/README.md) carries shared
metadata and domain profiles independently of semantic-core. After
`pnpm install --frozen-lockfile`, regenerate its schema with
`pnpm exec tsp compile packages/quire-record` and
`pnpm exec biome format --write packages/quire-record/generated`.
Run `cargo run --offline --locked -j 4 -p agent-ix-semantic-schema --features release-tools --bin quire-record-release -- 1.0.0 target/record`
to verify and stage the npm archive locally. Use the version committed
in `packages/quire-record/package.json` and in the model's schema ID.

The release owner dispatches **Quire Record Release** on main.

1. Grant this repository access to the organization `NPM_TOKEN` secret.
   Select **first_publish** and enter `1.0.0-rc.0`. This one-time bootstrap
   changes only the npm version in a temporary package. It uses the
   `bootstrap` dist-tag and keeps the 1.0.0 schema ID.
2. Confirm the prerelease on npm and configure the package's GitHub trusted
   publisher for `agent-ix/filament-core-data`, workflow
   `quire-record-release.yml`, without an environment.
3. From the same main revision, dispatch again with `1.0.0` and
   **first_publish** off. Verify the trusted publication and the `latest`
   version on npm. Use this OIDC path for all later committed versions.

Record each released commit with a separate `quire-record-vX.Y.Z` tag.
A tag alone never triggers publication.
