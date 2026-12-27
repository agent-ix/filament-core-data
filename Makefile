# =============================================================================
# filament-core-data Makefile
# =============================================================================
# Delegates to pnpm scripts. The agent-ix/nodejs-actions reusable CI/release
# workflows drive `make install`, `make lint`, `make test`, `make build`.
# =============================================================================

# Keep every Poetry-backed lane on the same repository-local environment. This
# prevents a Python process launched by the Node matrix from resolving a
# different interpreter than the explicit Python targets.
export POETRY_VIRTUALENVS_IN_PROJECT := true
# Poetry also honors an inherited active virtual environment. Pin test targets
# to this checkout so an activated environment cannot redirect their subprocesses.
test test-all test-node test-python test-rust sysml-pilot-check compatibility-checks: export VIRTUAL_ENV := $(CURDIR)/.venv

.PHONY: install
install:
	pnpm install
# The Node suite starts Python processes (python_backend generation, the SysML
# pilot), so the Python environment is a
# prerequisite of `make test-node` and not only of `make test-python`. Before
# this line `make install` provisioned half of what `make test` runs.
	poetry install
	@command -v $(IXD) >/dev/null 2>&1 || echo "note: 'make figures-check' needs ixd; install it with: cargo install --git https://github.com/agent-ix/ix-diagrams ix-diagrams"

.PHONY: build
build:
	pnpm run build

# The three halves of the suite, one per toolchain, because one per toolchain is
# what a lane can install (issue #60).
#
# `test` was `test-node test-python`, and `test-node` ran `$(MAKE) rust` — so
# the Node lane, which installs no Rust toolchain, has been invoking cargo
# through a target named for another language. `make test-all` is the local
# everything; each named half is what a CI lane with that toolchain can run.
.PHONY: test
test: python-test-env-check test-node test-python sysml-pilot-check

.PHONY: test-all
test-all: python-test-env-check test-node test-rust test-python sysml-pilot-check

.PHONY: python-test-env-check
python-test-env-check:
	@{ command -v poetry >/dev/null 2>&1 && test -x "$(CURDIR)/.venv/bin/python"; } || { \
		echo 'Python test prerequisite missing: install Poetry and run `make install` to create the repository .venv.' >&2; \
		exit 1; \
	}

# FR-138-AC-3. The official pilot and JRE are gate-only capabilities stored in
# SYSML_PILOT_CACHE outside this repository. The check fails with provisioning
# details if either pinned artifact or the gate's jupyter-client is absent.
.PHONY: sysml-pilot-check
sysml-pilot-check: python-test-env-check
	node scripts/check-sysml-pilot.mjs

.PHONY: test-node
test-node: python-test-env-check
	node scripts/run-kernel-typescript-consumer.mjs
	PATH="$(CURDIR)/.venv/bin:$$PATH" pnpm run test

# The Python half of the suite (issue #23, FR-072). Before this target the
# repository had no entry point that ran pytest at all: `make test` was vitest
# alone, and the 131 assertions issues #20 and #34 added under `tests/` ran only
# when someone remembered to. Every gate this repository states about absent
# tooling — fail with a provisioning message, never skip — needs somewhere to
# run, so it runs here.
.PHONY: test-python
test-python: python-test-env-check
	poetry run pytest -q

.PHONY: lint
lint:
	$(MAKE) --keep-going lint-node lint-python

.PHONY: lint-node
lint-node:
	node scripts/run-lint.mjs --rust-backend

# Issue #23 (SR-105 FND-1191). `ruff` and `black` were pinned dev dependencies
# that no target ran, so their findings accumulated unseen. `make lint` is the
# entry point the CI action calls, so it is where they belong.
.PHONY: lint-python
lint-python:
	$(MAKE) --keep-going lint-ruff lint-black

.PHONY: lint-ruff
lint-ruff:
	poetry run ruff check python_backend tests scripts

.PHONY: lint-black
lint-black:
	poetry run black --check python_backend tests scripts

.PHONY: typecheck
typecheck:
	pnpm run typecheck

.PHONY: format
format:
	pnpm run format

.PHONY: format-check
format-check:
	pnpm run format:check

