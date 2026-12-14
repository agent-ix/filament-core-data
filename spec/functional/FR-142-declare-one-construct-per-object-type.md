---
id: FR-142
title: "Declare construct kinds as module data"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-006"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-141"
    type: "depends_on"
---
# FR-142: Declare construct kinds as module data

## Description

This requirement answers
[filament-core-data#146](https://github.com/agent-ix/filament-core-data/issues/146)
and [filament-core-data#172](https://github.com/agent-ix/filament-core-data/issues/172),
and records its decision in
[ADR-0011](../../docs/semantic-data-system/adr/0011-domain-packages-construct-kinds-are-module-data.md).

The semantic IR at contract `2.0.0` SHALL carry each construct kind as data a
module declares. A type definition's `kind` is either one of the eight core
kinds (`scalar`, `record`, `enum`, `union`, `alias`, `sequence`, `map`,
`reference`) or a construct kind `{module, name}`, where `module` is the
declaring module's package identity and `name` is the object type's name. The
document's `constructs` table carries, for each construct kind a type or population uses, the
module's declaration of that kind, the module version and the digest of the
module's manifest bytes.

A declaration is written in a closed core vocabulary that
`schema/semantic/v1/construct-vocabulary.json` states once:

| Term | Values |
|---|---|
| `identity` | `identified`, `value`, `none` |
| `shape` | `record`, `enumeration`, `interface`, `state_machine`, `sequence`, `namespace`, `tuple` ([FR-147](./FR-147-carry-tuple-value-types-and-union-variant-payloads.md)) |
| `members` | member name → `required`, `optional` or `forbidden`, over the core members `fields`, `variants`, `relationships`, `operations`, `clauses`, `supertypes`, `abstract` (default `optional`) and `identityFields`, `owner`, `members`, `occurrenceField`, `states`, `transitions`, `steps`, `persists`, `vocabulary`, `direction`, `interfaceType`, `multiplicity`, `declaredType`, `flowDirection`, `sourceEnd`, `targetEnd`, `sourceElement`, `targetElement`, `featureOrder`, `positions` (default `forbidden`) |
| `references` | reference member → the roles a named type carries to be admitted; the reference members are `owner`, `members`, `persists`, `interfaceType`, `declaredType`, `sourceElement`, `targetElement`, `sourceEnd` and `targetEnd` (each end's `type`), and `transitions` (each transition's `emits`) and `steps` (each step's `consumes` and `emits`); `sourceElement` also admits an identity naming an operation, checked by the roles of the type that declares that operation |
| `rules` | `identity_field_required`, `identity_field_forbidden`, `min_clauses`, `occurrence_field_required`, `no_fields`, `no_operations`, `min_operations`, `single_owner`, `exclusive_membership`, `members_not_namespace`; each rule requires one member presence of the declaration |
| `meaning` | A Filament meaning id retained verbatim; the recognized population meaning permits unused retention as stated below |
| `identityRequirements`, `shapeRequirements` | The member presence a declaration of a stated identity or shape declares: `identified` requires `identityFields`, `enumeration` requires `variants` |
| `flags` | An optional boolean declaration member with its default: `immutable`, default `false` |

The Rust reader `crates/semantic-ir` is the one authority for the construct
rules: it implements the rules of every construct kind once, generically over
declarations, and it alone decides a rule at an artifact or a document. The
Node compiler and the Python backend read the same vocabulary file and the
published schema, and check a document against the schema layer only — the
closed terms, member presence, and a list member a `nonEmpty` rule requires —
so no rule is implemented twice. No reader, frontend or backend matches on a
construct kind's name; backends dispatch on a construct's `shape` and
`identity`.

A declaration also carries the optional flags the vocabulary states, each a
boolean with its default: `immutable` states that an instance of the construct
never changes once created, and a declaration that does not state it declares a
mutable construct.

## Inputs

- A semantic IR document declaring `contractVersion: "2.0.0"`

## Outputs

- Reader diagnostics for every violated declaration or rule, each at a JSON pointer
- Each backend's rendering of every construct kind, by the mapping row its shape and identity select
- `src/compiler/constructs.mjs`: the one Node reading of the core vocabulary, the constructs table and a kind's shape and identity, read by the Node reader and every backend

## Behavior

- The schema SHALL admit a construct kind and the `constructs` table only in a `2.0.0` document, and SHALL require the table there.
- The schema SHALL refuse a declaration outside the core vocabulary, a declaration naming a member, reference or rule twice, a rule whose required member presence the declaration does not declare, a reference to a member the declaration forbids, and a reference role that is empty or `*`, with `SCHEMA_VIOLATION` at the pointer inside the entry.
- The independent oracle, the Rust IR reader, the Python reader and the Rust TypeScript admission SHALL refuse a type or population whose construct kind names no `constructs` entry with `SCHEMA_VIOLATION` at its `kind`.
- Those four implementations SHALL refuse a kind declared twice at the later entry's `kind` and an unused kind other than the population meaning at its `kind`, each with `SCHEMA_VIOLATION`. These are rules outside the published schema, so they apply only when the bundle has no schema-violation site.
- The reader SHALL admit a valid unused construct declaration carrying the recognized meaning `filament.meaning.model.population/v1`, and SHALL refuse every other unused construct kind with `SCHEMA_VIOLATION` at its kind pointer.
- Every declaration, whether used or unused, SHALL satisfy the same core vocabulary and declaration integrity checks.
- The unused population exception SHALL depend on the recognized meaning rather than the kind name; the declaration in FSpec TC-235 K2 remains present through normalization.
- The schema SHALL refuse a construct missing a member its declaration requires, carrying a member its declaration forbids, or carrying an empty list where a rule the vocabulary marks `nonEmpty` applies, with `SCHEMA_VIOLATION`.
- A core-kind type SHALL NOT carry a member whose default is `forbidden`, except an alias's `target`.
- A non-core construct type whose construct meaning is exactly `filament.meaning.model.value-type/v1` SHALL admit `target` as an optional member. No other non-core construct gains this exception. FSL FR-056 owns the semantics and restrictions of a target-bearing value type.
- A non-core type whose declared construct meaning is `filament.meaning.model.value-type/v1` SHALL admit `scalar: rational` and, with that scalar, an optional type-level `unit`.
- The Rust IR reader, the Rust TypeScript admission, the Python reader and the independent oracle SHALL refuse the Rational scalar on another meaning and the type-level unit outside a Rational value type. The published schema checks the local construct kind and scalar. These implementations check the resolved meaning.
- Open questions: PLAT-2324: the TypeScript v1-1 reader and the standalone Python reader have no schema layer, so they admit a type of an undeclared kind.
- A Rational value type's own constraints SHALL additionally admit the keywords `minNumerator`, `maxNumerator`, `minDenominator` and `maxDenominator`. Every constraint retains its six required members, closed member set, and existing structural checks on identity, subject identity, diagnostic code and origin. An unknown keyword still fails the schema. For the four Rational keywords, Core Data checks that the operands member is present. Filament owns its shape and value. A known generic keyword retains its structural checks.
- The reader SHALL pass the type's own structurally admitted constraints and unit to Filament for interpretation (FSpec FR-154 and FSL FR-505). Filament decides the bound keywords' applicability, self-targeting, uniqueness, completeness, value encoding, range, and unit, in its specified refusal order.
- The Core Data reader SHALL preserve the authored values, constraint order and normal checks on all other document members, including the document-wide identity uniqueness rule.
- The independent TypeScript admission reader SHALL preserve the same Rational declarations. When a Rational value type carries any of the four bound keywords, each current generation target SHALL refuse projection after admission with a blocking `UNSUPPORTED_CONSTRUCT_SHAPE` naming the target and type. None of the current renderers can preserve those bounds.
- The Rust reader SHALL raise `UNRESOLVED_CONSTRUCT_REF` for a reference member entry naming no declared type (for `sourceElement`, no declared type and no operation of a declared type), and for a member naming no declared state, operation or field.
- The Rust reader SHALL resolve a transition's `from` and `to` against states, and its `trigger` against operations, declared by its own type or inherited through any number of `supertypes` edges.
- The Rust reader SHALL raise `CONSTRUCT_TARGET_KIND` for a reference member entry naming a type that carries none of the roles its declaration admits, for a supertype of another kind, and, under `members_not_namespace`, for a member whose construct's shape is `namespace`.
- The Rust reader SHALL raise `INVALID_OCCURRENCE_FIELD` for an occurrence field not resolving to scalar `datetime`.
- A reader SHALL raise `DANGLING_CLAUSE_REF` for a transition guard naming no clause of its type.
- The schema SHALL admit a port `direction` of `in`, `out` or `inout`, a connection `flowDirection` of `source-to-target`, `target-to-source` or `bidirectional`, and connection ends each carrying a `type` and an optional `multiplicity`.
- The Rust reader SHALL raise `UNRESOLVED_CONSTRUCT_REF` for a `featureOrder` entry naming no single field or operation its type declares itself, and `INCOMPLETE_FEATURE_ORDER` for each such field or operation a `featureOrder` omits; a backend that renders no feature order SHALL ignore it.
- The Rust reader SHALL raise `MULTIPLE_DOMAIN_MEMBERSHIP` for a type named by the members of two types whose declarations select `exclusive_membership`.
- The Rust, Node and Python readings of the core vocabulary SHALL come from `construct-vocabulary.json`, naming no term, member, rule or flag of their own, and SHALL equal the schema's `constructDeclaration`: the member defaults, the reference items, each rule's required member presence and each flag's default included.
- Reading a declaration SHALL refuse an identity or shape whose required member presence the declaration does not declare, and a flag that is not a boolean, at the pointer of the identity, shape or flag; the Rust and Node readings SHALL refuse the same declaration at the same pointer.
- The Rust, TypeScript, JSON Schema and Python backends SHALL render every construct kind and model member by the mapping row its shape and identity select: [FR-054](./FR-054-map-the-semantic-ir-to-rust-serde-declarations.md) and [FR-058](./FR-058-refuse-unsupported-constructs-with-stable-diagnostics.md), [FR-064](./FR-064-lower-ir-type-definitions-to-typescript.md) and [FR-067](./FR-067-generate-identity-and-fingerprint-metadata.md), [FR-100](./FR-100-map-semantic-ir-to-json-schema.md), and [FR-136](./FR-136-register-the-python-backends-in-the-generation-seam.md). A rendered kind name is the construct kind's `name`.
- Each backend SHALL carry clauses, guards, transitions, subsets, frames and populations as data. For each of these member kinds a `2.0.0` document declares, the backend SHALL emit one non-blocking `CONSTRUCT_MEMBER_UNENFORCED` naming its declared loss and owning issue, unless every occurrence of the kind is enforced at admission by generated code ([FR-156](./FR-156-enforce-structural-construct-members-in-generated-code.md)). The advisory sits at the first occurrence that no generated check covers. When every occurrence that admission does not enforce has a callable generated check, it sits at the first such occurrence and its message names the check. The owning issues are: clauses [#159](https://github.com/agent-ix/filament-core-data/issues/159), guards [#160](https://github.com/agent-ix/filament-core-data/issues/160), transitions [#161](https://github.com/agent-ix/filament-core-data/issues/161), subsets [#162](https://github.com/agent-ix/filament-core-data/issues/162), frames [#163](https://github.com/agent-ix/filament-core-data/issues/163), populations [#164](https://github.com/agent-ix/filament-core-data/issues/164).
- `docs/semantic-data-system/contracts-v1.md` SHALL state the core vocabulary, the rule each term selects, and the construct declarations of the `business` fixture module.

### Interface fields and structural members

- When a declaration selects the interface row, the backends SHALL expose
  effective fields, including inherited fields, alongside operations. Rust and
  Python use typed read accessors, TypeScript uses readonly properties, and
  JSON Schema carries the field declarations without admitting instances.
- For declared structural members the backends SHALL preserve direction,
  interface and declared type references, multiplicity, flow direction, both
  ends, both allocation elements and authored feature order. The values belong
  to the declaration, so exposing them SHALL NOT add instance payload fields.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-142-CON-1 | A reader SHALL NOT accept a construct whose declaration or selected rule is broken. | Integrity | Test |
| FR-142-CON-2 | No layer SHALL approximate a construct as another kind. | Integrity | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-142-AC-1 | A `2.0.0` document declaring one construct of each of the ten `business` fixture kinds, and its `constructs` table, is accepted by the Rust, Node and Python readers. | Test (TC-1745) |
| FR-142-AC-2 | For each kind, removing a member its declaration requires, and adding a member its declaration forbids, is refused with `SCHEMA_VIOLATION`. | Test (TC-1746) |
| FR-142-AC-3 | An owner, an aggregate member and a persisted type carrying none of the admitted roles, a namespace member that is a namespace, and a reference member naming no type each raise their reader code at the member pointer; a `sourceElement` naming an operation of a declared type is admitted, the same identity named by `targetElement` is refused, and a `sourceElement` naming neither a declared type nor a declared operation is refused. | Test (TC-1747) |
| FR-142-AC-4 | An occurrence field that is a string raises `INVALID_OCCURRENCE_FIELD`; a transition naming a state or operation declared by neither its own type nor any transitive supertype raises `UNRESOLVED_CONSTRUCT_REF`; a guard naming no clause raises `DANGLING_CLAUSE_REF`; one type in the members of two `exclusive_membership` types raises `MULTIPLE_DOMAIN_MEMBERSHIP`. | Test (TC-1748) |
| FR-142-AC-5 | The Rust, TypeScript and JSON Schema backends generate a document carrying one construct of every kind with state `success`, no blocking diagnostic, and a rendering of each kind by the row its shape and identity select, none as another kind. | Test (TC-1749) |
| FR-142-AC-6 | The contract document states the core vocabulary, the rule each term selects, and the `business` fixture module's declarations. | Inspection (TC-1750) |
| FR-142-AC-7 | No business construct kind name appears as a literal in filament-core-data source outside fixtures, goldens, generated code and tests; a kind name that is also a core shape term names that shape. | Test (TC-1787) |
| FR-142-AC-8 | Each backend generating a `2.0.0` document that declares clauses, guards, transitions, subsets, frames and populations succeeds with exactly one non-blocking `CONSTRUCT_MEMBER_UNENFORCED` per member kind that admission does not enforce in every occurrence, each naming its pointer and owning issue. JSON Schema reports all six kinds. The Rust, TypeScript and Python backends report clauses, guards, transitions, frames and populations, and report subsets only for an occurrence that FR-156-AC-7 generates no check for. The advisory sits at the first occurrence no generated check covers, and at the first occurrence that admission does not enforce, naming the callable check, when each such occurrence has one. A document declaring none of them raises none. | Test (TC-1776, TC-2007) |
| FR-142-AC-9 | A type definition's or a population's kind naming no `constructs` entry, an unused kind outside the recognized `filament.meaning.model.population/v1` meaning, a kind declared twice, a `2.0.0` document without `constructs`, a wildcard role and a rule whose member presence is undeclared are each refused with `SCHEMA_VIOLATION`; widening a declaration's admitted roles admits a reference its former roles refused, and removing the role from the named type refuses it; a `sourceElement` resolved through FR-152's operation fallback is checked by the same role admission, against the role of the operation's owning type. | Test (TC-1789) |
| FR-142-AC-10 | A document declaring a kind no reader, frontend or backend code names, such as a systems `port` carrying `owner`, `direction`, `interfaceType` and `multiplicity` and a `connection` carrying `flowDirection` and two ends, reads clean in the Rust and Node readers and renders by its shape and identity alone; a `direction` outside `in`, `out` and `inout`, a missing required member and an owner without the admitted role are refused. | Test (TC-1791) |
| FR-142-AC-11 | The Rust, Node and Python readings of the core vocabulary each equal `construct-vocabulary.json` and the schema's `constructDeclaration`, member defaults, reference items, rule requirements and flag defaults included. | Test (TC-1786) |
| FR-142-AC-12 | Reading a declaration refuses an identity outside the vocabulary, an unknown member, a rule whose member presence is undeclared, a reference to a forbidden member, a wildcard or repeated role, a reference on a non-reference member, a repeated rule, an unknown declaration member and a missing required member, each at its pointer; a declaration without `references` and `rules` reads with none. | Test (TC-1788) |
| FR-142-AC-13 | A type whose declaration admits `featureOrder` and that lists its own fields and operations each once reads clean; an order omitting one raises `INCOMPLETE_FEATURE_ORDER` at `featureOrder`, an entry naming another type's operation raises `UNRESOLVED_CONSTRUCT_REF` at the entry, and a repeated entry, an empty order, an order on a construct forbidding it and a missing required order are refused with `SCHEMA_VIOLATION`. | Test (TC-1793) |
| FR-142-AC-14 | An `identified` declaration declaring no required `identityFields`, an `enumeration` declaring no required `variants`, and a flag that is not a boolean are each refused at the pointer of the identity, shape or flag by the Rust and the Node reading alike; a declaration stating no flag reads it at its default. | Test (TC-1786, TC-1788) |
| FR-142-AC-15 | A reader-boundary document with an unused valid construct carrying the recognized meaning `filament.meaning.model.population/v1` is admitted by Rust, Node and Python and retains the complete constructs table through normalization, including when its kind is renamed. An unused kind carrying an event, unknown or different-version population meaning remains refused at its kind pointer. A broken shape or an invalid declaration requirement in that unused entry, a duplicate construct kind, and a type or population kind naming no entry retain their refusals at the offending pointers in all three readers. `Instant` resolves through an alias to native `Timestamp` and semantic scalar `datetime`; substituting native `Integer` retains the Rust reader's `INVALID_OCCURRENCE_FIELD` at the event's occurrence field. | Test |
| FR-142-AC-16 | Given a type with transitions and a transitive chain of supertypes, the Rust reader admits transitions whose `from` and `to` name states and whose `trigger` names an operation declared by the type itself, a direct supertype or a more distant supertype. A subtype transition from an inherited state to its own state on its own operation, one from its own state to an inherited state on an inherited operation, and one naming a grandparent's state and operation are each admitted without `UNRESOLVED_CONSTRUCT_REF`. | Test |
| FR-142-AC-17 | A construct type of kind `value_type` and meaning `filament.meaning.model.value-type/v1` is admitted with `target` naming a data native, both with and without constraints, and remains admitted without `target`; the same `target` member on a `record_value_type` or any other non-core construct remains refused at `/types/{i}/target` with `SCHEMA_VIOLATION`. An `alias` core kind with `target` remains admitted. A non-alias declaration declares `target` forbidden or, for that meaning only, optional, and any other presence is refused at `/members/target`; a type of that meaning may carry `target` whatever its declaration lists. The Rust and Node readers agree; the published schema states the declaration side only, since it cannot relate a type to its declaration; the Python reader is outside this criterion and is not edited under the no-Python-in-Rust-projects rule. | Test (TC-1909) |
| FR-142-AC-18 | The Rust reader, Node reader and published schema admit an unbounded Rational value type and a bounded one with the four keywords and optional unit. They preserve the bound operands for Filament, including a malformed value and a well-formed identity naming the wrong subject. A construct with another meaning fails the readers at its Rational scalar or unit, and a core kind fails the schema for either member. A Rational keyword outside a Rational value type, an unknown keyword, and a malformed constraint envelope remain refusals. | Test (TC-1910) |
| FR-142-AC-19 | The TypeScript conformance adapter agrees with the shared reader on the bounded Rational fixture, including the normalized bounds. Each generation target returns `unsupported` with one blocking `UNSUPPORTED_CONSTRUCT_SHAPE` naming the target and type and no files. A Rational bound on an unrelated type remains invalid. | Test (TC-1935) |
| FR-142-AC-20 | The architecture fixture exposes Flow.rate as Count, including on Flow2 alongside reset. The Rust, TypeScript, JSON Schema and both Python profiles retain the declared structural values, reference identities and nested bounds without testing a module kind name. Both authored bundles compile. | Test (TC-1970) |
| FR-142-AC-21 | The independent oracle, the Rust IR reader, the Python reader and the Rust TypeScript admission refuse a type definition whose `kind` is a construct kind naming no `constructs` entry, and a population whose `kind` names none, with `SCHEMA_VIOLATION` at its `kind`, when the bundle has no schema-violation site, and admit the same type once the entry is declared; the oracle, the Rust IR reader, the Python reader and the Rust TypeScript admission refuse a kind declared twice at the later entry's `kind` and an unused kind other than the population meaning at its `kind`, on the same condition. | Test (TC-2146) |
| FR-142-AC-22 | The Rust IR reader, the Rust TypeScript admission, the Python reader and the independent oracle refuse a Rational scalar on a type whose `kind` names a `constructs` entry of another meaning than `filament.meaning.model.value-type/v1` with `SCHEMA_VIOLATION` at its `scalar`, and a type-level `unit` there with `SCHEMA_VIOLATION` at its `unit`, when the bundle has no schema-violation site. | Test (TC-2147) |
| FR-142-AC-23 | A Rational scalar on a type whose `kind` names no `constructs` entry raises one `SCHEMA_VIOLATION` at its `kind` (FR-142-AC-9) and none at its `scalar` or `unit`, in the same four implementations, because no meaning resolves for the readers' check of FR-142-AC-22. | Test (TC-2147) |

## Dependencies

- **Upstream**: [FR-141](./FR-141-carry-the-model-members-in-the-semantic-ir.md)
- **Downstream**: [FR-143](./FR-143-lift-object-type-artifacts-to-their-constructs.md); the Rust, TypeScript and Python types for module artifact types and object types are [filament-core-data#150](https://github.com/agent-ix/filament-core-data/issues/150)
