# Compatibility gate evidence for PLAT-293

The release compatibility gate now reads the reviewed
[supported-generation catalog](support-catalog.json). Assess a retained
compiler run using the [release rehearsal procedure](compiler-release-rehearsal.md).
The published v0.3.1 generation below is excluded from the supported matrix.
Its strict admission result and exploratory report remain historical evidence.
The owner authorized migration on December 26, 2026. Candidate qualification
and the first-major freeze still require evidence for the exact release.
[PLAT-301 owner decision](https://linear.app/agent-ix/issue/PLAT-301#comment-07eeed75)

## Initial target scope

The initial compiler target covers Rust, TypeScript, Python Pydantic and
JSON Schema. The four active consumer dispositions are for Filament Contract
Codegen, Quire, Quoin and Business Spec Objects. Each applicable consumer
still needs evidence for the exact release boundary. Mapping and loss and
Protobuf reservations require reviewed inapplicability dispositions for the
initial target inventory. Hosted Filament and retired Avro are outside the
current program scope. [Owner scope decision](https://linear.app/agent-ix/issue/PLAT-293)

## Current candidate

The candidate under PLAT-293 is
`ced6fc616ac2394c6494105d583f9f4e2d4e3c92`. The program result is **HOLD**.
The [release rehearsal](compiler-release-rehearsal.md) has not run on this
candidate and is owed before release, so no receipt, matrix observation or
gate evidence exists for it. The catalog still names the earlier candidate
`cc203302fa284eb087daa5ea5c1f5d3205e482f9`, whose evidence does not apply to
this one.

## Excluded generation consumer census

The lock and manifest review below searched the exact excluded tag and
commit and the Rust/npm semantic-kernel package identities. The four
compiler and schema consumers had no direct pin to that generation in the
inspected revisions. A deployed artifact or transitive wire dependency
requires separate evidence.

| Consumer snapshot | Observed lock boundary |
|---|---|
| [Filament Contract Codegen](https://github.com/agent-ix/filament-contract-codegen/blob/403ef7669ffbc0bef9600fcb98a0c9814bd005c5/Cargo.lock) | Compiler frontend and IR at FCD `eaf21daab6ff129cccc410af984f26455f97e398`, schema at `18ea589c4154d7f9be37e4dfb60bc53e8b58bc20`. |
| [Quire](https://github.com/agent-ix/quire-rs/blob/dd5813603e0d0c5f2de06c890782c2157d755d3d/Cargo.lock) | FCD schema at `0c557b802b2eac3448c275d1c6f6fd903f6da75f`. |
| [Quoin](https://github.com/agent-ix/quoin/tree/4c5724ae5a9560ca95ab726e8c0e81bec1814077) | semantic-core npm 0.4.3, semantic-schema npm 0.5.0, FCD schema at `0c557b802b2eac3448c275d1c6f6fd903f6da75f`, `81fedf14861388990cfd06c917c6d026ffb42a26` and `ebd2d68a0d7016080be615cf3cfaf8d73feefe71`. |
| [Business spec objects](https://github.com/agent-ix/spec-objects-business/tree/d047b56ffe18355962209bee55e5d0244ff88751) | semantic-core npm 0.4.5. `Makefile` builds the compiler's `module-package` tool from FCD `ced6fc616ac2394c6494105d583f9f4e2d4e3c92` for native declaration packages. |

A deployment still using the excluded IR would encounter the strict
admission failures below. The source locks establish the inspected pins.
Reader/writer behavior, upgrade and rollback require observations of their own.

## Historical predecessor comparison

Measured on 2026-12-14. **Promotion holds.** The candidate's four kernel
emitters agreed on all 115 payloads. The strict gate refused the published
kernel v0.3.1 predecessor under current IR admission. An exploratory diff
also found structural breaks, including the new requirement for
`OperationDecl.params` and the change of `DefaultDeclValue` from record to scalar.

## Locked inputs

| Input | Revision or version |
|---|---|
| Published baseline | [`semantic-kernel-v0.3.1`](https://github.com/agent-ix/filament-core-data/tree/semantic-kernel-v0.3.1), commit `aa03bc4cfb19773e037df979a43161fd8fa5491d` |
| Candidate packages and fixtures | [`81c10c4492584ccdbb46865eddba4aaf3c15e1ee`](https://github.com/agent-ix/filament-core-data/tree/81c10c4492584ccdbb46865eddba4aaf3c15e1ee), kernel package 0.3.1 and IR contract 2.0.0 |
| Semantic schemas | `schema/semantic/v1` Git tree `015731640726baf6fb9d36f8a29f063642d947ad`, Rust schema crate 0.3.1 and npm schema package 0.6.0 |
| Generated kernel inputs | `packages/semantic-kernel` Git tree `4b93af7f70de98b6e46e8eb16d30aae094f56798`, semantic-core 0.4.4 |
| Compiler and gate implementation | [`2204541b7735bbbae6d58d8b864e9dc21536fe74`](https://github.com/agent-ix/filament-core-data/tree/2204541b7735bbbae6d58d8b864e9dc21536fe74), native compiler 0.1.0, extraction frontend 0.2.2, semantic IR crate 0.1.2, Quire 0.68.1 at `600f80c33a09757a7f81e466966a086ed5e15696` |
| Rust and codecs | Rust/Cargo 1.100.0, `aarch64-apple-darwin`, serde 1.0.228, serde_json 1.0.151 and apache-avro 0.20.0 |
| TypeScript and JSON Schema | Node 26.13.1, pnpm 10.33.4, TypeSpec compiler and JSON Schema emitter 1.15.0, Ajv 8.20.0 |
| Python | CPython 3.13.13, Poetry 2.5.1, Pydantic 2.12.5 and datamodel-code-generator `0.83.1.dev61+g8ea978daa` at `8ea978daa62097e23885b34e4003ea38edf35319` |

| File | SHA-256 |
|---|---|
| Published `packages/semantic-kernel/semantic-ir.json` | `84796a9081440b74226c2282c609719bd27cde2afccbfacffb8e9dacbd24cd0e` |
| Candidate `packages/semantic-kernel/semantic-ir.json` | `5cfab0eab5f0bf645c4ca3369751fff32ea1b765dcc19dc8ebc903b21b8efdeb` |
| Candidate `packages/semantic-kernel/bundle.json` | `b0d1817659e8cdaf461c51e4a6118ed2868d27e304ee5cbbfdccd1b3ff56d5d0` |
| `Cargo.lock` | `3e52875c7e7839ae011441fed576063c981f952bd1f0fb155c6adaddcafca79a` |
| `pnpm-lock.yaml` | `010826fae94c58c2d463dc9dae7e3d3ed40b98da3ee8ed5fbf290242375c6945` |
| `poetry.lock` | `eafe33c214fc7081caa370fbdab94195ed01d7431e18cf8eafa75443798a7e71` |
| `packages/semantic-kernel/parity/emitters/rust/Cargo.lock` | `dd62f4c93056dfa1a15fbfb5b0ad179d7c95e292402c9654c7feb74a8577f0c2` |

## Gate results and reproduction

At the recorded historical implementation revision, install the Node and
Python test environments from their checked-in lockfiles,
using the same `.venv` setup as `make test-python`. Run from the checkout
containing this record with the pinned Rust toolchain and local published tag.
Choose an unused run directory with an existing parent. The gate creates the
directory, resolves and records the tag's commit, and extracts the IR from that
commit. The retained run used the published commit and IR digest listed above.

```sh
ix-build run --class point --units 4 --memory 16GiB -- make compatibility-gate BASELINE_TAG=semantic-kernel-v0.3.1 RUN_DIR=/tmp/plat-293-replay
cat /tmp/plat-293-replay/baseline-commit.txt
shasum -a 256 /tmp/plat-293-replay/baseline.json
```

| Check | Observation |
|---|---|
| Live kernel parity | 115/115 on Rust, TypeScript, JSON Schema and Pydantic BaseModel. Zero divergence rows or unadjudicated outcomes. The kernel goldens exercise rejection and cases without a record policy. |
| Generated target verdicts | Rust, TypeScript, JSON Schema, Pydantic BaseModel and Pydantic dataclass matched the checked-in expectations for 853 fixture rows with zero registered differences. Four subset-violation diagnostics matched across targets. The unknown-required-extension diagnostic belongs to the Rust envelope check. |
| Schema diff and diagnostic fixtures | All 39 published diff cases retained their dispositions and families. The CLI held conditional and unknown comparisons, rejected inadmissible inputs on both sides, and refused existing reports in strict mode. TC-298 retained the extension and package-dependent diagnostic codes. |
| Record unknown policy (GAP-010) | The compiler and Rust IR reader agree on all ordered policy pairs, matching the TypeScript and oracle rule. A move to `reject` is breaking. Other moves between distinct policies are conditional. The corpus verdicts and corpus version remain applicable. |
| Governed Avro projection | The active projection fixture verifies field mapping, old-writer/new-reader resolution and the declared reader default. It refuses incompatible schemas and an omitted required correspondence. |
| Legacy Avro package bridge | The removal check passed. The [retirement record](legacy-avro-retirement.md) carries the historical census and owner decision. Two downstream repositories still declare the retired package and import its bindings in contract tests. Their runtime Avro use and cutover remain unverified. |
| Published baseline admission | A separate admission check accepted the candidate. The strict diff exited 1 with seven [baseline schema violations](evidence/plat-293-baseline-admission.json), including removed digest members and the disallowed `number` scalar. The fresh run directory contains no `kernel.json`. |
| Exploratory comparison | General diff on those exact inputs retained a [structural report](evidence/plat-293-kernel-diff.json). Consumer evidence was `unknown`. Of 48 changes, 29 were breaking and 19 unknown. |

The exploratory report is the observation from the recorded implementation.
The corpus 7.0.0 replay classifies unadmitted predecessor operands without a
provable witness as unknown. It still reports a breaking aggregate. The strict
gate refuses the predecessor before classification.

The diff report records unresolved gates for profiles and authority, mappings
and loss, constraint vocabulary and kernel scalars, generated APIs, and Protobuf
reservations. The kernel comparison supplies no observed downstream consumer
policies or per-target release-diff dispositions. Corpus 6.0.0 settles the
optional-payload rule. A widened integer, decimal or string length bound is
`conditional`, except that a string length bound which was only removed is
`additive`. Open contract gaps are in the
[gap register](../../conformance/contract-gaps.json).
An admitted patch or additive pair would pass the bounded structural check.
Promotion also requires disposition of the remaining consumer and
representation gates.

## Historical serialization sample

The [historical measurement](evidence/plat-293-codec-measurement.json) records
the earlier Avro and compact JSON sample under its original implementation
revision and lock digest. It remains historical evidence. The active measurement
below measures only compact JSON.

## Candidate-bound native JSON measurement

The measured codec is Rust `serde_json` from the exact candidate lock. The
sample is the ConfigRevision-shaped record `{"name":"doc","revision":12}`.
The procedure measures compact encoding and decoding without schema setup or
file I/O. It runs 100 warm-ups followed by 15 batches of 1,000 operations and
reports the median batch time divided by the operation count. The evidence
records exact JSON bytes, the candidate source archive and Cargo.lock digests,
the measurement implementation revision, and Rust, Cargo, codec, and host
versions. Timing is observational for this sample.

Run the measurement and retained-input check with normal ix-build admission:

```sh
ix-build run --ticket PLAT-293 --class block -- make compatibility-measure \
  MEASUREMENT_SOURCE_REVISION=1dcb5e827020a8525c0f5265e1ec0477f170d0e1 \
  MEASUREMENT_SOURCE_ARCHIVE_SHA256=17c7268c0ab0931570129f2bea6e763e7ddd9902b7d5e9b3242822aa5b872784 \
  MEASUREMENT_OUT=/tmp/plat-293-native-json-measurement-1dcb.json
ix-build run --ticket PLAT-293 --class block -- make compatibility-measure-check
```

The retained record is
[the 1dcb native JSON measurement](evidence/plat-293-native-json-measurement-1dcb.json).

## Schema bundle migration for PLAT-301

The published v1 schema bundle is the byte-for-byte
`@agent-ix/semantic-schema@0.6.0` release from
`327a49ca9d7ab2c12269a8db65b75f1331e165bd`. It keeps its original npm path
and schema IDs. The current bundled compiler and Rust schema crate select
`schema/semantic/v2/`, with independent IDs and internal references within
that bundle. The new bundle remains a candidate for the first-major freeze.

Select a whole bundle using the producer's package lock. Both bundles carry
IR contract version `2.0.0`. In v1 the clause token is `quire`, the clock is
`ix://quire/native/Clock`, and units use the `ix://quire/unit/` prefix. V2
carries `filament` and the corresponding `ix://filament/` identities. Use
the pinned v1 schema and reader for retained data with the old spellings.
This source change does not convert stored data.

Qualify and move the schema readers in Quire and Quoin first. Then exercise
the FSL extraction path, Contract IR and Contract Codegen against the same
candidate. Qualify Business's native package compiler using the candidate
while keeping its independently released Semantic Core dependency pinned to
the version it extends. During the transition, retain the exact preceding
reader and writer pins for each boundary. Test the new writer with its
upgraded reader before switching it, and rehearse reverting both lock sets
against an untouched v1 canary. Preserve the old reader as long as any
supported retained data still requires it.

## Historical consumer locks for PLAT-301

These are observed canary candidates and lock inputs for the downstream
exercise. Each needs a named owner, an exact candidate package and lock set,
and an upgrade and rollback result before the human freeze decision.

| Consumer and boundary | Observed lock inputs |
|---|---|
| [Filament Contract Codegen](https://github.com/agent-ix/filament-contract-codegen/tree/c222a3a14be00459750a78c9842e650e6f35c8bf), Rust compiler frontend and IR | At `c222a3a14be00459750a78c9842e650e6f35c8bf`, `Cargo.lock` pins the frontend and IR to FCD `08e65e0d78730908016665e979fabb0b12d84bb4`, schema crate to FCD `18ea589c4154d7f9be37e4dfb60bc53e8b58bc20`, and Quire 0.67.1 at `222970fb32c7aaed30296240b0d907293953272e`. |
| [Quire](https://github.com/agent-ix/quire-rs/tree/600f80c33a09757a7f81e466966a086ed5e15696), Rust schema consumer | Quire 0.68.1 at `600f80c33a09757a7f81e466966a086ed5e15696` pins the schema crate 0.3.1 to FCD `18ea589c4154d7f9be37e4dfb60bc53e8b58bc20`. The candidate compiler consumes this Quire release. |
| [Quoin](https://github.com/agent-ix/quoin/tree/08b5ab848b4e8c526db022edff86ef318795b30d), package install and catalog | At `08b5ab848b4e8c526db022edff86ef318795b30d`, `pnpm-lock.yaml` pins semantic-core 0.4.3 and semantic-schema 0.5.0. `rust/Cargo.lock` pins Quire 0.67.0 at `22d03c0992ea3248822ae32f76656b5f2d250126` and the shared schema to FCD `850129fa6b8499de5d61e6cf916c00838df18953`. Retain the installed package/export digests and the resolved module lock in the exercise. |
| [Business spec objects](https://github.com/agent-ix/spec-objects-business/tree/61d9f5898c7248a28a28abe7d9d9a83ac99f5b0a), generated semantic-core consumer | At `61d9f5898c7248a28a28abe7d9d9a83ac99f5b0a`, `package-lock.json` names semantic-core 0.4.5, ahead of this candidate's 0.4.4. The business manifest references `agent-ix/spec-objects-enterprise/enterprise@1.0.0`. Use the resolved transitive module dependencies and exact registry artifact integrity when selecting the pair to rehearse. |

[FR-135](../../spec/functional/FR-135-freeze-the-first-contract-major.md)
requires the package and schema set, the consumer census, migration order,
rehearsed rollback, recorded exceptions, and a human decision for that same
candidate. PLAT-303 is complete. PLAT-280 and PLAT-283 were canceled and the
PLAT-283 disposition leaves readiness undecided.

## Historical retired Avro consumer census

These lock snapshots record exposure to the retired internal Avro package.
Both repositories declared `agent-ix-core-data ^0.1.0` in `pyproject.toml`.

| Consumer snapshot | Observed lock inputs |
|---|---|
| [Filament Core Service](https://github.com/agent-ix/filament-core-service/tree/2fe1142c87a6e73b62ede3fcc46d19d5488cafa7), legacy shared records | At `2fe1142c87a6e73b62ede3fcc46d19d5488cafa7`, `pyproject.toml` declares internal PyPI `agent-ix-core-data ^0.1.0` and `tests/test_core_data_contract.py` imports the bindings. The checked-in Poetry lock has no matching package entry. |
| [Sync Filament](https://github.com/agent-ix/sync-filament/tree/5752d1c64c37e544bf0080d126a41faad7655598), legacy graph and sync records | At `5752d1c64c37e544bf0080d126a41faad7655598`, `pyproject.toml` declares internal PyPI `agent-ix-core-data ^0.1.0` and `tests/test_core_data_contract.py` imports the bindings. The checked-in Poetry lock has no matching package entry. |
