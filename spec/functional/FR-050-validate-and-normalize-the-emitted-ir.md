---
id: FR-050
title: "Validate and normalize the emitted semantic IR"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-010"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-027"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-028"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-029"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-048"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-146"
    type: "references"
  - target: "ix://agent-ix/filament-core-data/NFR-019"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-020"
    type: "constrained_by"
---
# [FR-050] Validate and normalize the emitted semantic IR

## Description

The compiler SHALL validate every IR document it emits or reads against the
published schema and against the cross-field rules the schema cannot express,
and SHALL define one normalized serialization of it, so that
"the same IR" is a byte comparison rather than a judgement.

## Inputs

- A semantic IR document at `contractVersion` `2.0.0`
- `schema/semantic/v1/semantic-ir.schema.json` and `common.schema.json`
- `importedExports`: the type identities the FR-047 resolution exports from imported packages, or the marker `unknown` when no resolution is available
- `fixtures/semantic/v1/negative/reader-cases.json`, the issue #34 cross-field negative cases
- The numeric scalar, decimal policy and literal encoding rules of [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)

## Outputs

- `src/compiler/ir/reader.mjs`: `readContractIr(document, { importedExports, limits })` returning diagnostics
- `src/compiler/ir/normalize.mjs`: `canonicalIr(document)` and `normalizeIr(document)` returning strings
- `src/compiler/ir/schema.mjs`: `validateIrDocument(document)` returning schema diagnostics
- `src/compiler/ir/applicability.mjs`: the one constraint applicability table the frontend and the reader share
- `src/compiler/schema-validate.mjs`: the compiled published-schema set, keyed by repository root

## Behavior

### Schema validation

- `validateIrDocument` SHALL validate against the published schema with a JSON Schema 2020-12 implementation.
- If validation fails, then `validateIrDocument` SHALL emit one `agent-ix.compiler.INVALID_IR` diagnostic per schema error, naming the failing instance pointer.

### Package and source revisions

- The semantic IR `source.version` and `package.version` SHALL admit either
  the existing SemVer spelling or a canonical non-negative integer string
  (`0` or `[1-9][0-9]*`), including `1`, and SHALL preserve the authored string
  through normalization. These are revision identifiers, so no numeric
  conversion or safe-integer bound applies to their string contents.
- The schema SHALL refuse JSON numbers, leading-zero integer strings, signed
  integer strings, fractional revision strings and strings with whitespace at
  the offending `version` member. `contractVersion`, `moduleVersion`, mapping,
  profile and extension versions retain their existing closed or SemVer rules.
