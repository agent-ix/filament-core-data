---
id: FR-054
title: "Map the semantic IR to Rust/Serde declarations"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-011"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-050"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-027"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-028"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-055"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-058"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-022"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-023"
    type: "constrained_by"
---
# FR-054: Map the semantic IR to Rust/Serde declarations

## Description

This requirement opens the bundle answering
[filament-core-data#21](https://github.com/agent-ix/filament-core-data/issues/21), the Rust/Serde semantic codegen
backend.

The Rust backend SHALL map every construct the semantic IR can express to a
declared Rust/Serde form by one published total mapping keyed on `kind`, so that
the Rust type a consumer receives is a function of the contract alone and every
construct's disposition is written down rather than decided at the keyboard.

## Inputs

- One semantic IR document at `contractVersion` `2.0.0`, already validated by
  [FR-050](./FR-050-validate-and-normalize-the-emitted-ir.md)
- `schema/semantic/v1/semantic-ir.schema.json` and `common.schema.json`, which
  fix the construct vocabulary
- The published `rust` row of
  `fixtures/semantic/v1/positive/target-contracts.json`, which fixes the native
  API surface (`struct`, `enum`, `newtype`, `tagged union`, `Serde`,
  framework-neutral validation), `serde` as the only runtime dependency, and
  `unsupportedFeaturePolicy: "fail"`
- The diagnostic registry of
  [FR-058](./FR-058-refuse-unsupported-constructs-with-stable-diagnostics.md),
  which every refusal below is addressed through

## Outputs

- `src/compiler/backends/rust-serde/mapping.mjs`: `mapDocument(ir)` returning a
  mapping model — one entry per type definition and one per field — with no
  string rendering in it
- `src/compiler/backends/rust-serde/mapping-table.json`: the published mapping
  table, one row per IR construct, naming the row key, the Rust form, the serde
  attributes, and the enforcing mechanism
- `src/compiler/backends/rust-serde/graph.mjs`: the type-reference graph, its
  strongly connected components, and the indirection decision
- `scripts/build-rust-backend-docs.mjs`: renders
  `docs/semantic-data-system/rust-backend.md` from `mapping-table.json` and the
  diagnostic registry, with a `--check` mode
- `docs/semantic-data-system/rust-backend.md`: the rendered mapping table, the
  declared decisions this requirement records, and the divergences it registers

## Behavior

### Structural kinds

- The backend SHALL select exactly one row of this table by the type
  definition's core `kind`, or, for a module construct kind, by its
  declaration's identity and shape and the reference members the type carries,
  and SHALL emit no other top-level Rust form. It SHALL name the type by
  `kind.name` and SHALL name no module construct kind in its source:

| `kind`, or identity × shape | Rust form | Serde |
|---|---|---|
| `scalar` | `pub struct N(B);` newtype over the kernel base `B`, with `try_new` | `#[serde(transparent)]` plus a validating `Deserialize` |
| `record` | `pub struct N { .. }` | derived, member attributes per the field rules below |
| `enum` | fieldless `pub enum N { .. }` | `#[serde(rename = "<variant name>")]` per variant, emitted only where the derived identifier differs from the variant `name` |
| `union` | `pub enum N { .. }`, unit variant where `payloadType` is absent, one-field variant where it is present | adjacently tagged, `#[serde(tag = "kind", content = "value")]`, with the same conditional `rename` |
| `alias` | `pub struct N(T);` newtype over the target's Rust type, with `try_new`; for an alias whose walk reaches `integer` or `decimal`, a newtype over the Rust base [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md) gives the alias's own subject (`i64`, `u64` or `i128` over its effective range, or `Decimal` at its scale), never over the target's type | `#[serde(transparent)]` |
| `sequence` | `pub struct N(Vec<I>);` newtype over the `items` type, with `try_new` | `#[serde(transparent)]` |
| `map` | `pub struct N(BTreeMap<String, V>);` newtype over the `values` type, with `try_new` | `#[serde(transparent)]` |
| `reference` | `pub struct N(SemanticIdentity);` newtype over the validated identity, not over the target's Rust type | `#[serde(transparent)]` plus a validating `Deserialize` |
| `identified` × `record` (business `entity`) | `pub struct N { .. }` as for `record`, plus `pub const IDENTITY_FIELDS: &[&str]` in the type's module, naming the fields that tell its instances apart in the order `identityFields` declares them, and `PartialEq`, `Eq` and `Hash` implemented over those fields in that order | as for `record` |

| `value` × `record` (business `value_object`) | `pub struct N { .. }` as for `record` | as for `record`; the derived `PartialEq` compares every member, which is the construct's value equality |
| `identified` × `record` carrying `owner` (business `nested_entity`) | as for `identified` × `record`, plus `pub const OWNER: &str`, the owning type's semantic identity | as for `record` |
| `identified` × `record` carrying `members` (business `aggregate_root`) | as for `identified` × `record`, plus `pub const MEMBERS: &[&str]`, the members' semantic identities | as for `record` |
| `none` × `enumeration` (business `enumeration`) | fieldless `pub enum N { .. }`, one variant per declared variant | as for `enum` |
| `none` × `record` carrying `occurrenceField` and declaring `immutable` (business `event`) | `pub struct N { .. }` with every member private, one `&self` accessor per member, and `pub const OCCURRENCE_FIELD: &str` | as for `record`; `try_new` and `Deserialize` are the only ways to build a value |
| `none` × `state_machine` (business `state_machine`) | `pub struct N { .. }` as for `record`, plus `pub enum NState { .. }`, one fieldless variant per state, and `pub const TRANSITIONS: &[TransitionMeta]` | as for `record`; each state variant carries `#[serde(rename = "<state name>")]` where the identifier differs |
| `identified` × `sequence` (business `process`) | as for `identified` × `record`, plus `pub const STEPS: &[StepMeta]` | as for `record` |
| `none` × `interface` (business `repository`) | `pub trait N { .. }`, one method per operation, its parameters and return mapped by the field rules, plus `pub const PERSISTS: &[&str]` | none: a repository holds no state |
| `none` × `namespace` (business `domain`) | `pub struct N;` unit struct, plus `pub const MEMBERS: &[&str]` and `pub const VOCABULARY: &[TermMeta]` | none: a domain has no instance data |

- Each construct kind of
  [FR-142](./FR-142-declare-one-construct-per-object-type.md) selects the row
  of its identity and shape. The reader decides every declared rule before
  generation, so the backend renders what the construct declares:
  - an `identified` construct's module declares
    `IDENTITY_FIELDS`, the names of its identity fields in the order
    `identityFields` declares them, including a field a supertype declares;
  - an `identified` construct compares and
    hashes by its identity fields: its struct derives no `PartialEq`, and its
    module implements `PartialEq`, `Eq` and `Hash` over the identity fields, so
    two instances with equal identity fields are one instance; every generated
    newtype an identity field reaches derives `Eq` and `Hash`;
  - a `value` construct derives `PartialEq`, which compares every member;
  - a construct whose declaration states the `immutable` flag renders immutable: no member is public,
    so a value cannot change after `try_new` or `Deserialize` builds it; a construct that does not
    state the flag renders mutable, whatever members it carries;
  - a `state_machine`-shaped construct's transition names its `from` and `to` states and its
    trigger operation by name, its guard by clause identifier, and its emitted
    events by semantic identity;
  - an `interface`-shaped construct's method takes `&self` where its operation declares an empty
    frame, and `&mut self` otherwise; a frame is empty only when `modifies`, `creates`, `deletes`,
    `modifies_receiver` and `deletes_parameters` are empty and `deletes_receiver` is not `true`.
- If an identity field's Rust type has no `Eq` and `Hash` (a `float32`, `float64` or `any`
  scalar, a nullable member, a record, an enum or a union, or a newtype over
  one), then the backend SHALL raise `UNSUPPORTED_CONSTRUCT` naming the field
  and write no file, rather than compare the instances by every member.
