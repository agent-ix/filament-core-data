---
id: FR-100
title: "Map semantic IR 2.0.0 definitions to JSON Schema 2020-12"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-015"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-050"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-063"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-034"
    type: "constrained_by"
---
# FR-100: Map semantic IR 2.0.0 definitions to JSON Schema 2020-12

## Description

The JSON Schema backend SHALL map every admissible semantic IR `2.0.0` type
definition to a deterministic JSON Schema 2020-12 document, so that a domain
package's API boundary can validate a value without relying on a source
frontend, a generated programming-language package, or an ambient registry.

## Inputs

- One semantic IR `2.0.0` document admitted by the backend's independent
  admissibility reader.
- The `json-schema` target-contract row in
  `fixtures/semantic/v1/positive/target-contracts.json`.
- A JSON Schema 2020-12 vocabulary and the semantic IR's eight structural kinds,
  twelve kernel scalars, multiplicity, nullability, presence, constraints,
  unknown-policy, extensions, and provenance members.

## Outputs

- One `<derived-type-name>.json` schema document for every IR definition, the
  name derived from the definition's `displayName`, or from the last segment
  of its identity where it declares none.
- One `index.json` document listing each emitted schema path, `$id`,
  and semantic identity.
- `src/compiler/backends/json-schema-v1/index.mjs`, which maps IR values to
  JSON values and does not read a filesystem, clock, environment, or network.

## Behavior

### Schema identity and references

- The backend SHALL emit `$schema` as
  `https://json-schema.org/draft/2020-12/schema` in every schema document.
- The backend SHALL emit a stable absolute `$id` derived from the package
  identity and definition identity in every schema document.
- The backend SHALL emit `x-agent-ix-semantic-id` equal to the owning semantic
  identity on every root schema and every field-derived schema node.
- When a type reference names another document definition, the backend SHALL
  render a sibling relative `$ref` to that definition's emitted `.json` file.
- The backend SHALL sort emitted definitions by semantic identity and object
  members by code-unit order.
- If two definitions derive file names equal when compared case-insensitively,
  then the backend SHALL return a blocking diagnostic naming each path and
  every identity that derives it, and emit no file.
- If a definition derives `index.json`, compared case-insensitively, then the
  backend SHALL return a blocking diagnostic naming the path and the identity
  and stating that it collides with the backend's `index.json`, and emit no
  file.

### Structural kinds and scalars

- A `record` definition SHALL render as an object schema whose `properties`
  members are its fields and whose `required` array contains exactly fields
  whose presence is `required`.
- A contract `2.0.0` `identified` × `record` construct SHALL render as a
  `record` renders, and SHALL carry its identity field names, in the order
  `identityFields` declares them, as `x-agent-ix-identity-fields`. Its
  instances being told apart by those fields is its Filament meaning over
  instances, which no schema keyword states; the annotation carries the names.
- Every construct kind of
  [FR-142](./FR-142-declare-one-construct-per-object-type.md) SHALL carry
  `x-agent-ix-kind` set to `kind.name`, and SHALL render by the row of its
  identity and shape and the members it carries; the backend names no module
  construct kind in its source:

| Identity × shape | Schema | Annotations |
|---|---|---|
| `value` × `record` (business `value_object`) | as for `record` | `x-agent-ix-equality: "value"` |
| `identified` × `record` carrying `owner` (business `nested_entity`) | as for `identified` × `record` | `x-agent-ix-owner` |
| `identified` × `record` carrying `members` (business `aggregate_root`) | as for `identified` × `record` | `x-agent-ix-members`; its clauses in `x-agent-ix-clauses` |
| `none` × `enumeration` (business `enumeration`) | as for `enum` | none |
| `none` × `record` carrying `occurrenceField` (business `event`) | as for `record`, plus `readOnly: true` when the declaration states `immutable` | `x-agent-ix-occurrence-field` |
| `none` × `state_machine` (business `state_machine`) | as for `record`, plus `$defs.<Name>State`, a string `enum` of its state names | `x-agent-ix-states`, `x-agent-ix-transitions` |
| `identified` × `sequence` (business `process`) | as for `identified` × `record` | `x-agent-ix-steps` |
| `none` × `interface` (business `repository`) | `not: {}`, which no instance satisfies | `x-agent-ix-persists`; its operations in `x-agent-ix-operations` |
| `none` × `namespace` (business `domain`) | `not: {}`, which no instance satisfies | `x-agent-ix-members`, `x-agent-ix-vocabulary` |

- A subtype SHALL render its effective fields: its supertypes' fields,
  farthest first, then its own, with each redefined field left out, and SHALL
  carry `x-agent-ix-supertypes`. A redefining property SHALL carry
  `x-agent-ix-redefines` and a subsetting property `x-agent-ix-subsets`, each
  naming field identities. An abstract type SHALL carry
  `x-agent-ix-abstract: true`. An operation's `frame`, `pre` and `post`
  SHALL be carried in `x-agent-ix-operations`, and the document's populations
  in `index.json` as `x-agent-ix-populations`.
- The construct annotations of a subtype SHALL be read from the document as
  authored, where the subtype's fields are its own; an inherited property
  carries its own `x-agent-ix-subsets`.