# -----------------------------------------------------------------------------
# semantic-core (issue #35) — compiled with the root-installed TypeSpec toolchain
# -----------------------------------------------------------------------------
# No workspace file and no package.json script: the build is a Makefile concern
# (NFR-014). The package itself ships to npm.ix (issue #40) for Wave 4 module
# consumption; the public packages remain issue #11.

.PHONY: semantic-core-compile
semantic-core-compile:
	pnpm exec tsp compile packages/semantic-core --no-emit
	pnpm exec tsp compile packages/semantic-core/relation-carrier --no-emit

.PHONY: semantic-core-generate
semantic-core-generate:
	node packages/semantic-core/scripts/generate.mjs
	node packages/semantic-core/scripts/generate.mjs --relation-carrier

.PHONY: semantic-core-check
semantic-core-check:
	node packages/semantic-core/scripts/generate.mjs --check
	node packages/semantic-core/scripts/generate.mjs --relation-carrier --check

# -----------------------------------------------------------------------------
# Conformance corpus and differential oracle (issue #20)
# -----------------------------------------------------------------------------
# The corpus lives entirely under conformance/ (NFR-016). `make test` already
# runs its gates through test/conformance-corpus.test.ts, so CI needs no
# workflow change; these targets are for running it directly.
#
# `conformance` is clock-free and produces a byte-identical report for an
# unchanged corpus. `conformance-audit` is the only entry point that reads a
# clock: it reports divergence-register entries past their review date.
#
# Both call node directly: issue #9's non-disruption gate requires package.json
# to stay byte-identical to main, so the corpus adds no script there.

.PHONY: conformance
conformance:
	node conformance/runner/differential.mjs
	node conformance/runner/schema-sites.mjs

.PHONY: conformance-audit
conformance-audit:
	node conformance/tools/audit.mjs

# -----------------------------------------------------------------------------
# TypeScript generation backend (issue #22)
# -----------------------------------------------------------------------------
# `generate` reads one IR document and writes a generated package to a
# caller-named directory. `generate-typescript-check` regenerates the committed
# fixture into a scratch directory *outside* the tree and compares; it never
# rewrites a committed artifact in place, because regenerating inside the
# working tree is the defect issue #49 records, where three unrelated
# changed-path gates failed at random against a file another suite was part way
# through rewriting.
#
# Both use the native compiler's generation command.

GENERATE_IR ?= test/fixtures/backends/typescript/input/semantic-ir.json
GENERATE_TARGET ?= typescript
GENERATE_OUT ?= dist/generated/typescript
GENERATE_FIXTURE ?= test/fixtures/backends/typescript/expected

.PHONY: generate-typescript
generate-typescript:
	$(SEMANTIC_COMPILER) generate --ir "$(GENERATE_IR)" --target "$(GENERATE_TARGET)" --out-root "$(GENERATE_OUT)" --manifest "$(GENERATE_OUT)/output-manifest.json"

.PHONY: generate-typescript-check
generate-typescript-check:
	@scratch=$$(mktemp -d) ; manifests=$$(mktemp -d) ; \
	trap 'rm -rf "$$scratch" "$$manifests"' EXIT ; \
	$(SEMANTIC_COMPILER) generate --ir "$(GENERATE_IR)" --target "$(GENERATE_TARGET)" --out-root "$$scratch" --manifest "$$manifests/output-manifest.json" && \
	diff -ru "$(GENERATE_FIXTURE)" "$$scratch"

# -----------------------------------------------------------------------------
# Contract compiler (issue #19)
# -----------------------------------------------------------------------------
# Resolve packages, run the Rust compiler's selected frontend, admit its IR and
# write the selected outputs. The feasibility spike's prototype is separate.

SEMANTIC_COMPILER ?= cargo run --quiet --locked -j 4 -p agent-ix-semantic-compiler --bin semantic-compiler --
PACKAGE ?= test/fixtures/compiler/shared/typespec/records-and-scalars
PACKAGE_PATHS ?=
COMPILE_OUT ?= dist/compiler/semantic-ir.json
IR ?= $(COMPILE_OUT)
PROFILE ?= default
ENTRY ?= types/main.tsp

.PHONY: compiler-compile
compiler-compile:
	$(SEMANTIC_COMPILER) compile --package "$(PACKAGE)" $(foreach root,$(PACKAGE_PATHS),--package-path "$(root)") $(if $(PROFILE),--profile "$(PROFILE)",) --entrypoint "$(ENTRY)" --out "$(COMPILE_OUT)"

