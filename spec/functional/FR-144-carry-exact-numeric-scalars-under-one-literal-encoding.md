---
id: FR-144
title: "Carry exact numeric scalars under one numeric literal encoding"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-006"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-029"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-032"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-050"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-139"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-138"
    type: "references"
  - target: "ix://agent-ix/filament-core-data/NFR-009"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-019"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-spec-language/FR-092"
    type: "references"
  - target: "ix://agent-ix/filament-spec-language/FR-056"
    type: "references"
  - target: "ix://agent-ix/filament-spec-language/FR-091"
    type: "references"
  - target: "ix://agent-ix/filament-specification/FR-140"
    type: "references"
---
# FR-144: Carry exact numeric scalars under one numeric literal encoding

## Description

This requirement answers Linear AGE-2229, rows 1, 2, 3 and 5. Row 4
(rationals and quantities with units) has separate requirements.
[FR-142](./FR-142-declare-one-construct-per-object-type.md) carries Rational
value type declarations and [FR-146](./FR-146-carry-clock-fields-and-a-dimension-and-unit-graph.md)
covers the unit graph and quantity fields.

The semantic IR at contract `2.0.0` SHALL carry four numeric scalars, each
exact and unambiguous:

| `scalar` | Domain | Written value in the IR |
|---|---|---|
| `integer` | The integers its declared bounds admit; a bound is any integer in `i128::MIN..=i128::MAX` | Canonical integer string |
| `decimal` | Exact decimals `coefficient × 10^-scale` within its decimal policy `{precision, scale}` and its declared bounds | Canonical decimal string |
| `float32` | IEEE 754 binary32 finite values | JSON number |
| `float64` | IEEE 754 binary64 finite values | JSON number |

The scalar `number` is deleted. It meant "a JSON number", which most readers
hold as a binary double, so it could not say whether a value was an exact
decimal or a float, nor of what width. Every place that wrote `number` now
names one of the four.

Every number the IR carries is spelled by one encoding, shared with
filament-spec-language's QSL-642 rule (FSL FR-092, "A preimage holds integers in
two kinds of place"), so FSL intake and the FCD readers agree by construction:

- A *counter* (a count or position: `multiplicity.lower` and `upper`, a map
  bound's `lower` and `upper`, a `minLength` or `maxLength` operand, a source span's line and column, a
  decimal policy's `precision` and `scale`) is a JSON integer.
- An *integer value* (an integer bound, default, or enumerated value) is a
  canonical integer string at every magnitude, never a JSON number.
- A *decimal value* is a canonical decimal string, never a JSON number and
  never a binary float.
- A *float value* is a JSON number with an exact RFC 8785 spelling.
- No JSON number anywhere in a document may denote a whole value beyond
  ±2^53, because a reader holding numbers as binary doubles cannot tell such
  a value from its neighbours, so an integer that large is always a string.
  This holds even where RFC 8785 spells the number exactly (`1e20`), and so it
  also limits float values (see "Exact numbers").
- No other JSON number may lack an exact RFC 8785 spelling, because the FR-050
  canonical form writes every number through its nearest binary64 double, and
  a document holding such a number would normalize as a different value.

## Inputs

- A semantic IR document declaring `contractVersion` `2.0.0`, as bytes or as a
  parsed value
- The FR-032 kernel scalar library, `packages/semantic-core/kernel-scalars.json`

## Outputs

- Reader diagnostics for every violated rule below, each at an RFC 6901 pointer
- Generated targets whose numeric types and instance wire forms are exact, or a
  blocking refusal this requirement names

## Behavior

### Numeric scalars

- The schema SHALL admit exactly these `scalar` values: `boolean`, `integer`,
  `decimal`, `float32`, `float64`, `string`, `bytes`, `date`, `datetime`,
  `duration`, `uuid` and `any`.
- If a scalar type definition declares `scalar: "number"`, then the schema
  SHALL refuse it with `SCHEMA_VIOLATION` at `scalar`.
- The constraint applicability table SHALL admit `min`, `max`, `exclusiveMin`,
  `exclusiveMax` and `enumValues` on each of `integer`, `decimal`, `float32`
  and `float64`, and SHALL admit no other keyword on them.

### Canonical spellings

- A *canonical integer string* SHALL match `^(0|-?[1-9][0-9]*)$`: no leading
  zero, no `+`, no space, and `-` only before a nonzero value (FSpec
  `IntegerString`, the spelling FSL FR-092 gives an `integer` literal value).
- A *canonical decimal string* SHALL match
  `^(0|-?(0\.[0-9]*[1-9]|[1-9][0-9]*(\.[0-9]*[1-9])?))$`: a canonical integer
  part, and a fraction part only when the value is not whole, with no trailing
  zero. Zero is `0`, and no exponent is written. A canonical integer string is a
  canonical decimal string.
- Two decimal values written in the IR are equal exactly when their canonical
  decimal strings are byte-equal.

### The i128 ceiling

- Every integer value the IR carries SHALL lie in
  `i128::MIN..=i128::MAX` (`-170141183460469231731687303715884105728` to
  `170141183460469231731687303715884105727`), the ceiling FSL FR-091 fixes for
  integer bounds and literals.
- If an integer value lies outside that range, then each reader SHALL raise
  `agent-ix.semantic-ir.INTEGER_OUTSIDE_I128` at the value's pointer, naming the
  value as written and the limit it crosses.
- The ceiling SHALL cap written values only. An `integer` subject with no
  declared bound has no bound in the IR; the instance wire domain of a missing
  bound is stated under "Instance wire" below.

### Decimal policy

- A `decimal` subject SHALL be governed by one decimal policy
  `decimal: {precision, scale}`, where `precision` is a JSON integer in
  `1..=38` and `scale` is a JSON integer in `0..=precision`.
- The policy denotes the values whose canonical decimal string has at most
  `precision - scale` integer digits (a leading `0` of a value below one is not
  counted) and at most `scale` fraction digits. `precision` 38 is the largest
  whose coefficient bound `10^precision - 1` lies within the i128 ceiling.
- The published schema admits the `decimal` member on exactly three nodes: a
  field (an operation parameter is a field), an operation `returns`, and a type
  definition (`$defs/field`, `$defs/operation/properties/returns` and
  `$defs/typeDefinition` of `semantic-ir.schema.json`), and refuses it on any
  other node with `SCHEMA_VIOLATION`. A policy is read wherever the schema
  admits it: a walk that starts at or passes through a field, a parameter, an
  alias, a scalar definition or an operation `returns` carrying `decimal`
  consults that node's policy, and the nearer node's policy governs.
- A *resolution walk* is the walk FR-050 resolves a reference by: from a field
  through its `typeRef`, then through alias `target`s, to a scalar type
  definition or a native type reference. A walk *reaches decimal* when it ends
  at a scalar definition of scalar `decimal` or at `ix://filament/native/Decimal`.
- Each resolution walk that reaches decimal SHALL pass exactly one node carrying
  `decimal`, and that node's policy governs the walk's subject.
- If a field's walk, a constraint's walk from its `appliesTo`, or the walk from a
  sequence `items`, map `values`, variant `payloadType`, tuple position `typeRef`,
  operation `returns` or reference `target` reaches decimal and passes no node carrying `decimal`, then
  each reader SHALL raise `agent-ix.semantic-ir.DECIMAL_POLICY_MISSING` at that
  field, constraint or reference.
- The walk starts are closed: a field, a parameter, a constraint's `appliesTo`,
  a sequence `items`, a map `values`, a variant `payloadType`, a tuple
  position `typeRef`, an operation `returns` and a reference `target`. An alias `target` and an option `inner`
  start no walk and raise neither `DECIMAL_POLICY_MISSING` nor
  `DECIMAL_POLICY_CONFLICT` by themselves.
- If a walk passes two nodes carrying `decimal`, then each reader SHALL raise
  `agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT` at the nearer node's `decimal`,
  so a field never re-declares the policy its type already holds, whether or not
  the two agree.
- The `DECIMAL_POLICY_MISSING` site of a field or operation parameter is the
  member, of a constraint the constraint, of a sequence `items` the `items`
  member, of a map `values` the `values` member, of a variant `payloadType` the
  `payloadType` member, of an operation `returns` the `returns` member and of a
  reference `target` the `target` member. The `DECIMAL_POLICY_CONFLICT` site is the
  `decimal` member of the nearer node: the field's, or the alias's or scalar
  definition's, raised once when two walks share that node. When a walk passes
  two nodes, the nearer node's policy judges the walk's operands and default
  values.
- On a `boolean` subject only `enumValues` applies, and each of its items SHALL
  be a JSON boolean; an item of another type raises
  `agent-ix.semantic-ir.INVALID_OPERAND` at `operands/values/<i>`.
- A node's *own walk* starts at the node itself for a type definition and at its
  `typeRef` for a field, a parameter and an operation `returns`, and follows
  alias `target`s as a resolution walk does. If a node carries `decimal` and its
  own walk ends at a type that is no decimal scalar (an `integer`, `string` or
  other scalar that is not `decimal`, the native `Clock`, or a sequence, map,
  record, enumeration, union, tuple, option or reference definition), then each
  reader SHALL raise `agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT` at that
  node's `decimal`, once however many positions name the node, because the
  policy applies only to a decimal subject. The published schema admits the
  member on the node, so the refusal is the reader's.
- A node whose own walk ends at nothing or closes a cycle, a field or
  parameter typed by the native `Clock`, and a field, parameter or `returns`
  typed by a unit, raises nothing at its `decimal` under the rule above: the
  alias `target` that is at fault, or `INVALID_CLOCK_MEMBER` or
  `INVALID_QUANTITY_MEMBER` (FR-146), is the one diagnostic. An operation
  `returns` over the native `Clock` that carries `decimal` raises the
  `DECIMAL_POLICY_CONFLICT` above and no `INVALID_CLOCK_MEMBER`.
- An alias that carries `decimal` over the native `Clock` or over a unit is a
  type that is no decimal scalar and raises the `DECIMAL_POLICY_CONFLICT`
  above. A node whose `typeRef` or `target` names a field or a parameter has
  no walk, because that reference resolves to no declared type, and raises
  nothing at its `decimal`.

### Value sites

A *value site* is a bound operand (`min`, `max`, `exclusiveMin`,
`exclusiveMax`), an `enumValues` item, and a field's `defaultValue`, whose
subject resolves through its walk to a numeric scalar. A `defaultValue` of a
field whose subject is `any` is not a value site (FR-139).

- On an `integer` subject, each value site SHALL be a canonical integer string.
- On a `decimal` subject, each value site SHALL be a canonical decimal string
  that is a value of the subject's decimal policy; a bound is a value of the
  type it bounds, so FSL builds its coefficient bound by an exact shift with no
  rounding.
- On a `float64` subject, each value site SHALL be a finite JSON number.
- On a `float32` subject, each value site SHALL be a finite JSON number whose
  binary64 value is exactly a binary32 value, so the one spelling the FR-050
  canonical form writes for it names that binary32 value. A frontend lifting an
  authored float32 value SHALL round it to the nearest binary32 value, ties to
  even, and write that value.
- If a bound operand or an `enumValues` item breaks the rule for its subject,
  then each reader SHALL raise `agent-ix.semantic-ir.INVALID_OPERAND` at the
  operand or item.
- If a `defaultValue` breaks the rule for its subject, then each reader SHALL
  raise `agent-ix.semantic-ir.INVALID_DEFAULT_VALUE` at the `defaultValue`, once
  however many elements of a collection default break it; a default that is an
  integer outside `i128::MIN..=i128::MAX` raises `INTEGER_OUTSIDE_I128` there
  instead, as every integer value does.
- The spelling rule above judges only the `defaultValue` of a numeric subject.
  A `defaultValue` that is JSON `null` is admitted only on a member whose
  `nullable` is `true`. The `defaultValue` of a member whose
  `multiplicity.upper` is absent or greater than 1 is a JSON array whose
  elements are each judged as a single value and none is `null`; the
  `defaultValue` of a member whose `multiplicity.upper` is 1 is not an array. A
  `defaultValue` that breaks either rule raises `INVALID_DEFAULT_VALUE` at the
  `defaultValue`, once, whatever its subject. A default array that holds an
  integer outside `i128::MIN..=i128::MAX` raises `INTEGER_OUTSIDE_I128` whatever
  the element's position.
- A value site on an `integer` subject written as a JSON number SHALL raise the
  site's code whatever its magnitude: `1` is refused and `"1"` is admitted.
- A `date`, `datetime` or `duration` bound keeps its ISO 8601 string operand
  (FR-029).

### Exact numbers

- Each reader that reads a document from its bytes SHALL refuse a JSON number
  that has no exact RFC 8785 spelling, deciding from the number's source text by
  exact decimal reasoning, never from a parsed double, by the two cases FSL
  FR-056 states for `noncanonical_wire`:
  - a number denoting a whole value whose magnitude exceeds 2^53
    (`9007199254740992`), however spelled (`9007199254740993`, `1e20`,
    `18446744073709551615`), SHALL raise
    `agent-ix.semantic-ir.INEXACT_INTEGER` at its pointer;
  - any other number whose exact decimal value differs from that of the
    RFC 8785 text of its nearest binary64 double (`0.1000000000000000000001`,
    `1e-400`) SHALL raise `agent-ix.semantic-ir.INEXACT_NUMBER` at its pointer.
- A number with no finite binary64 value (`1e400`, `-1e400`) SHALL be
  classified from its source text like every other number, never reported as a
  parse failure; being whole beyond 2^53, it raises `INEXACT_INTEGER`.
- The rule SHALL cover every number of the document at any depth, the members of
  an `any` value included.
- Every binary64 value of magnitude at least 2^53 is whole, so a float value
  site lies within ±2^53 (`9007199254740992`): a `float32` or `float64` bound,
  default or enumerated value beyond it (`1e20`, or binary32's largest value
  `3.4028234663852886e38`) is refused with `INEXACT_INTEGER` when read from
  bytes, although RFC 8785 spells it exactly. The limit applies to values the
  IR writes, not to instance values, and FSL FR-056 refuses the same numbers.
- The two codes SHALL name the same condition as FSL's
  `noncanonical_wire`/`inexact-integer` and `noncanonical_wire`/`inexact-number`,
  so a document an FCD reader admits is never refused by FSL intake for a number
  spelling, and the reverse.
- A counter SHALL be a JSON integer in `0..=9007199254740991` (2^53 - 1). Under
  FSL FR-092's counter rule a counter is a JSON number up to 2^53 - 1 and a
  decimal string beyond; the IR admits no counter beyond, so every counter the
  IR holds is spelled the same under both rules.
- The Rust IR reader, the Rust TypeScript admission, the Python conformance
  adapter and the independent oracle SHALL apply that counter limit alike. The
  counters are the ones the definition above lists: a field's or an end's
  `multiplicity` `lower` and `upper`, a map bound's `lower` and `upper`, a source
  span's `startLine`, `startColumn`, `endLine` and `endColumn`, a `minLength` or
  `maxLength` operand, and a decimal policy's `precision` and `scale`. A counter of
  `9007199254740992` or more is refused with `SCHEMA_VIOLATION` at the counter, and
  `9007199254740991` is admitted. The published schema bounds `precision` and
  `scale` itself (a `maximum` of 38), so those two are schema-violation sites; every
  other counter is refused by a rule the published schema does not state, and that
  refusal applies only to a bundle with no schema-violation site.
- Open questions: PLAT-2324: the TypeScript v1-1 reader and the standalone Python
  reader have no schema layer and admit a counter of `9007199254740992`.
- A reader entry point that receives an already-parsed value SHALL apply every
  rule above except the two exact-number cases, which need the source text.

### Kernel scalars and native references

- The FR-032 kernel scalar library SHALL name `Integer` → `integer`,
  `Decimal` → `decimal`, `Float32` → `float32` and `Float64` → `float64`,
  beside its other members.
- `ix://filament/native/Float32` and `ix://filament/native/Float64` SHALL resolve as
  native type references, the names FSL FR-056 gives the same native types.

### Lifting

- The TypeSpec frontend SHALL lower the built-in scalars by this table:

| TypeSpec built-in | IR scalar | Bounds the frontend writes |
|---|---|---|
| `integer` | `integer` | none |
| `int8`, `int16`, `int32`, `int64` | `integer` | `min` and `max` of the signed width (`"-128"`, `"127"` for `int8`) |
| `uint8`, `uint16`, `uint32`, `uint64` | `integer` | `min` `"0"` and `max` of the unsigned width (`"18446744073709551615"` for `uint64`) |
| `safeint` | `integer` | `min` `"-9007199254740991"` and `max` `"9007199254740991"` |
| `float32` | `float32` | none |
| `float64`, `float` | `float64` | none |
| `decimal`, `decimal128` | `decimal` | none; the policy comes from `@decimal` |
| `numeric` | refused | — |

- The TypeSpec frontend SHALL write a width's bounds as constraints of a type
  definition, as FR-053 places every constraint: on a scalar declaration whose
  base is a width built-in, as constraints of that scalar definition; on a
  model property, an indexer value, a union variant or an operation parameter
  typed directly by one, as constraints of the alias FR-053 mints for that site
  over the package-local `Integer` definition, exactly as if the bounds were
  constraint decorators. No site typed by a width loses its bounds. The package-local `Integer` definition
  carries no bound.
- Where a member also carries an authored bound of the same keyword, the
  TypeSpec frontend SHALL write one bound per keyword, the tighter of the width
  bound and the authored one, so no two constraints share an identity.
- The TypeSpec frontend SHALL write the FR-053 `@decimal(precision, scale)`
  decorator as the `decimal` member of the scalar it decorates or, on a member,
  of the alias FR-053 mints for the member when the member carries a
  constraint, and of the field itself otherwise. This is the placement the
  spec-bundle and semantic-core paths use, so FR-098's cross-frontend
  projection sees one declaration lifted one way.
- If a member or scalar whose base is `decimal` or `decimal128` carries no
  `@decimal`, then the TypeSpec frontend SHALL raise the blocking
  `agent-ix.compiler.DECIMAL_POLICY_MISSING` at it.
- If a member or scalar whose base is `decimal128` carries a `@decimal` whose
  `precision` is above 34, the most decimal128 holds, then the TypeSpec
  frontend SHALL raise the blocking
  `agent-ix.compiler.DECIMAL_PRECISION_EXCEEDS_BASE` at it, naming the
  precision and the limit 34.
- If a member's type resolves to `numeric`, then the TypeSpec frontend SHALL
  raise the blocking `agent-ix.compiler.AMBIGUOUS_NUMERIC` at it, because
  `numeric` names no one of integer, decimal and float.
- The spec-bundle frontend SHALL write a `FieldDecl.type_ref.decimal` policy as
  the `decimal` member of the alias it mints for a constrained field (FR-093) or,
  for an unconstrained field, of the field itself.
- If a spec-bundle field's type is the kernel scalar `Decimal` and its
  `FieldDecl` carries no `decimal`, then the spec-bundle frontend SHALL raise the
  blocking `agent-ix.extraction-frontend.DECIMAL_POLICY_MISSING` at the row.
- Every frontend SHALL write each value site in the spelling the value-site
  rules above give its subject: a bound authored `min: 1` on an `Integer` field
  lifts to `"1"`, and one authored `min: 1.50` on a `Decimal` field lifts to
  `"1.5"`.
- The semantic-core lowering (FR-034) SHALL write `TypeRef.decimal` as the
  `decimal` member of the alias it mints for a constrained field or, for an
  unconstrained field, of the field itself; the IR carries no decimal extension.

### Instance wire

The instance wire is the JSON form a generated target reads and writes for a
value of a numeric subject. One wire form per subject keeps the backends in
agreement (NFR-009).

- The *subject* of a field, alias, constraint or other reference is its
  resolution walk: the nodes the walk passes and the scalar it ends at. A
  backend types, renders and checks a value by its own subject, never by the
  subject of an alias `target` the walk passes.
- The *bounds* of an `integer` subject are the `min`, `max`, `exclusiveMin` and
  `exclusiveMax` constraints that apply to any node of its walk.
- The *effective range* of an `integer` subject SHALL be `[lo, hi]`, where `lo`
  is the greatest of every `min` and of every `exclusiveMin` plus one, and `hi`
  is the least of every `max` and of every `exclusiveMax` minus one. Where it has
  no lower bound, `lo` is -(2^53 - 1); where it has no upper bound, `hi` is
  2^53 - 1. A `uint64` member with `@maxValueExclusive(100)` carries `max`
  `"18446744073709551615"` and `exclusiveMax` `"100"`, so its effective range
  is `[0, 99]`.
- The value a missing side takes belongs to the subject alone and is not a
  bound of any node, so an alias over an unbounded `integer` definition that
  declares `min` `"0"` and `max` `"18446744073709551615"` has the effective
  range `[0, 18446744073709551615]`.
- An `integer` subject is *safe* when its effective range lies within
  `-9007199254740991..=9007199254740991`, and *wide* otherwise.
- A safe `integer` subject's instance value SHALL be a JSON number with no
  fraction or exponent; a wide one's SHALL be a canonical integer string.
- A `decimal` subject's instance value SHALL be read from a JSON string matching
  `^-?(0|[1-9][0-9]*)(\.[0-9]+)?$` that denotes a value of its policy and is not
  a negative zero, trailing fraction zeros admitted (`"1.10"`); it SHALL be
  written with exactly `scale` fraction digits (`"1.10"` at scale 2, `"5"` at
  scale 0).
- Two decimal instance values SHALL be equal, ordered, and unique by their
  mathematical value, so `"1.1"` and `"1.10"` are one value.
- Every generated target SHALL decide `enumValues` membership and collection
  uniqueness over a `decimal` subject by mathematical value: an `enumValues`
  of `["1.1"]` admits `"1.10"`, and a `unique` collection holding `"1.1"` and
  `"1.10"` is rejected. Over an `integer` subject it SHALL decide them by
  integer value, and over a `float32` or `float64` subject by the IEEE 754
  equality [FR-057](./FR-057-enforce-constraints-in-generated-rust.md) states.
  For `float32`, uniqueness compares the nearest binary32 values, ties to
  even: `0.1` and `0.10000000149011612` are duplicates; positive and negative
  zero are also duplicates.
- A generated target SHALL convert a numeric `defaultValue` from its IR
  spelling to its subject's instance wire form before it substitutes or checks
  the default. `"42"` becomes the JSON number `42` on a safe `integer` subject
  and stays `"42"` on a wide one, and `"1.5"` becomes `"1.50"` on a
  `decimal(5, 2)` subject.
- A `float64` subject's instance value SHALL be a finite JSON number, read as
  its nearest binary64 value and written as the RFC 8785 text of that value.
- A `float32` subject's instance value SHALL be a finite JSON number, read as
  its nearest binary32 value (ties to even) and written as the shortest decimal
  text that reads back to that value; a number whose nearest binary32 value
  overflows SHALL be rejected.
- A generated validator SHALL reject an instance value outside its subject's
  effective range, decimal policy, or bounds with a structural or constraint
  code, never by narrowing or rounding it.

### Instance refusals and empty integer domains

- A generated instance validator and the independent oracle SHALL use the
  numeric instance diagnostic table in
  [FR-050](./FR-050-validate-and-normalize-the-emitted-ir.md), including its
  full codes, pointer roots, wire-type precedence and distinction between
  bytes and parsed-value entry points. IR readers continue to apply FR-050's
  separate cross-field table to numeric declarations.
- If an integer subject has `lo > hi`, then its instance domain SHALL be empty;
  a backend SHALL NOT swap the endpoints, widen the interval, or substitute a
  default value to make that domain inhabited.
- If a required, non-nullable collection has `multiplicity.lower > 0` and an
  empty integer element domain, then generated validators SHALL reject every
  instance of that field. This combination SHALL remain a valid input to code
  generation: the generated Rust type and constructor SHALL compile, and
  construction or validation SHALL return a rejection instead of fabricating
  an element or panicking.
- For such a collection, a missing field SHALL raise
  `agent-ix.typescript-backend.MISSING_REQUIRED` at the field, and an empty
  array SHALL raise `agent-ix.typescript-backend.COLLECTION_TOO_SHORT` at the
  field. A nonempty array whose elements have valid integer wire form SHALL
  raise each violated authored bound's `diagnosticCode` at the corresponding
  element pointer. For `min: "0"` and `max: "-1"`, `[0]` violates `max` and
  `[-1]` violates `min`; neither is a structural wire-type failure.
- If that collection instead has lower multiplicity zero, then an empty array
  SHALL remain admissible. Presence and nullability remain independent:
  omission is admissible only for an optional field, and `null` only for a
  nullable field.

### Backends

- Each backend SHALL render a field, alias or other definition whose walk
  reaches `integer` or `decimal` by the type and wire form of its own subject,
  never by those of an alias `target`. The Rust backend writes an alias as a
  newtype over its own subject's base (FR-054), the TypeScript backend as a
  type alias to its own subject's primitive (FR-064), and the JSON Schema
  backend as its own subject's schema in place of its target's (FR-100).
- The Rust backend SHALL type an `integer` subject as `i64` when its effective
  range lies within `i64`, else as `u64` when it lies within `0..=u64::MAX`,
  else as `i128`, and SHALL check its bounds against operands parsed exactly
  into that type.
- The Rust backend SHALL type a `decimal` subject as the generated
  `crate::support::Decimal` newtype holding an `i128` coefficient at the
  subject's scale, compare by value, and serialize the instance wire form above.
- The Rust backend SHALL type a `float32` subject as `f32` and a `float64`
  subject as `f64`.
- The TypeScript backend SHALL type a safe `integer` subject as `number`, and a
  wide `integer` or a `decimal` subject as `string`; its generated validator
  SHALL check a wide or decimal bound or enumerated value by exact `bigint`
  comparison of coefficients at a common scale, never through a `number`.
- The TypeScript backend SHALL type `float32` and `float64` subjects as
  `number`, rejecting a `float32` value whose nearest binary32 value overflows.
- The JSON Schema backend SHALL render a safe `integer` subject as
  `{"type": "integer", "minimum": lo, "maximum": hi}` over its effective range,
  and a wide one as `{"type": "string", "pattern": P}`, where `P` admits exactly
  the canonical integer strings of the integers in its effective range.
- The JSON Schema backend SHALL fold an `integer` subject's bounds into that
  rendering and emit no separate bound keyword for them: a safe subject's
  `lo` and `hi` are written as JSON numbers, which hold them exactly, and a
  wide subject carries its bounds only in `P`.
- The JSON Schema backend SHALL render `enumValues` over a safe `integer`
  subject as an `enum` of JSON numbers, over a wide one as an `enum` of the
  canonical integer strings, and over a `decimal` subject as a `pattern`
  admitting exactly the instance strings of the declared values (`1.1` at scale
  2 admits `"1.1"` and `"1.10"`).
- The JSON Schema backend SHALL render a `decimal` subject as
  `{"type": "string", "pattern": P}`, where `P` admits exactly the instance
  strings of its decimal policy.
- If a `decimal` subject carries a bound, then the JSON Schema backend SHALL
  raise the blocking `agent-ix.semantic-ir.UNDECLARED_LOSS` naming the
  constraint and write no file, because a JSON Schema numeric keyword compares
  numbers and a decimal instance value is a string.
- If a collection field declaring `unique: true` has a `decimal` item subject,
  then the JSON Schema backend SHALL raise the blocking
  `agent-ix.semantic-ir.UNDECLARED_LOSS` naming the field and write no file,
  because `uniqueItems` compares strings and would admit `["1.1", "1.10"]`.
- The JSON Schema backend SHALL apply the Float32 uniqueness refusal defined
  by [FR-100](./FR-100-map-semantic-ir-to-json-schema.md).
- The JSON Schema backend SHALL render `float32` and `float64` subjects as
  `{"type": "number"}` with their bounds as numeric keywords.
- The Python backends SHALL inherit every numeric rendering and refusal from
  the JSON Schema backend, from whose output they generate (FR-136).
- The SysML v2 target SHALL map `integer` to `ScalarValues::Integer` and
  `decimal`, `float32` and `float64` to `ScalarValues::Real`, and SHALL write
  the file. A numeric subject is mapped, so FR-138's refusal of a node with no
  mapping does not apply.
- For each `decimal`, `float32` or `float64` subject, the SysML v2 target SHALL
  emit one non-blocking warning `agent-ix.sysml-target.DECLARED_LOSS` naming
  the subject and the decimal policy or float width that `Real` does not
  carry.
- No backend SHALL raise `INTEGER_BOUND_NOT_EXACT`: every integer bound the IR
  admits is held exactly by every backend above.

### Compatibility

- The FR-051 diff SHALL compare integer and decimal bounds by exact value,
  never through a double, and SHALL classify a changed numeric scalar or
  decimal policy by the rows FR-051 states for them (FR-051-AC-18).
- The FR-051 diff SHALL classify as `breaking` a revision that moves an
  `integer` subject between safe and wide, in either direction and by any
  change, because its instance wire form and its generated types change
  (FR-051-AC-19).

### FSL agreement

The rules above fix what FSL intake reads; FSL adapts its intake in the same
round (AGE-2229's same-slice rule). For reference, the mapping is:

- An `integer` subject maps to FSL `Int[lo, hi]` over its effective range, so a
  missing bound maps to -(2^53 - 1) or 2^53 - 1 and an exclusive bound moves one
  inward. FSL then models the domain every FCD validator enforces. FSL FR-056
  already reads a decimal-string bound, and with this requirement every bound
  is one.
- A `decimal` subject with policy `{p, s}` maps to FSpec FR-140's
  `Decimal[lo, hi; s, s]`, with `lo` = -(10^p - 1) and `hi` = 10^p - 1, each
  narrowed by a declared bound shifted by `10^s` (an exclusive bound moved one
  coefficient unit inward), and the rounding spelling omitted, which selects
  strict `exact`.
- A `float32` or `float64` subject maps to FSL `Float32` or `Float64` with the
  mode omitted (strict `exact`); FSL FR-056 refuses such a field until QSL-285.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-144-CON-1 | The independent implementations SHALL agree on diagnostic codes and pointers within each input layer: the Rust, Node and Python readers and the oracle on IR codes and IR pointers for document cases; generated validators, their conformance adapters and the independent instance oracle on the full codes and instance pointers named by FR-050's numeric instance table for instance cases (FR-050-CON-1). | Correctness | Differential test |
| FR-144-CON-2 | No reader, frontend, or backend SHALL hold a decimal value as a binary double at any step, nor an integer value until an exact check has placed it within ±(2^53 - 1), where every integer is a binary double exactly; a safe subject's bounds and instance values are then held as doubles (the TypeScript `number`, the JSON Schema `minimum`/`maximum`). | Correctness | Inspection |
| FR-144-CON-3 | The literal encodings of this requirement apply only to integer, decimal, float32 and float64. Rational value types and quantities follow FR-142 and FR-146. | Scope | Inspection |
| FR-144-CON-4 | FCD SHALL reference FSL's and FSpec's numeric rules by requirement id only, with none of their files or vectors copied into this repository. | Integrity | Inspection |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-144-AC-1 | A scalar type definition of each of `integer`, `decimal` (with a policy), `float32` and `float64` is accepted by the Rust, Node and Python readers and the oracle; one of `number` raises `SCHEMA_VIOLATION` at `scalar`. | Test |
| FR-144-AC-2 | On an `integer` subject, a `max` of `"18446744073709551615"`, of `"170141183460469231731687303715884105727"` and of `"-170141183460469231731687303715884105728"` is accepted; `"170141183460469231731687303715884105728"` and `"-170141183460469231731687303715884105729"` raise `INTEGER_OUTSIDE_I128` at the operand naming the value and the limit; `"01"`, `"+1"`, `" 1"`, `"-0"`, `"1.0"` and the JSON number `1` raise `INVALID_OPERAND` at the operand. | Test |
| FR-144-AC-3 | On an `integer` field, a `defaultValue` of `"42"` is accepted and one of `42` or `"042"` raises `INVALID_DEFAULT_VALUE`; an `enumValues` list `["1", "2"]` is accepted and `["1", 2]` raises `INVALID_OPERAND` at that constraint's `operands/values/1`, the pointer being the constraint's own pointer followed by `/operands/values/1`. | Test |
| FR-144-AC-4 | A field typed `ix://filament/native/Decimal` carrying `decimal: {precision: 5, scale: 2}` is accepted with a `max` of `"999.99"` and a `defaultValue` of `"1.5"`; `"1000"` and `"0.001"` raise `INVALID_OPERAND`, `"1.50"`, `"-0"`, `".5"`, `"1e2"` and the JSON number `1.5` raise `INVALID_OPERAND`, and a `defaultValue` of `"1.50"` raises `INVALID_DEFAULT_VALUE`. | Test |
| FR-144-AC-5 | A policy with `precision` 0 or 39 raises `SCHEMA_VIOLATION` at `precision`, and a negative `scale` or a `scale` above `precision` raises it at `scale`. | Test |
| FR-144-AC-6 | A field typed `ix://filament/native/Decimal` with no `decimal`, and a sequence whose `items` is `ix://filament/native/Decimal`, each raise `DECIMAL_POLICY_MISSING` at the field or the `items`; a field carrying `decimal` whose `typeRef` names a scalar `decimal` definition carrying one raises `DECIMAL_POLICY_CONFLICT` at the field's `decimal`, and the same field without its own policy is accepted. | Test |
| FR-144-AC-7 | On a `float32` subject a bound of `0.5` and of `0.10000000149011612` is accepted and one of `0.1` raises `INVALID_OPERAND`; on a `float64` subject `0.1` is accepted. Read from bytes, a `float64` bound of `9007199254740992` is accepted and one of `1e20` raises `INEXACT_INTEGER`. | Test |
| FR-144-AC-8 | Read from bytes, a document holding `9007199254740993`, `-9007199254740993`, `9.007199254740993e15`, `1e20`, `18446744073709551615`, `1e400` or `-1e400` at any depth, the inside of an `any` default included, raises `INEXACT_INTEGER` at that number's pointer and no parse failure; one holding `0.1000000000000000000001`, `1e-400` or `4.9e-324` raises `INEXACT_NUMBER`; one holding `9007199254740992`, `0.1`, `1.0`, `-0` or `5e-324` raises neither. The Rust, Node and Python readers and the oracle agree on each. | Test |
| FR-144-AC-9 | A `multiplicity.upper`, a `maxLength` operand, or a source span's `startLine` or `startColumn` of `9007199254740991` is accepted, and `9007199254740992` raises `SCHEMA_VIOLATION` at it; a decimal policy's `precision` or `scale` of `9007199254740992` raises `SCHEMA_VIOLATION` at it. | Test |
| FR-144-AC-10 | `kernel-scalars.json` maps `Integer`, `Decimal`, `Float32` and `Float64` to `integer`, `decimal`, `float32` and `float64`, and a field typed `ix://filament/native/Float32` resolves to scalar `float32` in every reader. | Test |
| FR-144-AC-11 | The TypeSpec frontend lowers members typed `int8`, `uint64`, `safeint`, `float`, `float32` and `decimal` with `@decimal(12, 2)` to the scalars and bounds of the lifting table. An undecorated `int8` member's field references a minted alias carrying `min` `"-128"` and `max` `"127"` over the package-local `Integer` definition, which carries no bound, and `scalar Age extends uint8` carries `min` `"0"` and `max` `"255"` on its own definition. `int8` with `@minValue(0)` carries one `min` of `"0"` and one `max` of `"127"`. An unconstrained `decimal` member with `@decimal(12, 2)` carries the policy on its field, and one also carrying `@minValue(0)` carries it on its minted alias and none on the field. A `float32` member with `@minValue(0.1)` carries the bound `0.10000000149011612`. `decimal` without `@decimal` raises `DECIMAL_POLICY_MISSING`, `decimal128` with `@decimal(35, 2)` raises `DECIMAL_PRECISION_EXCEEDS_BASE` while `@decimal(34, 2)` is accepted, and `numeric` raises `AMBIGUOUS_NUMERIC`, each blocking. | Test |
| FR-144-AC-12 | The spec-bundle frontend lifts `versionNumber \| Integer \| 1 \| min: 1` with operand `"1"`, a constrained `Decimal` row with policy `(10, 2)` and `min: 1.50` to an alias carrying `decimal` `{precision: 10, scale: 2}` and operand `"1.5"`, and a `Decimal` row with no policy to a blocking `DECIMAL_POLICY_MISSING` at the row. | Test |
| FR-144-AC-13 | The Rust backend types integer subjects with effective ranges `[0, 9]`, unbounded, `[0, 18446744073709551615]` and `[-1, 18446744073709551615]` as `i64`, `i64`, `u64` and `i128`; a generated `u64` field reads `"18446744073709551615"` and rejects `"18446744073709551616"` and the JSON number `5`; a `decimal(5, 2)` field reads `"1.1"` and `"1.10"` as one value, writes `"1.10"`, and rejects `"1.001"`, `"1000"`, `"-0"` and `"-0.00"`; `f32` and `f64` fields generate for `float32` and `float64`, and the `f32` field reads `3.4028234663852886e38` and rejects `3.5e38`. | Test |
| FR-144-AC-14 | The TypeScript backend generates a `max` of `"9007199254740993"` on an `integer` without refusing; the subject is a `string`, its validator accepts `"9007199254740993"`, rejects `"9007199254740994"` with the constraint's code and rejects the JSON number `5` with `agent-ix.typescript-backend.NOT_AN_INTEGER` at the value; an unbounded `integer` stays `number` and rejects `9007199254740992` with `agent-ix.typescript-backend.INTEGER_OUT_OF_SAFE_RANGE` at the value; a `decimal(5, 2)` subject with `max` `"10.5"` accepts `"10.50"` and `"1.10"` and rejects `"10.51"`, `"-0"` and `"-0.00"`; a `float32` subject accepts `3.4028234663852886e38` and rejects `3.5e38` with `agent-ix.typescript-backend.NOT_A_NUMBER_VALUE` at the value. | Test |
| FR-144-AC-15 | The JSON Schema backend renders an unbounded `integer` with `minimum` `-9007199254740991` and `maximum` `9007199254740991`, a `[0, 18446744073709551615]` subject as a string whose pattern accepts `"0"` and `"18446744073709551615"` and rejects `"18446744073709551616"`, `"01"` and `"-1"`, and a `decimal(5, 2)` subject as a string whose pattern accepts `"999.99"` and `"1.1"` and rejects `"1000"` and `"1.001"`; a `decimal` subject with a bound raises `UNDECLARED_LOSS` and writes no file. A safe subject with `exclusiveMax` `"100"` renders `maximum` `99` and no `exclusiveMaximum`, and a wide subject renders no `minimum` or `maximum`. The Python backends generate from that output with the same acceptances. | Test |
| FR-144-AC-16 | No source file of the readers, the oracle, the frontends or the backends converts a decimal value site to a JavaScript `number`, a Rust `f64` or a Python `float`, or converts an integer value site to one before an exact check places it within ±(2^53 - 1); and no backend declares `INTEGER_BOUND_NOT_EXACT`. | Inspection |
| FR-144-AC-17 | An alias over the package-local `Integer` definition carrying `min` `"0"` and `max` `"18446744073709551615"` renders as a `u64` newtype in Rust, `string` in TypeScript and a string schema with the interval pattern in JSON Schema, while its target renders as `i64`, `number` and `{"type": "integer"}`; an alias carrying `decimal` `{precision: 5, scale: 2}` over the `Decimal` definition renders as `Decimal` at scale 2, `string` and the policy pattern. | Test |
| FR-144-AC-18 | A safe `integer` field declaring `defaultKind` `semantic` and `defaultValue` `"42"` substitutes the JSON number `42` in the TypeScript validator and the Rust serde default and reports no defect; a wide one substitutes `"42"`; a `decimal(5, 2)` field with `defaultValue` `"1.5"` substitutes `"1.50"`, and the Rust and TypeScript targets each write `"1.50"`. | Test |
| FR-144-AC-19 | Over a `decimal(5, 2)` subject with `enumValues` `["1.1"]`, the Rust and TypeScript validators and the JSON Schema pattern each admit `"1.10"` and reject `"1.2"`; the Rust and TypeScript validators reject a `unique` collection holding `"1.1"` and `"1.10"`, and the JSON Schema backend raises `UNDECLARED_LOSS` for that field and writes no file; over a wide `integer` subject the JSON Schema backend renders `enumValues` as an `enum` of canonical strings. | Test |
| FR-144-AC-20 | A `uint64` member with `@maxValueExclusive(100)` carries `max` `"18446744073709551615"` and `exclusiveMax` `"100"`, has the effective range `[0, 99]`, and generates `i64` in Rust, `number` in TypeScript and `{"type": "integer", "minimum": 0, "maximum": 99}` in JSON Schema. | Test |
| FR-144-AC-21 | The SysML v2 target over a document with an `integer`, a `decimal(5, 2)` and a `float32` field writes its file, maps the three to `ScalarValues::Integer`, `ScalarValues::Real` and `ScalarValues::Real`, and emits one non-blocking `agent-ix.sysml-target.DECLARED_LOSS` for each of the two `Real` fields naming the policy or the width. | Test |
| FR-144-AC-22 | Given the parsed value of a document whose `float64` bound is `0.1000000000000000000001`, a reader's parsed-value entry point raises no `INEXACT_NUMBER`, while given the parsed value of a document whose `integer` bound is `"01"` it raises `INVALID_OPERAND` at the operand, as the bytes entry point does. | Test |
| FR-144-AC-23 | An integer indexer typed `uint8`, a union variant typed `int16` and an operation parameter typed `uint64` each reference a minted alias over the package-local `Integer` definition carrying that width's `min` and `max` (`"0"`/`"255"`, `"-32768"`/`"32767"`, `"0"`/`"18446744073709551615"`) from `items`, `payloadType` and the parameter's `typeRef`; the `uint64` parameter generates `u64` in Rust. A record `Order` with fields `cancelReason` and `cancel_reason`, each typed `uint8`, and an operation `cancel(reason: uint8)` mints the alias identities `OrderCancelReason`, `OrderCancel-reason` and `Order/cancel/reason/width` and the constraints `constraint/Order-cancelReason-min`, `constraint/Order-cancel-reason-min` and `constraint/Order/cancel/reason/min`, and raises no `DUPLICATE_IDENTITY`; with a further field `cancel_param_reason` typed `uint8`, the four `min` constraints carry the distinct codes `ORDER_CANCELREASON_MIN`, `ORDER_CANCEL_REASON_MIN`, `ORDER_CANCEL_PARAM_REASON_MIN` and `ORDER_CANCEL__REASON_MIN` under `agent-ix.<package>.`. | Test |
| FR-144-AC-24 | The numeric instance cases in FR-050-AC-15 produce its exact full codes and pointers in the generated validators, conformance adapters and independent oracle, including safe integer `"5"`, `1.5` and `9007199254740992`, wide integer `5`, `9007199254740992`, `"01"` and `"1e0"`, and float32 `3.5e38`. Safe `5`, wide `"5"` and the largest finite binary32 instance are accepted when their authored bounds admit them. A canonical wide value outside an authored bound reports that constraint's code, while one outside a missing side's default reports `INTEGER_OUT_OF_SAFE_RANGE`. | Test |
| FR-144-AC-25 | A required non-nullable collection `value` with lower multiplicity 1 and integer element bounds `min: "0"`, `max: "-1"` generates Rust whose type and constructor compile without warnings; construction and validation admit no instance. Omission reports `MISSING_REQUIRED` at `/value`, `[]` reports `COLLECTION_TOO_SHORT` at `/value`, `[0]` reports the max constraint's code at `/value/0`, and `[-1]` reports the min constraint's code there. Only `MISSING_REQUIRED` and `COLLECTION_TOO_SHORT` use FR-050's `agent-ix.typescript-backend` namespace; the min and max failures retain their authored `diagnosticCode` unchanged. Changing only lower multiplicity to 0 admits `[]`; making only presence optional admits omission, and making only nullability true admits `null`. | Test |
| FR-144-AC-26 | Over a `float32` item subject, Rust and TypeScript validators reject unique collections `[0.1, 0.10000000149011612]` and `[0, -0]`, and accept `[0.1, 0.2]`. JSON Schema generation refuses the unique field or sequence constraint with blocking `agent-ix.semantic-ir.UNDECLARED_LOSS` and zero files, and the Python backends inherit that refusal. | Test |
| FR-144-AC-27 | The independent oracle, the Rust TypeScript admission and the Python conformance adapter admit each counter at `9007199254740991` and refuse it at `9007199254740992` with `SCHEMA_VIOLATION` at the counter: a `multiplicity` `lower` and `upper`, a map bound's `lower` and `upper`, a source span's `startLine`, `startColumn`, `endLine` and `endColumn`, and a `minLength` and `maxLength` operand; a decimal policy's `precision` and `scale` of `9007199254740992` are refused at the counter by the published schema in the same four. | Test (TC-2140) |
| FR-144-AC-28 | A bundle holding a counter of `9007199254740992` and a schema-violation site elsewhere is refused with the schema-violation sites alone by the Rust IR reader, the Rust TypeScript admission and the Python conformance adapter, as the oracle does (FR-036-AC-26). | Test (TC-2141) |
| FR-144-AC-29 | The Rust TypeScript admission refuses a `min`, `max`, `exclusiveMin` or `exclusiveMax` operand on a `decimal` subject that is canonical and exceeds the subject's decimal policy, with `INVALID_OPERAND` at `…/operands/value`: more fraction digits than `scale`, or more integer digits than `precision - scale`; it admits an operand at exactly each limit. | Test (TC-2144) |
| FR-144-AC-30 | The Rust TypeScript admission and the TypeScript v1-1 reader refuse an `enumValues` item outside the wire domain of the subject scalar with `INVALID_OPERAND` at `…/operands/values/<i>` (a non-canonical integer string, a decimal outside the subject's decimal policy, a float that is not a JSON number or not exactly a binary32 value on `float32`), `INTEGER_OUTSIDE_I128` for an integer string outside `i128`, and admit every item inside it. | Test (TC-2145) |
| FR-144-AC-31 | A field or operation parameter typed `ix://filament/native/Decimal`, or a scalar `decimal` definition carrying no policy, with no `decimal` of its own raises `DECIMAL_POLICY_MISSING` at the member, and one carrying `decimal` is accepted, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2181) |
| FR-144-AC-32 | A constraint whose `appliesTo` is `ix://filament/native/Decimal` or a scalar `decimal` definition carrying no policy raises `DECIMAL_POLICY_MISSING` at the constraint, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2181) |
| FR-144-AC-33 | A sequence whose `items` is `ix://filament/native/Decimal` raises `DECIMAL_POLICY_MISSING` at the `items` member, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2181) |
| FR-144-AC-34 | A field carrying `decimal` whose `typeRef` names a scalar `decimal` definition carrying one raises `DECIMAL_POLICY_CONFLICT` at the field's `decimal`, whether or not the two policies agree, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2182) |
| FR-144-AC-35 | A field typed by an alias carrying `decimal` over a scalar `decimal` definition carrying one raises `DECIMAL_POLICY_CONFLICT` at the alias's `decimal`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2182) |
| FR-144-AC-36 | On a `boolean` field, `enumValues` with the items `true` and `false` is accepted, an item that is not a JSON boolean raises `INVALID_OPERAND` at `operands/values/<i>`, and a `min` bound raises `CONSTRAINT_NOT_APPLICABLE` alone, its operand not judged, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2183) |
| FR-144-AC-37 | A map `values`, a variant `payloadType`, an operation `returns` and a `reference` `target` whose walk reaches `decimal` with no policy raise `DECIMAL_POLICY_MISSING` at the `values`, the `payloadType`, the `returns` and the `target`, and a walk through a policy-carrying alias or scalar definition raises nothing, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2186) |
| FR-144-AC-38 | A map `values`, a variant `payloadType`, an operation `returns` and a `reference` `target` whose walk passes two nodes carrying `decimal` raise `DECIMAL_POLICY_CONFLICT` at the nearer node's `decimal`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2187) |
| FR-144-AC-39 | Two walks that share the nearer node carrying `decimal` raise one `DECIMAL_POLICY_CONFLICT` at that node's `decimal`, not two, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2188) |
| FR-144-AC-40 | When a walk passes two nodes carrying `decimal`, a value or bound operand is judged by the nearer node's policy, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2189) |
| FR-144-AC-41 | An `enumValues` constraint holding `"1.5"` in the own list of a field whose type is an alias of a `decimal` scalar that carries `decimal: {precision: 10, scale: 2}` is admitted, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2225) |
| FR-144-AC-42 | A `decimal` field or parameter carrying `decimal: {precision: 5, scale: 0}` and a `defaultValue` of `"1.5"` raises `INVALID_DEFAULT_VALUE` at the `defaultValue`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2226) |
| FR-144-AC-43 | An `integer` field carrying a `defaultValue` that is the JSON number `42` raises `INVALID_DEFAULT_VALUE` at the `defaultValue` in the Rust TypeScript admission, as it does in the Rust IR reader, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2227) |
| FR-144-AC-44 | An operation `returns` typed `ix://filament/native/Decimal` and carrying `decimal: {precision: 10, scale: 2}` is admitted, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2230) |
| FR-144-AC-45 | An operation `returns` carrying `decimal` whose `typeRef` names an alias carrying `decimal` over the native decimal raises `DECIMAL_POLICY_CONFLICT` at the `returns` `decimal`, the nearer node, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2231) |
| FR-144-AC-46 | An alias over the native decimal carrying no policy that no walk start reaches, and an option whose `inner` names such an alias, are admitted: an alias `target` and an option `inner` start no walk, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2232) |
| FR-144-AC-47 | A tuple position `typeRef` naming the native decimal with no policy raises `DECIMAL_POLICY_MISSING` at the position `typeRef`, and one naming an alias that carries `decimal` over a decimal scalar that carries `decimal` raises `DECIMAL_POLICY_CONFLICT` at the nearer node's `decimal`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2238) |
| FR-144-AC-48 | A field or operation parameter carrying `decimal` whose `typeRef` resolves to an `integer` scalar raises `DECIMAL_POLICY_CONFLICT` at the member's `decimal` and nothing else, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2261) |
| FR-144-AC-49 | An operation `returns` carrying `decimal` whose `typeRef` resolves to an `integer` scalar raises `DECIMAL_POLICY_CONFLICT` at the `returns` `decimal` and nothing else, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2262) |
| FR-144-AC-50 | A `string` scalar definition carrying `decimal` that several fields name raises one `DECIMAL_POLICY_CONFLICT` at its `decimal` and none at the fields, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2263) |
| FR-144-AC-51 | A sequence definition and a record definition carrying `decimal` each raise one `DECIMAL_POLICY_CONFLICT` at their `decimal`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2264) |
| FR-144-AC-52 | An alias carrying `decimal` over an `integer` scalar raises one `DECIMAL_POLICY_CONFLICT` at its `decimal` whether or not a position names it, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2265) |
| FR-144-AC-53 | An operation `returns` over `ix://filament/native/Clock` carrying `decimal` raises `DECIMAL_POLICY_CONFLICT` at the `returns` `decimal` and no `INVALID_CLOCK_MEMBER`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2266) |
| FR-144-AC-54 | A field carrying `decimal` whose `typeRef` names an alias that ends at nothing raises nothing at its `decimal`, and the alias `target` raises `UNRESOLVED_TYPE_REF`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2267) |
| FR-144-AC-55 | An `integer` field whose `defaultValue` is `"170141183460469231731687303715884105728"` raises `INTEGER_OUTSIDE_I128` at the `defaultValue` and no `INVALID_DEFAULT_VALUE`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2268) |
| FR-144-AC-56 | A `float32` field whose `defaultValue` is the JSON number `0.1` raises `INVALID_DEFAULT_VALUE` at the `defaultValue`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2269) |
| FR-144-AC-57 | A collection `integer` field whose `defaultValue` array holds a JSON number raises `INVALID_DEFAULT_VALUE` at the `defaultValue` and not at the element, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2270) |
| FR-144-AC-58 | A single-valued `string` field whose `defaultValue` is the JSON number `42` and a single-valued `boolean` field whose `defaultValue` is the string `"true"` raise no diagnostic, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2271) |
| FR-144-AC-59 | An alias carrying `decimal` over `ix://filament/native/Clock`, and an alias carrying `decimal` over a unit, raise one `DECIMAL_POLICY_CONFLICT` at the alias `decimal`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2280) |
| FR-144-AC-60 | An alias carrying `decimal` whose `target` names a field raises nothing at its `decimal`, and the `target` raises `UNRESOLVED_TYPE_REF`, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2281) |
| FR-144-AC-61 | An `integer` field whose default array holds an integer outside `i128` raises `INTEGER_OUTSIDE_I128` at the `defaultValue` whether the element comes first or second, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2282) |
| FR-144-AC-62 | A `null` `defaultValue` is admitted on a nullable `integer` or `string` member and raises `INVALID_DEFAULT_VALUE` at the `defaultValue` on a member that is not nullable, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2283) |
| FR-144-AC-63 | An array `defaultValue` on a single-valued member and a non-array `defaultValue` on a multi-valued member raise `INVALID_DEFAULT_VALUE` at the `defaultValue`, whatever the subject, in the Rust IR reader, the Rust TypeScript admission, the TypeScript v1-1 reader, the Python reader and the independent oracle. | Test (TC-2284) |

