# Native module declarations

Use the compiler's `module-declarations` binary on an installed module. It reads
`manifest.yaml` and `schemas/*.json` under the first argument. `--release-version`
gives the version that consumers of the module release install, for example
`0.15.0`. It becomes the version of the generated packages. The manifest version
is the contract version that other modules import, and it stays in the source
record. Subsequent directories supply offline schema providers. Each provider must have a unique
published identifier. The optional TypeSpec arguments select a single source,
its pinned semantic-core source and the namespace to emit instead of reading
the installed schemas. The bridge accepts only semantic-core and the official
JSON Schema emitter as imports.
The CLI finds the bridge and its locked pnpm packages beside its own
executable in a compiler bundle, and in its own source tree otherwise. It
refuses a semantic-core package whose TypeSpec peer differs from the compiler's.

From the repository root with both compiler binaries on PATH, generate one
Business package with these commands. `BUSINESS` is the module repository and
`CORE` the `@agent-ix/semantic-core` 0.4.6 package built from this repository.
npm does not have this version yet, and the published 0.4.5 requires TypeSpec
1.15.0, so the TypeSpec frontend cannot use it. Write the intermediate file in a
fresh directory so a shell redirect cannot truncate an earlier result.

```sh
cargo run --offline --locked -j 4 -p agent-ix-semantic-schema \
  --features release-tools --bin semantic-core-release -- 0.4.6 core
tar -xzf core/agent-ix-semantic-core-0.4.6.tgz -C core
CORE="$PWD/core/package"
module-declarations "$BUSINESS/spec_objects_business" --release-version 0.15.0 \
  --typespec "$BUSINESS/typespec/main.tsp" "$CORE/main.tsp" AgentIx.SpecObjects.Business \
  packages/semantic-core/generated/json-schema \
  packages/semantic-core/relation-carrier/generated/json-schema \
  "$CORE/generated/json-schema" > business.json
jq '.ir' business.json > business-ir.json
semantic-compiler generate --ir business-ir.json --out-root business-rust --target rust
```

Omit the `--typespec` line to use the installed Business schemas. They refer to
semantic-core 0.4.5, so set `CORE` to that published package and leave out
`packages/semantic-core/generated/json-schema`. The published package then only
supplies schemas. For Process use its own release version and a provider of
semantic-core 0.4.4, which `git archive 0c557b802b2eac3448c275d1c6f6fd903f6da75f
packages/semantic-core/generated/json-schema` reads from this repository.
For other consumers choose `typescript`, `python-pydantic-v2` or
`python-dataclass` and a fresh output directory.

Look up an entry in `bindings` under its registry, then use that display name
directly in TypeScript and Python, or consult `rust_names` for Rust. For
example Process maps `artifact_types.ADR` to `ArtifactADR` and Rust exports
`ArtifactAdr`. Referenced provider records become local helper types for
closed-package generation. Their exact identifiers remain in `providers`.
They have no module registration. These types cover record structure, member
presence, adjacent unions, string choices and numeric bounds. Continue to
validate input against the module's release schemas for authoring rules such
as patterns, cross-field predicates, and array contents.

## Preserving absence in Python

Use BaseModel's `model_validate_json` and serialize by alias with
`exclude_unset`. A Pydantic dataclass alone defaults absent members to None.
For the dataclass profile use the separate `module_dataclass` extension with
the generated package. Its public `decode(model, document)` takes the generated
class and a JSON string, validates through Pydantic, and marks omitted members
with `pydantic_core.MISSING`. Explicit null remains None. Its `encode(record)`
returns JSON bytes for current values including newly assigned fields. No
original document is retained. This adapter targets the generated module
dataclasses without authored defaults.

`module-package codec` builds this extension as the wheel
`agent-ix-module-dataclass` for CPython 3.13 and the current platform. It needs
the locked Poetry environment. Build it again for each platform. The wheel
accepts Pydantic releases from 2.12.5 up to 3.

## Package a module release

`module-package` packs and checks the native packages of every module. A module
adds `native/declarations.json` to its repository and no script of its own:

```json
{
  "providers": {
    "module": ["node_modules/@agent-ix/semantic-core/generated/json-schema"],
    "compiler": ["packages/semantic-core/relation-carrier/generated/json-schema"]
  },
  "samples": {
    "object_types": {
      "entity": {
        "record": "native/samples.json#/entity",
        "refused": ["native/samples.json#/entityWithoutFields"]
      }
    }
  },
  "codec": {
    "path": "agent_ix_module_dataclass-0.1.0-cp313-cp313-linux_x86_64.whl",
    "sha256": "<64 hexadecimal digits>"
  }
}
```

| Member | Meaning |
| --- | --- |
| `providers` | Schema directories the declarations import, relative to the module repository or to the compiler checkout |
| `samples` | One record for each entry of both manifest registries, as a JSON file with an optional JSON pointer. `refused` lists records that the schema and every type must refuse |
| `codec` | File name and digest of the codec wheel. A published build requires it |

Run the tool from a compiler checkout, so that it finds the generator beside it
and the locked formatter, `tsc` and Python environment. `check` needs neither
Node nor Python and suits every change of a module:

```sh
module-package check --repository . --module spec_objects_business
```

Build and verify a release from its npm archive. The registry record is the
output of `npm view <package>@<version> --json`. The module checkout must be
at the commit in that record. Both checkouts must have no changes.

```sh
module-package codec --out codec
module-package build --repository . --archive module.tgz --registry module.json \
  --codec codec/<wheel> --out bundle
module-package verify --repository . --archive module.tgz --registry module.json \
  --codec codec/<wheel> --bundle bundle
```

Without `--registry` the bundle is marked `local`. Use this form for a pack of
the working tree. Its version is the release part of the archive's version, so
`0.0.0-managed` gives `0.0.0`.

The bundle holds four files.

| File | Installed as |
| --- | --- |
| `<owner>-<module>-<version>.crate` | The crate `<owner>-<module>` |
| `agent-ix-semantic-<owner>__<module>-<version>.tgz` | The npm package `@agent-ix/semantic-<owner>__<module>` |
| `<owner>_<module>-<version>-py3-none-any.whl` | The distribution `<owner>-<module>` with the packages `pydantic` and `dataclass`. The extra `dataclass` adds the codec |
| `native-release.json` | The provenance, tool versions, checksums and archive members |

Each package also carries its provenance in `native-provenance.json`. A refusal
prints the name of the failed check and exits with status 1. The tool contacts
no registry and publishes nothing.

## Qualify the Business and Process modules

The `module_package` test packs a small fixture module, the published Business
release and fixed commits of Business and Process main. It checks the bundles in
new consumers and tampers with them. It reads the module sources from local Git
repositories.

| Environment | Input |
| --- | --- |
| `PLAT2235_BUSINESS` | A `spec-objects-business` repository with the commits `ecfd4b5d19a1cd770af9c54de0d0208452fed60d` (v0.15.0) and `ec2dcb355da5325ecbc1fd24aa694412487b7cd3` (main) |
| `PLAT2235_BUSINESS_ARCHIVE` | The published npm archive of `@agent-ix/spec-objects-business` 0.15.0 |
| `PLAT2235_PROCESS` | A `spec-artifacts-process` repository with commit `311ee822e5d871f0fd2d1fd089d884c4b67406cf` (main) |
| `PLAT2235_CORE` | Root of the unpacked npm package `@agent-ix/semantic-core` 0.4.5, the schema provider that the installed Business schemas name |
| `PLAT2235_CORE_SOURCE` | Root of the unpacked `@agent-ix/semantic-core` 0.4.6 package built as above, for the TypeSpec frontend |

Install the locked pnpm and Poetry dependencies. Cache the crates of the root,
codec and `src/module_package/consumer/Cargo.lock.in` locks.

```sh
ix-build run --ticket PLAT-2235 --class block -- \
  cargo test --locked --offline -j 4 -p agent-ix-semantic-compiler \
  --features module-qualification --test module_package -- --test-threads=4
```

The Schedule record in `tests/module_package/schedule.json` is the output of
Quire CLI 0.58.0 (engine 0.72.0) for `schedule.md` of Business main. `STAGE`
holds the module directories at the commits below, and `tests/fixtures/valid` of
Business as `fixtures`.