.PHONY: compiler-inspect
compiler-inspect:
	$(SEMANTIC_COMPILER) inspect --ir "$(IR)" --package "$(PACKAGE)"

.PHONY: compiler-diff
compiler-diff:
	$(SEMANTIC_COMPILER) diff --old "$(OLD)" --new "$(NEW)" --out "$(DIFF_OUT)"

# -----------------------------------------------------------------------------
# Rust/Serde semantic codegen backend (issue #21)
# -----------------------------------------------------------------------------
# The native compiler generates the corpus. The comparator independently
# checks the generated crates, output manifests, determinism and formatting.
#
# CARGO_TARGET_DIR is set on every target rather than left to `.cargo/config.toml`,
# because the environment variable takes precedence over the config key and the
# authoring host sets it globally. A determinism gate that compares a rebuilt
# artifact against one another checkout left behind measures nothing.
#
# No target is allowed to skip. A gate whose toolchain is missing fails saying
# it could not run, which is what NFR-022-AC-1 requires.

# Inside `node_modules/`, deliberately. The directory has to be per-worktree, or
# a shared cargo target serves a determinism gate an artifact another checkout
# built; and it has to be somewhere `biome format .` does not walk, or every
# `make lint` after a `make rust-build` fails on cargo's own fingerprint JSON.
# `node_modules/` is already gitignored and already skipped by biome, so it is
# the one directory that satisfies both without touching `biome.json`, which
# NFR-023 prohibits.
export CARGO_TARGET_DIR := $(CURDIR)/node_modules/.cache/rust-target
RUST_OUT ?= $(CARGO_TARGET_DIR)/generated
RUST_CORPUS_BASES := $(CURDIR)/conformance/bases
RUST_CORPUS_GENERATOR := $(CARGO_TARGET_DIR)/debug/rust-serde-corpus
RUST_COMPILER_BIN := $(CARGO_TARGET_DIR)/debug/semantic-compiler

.PHONY: rust-toolchain-check
rust-toolchain-check:
	@command -v cargo >/dev/null || { echo "cargo is not on PATH: the Rust gates cannot run, and this is a failure rather than a skip"; exit 1; }
	@command -v rustfmt >/dev/null || { echo "rustfmt is not on PATH: the FR-060 formatter gate cannot run, and this is a failure rather than a skip"; exit 1; }

.PHONY: rust-corpus-tool
rust-corpus-tool: rust-toolchain-check
	cargo build --offline --locked -j 4 -p agent-ix-semantic-compiler --bin rust-serde-corpus

.PHONY: rust-generate
rust-generate: rust-corpus-tool
	"$(RUST_CORPUS_GENERATOR)" --bases "$(RUST_CORPUS_BASES)" --out "$(RUST_OUT)"

# The goldens under `test/fixtures/rust-serde/goldens/` are transcribed once, by
# `rust-goldens` writing into them. `rust-check` never writes there:
# it regenerates into a scratch directory under CARGO_TARGET_DIR and compares,
# so the check cannot pass by comparing a file to itself and cannot leave the
# tree dirty (FR-060-CON-1).
#
# The goldens hold the emitted *crates*. The output manifests generation writes
# beside them are not transcribed: they are `JSON.stringify` output that
# `biome format` reformats, so a committed manifest would make `make lint` and
# `make rust-check` demand two different files. The manifest is gated instead
# by `--manifests`, which reads the freshly generated ones and checks the file
# list each carries is sorted by path by code point (FR-060-AC-10).
GOLDENS := test/fixtures/rust-serde/goldens
RUST_GOLDEN_SCRATCH := $(CARGO_TARGET_DIR)/golden-write
RUST_CHECK_SCRATCH := $(CARGO_TARGET_DIR)/golden-check