- A construct's clauses are Filament
  meaning over instances rather than over one value. That is the
  carried-not-enforced row
  [FR-058](./FR-058-refuse-unsupported-constructs-with-stable-diagnostics.md)
  declares.

### Model members

- The backend SHALL render each model member of
  [FR-141](./FR-141-carry-the-model-members-in-the-semantic-ir.md) by this
  table. A module declares a member's constant only where the type carries the
  member, so a `record` or `identified` × `record` module without them carries none of them:

| Member | Rust form |
|---|---|
| `supertypes` | the subtype's struct carries its effective members: the supertypes' fields, farthest first, then its own, each redefined field left out; `pub const SUPERTYPES: &[&str]` names the direct supertypes |
| `abstract` | `pub trait N { .. }`, one `fn <member>(&self) -> &T;` accessor per effective field, in place of a struct, plus `pub const ABSTRACT: bool = true`; each concrete subtype implements the trait of every abstract supertype |
| `subsets` | `pub const FIELD_SUBSETS: &[FieldLinkMeta]`, each member and the members its values are a subset of, by wire name |
| `redefines` | the redefining member stands in the struct in place of the inherited one; `pub const FIELD_REDEFINES: &[FieldLinkMeta]` names the member it redefines |
| operation `frame` and inline `pre` and `post` clauses | `pub const OPERATION_CONTRACTS: &[OperationContractMeta]`, each operation's frame and inline Filament clauses as text |
| `populations` | `pub const POPULATIONS: &[PopulationMeta]` in `identity.rs`, each population's identity, display name, member types and extents |

- The descriptor types `TransitionMeta`, `StepMeta`, `TermMeta`,
  `FieldLinkMeta`, `FrameMeta`, `InlineClauseMeta`, `OperationContractMeta`,
  `PopulationMemberMeta` and `PopulationMeta` SHALL be declared in
  `identity.rs` exactly when the crate carries a construct member beyond
  identity fields or a population.
