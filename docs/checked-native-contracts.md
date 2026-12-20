# Checked native contracts

Generate the usual Rust, TypeScript, Pydantic v2, or validating dataclass model
with `semantic-compiler generate --target TARGET --checked-contracts`. The
equivalent generation request uses `backend.options.checkedContracts`. Import
the normal model entry point for model-only use. The TypeScript companion has a
separate `./contracts` export. Python consumers explicitly import the generated
package's `checked_contracts` module. Rust consumers use
[`contracts/checked.rs`](checked-rust-contracts.md).

Install the native `checked-host` binary from the Core Data workspace and the
matching `fsl` release for the system. The checked driver is filament-driver
0.3.1 at FSL `b6d0ca0266dc885088d79e7fe696602ca6391b8c`. The adapter checks the
executable's reported version and revision before its first evaluation in each
runtime instance. Keep the configured installation stable for that instance.

Prepare the FSL handoff separately with the reviewed program and model. The
native package/version/content ID and full owner, clause, operation and phase
identify a reviewed claim. For Node and Python, review the generated
`contracts/descriptor.json` and its pairing with the existing FSL approval.
Record the SHA-256 of the exact bytes of each file in the separately controlled
host approval using format `core-data/checked-host/1`. That record and the FSL
approval are application configuration. The companion sends its descriptor
digest, callable identity and native inputs. The bridge resolves rules using
the verified deployment artifacts.

```json
{
  "format": "core-data/checked-host/1",
  "descriptor_sha256": "<reviewed descriptor digest>",
  "fsl_approval_sha256": "<reviewed FSL approval digest>"
}
```

The host runtime takes the bridge and driver executable paths, handoff
directory, FSL approval, descriptor and host approval. Pass a complete
singleton observation to an invariant check. Use the operation's preparation
call with the prior observation and typed arguments, then call Before. Run the
application operation and pass its final observation and typed completion to
After. Each observation must identify the entire population at that boundary.
After also requires the final receiver to match the capture's owner,
population and key. The application owns side effects and decisions about
when and whether to proceed.

Supply the native generated scalar or scalar alias. Wide integers in
TypeScript use the native canonical integer string representation. Python
native wrappers are projected through their scalar value. A Python observation
must use the receiver class declared by that companion. Required non-null
Boolean, integer and text fields and arguments, scalar results and declared
void operations have a qualified mapping. Omitted, written-null and unknown
presence remain distinct at projection. Optional and nullable FSL shapes
outside the qualification return non-verdicts, and a dataclass observation
whose omitted/null state is unknown returns missing input. For a declared void
operation use the `void` completion tag in the Node or Python companion.

Only a selected active, completed, decisive checked FSL item yields Holds or
Violated. The decisions carry the full clause identity, operation, phase and
source span, and a refusal's FSL cause when present. Unavailable and
incompatible runtimes, unsupported languages and shapes, stale bindings,
skips, and malformed results have explicit classifications. A phase without
declared checks has no decisions. FR-156's unenforced advisory stays visible
for callable checks.

## Reproduce the qualification

Install the locked pnpm dependencies and activate the locked Poetry
environment. Set `FSL` to the absolute path of the qualified driver. The
focused integration fixture compiles the authored native models and the
matching FSL package, checks the independent approvals, and runs the generated
Rust, compiled Node, Pydantic v2 and dataclass consumers. It reports first
sample, warmed median and p95 with `FCD_HOST_SAMPLES` controlling repetitions.

```sh
CARGO_TARGET_DIR="$PWD/target" FCD_HOST_SAMPLES=21 ix-build run --class block -- cargo test --locked -j 4 -p agent-ix-semantic-compiler --features module-qualification --test checked_hosts -- --test-threads=4 --nocapture
```

## WebAssembly feasibility