.PHONY: rust-goldens
rust-goldens: rust-corpus-tool
	rm -rf $(GOLDENS) $(RUST_GOLDEN_SCRATCH)
	mkdir -p $(GOLDENS) $(RUST_GOLDEN_SCRATCH)
	"$(RUST_CORPUS_GENERATOR)" --bases "$(RUST_CORPUS_BASES)" --out "$(RUST_GOLDEN_SCRATCH)"
	for crate in $(RUST_GOLDEN_SCRATCH)/*/; do cp -r "$${crate%/}" $(GOLDENS)/; done

.PHONY: rust-check
rust-check: rust-corpus-tool
	cargo test --offline --locked -j 4 -p agent-ix-semantic-compiler --test diagnostic_registers -- --test-threads=4
	rm -rf $(RUST_CHECK_SCRATCH)
	mkdir -p $(RUST_CHECK_SCRATCH)
	"$(RUST_CORPUS_GENERATOR)" --bases "$(RUST_CORPUS_BASES)" --out "$(RUST_CHECK_SCRATCH)"
	diff -ru -x '*.output-manifest.json' "$(GOLDENS)" "$(RUST_CHECK_SCRATCH)"
	node scripts/build-rust-backend-goldens.mjs --manifests $(RUST_CHECK_SCRATCH)
	node scripts/build-rust-backend-goldens.mjs --determinism "$(RUST_CORPUS_GENERATOR)"
	node scripts/build-rust-backend-goldens.mjs --rustfmt

.PHONY: rust-docs
rust-docs:
	node scripts/build-rust-backend-docs.mjs

.PHONY: rust-docs-check
rust-docs-check:
	node scripts/build-rust-backend-docs.mjs --check

.PHONY: rust-build
rust-build: rust-toolchain-check
	cargo build --offline --workspace --locked
	cargo fmt --all -- --check

# The workspace lint gate (issue #60). Until this target existed, `cargo clippy`
# ran over exactly one crate — `extraction-frontend-test` — so every other
# member's lints were unmeasured. `--no-deps` keeps the gate about this
# workspace's own code, as NFR-033-AC-7 already requires of the crate-level run.
.PHONY: rust-clippy
rust-clippy: rust-toolchain-check
	@command -v cargo-clippy >/dev/null 2>&1 || cargo clippy --version >/dev/null 2>&1 || { echo "cargo clippy is not installed (rustup component add clippy): the workspace lint gate cannot run, and this is a failure rather than a skip"; exit 1; }
	cargo clippy --workspace --locked --all-targets --no-deps -- -D warnings

# Downloads the pinned generators of the Java and C# exports into the user
# cache and checks each against the committed lock.
.PHONY: export-toolchain
export-toolchain: rust-toolchain-check
	cargo run --locked -j 4 -p agent-ix-export-toolchain -- fetch

.PHONY: rust-test
rust-test: rust-toolchain-check export-toolchain
	cargo test --offline --workspace --locked
	cargo test --offline --locked -j 4 --manifest-path crates/module-manifest-reader/Cargo.toml -- --test-threads=4
	node scripts/run-kernel-rust-consumer.mjs

.PHONY: rust-conformance
rust-conformance: rust-toolchain-check
	cargo build --offline --locked -p agent-ix-conformance-adapter
	node conformance/runner/differential.mjs

.PHONY: rust-install-from-artifact
rust-install-from-artifact: rust-toolchain-check
	cargo build --offline --locked -j 4 -p agent-ix-semantic-compiler --bin semantic-compiler
	node scripts/check-rust-artifact.mjs "$(RUST_COMPILER_BIN)"

# rustdoc-only lints (issue PLAT-856): `missing_docs` fires under plain
# `cargo check`/clippy and is already covered by `rust-clippy`, but
# `rustdoc::broken_intra_doc_links` only fires when rustdoc itself runs, which
# no other target does. Not to be confused with `rust-docs`/`rust-docs-check`
# above: those run `scripts/build-rust-backend-docs.mjs` against the
# backend mapping and diagnostic registries rather than workspace Rustdoc.
.PHONY: rust-doc-lint
rust-doc-lint: rust-toolchain-check
	RUSTDOCFLAGS="-D warnings" cargo doc --offline --workspace --locked --no-deps

# The consolidated Rust gates `make test-rust` runs.
# `rust-toolchain-check` is a prerequisite of every one of them, so a machine
# with no Rust toolchain fails here naming what it could not run. That is the
# intended reading: an absent toolchain is a red suite, never a green one.
.PHONY: rust
rust: rust-check rust-build rust-clippy rust-test rust-conformance rust-install-from-artifact rust-doc-lint

# The Rust half of the suite, named where a reader looks for it (issue #60).
#
# Every gate below already ran, but only as a step inside `test-node` — so the
# Makefile's own vocabulary said this repository had a Node half and a Python
# half, and anyone asking "what runs the Rust gates" had to read the recipe of a
# target named for another language. The extraction-frontend crate's gates were
# not in `make test` at any depth.
.PHONY: test-rust
test-rust: python-test-env-check
	$(MAKE) rust extraction-frontend-test spec-to-targets

.PHONY: state-field-authoring
state-field-authoring: rust-toolchain-check
	cargo test --offline --locked -j 4 -p agent-ix-semantic-compiler --features module-qualification --test state_field_authoring -- --test-threads=4

.PHONY: rust-deep
rust-deep: rust-toolchain-check
	cargo test --offline --locked -j 4 -p agent-ix-semantic-compiler --test rust_backend_deep -- --include-ignored --test-threads=4 --nocapture

# The semantic kernel (issue #11). `semantic-kernel` writes every generated
# artifact; `semantic-kernel-check` writes nothing and fails if any would
# change. Publication remains blocked pending a separate owner decision.
.PHONY: semantic-kernel
semantic-kernel:
	node scripts/build-semantic-kernel.mjs

# The kernel scratch lives outside the working tree, and outside every
# CARGO_TARGET_DIR a `rust-*` target writes to, so no check can pass by
# comparing a file to itself, none can be served a stale artifact another gate
# left behind, and none can leave the tree dirty (FR-086-CON-3, FR-086-AC-10).
KERNEL_SCRATCH := $(shell printf '%s/fcd-semantic-kernel-%s' "$${TMPDIR:-/tmp}" "$(notdir $(CURDIR))")

# Neither writing target is a prerequisite here: a check that regenerates its
# own baseline compares a file to itself.
.PHONY: semantic-kernel-check
semantic-kernel-check:
	node scripts/build-semantic-kernel.mjs --check
	node scripts/check-semantic-kernel-crate.mjs --tree $(KERNEL_SCRATCH)/tree
	node scripts/check-semantic-kernel-crate.mjs --manifest
	node scripts/check-semantic-kernel-crate.mjs --rustfmt
	node scripts/check-semantic-kernel-crate.mjs --build $(KERNEL_SCRATCH)/build
	node scripts/check-semantic-kernel-crate.mjs --gate
	$(SEMANTIC_COMPILER) kernel-publication-check packages/semantic-kernel/parity/publication-gate.json
	rm -rf $(KERNEL_SCRATCH)

# The kernel's Python packages (FR-087). `semantic-kernel-python` regenerates
# the tree through the qualified issue #23 route; `--check` writes nothing and
# fails naming the first path a fresh generation would change. Generation only:
# publication remains blocked pending a separate owner decision.
.PHONY: semantic-kernel-python
semantic-kernel-python:
	poetry run python -m python_backend.kernel.emit

.PHONY: semantic-kernel-python-check
semantic-kernel-python-check:
	poetry run python -m python_backend.kernel.emit --check

# The kernel's cross-language parity measurement (FR-090).
# `semantic-kernel-parity` runs every package's decision emitter over the shared
# golden corpus and writes `agreement.json` and `divergences.json`;
# `--check` writes nothing and fails if a fresh run would change either. Both
# fail on a divergence row no adjudication entry owns, and on an adjudication
# entry the run does not reproduce. Publication of all four packages remains blocked.
PARITY_RUN := node --experimental-strip-types \
	--import ./packages/semantic-kernel/parity/emitters/ts-register.mjs \
	packages/semantic-kernel/parity/run.mjs

.PHONY: semantic-kernel-parity
semantic-kernel-parity:
	$(PARITY_RUN)

.PHONY: semantic-kernel-parity-check
semantic-kernel-parity-check:
	$(PARITY_RUN) --check

# Assess archived compatibility checks and the canonical release boundary.
.PHONY: compatibility-gate compatibility-checks compatibility-measure compatibility-measure-check
compatibility-gate:
	$(SEMANTIC_COMPILER) compatibility-gate --candidate-run "$(CANDIDATE_RUN)" --out-dir "$(RUN_DIR)" $(if $(PREDECESSOR_RUN),--predecessor-run "$(PREDECESSOR_RUN)") $(if $(PROGRAM_EVIDENCE),--program-evidence "$(PROGRAM_EVIDENCE)")

compatibility-checks: python-test-env-check semantic-kernel-parity-check
	$(SEMANTIC_COMPILER) kernel-publication-check packages/semantic-kernel/parity/publication-gate.json
	pnpm exec vitest run test/conformance-corpus.test.ts -t TC-298 --no-color
	cargo test --offline --locked -j 4 -p agent-ix-semantic-compiler --lib -- compatibility::tests::published_cases_keep_their_dispositions_families_and_schema compatibility::tests::unknown_record_policy_transitions_agree --exact --test-threads=4
	cargo test --offline --locked -j 4 -p agent-ix-semantic-compiler --test kernel_emission --test diff_cli -- compatibility_gate_requires_full_package_agreement native_diff_accepts_repeated_evidence_and_preserves_exit_codes strict_diff_holds_conditional_and_unknown_comparisons strict_diff_refuses_invalid_inputs_and_existing_reports make_gate_keeps_its_checks_and_strict_comparison --exact --test-threads=4
	cargo test --offline --locked -j 4 -p agent-ix-semantic-compiler --test target_verdicts -- every_row --test-threads=4
	@echo 'Archived compatibility checks completed'

MEASUREMENT_SOURCE_REVISION ?= 052d2efb8379cadcfdb7b2b940bea284d3f35ee8
MEASUREMENT_SOURCE_ARCHIVE_SHA256 ?= af0c40e1e129d5f645cc5dd8ba8aa3abddd72748304d724d5f31f00afa98c7ed
MEASUREMENT_RECORD ?= docs/semantic-data-system/evidence/plat-293-native-json-measurement-052d2efb.json

compatibility-measure:
	FCD_MEASUREMENT_SOURCE_REVISION="$(MEASUREMENT_SOURCE_REVISION)" FCD_MEASUREMENT_SOURCE_ARCHIVE_SHA256="$(MEASUREMENT_SOURCE_ARCHIVE_SHA256)" FCD_MEASUREMENT_OUT="$(MEASUREMENT_OUT)" cargo test --release --offline --locked -j 4 -p agent-ix-semantic-compiler --test projection -- measure_candidate_native_json_serialization --ignored --exact --test-threads=4 --nocapture

compatibility-measure-check:
	FCD_CHECK_MEASUREMENT_INPUTS=1 FCD_MEASUREMENT_RECORD="$(MEASUREMENT_RECORD)" FCD_MEASUREMENT_SOURCE_REVISION="$(MEASUREMENT_SOURCE_REVISION)" FCD_MEASUREMENT_SOURCE_ARCHIVE_SHA256="$(MEASUREMENT_SOURCE_ARCHIVE_SHA256)" cargo test --offline --locked -j 4 -p agent-ix-semantic-compiler --test projection -- retained_measurement_carries_locked_inputs_and_observations --exact --test-threads=4

# -----------------------------------------------------------------------------
# Spec-bundle extraction frontend (issue #36)
# -----------------------------------------------------------------------------
# `crates/extraction-frontend` is qualified on the Rust channel pinned in
# `rust-toolchain.toml` (NFR-033).
#
# `--locked` on every cargo call, so a resolver difference surfaces as a red
# gate with a Cargo.lock diff rather than as a silent rewrite.
# CARGO_TARGET_DIR is the per-worktree directory exported above.
#
# `clippy --no-deps`: cargo lints workspace path dependencies along with the
# requested package, and `agent-ix-semantic-ir` is linted by the workspace
# gate `rust-clippy`.
#
# `extraction-frontend-lift` takes BUNDLE, MODULES (space-separated,
# each one `--module`; the fixtures need both module roots) and OUT.
# `extraction-frontend-goldens` is the only writer of `fixtures/*/expected/`:
# it lifts every fixture bundle into a staging directory under
# CARGO_TARGET_DIR and installs the result, because a bundle root refuses a
# direct write (FR-097). `extraction-frontend-check` regenerates into a scratch
# directory under CARGO_TARGET_DIR and `diff -ru`s each committed `expected/`
# against it; it never writes under `fixtures/`, and a fixture that is not a
# bundle root (`negatives/<CODE>/constructed.json`) is not regenerated and so
# not diffed. `extraction-frontend-audit` scans the workspace lock (cargo
# audit reads it as written and has no `--locked`); `--deny yanked` mirrors
# the crate's `deny.toml` advisory policy, which cargo audit cannot read.
# EXTRACTION_FIXTURES, EXTRACTION_MANIFEST and EXTRACTION_LOCKFILE point the
# check, deny and audit gates at a scratch copy so `tests/make.rs` can
# falsify them without touching the tree.

EXTRACTION_CRATE := agent-ix-extraction-frontend

.PHONY: extraction-frontend-build
extraction-frontend-build: rust-toolchain-check
	cargo build --locked -p $(EXTRACTION_CRATE) --features cli
	cargo fmt -p $(EXTRACTION_CRATE) -- --check

.PHONY: extraction-frontend-test
extraction-frontend-test: rust-toolchain-check
	cargo test --locked -p $(EXTRACTION_CRATE) --features cli
	cargo clippy --locked -p $(EXTRACTION_CRATE) --features cli --no-deps --all-targets -- -D warnings

# `extraction-frontend-evidence` runs the crate's `#[ignore]`d static-evidence
# tests (the Make, change-set, audit and toolchain rehearsals, which nest
# `cargo test`, `make`, or the network-backed `cargo deny`/`cargo audit`), so
# the rows they bind have a named producer (SR-170 FND-1505). A test
# `#[ignore]`d as *blocked* on an open issue fails by design until the issue
# closes and is skipped here by name; run one deliberately with
# `cargo test -p agent-ix-extraction-frontend -- --ignored --exact <name>`.
#
# The list names the tests blocked on an open issue, and an entry is removed in
# the change that unblocks its test. No test is blocked today.
EXTRACTION_BLOCKED_TESTS :=
.PHONY: extraction-frontend-evidence
extraction-frontend-evidence: rust-toolchain-check
	cargo test -p $(EXTRACTION_CRATE) --features cli --locked --offline --no-fail-fast -- --ignored $(foreach test,$(EXTRACTION_BLOCKED_TESTS),--skip $(test))

