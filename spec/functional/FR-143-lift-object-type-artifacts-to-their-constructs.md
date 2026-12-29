---
id: FR-143
title: "Lift object-type artifacts to their constructs"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-015"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-142"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-093"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-095"
    type: "depends_on"
---
# FR-143: Lift object-type artifacts to their constructs

## Description

This requirement answers the extraction-frontend part of
[filament-core-data#146](https://github.com/agent-ix/filament-core-data/issues/146)
and of [#93](https://github.com/agent-ix/filament-core-data/issues/93).

The extraction frontend SHALL lift an artifact whose object type declares a
construct to the FR-142 construct kind `{module, name}` of that object type,
emit a `2.0.0` document whose `constructs` table carries each used kind's
declaration, and mint every node identity of the artifact from its artifact
id. An artifact of an object type declaring no construct lifts to a `record`.
The frontend decides every construct from the declaration alone and names no
construct kind in its source.

The frontend reads a declaration through one seam,
`CompiledArchetype::construct()`, which returns the object type's `construct`
declaration raw as the engine loaded it; nothing else reads the key.

## Inputs

- A spec bundle read through FR-091, each artifact carrying `id`, `title` and `object`
- Each loaded module's `semantic.package`, `version`, and each object type's `roles` and `construct` declaration, whose shape is the module manifest's `ConstructDeclaration` (filament-core-service FR-035)
- The quire-rs extraction of each artifact's fields, clauses and operations
- The quire-rs FR-075 `model` extraction of each artifact: `States`, `Transitions`, `Workflow` steps and `Ubiquitous Language` tables, read where the object type's `body_extraction` declares them (FR-091 hands the engine that declaration with `SemanticContext::with_body_extraction`)
- The quire-rs FR-076 `relations` extraction and `availability.relations` of each artifact
- The artifact's frontmatter edges, lowered by FR-094

## Outputs

- One construct per object-type artifact, or an `ARTIFACT_NOT_LOWERED` refusal naming the broken rule
- One `constructs` entry per construct kind a type uses: `kind`, `moduleVersion`, and the declaration, its roles qualified `<module short name>:<role>`
- A blocking refusal naming the module and the object type for each declaration the frontend cannot read

## Behavior

### Identity

- The frontend SHALL set a type definition's `identity` to `ix://<org>/<name>/<artifact id>` (the id verbatim, FR-095, minting no slot segment of its own) and its `displayName` to the artifact's declared name: its `name`, else its `title`.
- The frontend SHALL use the artifact id as the `<Name>` part of every field, alias, constraint, relationship, operation, variant, clause, state, transition and step identity of the artifact (FR-095); a field and an operation nest under the type identity as `<Name>/<field>` and `<Name>/<operation>`, and an operation parameter one level deeper as `<Name>/<operation>/<param>`.
- Renaming an artifact's declared name SHALL change only the type's `displayName`, its aliases' `displayName`, and constraint `diagnosticCode` values.

### Declarations

- The frontend SHALL check each object type's declaration against the module manifest's `ConstructDeclaration` shape (required `identity`, `shape`, `members` and `meaning`; `references` of unique, non-empty roles other than `*`; unique `rules`), against the core vocabulary of FR-142 (member, reference member and rule names, and the member presence each selected rule requires), and against the roles the loaded modules declare.
- The frontend SHALL refuse a declaration failing any check with one blocking diagnostic naming the module, the object type and the defect, and SHALL lower no artifact of that object type.
- The frontend SHALL qualify each referenced role as the IR role spelling `<module short name>:<role>`.

### Construct members

- For a record-shaped declaration whose meaning is `filament.meaning.model.value-type/v1`, the frontend SHALL obtain its native binding from the module's `native_type` and `constraint` table-row locators using Quire's located extraction and locator assertions. Both cells SHALL come from the same single row of the only table in the section the binding locators name. The document SHALL have exactly one section matching that heading under Quire's section matching rules. The construct's module kind, artifact identity and display name are retained.
- `Boolean | none` and `Integer | none` SHALL lower to `target` `ix://filament/native/Boolean` and `ix://filament/native/Integer`, respectively. `Int | [lo,hi]` SHALL lower to `scalar: integer` with self-targeting `min` and `max` constraints and no `target`, as read by FSL FR-056. The operands SHALL be the exact canonical signed decimal strings in the FR-144 signed 128-bit interval and each constraint's origin SHALL name the binding row. A bound outside that interval SHALL be refused at the binding row. FSL owns interpretation of the bound order. Constraint identities use FR-095 type constraint identities.
- A missing, repeated or invalid binding, or a binding the frontend cannot represent, SHALL raise one blocking `ARTIFACT_NOT_LOWERED` and emit no type for that artifact.
- `Rational | [lo,hi;dmin,dmax]` SHALL lower to `scalar: rational` with `minNumerator`, `maxNumerator`, `minDenominator` and `maxDenominator` constraints. The frontend SHALL carry the operands as exact canonical signed 64-bit decimal strings, with signed numerator bounds and unsigned denominator bounds in the authored row. FSL FR-505 owns the order and positivity of those bounds.
- `Text | [min,max;profile]` SHALL lower to `scalar: string` with `minLength` and `maxLength` as nonnegative JSON integers and `format` with `operands.name` `text-profile:<profile>`. Authored bounds SHALL be canonical unsigned decimal integers in the FR-144 counter range. The frontend SHALL apply the FSL model intake ceiling of 1,048,576 to `maxLength`. It SHALL preserve a representable `minLength` above that ceiling so FSL FR-056 can diagnose a reversed pair. The supported profiles are `unicode-scalars`, `nfc`, `nfd`, `nfkc`, `nfkd` and `binary-utf8`. FSL FR-056 owns the order and profile semantics.
- These Rational and Text constraints SHALL target the value type itself, use FR-095 type constraint identities and name the binding row in each origin. `Float32` and `Float64` with `none` or `[exact]` SHALL lower to `ix://filament/native/Float32` and `ix://filament/native/Float64` targets respectively, which FSL FR-056 admits as strict exact native types. The frontend SHALL refuse out-of-range operands, unsupported Decimal bindings, and non-exact Float32 or Float64 binding modes at the binding row.
- The frontend SHALL fill each member its construct's declaration requires or admits, and no member the declaration forbids.
- The frontend SHALL set `identityFields` to the fields carrying the `identity-field` extension.
- The frontend SHALL set `members` of a record-shaped construct type definition to the targets of its composite relationships, and `members` of a namespace-shaped construct type definition to the targets of its `contains` edges.
- For a module selecting located relationships, namespace `members` and persistence `persists` SHALL come from the corresponding FR-094 projected rows, deduplicated in first-occurrence order. A namespace SHALL refuse a namespace target. A persistence interface SHALL refuse a target whose meaning is other than object type. The frontend SHALL check the destination's declared role constraint when it assigns either identity. Navigable composite rows alone SHALL contribute an aggregate member or owner. The frontmatter artifact graph SHALL supply no aggregate member or owner. Population membership SHALL continue to come from the Population model.
- The frontend SHALL retain the resolved target identity and authored span of each located row routed outside `relationships` through the refusal fixed point. If a later rule refuses that target, the frontend SHALL refuse the owning artifact at the referring row. These rows SHALL contribute no composite owner.
- The frontend SHALL set `owner` to the one type of the bundle whose composite relationship targets the artifact and which carries a role the `owner` reference admits.
- The frontend SHALL set `occurrenceField` to the artifact's one field resolving to the `Timestamp` kernel scalar.
- The frontend SHALL set `persists` to the targets of the artifact's `persists` edges.
- The frontend SHALL fill `states` and `transitions`, `steps` and `vocabulary` from the engine's `model` extraction of the artifact, in table row order, and SHALL NOT re-parse any diagram, table or prose.
- The engine represents an empty vocabulary `Description` cell by an absent `TermDecl.doc`; the frontend SHALL carry that authored empty cell as `doc: ""` in the IR's required string member, preserving a non-empty description byte for byte.
- The frontend SHALL lower an artifact whose construct's shape is `enumeration` through its `Values` table.
- The frontend SHALL lower a construct whose meaning is `filament.meaning.model.population/v1` to one document-level `populations` entry from the engine's typed population declaration (FR-141). The entry SHALL retain the artifact identity and display name, use the module-declared construct kind, and carry the single authored `extent` with its source locus. It SHALL emit no type definition for the population artifact.
- A population has its own document-level members and extent. If its construct requires a type-definition member or selects a rule that requires one, then the frontend SHALL raise one blocking `ARTIFACT_NOT_LOWERED` naming the member or rule and emit no population entry.
- Each engine-extracted `Members` row SHALL resolve its `Type` through FR-092 to a type emitted in the same lift. The frontend SHALL sort those identities as a set. An unresolved member, a member that lowers to nothing or resolves to a native instead of a declared type, and a later row that resolves to the same type as an earlier row SHALL block the population at the offending member with no population entry emitted. Blocking semantic extraction findings also prevent the population entry.
- The frontend SHALL mint states, transitions and steps with the shared FR-095 identity rules. Transition identities use the declaring type and source row ordinal, including for repeated `from`, `to` and `trigger` triples.
- A transition's `from` and `to` SHALL be the identities of the states it names, its `trigger` the identity of the artifact's operation it names, and its `guard` the clause id it names.
- A transition's `emits` and a step's `consumes` and `emits` SHALL name artifacts of the bundle, carrying a role the reference admits, by artifact id, and SHALL lower to those artifacts' type identities.
- A term SHALL carry the `Ubiquitous Language` row's term and definition.
- The frontend SHALL lower the `JsonObject` type token to the kernel scalar `any` with no declared loss.
- The frontend SHALL raise the `required-collection-presence` declared loss for a `0..*` field, whose authored presence the source row does not carry.
- The frontend SHALL lower `supertypes` and `abstract` from the engine's FR-075 generalization declarations (`model.supertypes`, `model.abstract`) the same way for every construct shape, including `enumeration`, whose artifacts reach no other member of this section: a `specializes` edge to another object-typed artifact of the bundle mints `supertypes` as that artifact's type identity, and an authored `abstract: true` mints `abstract` as `true`.
- The frontend SHALL lower a systems `part` row's `owner` and `declaredType`, a `port` row's `owner`, `direction` and `interfaceType`, a `connection` row's `sourceEnd`, `targetEnd` and `flowDirection`, and an `allocation` row's `sourceElement` and `targetElement` from the engine's FR-075 systems-model extraction (`model.part`, `model.port`, `model.connection`, `model.allocation`) of the artifact's own declaration, and `multiplicity` from whichever of `part` or `port` the artifact declares.
- A systems reference member (a `part`'s or `port`'s `owner`, a `part`'s `declaredType`, a `port`'s `interfaceType`, a `connection` end, or an `allocation`'s `sourceElement`/`targetElement`) SHALL name a bundle-local artifact id, admitted by the same role check as every other artifact-id reference, and SHALL lower to that artifact's type identity; an allocation's `sourceElement` MAY instead name an operation of that artifact (FR-152's `<id>/<operation>` form, resolved against the referenced artifact's own declared operations before this frontend sees it), and SHALL then lower to that artifact's operation identity in place of its type identity. The frontend SHALL refuse a member naming an artifact of another package, an artifact the resolved role does not admit, or a form other than a plain artifact-id reference (or, for `sourceElement`, an artifact-id-and-operation reference), the same way as a member naming no artifact of the bundle at all.
- The frontend SHALL lower `featureOrder` from the engine's FR-075 `Features` table extraction (`model.featureOrder`) of the artifact's own declaration, one entry per row, each the field or operation identity of the artifact's own member the row names, in row order.
- The frontend SHALL refuse, with blocking `ARTIFACT_NOT_LOWERED` naming the declaration, an artifact whose `model` carries a transition `guardExpression` or whose extraction carries `operationExpressions`: the engine carries an inline expression opaquely beside the clause-id `guard` and the `pre`/`post` clause lists, no construct member lowers it, and lowering the rest would silently drop it.
- The frontend SHALL refuse, with blocking `ARTIFACT_NOT_LOWERED` naming the member, an artifact whose construct's declaration requires a member no rule of this specification gives the frontend a source for.
- The frontend SHALL refuse, the same way, naming the member, an artifact whose construct's declaration requires `supertypes`, `abstract`, `direction`, `interfaceType`, `multiplicity`, `declaredType`, `flowDirection`, `sourceEnd`, `targetEnd`, `sourceElement`, `targetElement` or `featureOrder`, and whose own declaration carries no source table for that member (no `specializes`/`abstract` declaration, no matching systems-model row, or no `Features` table).

### Declared rules at the artifact

- The frontend SHALL refuse, with blocking `ARTIFACT_NOT_LOWERED` (reason `other`) at the artifact head naming the rule, an artifact whose construct's declaration selects:
  - `identity_field_required` and which declares no identity field;
  - `identity_field_forbidden` and which declares an identity field;
  - `min_clauses` and which declares no clause;
  - `occurrence_field_required` and which does not declare exactly one `Timestamp` field;
  - `no_fields` and which declares a field;
  - `no_operations` and which declares an operation;
  - `min_operations` and which declares no operation;
  - `single_owner` and which has no admitted owner or more than one.
- The frontend SHALL refuse, the same way, an artifact that:
  - has a relationship whose target is an artifact of the bundle that lowers to nothing;
  - has a field with a link ([FR-093](./FR-093-lower-field-declarations-to-ir-fields.md)) whose target is an artifact of the bundle that lowers to nothing, reported at the row of the field;
  - has an unavailable `model` extraction;
  - declares a model feature its construct has no member for: a supertype, an `abstract` flag, Presence cells on a construct whose fields are not lifted, Subsets or Redefines cells, link cells on a construct whose fields are not lifted, Modifies, Creates or Deletes lines, a population or `Members` table, a `Values`, `States`, `Transitions`, `Workflow` or `Ubiquitous Language` table its declaration does not admit, a systems `part`, `port`, `connection` or `allocation` table, or a `Features` table; the engine's `stages`, `stageCapabilityBindings`, `dimension`, `terms` and `unit` model members have no lowering rule here and are refused by this same rule;
  - declares `## Relationships` rows without a supported located carrier, or declares rows the engine reports as unavailable. When the module selects the located carrier, the frontend SHALL lower admitted rows through the navigation or projection rules of FR-094 and SHALL report an unsupported row at its authored span;
  - has a transition whose trigger names no operation or whose guard names no clause of the artifact;
  - has a transition or step whose `emits` or `consumes` names no admitted artifact id of the bundle, names one artifact twice in one cell, or names an artifact that lowers to nothing.
- A refused artifact SHALL emit no type definition and no alias, and SHALL keep its own diagnostics.
- The frontend SHALL apply refusals to a fixed point before it emits any type, so that an owner lost to a refusal refuses the artifact it owns and no emitted `owner` or relationship names a refused artifact.
- The frontend SHALL NOT emit a construct with a declared rule approximated.

### State-field binding

- When Quire projects the `## State Field` section as `record.stateField`, the frontend SHALL resolve its one inline-code property identifier against the type's effective fields and emit the chosen field's IR identity in `stateField`. The frontend SHALL attach a refusal for an unknown, ambiguous or inadmissible field to the matching Quire `recordSources` span. The state-field admission rules are in [FR-141](./FR-141-carry-the-model-members-in-the-semantic-ir.md).
- When the module declares the property and Quire reports `semantic.record-key-no-block` for an empty `State Field` section, the frontend SHALL refuse the artifact with `ARTIFACT_NOT_LOWERED` at the reported heading span. A malformed section SHALL retain the blocking extraction finding at its authored span. When the section is absent the frontend SHALL omit `stateField`.
- The module's `stateField` record property SHALL admit an identifier and be optional. The production `agent-ix/spec-objects-business` module SHALL project this property through its existing `record-sections` mapping and sealed `StateMachine` record schema. Earlier releases without the property handle the section as prose. A public lift of a release that declares the property SHALL exercise the authored section, state enum, operations, states and transitions together.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-143-CON-1 | No type identity SHALL be minted from an artifact's declared name. | Correctness | Test |
| FR-143-CON-2 | Every emitted construct SHALL pass the FR-142 reader rules at lift time. | Integrity | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-143-AC-1 | The `business` fixture lifts to a `2.0.0` document holding one construct of each of its ten declared kinds, and the reader accepts it: `FR-001` and `PR_001` name their `id` field in `identityFields`, `AR_001`'s `members` are `FR-001` and `VO_001`, `NE_001`'s `owner` is `FR-001`, `EV_001`'s `occurrenceField` is its `placedAt` field, `RP_001` persists `FR-001`, and `DM_001`'s `members` are `AR_001`, `EN_001` and `FR-001`. | Test (TC-1751) |
| FR-143-AC-2 | Every type identity of the `business` fixture ends in its artifact id and every `displayName` is its declared name; renaming a declared name leaves every relationship byte-identical. | Test (TC-1752) |
| FR-143-AC-3 | Each rule of "Declared rules at the artifact" broken on one artifact yields one blocking `ARTIFACT_NOT_LOWERED` naming that rule, and no type of that artifact is emitted. | Test (TC-1753) |
| FR-143-AC-4 | A `nested_entity` no composite relationship targets, and one two owners target, are each refused naming the `single_owner` rule; when nested entity `NE_001` is refused and `NE_002` is owned only by `NE_001`, `NE_002` is refused too with its own declared loss kept, and no emitted `owner` or relationship names a refused artifact. | Test (TC-1754) |
| FR-143-AC-5 | The `business` fixture's `SM_001` lifts the states `draft`, `placed`, `shipped` and `cancelled` with transitions `draft`→`placed`, `placed`→`shipped` and `placed`→`cancelled`; `PR_001` lifts the steps `placed`, `picked` and `shipped` in order; and `DM_001` lifts a non-empty `vocabulary`, carrying an absent engine description as an empty `doc` string and a non-empty description unchanged. | Test (TC-1755) |
| FR-143-AC-6 | In the `business` fixture, each of these yields one blocking `ARTIFACT_NOT_LOWERED` naming the declaration and emits no type of that artifact: a transition emitting `EN_001`; a step consuming `EV_999`; a transition emitting `EV_001, EV_001`; an authored Subsets or Redefines cell; a `Modifies:` line; an aggregate root's `Members` table; a population's `Members` table on an object type without the population meaning; a transition to an undeclared state; an engine transition record whose trigger names no operation, and one whose guard names no clause; a transition emitting an event that lowers to nothing; each engine model member `stages`, `stageCapabilityBindings`, `dimension`, `terms` or `unit`; and `## Relationships` rows under a module declaring `relationships` without the located carrier; under a module not declaring it the same rows are the engine's blocking `semantic.feature-not-extractable`. | Test (TC-1785) |
| FR-143-AC-7 | The `business` fixture lifts to a document whose `constructs` table holds exactly one entry per used kind, each with the module's `0.7.0` version and the manifest declaration with every role qualified `business:<role>`; the closed reader rejects a `manifestDigest` member; the declaration is read through the one seam function and no other frontend module reads the `construct` key. | Test (TC-1790) |
| FR-143-AC-8 | A manifest declaration missing `meaning`, naming a member or rule outside the core vocabulary, selecting a rule whose member presence it does not declare, admitting the role `*`, or referencing a role no loaded module declares yields one blocking diagnostic naming the module and the object type, and no artifact of that object type is lowered. | Test (TC-1792) |
| FR-143-AC-9 | Under a module whose `entity` declaration requires `featureOrder`, each `entity` artifact of the `business` fixture, declaring no `Features` table, yields one blocking `ARTIFACT_NOT_LOWERED` naming `featureOrder` as a member the declaration requires and this artifact declares none of, and no type of it is emitted; an `interface` artifact with a `Contract` but no `Features` table, under a declaration requiring `featureOrder`, is refused the same way; an `enumeration` artifact under a declaration requiring `supertypes`, declaring no `specializes` edge, is refused the same way, naming `supertypes`. | Test (TC-1794, TC-1801, TC-1802) |
| FR-143-AC-10 | `supertypes` and `abstract` lower identically for every construct shape: a `specializes` edge and an authored `abstract: true` each lower on a `record`-shaped artifact and on an `enumeration`-shaped one, which reaches no other member of "Construct members". | Test (TC-1799) |
| FR-143-AC-11 | The `fixture-systems` systems kinds `part`, `port`, `connection` and `allocation` lower `owner`, `declaredType`, `direction`, `interfaceType`, `multiplicity`, `sourceEnd`, `targetEnd`, `flowDirection`, `sourceElement`, `targetElement` and `featureOrder` from the engine's FR-075 extraction, with every reference member naming a bundle-local artifact id admitted by role; a member naming an artifact of another package is refused by its full identity, and an allocation source naming an operation lowers to that operation's identity instead of refusing. The committed `architecture` fixture (filament-core-data#173, the bundle FSL intake tests read) carries at least one artifact of each of the five systems kinds, ports and a connection between components included, and lifts to a document at contract `2.0.0` with every one module-qualified `agent-ix/spec-objects-architecture` and an embedded `constructs` table naming each kind used. | Test (TC-1800) |
| FR-143-AC-12 | In the `business` fixture, a transition `Guard` of `total > 0` and a repository operation `Pre:` of `id != null` each yield one blocking `ARTIFACT_NOT_LOWERED` naming the inline expression and emit no type of that artifact; the fixture-domain declaration schemas admit `guardExpression` on a transition and `operationExpressions` on every type that declares operations. | Test (TC-1785, TC-1897) |
| FR-143-AC-13 | The public lift emits reader-admitted module constructs for `Boolean \| none`, `Integer \| none`, and `Count` authored as `Int \| [0,9]`. `Count` carries self-targeting bounds `"0"` and `"9"` at the binding row. Integer bounds keep their exact decimal spelling throughout the [FR-144 integer operand range](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md#the-i128-ceiling), including both endpoints and a representable reversed pair. An absent, duplicate, invalid or unsupported binding emits no type for that artifact and raises `ARTIFACT_NOT_LOWERED`, at the binding row for either out-of-range operand. A second matching section, second table or second data row is a duplicate binding. | Test (TC-1911) |
| FR-143-AC-14 | The public lift emits a reader-admitted population for an authored open population with two members and for an authored closed population, retaining each artifact identity, display name, module-declared kind, sorted unique type identities, single authored extent and extent locus. The embedded construct declares the population meaning and the population artifact appears only in `populations`. A member naming no emitted type or resolving to a type already named by an earlier member blocks the lift at its row. A population construct selecting `min_clauses` or requiring `fields` is refused naming the incompatible rule or member. An identity collision between a population and a type definition reports both source loci in FR-095 order. | Test (TC-1912) |
| FR-143-AC-15 | The public lift emits reader-admitted Rational value types with exact signed 64-bit bound operands, Text value types with numeric length bounds and each of the six profile names, and strict exact Float32 and Float64 aliases. A reversed Text pair with `minLength` above the intake ceiling retains both operands for FSL. Rational and Text constraints carry their binding row and target their own type. Invalid or out-of-range Rational or Text operands, a Decimal binding and a non-exact Float binding each block the lift with one `ARTIFACT_NOT_LOWERED` at the row. | Test (TC-1913) |
| FR-143-AC-16 | On a located module, distinct composite rows to the same target yield a single aggregate member. An aggregate's authored frontmatter edge adds no member. | Test (TC-1920) |
| FR-143-AC-17 | Located namespace and persistence rows populate their declared identity lists in first-occurrence order, exclude targets with the wrong meaning or role, and never act as composite owners. A target refused after pass one causes a refusal at the referring projected row. | Test (TC-1927, TC-1928) |
| FR-143-AC-18 | Lifting a spec bundle against the released business module with the sealed `stateField` property emits the field identity declared by `## State Field` and the states and transitions minted by FR-095. The control with no section omits the binding and preserves its IR. Unknown, ambiguous and inadmissible fields refuse at the projected value span. An empty section raises `ARTIFACT_NOT_LOWERED` at its heading and a malformed section retains a blocking extraction finding at its authored span. Each refusal suppresses IR. | Test (TC-2393) |

## Dependencies

- **Upstream**: agent-ix/filament-core-service#33, the module manifest `ConstructDeclaration`; agent-ix/quire-rs#445, `CompiledArchetype::construct()`, the declaration seam
- **Upstream**: [FR-142](./FR-142-declare-one-construct-per-object-type.md), [FR-093](./FR-093-lower-field-declarations-to-ir-fields.md), [FR-094](./FR-094-lower-relationships-operations-and-clauses.md), [FR-095](./FR-095-mint-package-identity-and-provenance.md)
- **Upstream**: agent-ix/quire-rs#432, the engine extraction of states, transitions, steps and vocabulary, which filament-core-data#154 pins and lifts; agent-ix/quire-rs#442, the public `SemanticContext::with_body_extraction` that gates those tables
- **Upstream**: agent-ix/quire-rs#446, the engine's typed `part`/`port`/`connection`/`allocation` systems-model extraction; agent-ix/quire-rs#448, the engine's ordered `Features` table extraction for `featureOrder`
