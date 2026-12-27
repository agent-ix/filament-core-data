# FR-090 — evidence for closing `UA-serialization-parity`

The corpus owner, `agent-ix/filament-core-data#20`, closed
`UA-serialization-parity` in Layer 4 ticket PLAT-80
(`agent-ix/filament-core-data#130`) after the four owning issues closed and
this measurement covered the generated packages.

## What was measured

One golden corpus of 115 kernel instance documents under
`packages/semantic-kernel/parity/golden/`, covering all 31 semantic declarations
(21 models, 1 union, 4 enums, 5 scalars; `EnumValueName` is exercised through
`EnumValue.value`) in the `positive` / `negative` /
`boundary` classes the existing conformance cases use. Every one of the four
packages decides every document; no package is excused from any document.

The five properties FR-090 names are exercised: serialized member names,
presence versus null, defaults, unknown-member states, and relation semantics.

Every answer — the contract's included — is lifted into the corpus verdict shape
by `project.mjs` and normalized by `substantive()` imported from
`conformance/oracle/index.mjs`. The harness defines no verdict, no
canonicalization and no comparison of its own; two answers agree when their
`substantive` projections are the same text. An undecided or unavailable answer
is counted unmet, never as a pass.

Reproduce with:

```
node --experimental-strip-types \
  --import ./packages/semantic-kernel/parity/emitters/ts-register.mjs \
  packages/semantic-kernel/parity/run.mjs
```

## The measured agreement

```
115/115 documents agree; 0 divergence rows, 0 unadjudicated
```

| Property | Agreeing | Documents |
| --- | --- | --- |
| serialized-member-names | 96 | 96 |
| round-trip | 70 | 70 |
| presence-versus-null | 11 | 11 |
| unknown-member-states | 6 | 6 |
| defaults | 8 | 8 |
| relation-semantics | 11 | 11 |

| Package | Agreeing with the contract | Documents |
| --- | --- | --- |
| json-schema | 115 | 115 |
| typescript | 115 | 115 |
| python (Pydantic BaseModel) | 115 | 115 |
| rust | 115 | 115 |

## Resolved divergences

| Case | Package | Repair | Owner issue |
| --- | --- | --- | --- |
| PAR-0019 | Python | Serialize with `exclude_unset=True` to preserve an explicit null while omitting an absent field. | agent-ix/filament-core-data#129 |
| PAR-0024 | Python | Run the Rust compiler's Pydantic nullability pass when emitting the kernel BaseModel package. | agent-ix/filament-core-data#129 |

The starting measurement was 113/115 with those two Python differences.
PLAT-172 had already restored Rust's unconstrained `DefaultDecl.value`, and
PLAT-2298 had already restored Rust's rejection of `FieldDecl.doc: null`.

## Closure scope

| Owning issue | Status against `UA-serialization-parity` |
| --- | --- |
| `#21` Rust/Serde backend | The Rust kernel crate agrees on all 115 documents. |
| `#22` TypeScript backend | The TypeScript kernel package agrees on all 115 documents. |
| `#23` Python backend | The Pydantic BaseModel kernel package agrees on all 115 documents. The Pydantic dataclass and msgspec families retain their existing qualification records, which document their absent-versus-null limitations. |
| `#11` semantic-core packages | All four generated kernel packages are available to measure. The JSON Schema package also supplies the schemas from which the expectations are derived. |

## Publication

Publication of all four kernel packages remains blocked pending a separate
owner decision. The record is
[`publication-gate.json`](./publication-gate.json).

## Remeasurement — 2026-12-27

The scalar-exclusion fixture extends the corpus to 116 documents.
The existing parity command measured the updated generated packages in run `r24961`:

```text
116/116 documents agree; 0 divergence rows, 0 unadjudicated
```

The agreement and divergence reports contain this measurement.
The 115-document results above describe the earlier corpus.
