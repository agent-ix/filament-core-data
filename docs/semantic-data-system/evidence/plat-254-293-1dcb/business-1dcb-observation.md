# Business native observation: FCD 1dcb boundary

## Result

On Draco / Darwin arm64, Business main `96cc66b5267f04647a77071ef960079249cb2a49` passed the existing `native-lower` check and full `native` build plus bundle verification against FCD `1dcb5e827020a8525c0f5265e1ec0477f170d0e1`. No Business or FCD tracked source, manifest, or lockfile was edited. The command-line FCD override was invocation-only; Business Makefile stays pinned to `0a4747df98b0a293c34ec81a56e400b3d8209e8c`.

The result is scoped to this local Darwin Business + exact FCD build/check boundary. It does not establish activation, candidate adoption by the tracked Business pin, refusal/restoration behavior, maintainer disposition, publication, or Linux qualification. The earlier `r24507` pass remains independently bound to Business `fbb4bde...` + FCD `ced6fc...`.

## Requests and outcomes

All requests used `ix-build`, ticket `PLAT-293`, class `block`, local Draco affinity (`IX_BUILD_QUEUE=off`), `CARGO_BUILD_JOBS=4`, and the explicit Rust 1.100.1 toolchain. Host admission set the actual concurrency and memory caps; no manual memory override was passed.

| Request | Existing command / result | ix-build result |
| --- | --- | --- |
| `72de9916676f7bd794db05c8ba9fa9ba:r24819` | `make install native-compiler FCD_REV=1dcb5e827020a8525c0f5265e1ec0477f170d0e1 CARGO=/Users/peter/.rustup/toolchains/1.100.1-aarch64-apple-darwin/bin/cargo`; npm ci added 75 packages; fetched and checked out exact FCD candidate; locked semantic compiler installed. | Succeeded; 1 job, 2,689,843,200-byte cap, 1,921,499,136-byte peak. Compiler install completed in 5m10s. |
| `72de9916676f7bd794db05c8ba9fa9ba:r24820` | From `tools/native`: `pnpm install --frozen-lockfile --registry=https://registry.npmjs.org`; frozen lock and supply-chain policy checks passed. | Succeeded; pnpm 12.30.1, 1 job, 8 GB cap, 51,429,376-byte peak. It printed a warning that `${GITHUB_TOKEN}` was not set in `.npmrc`; package install itself succeeded without auth. |
| `72de9916676f7bd794db05c8ba9fa9ba:r24821` | From `tools/native`: `poetry env use python3.13`. | Succeeded; selected the existing Poetry 3.13 virtualenv, 66,011,136-byte peak. |
| `72de9916676f7bd794db05c8ba9fa9ba:r24822` | From `tools/native`: `poetry install`. | Succeeded; lockfile was current, no packages needed installation/update, 99,631,104-byte peak. |
| `72de9916676f7bd794db05c8ba9fa9ba:r24823` | From `tools/native`: `/Users/peter/.rustup/toolchains/1.100.1-aarch64-apple-darwin/bin/cargo fetch --locked --manifest-path crates/module-dataclass/Cargo.toml`. | Succeeded; 3 jobs granted, 24 GB cap, 57,262,080-byte peak. |
| `72de9916676f7bd794db05c8ba9fa9ba:r24824` | `make native-lower FCD_REV=1dcb5e827020a8525c0f5265e1ec0477f170d0e1 CARGO=/Users/peter/.rustup/toolchains/1.100.1-aarch64-apple-darwin/bin/cargo`. | Succeeded; `14 declarations lowered and generated`; 1 job, 2,882,248,704-byte cap, 157,892,608-byte peak. |
| `72de9916676f7bd794db05c8ba9fa9ba:r24825` | `make native FCD_REV=1dcb5e827020a8525c0f5265e1ec0477f170d0e1 CARGO=/Users/peter/.rustup/toolchains/1.100.1-aarch64-apple-darwin/bin/cargo`. | Succeeded; codec wheel, npm pack (56 files), module-package build and verify all passed; final output: `dist/native is verified`. 1 job, 2,882,248,704-byte cap, 643,891,200-byte peak. |

The known failing Make `native-setup` pnpm route was not repeated. The successful standard constituents were run separately, with pnpm’s existing frozen-lockfile command using its explicit public registry option. No custom wrapper or lock/source modification was used.

## Platform and tools

