# Semantic conformance corpus and independent differential oracle

Issue [#20](https://github.com/agent-ix/filament-core-data/issues/20).
Requirements: FR-035..FR-039, NFR-015, NFR-016. Plan: `plan/Plan-009-conformance-corpus-and-oracle/`.

This directory is the yardstick the semantic compiler (issue #19) and its Rust,
TypeScript, and Python backends (issues #21, #22, #23) are judged against. It is
authored independently of all of them, because an oracle written by the
implementer of the thing it checks is not an oracle.

## What is here

| Path | What it is |
|---|---|
| `corpus.json` | The manifest: corpus version, construct register, unmet areas, base and case index |
| `bases/` | Contract-valid input bundles every case patches |
| `cases/<family>/` | One file per case: a base, a patch, a citation, and an expected result |
| `schema/` | The input-bundle, case, manifest, and adapter-result schemas, composing the published v1 schemas |
| `oracle/` | The verdict engine, the pinned schema layer, the canonical-JSON and patch dialect, and the import API |
| `oracle/rust-state-subset/index.json` | A supplemental test-only Rust reference index for state-field, state, transition, guard, and subset cross-field rules, with separate rule/case coverage |
| `adapters/registry.json` | The three declared adapter slots and who owns each |
| `runner/differential.mjs` | The harness |
| `diagnostic-codes.json` | The authoritative severity of each registered code, its deciding layer, and its contract clause |
| `instance-codes.json` | The closed register of the `agent-ix.instance.` codes generated targets report when they refuse an instance value |
| `defects.json` | Defects found in an implementation the corpus judges |
| `contract-gaps.json` | Disagreements with the published contract, recorded rather than repaired |
| `divergences.json` | Adapter divergences the run suppresses, each with an owner and a verdict |
| `thresholds.json` | The promotion thresholds proposed to each owning issue |
| `mutations.json` | The committed mutation catalogue |

## An input bundle

A case's input is a bundle, not a bare IR document: `ir` plus, when the case
needs them, `manifest`, `packageGraph`, `profile`, `mappings`, and
`consumerPolicy`. Each member is validated by its published schema.
`packageGraph` carries selected package identities, versions, imports, and
exports directly; the bundle carries no second lock or digest proof.
Without the bundle there is no way to state an unresolved import, a package
cycle, an unknown mapping, or undeclared loss, because
no semantic IR document carries any of those facts.

## Case shape and provenance

A case is a base id plus an ordered patch. The patch is RFC 6902 with one
declared extension, `x-repeat`, which appends `count` copies of a template with
`$i` replaced by the copy index and `$n` by its successor — that is how a case
that sits on a depth limit stays inside the minimization budget of 64 JSON
nodes. An indexed `replace` or `remove` must be preceded by a `test` op pinning
the member it edits, so that an edit to a base cannot silently re-aim a case.

Every case carries `derivedFrom`: the artifact, the locator, and the verbatim
quote its expectation was read from. The gate checks that the quote still occurs
in that artifact. Every case carries `provenance.blessedFromRun: false`. No case
in this corpus is blessed from a run.

The expected result carries `resultState` and an ordered diagnostic list. Each
entry is a `common.schema.json#/$defs/diagnostic` document with an RFC 6901
`pointer` beside it — beside, not inside, because the published diagnostic is
sealed and has no member for a location inside the document
(`contract-gaps.json` GAP-003). The gate compares `resultState`, and per
diagnostic the `code`, `severity`, `owner`, `blocking`, `pointer`, and `locus`.
`message` is authored prose beside the judgement and is not compared, so a
reworded diagnostic is not a corpus failure while a changed code or locus is.

## What the compatibility classification covers

The oracle classifies the **IR surface only**: type kinds, scalars, alias and
reference targets, sequence and map element types, fields and their presence,
nullability, units and defaults, constraints, variants, relationships,
operations, and extensions. `compatibility-report.schema.json` and FR-025
remain the authority for the profile, mapping, representation,
generated-target, and consumer-evidence surfaces; where both speak, the FR-025
report wins and this classification never overrides it. A change no rule models
classifies `unknown` rather than passing silently, because an unclassifiable
change prevents a compatible promotion.

## Supplemental Rust state and subset reference

`oracle/rust-state-subset/index.json` indexes a focused test-only Rust
reference for state-field binding, state and transition references, guards,
and field-subset references. The Rust integration test evaluates each indexed
case with a pure reference function derived from the published contract and
schema, then compares that result with the Rust semantic IR reader. The
reference imports no generator or producer code.

This index is not part of `corpus.json`; the JavaScript oracle and the
differential harness do not decide these cases, and the canonical corpus
version, adapter scores, and run report do not count them. The
`UA-state-machines-and-subsets` row remains in the canonical manifest to name
that boundary. Its rationale records that the supplemental Rust comparison
now supplies a second-reader check for the indexed rules without extending the
legacy JavaScript corpus oracle.

## Canonical form

The normalized form is `rfc8785-v1`: RFC 8785 object keys ordered by
UTF-16 code unit, no insignificant whitespace, and array order preserved.
Normalized documents carry exactly `{"algorithm":"rfc8785-v1"}` in their
`canonicalization` descriptor. A `digest` or any other extra descriptor member
is refused.
The supplementary-plane golden and its expected metadata live at
`test/fixtures/compiler/rfc8785/normalized-supplementary-plane.json`. The corpus publishes no package-lock fingerprint form.
This resolves the former GAP-004. [FR-145](../spec/functional/FR-145-name-the-normalized-ir-canonicalization.md)
defines the normalized form, and the separate package-lock fingerprint has
been retired.

## Versioning

`corpusVersion` is SemVer and is the only version a consumer pins for corpus
content. A minor version adds cases and changes no expected result of an
existing case, and it may tighten the oracle's verdict on inputs outside the
corpus.

In 5.0.0 the corpus owner recorded a `corpus-defect` verdict for `ENUM-004`
and `UNION-004` under [PLAT-200](https://linear.app/agent-ix/issue/PLAT-200).
Their expectations move from `conditional` to `breaking` because
[ARCH-008](../docs/semantic-data-system/compatibility.md#required-evolution-rules)
permits `additive` only for consumers that admit the new variant. `ENUM-007`
applies the same enum addition under a policy that surfaces unknown members
and expects `additive`.

In 6.0.0 the corpus owner recorded a `corpus-defect` verdict for `COMP-004`
under [PLAT-293](https://linear.app/agent-ix/issue/PLAT-293). Its expectation
changes from `additive` to `conditional` because a surfacing extension policy
supplies no evidence about acceptance of an added payload field. `COMP-006`
pins the same result under a rejecting extension policy. `COMP-005` covers
an optional addition without a policy. The IR-only corpus cannot establish
acceptance for every affected reader. The full report can consume an existing
target result for the field, including evidence of rejection. `COMP-007` and
`COMP-008` exercise an optional field with lower multiplicity 1 and a required
field with lower multiplicity 0, respectively.
The Pydantic BaseModel reader in the [published kernel v0.3.1](https://github.com/agent-ix/filament-core-data/tree/aa03bc4cfb19773e037df979a43161fd8fa5491d)
accepted `FieldDecl` in `PAR-0023` and rejected `PAR-0026`, which adds only
`undeclared: 1` to that payload.

In 7.0.0 the corpus owner recorded a `corpus-defect` verdict for `CONS-004`
under [PLAT-293](https://linear.app/agent-ix/issue/PLAT-293). Its expectation
changes from `conditional` to `breaking`. Increasing `Text.minLength` from 1
to 5 rejects an old one-code-point payload in generated JSON Schema and in
the independent instance oracle. `CONS-067` verifies that increasing the
integer minimum from 0 to 1 rejects 0. `CONS-068` covers an unchanged
interval when a redundant length bound changes. `CONS-069` verifies that a
field-local bound narrows the inherited text type. `COMP-009` and `COMP-010`
distinguish an alias with equal constraints from an alias that refuses a
payload formerly accepted by the field.

## Running it

```bash
make conformance          # corpus gates, the oracle over every case, the harness
make conformance-audit    # the only entry point that reads a clock
```

`make test` runs the same gates through `test/conformance-corpus.test.ts`, and
`poetry run pytest` runs the Python half through
`tests/test_conformance_corpus.py`. Nothing here opens a network connection.

## Amending a register row

Once a register row's owning issue closes, any ticket in the Layer 4
conformance milestone may amend that row. The amendment re-owns the row to an
open Linear ticket, or deletes it with its evidence in the same change. No case
expectation, base or oracle rule changes under this rule.

PLAT-80 closed `UA-serialization-parity` after its four owning issues closed.
The FR-090 [kernel parity measurement](../packages/semantic-kernel/parity/unmet-area-evidence.md)
records the scope and results.

## What this corpus does not do

- It judges the IR document layer. FR-090 measures generated-package
  serialization and deserialization against the kernel instance corpus.
- It repairs nothing. Where it disagrees with the published contract or with a
  merged artifact, it records the disagreement in `contract-gaps.json` with the
  issue that owns the decision.
- It publishes nothing. The import surface is `conformance/oracle/index.mjs`;
  adding it to the package's `exports` or `files` belongs to the issue #11
  publication gate.

## Consuming it

```js
import { loadCorpus, buildInput, oracleVerdict, compare }
  from "<checkout>/conformance/oracle/index.mjs";
```

Every loader returns a deep copy and resolves paths relative to the module, so
no particular working directory is needed.
