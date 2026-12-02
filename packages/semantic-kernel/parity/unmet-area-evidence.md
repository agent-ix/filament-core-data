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
108/115 documents agree; 15 divergence rows, 0 unadjudicated
```

| Property | Agreeing | Documents |
| --- | --- | --- |
| serialized-member-names | 92 | 96 |
| round-trip | 65 | 70 |
| presence-versus-null | 8 | 11 |
| unknown-member-states | 6 | 6 |
| defaults | 3 | 8 |
| relation-semantics | 11 | 11 |

| Package | Agreeing with the contract | Documents |
| --- | --- | --- |
| json-schema | 115 | 115 |
| typescript | 109 | 115 |
| python | 113 | 115 |
| rust | 108 | 115 |

## Every divergence, and who owns it

All 15 remaining rows are adjudicated. No row is closed by editing a golden
document, an expectation, a base, the oracle, or this register.

| Cause | Wrong side | Property | Rows | Adjudicated by |
| --- | --- | --- | --- | --- |
| `ir-unconstrained-value` | rust | decision | 4 | agent-ix/filament-core-data#78 |
| `ir-unconstrained-value` | typescript | decision | 5 | agent-ix/filament-core-data#78 |
| `ir-required-collection-presence` | rust | decision | 1 | agent-ix/filament-core-data#78 |
| `ir-required-collection-presence` | typescript | decision | 1 | agent-ix/filament-core-data#78 |
| `null-erased-on-serialization` | python | serialized-member-names | 1 | agent-ix/filament-core-data#129 |
| `null-erased-on-serialization` | rust | serialized-member-names | 1 | agent-ix/filament-core-data#129 |
| `null-accepted-for-non-nullable-optional` | python | decision | 1 | agent-ix/filament-core-data#129 |
| `null-accepted-for-non-nullable-optional` | rust | decision | 1 | agent-ix/filament-core-data#129 |

The string-facet lowering repair preserves `pattern` and `minLength` in the IR.
The two `ir-drops-string-scalar-constraints` adjudication groups no longer
reproduce and were removed after measurement. All four packages accept the
`filament` language in PAR-0112 and refuse old bare `quire` in PAR-0115.

**`ir-unconstrained-value`** — `DefaultDecl.value` is `{}` in the schema — any JSON value — and IR v1.1 has no any-type, so it lowers to a record with no fields. packages/semantic-kernel/losses.json records this as `unconstrained-value`; #78 is the expressiveness gap and #93 the v1.2 fix.

**`ir-required-collection-presence`** — `OperationDecl.params` is required-but-possibly-empty, which IR v1.1 cannot express, so it lowers to optional and the package admits a document omitting it. packages/semantic-kernel/losses.json records this as `required-collection-presence`; #78 is the expressiveness gap and #93 the v1.2 fix.

**`null-erased-on-serialization`** — An authored `null` on an unconstrained member is erased on the way back out — Rust by `skip_serializing_if = "Option::is_none"`, Python by `exclude_none=True` in the documented serialization path — so the round trip drops a member the contract preserves.

**`null-accepted-for-non-nullable-optional`** — A non-nullable optional member typed `str | None` accepts a written `null`, which the published schema refuses: optional and nullable are the same type in the generated package.

## Which owning issues this discharges, and which remain

The corpus owner is deciding on a stated scope. This evidence discharges the
measurement the unmet area names; it does not claim the named defects are fixed.

| Owning issue | Status against `UA-serialization-parity` |
| --- | --- |
| `#21` Rust/Serde backend | **Discharged as measured.** The crate decides all 115 documents and agrees on 108. Of its 7 divergence rows, 5 are rendered-from-IR (`#78`) and 2 are its own (`#129`). |
| `#22` TypeScript backend | **Discharged as measured.** The package decides all 115 documents and agrees on 109. All 6 of its divergence rows are rendered-from-IR (`#78`); no divergence is owned by `#22` itself. |
| `#23` Python backend | **Discharged as measured.** The package decides all 115 documents and agrees on 113, the highest of the three IR-independent paths. Both of its divergence rows are its own (`#129`). |
| `#11` semantic-core packages | **Not discharged.** `#11` owns the JSON Schema package, which agrees on 115 of 115 — but that figure is not independent evidence: the golden expectations are derived from the same published schemas ajv validates against, so the JSON Schema package is the contract's own voice in this measurement, not a fourth witness to it. `#11` also owns the IR lowering, and 11 of the 15 divergence rows are the `#78` expressiveness losses. |

The remaining owned defects are recorded under #78 and #129. The measurement
is complete with those adjudicated differences; it does not establish complete
agreement or close an unmet-area row.

## Publication

Nothing here publishes. Publication of all four kernel packages is blocked on
`agent-ix/quoin#290`; the record is
[`publication-gate.json`](./publication-gate.json).
