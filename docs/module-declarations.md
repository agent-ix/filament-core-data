# Native module declarations

Use the compiler's `module-declarations` binary on an installed module. It reads
`manifest.yaml` and `schemas/*.json` under the first argument. Subsequent
directories supply offline schema providers. Each provider must have a unique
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
module-declarations "$PLAT62_BUSINESS" \
  --typespec "$PLAT62_BUSINESS/../typespec/main.tsp" "$PLAT62_CORE/main.tsp" AgentIx.SpecObjects.Business \
  packages/semantic-core/generated/json-schema \
  packages/semantic-core/relation-carrier/generated/json-schema \
  "$PLAT62_CORE/generated/json-schema" > business.json
jq '.ir' business.json > business-ir.json
semantic-compiler generate --ir business-ir.json --out-root business-rust --target rust
```

Omit the `--typespec` line to use the installed Business schemas. For Process
use `module-declarations "$PLAT62_PROCESS" packages/semantic-core/generated/json-schema`.
For other consumers choose `typescript`, `python-pydantic-v2` or
`python-dataclass` and a fresh output directory. The generated package version
comes from the module manifest. The release archive versions differ from
the manifest versions (Business 0.10.0 and Process 0.3.0).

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

## Offline qualification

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
The other two provider sets, 0.4.4 and the 0.5.0 relation carrier, ship in
this repository.

```sh
ix-build run --owner peter@draco:FCD-layer3 --ticket PLAT-62 --class block -- \
  cargo test -j4 --offline --locked -p agent-ix-semantic-compiler \
  --features module-qualification --test module_declarations -- --test-threads=4
```

The test validates Business samples and all 18 Process artifact examples
against the original schemas and uses the declared locator for Process
`standard`. It checks all 32 records with every target. An absent release,
compiler, interpreter or dependency fails the selected test.
