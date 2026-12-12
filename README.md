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

## Running tests locally

Install Poetry and pnpm, then run `make install` from the repository root. This
creates the repository's `.venv` and installs the Node dependencies. Run
`make test` for the default test gate or `make test-all` when the Rust toolchain
is also available. Both commands check for Poetry and an executable
`.venv/bin/python` before running tests; the Node tests use that interpreter
for Python subprocesses. The named Node, Python, Rust, and SysML test targets
use the same prerequisite check. The SysML pilot check also requires the pinned
pilot and JRE under `SYSML_PILOT_CACHE` and reports any missing artifacts.

## Quire record

The [Quire record package](packages/quire-record/README.md) carries shared
metadata and domain profiles independently of semantic-core. After
`pnpm install --frozen-lockfile`, regenerate its schema with
`pnpm exec tsp compile packages/quire-record` and
`pnpm exec biome format --write packages/quire-record/generated`.
Run `cargo run --offline --locked -j 4 -p agent-ix-semantic-schema --features release-tools --bin quire-record-release -- 1.0.0 target/record`
to verify and stage the npm archive locally. Use the version committed
in `packages/quire-record/package.json` and in the model's schema ID.

The release owner dispatches **Quire Record Release** on main. For 1.0.0
only, grant this repository access to the organization `NPM_TOKEN` secret
and select **first_publish**. Confirm the version on npm and configure the
package's GitHub trusted publisher for `agent-ix/filament-core-data`,
workflow `quire-record-release.yml`, without an environment. For the next
committed version, leave **first_publish** off and verify the trusted
publication on npm. Record each released commit with a separate
`quire-record-vX.Y.Z` tag. A tag alone never triggers publication.