| Module | Commit of main |
| --- | --- |
| `spec-artifacts-iso` | `0542b718e8cd0ac3de40c31ed56c7bfc06547f82` |
| `spec-artifacts-process` | `311ee822e5d871f0fd2d1fd089d884c4b67406cf` |
| `spec-objects-enterprise` | `3764dec914bad8815ac8d5ad367b14be53362126` |
| `spec-objects-business` | `ec2dcb355da5325ecbc1fd24aa694412487b7cd3` |

To extract it again:

```sh
quire --diagnostics-format json extract \
  "$STAGE/fixtures/business/spec/schedule.md" --semantic \
  --module "$STAGE/spec_artifacts_iso" --module "$STAGE/spec_artifacts_process" \
  --module "$STAGE/spec_objects_enterprise" --module "$STAGE/spec_objects_business" \
  --repo "agent-ix/spec-objects-business=$STAGE/fixtures/business" \
  --repo "agent-ix/spec-artifacts-process=$STAGE/fixtures/process" > schedule.json
```

Without the feature, the test covers only `module-package check`. The Business
test also compares the TypeSpec and JSON Schema frontends. Business has 14
declarations and Process has 20.

## Qualify Quoin Markdown across native profiles

The PLAT-2354 test reads two real Quoin FRs from Git, applies the pinned ISO
FR mapping, and validates the result against the ISO release schemas. It
constructs generated Rust, TypeScript, Pydantic v2 and Pydantic dataclass
objects and sends every profile's emitted bytes to each of the other three
profiles. It uses the exact wire forms for wide integer and decimal controls.
The generated models run without the FSL evaluator.

Use local Git repositories with the following objects. The test reads from the
named Git objects, so the checked-out branches can differ.

| Input | Required Git object |
| --- | --- |
| Quoin, selected by `PLAT2354_QUOIN` | `5fde4dcf5e7050f5df9fca116c2cd67cac68a597` |
| ISO module, selected by `PLAT2354_ISO` | `093ec4b065c571b9992708eeaebe1c766451b456` |
| semantic-core 0.3.3 schema provider, in Core Data history | `6e2c98fca5d0d63a1226b75fc088cacee2259a87` |
| semantic-core 0.4.4 provider for the incompatible-revision control | `0ad0da1c3cf7cb09b5bffc59a2a51e10ec038c82` |

Install the repository's locked Node dependencies and activate the Poetry
CPython 3.13 environment. Set `PYO3_PYTHON` to that interpreter. The compiler
and qualification use the worktree's `node_modules`. Pre-cache the Cargo
locks for the compiler, dataclass adapter and `tests/quoin_native` consumer.
The test stages its inputs and builds a scratch consumer without contacting a
schema registry or resolving Git references over the network.

```sh
export PLAT2354_QUOIN=/path/to/quoin
export PLAT2354_ISO=/path/to/spec-artifacts-iso
export CARGO_TARGET_DIR="$PWD/target"
export PYO3_PYTHON="$VIRTUAL_ENV/bin/python"
ix-build run --ticket PLAT-2354 --class block -- \
  cargo test --locked --offline -j 4 -p agent-ix-semantic-compiler \
  --features module-qualification --test quoin_native -- --test-threads=4
```

For presence-aware construction from native Python kwargs, call
`module_dataclass.construct(model, members)`. This calls the generated dataclass
constructor and marks absent members in the resulting object with
`pydantic_core.MISSING`, including fields in nested records. An explicit
`None` remains present when the field admits null. The generated validator
refuses a null where the field is optional and non-nullable. `encode` writes
current values with aliases. This adapter is for generated module dataclasses
without authored defaults.

The qualification retains the original Markdown bytes separately. FR-135's
Rationale and prose Constraints remain in those bytes and are reported as
unmapped. The mapping covers the FR profile used by these examples. Formal
clauses, separate test bindings, proof observations, inferred links and Markdown
presentation are outside its projection. The exchange qualification carries
scopes and revision bindings outside the ISO record and checks them on readback.
