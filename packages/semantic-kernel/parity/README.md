# FR-090 — cross-language parity

Four generated kernel packages decide one shared corpus of kernel instance
documents. This directory measures whether they decided it the same way, and
records every disagreement against an owning issue.

Run it:

```
node --experimental-strip-types \
  --import ./packages/semantic-kernel/parity/emitters/ts-register.mjs \
  packages/semantic-kernel/parity/run.mjs
```

or `make semantic-kernel-parity`.

Current result:

```
115/115 documents agree; 0 divergence rows, 0 unadjudicated
```

## What is here

| Path | Written by | What it is |
| --- | --- | --- |
| `golden/PAR-NNNN.json` | authored | 115 kernel instance documents, all 31 semantic declarations, classes `positive` / `negative` / `boundary` |
| `golden.mjs` | authored | loads the corpus; names the four packages |
| `project.mjs` | authored | lifts an emitter answer into the corpus verdict shape |
| `emitters/*` | authored | one decision path per package; each returns `{id, resultState, wire, unknownFate}` |
| `run.mjs` | authored | runs every emitter, compares, writes the two reports |
| `agreement.json` | **generated** | per document and per property, what each package decided and whether it agrees |
| `divergences.json` | **`adjudication` authored, `rows` generated** | the divergence register |
| `unmet-area-evidence.md` | authored | the evidence for the corpus owner's closure of `UA-serialization-parity` |
| `publication-gate.json` | authored | the blocked publication record, canceled historical gate, and exact command list |

## How agreement is decided

The harness defines **no verdict, no canonicalization and no comparison of its
own** (FR-090-AC-9). Every answer, the contract's expectation included, is:

1. flattened by `project.mjs` into the corpus verdict shape — one diagnostic per
   wire leaf, addressed by an RFC 6901 pointer, the leaf's JSON text carried in
   `locus.jsonText`;
2. normalized by `substantive()` imported from `conformance/oracle/index.mjs`;
3. compared as text. Two answers agree when their `substantive` projections are
   the same string.

The comparison form is `rfc8785-v1`, the corpus's own. It is
not, and does not claim to be, `RFC8785-JCS-with-identity-sorted-sets-v1`, which
`conformance/contract-gaps.json` GAP-004 records as named but undefined.

`conformance/oracle/index.mjs` is the **only** module under `conformance/`
this directory imports (FR-090-CON-3), and the run writes nothing under
`conformance/` at all (FR-090-CON-2). An undecided or unavailable answer is
counted unmet, never as a pass.

## How a disagreement is closed

A divergence row names the document, the property, both decisions and which
side is wrong. The authored `adjudication` array in `divergences.json` binds each
row to the issue that owns the defect. After fixing the defect at its source,
remove its adjudication and regenerate the reports. The gate rejects both
unowned divergences and adjudications for divergences the run cannot reproduce.

A disagreement with the published contract rather than between two packages is
reported by **filing an issue** naming the owner
`conformance/contract-gaps.json` would assign — not by adding a row to that
file, which NFR-030 forbids. The
[closure evidence](./unmet-area-evidence.md) records the last two differences
and the scope of the Python measurement.

## Publication

Publication of all four packages is blocked pending a separate owner decision.
The parity run uses [`publication-gate.json`](./publication-gate.json).