- Host: `Darwin 25.4.0 arm64`; macOS product version `26.4.1`.
- PATH selected `/opt/homebrew/opt/node@26/bin` before the default login path. Node `v26.13.1`, npm `11.20.0`, `process.platform darwin`, `process.arch arm64`.
- Outer Cargo `/Users/peter/.rustup/toolchains/1.100.1-aarch64-apple-darwin/bin/cargo`: `cargo 1.100.1 (3acc79c0c 2026-11-05)`. Matching absolute rustc: `1.100.1 (20ddd0171 2026-11-25)`.
- Python `3.13.15`; Poetry `2.5.1`; Corepack-pinned pnpm `12.30.1`; generated TypeScript compiler `7.1.2`.
- FCD candidate checkout is detached at exact `1dcb5e8...`; both Business and nested FCD `git status --short` were empty after completion.

## Inputs and outputs

Input SHA-256 values at Business main:

| Input | SHA-256 |
| --- | --- |
| `Makefile` | `1a8be6d644c25b78f1a4841b2dfb5bbb4ffd730c53b65f91a83d46c1bfb0ef3b` |
| root `package-lock.json` | `8d119b24924c868cb96939cedd11b4dd698bfdbd25336e55ea715b5f52d29c96` |
| root `Cargo.lock` | `053fed06505ffd1eb9d365c0000093e8d3aeddc89bd09ea2d34262b5a6950e20` |
| `native/declarations.json` | `8f148b203378641771f8562f476901e8208d8ae21d7df86c4709799a65aeb052` |
| `native/samples.json` | `d05b5121c3a3736844138e4ebe4703bdd06064d067bacc828c0c13644c79acc3` |
| FCD `tools/native/package.json` | `fd9d2ad06a7370e60c34ad1b5dadbc9571e7f59e34b6bb13458e9d764ab7ba7d` |
| FCD `tools/native/pnpm-lock.yaml` | `17ff9f644999f826256faa506d53b4d72b286164faa61797fa4a283e77778060` |
| FCD `tools/native/pyproject.toml` | `4ec2f8e14425e4f95571858007326bdd6adf8875f7a3732918df6ea0578f1c19` |
| FCD `tools/native/poetry.lock` | `eafe33c214fc7081caa370fbdab94195ed01d7431e18cf8eafa75443798a7e71` |
| FCD root `tools/native/Cargo.lock` | `8a5a8b91166dbb343924a8593880852562a8749e7a78e4d60169ad84a2026375` |
| FCD codec `Cargo.lock` | `7f07e53f025036051822964e8c78d21b0a75d2c2b0090323a73095429cd10278` |

`dist/native/native-release.json` records Business commit `96cc66b...`, `modified: false`; compiler commit `1dcb5e8...`, `modified: false`, semantic-compiler binary SHA-256 `59275586f08f5f2400bd3520bc93b4f40e3c36a42953cd916e8adb310ad16357`; local managed Business npm archive SHA-256 `b9d1d33389360f70e86c0c4045f5d296c151cbdd1d51557609fc2cdff0e1c30e` and `sha512-+omuzYuks9dO9AZyLy6C1amBt+O3BUilSCDT5m4dLJskT4162xLBologh3uqFmAL7t9gYgmH28PCRhhLRx6Pbg==` integrity. The `b9d1...` hash is not an FCD source archive hash.

| Output file | SHA-256 |
| --- | --- |
| `dist/native/agent-ix-spec-objects-business-0.0.0.crate` | `4fc04c5ca0e5f26fcd4f3344fada5b73e11000ee0bdc434599f2a4d5d48ebf85` |
| `dist/native/agent-ix-semantic-agent-ix__spec-objects-business-0.0.0.tgz` | `a08d71dfa611ca7612d124eab0fb33cf61c1cbcc1c7ce9b0d1f6bd5a73efc4c8` |
| `dist/native/agent_ix_spec_objects_business-0.0.0-py3-none-any.whl` | `5771537ec30e16399dfd9c2a4e6cd66aae3b60ccb9db6e3f05b53dd6328f484e` |
| `dist/native/native-release.json` | `648307542b587e63eb40baac2434f213ea183cc097dffb26f47f825b12b32297` |
| `dist/native-work/codec/agent_ix_module_dataclass-0.1.0-cp313-cp313-macosx_11_0_arm64.whl` | `54433701124c8675035ad707149ed8fedb7bf13e5e253980973f48752255b08f` |
| `dist/native-work/npm/agent-ix-spec-objects-business-0.0.0-managed.tgz` | `b9d1d33389360f70e86c0c4045f5d296c151cbdd1d51557609fc2cdff0e1c30e` |

The prior `r24507` `dist/native` and `dist/native-work` trees remain byte-preserved at `/Users/peter/dev/handoffs/hard25-compiler-254-293/business-r24507-preserved/`. Current ignored output directories and dependencies remain present for final evidence review; no cleanup was performed.