- An abstract type has no value of its own: no struct, constructor or
  `Deserialize` is generated for it. A `reference` MAY target an abstract type,
  since it holds the target's identity rather than a value of it. If a member,
  parameter, return, alias target, item or value names an abstract type, or a concrete subtype's field maps to a Rust type
  other than the one the abstract supertype's accessor returns, then the
  backend SHALL raise `UNSUPPORTED_CONSTRUCT` and write no file.
- `subsets` are carried, not enforced: the subset relation is Filament meaning
  over values. That is the carried-not-enforced row
  [FR-058](./FR-058-refuse-unsupported-constructs-with-stable-diagnostics.md)
  declares.
- If an inherited field and another effective field of a type derive one
  member name, then the backend SHALL raise the member-scope collision of
  [FR-055](./FR-055-derive-stable-rust-identifiers.md) and write no file.

- If a variant of a `kind: "enum"` type carries a `payloadType`, then the
  backend SHALL raise a blocking
  `agent-ix.rust-backend.PAYLOAD_ON_ENUM_VARIANT` naming the variant identity,
  because the schema permits the member on any variant while the two kinds mean
  different things and no contract rule reconciles them.
- The backend SHALL map the twelve kernel scalars by this table:

| `scalar` | Rust base `B` | Wire form |
|---|---|---|
| `any` | `SemanticValue`, the generated JSON-value representation | JSON value |
| `boolean` | `bool` | JSON boolean |
| `integer` | `i64`, `u64` or `i128`, the narrowest holding the subject's effective range ([FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)) | [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)'s instance wire: a JSON number with no fraction or exponent for a safe subject, a canonical integer string for a wide one |
| `decimal` | `Decimal`, the generated `i128`-coefficient newtype at the subject's scale | JSON string, written with exactly `scale` fraction digits |
| `float32` | `f32` | finite JSON number |
| `float64` | `f64` | finite JSON number |
| `string` | `String` | JSON string |
| `bytes` | `Bytes`, the generated octet-sequence newtype | JSON string, the Bytes wire form of [FR-032](./FR-032-define-the-kernel-scalar-library.md): canonical padded standard base64 |
| `date` | `Date`, the generated RFC 3339 full-date newtype | JSON string |
| `datetime` | `DateTime`, the generated RFC 3339 date-time newtype | JSON string |
| `duration` | `Duration`, the generated ISO 8601 duration newtype | JSON string |
| `uuid` | `Uuid`, the generated 8-4-4-4-12 newtype | JSON string |

- The `bytes`, `date`, `datetime`, `duration`, and `uuid` scalar rows SHALL each declare
  their generated support type in `mapping-table.json`. When a `kind: scalar`
  definition derives that same support-type identifier, the backend SHALL map
  the definition onto the existing `crate::support::<Support>` type rather than
  emit a second newtype; every reference to the definition SHALL render that
  support type. This exception is decided before crate-scope collision
  insertion. A scalar whose derived name or scalar selector does not match the
  row remains a user declaration and is governed by FR-055's collision rule.

- The `Bytes` support type SHALL hold the octet sequence, SHALL serialize as
  the Bytes wire form of FR-032 and SHALL refuse on deserialization every
  string outside that instance domain (a character outside the alphabet,
  whitespace, missing or surplus padding, a length that is not a multiple of
  four, non-zero unused bits). The encoding and decoding are generated into
  `src/support.rs`, so `serde` remains the only runtime dependency. A
  `minLength` or `maxLength` over a `bytes` subject bounds the octet count.
- `BTreeMap` and the fixed key type `String` SHALL be used for every `map`,
  because no generation backend renders a map key other than a string (contracts-v1), a `keys` type that carries a constraint is refused so that the constraint is not dropped (FR-100-AC-40), and `BTreeMap` serializes in one order.
- A `union` SHALL be adjacently tagged with `#[serde(tag = "kind", content = "value")]`, so that a payload-carrying variant serializes as `{"kind":"<name>","value":<payload>}` and a unit variant as `{"kind":"<name>"}`. This is the union wire form of [FR-064](./FR-064-lower-ir-type-definitions-to-typescript.md), shared by every backend, and it is a tagged union in serde's own vocabulary, which is what the published `rust` target contract's `nativeApi` names.
- A unit variant SHALL refuse on deserialization any object that carries a `value` member, including `"value":null`, so the generated enum refuses exactly the objects the TypeScript validator and the JSON Schema refuse; the generated deserializer states this check rather than relying on serde, which reads the content of an adjacently tagged unit variant as the unit value.

### Fields

- For each field the backend SHALL compose the Rust type from three independent
  axes, in this order, and SHALL NOT collapse two axes onto one Rust
  constructor:

| Axis | Source | Effect |
|---|---|---|
| collection | `multiplicity`: a collection iff `upper` is absent or `upper > 1` | `Vec<T>` when a collection, `T` otherwise |
| nullability | `nullable` | `Nullable<X>` around the result when true |
| presence | `presence` | `Option<Y>` around the result when `optional` |

- The eight combinations of the three axes SHALL produce exactly these eight
  Rust member types and these serde attributes, and no two of the eight SHALL
  be the same:

| collection | nullable | presence | Rust member type | serde attributes |
|---|---|---|---|---|
| no | no | required | `T` | none |
| no | no | optional | `Option<T>` | `default`, `skip_serializing_if = "Option::is_none"` |
| no | yes | required | `Nullable<T>` | explicit deserializer on the wire field when no specialized wire adapter applies |
| no | yes | optional | `Option<Nullable<T>>` | `default`, `skip_serializing_if = "Option::is_none"`, `deserialize_with = "present_or_absent"` |
| yes | no | required | `Vec<T>` | none |
| yes | no | optional | `Option<Vec<T>>` | `default`, `skip_serializing_if = "Option::is_none"` |
| yes | yes | required | `Nullable<Vec<T>>` | explicit deserializer on the wire field when no specialized wire adapter applies |
| yes | yes | optional | `Option<Nullable<Vec<T>>>` | `default`, `skip_serializing_if = "Option::is_none"`, `deserialize_with = "present_or_absent"` |

- A collection field's `nullable` SHALL mean that the collection itself may be `null`; no element of the collection is nullable. A `null` element SHALL be refused on deserialization.

- `Nullable<T>` SHALL be a generated enum with the variants `Null` and
  `Value(T)`, whose `Deserialize` maps a JSON `null` to `Null` and any other
  value to `Value`, and whose `Serialize` writes `null` for `Null`.
- `present_or_absent` SHALL be a generated `deserialize_with` helper that wraps
  whatever it is given in `Some`. Serde invokes a `deserialize_with` only when
  the member is present, so a present `null` reaches `Nullable`'s
  `Deserialize` and becomes `Some(Nullable::Null)`, while an absent member takes
  the `default` and becomes `None`. Without it, `Option`'s own `Deserialize`
  consumes the `null` first and both states arrive as `None`, which is the
  collapse this composition exists to prevent.
- The boundedness of a collection's `upper` SHALL have no effect on the emitted
  Rust type. `Vec<T>` is the collection form whether `upper` is absent or
  greater than one; the bounds are enforced in the constructor.
- If a field's `multiplicity` has `upper: 0`, then the backend SHALL raise a
  blocking `agent-ix.rust-backend.UNSUPPORTED_MULTIPLICITY`, because a member
  that may never be present has no Rust form that serde round-trips and the
  contract states no meaning for it.
- Where a field is a collection, the backend SHALL enforce
  `multiplicity.lower`, `multiplicity.upper`, and `multiplicity.unique` in the
  field's fallible constructor and in its `Deserialize`, and SHALL record
  `multiplicity.ordered` in the field's metadata constant.
- Where `defaultKind` is `semantic`, the backend SHALL emit a serde `default`
  drawn from `defaultValue`.
- For an unconstrained singleton or an array of unconstrained elements, the
  backend SHALL render the semantic default with the existing Rust value
  carrier for the field, preserving nested JSON values and its field wrappers.
- Where the field's subject is numeric, the backend SHALL read `defaultValue` in its [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md) IR spelling, parse it exactly into the subject's Rust type, and serialize it in the subject's instance wire form, so `"42"` on a safe `integer` field is the `i64` `42` and `"1.5"` on a `decimal(5, 2)` field is written `"1.50"`.
- If `defaultValue` is not a JSON value the field's mapped Rust type admits,
  then the backend SHALL raise a blocking
  `agent-ix.rust-backend.UNREPRESENTABLE_DEFAULT_VALUE` naming the field identity,
  rather than rendering a value that will not compile.
- Where `defaultKind` is `representation` or `migration`, the backend SHALL
  record the default in the field's metadata constant and SHALL NOT emit a serde
  `default`, because those defaults belong to a representation or migration
  boundary and applying them at the semantic boundary would manufacture a value
  the semantic contract does not carry.
- Where a field carries a `unit`, the backend SHALL record the UCUM symbol in
  the field's metadata constant.

### Unknown members and extensions

- The schema requires `unknownPolicy` on every kind, so the mapping SHALL
  dispose it on every kind it renders. It is a real obligation on the kinds that have a
  closed member set and inert on the kinds that do not; neither disposition is
  silence.

| `kind`, or construct shape | `reject` | `preserve` or `surface` |
|---|---|---|
| `record`; constructs shaped `record`, `state_machine` or `sequence` | `#[serde(deny_unknown_fields)]` | one `#[serde(flatten)]` `UnknownMembers` member |
| `enum`, `union`; constructs shaped `enumeration` | serde's default, under which an unrecognised variant is a deserialization error | a generated catch-all variant `Unknown`, carrying the unrecognised tag and, for a `union`, its payload as a `SemanticValue` |
| `scalar`, `alias`, `sequence`, `map`, `reference`; constructs shaped `interface` or `namespace` | inert | inert |