EXTRACTION_FIXTURES ?= crates/extraction-frontend/fixtures
EXTRACTION_MANIFEST ?= crates/extraction-frontend/Cargo.toml
EXTRACTION_LOCKFILE ?= Cargo.lock
EXTRACTION_GOLDEN_STAGING := $(CARGO_TARGET_DIR)/extraction-frontend-goldens
EXTRACTION_CHECK_SCRATCH := $(CARGO_TARGET_DIR)/extraction-frontend-check
EXTRACTION_RUN := cargo run --locked -p $(EXTRACTION_CRATE) --features cli --bin extraction-frontend --
MODULES ?= $(EXTRACTION_FIXTURES)/modules/fixture-domain $(EXTRACTION_FIXTURES)/modules/fixture-edges
OUT ?= dist/semantic-ir.json

.PHONY: extraction-frontend-lift
extraction-frontend-lift: rust-toolchain-check
	@test -n "$(BUNDLE)" || { echo "BUNDLE=<bundle root> is required"; exit 2; }
	@test -n "$(OUT)" || { echo "OUT=<document path> is required"; exit 2; }
	$(EXTRACTION_RUN) lift --bundle $(BUNDLE) $(foreach module,$(MODULES),--module $(module)) --out $(OUT)

.PHONY: extraction-frontend-goldens
extraction-frontend-goldens: rust-toolchain-check
	rm -rf $(EXTRACTION_GOLDEN_STAGING)
	$(EXTRACTION_RUN) lift --write-goldens --fixtures $(EXTRACTION_FIXTURES) --staging $(EXTRACTION_GOLDEN_STAGING)