The qualified route launches a native process against a file-backed checked
handoff. The tracked Rust probe uses the exact checked Workflow invariant
request and handoff retained by the integration qualification. On macOS ARM64
the native build returned a checked Holds verdict. The browser Wasm target
`wasm32-unknown-unknown` and WASI Preview 1 with the fixture directory preopened
both returned `ErrorKind::Unsupported`. The probe used Rust 1.100.0 and
Node 26.13.1. Comparable Wasm footprint and latency are unavailable because
neither target can launch the checked driver.
[Target dispatch](https://github.com/rust-lang/rust/blob/0ef1bc386059596dada8fb65b50425aab2ea637a/library/std/src/sys/process/mod.rs) · [Unsupported process implementation](https://github.com/rust-lang/rust/blob/0ef1bc386059596dada8fb65b50425aab2ea637a/library/std/src/sys/process/unsupported.rs)

Run these commands at the repository root with the pinned `FSL` and the
same locked Node and Poetry dependencies used for the native qualification.
The test writes the checked invariant request and approved files into the
new `workflow` directory. All three executions receive that directory and
driver path at compile time.

```sh
probe_root="$(mktemp -d)"
export FCD_HOST_PROBE_DIR="$probe_root/workflow"
export CARGO_TARGET_DIR="$PWD/target"
ix-build run --class block -- cargo test --locked -j 4 -p agent-ix-semantic-compiler --features module-qualification --test checked_hosts -- --test-threads=4

probe=crates/semantic-compiler/tests/checked_hosts/process_probe.rs.in
rustc +1.100.0 --edition=2021 --crate-name fsl_process_probe "$probe" -o "$probe_root/native"
"$probe_root/native"

rustup target add --toolchain 1.100.0 wasm32-unknown-unknown wasm32-wasip1
rustc +1.100.0 --edition=2021 --crate-name fsl_process_probe --target wasm32-unknown-unknown \
  -C link-arg=--export=main "$probe" -o "$probe_root/browser.wasm"
node --input-type=module -e 'import {readFileSync} from "node:fs";
  const {instance} = await WebAssembly.instantiate(readFileSync(process.argv[1]));
  process.exitCode = instance.exports.main(0, 0)' "$probe_root/browser.wasm"

rustc +1.100.0 --edition=2021 --crate-name fsl_process_probe --target wasm32-wasip1 \
  "$probe" -o "$probe_root/wasi.wasm"
node --input-type=module -e 'import {readFileSync} from "node:fs"; import {WASI} from "node:wasi";
  const directory = process.env.FCD_HOST_PROBE_DIR;
  const wasi = new WASI({version: "preview1", preopens: {[directory]: directory}});
  const {instance} = await WebAssembly.instantiate(readFileSync(process.argv[1]), wasi.getImportObject());
  process.exitCode = wasi.start(instance)' "$probe_root/wasi.wasm"
```

The FSL 0.3.1 release publishes four native packages. At its pinned source
revision the command layer includes Unix process facilities and links the
native Cranelift JIT unconditionally. A separately qualified portable
interpreter entry point would need an upstream build and embedding boundary
that can admit the same checked package and typed observations without those
native facilities. The native bridge avoids a separate Node addon and Python
extension while adding a process hop to each host call.
[Driver release](https://github.com/agent-ix/filament-driver/releases/tag/v0.3.1) · [Pinned FSL command manifest](https://github.com/agent-ix/filament-spec-language/blob/b6d0ca0266dc885088d79e7fe696602ca6391b8c/fsl-command/Cargo.toml) · [Pinned JIT manifest](https://github.com/agent-ix/filament-spec-language/blob/b6d0ca0266dc885088d79e7fe696602ca6391b8c/fsl-jit/Cargo.toml)

## Measured comparison

The qualified host was macOS 26.4.1 ARM64 with Rust 1.100.0 debug builds,
Node 26.13.1, Python 3.13.13 and Pydantic 2.12.5. The direct checked-driver
baseline uses the same current, prior, final and invocation values as the
positive Workflow consumer cases. Each phase measured one first call and 20
further calls in the same host process. The baseline samples each start
`fsl`. Rust checks driver identity once per runtime. Node and Python launch
a bridge for each call, with a fresh adapter instance for explicit evaluation.
Preparation is a local capture in Rust and a bridge call without FSL in
Node and Python. Times include process transport where applicable.

| Consumer | Prepare first / p50 / p95, ms | Invariant first / p50 / p95, ms | Before first / p50 / p95, ms | After first / p50 / p95, ms |
| --- | ---: | ---: | ---: | ---: |
| Direct checked driver | — | 14.95 / 14.10 / 14.89 | 13.26 / 13.04 / 14.19 | 13.11 / 13.14 / 14.51 |
| Rust | 0.011 / 0.002 / 0.003 | 42.58 / 21.78 / 27.77 | 23.46 / 21.32 / 25.91 | 23.62 / 21.29 / 24.24 |
| TypeScript on Node | 171.72 / 2.45 / 3.08 | 29.08 / 28.33 / 36.77 | 28.55 / 26.30 / 36.47 | 27.42 / 27.20 / 32.84 |
| Pydantic v2 | 3.49 / 2.66 / 2.97 | 27.45 / 27.81 / 32.96 | 28.50 / 28.76 / 36.18 | 27.05 / 29.19 / 34.87 |
| Validating dataclasses | 3.50 / 2.71 / 3.02 | 27.50 / 27.99 / 34.12 | 28.03 / 28.14 / 34.84 | 29.26 / 29.89 / 35.13 |

A separate process start and import without evaluation took 263.07 ms for
Rust, 38.87 ms for Node, 79.88 ms for Pydantic v2 and 73.58 ms for dataclasses.
These are local timings and include the first execution of the freshly
built consumer or bridge where applicable.

| Component | Generated model bytes | Incremental opt-in bytes |
| --- | ---: | ---: |
| Rust | 162,383 | 19,758 |
| TypeScript | 100,343 | 24,804 |
| Pydantic v2 | 24,325 | 24,058 |
| Validating dataclasses | 24,505 | 24,058 |

The installed debug bridge is 3,556,272 bytes and 872,935 bytes with
`gzip -n`. The checked handoff is 155,624 bytes, shared by the consumers.
The exercised macOS ARM64 driver archive is 89,228,847 bytes. Its SHA-256
is `117cceaaee418c5053422ac8614e5cf257bebeefaa893f3d732488c23904880d`.
The archived binaries match the installed `fsl` (298,299,888 bytes) and
plugin launcher (480,080 bytes). The release also lists macOS x64
(95,578,394 bytes), Linux ARM64 (97,121,203 bytes), and Linux x64
(101,288,854 bytes). The latter three configurations were unexercised here.
The Linux release workflow checks a GLIBC 2.43 ceiling. A per-binary Linux ABI
minimum was not measured.
[Release archives](https://github.com/agent-ix/filament-driver/releases/tag/v0.3.1) · [Release workflow](https://github.com/agent-ix/filament-driver/blob/v0.3.1/.github/workflows/release.yml)