- A `scalar` has no members; a `sequence` and a `map` admit every element and
  every key by construction; an `alias` and a `reference` are transparent; a
  construct shaped `interface` or `namespace` carries no instance data. On those there is no unknown member for a policy to govern, so the
  backend SHALL carry the declared value verbatim into the type's metadata
  constant and SHALL state in the generated documentation that it is inert for
  the kind. Recording it is what stops it being dropped; refusing it would
  refuse documents the contract calls valid — `conformance/bases/core-2-0.json`
  gives a `map` `preserve` and a `union` `surface`, and the independent oracle
  decides that base `success`.
- Where `unknownPolicy` is `surface`, the type's `validate` SHALL return one
  non-blocking `agent-ix.rust-backend.UNKNOWN_MEMBER_SURFACED` diagnostic per
  retained member or unrecognised variant; where it is `preserve`, `validate`
  SHALL return none.
- `UnknownMembers` SHALL be a `BTreeMap<String, SemanticValue>`.
- `SemanticValue` SHALL be a generated closed enum over the JSON value space
  declared in the generated crate itself, with the variants `Null`,
  `Bool(bool)`, `Number(NumberLexeme)`, `String(String)`, `Array(Vec<SemanticValue>)`,
  and `Object(Vec<(String, SemanticValue)>)`, so that the dynamic surface is a
  named type this contract owns rather than `serde_json::Value`.
- `NumberLexeme` SHALL hold the text of the number's value and not its source
  text: the decimal digits of an `i64` or `u64`, and the ECMAScript rendering of
  any other number's `f64`. `Object` SHALL retain member order and repeated
  names, so a preserved object's round trip is a fact about the object and not
  about a parser's map.
- `serde_json` built with `arbitrary_precision`, which any crate of the
  consuming build can turn on, hands a visitor most numbers as an object whose
  only member is named `$serde_json::private::Number` and holds the number's
  text as a string, and hands some integers over as `i128` or `u128`.
  `SemanticValue` SHALL read each of these as the number: an integer in the
  range of `i64` or `u64` exactly, any other number as the `f64` nearest its
  text, and a number whose magnitude no finite `f64` holds as the error
  `number out of range`. A build without the feature, where `serde_json` hands
  over the `i64`, `u64` or `f64` itself, gives the same result, except for the
  differences the next rule lists.
- Three differences between the two builds arise in `serde_json` and serde,
  outside the generated crate:
  - Without `arbitrary_precision` and without its `float_roundtrip` feature,
    `serde_json` can parse a number to a neighbour of the nearest `f64`, and can
    refuse a number close to the largest `f64` as out of range. It parses to the
    nearest `f64` where the digits of the number, read as one integer without
    the decimal point, are at most 2^53, and the exponent less the number of
    fraction digits lies between -22 and 22. `1.4e-22` lies outside that range,
    because it is 14 scaled by ten to the power -23.
  - With `arbitrary_precision`, a `serde_json::Value` read into a type with an
    `UnknownMembers` member is refused where an unknown member holds an integer
    outside the range of `i64` and `u64` that fits 128 bits, because the buffer
    serde fills for a flattened member holds no such integer.
  - With `arbitrary_precision`, `serde_json` refuses to parse a text to a
    `serde_json::Value` where the first member of an object is named
    `$serde_json::private::Number` and its value is no string, its text is no
    number, or another member follows it. Without the feature the `Value` holds
    the object.
- A document can spell that object out itself. Its name, its member count and
  its text are then the ones `serde_json` uses, so the two cannot be told
  apart. `SemanticValue` SHALL therefore read an object as a number exactly
  when it has one member, the member's name is `$serde_json::private::Number`,
  and its value is a string that is one number of the JSON grammar; it does so
  in every build, whether or not `arbitrary_precision` is on. Every other
  object that has the name, because its value is no string, its text is no JSON
  number, or it has another member or the name twice, SHALL stay an object with
  its members unchanged.
- A union payload of a declared map or record type that is written exactly as
  that object is refused where `value` precedes `kind`, because the payload is
  then buffered as a `SemanticValue` and is a number; where `kind` comes first
  the declared type reads the object itself.
- A round-trip obligation over a `SemanticValue` SHALL be stated as equality
  under the declared canonical form of
  [FR-059](./FR-059-answer-the-conformance-corpus-from-rust.md), and
  additionally as byte identity for every value whose source bytes the crate
  retained.
- The backend SHALL emit `extensions` as `Vec<Extension>`, where `Extension`
  carries `identity`, `version`, `required`, `capability`, and a
  `SemanticValue` payload, and SHALL NOT fold an extension into an unknown
  member.