.PHONY: extraction-frontend-check
extraction-frontend-check: rust-toolchain-check
	rm -rf $(EXTRACTION_CHECK_SCRATCH)
	$(EXTRACTION_RUN) lift --write-goldens --fixtures $(EXTRACTION_FIXTURES) --into $(EXTRACTION_CHECK_SCRATCH)
	@status=0; for expected in $$(find $(EXTRACTION_FIXTURES) -type d -name expected | sort); do \
	  test -f "$$expected/../spec/spec.md" || continue; \
	  rel=$${expected#$(EXTRACTION_FIXTURES)/}; \
	  echo "diff -ru $$expected $(EXTRACTION_CHECK_SCRATCH)/$$rel"; \
	  diff -ru "$$expected" "$(EXTRACTION_CHECK_SCRATCH)/$$rel" || status=1; \
	done; exit $$status

# -----------------------------------------------------------------------------
# The end-to-end spec path (EPIC #100 criterion 2)
# -----------------------------------------------------------------------------
# One gate for the whole chain: markdown bundle -> Rust lift -> semantic IR ->
# every generated target. The lift and each backend already have gates of their
# own; none of them asserts that the two halves join, because every backend gate
# reads a hand-written IR fixture rather than the frontend's actual output.
#
# `SPEC_PIPELINE_BUNDLE` is overridable so the chain can be run against any
# bundle root on the dev host without editing this file. The default is the
# business bundle, which is the repository's only bundle authored wholly in the
# typed-table form the lift requires.
#
# The gate also always runs the `architecture` bundle (filament-core-data#173):
# it needs the extra `fixture-systems` module root business does not,
# so it is not folded into the overridable `SPEC_PIPELINE_BUNDLE` var and is
# staged into its own subdirectory. Its module roots are read out of the
# bundle's own `modules.json` rather than repeated here, so the two cannot
# drift apart. Both bundles compile or import the generated outputs after
# lift and generation.

SPEC_PIPELINE_BUNDLE ?= $(EXTRACTION_FIXTURES)/business
SPEC_PIPELINE_STAGING := $(CARGO_TARGET_DIR)/spec-to-targets
ARCHITECTURE_MODULES := $(addprefix $(EXTRACTION_FIXTURES)/,$(shell node -e "console.log(JSON.parse(require('fs').readFileSync('$(EXTRACTION_FIXTURES)/architecture/modules.json','utf8')).roots.join(' '))"))
ifeq ($(strip $(ARCHITECTURE_MODULES)),)
$(error ARCHITECTURE_MODULES is empty; $(EXTRACTION_FIXTURES)/architecture/modules.json named no roots)
endif

.PHONY: spec-to-targets
spec-to-targets: rust-toolchain-check export-toolchain
	rm -rf $(SPEC_PIPELINE_STAGING)
	mkdir -p $(SPEC_PIPELINE_STAGING)/business $(SPEC_PIPELINE_STAGING)/architecture
	$(SEMANTIC_COMPILER) compile --dialect spec-bundle --package "$(SPEC_PIPELINE_BUNDLE)" $(foreach module,$(MODULES),--module "$(module)") --out "$(SPEC_PIPELINE_STAGING)/business/semantic-ir.json"
	node scripts/spec-to-targets.mjs $(SPEC_PIPELINE_STAGING)/business/semantic-ir.json $(SPEC_PIPELINE_STAGING)/business --compile
	$(SEMANTIC_COMPILER) compile --dialect spec-bundle --package "$(EXTRACTION_FIXTURES)/architecture" $(foreach module,$(ARCHITECTURE_MODULES),--module "$(module)") --out "$(SPEC_PIPELINE_STAGING)/architecture/semantic-ir.json"
	node scripts/spec-to-targets.mjs $(SPEC_PIPELINE_STAGING)/architecture/semantic-ir.json $(SPEC_PIPELINE_STAGING)/architecture --compile

.PHONY: extraction-frontend-deny
extraction-frontend-deny: rust-toolchain-check
	cargo deny --manifest-path $(EXTRACTION_MANIFEST) check

.PHONY: extraction-frontend-audit
extraction-frontend-audit: rust-toolchain-check
	cargo audit --file $(EXTRACTION_LOCKFILE) --deny yanked

# =============================================================================
# Documentation figures
# =============================================================================
# Each package's docs/images/figures.json is rendered by `ixd build` (agent-ix/ix-diagrams).
# Install it with: cargo install --git https://github.com/agent-ix/ix-diagrams ix-diagrams

IXD ?= ixd
FIGURE_PACKAGES := schema packages/semantic-core

.PHONY: figures
figures:
	$(foreach package,$(FIGURE_PACKAGES),(cd $(package) && $(IXD) build docs/images/figures.json --out docs/images) &&) true

.PHONY: figures-check
figures-check:
	@command -v $(IXD) >/dev/null 2>&1 || { echo "ixd not found on PATH. Install it with: cargo install --git https://github.com/agent-ix/ix-diagrams ix-diagrams" >&2; exit 1; }
	$(foreach package,$(FIGURE_PACKAGES),(cd $(package) && $(IXD) build docs/images/figures.json --out docs/images --check) &&) true