- This reader contract aligns the boundary required by
  [FSL FR-056 AC19](https://github.com/agent-ix/filament-spec-language/blob/main/spec/functional/FR-056-admit-domain-package-model-declarations.md)
  and [FSpec TC-235 K2](https://github.com/agent-ix/filament-specification/blob/main/spec/test-cases/TC-235-business-construct-meaning-binding.md).
  K2's authored version `1`, unused population declaration (FR-142), and
  `Instant` binding to native `Timestamp` SHALL be retained. Native `Timestamp`
  continues to resolve to semantic scalar `datetime`. This boundary admission
  does not establish FSL's downstream declaration counts, normalization charges,
  native payload checks or runtime results.

### Cross-field rules

- `readContractIr` SHALL enforce the FR-027..FR-029 cross-field rules, each with the code named here:

| Rule | Code |
|---|---|
| `multiplicity.lower` is a non-negative integer and `upper`, where present, is an integer not less than `lower` | `agent-ix.semantic-ir.INVALID_MULTIPLICITY` |
| every field declares `multiplicity` | `agent-ix.semantic-ir.MISSING_MULTIPLICITY` |
| a `typeRef` names a declared type, alias, native or clock reference; one that names none of them raises it at the `typeRef`, and one that names a declared alias whose chain ends at nothing or closes a cycle raises nothing there, the defect being reported at the `target` of the alias at fault | `agent-ix.semantic-ir.UNRESOLVED_TYPE_REF` |
| `unit` is a non-empty symbol | `agent-ix.semantic-ir.INVALID_UNIT` |
| `unit` appears only on a field resolving to a `scalar` | `agent-ix.semantic-ir.UNIT_ON_NON_SCALAR` |
| a constraint keyword is one of the closed eleven | `agent-ix.semantic-ir.UNKNOWN_CONSTRAINT_KEYWORD` |
| a constraint keyword applies to its resolved subject | `agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE` |
| a constraint whose `appliesTo` names a field or operation parameter sits in that member's own `constraints` list | `agent-ix.semantic-ir.UNRESOLVED_TYPE_REF` at the constraint's `appliesTo` |
| a `pattern` regex compiles under ECMA-262 | `agent-ix.semantic-ir.INVALID_PATTERN` |
| a bound operand or an `enumValues` item is spelled for its subject's scalar ([FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md): a canonical integer string on `integer`, a canonical decimal string within the decimal policy on `decimal`, a finite JSON number on `float64`, one exactly a binary32 value on `float32`), and a dimension term `exponent` is a canonical integer string and a unit `scale` and `offset` are canonical rational strings ([FR-146](./FR-146-carry-clock-fields-and-a-dimension-and-unit-graph.md)) | `agent-ix.semantic-ir.INVALID_OPERAND` |
| a `defaultValue` on a numeric subject is spelled for its scalar by the same FR-144 rule | `agent-ix.semantic-ir.INVALID_DEFAULT_VALUE` |
| an integer value lies in `i128::MIN..=i128::MAX` (FR-144) | `agent-ix.semantic-ir.INTEGER_OUTSIDE_I128` |
| each resolution walk reaching a `decimal` scalar passes a node carrying a decimal policy (FR-144) | `agent-ix.semantic-ir.DECIMAL_POLICY_MISSING` |
| no resolution walk passes two nodes carrying a decimal policy (FR-144) | `agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT` |
| read from bytes, no JSON number denotes a whole value of magnitude above 2^53 (FR-144) | `agent-ix.semantic-ir.INEXACT_INTEGER` |
| read from bytes, every other JSON number has an exact RFC 8785 spelling (FR-144) | `agent-ix.semantic-ir.INEXACT_NUMBER` |
| `relationships` and `operations` appear only on a `record` | `agent-ix.semantic-ir.NODES_ON_NON_RECORD` |
| a relationship target resolves to a document type or an imported export | `agent-ix.semantic-ir.UNRESOLVED_RELATIONSHIP_TARGET` |
| a relationship's `sourceEnd.type`, where present, names the type declaring the relationship | `agent-ix.semantic-ir.INVALID_RELATIONSHIP_SOURCE` |
| a relationship category is one of the closed seven | `agent-ix.semantic-ir.UNKNOWN_EDGE_CATEGORY` |
| the composite relationship graph is acyclic | `agent-ix.semantic-ir.COMPOSITE_CYCLE` |
| `clauseId` is unique within a type | `agent-ix.semantic-ir.DUPLICATE_CLAUSE_ID` |
| a clause language is core or namespaced | `agent-ix.semantic-ir.UNKNOWN_CLAUSE_LANGUAGE` |
| a source-originated clause carries a `sourceSpan` | `agent-ix.semantic-ir.MISSING_SOURCE_SPAN` |
| operation `pre` and `post` name a declared `clauseId` | `agent-ix.semantic-ir.DANGLING_CLAUSE_REF` |
| operation parameter names are unique | `agent-ix.semantic-ir.DUPLICATE_PARAM` |
| node identities are unique within each list; an extension `identity` is unique per node (within one node's `extensions[]` and within the document-level `extensions[]`) and is never entered into the declaration-identity set, so two definitions each carrying `ix://agent-ix/semantic-core/ext/kernel-scalar` are admissible | `agent-ix.semantic-ir.DUPLICATE_IDENTITY` |
| a clock member has the FR-146 clock member shape, one diagnostic per breaking member | `agent-ix.semantic-ir.INVALID_CLOCK_MEMBER` |
| a constraint whose `appliesTo` is `ix://filament/native/Clock`, or an alias reaching it, carries a keyword other than `min` or `max` ([FR-146](./FR-146-carry-clock-fields-and-a-dimension-and-unit-graph.md)) | `agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE` |
| a dimension term, a unit `dimension` and each entry of a dimension equivalence's `dimensions` name a dimension of the document (FR-146) | `agent-ix.semantic-ir.UNRESOLVED_DIMENSION_REF` |
| a unit `target` names a unit of the document (FR-146) | `agent-ix.semantic-ir.UNRESOLVED_UNIT_REF` |
| dimension and unit identities are minted from their names, a base dimension has no terms, terms are strictly ascending with nonzero exponents, terms and unit targets form no cycle, every unit's scale is nonzero, a target shares its unit's dimension, a dimension has one root, with scale `1` and offset `0`, and a dimension equivalence has its minted identity, two distinct entries in ascending order, a positive `rootScale`, base pairs whose `rootScale` values multiply to one around every cycle, and either two base dimensions or two dimensions of equal normalized maps and the `rootScale` their base roots fix (FR-146) | `agent-ix.semantic-ir.INVALID_UNIT_GRAPH` |
| a unit-typed member has the FR-146 quantity member shape, one diagnostic per breaking member | `agent-ix.semantic-ir.INVALID_QUANTITY_MEMBER` |
| the document is an object | `agent-ix.semantic-ir.INVALID_DOCUMENT` |

- Where `importedExports` is the marker `unknown`, `readContractIr` SHALL suppress `UNRESOLVED_RELATIONSHIP_TARGET` for a target absent from the document and SHALL report the suppression to its caller, rather than reporting a defect it cannot see or passing a target it cannot check.
- `readContractIr` SHALL terminate on a cyclic alias chain, a cyclic composite relationship graph, and a document whose node count exceeds `maxNodes`, whose nesting exceeds `maxDepth`, or any of whose arrays exceeds `maxCollectionItems`, raising the corresponding limit diagnostic rather than recursing without bound.

### Numeric instance diagnostic codes

The cross-field table above validates an IR document. This table validates a
value against a numeric subject declared by that document, under
[FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md).
The two inputs and their pointers are distinct: a wrong IR operand remains
`agent-ix.semantic-ir.INVALID_OPERAND`, even when the same JSON value would be
valid instance data.

- A generated instance validator and the independent instance oracle SHALL
  report the following full codes for these cases, including through an alias
  or native type reference. The existing `typescript-backend` namespace is the
  public instance-code namespace for these cases; a conformance adapter for
  another target SHALL report the same code, without renaming its namespace.
- An instance diagnostic SHALL carry an RFC 6901 pointer rooted at the
  validated instance: `""` for a scalar root, `/value` for that field, and
  `/value/0` for its first collection element. Member names SHALL escape `~`
  and `/` as `~0` and `~1`; the pointer SHALL NOT name the IR declaration.

| Instance rule violated | Full code | Pointer |
|---|---|---|
| A safe integer requires a JSON number: a string (including `"5"`), boolean, object or array is supplied | `agent-ix.typescript-backend.NOT_AN_INTEGER` | The supplied value |
| A safe integer number has a fractional value; at an instance bytes entry point, its token has a fraction or exponent even when its value is whole (`5.0`, `5e0`) | `agent-ix.typescript-backend.NOT_AN_INTEGER` | The supplied value |
| A safe integer is a finite whole number outside `-9007199254740991..=9007199254740991` | `agent-ix.typescript-backend.INTEGER_OUT_OF_SAFE_RANGE` | The supplied value |
| A wide integer is not a canonical integer string: any JSON number (including `5` and `9007199254740992`), another JSON type, or a string such as `"01"`, `"-0"`, `"1.0"` or `"1e0"` | `agent-ix.typescript-backend.NOT_AN_INTEGER` | The supplied value |
| A canonical wide integer string exceeds a missing side's effective default bound | `agent-ix.typescript-backend.INTEGER_OUT_OF_SAFE_RANGE` | The supplied value |
| A unit-typed value ([FR-146](./FR-146-carry-clock-fields-and-a-dimension-and-unit-graph.md)) is a string that is not a canonical rational: `2/4`, `-6/9`, `1/1`, `-0`, `0/5`, `01/3`, `1.5`, `1/-2`, or one whose numerator or denominator lies outside `i128`; a generated validator and the independent oracle report it under the `semantic-ir` namespace that FR-146 names for this code | `agent-ix.semantic-ir.NON_CANONICAL_RATIONAL` | The supplied value |
| A float32 or float64 is supplied as a string, boolean, object or array | `agent-ix.typescript-backend.NOT_A_NUMBER` | The supplied value |
| A finite JSON number rounds to an infinite binary32 value on a float32 subject (`3.5e38`, `-3.5e38`) | `agent-ix.typescript-backend.NOT_A_NUMBER_VALUE` | The supplied value |
| A parsed input on a safe integer, float32 or float64 subject is NaN | `agent-ix.typescript-backend.NOT_A_NUMBER_VALUE` | The supplied value |
| A parsed input on a safe integer, float32 or float64 subject is positive or negative infinity | `agent-ix.typescript-backend.NOT_FINITE` | The supplied value |

- A validator SHALL apply presence and nullability rules before numeric rules,
  so an absent required field or disallowed `null` retains its existing
  `MISSING_REQUIRED` or `NULL_NOT_PERMITTED` code.
- A validator SHALL reject a wrong wire type or noncanonical spelling before
  converting it or evaluating authored numeric constraints. In particular, an
  unsafe JSON number on a wide subject raises `NOT_AN_INTEGER`, not
  `INTEGER_OUT_OF_SAFE_RANGE`; a parsed NaN or infinity on a wide integer
  subject likewise raises `NOT_AN_INTEGER` because its wire type is wrong.
- A validator SHALL reject a non-integral number before checking safe integer
  magnitude, and a non-finite value or binary32 overflow before checking float
  bounds. If a value has valid structural form and violates an authored bound,
  then the validator SHALL report that bound's `diagnosticCode` at the value,
  rather than replacing it with an effective-range fallback code.
- An instance bytes entry point SHALL examine the safe integer's number token
  before parsing loses its fraction or exponent. An already-parsed value entry
  point SHALL validate the value and SHALL NOT infer a lost token spelling;
  parsed `5.0` and `5e0` are indistinguishable from parsed `5`.

### Normalization

- The compiler SHALL normalize admitted documents with the FR-145 `rfc8785-v1` encoding, preserving each document array's order.
- The compiler SHALL preserve each field and operation parameter's schema-required boolean `nullable`, including an explicit `false`.
- The compiler SHALL preserve `multiplicity` and `presence` independently, as declared by FR-027 and FR-106.
- When the published schema refuses a submitted document, the compiler SHALL return the schema diagnostics before normalizing it. The independent conformance adapter may still compute its comparison bytes for a refused specimen as required by FR-059.
- The compiler SHALL validate its own emitted document before writing it.
- If that validation fails, then the compiler SHALL treat the failure as a blocking diagnostic rather than writing an invalid document.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-050-CON-1 | The compiler's reader is deliberately a third implementation beside the issue #34 TypeScript and Python readers; it SHALL NOT import either, so their agreement remains evidence rather than a tautology. Their agreement is a drift guard; the schema and FR-027..029 remain the authority. | Correctness | Static analysis and differential test |
| FR-050-CON-2 | This requirement SHALL NOT edit `tests/semantic_ir_reader.py` or `test/semantic-ir-v1-1-reader.ts` to make either agree with the compiler's reader after the fact — that would collapse the third-implementation evidence FR-050-CON-1 protects into a tautology. Invoking the Python reader from a test under `test/` is not an edit. Both files MAY be edited to keep their `multiplicity`/`presence` handling from disagreeing with the schema-required, independently-authored design FR-106 states (neither is ever derived from the other), and to keep their fixture lists current with what is published under `fixtures/semantic/v1/` — the same standard this requirement is itself held to — and to implement a rule a later requirement adds to the contract (such as [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)), written from that requirement rather than copied from the compiler's reader. | Non-disruption | Branch diff |
| FR-050-CON-3 | Normalization SHALL be idempotent: normalizing a normalized document yields identical bytes. | Correctness | Property test |
| FR-050-CON-4 | The reader SHALL terminate on every cyclic or oversized input rather than recursing without bound. | Safety | Fuzz |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-050-AC-1 | Every published positive fixture under `fixtures/semantic/v1/positive/` declaring contract `2.0.0` validates and yields zero reader diagnostics. Refusal of a document declaring any other `contractVersion` is asserted over an inline document. | Test |
| FR-050-AC-2 | Every case in `negative/reader-cases.json` yields the expected diagnostic code from the compiler's reader. | Test |
| FR-050-AC-3 | For every case in `negative/reader-cases.json`, the compiler's reader, the issue #34 TypeScript reader, and the Python reader produce the same set of codes; a disagreement fails the suite. | Integration |
| FR-050-AC-4 | `src/compiler/ir/reader.mjs` imports no module under `test/` or `tests/`, matching FR-050-CON-1; any edit to `test/semantic-ir-v1-1-reader.ts` or `tests/semantic_ir_reader.py` stays within what FR-050-CON-2 permits. | Analysis |
| FR-050-AC-5 | Compiling or reading admitted fields and operation parameters preserves their explicit boolean `nullable` and preserves their independent `presence` and `multiplicity`. For input documents, an absent `nullable` or any of `1`, `"true"`, `null`, `{}` at `nullable` produces a blocking schema diagnostic at the offending member before normalization. | Test |
| FR-050-AC-6 | `normalizeIr(normalizeIr(d))` equals `normalizeIr(d)` for every positive fixture and for generated documents. | Property |
| FR-050-AC-7 | Two admitted documents differing only in object key order have equal normalized bytes. Changing a semantic value or reordering unequal entries in a document array changes those bytes, as specified by FR-145. | Property |
| FR-050-AC-8 | An emitted document that fails validation is not written, and the failure is a blocking diagnostic naming the failing pointer. | Test |
| FR-050-AC-9 | A document whose alias chain is cyclic, one whose composite relationships are cyclic, one exceeding `maxNodes`, and one exceeding `maxDepth` each produce a diagnostic and terminate. | Test |
| FR-050-AC-10 | `INVALID_IR` diagnostics name the failing instance pointer, verified against a hand-computed pointer for a malformed fixture. | Test |
| FR-050-AC-11 | Every rule of the cross-field code table fires on a constructed document and produces exactly its named code. | Test |
| FR-050-AC-12 | With `importedExports` set to `unknown`, a relationship target absent from the document produces no diagnostic and one recorded suppression; with the resolution supplied, the same document produces `UNRESOLVED_RELATIONSHIP_TARGET`. | Test |
| FR-050-AC-13 | Over 512 mutated documents the reader returns diagnostics and never throws. | Fuzz |
| FR-050-AC-14 | Every code the table adds for [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md) (`INVALID_DEFAULT_VALUE`, `INTEGER_OUTSIDE_I128`, `DECIMAL_POLICY_MISSING`, `DECIMAL_POLICY_CONFLICT`, `INEXACT_INTEGER`, `INEXACT_NUMBER`) and the FR-144 `INVALID_OPERAND` spellings fire from the compiler's reader on a constructed document, and the compiler's reader, the TypeScript reader and the Python reader produce the same codes at the same pointers for each; an `integer` bound written as the JSON number `1` raises `INVALID_OPERAND` and `"1"` raises nothing. | Test |
| FR-050-AC-15 | Each row of the numeric instance diagnostic table is exercised at a scalar root, `/value`, and `/value/0`, with the exact full code and pointer asserted. Safe integer bytes `5.0` and `5e0` raise `NOT_AN_INTEGER`; their parsed values are accepted where `5` is accepted. A property named `a/b~c` reports `/a~1b~0c`. IR operands are tested separately and retain `INVALID_OPERAND` at their IR pointers. | Test |
| FR-050-AC-16 | A contract `2.0.0` reader-boundary fixture with source and package revisions `"1"` is admitted by Rust, Node and Python and preserves those strings through normalization. `"0"`, `"9007199254740993"` and existing SemVer spellings also remain unchanged; `""`, `"01"`, `"-1"`, `"1.0"`, `"1 "`, `"1e0"`, `"v1"` and JSON number `1` are refused at each offending revision member. Module versions remain SemVer. | Test |
| FR-050-AC-17 | Native direct admission uses the shared Rust schema and semantic decisions. A malformed JSON byte stream has a located parse refusal, and invalid IR carries the original blocking schema diagnostics and instance pointers before normalization can make it admissible. | Test |
| FR-050-AC-18 | Direct admission with unknown exports suppresses missing foreign field and relationship references, with a recorded declaration identity for each. Local and native references are still checked. An empty selection refuses the foreign references, while a selection naming the targets admits them. The strict bundle reader still requires actual graph exports. | Test |
| FR-050-AC-19 | Direct reference-kind admission accepts a target declared by the document or present in the selected package graph exports, as specified by [ADR-0009](../../docs/semantic-data-system/adr/0009-reference-target-resolution.md). Unknown exports, an empty selection, and an unrelated export leave an absent reference target blocking at its target pointer. Existing strict conformance bundle decisions remain intact. | Test |
| FR-050-AC-20 | A constraint whose `appliesTo` names a field or operation parameter, placed in a type definition's `constraints` or in another member's `constraints`, is refused with `agent-ix.semantic-ir.UNRESOLVED_TYPE_REF` at its `appliesTo` by the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader and the Python reader. | Test |
| FR-050-AC-21 | A constraint in a type definition's `constraints` whose `appliesTo` names another type or an alias is not refused for its subject by the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader and the Python reader, and one naming a unit is not refused by the Rust IR reader, the Rust TypeScript admission and the TypeScript v1-1 reader. | Test |
| FR-050-AC-22 | The independent oracle refuses the constraint of FR-050-AC-20 with the same code at the same pointer, for the corpus cases CONS-009 and CONS-010. | Test |
| FR-050-AC-23 | A constraint in a type definition's `constraints` whose `appliesTo` names no declared type, alias, field, operation parameter, native type reference or unit reference is refused with `agent-ix.semantic-ir.UNRESOLVED_TYPE_REF` at its `appliesTo` by the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test |
| FR-050-AC-24 | A `min`, `max`, `exclusiveMin` or `exclusiveMax` operand on a `decimal` subject is a canonical decimal string that is a value of the subject's decimal policy: the TypeScript v1-1 reader admits `"1.5"` on a `decimal` field of precision 10 and scale 2 in that field's own `constraints` and refuses the JSON number `1.5` with `agent-ix.semantic-ir.INVALID_OPERAND` at `operands/value`, as the Rust IR reader does. | Test |
| FR-050-AC-25 | A constraint in the own `constraints` list of a field, an operation parameter or a redefining field whose `appliesTo` names that member is admitted by the independent oracle and judged for applicability and operands over the member's `typeRef`. | Test |
| FR-050-AC-26 | A constraint whose `appliesTo` names a declared alias whose `target` names no declared type raises no diagnostic at its `appliesTo` and no `CONSTRAINT_NOT_APPLICABLE`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle, whether it sits in a type definition's list or in a field's or parameter's own list. | Test (TC-2180) |
| FR-050-AC-27 | An alias whose `target` names no declared type is refused with `agent-ix.semantic-ir.UNRESOLVED_TYPE_REF` at its `target`, and only there, when a constraint names it, by the Rust IR reader, the Rust TypeScript admission, the Python adapter and the independent oracle. | Test (TC-2180) |
| FR-050-AC-28 | An alias whose `target` names a field or an operation parameter, which is no declared type, is refused with `UNRESOLVED_TYPE_REF` at its `target` by the Rust TypeScript admission, as it is by the Rust IR reader, the Python adapter and the independent oracle. | Test (TC-2229) |
| FR-050-AC-29 | An alias chain of any length that ends at a `target` naming no declared type raises `UNRESOLVED_TYPE_REF` at that last `target` only, and at no earlier alias `target` of the chain, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader, the Python adapter and the independent oracle. | Test (TC-2233) |
| FR-050-AC-30 | Aliases that form a cycle raise `ALIAS_CYCLE` at the `target` of each alias in the cycle and nowhere else: an alias that only leads into the cycle raises nothing, and a constraint whose `appliesTo` names an alias of the cycle raises nothing at `appliesTo` and its keyword is not judged, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader, the Python adapter and the independent oracle. | Test (TC-2234) |
| FR-050-AC-31 | A field, parameter, sequence `items`, map `values`, variant `payloadType`, operation `returns` or reference `target` that names a declared alias whose chain ends at nothing or closes a cycle raises nothing at that position, and the member's own constraints are not judged, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader, the Python adapter and the independent oracle. | Test (TC-2235) |
| FR-050-AC-32 | A field typed by an alias whose `target` names a field raises `UNRESOLVED_TYPE_REF` at that `target` and no `ALIAS_CYCLE`, in the Rust TypeScript admission as in the other readers. | Test (TC-2236) |
| FR-050-AC-33 | An alias whose `target` names a field or an operation parameter ends its chain there: a constraint whose `appliesTo` names that alias is not judged, and a decimal walk that reaches the alias ends at it, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader, the Python adapter and the independent oracle. | Test (TC-2237) |
| FR-050-AC-34 | A field carrying `unit` whose `typeRef` names an alias that ends at nothing or closes a cycle, or names no declared type, raises nothing at its `unit`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2272) |

## Dependencies

- **Upstream**: [FR-027](./FR-027-declare-field-multiplicity-and-units.md), [FR-028](./FR-028-represent-relationships-operations-and-clauses.md), [FR-029](./FR-029-close-the-constraint-keyword-vocabulary.md), [FR-048](./FR-048-build-and-verify-the-lock-and-fingerprint.md)
- **Downstream**: [FR-045](./FR-045-define-the-frontend-seam.md), [FR-046](./FR-046-lower-typespec-to-contract-ir.md), [FR-051](./FR-051-diff-and-evolve-the-semantic-ir.md), [FR-052](./FR-052-provide-the-compiler-command-line.md)
- **Constrained by**: [NFR-019](../non-functional/NFR-019-deterministic-contract-compilation.md), [NFR-020](../non-functional/NFR-020-bounded-and-safe-compilation.md)
- **Open questions**: PLAT-2303: the Python reader (`UNRESOLVED_TYPE_REF`) and the independent oracle (`UNRESOLVED_TYPE_REF`) refuse a constraint whose `appliesTo` names a unit, which [FR-146-AC-23](./FR-146-carry-clock-fields-and-a-dimension-and-unit-graph.md) admits and the Rust IR reader, the Rust TypeScript admission and the TypeScript v1-1 reader admit.
