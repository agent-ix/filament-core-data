---
id: ARCH-CONTRACTS-V1
title: "Semantic contract v1"
status: provisional
resolution_gate: "https://github.com/agent-ix/filament-core-data/blob/main/spec/functional/FR-135-freeze-the-first-contract-major.md"
---
# Semantic contract v1

This record specifies the portable data contracts proposed by issue #9. It is
executable and suitable for independent implementations. It remains provisional
until its IR fields are frozen under
[FR-135](../../spec/functional/FR-135-freeze-the-first-contract-major.md). It does not
implement a compiler, publish a package, change a consumer, or alter the current
Avro contract.

## Authority and layers

The v1 structural source is TypeSpec, per
[ADR-0005](adr/0005-typespec-structural-source.md). Package metadata, mappings,
build profiles and compatibility evidence are separate versioned inputs
because a structural type language cannot express all of their concerns. The
TypeSpec frontend normalizes the compiled program and these inputs into
`semantic-ir-v1`. The IR is the versioned compiler exchange boundary, not a
second authoring source. JSON Schema 2020-12 and Protobuf are official-emitter
projections of the TypeSpec source, never authoring sources.

Existing Avro remains a compatibility representation until its reader retirement
gate.
Markdown, JSON, database rows, Protobuf messages, Avro values, Arrow/Parquet
batches, CSV/TSV files, and generated language objects are representations or
projections selected for concrete boundaries.

```text
structural source + package + mappings + profile
                         |
                    semantic IR
                         |
            target or representation contract
                         |
              output manifest + diagnostics
```

## Published schema inventory

All identifiers below are rooted at
`https://schemas.agent-ix.org/filament-core-data/v2/`. The original npm
0.6.0 files remain at their v1 identifiers for the legacy reader pair.

| Schema | Contract |
|---|---|
| `common.schema.json` | SemVer, digests, identities, origins, extensions, diagnostics, and result states |
| `semantic-ir.schema.json` | Source-independent IR envelope, definitions, occurrences, types, fields, constraints, roles, and recursion |
| `package-manifest.schema.json` | Package identity/version, sources, imports, exports, named profiles, targets, and mappings |
| `module-semantic-block.schema.json` | The filament module manifest's optional `semantic` block (quoin FR-070): contract version, package identity, exports, imports, the optional `import_types` (per-import type-name lists), targets, and mappings, all by $ref to this contract's own $defs |
| `module-manifest.schema.json` | The filament-core-service module manifest (FR-035): identity, navigation, dependencies, archetypes, object types, grammars, artifact types, doc kinds, state schemas, lint rules, the mergeable edge-type, role, lexicon, observable-verb, vacuous-predicate, ambiguity-term, property-idiom, verification-catalog and grammar-severity registries, the traceability model, and the optional `semantic` block. Moved here from agent-ix/filament-core-service; fcs consumes it as a published contract like any other consumer. Its `semantic` property is not yet expressed as a $ref to `module-semantic-block.schema.json` above — the two overlap in shape but unifying them is a separate, deliberate change, not something this move made |
| `package-lock.schema.json` | Retired by PLAT-1205; Cargo.lock is the repository dependency lock. Conformance package facts use the separate digest-free `conformance/schema/package-graph.schema.json` |
| `mapping.schema.json` | Correspondences plus typed codec/lens/projection/extraction/rendering/aggregation/enrichment/materialization behavior |
| `profile.schema.json` | Authority, edit direction, round trip, unknown policy, omissions, enrichment, and lifetime |
| `representation.schema.json` | Markdown, JSON, PostgreSQL, Protobuf, Avro, Arrow/Parquet, CSV, and TSV refinements |
| `compiler-request.schema.json` | Compiler input and backend capability boundary |
| `output-manifest.schema.json` | Complete emitted-file inventory, result state, and diagnostics |
| `target-contract.schema.json` | Rust, TypeScript, Python, and JSON Schema API/runtime expectations and backend qualification |
| `compatibility-report.schema.json` | Per-change and aggregate compatibility dispositions, consumers, evidence, and gates |
| `consumer-policy.schema.json` | Dynamic/generated mode and preserve/reject/surface policy over one identity graph |

Positive, negative, compatibility, representation, Markdown, package-graph, and
legacy evidence is published under `fixtures/semantic/v1/`; `2.0.0` golden
documents, `negative/reader-cases.json` (cross-field rules a schema cannot
express) sit beside them. A consumer can
validate it using only these files and a JSON Schema 2020-12 implementation.
A document declaring `1.0.0` or `1.1.0` is refused by every reader, because
`2.0.0` is the only contract a document may declare (fcd#179 deleted both
contracts, and the fixtures once frozen at them, `semantic-ir.json` and
`config-version-v1-1.json`, along with them).

## Semantic model

The closed structural vocabulary is scalar, record, enum, discriminated union,
alias/newtype, sequence, map, and semantic reference. Structural kind is
orthogonal to namespaced roles such as entity, event, observation, evidence, or
report. This lets one record carry several domain meanings without creating
different incompatible structural kinds.

Package, type, field, variant, constraint, occurrence, mapping, and profile
identities are explicit. Display names, generated identifiers, source paths,
documentation, timestamps, and database revisions never substitute for stable
semantic identity. Definitions and occurrences remain separate.

Fields independently encode required/optional presence, nullable/non-nullable
values, and no/semantic/representation/migration defaults. Constraints retain
their identity, keyword, operands, applicability, diagnostic, and origin.
Recursive references retain graph identity. Open and closed definitions declare
whether unknowns are preserved, rejected, or surfaced; unknowns never become a
known zero value.

### Structural model detail (issue #34)

