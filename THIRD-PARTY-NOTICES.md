# Third-party notices

This repository is licensed AGPL-3.0-or-later with no carve-outs. The crates listed
here are third-party works redistributed or depended upon by the Rust side of
this repository; their upstream licences are preserved and are reproduced at the
locations named below. Source emitted by the compiler carries the license
defined in the [generated package contract](docs/semantic-data-system/generated-packages.md#source-license).

The list is closed. Issue #21's FR-056 declares that exactly two third-party
crates are used. A transitively acquired crate is an addition to this file, not
a silent one. Versions are the lock's business and are not repeated here.

## Runtime dependency of the generated crate

| Crate | SPDX | Upstream | Licence text |
|---|---|---|---|
| `serde` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde | `LICENSE-MIT` and `LICENSE-APACHE` in the published crate archive |

`serde` is the only entry of the generated crate's `[dependencies]` table, which
is what the published `rust` row of
`fixtures/semantic/v1/positive/target-contracts.json` declares
(`"runtimeDependencies": ["serde"]`). The table accepts compatible releases from
the locked one, so a consumer resolves one `serde` for several generated crates.
It is compatible with AGPL-3.0-or-later: a permissive licence may be
combined into a copyleft distribution, and the reverse is what is forbidden.

`serde` with `features = ["derive"]` pulls `serde_derive` and its proc-macro
support crates at build time. Those are build-time artefacts of the same
upstream project under the same SPDX expression; the attribution gate reads the
lockfiles and fails on any of them that is not covered by an entry here, so the
list is checked rather than asserted.

## Consumer crates and the optional module dataclass extension

| Crate | SPDX | Upstream | Licence text |
|---|---|---|---|
| `serde_json` | `MIT OR Apache-2.0` | https://github.com/serde-rs/json | `LICENSE-MIT` and `LICENSE-APACHE` in the published crate archive |
| `pyo3` | `MIT OR Apache-2.0` | https://github.com/PyO3/pyo3 | `LICENSE-MIT` and `LICENSE-APACHE` in the published crate archive |
| `portable-atomic` | `Apache-2.0 OR MIT` | https://github.com/taiki-e/portable-atomic | licence files in the published crate archive |
| `target-lexicon` | `Apache-2.0 WITH LLVM-exception` | https://github.com/bytecodealliance/target-lexicon | `LICENSE` in the published crate archive |

PyO3 includes its build configuration, FFI and macro crates under the same
license. Its dependencies are confined to the separately locked native
dataclass extension and module qualification consumer. The compiler uses
the same `yaml_serde` release as the extraction frontend listed below.

`serde_json` is the JSON front door the FR-061 runtime consumer feeds the
generated crate through. It is a `[dev-dependencies]` entry of the consumer
crates only. It is never a dependency of the generated crate, and it is never a
dependency of `crates/semantic-ir` or `crates/conformance-adapter`, which
declare none at all and carry their own JSON layer.

## Build-time dependency of the Python generation route

| Package | SPDX | Upstream | Licence text |
|---|---|---|---|
| `datamodel-code-generator` | `MIT` | https://github.com/koxudaxi/datamodel-code-generator | `LICENSE` in the published distribution |

Copyright (c) 2019 Koudai Takahashi. `datamodel-code-generator` is an attributed,
pinned third-party dependency of `python_backend/`; its licence is preserved and
its source is neither vendored nor forked. It is a build-time dependency and
appears in no emitted package's closure.

## Crates that are deliberately absent

| Crate | Why it is not here |
|---|---|
| `regex` | FR-057 refuses it. The pattern this backend must enforce uses four ECMAScript lookaheads, and RE2 — the engine behind `regex` — has no lookahead, so the crate would not solve the problem it looks like it solves. The matcher is generated instead. |
| `chrono`, `time` | The `date`, `datetime` and `duration` newtypes are generated and validated in the crate itself, so the published `serde`-only runtime dependency holds. |
| `data-encoding` | `MIT` | https://github.com/ia0/data-encoding | licence files in the published crate archive |
| `email_address` | `MIT` | https://github.com/johnstonskj/rust-email_address.git | licence files in the published crate archive |
| `fluent-uri` | `MIT` | https://github.com/yescallop/fluent-uri-rs | licence files in the published crate archive |
| `foldhash` | `Zlib` | https://github.com/orlp/foldhash | licence files in the published crate archive |
| `jsonschema-regex` | `MIT` | https://github.com/Stranger6667/jsonschema | licence files in the published crate archive |
| `jsonschema-value` | `MIT` | https://github.com/Stranger6667/jsonschema | licence files in the published crate archive |
| `micromap` | `MIT` | https://github.com/yegor256/micromap | licence files in the published crate archive |
| `outref` | `MIT` | https://github.com/Nugine/outref | licence files in the published crate archive |
| `ref-cast` | `MIT OR Apache-2.0` | https://github.com/dtolnay/ref-cast | licence files in the published crate archive |
| `ref-cast-impl` | `MIT OR Apache-2.0` | https://github.com/dtolnay/ref-cast | licence files in the published crate archive |
| `referencing` | `MIT` | https://github.com/Stranger6667/jsonschema | licence files in the published crate archive |
| `strum` | `MIT` | https://github.com/Peternator7/strum | licence files in the published crate archive |
| `strum_macros` | `MIT` | https://github.com/Peternator7/strum | licence files in the published crate archive |
| `unicode-general-category` | `Apache-2.0` | https://github.com/yeslogic/unicode-general-category | licence files in the published crate archive |
| `uuid` | Same reason: the `uuid` newtype is generated. |
| `proptest`, `arbitrary`, a fuzzer | The property generators, the ECMA-262 reference engine and the mutation harness run on the Node side against the Rust binaries, so the Rust crates take no test-time dependency beyond `serde_json` in the consumers. |

## Transitive dependencies of the extraction frontend crate (issue #36)

The extraction frontend, `crates/extraction-frontend` (issue #36, FR-091..099,
NFR-031..033), is the third workspace member and the first to declare
dependencies: `quire-rs` (git) for the spec-bundle engine,
`agent-ix-semantic-ir` by `path`, and `serde`, `serde_json`, `sha2` and `clap`
directly, with `ix-trace-rs` and `tempfile` as development dependencies. Every
crate in this section reaches the workspace `Cargo.lock` through those
declarations — most of them transitively through `quire-rs`, whose own
development graph the lock also records — and none of them is a dependency of
the generated crate, of either consumer crate, or of `crates/semantic-ir` or
`crates/conformance-adapter`, which still declare none at all. The two sections
above and the closed list they describe are unchanged: `regex`, `time`,
`uuid` and `proptest` appear below because `quire-rs` links them, not because
the Rust/Serde backend does.

The rows are the non-member packages of `cargo metadata --locked
--offline`, in the same shape as the rows above.
`crates/extraction-frontend/THIRD-PARTY-NOTICES.md` carries the crate-local
register. `quire-rs` and `ix-trace-rs` are AGPL-3.0-or-later, the same
licence as this work.

| Crate | SPDX | Upstream | Licence text |
|---|---|---|---|
| `agent-ix-semantic-schema` | `AGPL-3.0-or-later` | https://github.com/agent-ix/filament-core-data | `LICENSE` in the repository at the pinned tag |
| `ahash` | `MIT OR Apache-2.0` | https://github.com/tkaitchuck/ahash | licence files in the published crate archive |
| `aho-corasick` | `Unlicense OR MIT` | https://github.com/BurntSushi/aho-corasick | licence files in the published crate archive |
| `allocator-api2` | `MIT OR Apache-2.0` | https://github.com/zakarumych/allocator-api2 | licence files in the published crate archive |
| `anstream` | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git | licence files in the published crate archive |
| `anstyle` | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git | licence files in the published crate archive |
| `anstyle-parse` | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git | licence files in the published crate archive |
| `anstyle-query` | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git | licence files in the published crate archive |
| `anstyle-wincon` | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git | licence files in the published crate archive |
| `arraydeque` | `MIT/Apache-2.0` | https://github.com/andylokandy/arraydeque | licence files in the published crate archive |
| `autocfg` | `Apache-2.0 OR MIT` | https://github.com/cuviper/autocfg | licence files in the published crate archive |
| `bit-set` | `MIT/Apache-2.0` | https://github.com/contain-rs/bit-set | licence files in the published crate archive |
| `bit-set` | `Apache-2.0 OR MIT` | https://github.com/contain-rs/bit-set | licence files in the published crate archive |
| `bit-vec` | `MIT/Apache-2.0` | https://github.com/contain-rs/bit-vec | licence files in the published crate archive |
| `bit-vec` | `Apache-2.0 OR MIT` | https://github.com/contain-rs/bit-vec | licence files in the published crate archive |
| `bitflags` | `MIT OR Apache-2.0` | https://github.com/bitflags/bitflags | licence files in the published crate archive |
| `block-buffer` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/utils | licence files in the published crate archive |
| `borrow-or-share` | `MIT-0` | https://github.com/yescallop/borrow-or-share | licence files in the published crate archive |
| `bstr` | `MIT OR Apache-2.0` | https://github.com/BurntSushi/bstr | licence files in the published crate archive |
| `bumpalo` | `MIT OR Apache-2.0` | https://github.com/fitzgen/bumpalo | licence files in the published crate archive |
| `bytecount` | `Apache-2.0/MIT` | https://github.com/llogiq/bytecount | licence files in the published crate archive |
| `cc` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs | licence files in the published crate archive |
| `cfg-if` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cfg-if | licence files in the published crate archive |
| `clap` | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap | licence files in the published crate archive |
| `clap_builder` | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap | licence files in the published crate archive |
| `clap_derive` | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap | licence files in the published crate archive |
| `clap_lex` | `MIT OR Apache-2.0` | https://github.com/clap-rs/clap | licence files in the published crate archive |
| `colorchoice` | `MIT OR Apache-2.0` | https://github.com/rust-cli/anstyle.git | licence files in the published crate archive |
| `cpufeatures` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/utils | licence files in the published crate archive |
| `crossbeam-deque` | `MIT OR Apache-2.0` | https://github.com/crossbeam-rs/crossbeam | licence files in the published crate archive |
| `crossbeam-epoch` | `MIT OR Apache-2.0` | https://github.com/crossbeam-rs/crossbeam | licence files in the published crate archive |
| `crossbeam-utils` | `MIT OR Apache-2.0` | https://github.com/crossbeam-rs/crossbeam | licence files in the published crate archive |
| `crypto-common` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/traits | licence files in the published crate archive |
| `digest` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/traits | licence files in the published crate archive |
| `either` | `MIT OR Apache-2.0` | https://github.com/rayon-rs/either | licence files in the published crate archive |
| `equivalent` | `Apache-2.0 OR MIT` | https://github.com/indexmap-rs/equivalent | licence files in the published crate archive |
| `errno` | `MIT OR Apache-2.0` | https://github.com/lambda-fairy/rust-errno | licence files in the published crate archive |
| `fancy-regex` | `MIT` | https://github.com/fancy-regex/fancy-regex | licence files in the published crate archive |
| `fastrand` | `Apache-2.0 OR MIT` | https://github.com/smol-rs/fastrand | licence files in the published crate archive |
| `find-msvc-tools` | `MIT OR Apache-2.0` | https://github.com/rust-lang/cc-rs | licence files in the published crate archive |
| `fnv` | `Apache-2.0 / MIT` | https://github.com/servo/rust-fnv | licence files in the published crate archive |
| `fraction` | `MIT OR Apache-2.0` | https://github.com/dnsl48/fraction.git | licence files in the published crate archive |
| `futures-core` | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs | licence files in the published crate archive |
| `futures-task` | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs | licence files in the published crate archive |
| `futures-util` | `MIT OR Apache-2.0` | https://github.com/rust-lang/futures-rs | licence files in the published crate archive |
| `generator` | `MIT/Apache-2.0` | https://github.com/Xudong-Huang/generator-rs.git | licence files in the published crate archive |
| `generic-array` | `MIT` | https://github.com/fizyk20/generic-array.git | licence files in the published crate archive |
| `getrandom` | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom | licence files in the published crate archive |
| `getrandom` | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom | licence files in the published crate archive |
| `getrandom` | `MIT OR Apache-2.0` | https://github.com/rust-random/getrandom | licence files in the published crate archive |
| `globset` | `Unlicense OR MIT` | https://github.com/BurntSushi/ripgrep/tree/master/crates/globset | licence files in the published crate archive |
| `hashbrown` | `MIT OR Apache-2.0` | https://github.com/rust-lang/hashbrown | licence files in the published crate archive |
| `heck` | `MIT OR Apache-2.0` | https://github.com/withoutboats/heck | licence files in the published crate archive |
| `ignore` | `Unlicense OR MIT` | https://github.com/BurntSushi/ripgrep/tree/master/crates/ignore | licence files in the published crate archive |
| `indexmap` | `Apache-2.0 OR MIT` | https://github.com/indexmap-rs/indexmap | licence files in the published crate archive |
| `is_terminal_polyfill` | `MIT OR Apache-2.0` | https://github.com/polyfill-rs/is_terminal_polyfill | licence files in the published crate archive |
| `itoa` | `MIT OR Apache-2.0` | https://github.com/dtolnay/itoa | licence files in the published crate archive |
| `ix-trace-rs` | `AGPL-3.0-or-later` | https://github.com/agent-ix/ix-trace-rs | `LICENSE` in the repository at the pinned revision |
| `js-sys` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/js-sys | licence files in the published crate archive |
| `jsonschema` | `MIT` | https://github.com/Stranger6667/jsonschema-rs | licence files in the published crate archive |
| `lazy_static` | `MIT OR Apache-2.0` | https://github.com/rust-lang-nursery/lazy-static.rs | licence files in the published crate archive |
| `libc` | `MIT OR Apache-2.0` | https://github.com/rust-lang/libc | licence files in the published crate archive |
| `libyaml-rs` | `MIT` | https://github.com/yaml/libyaml-rs | licence files in the published crate archive |
| `linux-raw-sys` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/sunfishcode/linux-raw-sys | licence files in the published crate archive |
| `lock_api` | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot | licence files in the published crate archive |
| `log` | `MIT OR Apache-2.0` | https://github.com/rust-lang/log | licence files in the published crate archive |
| `loom` | `MIT` | https://github.com/tokio-rs/loom | licence files in the published crate archive |
| `matchers` | `MIT` | https://github.com/hawkw/matchers | licence files in the published crate archive |
| `memchr` | `Unlicense OR MIT` | https://github.com/BurntSushi/memchr | licence files in the published crate archive |
| `nu-ansi-term` | `MIT` | https://github.com/nushell/nu-ansi-term | licence files in the published crate archive |
| `num` | `MIT OR Apache-2.0` | https://github.com/rust-num/num | licence files in the published crate archive |
| `num-bigint` | `MIT OR Apache-2.0` | https://github.com/rust-num/num-bigint | licence files in the published crate archive |
| `num-cmp` | `MIT/Apache-2.0` | https://github.com/lifthrasiir/num-cmp | licence files in the published crate archive |
| `num-complex` | `MIT OR Apache-2.0` | https://github.com/rust-num/num-complex | licence files in the published crate archive |
| `num-integer` | `MIT OR Apache-2.0` | https://github.com/rust-num/num-integer | licence files in the published crate archive |
| `num-iter` | `MIT OR Apache-2.0` | https://github.com/rust-num/num-iter | licence files in the published crate archive |
| `num-rational` | `MIT OR Apache-2.0` | https://github.com/rust-num/num-rational | licence files in the published crate archive |
| `num-traits` | `MIT OR Apache-2.0` | https://github.com/rust-num/num-traits | licence files in the published crate archive |
| `once_cell` | `MIT OR Apache-2.0` | https://github.com/matklad/once_cell | licence files in the published crate archive |
| `once_cell_polyfill` | `MIT OR Apache-2.0` | https://github.com/polyfill-rs/once_cell_polyfill | licence files in the published crate archive |
| `parking_lot` | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot | licence files in the published crate archive |
| `parking_lot_core` | `MIT OR Apache-2.0` | https://github.com/Amanieu/parking_lot | licence files in the published crate archive |
| `percent-encoding` | `MIT OR Apache-2.0` | https://github.com/servo/rust-url/ | licence files in the published crate archive |
| `pin-project-lite` | `Apache-2.0 OR MIT` | https://github.com/taiki-e/pin-project-lite | licence files in the published crate archive |
| `ppv-lite86` | `MIT OR Apache-2.0` | https://github.com/cryptocorrosion/cryptocorrosion | licence files in the published crate archive |
| `proc-macro2` | `MIT OR Apache-2.0` | https://github.com/dtolnay/proc-macro2 | licence files in the published crate archive |
| `proptest` | `MIT OR Apache-2.0` | https://github.com/proptest-rs/proptest | licence files in the published crate archive |
| `quick-error` | `MIT/Apache-2.0` | http://github.com/tailhook/quick-error | licence files in the published crate archive |
| `quire-rs` | `AGPL-3.0-or-later` | https://github.com/agent-ix/quire-rs | `LICENSE` in the repository at the pinned revision |
| `quote` | `MIT OR Apache-2.0` | https://github.com/dtolnay/quote | licence files in the published crate archive |
| `r-efi` | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | https://github.com/r-efi/r-efi | licence files in the published crate archive |
| `r-efi` | `MIT OR Apache-2.0 OR LGPL-2.1-or-later` | https://github.com/r-efi/r-efi | licence files in the published crate archive |
| `rand` | `MIT OR Apache-2.0` | https://github.com/rust-random/rand | licence files in the published crate archive |
| `rand_chacha` | `MIT OR Apache-2.0` | https://github.com/rust-random/rand | licence files in the published crate archive |
| `rand_core` | `MIT OR Apache-2.0` | https://github.com/rust-random/rand | licence files in the published crate archive |
| `rand_xorshift` | `MIT OR Apache-2.0` | https://github.com/rust-random/rngs | licence files in the published crate archive |
| `rayon` | `MIT OR Apache-2.0` | https://github.com/rayon-rs/rayon | licence files in the published crate archive |
| `rayon-core` | `MIT OR Apache-2.0` | https://github.com/rayon-rs/rayon | licence files in the published crate archive |
| `redox_syscall` | `MIT` | https://gitlab.redox-os.org/redox-os/syscall | licence files in the published crate archive |
| `regex` | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex | licence files in the published crate archive |
| `regex-automata` | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex | licence files in the published crate archive |
| `regex-syntax` | `MIT OR Apache-2.0` | https://github.com/rust-lang/regex | licence files in the published crate archive |
| `rustix` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/rustix | licence files in the published crate archive |
| `rustversion` | `MIT OR Apache-2.0` | https://github.com/dtolnay/rustversion | licence files in the published crate archive |
| `rusty-fork` | `MIT/Apache-2.0` | https://github.com/altsysrq/rusty-fork | licence files in the published crate archive |
| `ryu` | `Apache-2.0 OR BSL-1.0` | https://github.com/dtolnay/ryu | licence files in the published crate archive |
| `same-file` | `Unlicense/MIT` | https://github.com/BurntSushi/same-file | licence files in the published crate archive |
| `saphyr-parser` | `MIT OR Apache-2.0` | https://github.com/saphyr-rs/saphyr | licence files in the published crate archive |
| `scoped-tls` | `MIT/Apache-2.0` | https://github.com/alexcrichton/scoped-tls | licence files in the published crate archive |
| `scopeguard` | `MIT OR Apache-2.0` | https://github.com/bluss/scopeguard | licence files in the published crate archive |
| `serde` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde | licence files in the published crate archive |
| `serde_core` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde | licence files in the published crate archive |
| `serde_derive` | `MIT OR Apache-2.0` | https://github.com/serde-rs/serde | licence files in the published crate archive |
| `serde_json` | `MIT OR Apache-2.0` | https://github.com/serde-rs/json | licence files in the published crate archive |
| `sha2` | `MIT OR Apache-2.0` | https://github.com/RustCrypto/hashes | licence files in the published crate archive |
| `sharded-slab` | `MIT` | https://github.com/hawkw/sharded-slab | licence files in the published crate archive |
| `shlex` | `MIT OR Apache-2.0` | https://github.com/comex/rust-shlex | licence files in the published crate archive |
| `slab` | `MIT` | https://github.com/tokio-rs/slab | licence files in the published crate archive |
| `smallvec` | `MIT OR Apache-2.0` | https://github.com/servo/rust-smallvec | licence files in the published crate archive |
| `strsim` | `MIT` | https://github.com/rapidfuzz/strsim-rs | licence files in the published crate archive |
| `syn` | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn | licence files in the published crate archive |
| `syn` | `MIT OR Apache-2.0` | https://github.com/dtolnay/syn | licence files in the published crate archive |
| `tempfile` | `MIT OR Apache-2.0` | https://github.com/Stebalien/tempfile | licence files in the published crate archive |
| `thiserror` | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror | licence files in the published crate archive |
| `thiserror-impl` | `MIT OR Apache-2.0` | https://github.com/dtolnay/thiserror | licence files in the published crate archive |
| `thread_local` | `MIT OR Apache-2.0` | https://github.com/Amanieu/thread_local-rs | licence files in the published crate archive |
| `tracing` | `MIT` | https://github.com/tokio-rs/tracing | licence files in the published crate archive |
| `tracing-core` | `MIT` | https://github.com/tokio-rs/tracing | licence files in the published crate archive |
| `tracing-log` | `MIT` | https://github.com/tokio-rs/tracing | licence files in the published crate archive |
| `tracing-subscriber` | `MIT` | https://github.com/tokio-rs/tracing | licence files in the published crate archive |
| `typenum` | `MIT OR Apache-2.0` | https://github.com/paholg/typenum | licence files in the published crate archive |
| `unarray` | `MIT OR Apache-2.0` | https://github.com/cameron1024/unarray | licence files in the published crate archive |
| `unicode-ident` | `(MIT OR Apache-2.0) AND Unicode-3.0` | https://github.com/dtolnay/unicode-ident | licence files in the published crate archive |
| `utf8parse` | `Apache-2.0 OR MIT` | https://github.com/alacritty/vte | licence files in the published crate archive |
| `uuid` | `Apache-2.0 OR MIT` | https://github.com/uuid-rs/uuid | licence files in the published crate archive |
| `uuid-simd` | `MIT` | https://github.com/Nugine/simd | licence files in the published crate archive |
| `valuable` | `MIT` | https://github.com/tokio-rs/valuable | licence files in the published crate archive |
| `version_check` | `MIT/Apache-2.0` | https://github.com/SergioBenitez/version_check | licence files in the published crate archive |
| `vsimd` | `MIT` | https://github.com/Nugine/simd | licence files in the published crate archive |
| `wait-timeout` | `MIT/Apache-2.0` | https://github.com/alexcrichton/wait-timeout | licence files in the published crate archive |
| `walkdir` | `Unlicense/MIT` | https://github.com/BurntSushi/walkdir | licence files in the published crate archive |
| `wasip2` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/wasi-rs | licence files in the published crate archive |
| `wasm-bindgen` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen | licence files in the published crate archive |
| `wasm-bindgen-macro` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/macro | licence files in the published crate archive |
| `wasm-bindgen-macro-support` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/main/crates/macro-support | licence files in the published crate archive |
| `wasm-bindgen-shared` | `MIT OR Apache-2.0` | https://github.com/wasm-bindgen/wasm-bindgen/tree/master/crates/shared | licence files in the published crate archive |
| `winapi-util` | `Unlicense OR MIT` | https://github.com/BurntSushi/winapi-util | licence files in the published crate archive |
| `windows-link` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs | licence files in the published crate archive |
| `windows-result` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs | licence files in the published crate archive |
| `windows-sys` | `MIT OR Apache-2.0` | https://github.com/microsoft/windows-rs | licence files in the published crate archive |
| `wit-bindgen` | `Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT` | https://github.com/bytecodealliance/wit-bindgen | licence files in the published crate archive |
| `yaml_serde` | `MIT OR Apache-2.0` | https://github.com/yaml/yaml-serde | licence files in the published crate archive |
| `zerocopy` | `BSD-2-Clause OR Apache-2.0 OR MIT` | https://github.com/google/zerocopy | licence files in the published crate archive |
| `zerocopy-derive` | `BSD-2-Clause OR Apache-2.0 OR MIT` | https://github.com/google/zerocopy | licence files in the published crate archive |
| `zmij` | `MIT` | https://github.com/dtolnay/zmij | licence files in the published crate archive |

## Compiler representation adapters

These dependencies belong to the compiler or its external SDKs. They add no
runtime dependencies to generated packages. Cargo.lock and pnpm-lock.yaml
pin the package graph. The licence texts accompany the respective crate and
npm archives.

| Component | Licence | Role |
|---|---|---|
| [Apache Avro for Rust](https://github.com/apache/avro-rs) 0.20.0 | Apache-2.0 | Supplied-schema datum bridge |
| [base64](https://github.com/marshallpierce/rust-base64) 0.22.1 | MIT OR Apache-2.0 | npm integrity values and wheel records |
| bigdecimal, bon, bon-macros, ident_case, prettyplease, regex-lite, serde_bytes | MIT OR Apache-2.0 | Avro transitive dependencies |
| darling, darling_core, darling_macro, libm, quad-rand (Wasm only), strum, strum_macros | MIT | Avro transitive dependencies |
| adler2 | 0BSD OR MIT OR Apache-2.0 | Avro compression dependency |
| miniz_oxide | MIT OR Zlib OR Apache-2.0 | Avro compression dependency |
| [TypeSpec compiler and emitters](https://github.com/microsoft/typespec), [AJV](https://github.com/ajv-validator/ajv), ajv-formats | MIT | Official emission and JSON Schema validation |
| [protobufjs](https://github.com/protobufjs/protobuf.js) | BSD-3-Clause | Wire descriptor validation |
| [Apache Arrow JS](https://github.com/apache/arrow-js) | Apache-2.0 | IPC schema writing and read-back |
| [Sysand](https://github.com/sensmetry/sysand/tree/v0.2.1) | MIT OR Apache-2.0 | Separately installed local archive tool |

## Tools and runtime of the Java export

None of these is redistributed: `make export-toolchain` downloads each from its
publisher, and the generated source is licensed as the generated package
contract states.

| Component | SPDX | Upstream | Use |
|---|---|---|---|
| Eclipse Temurin JDK | `GPL-2.0-only WITH Classpath-exception-2.0` | https://adoptium.net | runs the generator |
| jsonschema2pojo and the jars of its release | `Apache-2.0`, with `MIT`, `BSD`, `EPL-2.0` and `GPL-2.0-only WITH Classpath-exception-2.0` parts | https://github.com/joelittlejohn/jsonschema2pojo | writes record classes |
| Jackson (`jackson-databind`, `jackson-core`, `jackson-annotations`) | `Apache-2.0` | https://github.com/FasterXML/jackson | runtime of the generated types |

## Tools and runtime of the C# export

None of these is redistributed: `make export-toolchain` downloads each from its
publisher. The generated source is licensed as the generated package contract
states, and the consumer restores the runtime packages.

| Component | SPDX | Upstream | Use |
|---|---|---|---|
| .NET SDK | `MIT`, with third-party notices in the archive | https://dotnet.microsoft.com | runs the generator and builds the types |
| Corvus.Json.Cli | `Apache-2.0` | https://github.com/corvus-dotnet/Corvus.JsonSchema | writes the types |
| Corvus.Text.Json, Corvus.Regex.Ecma262 | `Apache-2.0` | https://github.com/corvus-dotnet/Corvus.JsonSchema | runtime of the generated types |
| NodaTime | `Apache-2.0` | https://nodatime.org | runtime of the generated types |