- Value equality, abstractness, subsets, clauses, guards and frames are Quire
  meaning no schema keyword states; the annotations carry them. For clauses
  [#159](https://github.com/agent-ix/filament-core-data/issues/159), guards [#160](https://github.com/agent-ix/filament-core-data/issues/160), transitions [#161](https://github.com/agent-ix/filament-core-data/issues/161), subsets [#162](https://github.com/agent-ix/filament-core-data/issues/162), frames
  [#163](https://github.com/agent-ix/filament-core-data/issues/163) and populations [#164](https://github.com/agent-ix/filament-core-data/issues/164) the backend SHALL emit one non-blocking
  `CONSTRUCT_MEMBER_UNENFORCED` per member kind the document declares. JSON Schema enforces none of the six, by design, so it reports all of them, one advisory per member kind at the first occurrence ([FR-142](./FR-142-declare-one-construct-per-object-type.md)). If two
  effective fields of a subtype carry one name, then the backend SHALL return a
  blocking diagnostic at the type's `fields` and emit no file.
- An `enum` definition SHALL render an `enum` array of its variant wire names.
- A `union` definition SHALL render a `oneOf` with one branch per variant, each
  branch an object schema with `additionalProperties: false`; a payload-free
  variant SHALL constrain `kind` to `const` of the variant `name` and require
  `kind` alone, and a payload-carrying variant SHALL additionally constrain
  `value` to the schema of its `payloadType` and require both members. This is
  the union wire form of [FR-064](./FR-064-lower-ir-type-definitions-to-typescript.md).
- An `alias` definition (a core alias, or a construct of the alias shape) whose
  resolution walk reaches a document scalar other than `integer` or `decimal`
  SHALL render that scalar's schema inline, carrying the constraints of every
  alias and scalar on the chain and its own; a consumer then reads one document
  and sees a value of that scalar. An alias of any other target SHALL render the
  schema of its target and its own constraints in an `allOf` composition, and an
  alias whose resolution walk reaches `integer` or `decimal` SHALL render the schema [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md) gives its
  own subject (over its own effective range or decimal policy) in place of its
  target's schema, because a safe target renders `type: integer` and a wide or
  decimal alias's instance value is a string.
- A `sequence` definition SHALL render `type: array` and an `items` schema for
  its element definition.
- A `map` definition SHALL render `type: object` and an
  `additionalProperties` schema for its value definition.
- A `map` whose `keys` type carries a constraint, in its own list, in a list that names it or anywhere along its alias chain, SHALL be refused by every target with the one blocking `agent-ix.compiler.UNSUPPORTED_MAP_KEY` at the map's `keys` pointer, because no target renders a key other than a string and a target must not drop the key's constraints; a `keys` type with no constraint renders as before.
- A `reference` definition SHALL render a string schema carrying the target
  semantic identity as an `x-agent-ix-reference-target` annotation.
- A scalar definition SHALL render `boolean` for `boolean`, `integer` for a
  safe `integer` and `string` with an exact interval `pattern` for a wide one,
  `string` with a policy `pattern` for `decimal`, and `number` for `float32` and
  `float64`, as [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md) states, and `string` for `string`, `date`,
  `datetime`, `duration`, and `uuid`, and `string` with
  `contentEncoding: base64` and the ECMA-262 `pattern` of the Bytes wire form
  ([FR-032](./FR-032-define-the-kernel-scalar-library.md)) for `bytes`. A
  `minLength` or `maxLength` over a `bytes` subject bounds octets, not
  characters, so the backend SHALL render it as a `pattern` that accepts
  exactly the Bytes wire strings whose octet count lies within the bound, and
  SHALL NOT render it as a character-count `minLength` or `maxLength`.
- The backend SHALL attach `format: date`, `date-time`, or `uuid` to the
  corresponding scalar schemas, and the duration grammar below as the `pattern`
  of a `duration` scalar, with no `format` keyword, because the JSON Schema
  `duration` format asserts a narrower grammar than the one every target
  enforces.

### Fields, constraints, and unknown members

- The backend SHALL render a nullable field as a schema accepting its base
  schema or `null`.
- The backend SHALL render a collection field as `type: array`; it SHALL map
  multiplicity bounds to `minItems` and `maxItems`, and it SHALL map unique
  collections to `uniqueItems: true`, except that a unique collection of a
  `decimal` or `float32` item subject raises the blocking
  `agent-ix.semantic-ir.UNDECLARED_LOSS` naming the field and writes no file.
  JSON Schema `uniqueItems` distinguishes the decimal strings `"1.1"` and
  `"1.10"`, and the JSON numbers `0.1` and `0.10000000149011612`, while
  [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)
  makes each pair one value in its respective scalar domain.
- If a sequence carries a `unique` constraint whose item subject resolves to
  `float32`, then the backend SHALL raise the same blocking
  `agent-ix.semantic-ir.UNDECLARED_LOSS` naming the constraint and write no
  file. Both Float32 refusal forms apply after alias and native scalar
  resolution, independently of the supplied instance values. The backend
  SHALL NOT substitute a weaker `uniqueItems` schema or an annotation for
  these refusals.
- The backend SHALL map the admitted `min`, `max`, `exclusiveMin`,
  `exclusiveMax`, `minLength`, `maxLength`, `pattern`, `format`, `enumValues`,
  `nonEmpty`, and `unique` constraints to their JSON Schema 2020-12
  counterparts, subject to the Float32 uniqueness refusal above; collection
  bounds arise from field multiplicity.
- On a numeric subject the backend SHALL map bounds and `enumValues` as
  [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md) states, not by the counterpart above: an `integer` subject's bounds fold
  into its effective range, written as JSON-number `minimum`/`maximum` for a
  safe subject and only in the interval `pattern` for a wide one; a `decimal`
  subject's bound raises `UNDECLARED_LOSS`, as a `date` or `datetime` subject's
  bound does; `enumValues` is an `enum` of JSON
  numbers on a safe `integer`, of canonical integer strings on a wide one, and
  a `pattern` admitting every instance spelling of each declared value on a
  `decimal`; a `float32` or `float64` subject's bounds and `enumValues` map to
  the numeric keywords and `enum`.
- The backend SHALL enforce `iana:email`, `iana:uri`, and the supported
  `agent-ix:` date, date-time, duration, UUID, email, and URI formats, each by
  one grammar that every target reads from one definition in the compiler. A
  format whose text a regular expression decides renders that expression as an
  asserting `pattern` and writes no `format` keyword, because a validator that
  asserts `format` would apply a second, different grammar; `date` and
  `date-time` keep the contracts-v1 rules (a calendar day in the years FR-032
  gives a `Date`; RFC 3339 with a leap second only at 23:59:60 UTC) and are
  asserted by a validator that asserts `format`, which admits the year 0000. The
  expressions use ASCII character classes only:
  - email and `iana:email`, the WHATWG HTML email pattern: `^[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:[.][a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$`
  - uri and `iana:uri`, an RFC 3986 absolute URI in ASCII: `^[A-Za-z][A-Za-z0-9+.-]*:(?:[A-Za-z0-9._~:/?#\[\]@!$&'()*+,;=-]|%[0-9A-Fa-f]{2})*$`
  - `agent-ix:uuid`, eight, four, four, four and twelve hexadecimal digits of either case: `^[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}$`
  - `agent-ix:duration`, and the same text for a declared duration scalar and a native `Duration`: `^P(?:(?:[0-9]+(?:[.][0-9]+)?Y(?:[0-9]+(?:[.][0-9]+)?M)?(?:[0-9]+(?:[.][0-9]+)?W)?(?:[0-9]+(?:[.][0-9]+)?D)?|[0-9]+(?:[.][0-9]+)?M(?:[0-9]+(?:[.][0-9]+)?W)?(?:[0-9]+(?:[.][0-9]+)?D)?|[0-9]+(?:[.][0-9]+)?W(?:[0-9]+(?:[.][0-9]+)?D)?|[0-9]+(?:[.][0-9]+)?D)(?:T(?:[0-9]+(?:[.][0-9]+)?H(?:[0-9]+(?:[.][0-9]+)?M)?(?:[0-9]+(?:[.][0-9]+)?S)?|[0-9]+(?:[.][0-9]+)?M(?:[0-9]+(?:[.][0-9]+)?S)?|[0-9]+(?:[.][0-9]+)?S))?|T(?:[0-9]+(?:[.][0-9]+)?H(?:[0-9]+(?:[.][0-9]+)?M)?(?:[0-9]+(?:[.][0-9]+)?S)?|[0-9]+(?:[.][0-9]+)?M(?:[0-9]+(?:[.][0-9]+)?S)?|[0-9]+(?:[.][0-9]+)?S))$`
  The backend SHALL refuse every other format name rather than emit an
  annotation a validator can silently ignore.
- A member whose own list states a restriction beside a type whose chain states one SHALL be held to both. When one schema object can hold the pair, the member's schema is the type's chain written first and the member's restrictions over it, with the tighter of two bounds. When it cannot, because the pair is two patterns (a grammar-backed format counts as a pattern), two `format` entries of different names, `enumValues` with `enumValues`, a pattern, a format, a length or a `min`, `max`, `exclusiveMin` or `exclusiveMax` bound, or a `date` or `date-time` format with a pattern, a grammar-backed format or a length, the member's schema SHALL be `allOf` the type's schema and an object of the member's own restrictions, so that a JSON Schema validator asserts both. An integer member whose own restrictions and whose type's chain would be written in different wire forms (a safe number beside a wide string) is a declared loss, as a decimal member with such a pair is. The Python models read the type through the `$ref` and drop the member's object, so the pydantic and dataclass targets check it in an emitted validator (FR-156-AC-40). A pattern or a grammar-backed format beside a `minLength`, `maxLength` or `nonEmpty` is written side by side. A `minLength`, `maxLength`, `nonEmpty`, `min`, `max`, `exclusiveMin` or `exclusiveMax` over a string, `float32` or `float64` type that bounds the same way SHALL write the tighter of the two bounds, so that every target refuses what either bound refuses. A decimal member whose `enumValues` and its type's `enumValues` are such a pair SHALL be refused with `UNDECLARED_LOSS`, once for the member.
- An alias of another alias that resolves to a native string, `float32`, `float64`, boolean, uuid, bytes, date, timestamp or duration SHALL be written inline with the constraints of every alias along its chain, and an alias that resolves to an integer and states `enumValues`, in its own list or along its chain, SHALL write the enumeration as numbers.
- A pattern constraint's `pattern` SHALL spell `\d`, `\w` and `\s` as the characters ECMA-262 gives them, and `.` as any character but a line terminator, because the regular-expression engines of the Python models, the Rust `regex` crate and the schema validators read those classes with other meanings.
- The `pattern` the JSON Schema backend writes SHALL be read as an ECMA-262 pattern with the `u` flag, per code point, as JSON Schema 2020-12 asks of a validator; a reader that compiles it without the `u` flag is not supported. The constraint's ECMA-262 text, read without the `u` flag per FR-057, stays in `x-agent-ix-constraints`.
- A `float32` subject's `enumValues` and bounds SHALL be written as the intervals of numbers that read as the binary32 values they name ([FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)), whether the subject is a member, an alias or an alias chain.
- A record with `unknownPolicy: reject` SHALL render
  `additionalProperties: false`.
- A record with `unknownPolicy: preserve` or `surface` SHALL permit undeclared
  properties and SHALL retain its policy as an `x-agent-ix-unknown-policy`
  annotation.
- The backend SHALL retain roles, origin, relationships, operations, clauses,
  occurrences, units, and optional extensions as `x-agent-ix-*` annotations.
- If an extension is required and the backend has no declared annotation mapping
  for it, then the backend SHALL return a blocking declared-loss diagnostic and
  emit no schema file.

## Emitted set (ADR-0007)

[ADR-0007](../../docs/semantic-data-system/adr/0007-emitted-set-contract.md) specifies
the emitted set as five concepts realised idiomatically per language, not as a
filename contract. This section names where each concept lands in this target, as
that decision requires.

| ADR-0007 concept | Where it lands in this target |
|---|---|
| Types | one `<TypeName>.json` document per declared type |
| Validation | the JSON Schema 2020-12 keywords those documents carry, checked by any conforming validator; nothing further is emitted because the document *is* the validator |
| Diagnostics | the seam's registry-coded refusals returned with the generation; this target emits no diagnostics file, and that is the realisation rather than a gap |
| Semantic identity | the `x-agent-ix-semantic-id` annotation carried inline on each definition |

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-100-CON-1 | The mapping module SHALL not import a source frontend, the conformance oracle, or a filesystem module. | Independence | Analysis |
| FR-100-CON-2 | The backend SHALL not replace an unrepresentable construct with a weaker schema. | Integrity | Test |
| FR-100-CON-3 | Every `$ref` SHALL be a same-document fragment or a sibling `.json` path. | Compatibility | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-100-AC-1 | One fixture containing all eight structural kinds and eleven scalars emits a valid 2020-12 schema for every definition. | Test (TC-1361) |
| FR-100-AC-2 | The lifted config-version-table `ConfigVersion.json` has its seven field names, the six required field names, and the declared scalar and `min` constraints. | Test (TC-1362) |
| FR-100-AC-3 | The four presence/nullability combinations and collection bounds accept and reject the independent test values stated by their schemas. | Test (TC-1363) |
| FR-100-AC-4 | A record at `unknownPolicy: reject` rejects an extra property; `preserve` and `surface` accept it and retain distinct annotations. | Test (TC-1364) |
| FR-100-AC-5 | Every emitted `$ref` resolves using only the generated sibling file set, and an external or parent-path reference fails the generator test. | Test (TC-1365) |
| FR-100-AC-6 | A required unknown extension produces a blocking diagnostic and zero emitted files. | Test (TC-1366) |
| FR-100-AC-7 | The lifted config-version-table golden renders `ConfigOverlay.json` and `ConfigVersion.json` as object schemas carrying `x-agent-ix-kind: entity` and `x-agent-ix-identity-fields: ["id"]`, no file is named from an artifact id, and a record schema carries neither annotation. | Test (TC-1764) |
| FR-100-AC-8 | The lifted config-version-table golden renders `ConfigVersion.json` whose `$id` ends `/ConfigVersion.json` and whose `x-agent-ix-semantic-id` is `ix://agent-ix/config-service/FR-006`: the file and `$id` carry the declared name and the annotation carries the artifact id. | Test (TC-1768) |
| FR-100-AC-9 | Two definitions whose display names `Config Overlay` and `Config-Overlay` derive `Config-Overlay.json`, or `Status` and `status`, produce one blocking diagnostic naming the paths and both identities; a definition named `index` produces one blocking diagnostic stating it collides with the backend's `index.json`; each emits zero files. | Test (TC-1771) |
| FR-100-AC-10 | Generating the contract `2.0.0` constructs fixture emits one schema per construct carrying its kind's schema and annotations: value equality, `readOnly` and the occurrence field on an event, owner and identity fields on a nested entity, members on an aggregate root and a domain, the variant `enum` of an enumeration, `$defs.OrderLifecycleState` and the transitions of a state machine, the steps of a process, `not: {}` and `x-agent-ix-persists` on a repository, the vocabulary of a domain, and supertypes, redefines, subsets, abstract, operation frame and clauses, and populations. | Test (TC-1774) |
| FR-100-AC-11 | Generating the constructs fixture with an unredefined `Party.remark` that subsets `labels` succeeds, `Order.json` carries `remark` with that subset and `x-agent-ix-identity-fields: ["id"]`; with `Order.id` redefining nothing it returns one blocking diagnostic at `/ir/types/<Order>/fields` naming `id` and emits no file. | Test (TC-1782) |
| FR-100-AC-12 | An alias carrying `min` `"0"` and `max` `"18446744073709551615"` over an unbounded `integer` definition renders a string schema with the interval pattern and no `minimum`, `maximum` or target `type: integer`; a safe subject with `exclusiveMax` `"100"` renders `maximum` `99`; a `decimal(5, 2)` subject's `enumValues` `["1.1"]` renders a pattern admitting `"1.1"` and `"1.10"` and rejecting `"1.2"`; a unique collection of that decimal subject raises `UNDECLARED_LOSS` and writes no file. | Test |
| FR-100-AC-13 | A field with `multiplicity.unique: true` and a `float32` item subject, and a sequence with a `unique` constraint over that subject, each produce blocking `agent-ix.semantic-ir.UNDECLARED_LOSS` naming the field or constraint and zero files. Direct scalar, alias-chain and native `ix://filament/native/Float32` references have the same result. | Test |
| FR-100-AC-14 | Removing uniqueness from each Float32 case in AC-13 permits generation when the input has no other unrepresentable member. Replacing its item subject with `float64` retains `uniqueItems: true`; the emitted schema accepts `[0.1, 0.10000000149011612]` and rejects `[0.1, 0.1]` and `[0, -0]`. | Test |
| FR-100-AC-15 | Generating the contract `2.0.0` constructs fixture renders `OrderLineKind.json` as `type: string` with `enum: ["physical", "digital"]` and no `allOf`; an alias of that alias carrying `maxLength` renders `type: string`, the same `enum` and the `maxLength`; an alias of `integer` or `decimal` renders as before. | Test |
| FR-100-AC-16 | A `bytes` scalar renders `type: string`, `contentEncoding: base64` and the Bytes `pattern`; with `maxLength` 3 the rendered schema accepts `""`, `"AA=="`, `"AP8="` and `"AQID"`, rejects `"AQIDBA=="`, `"AP8"` and `"AP9="`, and carries no `maxLength` keyword; with `minLength` 2 it rejects `""` and `"AA=="` and accepts `"AP8="`. | Test (TC-1863) |
| FR-100-AC-17 | A union with variants `a` over `String` and `b` with no payload renders a `oneOf` of two closed object branches; the schema accepts `{"kind":"a","value":"x"}` and `{"kind":"b"}` and rejects `{}`, `{"kind":"c"}`, `{"kind":"a"}`, `{"kind":"a","value":1}`, `{"kind":"b","value":"x"}`, `{"kind":"b","value":null}`, `{"a":"x"}` and `{"kind":"b","extra":1}`. | Test (TC-1864) |
| FR-100-AC-18 | The schema of a field never repeats, beside a `$ref`, a constraint keyword that the referenced definition carries; an alias rendered inline, as an `integer` alias is, carries its keywords on the field schema. | Test (TC-2071) |
| FR-100-AC-19 | A constraint in a type's own list whose `appliesTo` names another type of the document constrains the named type, wherever that type is used, in every generated target, and does not constrain the declaring type. | Test (TC-2100) |
| FR-100-AC-20 | A field of a string, integer, decimal, boolean, number or enumeration subject whose schema carries no `format`, and that declares a semantic default, renders that default as the `default` of its schema in the instance wire form: an integer as a JSON number written digit for digit, or as its decimal string where its bounds put it outside the safe integer range, a decimal at its declared scale with no fractional part at scale 0. | Test (TC-2103) |
| FR-100-AC-21 | A field of any other subject (a timestamp, date, duration, UUID or bytes member, or a member constrained with `format`) carries no `default` in its schema, because the Python models would read the text as a string; the pydantic and dataclass targets read an absent member as that default through a validator emitted from the document (FR-156-AC-37). | Test (TC-2103) |
| FR-100-AC-22 | A constraint in a type's own list whose `appliesTo` names no type of the document (a native type or a unit) raises the blocking `agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE` at the entry's pointer, and the backend writes no file; one that names a type of another package is refused where the document is admitted, with `agent-ix.semantic-ir.UNRESOLVED_TYPE_REF`. | Test (TC-2104) |
| FR-100-AC-23 | Two constraints that name one type and bound the same keyword render as the one bound both satisfy: the larger of two lower bounds and the smaller of two upper bounds, including a bound a list states on an alias and a bound its target states. A `nonEmpty` entry raises a minimum length of zero to one. | Test (TC-2100) |
| FR-100-AC-24 | Two constraints that name one type and carry the same `pattern`, `format` or `enumValues` keyword, whether in one list or across an alias and its target, or a `pattern` and a `format` whose grammar FR-100 states as a pattern, or two such formats, raise the blocking `agent-ix.compiler.UNDECLARED_LOSS` and the backend writes no file. | Test (TC-2105) |
| FR-100-AC-25 | A decimal bound, or decimal uniqueness, in the list of a type that names a decimal type raises the blocking `agent-ix.compiler.UNDECLARED_LOSS`, as the same entry does in the decimal type's own list. | Test (TC-2105) |
| FR-100-AC-26 | A member whose value holds a named sequence that states `unique` in its own list, or in a list that names it, renders `uniqueItems: true` in its schema and the pydantic and dataclass targets refuse a repeated item (FR-156-AC-39). A named sequence validated as a document root, or an alias that states `unique` over a sequence and is validated as a document root, is covered the same way. | Test (TC-2134, TC-2162) |
| FR-100-AC-27 | A declared semantic default that does not read as its member's type spelling, or that breaks a constraint applying to the member (its own list, its alias chain, or a list that names its type), raises the blocking `agent-ix.rust-backend.UNREPRESENTABLE_DEFAULT_VALUE` at the default's pointer in every target, and the backend writes no file and no generated code carries a path that panics on a default. An integer default outside the safe integer range of a member whose own bounds do not exceed it is the same refusal, because the TypeScript number would round it; a member whose bounds exceed the safe range reads the default exactly. A default on a member whose constraint the generator cannot evaluate, a `pattern` it holds only as a hand-written validator, is refused the same way, because the generator accepts no default it could not check. A decimal default is compared with a decimal bound exactly, by its digits and not as a floating-point number. A default on a member typed by a named sequence, map or record, and a default that repeats an item of a collection that states `multiplicity.unique`, are refused the same way. | Test (TC-2131) |
| FR-100-AC-28 | A `min`, `max`, `exclusiveMin` or `exclusiveMax` on a date or timestamp subject, which Rust and TypeScript enforce and JSON Schema has no keyword for, raises the blocking `agent-ix.compiler.UNDECLARED_LOSS` in the JSON Schema backend, as a decimal bound does (FR-156-CON-2). A bound on a timestamp subject raises it in both Python targets too; a bound on a date subject is enforced there (FR-156-AC-52). Rust and TypeScript order two values by a UTC key of the day, the second of the day from 0 to 86400 and the fraction as text, so a leap second sorts after 23:59:59 and before the next midnight, and a fraction of any length orders by its digits as an exact number, so two instants that differ only after the eighteenth fraction digit are ordered; no target folds 23:59:60 into the next day. | Test (TC-2160, TC-2166) |
| FR-100-AC-31 | A `min`, `max`, `exclusiveMin` or `exclusiveMax` on a duration subject raises the blocking `agent-ix.rust-backend.UNORDERED_SUBJECT` once, at the constraint's pointer, in every target, through the shared refusal path. | Test (TC-2160) |
| FR-100-AC-29 | A `unique` entry, in a type's list or in a member's own list, whose subject resolves to a map raises the blocking `agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE` at the entry's pointer in every target, once, through the shared refusal path, and no `uniqueItems` is written on an object schema. | Test (TC-2161) |
| FR-100-AC-30 | The `format` names that every target accepts are `agent-ix:uuid`, `agent-ix:date`, `agent-ix:date-time`, `agent-ix:duration`, `agent-ix:email`, `agent-ix:uri`, `iana:email` and `iana:uri`, and Rust, TypeScript, JSON Schema and both Python targets enforce each of them by the grammar stated above (the Python models read a plain string with the pattern, and load with no package beyond the generated project's own). JSON Schema writes the pattern of an email, uri, uuid or duration format and no `format` keyword. | Test (TC-2163, TC-2164) |
| FR-100-AC-32 | Every other `format` name, such as `agent-ix:plain-text` or `iana:date`, raises one blocking `agent-ix.rust-backend.UNKNOWN_FORMAT` at the constraint's pointer in every target (FR-156-CON-2); a bare name that admission refuses before any target runs is refused there. | Test (TC-2163) |
| FR-100-AC-33 | A declared date or duration scalar, a native `Duration`, and a `format` of `agent-ix:duration` refuse the same texts in every target: a sign, words, a period or time designator with no component, designators out of order, and a trailing newline. | Test (TC-2164) |
| FR-100-AC-34 | In every target, including both Python profiles, a date, a date-time and a UUID are decided on the wire text before a library parses it: a date-time with a space for the `T`, an offset without a colon, a date-time given for a date, and a non-canonical UUID spelling are refused. JSON Schema verdicts for date and date-time are those of a validator that asserts `format`. | Test (TC-2164) |
| FR-100-AC-35 | A sequence that states `unique`, or a collection whose multiplicity states `unique`, whose item type holds a decimal or `float32` member, raises the blocking `agent-ix.compiler.UNDECLARED_LOSS` in the JSON Schema backend and so in both Python targets, because JSON Schema compares the wire text and not the value. Rust and TypeScript compare by value, so `{"n":"1"}` and `{"n":"1.0"}` repeat. | Test (TC-2167) |
| FR-100-AC-36 | A member that states a `pattern`, or a `format` whose grammar FR-100 states as a pattern, over a type with a `pattern` entry or such a `format` entry, in its own list, in a list that names it or along its alias chain, writes its schema as an `allOf` of the type's schema and its own restrictions, and a value that breaks either pattern is refused by JSON Schema, Rust, TypeScript and both Python targets, in a plain, a nullable and a collection member and through an alias chain of two (FR-156-CON-2). | Test (TC-2200, TC-2211) |
| FR-100-AC-37 | A member that states a `minLength`, `maxLength` or `nonEmpty` over a string type that bounds the length the same way refuses a text that breaks either bound in every target: the member's schema carries the tighter bound of the two. | Test (TC-2201) |
| FR-100-AC-38 | A member that states a `min`, `max`, `exclusiveMin` or `exclusiveMax` over a `float32` or `float64` type that bounds the same way refuses a number that breaks either bound in every target: the member's schema carries the tighter bound of the two. | Test (TC-2201) |
| FR-100-AC-39 | Rust and TypeScript order two date-times that differ only after the eighteenth fraction digit by their fractions, comparing the fraction digits exactly with trailing zeros ignored, against inclusive and exclusive bounds, and a declared default that breaks such a bound is refused at generation by the same order. | Test (TC-2202) |
| FR-100-AC-40 | A map whose `keys` names a type that is a valid map key (FR-154) and carries a constraint, in the type's own list, in a list that names it, or in any type of its alias chain, raises the blocking `agent-ix.compiler.UNSUPPORTED_MAP_KEY` once, at the pointer of the map's `keys`, in every target through the shared refusal path, and no target writes a file; a map whose `keys` names a valid map key type (FR-154) that carries no constraint generates in every target. | Test (TC-2203) |
| FR-100-AC-41 | A member that states a `format` over a type whose chain states a `format` of a different name writes its schema as an `allOf` of the type's schema and its own `format`, and a value that breaks either format is refused by JSON Schema, Rust, TypeScript and both Python targets. | Test (TC-2200, TC-2211) |
| FR-100-AC-42 | A member that states `enumValues` over a type whose chain states `enumValues` writes its schema as an `allOf` of the type's schema and its own enumeration, and a value outside either list is refused by JSON Schema, Rust, TypeScript and both Python targets. | Test (TC-2200, TC-2211) |
| FR-100-AC-43 | A member that states `enumValues` over a type whose chain states a pattern, a format, a length or a `min`, `max`, `exclusiveMin` or `exclusiveMax` bound, or that states a pattern, a format, a length or such a bound over a type whose chain states `enumValues`, writes its schema as an `allOf` of the type's schema and its own restrictions, and a value that breaks either is refused by JSON Schema, Rust, TypeScript and both Python targets. | Test (TC-2200, TC-2211) |
| FR-100-AC-44 | A member that states a `pattern`, a grammar-backed format or a length over a type whose chain states a `date` or `date-time` format, or a `date` or `date-time` format over a type whose chain states a pattern, a grammar-backed format or a length, writes its schema as an `allOf` of the type's schema and its own restrictions, and a value that breaks either is refused by JSON Schema, Rust, TypeScript and both Python targets, and the Python models build. | Test (TC-2200, TC-2211) |
| FR-100-AC-45 | A member that states a `pattern` or a grammar-backed format over a type whose chain states a length, or a length over a type whose chain states such a pattern or format, refuses a value that breaks either in every target, in a plain, a nullable and a collection member and through a list that names the type. | Test (TC-2201) |
| FR-100-AC-46 | A decimal member that a record declares and a subtype inherits, and that states `enumValues` over a decimal type whose chain states `enumValues`, is reported once, at the declaring record. | Test (TC-2200) |
| FR-100-AC-47 | A member that states a `min`, `max`, `exclusiveMin` or `exclusiveMax` over an integer alias that bounds the same way refuses an integer that breaks either bound in every target, and the generated Rust crate compiles. | Test (TC-2201) |
| FR-100-AC-48 | A decimal member that states `enumValues` over a decimal type whose chain states `enumValues` raises one blocking `agent-ix.compiler.UNDECLARED_LOSS` for the member in the JSON Schema backend and so in both Python targets, with every such pair in its message, while Rust and TypeScript refuse a value that breaks either. | Test (TC-2200) |
| FR-100-AC-49 | An alias of an alias that resolves to a native string, `float32`, `float64`, boolean, uuid, bytes, date, timestamp or duration is written inline with the constraints of every alias along its chain, and a member typed by it refuses a value that breaks any of them in every target. | Test (TC-2212) |
| FR-100-AC-50 | An alias that resolves to an integer and states `enumValues`, in its own list or along its alias chain, writes the enumeration as numbers, and a member typed by it refuses an integer outside the enumeration in every target. | Test (TC-2212) |
| FR-100-AC-51 | An integer member whose own restrictions and whose type's chain would be written in different wire forms, a safe number beside a wide canonical integer string, so that no value satisfies both, raises one blocking `agent-ix.compiler.UNDECLARED_LOSS` for the member in the JSON Schema backend and so in both Python targets, while Rust and TypeScript read the member by the effective range of the member and its type ([FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)) and accept a canonical integer string, and refuse a JSON number, when that range is wide. | Test (TC-2200) |
| FR-100-AC-52 | The `pattern` the JSON Schema backend writes for a pattern constraint spells `\d`, `\w` and `\s`, and `\D`, `\W` and `\S`, outside and inside a character class, as the characters ECMA-262 gives them, and `.` outside a class as any character but a line terminator (`\n`, `\r`, U+2028, U+2029); a dash that follows a class escape inside a class stays a member and starts no range; a class that holds a negated escape beside other members is written as an alternation of the class and the complement of the escape, with a leading caret of the remaining members escaped; `\b` in a class is the backspace, a `[` in a class is a member, and `[^]` is any character. | Test (TC-2241) |
| FR-100-AC-53 | Every target refuses a character of the Basic Multilingual Plane that the ECMA-262 `\d`, `\w`, `\s` or `.` of a member's pattern does not match, and accepts one it matches, also in a class that mixes an escape with its negation (`[\s\S]`) and in a class that holds an escape before a dash (`[\w-x]`): an Arabic-Indic digit and a non-ASCII letter are refused by `\d` and `\w`, U+0085 is refused by `\s` and U+FEFF accepted, and a carriage return, U+2028 and U+2029 are refused by `.`. | Test (TC-2242) |
| FR-100-AC-54 | A `float32` member, alias or alias chain that states `enumValues` or a bound reads a number as its nearest binary32 value in every target: the number `0.5000000001` is accepted against the enumeration `0.5` and `5.5`, and `0.5000001` is refused. | Test (TC-2243) |
| FR-100-AC-55 | A member typed by an alias chain of one, two or three aliases over an integer, in the safe and the wide range, or over a `float32`, that states a `min`, `max` or `enumValues` refuses a value that breaks it in every target. | Test (TC-2240) |
| FR-100-AC-56 | A member typed by an alias chain of one to three aliases whose first alias lists its values and whose later alias states a length, a pattern or a bound refuses a value that breaks the later restriction in every target. | Test (TC-2244) |
| FR-100-AC-57 | A `pattern` constraint, in a type's list or a member's own list, whose regular expression the Rust matcher cannot lower (a word boundary `\b`, a lookaround, a backreference, a named group, `\p{}`, `\u{}`, a legacy octal escape, a class escape as a range bound, a nullable unbounded quantifier) or that is an empty character class (`[]`) or a negated character class holding a negated class escape beside another member, is refused by every target with one blocking `agent-ix.rust-backend.UNSUPPORTED_PATTERN` at the constraint's pointer; a pattern the proved-validator registry names stays admitted. | Test (TC-2247) |
| FR-100-AC-58 | A `pattern` constraint with a `{m}`, `{m,}` or `{m,n}` quantifier that no atom precedes, because it follows another quantifier (`a{1,2}{3}`) or starts the pattern, a group or an alternative, which ECMA-262 rejects as "Nothing to repeat", is refused by every target with one blocking `agent-ix.rust-backend.UNSUPPORTED_PATTERN` at the constraint's pointer; `a+?`, `a*?` and `a{2}?` stay admitted as lazy quantifiers. | Test (TC-2250) |
| FR-100-AC-59 | A `pattern` constraint whose `.`, negated character classes and negated class escapes are each repeated without an upper bound, or stand where at most one character is consumed with nothing mandatory on one side of them, or a character class whose ranges span the surrogate block (`^[\x20-\uffff]*$`, `^[\x20-\uffff]`, `[\x20-\uffff]$`, which the schema writes with the characters outside the Basic Multilingual Plane added), or a negated class whose ranges span the surrogate block (`^[^\x20-\uffff]*$`, `^[^\u0000-\uffff]*$`, which matches no astral character and is written the same way), with the repeats between two mandatory atoms needing at most one character in all (`^.*$`, `^[^"]+$`, `^a.*b$`, `^[^@]+@[^@]+$`, `^.`, `^a.`, `.$`), decides a value that holds a character outside the Basic Multilingual Plane alike in every target, as ECMA-262 without the `u` flag decides it over UTF-16 code units ([FR-057](./FR-057-enforce-constraints-in-generated-rust.md)). | Test (TC-2251) |
| FR-100-AC-60 | A `pattern` constraint whose `.`, negated character classes and negated class escapes each stand where at most one character is consumed, held in place on each side by an anchor or a mandatory atom (`^.$`, `^a.b$`, `^\D$`, `^[^x]?$`), refuses a value with a character outside the Basic Multilingual Plane at that place in every target, as ECMA-262 without the `u` flag reads that character as two code units, and the schema pattern leaves the characters outside the plane out of such a set. | Test (TC-2251) |
| FR-100-AC-61 | A `pattern` constraint that holds neither a `.`, a negated character class nor a negated class escape, nor a class that spans the surrogate block, and whose characters outside the Basic Multilingual Plane are written unquantified and outside a class (`^[a-z]*$`, `^\d+$`, `^😀$`), decides a value that holds such a character alike in every target. | Test (TC-2251) |
| FR-100-AC-62 | A `pattern` constraint whose `.`, negated character class or negated class escape is not repeated without an upper bound, or whose repeats between two mandatory atoms need more than one character (`^.{2}$`, `^.+.+$`, `^.?.?$`, `^.*a.$`), or that stands where at most one character is consumed beside a group that can match the empty string and holds `^` or `$` (`^.(?:,\|$)`, `(?:^\|a).$`, `(?:^\|\s)\S(?:\s\|$)`), counts a character outside the Basic Multilingual Plane as one code point in the schema validator and the Python models and as two code units in Rust and TypeScript, and is refused by every target with one blocking `agent-ix.rust-backend.UNSUPPORTED_PATTERN` whose text names the construct. | Test (TC-2252) |
| FR-100-AC-63 | A `pattern` constraint with a surrogate code unit (written or escaped), a character outside the Basic Multilingual Plane inside a character class, or a quantifier directly after such a character (`^😀+$`, `^[😀]$`, `^\ud83d$`), which a quantifier or class counts per code unit in Rust and TypeScript and per code point elsewhere, is refused by every target with one blocking `agent-ix.rust-backend.UNSUPPORTED_PATTERN` whose text names the construct. | Test (TC-2253) |

| FR-100-AC-64 | A `pattern` constraint with a `{` that does not open a `{m}`, `{m,}` or `{m,n}` quantifier (`^a{,3}$`, `^x{$`, `^x{a}$`, `^{$`) is written by the schema with the brace escaped, so it is read as the character in every target and the schema and the Python models compile. | Test (TC-2256) |
| FR-100-AC-65 | A `pattern` constraint with an identity escape of an ASCII letter that ECMA-262 reads as the letter and other engines read otherwise (`^\A$`, `^a\Z`, `^\e$`, `^[\i]$`), or with a numbered escape in a class, is refused by every target with one blocking `agent-ix.rust-backend.UNSUPPORTED_PATTERN` whose text names the construct. | Test (TC-2257) |
| FR-100-AC-66 | A `pattern` constraint with `\0`, `\cJ` on a class member, or `&` or `~` inside a class (`^\0$`, `^[a&&b]$`, `^[a~~b]$`) is written by the schema as `\x00`, `\x0A`, `\x26` and `\x7e`, so that no engine reads a set operation or an escape differently. | Test (TC-2256) |
| FR-100-AC-67 | A `pattern` the JSON Schema backend writes compiles as an ECMA-262 pattern with the `u` flag and holds no escaped punctuation character other than the syntax characters of the dialect (`^\<a\>$`, `^\_$`, `^a\-b$`, `^[\[:alpha:]]$`), so that no engine reads an assertion where the pattern wrote a character; a `}` that closes no quantifier and a `]` outside a class are escaped. | Test (TC-2259) |


A bounded count over `.` or a negated class (`^.{1,64}$`, `^[^\s]{3,}$`) is refused under FR-100-AC-62 because no code-point pattern counts a character outside the Basic Multilingual Plane as two.

## Dependencies

- **Upstream**: [FR-050](./FR-050-validate-and-normalize-the-emitted-ir.md), [FR-063](./FR-063-declare-the-generation-backend-seam.md)
- **Downstream**: issue #85 implementation and [FR-098](./FR-098-prove-fixture-goldens-and-cross-frontend-parity.md)
- **Constrained by**: [NFR-034](../non-functional/NFR-034-deterministic-json-schema-generation.md)