The IR declares exactly one `contractVersion`, `2.0.0`; the schema admits no other value and refuses a document declaring one with `SCHEMA_VIOLATION` at `contractVersion` before any other member is read (FR-050). A field carries an explicit `multiplicity { lower, upper?, ordered, unique }` (absent `upper` is unbounded; `ordered` and `unique` are required booleans on every multiplicity — fields, parameters, returns, relationship ends, and connection ends alike — clamped to `false` at emission where `upper` is 0 or 1, since ordering and uniqueness describe a collection; no reader polices the value, and `FLAGS_ON_NON_COLLECTION` is deleted rather than corrected — owner ruling 2026-09-19T15:39:32Z on FCD #199); its `presence` is authored independently ([FR-106](../../spec/functional/FR-106-author-field-presence-independently.md), [issue #93](https://github.com/agent-ix/filament-core-data/issues/93)), never derived from `multiplicity`, `nullable`, or the default kind, and `2.0.0` enforces no agreement between `presence` and `multiplicity.lower`: a required field with `lower: 0` and an optional field with `lower` at least `1` are both valid (FR-106-CON-1); fcd#179 deleted `PRESENCE_MULTIPLICITY_MISMATCH` along with the `1.0.0`/`1.1.0` contracts it checked. A field may carry a UCUM `unit` when its `typeRef` resolves, through aliases, to a scalar. Because the schema already requires `multiplicity`, `presence`, and `nullable` on every field, the normalized serialization carries them as authored rather than deriving or filling in a default.

A record type definition carries first-class `relationships[]` (category,
`composite` flag, `sourceEnd`/`targetEnd`, origin — see
[Relationships](#contract-200-issues-93-146-and-172) below),
`operations[]` (params as field nodes, bounded `returns`, an optional `fails { typeRef }`,
`pre[]`/`post[]` bound by `clauseId`), and any type definition carries `clauses[]`
(`language` of `filament`, `ocl`, `sysml`, `fretish`, or `<ns>:<name>`; `clauseId` unique
per type; opaque `text`; `sourceSpan` when source-originated). The IR never
parses clause text. Relationship targets resolve to a document type or a selected package graph
export; composite relationship graphs are acyclic. The same rule governs a
`reference`-kind definition's `target`, and for both kinds a third source
resolves: an export named by a declared manifest import. A manifest import
names an export by its plain `name`; the name resolves through the `exports[]`
entry of that name in the imported package's manifest to that entry's
`typeIdentity`, and a target equal to that identity is provided. In a bundle
the selected package graph carries those identities as the package's `exports`,
so the import source is the exports of the graph packages other than the root
package, and an import's list of names does not narrow what the selected graph
exports. The root package's own exports provide no target: a target equal to an
export of the root package that the document does not declare is refused, as the
compiler's resolver, which collects the provided set from the imported packages
alone, refuses it. A bundle reader decides the provided set from the graph and
does not check that an import names an export its package has; the compiler's
resolver does, with `IMPORT_EXPORT_MISSING`, before any bundle exists.
An import naming an export the imported package does not export, or a package
the selected graph does not contain, provides no identity, so a target no
other source provides is refused with `UNRESOLVED_RELATIONSHIP_TARGET` or
`UNRESOLVED_TYPE_REF` at the target. A target resolving to none of the three
sources is refused (ADR-0009).

An operation's optional `fails` names the one type it fails with, resolved as `returns.typeRef` is
and raising `UNRESOLVED_TYPE_REF` at `fails/typeRef` when it resolves to no type, including the native clock and a unit, which have no instances. A failure type that
resolves to a type of construct shape `interface` or `namespace` has no instances and raises
`INVALID_FAILURE_TYPE`. Several failures are authored as one union or enumeration type. A document
that declares no `fails` is unaffected, and `contractVersion` stays `2.0.0`.

A concrete mutable state machine may declare `stateField` as the identity of
its effective field holding one explicitly supplied current state. The field is
required and non-null and has no semantic default. Its closed local enum matches
the effective state names exactly. An ineffective field identity raises
`UNRESOLVED_CONSTRUCT_REF`. An effective field that fails the binding's value
rules raises `INVALID_STATE_FIELD`.
A construct's `shape` selects the rule. The current `2.0.0` schema preserves
unbound documents. Older sealed readers refuse the new member. The member's
admission, authoring, and checked-mutation rules are defined in FR-141,
FR-143, FR-053, and FR-156. [ADR-0013](adr/0013-bind-a-state-machine-to-its-state-field.md)

The constraint `keyword` is a closed set (`min`, `max`, `exclusiveMin`,
`exclusiveMax`, `pattern`, `minLength`, `maxLength`, `enumValues`, `nonEmpty`,
`unique`, `format`) with typed operands per keyword and an applicability table
over the resolved kind. `source.dialect` is `typespec` or `spec-bundle`.
A constraint whose `appliesTo` names a field or operation parameter belongs in that
member's own `constraints` list; in a type definition's `constraints` or in another
member's list it raises `UNRESOLVED_TYPE_REF` at its `appliesTo`, because a subject
outside the member's own list resolves to types and native or unit references only.
A constraint whose `appliesTo` names no declared type, alias, field, parameter, native
type reference or unit reference raises `UNRESOLVED_TYPE_REF` at its `appliesTo`.
For a constraint whose `appliesTo` names a declared alias whose `target` names no declared type, nothing is raised at its `appliesTo` and its keyword is not judged: the alias `target` raises `UNRESOLVED_TYPE_REF`.
The same holds when the alias chain is longer or closes a cycle: nothing is raised at the `appliesTo`, and the `target` of the alias at fault raises `UNRESOLVED_TYPE_REF` or `ALIAS_CYCLE`.
An alias chain of any length that ends at no declared type raises `UNRESOLVED_TYPE_REF` at the last `target` only; aliases that form a cycle raise `ALIAS_CYCLE` at the `target` of each alias in the cycle, and an alias that only leads into the cycle raises nothing. A field, parameter, sequence `items`, map `values`, variant `payloadType`, operation `returns` or reference `target` that names a declared alias ending at nothing or in a cycle raises nothing at that position and its own constraints are not judged; a field's `unit` and a map's `keys` that name such an alias, and a field's `unit` whose `typeRef` names no declared type, raise nothing either.
A constraint whose keyword does not apply to its resolved subject raises `CONSTRAINT_NOT_APPLICABLE` at the constraint and nothing else; its operands are not judged.
`unique` applies to a sequence subject and to no map subject, so a `unique` constraint whose subject resolves to a map raises `CONSTRAINT_NOT_APPLICABLE` at the constraint.
`enumValues` applies to a scalar subject other than `any` (`JsonObject`), and to no enumeration, union, option or other kind; a `min`, `max`, `exclusiveMin` or `exclusiveMax` operand on a `date`, `datetime` or `duration` subject is a string, and another JSON type raises `INVALID_OPERAND` at `operands/value`.
An alias whose `target` names a field or an operation parameter raises `UNRESOLVED_TYPE_REF` at that `target`, because a field or parameter is no declared type.
A constraint whose `appliesTo` is `ix://filament/native/Clock` or an alias that reaches it is
admitted with `min` or `max` and a canonical non-negative rational `operands.value`; any other keyword
raises `CONSTRAINT_NOT_APPLICABLE` at the constraint's `keyword`, a value that is
not that form raises `INVALID_OPERAND` at `operands/value`, and a part outside
`i128` raises `INTEGER_OUTSIDE_I128` there. `ix://filament/native/Clock` is admitted as a field or parameter `typeRef`, an operation result `typeRef`, an alias `target`, a `reference` `target`, a sequence `items`, a map `values`, a tuple position `typeRef` and a variant `payloadType`.
A well-formed unit reference `ix://filament/unit/<name>` is admitted as a field or parameter `typeRef`, an operation result `typeRef`, an alias `target`, a sequence `items`, a map `values`, a variant `payloadType` and a constraint `appliesTo`; as a `reference` `target` it raises `UNRESOLVED_TYPE_REF`, because a quantity has no identity.
A clock member is a field or parameter typed `ix://filament/native/Clock` or an alias that reaches it; a
constraint in its own `constraints` list raises `INVALID_CLOCK_MEMBER` at `<member>/constraints`, and no
constraint rule applies to that list.
A clock member whose `nullable` is `true`, whose `defaultKind` is not `none`, or that carries a `defaultValue`, `unit`, `decimal` or `textProfile` raises `INVALID_CLOCK_MEMBER` at that member's `nullable`, `defaultKind`, `defaultValue`, `unit`, `decimal` or `textProfile`, and raises no `UNIT_ON_NON_SCALAR` for its `unit`; a clock result whose `nullable` is `true` raises it at `returns/nullable`.
A field or parameter, a constraint's `appliesTo`, a sequence `items`, a map `values`, a variant `payloadType`, a tuple position `typeRef`, an operation `returns` and a `reference` `target` whose resolution walk reaches `decimal` and passes no node carrying a decimal policy raise `DECIMAL_POLICY_MISSING` at the field or parameter, at the constraint, at the `items`, at the `values`, at the `payloadType`, at the `returns` and at the `target`, and at the `typeRef` of a tuple position; a walk that passes two nodes carrying a decimal policy raises `DECIMAL_POLICY_CONFLICT` once at the nearer node's `decimal`, and the nearer policy judges the walk's operands and default values. An alias `target` and an option `inner` start no walk.
A node that carries a decimal policy and whose own walk (from the node for a type definition, from its `typeRef` for a field, parameter or operation `returns`) ends at a type that is no decimal scalar raises `DECIMAL_POLICY_CONFLICT` at that node's `decimal`, once, because a decimal policy applies only to a decimal subject; a node whose walk ends at nothing or in a cycle raises nothing there, a field or parameter typed by the native `Clock` raises its clock member code instead, and a field, parameter or operation `returns` typed by a unit raises its quantity member code instead; an alias that carries `decimal` over the native `Clock` or over a unit raises `DECIMAL_POLICY_CONFLICT` at its `decimal`, and a field, parameter or alias whose `typeRef` or `target` names a field or parameter raises nothing there, because that reference resolves to no declared type. An operation `returns` over the native `Clock` that carries `decimal` raises `DECIMAL_POLICY_CONFLICT` and no `INVALID_CLOCK_MEMBER`.
On a `boolean` subject only `enumValues` applies, and its items are JSON booleans: an item of another type raises `INVALID_OPERAND` at `operands/values/<i>`.

`source.dialect` identifies the frontend that produced the IR. Direct lowering
through the TypeSpec frontend uses `typespec`. Lowering a spec artifact bundle
or the semantic-core package's committed JSON Schema bundle uses
`spec-bundle`. TypeSpec remains the authored structural source of that JSON
Schema bundle. Its IR `source.identity` names the semantic-core package, and
`source.version` follows the version in the bundle's schema IDs. The IR 2.0.0
source block has no digest. [FR-030](../../spec/functional/FR-030-bind-source-dialect-and-manifest-targets.md) ·
[FR-082](../../spec/functional/FR-082-lower-json-schema-to-semantic-ir.md) ·
[FR-084](../../spec/functional/FR-084-record-provenance-and-refuse-unrepresentable-constructs.md)

The numeric scalars are `integer`, `decimal`, `float32` and `float64`; there
is no `number` scalar ([FR-144](../../spec/functional/FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md),
Linear AGE-2229). Every number is spelled by one encoding, shared with
filament-spec-language's QSL-642 rule (FSL FR-092): a counter (a multiplicity
bound, a map bound, a length operand, a source position, a decimal `precision` or `scale`)
is a JSON integer no greater than 2^53 - 1; an integer value (a bound, default
or enumerated value of an `integer` subject) is a canonical integer string
(`0`, or an optional `-` and digits with no leading zero) at every magnitude,
within `i128::MIN..=i128::MAX`, so `"18446744073709551615"` is exact; a value of
a `decimal` subject is a canonical decimal string (no exponent, no trailing
fraction zero) within the subject's decimal policy `{precision, scale}`,
never a binary float; and a value of a `float32` or `float64` subject is a
finite JSON number, exactly a binary32 value on a `float32` subject. An integer `defaultValue` outside `i128` raises `INTEGER_OUTSIDE_I128` at the `defaultValue`, a `defaultValue` that breaks the rule of its numeric subject raises `INVALID_DEFAULT_VALUE` once at the `defaultValue` however many elements of a collection default break it. The spelling rule above judges only the default of a numeric subject. The `defaultValue` of a member whose `multiplicity.upper` is absent or greater than 1 is a JSON array whose elements are each judged as a single value and none is `null`; the `defaultValue` of a member whose `multiplicity.upper` is 1 is not an array. A member typed by a sequence or tuple holds an array as its one value, so that last half judges only a member that resolves to a scalar. A `defaultValue` that is itself `null` is not judged, on a `nullable` member and on one that is not, single- or multi-valued; a `null` element of a collection default is refused. The subject `any` (`JsonObject`) carries any JSON value, so an array on a single-valued member and a `null` element of a collection default are admitted there. A `defaultValue` that breaks that rule raises `INVALID_DEFAULT_VALUE` at the `defaultValue`, once, whatever its subject other than `any`. Only the members named here are counters: no member inside a free-form
value (an occurrence `value`, a type-level `unit`, a profile's `options`, an extension `payload`) is a
counter, whatever it is named. A document read from bytes holding a JSON number with no
exact RFC 8785 spelling is refused (`INEXACT_INTEGER`, `INEXACT_NUMBER`), the
condition FSL names `noncanonical_wire`. Each walk from a field or reference to
a `decimal` scalar passes exactly one node carrying the decimal policy: the
field, an operation `returns`, an alias, or the scalar definition. Rationals and quantities with units
are not declared here (AGE-2229 row 4). Manifest
targets bind to the declared registry: generated targets or representation
formats, each defined once in `common.schema.json`. The worked example
`fixtures/semantic/v1/positive/config-version-v2.json` lifts config-service
FR-006 `ConfigVersion` with zero declared loss (`config-version-v2-loss.json`).

### Identity minting (issue #87)

There is one identity-minting rule, and it is stated here once. FR-034, the
semantic-core lowering, is its origin: where this section differs from
FR-034's shorter form (the case-preserving `slug` applied to every part, the
`variant` slot, the package-identity root, the slugged and lower-cased code
namespace), this section governs. The TypeSpec frontend (FR-053) and the
spec-bundle frontend (FR-095) both call `PackageIdentity` in
`crates/extraction-frontend/src/identity.rs`. The declaration and its package
determine its identity. Two frontends reading the same declaration mint the
same identity, which is what makes their documents comparable (FR-098). The
shared table `crates/extraction-frontend/fixtures/identity-cases/identity-cases.json`
(FR-095-AC-16) is authored from this section and is the evidence that both
implementations agree.

Every identity is rooted at the package identity, `ix://<package identity>/`.
A type definition (including a kernel scalar definition) and a member that is a
field, an operation or an operation parameter mint no slot segment: a type's
identity is `ix://<package identity>/<Name>`, and such a member's identity is
its owner's identity, `/`, and the member's own part, nested as deep as the
member sits (an operation parameter is nested under its operation, which is
nested under its type). In the spec-bundle frontend a clause, a state, a
transition and a step nest under their owner type the same way:
`<Name>/<member name>`, the member name matching `^[A-Za-z][A-Za-z0-9_]*$`
(a transition has no name, so its member name is `transition<i>`, `<i>` its
zero-based row position). Every other slot — `variant`, `relationship`,
`constraint`, and a TypeSpec-frontend `clause` — occupies
`ix://<package identity>/<slot>/<tail>`, so a relationship is
`relationship/<Name>-<verb>-<TargetName>` and a TypeSpec clause is
`clause/<Name>-<clauseId>`, never nested under their owner. Every name part of
every slot is slugged except a member name (a field, operation or operation
parameter, and in the spec-bundle frontend a clause, state, transition or
step), which is verbatim; an artifact id part (`<Name>` in the spec-bundle
frontend) is verbatim too, as the paragraph below the table states:

| Slot | Identity | Parts |
|---|---|---|
| `type` | `<Name>` | the type's name; a kernel scalar definition is `<KernelScalar>` (a kernel scalar name is alphanumeric, so its slug is itself) |
| `field` | `<Name>/<field>` | owner type identity, `/`, field name verbatim; an operation parameter is `<Name>/<operation>/<param>`, its name verbatim, nested under its operation's identity (there is no `param/` slot) |
| `variant` | `variant/<Name>-<member>` | owner enum or union, member |
| `relationship` | `relationship/<Name>-<verb>-<TargetName>` | owner record, verb, target type name |
| `operation` | `<Name>/<name>` | owner type identity, `/`, operation name verbatim |
| `clause` | spec-bundle frontend: `<Name>/<clauseId>`; TypeSpec frontend: `clause/<Name>-<clauseId>` | owner type, clause id |
| `state` | `<Name>/<state>` | owner state machine identity, `/`, state name |
| `transition` | `<Name>/transition<i>` | owner state machine identity, `/`, `transition` and the zero-based row position (a transition row has no name) |
| `step` | `<Name>/<step>` | owner process identity, `/`, step name |
| `constraint` | `constraint/<Name>-<field>-<keyword>` for a field constraint; `constraint/<Name>/<keyword>` for a type constraint | owner, (field,) keyword |

`<Name>` is the declaring type's name part. The TypeSpec frontend takes it
from the declaration name, and slugs it. The spec-bundle frontend takes it
from the declaring artifact's id (FR-143) and passes that id through
verbatim: artifact `FR-001` titled `Order` has identity `FR-001` and
`displayName` `Order`, and its field `note` is `FR-001/note`; artifact
`AR_001` has identity `AR_001`, not `AR-001`. An id is not slugged
because an object id carries `_` and no `-` and `semanticIdentity` admits `_`
inside a segment (`[A-Za-z0-9._~:/-]`), so slugging an id would rewrite a
datum the pattern already accepts. An id carrying a character that pattern
does not admit inside a segment, or no ASCII alphanumeric at all (`_`), mints
no segment and is refused as `UNSLUGGABLE_NAME`. A field, operation or
operation parameter name is the member name verbatim on both sides (`created_at`
mints `<Name>/created_at`), and so is a spec-bundle clause id, state name or
step name; a member name outside `^[A-Za-z][A-Za-z0-9_]*$` is refused as
`UNSLUGGABLE_NAME`. Every other part — an enumeration member, verb, keyword or
the `<Field>` of a constrained-field alias — is slugged on both sides. The type's name is its `displayName`.

`slug(value)` replaces every run of characters outside `[A-Za-z0-9]` with one
`-` and trims leading and trailing `-`; case is preserved (`Config Version` →
`Config-Version`, `Config_Version` → `Config-Version`, `created_at` →
`created-at`, `versionNumber` → `versionNumber`). Each part is slugged and
the parts are joined by `-`. A part is never dropped: if a part slugs to the
empty string (`_`, `--`), the frontend raises `UNSLUGGABLE_NAME` at
that declaration and mints nothing for it. Because parts may themselves
contain `-`, the parts are not recoverable from an identity, which is why the
collision rule below runs over every minted identity of every slot rather
than per list.

A constraint's `diagnosticCode` is
`agent-ix.<slug(package name) lower-cased>.<UPPER_SNAKE(owner parts…)>_<UPPER_SNAKE(keyword)>`,
where `UPPER_SNAKE` is `slug` with every `-` replaced by `_` and every letter
upper-cased, and `<package name>` is the part of the package identity after
`<org>/`. The `agent-ix.` prefix is the literal the `diagnostic.code` pattern
of `common.schema.json` requires and does not vary with `<org>`. A camelCase
keyword or name is not split: `minLength` is `MINLENGTH`. Package
`agent-ix/records-and-scalars`, record `Note`, field `revision`, keyword `min`
gives `agent-ix.records-and-scalars.NOTE_REVISION_MIN`. The code is a datum of
the document, the code a consumer raises when the constraint fails, and always
matches the `diagnostic.code` pattern. A `diagnosticCode` is not an identity:
because `UPPER_SNAKE` folds case, two constraints on distinct identities may
carry one code across records (`Status.id` and `status.id` under `min` both
give `STATUS_ID_MIN`), and only FR-093's per-record duplicate check
(`DUPLICATE_CONSTRAINT`) refuses a repeated code.

Three cases partition the ways two nodes can claim one name or one identity,
and they are checked in this order:

- (a) **Equal names, before minting.** Two documents with equal verbatim
  `displayName`, or a `displayName` equal to a kernel scalar the bundle uses,
  are refused as `DUPLICATE_TYPE_NAME` at the later document, before any
  identity of either is minted. (The TypeSpec compiler refuses duplicate
  declarations itself, so the TypeSpec frontend never reaches this case.)
- (b) **Distinct names, one slug.** Two distinct slugged names whose slugs
  coincide (two enumeration rows `a_b` and `a__b`) are refused as
  `UNSLUGGABLE_NAME` at the later declaration, FR-053's rule, which the
  spec-bundle frontend adopts. Two distinct member names never reach this
  case, because each is its segment verbatim (`created_at` and `created__at`
  mint two identities).
- (c) **Any other two nodes minting one identity** — a minted alias beside an
  author-named type (`NoteRevision` beside `Note.revision`), a field beside
  an operation parameter of the same owner — are refused as
  `DUPLICATE_IDENTITY` (an `error`, blocking) at the later node, naming both
  identities and carrying the earlier locus as a related locus; the frontend
  never emits a colliding identity.

"Later" is by this order: a kernel definition ranks before every authored
declaration; authored declarations rank by source path relative to the
package root (the bundle root, for a spec bundle), then start line, then
start column. Distinct names with distinct slugs — `Status` and `status` —
are distinct identities, not a collision under any case.

Code namespaces are frontend-owned: the spec-bundle frontend raises every
case under `agent-ix.extraction-frontend.*`; on the TypeSpec side case (b) is
the compiler's `agent-ix.compiler.UNSLUGGABLE_NAME` and case (c) is refused by
the reader as `agent-ix.semantic-ir.DUPLICATE_IDENTITY`. Two known deviations
of the TypeSpec frontend from this section — `identity.mjs` drops an empty
part instead of raising `UNSLUGGABLE_NAME`, and `lower.mjs` leaves case (c)
to the reader instead of refusing it before emission — are
filament-core-data#94.

### Contract 2.0.0 (issues #93, #146 and #172)

Contract `2.0.0` carries model members and construct kinds declared as module
data ([ADR-0011](adr/0011-domain-packages-construct-kinds-are-module-data.md)),
beside the structural model [Structural model detail (issue #34)](#structural-model-detail-issue-34)
states.

**Unconstrained value.** The scalar `any` is an unconstrained JSON value:
number, string, boolean, null, array or object. It is never a zero-field
record, whose meaning is *any JSON object*.

**Presence.** `Field.presence` is authored and independent of
`multiplicity`; neither is derived from the other, and `2.0.0` enforces no
cross-field agreement between them (FR-106); fcd#179 deleted
`PRESENCE_MULTIPLICITY_MISMATCH` along with the `1.0.0`/`1.1.0` contracts it
checked. Because the schema requires `multiplicity`, `presence`, and `nullable` on
every field, normalization carries them as authored rather than deriving or
filling in a default.

**Relationships.** A `relationship` names `category` (one of `structural`,
`behavioral`, `dataflow`, `dependency`, `realization`, `governance`,
`traceability`), `composite`, `direction` (one of `source-to-target`,
`target-to-source`, `bidirectional`, `undirected`; lowering always emits
`source-to-target`), a `sourceEnd` and a `targetEnd`, and `origin` — never a
flat `verb`, `target` or `multiplicity` (fcd#199/#200). Each end carries
`multiplicity` and the `type` it names, and a `role`: the source end's `role`
is the edge vocabulary verb as authored and is always present; the target
end's is the registry's declared `inverse` for that verb, present exactly
when the registry declares one, absent when it declares none. `composite` is
`true` exactly when the verb's registry `inverse` is `part_of`.

The "an `inverse` is declared for the verb if and only if the target end
carries a `role`" biconditional is a frontend obligation: a frontend holds
the registry that names the verb's `inverse` (or its absence) and is the only
party positioned to check the other half. A reader has no registry, so it
enforces only that `role` is present on the source end and, where present, is
a non-empty string on either end (FR-094 of fcd#199/#200's review, R4-READER);
it enforces nothing about whether a *particular* target `role` agrees with
any verb's registered `inverse`, and that silence is not a relaxation for a
frontend to skip its own half of the check.

**Model members.**

| Member | Node | Meaning | Reader codes |
|---|---|---|---|
| `supertypes` | type | The types this type specializes, of the same kind; the graph is acyclic | `UNRESOLVED_CONSTRUCT_REF`, `CONSTRUCT_TARGET_KIND`, `SUPERTYPE_CYCLE` |
| `abstract` | type | The type has no direct instances | — |
| `subsets` | field | Fields of the owning type or a supertype whose values include this field's values | `UNRESOLVED_FEATURE_REF` |
| `redefines` | field, operation | The supertype field or operation this member narrows; its multiplicity lies within the redefined bounds (for an operation, its return multiplicity) | `UNRESOLVED_FEATURE_REF`, `INVALID_REDEFINITION` |
| `textProfile` | field, type | The text profile a text field or a text value type binds: `unicode-scalars`, `nfc`, `nfd`, `nfkc`, `nfkd` or `binary-utf8`; a type carries it only as a scalar of `string` | `SCHEMA_VIOLATION` |
| `decimal` | field (including a parameter), operation `returns`, any type definition | The decimal policy `{precision, scale}` (`1 <= precision <= 38`, `0 <= scale <= precision`) governing a `decimal` subject; exactly one node on each resolution walk carries it (FR-144) | `SCHEMA_VIOLATION`, `DECIMAL_POLICY_MISSING`, `DECIMAL_POLICY_CONFLICT` |
| `frame` | operation | Declaration references the operation `modifies` (a field or relationship), `creates` or `deletes` (an object type or process); never an access path. Resolution ranges over every such declaration the whole document carries, never only the operation's own type or its supertypes (FSpec FR-340, FR-013). FSpec #101 and #106 leave the frame's body encoding and grant-range semantics open | `UNRESOLVED_FRAME_PATH` |
| `pre`, `post` items | operation | A `pre` or `post` item is a clause id or an inline clause `{language, text}` | `DANGLING_CLAUSE_REF` for an id item |
| `populations` | document | Named instance extents, bound by `kind` (`{module, name}`); a flat set of unique member type references; one `extent` (`closed` or `open`) for the whole population; an optional Boolean `symmetric`, absent meaning false | `UNRESOLVED_TYPE_REF` |

Clauses are Filament: a clause `language` is `ocl`, `sysml`, `fretish`, `filament`
or a registered `namespace:name`. No reader translates a clause between
languages, and an unsupported meaning is refused, never approximated.
The bare language `quire` is removed with no alias or acceptance period;
`fsl`, `Filament`, `QUIRE`, an empty language and other unknown bare values
are invalid as well. Schema admission refuses them for both a type's clauses
and inline operation clauses. Other admitted languages remain unchecked.

**Construct kinds.** A type's `kind` is one of the eight core kinds (`scalar`,
`record`, `enum`, `union`, `alias`, `sequence`, `map`, `reference`) or a module
construct kind `{module, name}`. The module owns the kind's declaration; the
contract owns only the vocabulary the declaration is written in, published as
`schema/semantic/v2/construct-vocabulary.json`.

| Vocabulary | Names |
|---|---|
| Identities | `identified`, `value`, `none` |
| Shapes | `record`, `enumeration`, `interface`, `state_machine`, `sequence`, `namespace` |
| Presences | `required`, `optional`, `forbidden` |
| Members, default `optional` | `fields`, `variants`, `relationships`, `operations`, `clauses`, `supertypes`, `abstract` |
| Members, default `forbidden` | `identityFields`, `owner`, `members`, `occurrenceField`, `states`, `transitions`, `steps`, `persists`, `vocabulary`, `direction`, `interfaceType`, `multiplicity`, `declaredType`, `flowDirection`, `sourceEnd`, `targetEnd`, `sourceElement`, `targetElement`, `featureOrder` |
| Reference members | `owner`, `members`, `persists`, `interfaceType`, `declaredType`, `sourceElement`, `targetElement` name types; `sourceEnd` and `targetEnd` name one in `type`; `transitions` name them in `emits`; `steps` in `consumes` and `emits` |

A declaration carries a required `identity`, `shape`, `members` (a presence per
member; an unlisted member takes its default) and `meaning`, and an optional
`references` and `rules`. `references` maps a reference member to the unique,
non-empty roles it admits, each spelled `<module short name>:<role>`; `*` is
not a role, and a module frontend admits only a role some loaded object type
carries. `rules` is a unique list of rules, each requiring one member
presence of the declaration. `meaning` is an id owned by FSpec, retained
verbatim; its recognized population meaning permits the unused declaration
exception stated below.

| Rule | Requires | The reader or frontend refuses |
|---|---|---|
| `identity_field_required` | `identityFields` required | An empty `identityFields` |
| `identity_field_forbidden` | `identityFields` forbidden | Any `identityFields` |
| `min_clauses` | `clauses` required | No clause |
| `occurrence_field_required` | `occurrenceField` required | No occurrence field |
| `no_fields` | `fields` forbidden | Any field |
| `no_operations` | `operations` forbidden | Any operation |
| `min_operations` | `operations` required | No operation |
| `single_owner` | `owner` required | No admitted owner, or more than one |
| `exclusive_membership` | `members` required | A type named by the members of two types selecting the rule |
| `members_not_namespace` | `members` required | A member whose construct's shape is `namespace` |

A document using a module construct kind carries a `constructs` table with
one entry per kind used by a type or population: `kind`, `moduleVersion`,
and the `construct` declaration. An unused declaration
carrying the recognized meaning `filament.meaning.model.population/v1` is admitted
and preserved, independently of its kind name, for a package that declares a population
construct before any type uses it. Every other unused kind is refused. Every declaration is checked
against the same core vocabulary and declaration requirements regardless of
use. A type or population whose `kind` names no `constructs` entry is refused with
`SCHEMA_VIOLATION` at its `kind`; a kind declared twice is refused at the later entry's `kind`, and a kind no type or population is of, other than one carrying the population meaning, at its first entry's `kind`; a declaration outside the vocabulary or its declaration requirements is refused at the
failing member of the declaration. The Rust IR reader and the independent oracle
apply all of these rules, and apply these checks before
cross-field semantic rules; construct identity axes do not declare semantic
identities. A member whose presence is `forbidden` is refused, and a
`required` member must be present.
A type with the `rational` scalar is admitted only when its construct has the meaning
`filament.meaning.model.value-type/v1`; on any other meaning the scalar, and a type-level `unit`, are
refused at the `scalar` and at the `unit`.

The business module declares ten construct kinds; `population` declares none.

| `kind` | Identity × shape | Admitted references | Rules |
|---|---|---|---|
| `domain` | `none` × `namespace` | — | `no_fields`, `no_operations`, `exclusive_membership`, `members_not_namespace` |
| `entity` | `identified` × `record` | — | `identity_field_required` |
| `value_object` | `value` × `record` | — | `identity_field_forbidden` |
| `aggregate_root` | `identified` × `record` | `members`: `aggregate-member` | `identity_field_required`, `min_clauses` |
| `nested_entity` | `identified` × `record` | `owner`: `composite-owner` | `identity_field_required`, `single_owner` |
| `repository` | `none` × `interface` | `persists`: `persistable` | `no_fields`, `min_operations` |
| `event` | `none` × `record` | — | `identity_field_forbidden`, `occurrence_field_required` |
| `state_machine` | `none` × `state_machine` | `transitions`: `event-like` | `min_operations` |
| `process` | `identified` × `sequence` | `steps`: `event-like` | `identity_field_required` |
| `enumeration` | `none` × `enumeration` | — | — |

A port's `direction` is `in`, `out` or `inout`; a connection's
`flowDirection` is `source-to-target`, `target-to-source` or `bidirectional`,
and each of its ends carries a `type` and an optional `multiplicity`.
`featureOrder` lists the identities of the type's own fields and operations in
authored order: an entry naming no single own field or operation raises
`UNRESOLVED_CONSTRUCT_REF`, and a field or operation it omits raises
`INCOMPLETE_FEATURE_ORDER`. A backend that renders no feature order ignores it.

A construct declaration of the shape `tuple` declares `positions` `required`:
a tuple value type is an owner-nested type `ix://<package identity>/<Name>`
whose `positions` are an ordered, non-empty list of `{ identity, typeRef,
origin }`, the position at index `i` having the identity
`<tuple identity>/p<i>` and the admitted value type `typeRef`. A tuple that carries a member it never has, or whose identity is not owner-nested, raises
`INVALID_TUPLE`; a position out of order or with a gap
raises `INVALID_TUPLE_POSITION`; a position typed `ix://filament/native/Clock`
is admitted as a clock position; a position type
naming no declared type raises `UNRESOLVED_POSITION_TYPE`. Positions keep their
authored order in the normalized form. A variant's
`payloadType` is the single typed payload of that case and a variant without
one stays nullary. A generation backend that renders no tuple is refused by the
seam with `UNSUPPORTED_CONSTRUCT_SHAPE`.

An option value type (FR-148, FSpec FR-154 "Option value types") is a type
definition of the core `kind` `option` with exactly one `inner`, a type
identity, denoting `Option<T>`. An option inner that names an option, a clock or a
non-value type raises `INVALID_OPTION_INNER`; an inner naming no declared type raises
`UNRESOLVED_OPTION_INNER`; an inner that is a native name outside the kernel library raises `INVALID_OPTION_INNER`, a well-formed `ix://filament/unit/<name>` is admitted, and a malformed unit reference raises `UNRESOLVED_TYPE_REF`; a field of option type with presence optional and
multiplicity `[1, 1]` raises `INVALID_OPTION_PRESENCE`. A missing or malformed
`inner`, or a member an option never carries, is `SCHEMA_VIOLATION`. No
generation backend renders an option, and the seam refuses it with
`UNSUPPORTED_CONSTRUCT_SHAPE`.

A native `Date` resolves to the semantic scalar `date`: a calendar day of the
years 0001 to 9999 written `YYYY-MM-DD`, with no time, offset or zone (FR-032).

A map type (FSpec FR-154 "Map types") is a type definition of the core `kind`
`map` that declares `keys`, a type identity, `values`, a type identity, and
`bound`, an object `{lower, upper}` of non-negative integers whose `upper` is
absent when the map has no maximum. A map written before `keys` and `bound`
carries neither and is unchanged; a map that declares one declares the other,
or it is a `SCHEMA_VIOLATION`, as is a `bound` that is not an object of a
`lower` and an optional `upper`, a member another kind declares, and `keys` or
`bound` on any kind but `map`. A `keys` naming no declared type raises
`UNRESOLVED_MAP_KEY`; a `keys` naming a declared alias whose chain ends at nothing or closes a cycle raises neither map-key code, because the alias `target` at fault reports. A `keys` that is no scalar key type raises
`INVALID_MAP_KEY`: the scalar key types are the native value types `Boolean`,
`Integer`, `Float32`, `Float64`, `Text`, `String`, `UUID`, `Timestamp`,
`Bytes`, `Duration` and `JsonObject`, a unit, a scalar type definition of
scalar `integer` or `string`, an enumeration, a union none of whose cases
carries a payload, and an alias whose `target` chain reaches one of those; a
clock, `Rational`, `Decimal`, `Date`, a record, tuple, option, sequence, map or
reference type, a union with a payload and a type that is no value type are
not. A `bound` whose `lower` is above its `upper`, or above `0` with no
`upper`, raises `INVALID_MAP_BOUND`. No generation backend renders a map key
other than a string.

A broken construct reference raises `UNRESOLVED_CONSTRUCT_REF` or
`CONSTRUCT_TARGET_KIND`; a wrong occurrence field raises
`INVALID_OCCURRENCE_FIELD`; a guard naming no clause raises
`DANGLING_CLAUSE_REF`; a type named by two exclusive memberships raises
`MULTIPLE_DOMAIN_MEMBERSHIP`. `CONSTRUCT_TARGET_KIND` covers a reference to a
type carrying none of the admitted roles, a supertype of another kind, and a
namespace member under `members_not_namespace`. An occurrence field resolves,
through aliases, to scalar `datetime`. A backend dispatches a construct on its
shape and identity, renders its name from `kind.name`, and never renders a
construct it cannot represent as a record.

## Packages and canonical documents

A package identity is opaque `owner/name/path`, independent of registry URL or
checkout path. The owner and every name-path segment start with a lowercase
ASCII letter or digit and contain only lowercase ASCII letters, digits, `.`,
`_`, or `-`; the name path has one or more nonempty segments. The existing
`owner/name` form remains valid. Imports name compatible versions and required
exports or capabilities. Exports refer to stable semantic identities; profiles
select public exports, targets, mappings, options, and compatibility posture
without mutating definitions.

Resolution binds the complete dependency graph to exact versions, source
identities, and dependencies. Package cycles are rejected with every locus.
Recursive type graphs are preserved and are not package cycles. The compiler
does not mint a second package lock or digest-keyed staleness check.

A normalized Semantic IR document carries
`canonicalization: {"algorithm":"rfc8785-v1"}`.
`rfc8785-v1` is RFC 8785 JSON Canonicalization Scheme: object member names use
RFC 8785 UTF-16 code-unit ordering, numbers and strings use RFC 8785 spelling,
and arrays retain their supplied order. The descriptor has no `digest` member;
normalized documents carrying one are refused. Producers and consumers compare
normalized bytes directly; no document digest sidecar is emitted.

## Mappings and profiles

Exports, targets, mappings, and profile options are independent selections.
Profiles declare authority, edit direction, round-trip level, unknown behavior,
allowed omissions, enrichment, and materialization lifetime. Preservation is
one of byte-lossless, structure-lossless, semantic-lossless, declared-lossy, or
one-way.

Transformation variants have distinct obligations:

- codecs define encoding/decoding behavior;
- lenses define get-put, put-get, and put-put laws plus conflict policy;
- projections and extractions define selected loci and declared omissions;
- renderings define presentation without claiming semantic authority;
- aggregations define grouping, window, ordering, late-data, and aggregate semantics;
- enrichments name external sources and preserve them in provenance;
- materializations name lifetime and external writes.

Every transform declares purity, determinism, reads, writes, failure states, and
retry idempotency. Pure transforms have no external effects. Declared loss lists
every omitted identity; undeclared loss fails.

## Representation profiles

The representation fixture catalog records required mapping fields, best-fit
uses, explicit non-uses, and compatibility methods. Markdown maps frontmatter,
headings, prose, tables, lists, fenced blocks, relationships, and extraction
loci, and distinguishes byte, structural, and semantic round trips. JSON names
media type, schema, discriminator, canonicalization, and unknown policy.

PostgreSQL profiles describe logical mapping and provenance only; physical DDL,
indexes, transactions, and migrations remain consumer-owned. Protobuf profiles
use explicit numbers and permanent reservations—declaration order assigns
nothing. Avro is explicitly a compatibility bridge. Arrow/Parquet declare order,
types, nullability, metadata, partitioning, and loss. CSV/TSV require an external
schema and forbid implicit type inference.

Protobuf, Arrow, and Parquet are presently unselected in the fixture catalog
because no accepted consuming boundary supplies their performance and
compatibility gate. Describing a format does not select it.

## Compiler and generated targets

The compiler request contains the complete IR, selected profile,
mappings, backend identity/version/features/options, and a relative output root.
The output manifest reconciles every emitted file to its media type and
semantic identities. Invalid, unsupported, or unavailable results emit zero
files and at least one diagnostic.

All adapters and backends share diagnostics with a stable namespaced code,
severity, message, owner, source locus, causal chain, related loci, and blocking
disposition. Unsupported features fail or use an explicitly approved lossy
target. They never degrade to `any`, generic maps, or empty models.

### Semantic IR diagnostic severity and locus

The [conformance diagnostic code register](../../conformance/diagnostic-codes.json)
defines the severity of every code it registers. A reader emits the registered
severity for that code and sets `blocking` to `true` exactly when the severity
is `error`. Each registered code currently has severity `error`.

To locate a diagnostic, take the addressed node's `origin.source`, then the
nearest ancestor's valid `origin.source`. If neither yields a locus, use the
nearest enclosing clause's `sourceSpan`, including the addressed node when it
is a clause. Each candidate must satisfy the full
[`sourceLocus` schema](../../schema/semantic/v2/common.schema.json),
including its relative path and position rules. Skip an invalid candidate.
Copy the first valid candidate verbatim. Omit `locus` when none is valid.

### Schema-violation sites

A bundle that fails
[`input-bundle.schema.json`](../../conformance/schema/input-bundle.schema.json)
and the published schemas it composes through `$ref` is refused with one
`SCHEMA_VIOLATION` per site. The sites depend on the schemas and the bundle
alone, never on how a validator lays out its errors.

Evaluating a schema on a value at location L yields a set of failure locations,
empty exactly when the value satisfies the schema.

- A `false` schema yields L.
- Each failing `type`, `const`, `enum`, `minimum`, `maximum`, `minLength`,
  `maxLength`, `pattern`, `format`, `minItems`, `maxItems`, `uniqueItems`,
  `required`, `dependentRequired`, `additionalProperties: false` or
  `propertyNames` yields L. The published schemas use no keyword outside this
  list and the applicators below; a schema version that adds one extends this
  rule.
- `$ref`, `allOf` and the `then` or `else` that `if` selects yield their
  subschemas' sets at L. `if` itself yields nothing: a value that fails the `if`
  subschema selects `else`, and a missing `else` selects nothing.
- `properties`, `items` and a schema-valued `additionalProperties` yield the
  set of each member or element at its own location.
- A failing `not` yields L.
- A failing `anyOf` or `oneOf` yields L when two or more `oneOf` branches hold.
  Otherwise a branch is *selected* when none of its discriminating assertions
  fails. A discriminating assertion is a `type`, `const`, `enum` or `required`
  on the value, a `const` or `enum` on a member that is present, or a nested
  `anyOf` or `oneOf`, which counts as one assertion and fails when every one of
  its branches has a failing discriminating assertion. Only assertions reached
  from the branch through `$ref` and `allOf` count, and a member's own
  subschema is followed through `$ref` and `allOf` in the same way. The
  combinator yields the selected branch's set when exactly one branch is
  selected, and L otherwise.
- `format: date-time` is an assertion by the RFC 3339 section 5.6 `date-time`
  grammar: a valid calendar date and time, a numeric offset or `Z`, and a leap
  second only at 23:59:60 UTC. The date and time are separated by `T` and the
  offset is `Z` or `+hh:mm` or `-hh:mm` with its colon; the letters `T` and `Z`
  may be lower case, as RFC 3339 section 5.6 allows. An `integer` is a number with a zero fractional
  part. A `pattern` is an ECMA-262 regular expression with the `u` flag, searched
  in the string, where `$` matches only at the end of the input.

The sites are the set the bundle schema yields at the empty location, less every
location that is a strict prefix of another in it, in code-unit order. A failure
is not reported where a failure below it is, so one violation under a
combinator, conditional or `$ref` is reported once, at the deepest failing
location, and an independent violation at a shallower location can be hidden.

The schema-violation sites decide a refused bundle alone. The rules that also
raise `SCHEMA_VIOLATION` and that JSON Schema cannot express (construct
declaration obligations, a counter of 2^53 or more, the rational
value-type rules and the package graph `order` rows) apply only to a bundle that
has no schema-violation site.

The package graph `order` rows are the root package named by exactly one entry of
`packages` (refused at `rootPackage`), `packages` increasing by `identity` and
each `imports` and `exports` list increasing, in code-unit order (refused at the
entry out of place).

Rust exposes native structs, enums, newtypes, unions, Serde behavior, and
framework-neutral validation. TypeScript pairs static types with runtime
validation from the same normalized IR. Python uses qualified generation for Pydantic v2
and standard dataclasses through a governed schema adapter; authored decorators
or custom `@` tags are not a schema language. Generated semantic packages
exclude UI, ORM, SQLAlchemy, Tauri, network clients, database migrations, and
application services.

Upstream generators are qualified first. Any retained Agent IX custom compiler
or code generator is a separately versioned reusable product licensed
AGPL-3.0-or-later, with its own conformance, release, ownership, security, and
incident gates. No such implementation is part of issue #9.

## Compatibility

Reports classify patch, additive, conditional, breaking, unknown, and invalid
changes across semantic, profile, mapping, representation, and generated-target
surfaces. Cross-target disagreement produces the most restrictive result and
names the disagreement. Unknown or stale consumers remain visible and prevent a
compatible promotion.

Required additions, removals, incompatible meaning/type changes, stable identity
changes, and unknown-policy tightening are breaking. Optional additions are
additive only when every target and known consumer preserves, ignores, or
surfaces them as declared. A relationship added to an existing type is
conditional in every case, because an existing consumer of the type sees a
member it may not preserve. A change to clause text is unclassifiable and is
reported unknown.
Open/closed enum behavior is consumer policy, not a language default. Authority, edit direction, preservation, loss, provenance,
and lifetime changes may break an unchanged structural schema. Reuse of a
reserved Protobuf name or number is breaking and invalid.

For an added optional payload field, `unknownExtensions` says how a consumer
handles extensions. It supplies no evidence about payload acceptance. A
field-scoped target result showing that a consumer rejects the added field
makes the change breaking. Without payload evidence, the change is conditional
with current consumer evidence and unknown when consumer evidence is unknown.
An additive claim requires positive payload evidence for every affected target
and known consumer.

Changing a record's unknown-member policy to `reject` is breaking. Other
changes between these policies are conditional because they can change
preservation or reporting without removing accepted input.

A constraint change is breaking when a value admitted before the change is
refused afterward. Compare effective bounds together, including inherited
constraints, before attributing a refusal to a changed operand. An unchanged
supported interval preserves its accepted values. If a predicate prevents
establishing whether the change removes a value, the disposition is conditional.
A reference move through aliases is a patch when the terminal type and its
accumulated constraints, decimal policy, and unit are equal. A move to a
different constraint set follows the demonstrated domain change.

## Dynamic and legacy consumers

Dynamic validation and finite generated exports share package, type, field,
profile and mapping identities. Static consumers declare whether
unknown modules and extensions are preserved, rejected, or surfaced.

The Avro bridge and the legacy manifest profile are compatibility
controls. Missing versions, imports, adapters, contradictory identities, and
unknown required capabilities fail with diagnostics and no empty-model success.
Quire retains document parsing/rendering; Quoin retains registry and install
policy; modules retain their domain contracts; the compiler compiles; consumers
retain application and persistence policy.

## Safety and reproducibility

Locked validation and future compilation are offline and deterministic. Paths,
timestamps, hostnames, locale, and map ordering are normalized or excluded.
Schemas, metadata, mappings, examples, options, names, and references are
untrusted. Implementations must prevent code execution, undeclared network
access, path/symlink escape, and writes outside a fresh output root.

### Resource limits

Callers declare finite limits for input bytes, collection sizes, and diagnostic
volume. A limit that stops validation leaves admissibility undecided. A limit
that only shortens a diagnostic report preserves the verdict reached from the
full list. Report the limit at the boundary that enforced it and attach a
source locus when that boundary can identify one.

| Bound | Reporting boundary |
|---|---|
| Input bytes | The Rust JSON parser returns `JsonErrorKind::InputBytes` with its configured limit. The Node compiler input host reports `agent-ix.compiler.LIMIT_MAX_INPUT_BYTES`. |
| JSON nesting | The Node compiler's reader measures nesting through JSON objects and arrays from the document root. Its default `maxDepth` is 128 and excess nesting reports `agent-ix.compiler.LIMIT_MAX_DEPTH`. The same compiler limit applies to canonicalisation and nested diagnostic causes. |
| Node count or collection size | The Node compiler reports `agent-ix.compiler.LIMIT_MAX_NODES` or `agent-ix.compiler.LIMIT_MAX_COLLECTION_ITEMS`. The shared TypeScript and JSON Schema admissibility reader returns `unavailable` with its exceeded limit. The generation caller reports the corresponding compiler diagnostic and produces zero files. |
| Diagnostic volume | The Node compiler reports `agent-ix.compiler.DIAGNOSTIC_LIMIT_REACHED`. The TypeScript and JSON Schema admission path retains the verdict and reports how many diagnostics were omitted. Its generation caller appends the same advisory to the output report. |

These are caller-side outcomes. The Semantic IR diagnostic register continues
to name semantic rules, including the declared graph-depth rule below. The
conformance adapter reports an unavailable comparison when validation stops
or the diagnostic list is incomplete.

For configured resource budgets, apply the reporting rule for each bound. Graph depth,
reference expansion, collection sizes, input bytes, and diagnostic volume must
have declared finite limits and terminate with source-located diagnostics.

### Graph expansion and conformance

The conformance configuration is `depthLimit: 256` in
[`conformance/corpus.json`](../../conformance/corpus.json). An acyclic alias
chain of 256 links resolves. A longer chain reports
`agent-ix.semantic-ir.DEPTH_LIMIT_EXCEEDED` at the exceeding alias's target.
The oracle also uses that budget for composite and package graph expansion.
The Rust corpus adapter passes the manifest value as `RuleLimits.alias_depth`.
The `typescript-backend` adapter passes the manifest value as its alias-depth
bound, as the Rust corpus adapter does. The Rust reader's standalone defaults impose no nesting or
alias-depth limit. It uses an iterative walk and applies each bound its
caller supplies.

The Node compiler's structural nesting budget bounds a different traversal.
The `compiler-frontend` adapter passes the manifest value as its alias-depth
bound, as the Rust corpus adapter does.

The normal `generate` CLI supplies 128 as its default request `maxDepth`.
The native generation targets decide admission with the Rust IR reader, which
applies no alias-depth limit to a generation request; `maxDepth` bounds the
nesting of the input document. The Rust/Serde generator instead counts structural nesting and
does not report a limit of its own: the seam refuses a request limit with `agent-ix.compiler.LIMIT_MAX_*`. The Python
generation route receives its input through the compiler boundary.

## Promotion boundary

Issue #9 may change requirements, these contract schemas, examples, fixtures,
tests, reviews, and plans. It may not implement a production compiler, publish
or enforce a package, change a catalog pin, migrate a database, alter a consumer,
rewrite Quoin manifests, change current Avro/generated bindings, or retire a
legacy path. Those actions remain separately ticketed and gated.

The structural-source decision is recorded: the owner selected TypeSpec on
[issue #4](https://github.com/agent-ix/filament-core-data/issues/4)
(2026-09-03, ADR-0005). This document remains provisional only for its IR field
set, until that set is frozen under
[FR-135](../../spec/functional/FR-135-freeze-the-first-contract-major.md), and
must not trigger downstream adoption on its own.

### Semantic IR package revisions

The IR's `source.version` and `package.version` admit SemVer or a canonical
non-negative integer string (`0` or `[1-9][0-9]*`). Readers and normalization
retain the authored string, including `1`; a revision is not a numeric scalar
value and is not converted. JSON numbers, signs, leading zeros on integers,
fractional revision strings and whitespace are refused at the version member.
Other version fields retain their existing contracts. See FR-050-AC-16 and
FR-142-AC-15 for the unused-population reader boundary: an unused population declaration is
retained by its recognized `filament.meaning.model.population/v1` meaning, and
`Instant` continues to resolve to native `Timestamp`, whose
semantic scalar is `datetime`.