### Contract metadata

- The backend SHALL emit `roles`, `origin`, `relationships`, `operations`,
  `clauses`, and `occurrences` as generated `const` metadata beside the types
  they belong to, preserving every member the IR carries.
- The backend SHALL NOT emit a Rust function for an `operation`. An operation
  has no body in the IR; it is emitted as metadata naming its parameters'
  mapped Rust types, its mapped return type, and its `pre` and `post` clause
  identifiers.

### Recursion

- The backend SHALL build the type-reference graph over *every* reference edge
  the IR carries — a field's `typeRef`, an `alias`'s and a `reference`'s
  `target`, a `sequence`'s `items`, a `map`'s `values`, a `variant`'s
  `payloadType`, an operation parameter's `typeRef`, and an operation's
  `returns.typeRef` — and SHALL compute its strongly connected components over
  that whole edge set.
- The backend SHALL introduce `Box` at every reference edge whose target lies in
  the same component as its owner and whose mapped shape does not already carry
  an indirection through `Vec` or `BTreeMap`, so a cycle closing through an
  alias target or a union payload is broken as surely as one closing through a
  record field.
- Introducing indirection SHALL depend on the graph alone, so that two runs over
  the same document box the same edges.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-054-CON-1 | The mapping SHALL be total over the construct vocabulary: every `kind`, every kernel scalar, every `defaultKind`, every `unknownPolicy` on every kind, and every combination of the three field axes SHALL select exactly one row or one named refusal. | Correctness | Analysis |
