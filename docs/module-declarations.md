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
JSON Schema emitter as imports. The CLI looks for the bridge under
`crates/semantic-compiler/typespec/module.mjs` in the current directory.
When running elsewhere, set `FCD_MODULE_RUNTIME` to the trusted repository
root containing that bridge and its locked pnpm installation.

From the repository root with both compiler binaries on PATH, generate one
Business package with these commands. Write the intermediate file in a fresh
directory so a shell redirect cannot truncate an earlier result.

```sh
module-declarations "$PLAT62_BUSINESS" --release-version 0.15.0 \
  --typespec "$PLAT62_BUSINESS/../typespec/main.tsp" "$PLAT62_CORE/main.tsp" AgentIx.SpecObjects.Business \
  packages/semantic-core/generated/json-schema \
  packages/semantic-core/relation-carrier/generated/json-schema \
  "$PLAT62_CORE/generated/json-schema" > business.json
jq '.ir' business.json > business-ir.json
semantic-compiler generate --ir business-ir.json --out-root business-rust --target rust
```

Omit the `--typespec` line to use the installed Business schemas. For Process
use its own release version and the provider `packages/semantic-core/generated/json-schema`.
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

Build `crates/module-dataclass/Cargo.toml` using Cargo with `--locked` and
`PYO3_PYTHON` pointing to the same CPython 3.13 interpreter as the consumer.
Place the resulting `libmodule_dataclass.dylib` (macOS) or
`libmodule_dataclass.so` (Linux) on the import path as `module_dataclass.so`.
The extension uses the interpreter's native ABI and the Pydantic 2.12.5
runtime from the project lock. Rebuild for each interpreter and platform.
No binary, wheel or generated module package is published here.

## Offline qualification for the PLAT-62 input set

Stage the following inputs from immutable releases. No online resolution
takes place during the test.

| Environment | Directory |
|---|---|
| PLAT62_BUSINESS | `spec_objects_business` from `spec-objects-business` v0.12.0 (`b6881865bd1b430ea7a9526605a8f62cf0c2d0f8`), with its sibling `typespec` directory |
| PLAT62_PROCESS | `spec_artifacts_process` from `spec-artifacts-process` v0.41.0 (`56578e38dd867e96aee0a04f9295a84d2b6fb6b0`), including examples |
| PLAT62_CORE | Unpacked `@agent-ix/semantic-core` 0.4.5 package including `main.tsp` and `generated/json-schema` |

Install the locked pnpm dependencies and activate the Poetry environment
(CPython 3.13, `VIRTUAL_ENV` set). Set `PYO3_PYTHON` to its interpreter.
Pre-cache the root and dataclass crate locks and the consumer dependencies
listed in `crates/semantic-compiler/tests/module_records/Cargo.lock.in`.
The 0.5.0 relation carrier ships in this repository. The test reads the 0.4.4
provider set from commit `0c557b802b2eac3448c275d1c6f6fd903f6da75f`, so run it
in a clone that holds that commit.

```sh
ix-build run --owner peter@draco:FCD-layer3 --ticket PLAT-62 --class block -- \
  cargo test -j4 --offline --locked -p agent-ix-semantic-compiler \
  --features module-qualification --test module_declarations \
  -- --skip qualification::published_native_module_qualification --test-threads=4
```

The test validates Business samples and all 18 Process artifact examples
against the original schemas and uses the declared locator for Process
`standard`. It checks all 32 records with every target. An absent release,
compiler, interpreter or dependency fails the selected test.

## Offline qualification for Business 0.15.0 and Process 0.42.0

Use the same locked toolchain and provider sets. Stage the published npm
archives and the separate authored inputs from their corresponding Git tags.

| Environment | Input |
| --- | --- |
| `PLAT2235_BUSINESS` | Root of unpacked `@agent-ix/spec-objects-business` 0.15.0 |
| `PLAT2235_BUSINESS_TYPESPEC` | `typespec/main.tsp` from Business v0.15.0 (`ecfd4b5d19a1cd770af9c54de0d0208452fed60d`) |
| `PLAT2235_BUSINESS_SCHEDULE` | Full Quire semantic extraction JSON for the tagged Business `schedule.md` |
| `PLAT2235_PROCESS` | Root of unpacked `@agent-ix/spec-artifacts-process` 0.42.0 |
| `PLAT2235_PROCESS_EXAMPLES` | `spec_artifacts_process/examples` from Process v0.42.0 (`a5256232c5d27dcd88722c244404de6673ba117d`) |
| `PLAT62_CORE` | Root of unpacked `@agent-ix/semantic-core` 0.4.5 |

The Business archive omits the authored TypeSpec entrypoint. The Process
archive omits the typed record examples. Keep the separately staged authored
inputs at their own paths. The test reads the manifests and schemas from the
published archives.

Use Quire CLI 0.57.0 (engine 0.69.0) to stage the Schedule extraction. Set
`BUSINESS_REPO` to a local repository containing the pinned Business commit and
`STAGE` to an existing absolute scratch directory. Set `ISO_MODULE` and
`ENTERPRISE_MODULE` to the roots of the unpacked `@agent-ix/spec-artifacts-iso`
0.30.0 and `@agent-ix/spec-objects-enterprise` 0.9.3 packages. Use absolute paths
for the qualification inputs and set `PLAT2235_BUSINESS_SCHEDULE` to a fresh JSON
file path in `STAGE`.

```sh
git -C "$BUSINESS_REPO" archive ecfd4b5d19a1cd770af9c54de0d0208452fed60d \
  tests/fixtures/valid | tar -x -C "$STAGE"

quire --diagnostics-format json extract \
  "$STAGE/tests/fixtures/valid/business/spec/schedule.md" --semantic \
  --module "$ISO_MODULE" --module "$PLAT2235_PROCESS" \
  --module "$ENTERPRISE_MODULE" --module "$PLAT2235_BUSINESS" \
  --repo "agent-ix/spec-objects-business=$STAGE/tests/fixtures/valid/business" \
  --repo "agent-ix/spec-artifacts-process=$STAGE/tests/fixtures/valid/process" \
  > "$PLAT2235_BUSINESS_SCHEDULE"
```

The test checks the extraction's tool versions, Business package identity,
diagnostics and the `schedule_001` source record. It reads the local-recurrence
record from the semantic output and validates it against the shipped schema.

```sh
ix-build run --ticket PLAT-2235 --class point -- \
  cargo test -j 4 --offline --locked -p agent-ix-semantic-compiler \
  --features module-qualification --test module_declarations \
  qualification::published_native_module_qualification -- --exact --test-threads=4
```

This test exercises 33 mapped declarations across Rust, TypeScript, Pydantic
v2 and Python dataclasses. It compares the two Business frontends, validates
all records with the shipped schemas, and exercises required-field and comparator
refusals and the dataclass presence codec. Release archive qualification and
publication remain with the module owners.

The generated consumer resolves the Business crate at its module manifest
version `0.12.0`. The historical fixture uses `0.10.0` in the same locked
consumer. The Process crate remains at manifest version `0.3.0`.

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
locks for the compiler, dataclass adapter and `tests/module_records` consumer.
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