## Dependencies

- **Upstream**: [FR-029](./FR-029-close-the-constraint-keyword-vocabulary.md), [FR-032](./FR-032-define-the-kernel-scalar-library.md), [FR-050](./FR-050-validate-and-normalize-the-emitted-ir.md), [FR-139](./FR-139-express-an-unconstrained-value-in-the-semantic-ir.md); FSL FR-056, FR-091 and FR-092 (`ix://agent-ix/filament-spec-language/FR-092`), FSpec FR-140 (`ix://agent-ix/filament-specification/FR-140`)
- **Downstream**: [FR-046](./FR-046-lower-typespec-to-contract-ir.md), [FR-051](./FR-051-diff-and-evolve-the-semantic-ir.md), [FR-054](./FR-054-map-the-semantic-ir-to-rust-serde-declarations.md), [FR-057](./FR-057-enforce-constraints-in-generated-rust.md), [FR-064](./FR-064-lower-ir-type-definitions-to-typescript.md), [FR-066](./FR-066-generate-runtime-validators.md), [FR-093](./FR-093-lower-field-declarations-to-ir-fields.md), [FR-100](./FR-100-map-semantic-ir-to-json-schema.md), [FR-138](./FR-138-emit-the-sysml-v2-textual-target.md)
- **Constrained by**: [NFR-009](../non-functional/NFR-009-cross-language-semantic-parity.md), [NFR-019](../non-functional/NFR-019-deterministic-contract-compilation.md)