| FR-054-CON-2 | No mapped Rust type SHALL be `String`, `SemanticValue`, `BTreeMap<String, SemanticValue>`, or `Vec<u8>` at a position the mapping table does not declare. | Correctness | Analysis |
| FR-054-CON-3 | `mapping.mjs` SHALL be pure: same document in, same mapping model out, with no filesystem, clock, environment, or network access. | Purity | Analysis |
| FR-054-CON-4 | The generated crate SHALL depend on no runtime crate other than `serde`. | Portability | Inspection |
| FR-054-CON-5 | This requirement SHALL NOT change `src/compiler/backends/rust.mjs`, the frozen issue #4 prototype emitter, nor any issue #4 golden. | Non-disruption | Analysis |
| FR-054-CON-6 | Every refusal this requirement states SHALL name a code the FR-058 registry declares; a refusal with an unregistered code SHALL fail the build. | Correctness | Analysis |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-054-AC-1 | Every one of the eight `kind` values selects its table row, keyed on `kind` alone, verified by generating from a document declaring one type of each kind and matching the emitted declaration form. | Test (TC-645) |
| FR-054-AC-2 | Each of the twelve kernel scalars maps to its declared Rust base. | Test (TC-646) |
| FR-054-AC-3 | Each of the eight combinations of collection × nullable × presence produces exactly the Rust member type and serde attribute set the composition table states, the eight are pairwise distinct, and boundedness changes none of them. | Test (TC-647) |
| FR-054-AC-4 | For an optional nullable singleton with no semantic default, an absent member deserializes to `None`, and a written null to `Some(Nullable::Null)`; both round-trip distinctly. A required nullable singleton with no semantic default admits written null and refuses omission. | Test (TC-648) |
| FR-054-AC-5 | A `union` whose variants carry payloads round-trips as `{"kind":"a","value":"x"}`, a variant with no `payloadType` round-trips as the unit variant `{"kind":"b"}`, the externally tagged form `{"a":"x"}` is refused, as are `{"kind":"b","value":"x"}` and `{"kind":"b","value":null}` on the unit variant, and a `payloadType` on an `enum` variant raises `PAYLOAD_ON_ENUM_VARIANT`. | Test (TC-649) |
| FR-054-AC-6 | A record whose `unknownPolicy` is `reject` fails to deserialize an unknown member; `preserve` retains it with no diagnostic; `surface` retains it and reports one `UNKNOWN_MEMBER_SURFACED`; an `enum` or `union` under `preserve` or `surface` deserializes an unrecognised variant into the catch-all and re-serializes it unchanged, and under `reject` refuses it; the declared policy of each of the five inert kinds appears verbatim in its metadata constant; and no unknown member ever becomes a default value of a known field. | Test (TC-650) |
| FR-054-AC-7 | A direct self-reference, a two-record cycle, a cycle closing through an `alias` target, a cycle closing through a `union` variant `payloadType`, and a cycle through a `sequence` each generate a crate that compiles, and the boxed edge set is identical across two runs. | Test (TC-651) |
| FR-054-AC-8 | `relationships`, `operations`, `clauses`, `roles`, `origin`, and `occurrences` survive generation into metadata with every member the IR carried, checked by reading the metadata back and comparing to the input document. | Test (TC-652) |
| FR-054-AC-9 | `defaultKind: "semantic"` emits a serde default that applies on an absent member; `representation` and `migration` emit no serde default and appear only in metadata; a `defaultValue` the mapped type does not admit raises `UNREPRESENTABLE_DEFAULT_VALUE`. Native and package-local unconstrained singletons round-trip null, scalars, arrays, and objects as defaults, and written null bypasses a non-null default on a nullable singleton. A collection default preserves its array of unconstrained elements. | Test (TC-653) |
| FR-054-AC-10 | A field whose `multiplicity.upper` is `0` raises `UNSUPPORTED_MULTIPLICITY`. | Test (TC-654) |
| FR-054-AC-11 | `mapping-table.json`, the rows this requirement states, and the rendered `docs/semantic-data-system/rust-backend.md` agree exactly in all three directions, checked by a script that parses the requirement's tables rather than by eye, and run by `make lint` in `--check` mode. | Analysis (TC-655) |
| FR-054-AC-12 | A construct with no mapping row and no named refusal raises a blocking diagnostic and writes no file, demonstrated by removing a row and re-running. | Test (TC-656) |
| FR-054-AC-13 | `mapping.mjs` returns an identical model for a document and for the same document with every object's key order permuted and every identity-keyed array reordered, and its module graph reads no ambient input. | Analysis (TC-657) |
| FR-054-AC-14 | The generated crate's `Cargo.toml` names `serde` as its only `[dependencies]` entry, at the pinned exact version. | Inspection (TC-655) |
| FR-054-AC-15 | A `SemanticValue` retaining a repeated object member name and an unsorted member order re-serializes to the bytes it came from, and a number re-serializes through the declared ECMAScript formatter — so `1.0` becomes `1`, which is what `JSON.parse` then `JSON.stringify` produces and what the corpus's canonical form compares. Byte identity is claimed for the members the crate retains bytes for and for no others, and a number is not one of them: serde's data model hands a visitor the parsed `i64`, `u64` or `f64`, and only a `serde_json` built with `arbitrary_precision` hands over the source text, which the crate reduces to the same value so that the feature does not change what a document reads as. Keeping the source text in every build would need `serde_json`, which the published `rust` target contract's `serde`-only runtime forbids. | Test (TC-650) |
| FR-054-AC-16 | A `2.0.0` `entity` selects the `kind:entity` row: it renders the record struct, its module declares `IDENTITY_FIELDS` naming its identity fields in declared order, and a `record` in the same document declares no `IDENTITY_FIELDS`. | Test (TC-1762) |
| FR-054-AC-17 | Generating the contract `2.0.0` constructs fixture succeeds, each construct kind selects its own `kind:` row and each model member its `construct:` row, and the emitted crate carries the form each row states: `IDENTITY_FIELDS` and `OWNER` on a nested entity, `MEMBERS` on an aggregate root and a domain, private members and accessors on an event, `<Name>State` and `TRANSITIONS` on a state machine, `STEPS` on a process, a trait on a repository, a unit struct on a domain, the inherited members and `SUPERTYPES` on a subtype, `ABSTRACT`, `FIELD_SUBSETS`, `FIELD_REDEFINES`, `OPERATION_CONTRACTS` and `POPULATIONS`. | Test (TC-1772) |
| FR-054-AC-18 | Generating the constructs fixture renders each `entity`, `nested_entity`, `aggregate_root` and `process` with no derived `PartialEq` and with `PartialEq`, `Eq` and `Hash` over its identity fields, and a `value_object` with the derived `PartialEq`; a newtype an identity field reaches derives `Eq` and `Hash`; and an identity field of a `float64` scalar is refused with `UNSUPPORTED_CONSTRUCT` and no file. | Test (TC-1777) |
| FR-054-AC-19 | Generating the constructs fixture renders the abstract `Party` as a trait of accessors with no struct or constructor and `Order` implementing it; a `reference` type targeting `Party` generates; a field naming `Party`, and an `Order` field redefining an inherited field with another Rust type, are each refused with `UNSUPPORTED_CONSTRUCT` and no file. | Test (TC-1778) |
| FR-054-AC-20 | A repository operation whose frame is empty renders a method taking `&self`, and an operation with no frame renders a method taking `&mut self`. | Test (TC-1780) |
| FR-054-AC-21 | An alias carrying `min` `"0"` and `max` `"18446744073709551615"` over an unbounded `integer` definition renders as a newtype over `u64` while its target renders over `i64`; a safe `integer` field with semantic `defaultValue` `"42"` deserializes an absent member as `42` and raises no `UNREPRESENTABLE_DEFAULT_VALUE`, and a `decimal(5, 2)` field with `defaultValue` `"1.5"` serializes the default as `"1.50"`. | Test |
| FR-054-AC-22 | A `scalar: "bytes"` definition and a field of that type generate the `Bytes` support type; the values with the octets `00 ff` and `01 02 03 04` serialize as `"AP8="` and `"AQIDBA=="`, the empty sequence as `""`, and `"AP8="`, `"AQIDBA=="` and `""` deserialize to them; `"AP8"`, `"AP9="`, `"A P8="` and `"-_8="` each fail to deserialize with a serde error and build no value; the generated crate's `Cargo.toml` still names `serde` as its only dependency. | Test (TC-646) |
| FR-054-AC-23 | An interface method whose operation's frame names only `modifies_receiver`, only `deletes_receiver: true` or only `deletes_parameters` takes `&mut self`, and one whose frame has every member empty takes `&self`. | Test (TC-2021) |
| FR-054-AC-24 | A collection field whose `nullable` is true accepts `null` for the collection and refuses `null` as an element, and where its `presence` is optional an absent member, a written `null` and a value deserialize to three distinct states. | Test (TC-2050, TC-2051) |
| FR-054-AC-25 | The generated Rust of a field whose `presence` is optional and whose `nullable` is false refuses a written `null`, whether the field is single or a collection. | Test (TC-2070) |
| FR-054-AC-26 | A constraint in a type's own list whose `appliesTo` names no type of the document (a native type or a unit) raises the blocking `agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE` at the entry's pointer, and the Rust backend writes no file; one that names a type of another package is refused where the document is admitted, with `agent-ix.semantic-ir.UNRESOLVED_TYPE_REF`. | Test (TC-2104) |
| FR-054-AC-27 | A named sequence that states `nonEmpty` or `unique`, or a named map that states `nonEmpty`, in its own list generates a crate that compiles and passes clippy, and a field of that type, single, optional, nullable, required or as an element of a collection, refuses a violating value and accepts a conforming one. | Test (TC-2130, TC-2133) |
| FR-054-AC-28 | A default of a boolean, a string, a member typed by an alias, a timestamp, a duration, a UUID or bytes member generates a default function that builds the value of the member's type, a named scalar of a formatted kind through the constructor of its support type. | Test (TC-2101) |
| FR-054-AC-29 | The Rust backend refuses a map whose `keys` type carries a constraint (FR-100-AC-40) with `agent-ix.compiler.UNSUPPORTED_MAP_KEY` at the pointer of the map's `keys`, and writes no file. | Test (TC-2203) |
| FR-054-AC-30 | The generated Rust support orders two date-times that differ only after the eighteenth fraction digit by their fractions (FR-100-AC-39). | Test (TC-2202) |
| FR-054-AC-31 | The generated Rust crate for an alias over an alias whose chain ends at a native type compiles, and the alias enforces the constraint of each alias along the chain on the value it holds. | Test (TC-2200) |
| FR-054-AC-32 | The generated Rust crate for a record whose member is typed by an alias chain of one, two or three aliases over an integer, or over a `float32`, that states a `min`, `max` or `enumValues` compiles, and the member refuses a value that breaks it. | Test (TC-2240) |
| FR-054-AC-33 | A generated crate built against `serde_json` with and without `arbitrary_precision` reads `1.5`, `-0`, `1.0`, a number with an exponent, the limits of `i64` and `u64`, and integers beyond them into an `any` member, from text and from a `serde_json::Value`, and both builds hold the same number and write the same bytes wherever `serde_json` without the feature parses the text to the nearest `f64`; so do a number nested in an array or an object, kept as an unknown member, and held by a union payload whose `value` precedes its `kind`. `1e400` is refused as `number out of range` in both. | Test (TC-2397) |
| FR-054-AC-34 | Read from text, in both builds `{"$serde_json::private::Number":"1.5"}` in an `any` member reads as the number `1.5`, and the same object with `"1e400"` is refused as `number out of range`; the object stays an object with its members unchanged where the member's value is no string, its text is no JSON number, a second member is present, or the name is repeated. A union payload of a declared map type written as the first object is refused where `value` precedes `kind` and read where `kind` comes first. Read through a `serde_json::Value`, an object whose first member has the name, and whose value is no string, whose text is no number or which has a second member, stays an object without `arbitrary_precision` and is refused by `serde_json` with it. | Test (TC-2398) |

## Dependencies

- **Upstream**: [FR-050](./FR-050-validate-and-normalize-the-emitted-ir.md), [FR-027](./FR-027-declare-field-multiplicity-and-units.md), [FR-028](./FR-028-represent-relationships-operations-and-clauses.md), [FR-055](./FR-055-derive-stable-rust-identifiers.md), [FR-058](./FR-058-refuse-unsupported-constructs-with-stable-diagnostics.md)
- **Downstream**: [FR-056](./FR-056-emit-the-generated-rust-crate.md), [FR-057](./FR-057-enforce-constraints-in-generated-rust.md), [FR-062](./FR-062-cover-every-mapping-branch.md)
- **Constrained by**: [NFR-022](../non-functional/NFR-022-deterministic-and-hermetic-rust-generation.md), [NFR-023](../non-functional/NFR-023-non-disruptive-rust-backend.md)
