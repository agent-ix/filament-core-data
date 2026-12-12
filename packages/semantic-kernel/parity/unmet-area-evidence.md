# FR-090 — evidence for closing `UA-serialization-parity`

`conformance/corpus.json` carries the unmet area `UA-serialization-parity`,
owned by `#21`, `#22`, `#23` and `#11`, on the rationale that no generated
package existed to serialize. All four packages now exist under
`packages/semantic-kernel/`, and this document is the measured evidence offered
to `agent-ix/filament-core-data#20`, the corpus owner, for closing that row.

This requirement does not edit the row, its `rationale`, its `owningIssues`,
the `unmetAreas` register, `corpusVersion`, or the
"What this corpus does not do" section of `conformance/README.md`. Closing the
area is the corpus owner's act.

**The issue asking `#20` to close the row: `agent-ix/filament-core-data#130`.**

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
113/115 documents agree; 3 divergence rows, 0 unadjudicated
```

| Property | Agreeing | Documents |
| --- | --- | --- |
| serialized-member-names | 96 | 96 |
| round-trip | 69 | 70 |
| presence-versus-null | 9 | 11 |
| unknown-member-states | 6 | 6 |
| defaults | 7 | 8 |
| relation-semantics | 11 | 11 |

| Package | Agreeing with the contract | Documents |
| --- | --- | --- |
| json-schema | 115 | 115 |
| typescript | 115 | 115 |
| python | 113 | 115 |
| rust | 114 | 115 |

## Remaining divergences

| Case | Package | Difference | Owner issue |
| --- | --- | --- | --- |
| PAR-0019 | Python | Serialization omits a written null from the unconstrained default. | agent-ix/filament-core-data#129 |
| PAR-0024 | Python | Admission accepts written null on a non-nullable optional member. | agent-ix/filament-core-data#129 |
| PAR-0024 | Rust | Admission accepts written null on a non-nullable optional member. | agent-ix/filament-core-data#129 |

PLAT-172 preserves the unconstrained value domain of `DefaultDecl.value`
and the independently required presence of `OperationDecl.params`.
The four narrowing adjudications and the Rust serialization loss for
PAR-0019 stopped reproducing against the same golden inputs.

## Which owning issues this discharges, and which remain

| Owning issue | Status against `UA-serialization-parity` |
| --- | --- |
| `#21` Rust/Serde backend | Discharged as measured. The crate decides all 115 documents. One difference remains under #129. |
| `#22` TypeScript backend | Discharged as measured. The package agrees on all 115 documents. |
| `#23` Python backend | Discharged as measured. The package decides all 115 documents. Two differences remain under #129. |
| `#11` semantic-core packages | Not discharged as an independent witness. The JSON Schema package agrees on all 115 documents using the schemas that supply the corpus expectations. |

The measurement records the remaining #129 differences. The corpus owner
decides the disposition of the unmet-area row.

## Publication

Nothing here publishes. Publication of all four kernel packages is blocked on
`agent-ix/quoin#290`; the record is
[`publication-gate.json`](./publication-gate.json).
