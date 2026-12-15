---
id: FR-053
title: "Declare the TypeSpec semantic vocabulary and mint semantic identities"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-010"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-031"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-034"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-028"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-029"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-019"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-020"
    type: "constrained_by"
---
# [FR-053] Declare the TypeSpec semantic vocabulary and mint semantic identities

## Description

The repository SHALL own one closed TypeSpec decorator vocabulary carrying the
semantics that TypeSpec's own type system cannot express, and one deterministic
identity minting rule shared with the semantic-core lowering of FR-034, so that
the same declaration produces the same identity whichever frontend reads it and
no semantic value is inferred from a declaration's spelling.

## Inputs

- A compiled TypeSpec `Program` and the resolved package of FR-047
- The semantic-core declaration grammar of FR-031 and its lowering table of FR-034 (`packages/semantic-core/lowering.json`)
- The closed constraint vocabulary of FR-029 and the edge categories of FR-028

## Outputs

- `crates/semantic-compiler/typespec/lib/main.tsp` declares `extern dec` signatures for `AgentIx.Semantic.Decorators`.
- `crates/semantic-compiler/typespec/checker.mjs` supplies checker bindings and transports checked decorator applications and source spans.
- `crates/semantic-compiler/src/frontend/typespec/` validates and lowers decorator applications in Rust, using `PackageIdentity` from `crates/extraction-frontend/src/identity.rs`.

## Behavior

### Vocabulary and delivery

- The library SHALL declare exactly these decorators: `@role`, `@unknownPolicy`, `@unit`, `@multiplicity`, `@presence`, `@collection`, `@defaultKind`, `@identityField`, `@decimal`, `@relationship`, `@operations`, `@pre`, `@post`, `@clause`, `@fails`, `@semanticReference`, `@semanticExtension`, `@stateMachine`, and `@transition`.
- `@presence` SHALL accept exactly `"required"` or `"optional"` and override syntactic optionality for presence alone (FR-046 and FR-106).
- The frontend SHALL make the library available by passing its absolute `main.tsp` path in the TypeSpec compiler's `additionalImports`, so that a compiled package neither imports the library nor names a path outside its own root.
- `@role`, `@relationship`, `@clause`, `@pre`, `@post`, `@semanticExtension`, and `@transition` SHALL be repeatable.
- If a single-valued decorator is applied twice to one target, then the frontend SHALL raise `agent-ix.compiler.DUPLICATE_DECORATOR` at the second application's locus, carrying the first application's locus as a related locus.
- If a decorator argument does not satisfy the declared shape or pattern for its parameter, then the frontend SHALL raise `agent-ix.compiler.INVALID_DECORATOR_ARGUMENT` at that decorator's locus, naming the parameter and the expected form.
- The declared argument patterns SHALL be: a `@role` name and a `@semanticExtension` capability matching `^[a-z0-9][a-z0-9.-]*:[a-zA-Z0-9][a-zA-Z0-9._-]*$`; an `@unknownPolicy` value in `preserve`/`reject`/`surface`; a `@unit` symbol matching `^[!-~]+$`; `@multiplicity` bounds that are non-negative integers with `upper >= lower` where `upper` is given; a `@defaultKind` value in `semantic`/`representation`/`migration`; a `@relationship` category in the FR-028 set, verb matching `^[A-Za-z_][A-Za-z0-9_]*$`, and target matching the `semanticIdentity` pattern; a `@clause` language matching the FR-028 language pattern and a `clauseId` matching `^[A-Za-z_][A-Za-z0-9_]*$`; a `@semanticReference` and `@semanticExtension` identity matching the `semanticIdentity` pattern; and a `@decimal` precision in `1..=38` and scale in `0..=precision`.
- UCUM symbol membership SHALL NOT be checked; FR-034-AC-4 makes membership a consumer concern, and this requirement checks only the charset.

### Identity minting

- The frontend SHALL mint identities by the rules of FR-034, rooted at the package identity rather than at `<org>/<repo>`: `ix://<package identity>/<Name>` for a type definition and `.../<Name><Field>` for the alias a constrained property mints (neither under a slot of its own), `.../<Name>/<field>` for a field and `.../<Name>/<operation>` for an operation (each nesting under its owner's identity rather than a `field/` or `operation/` slot), `.../<Name>/<operation>/<param>` for an operation parameter (nesting one level deeper than its operation, never under a `param/` slot), `.../variant/<Name>-<member>`, `.../relationship/<Name>-<verb>-<TargetName>`, `.../clause/<Name>-<clauseId>`, `.../constraint/<Name>-<field>-<keyword>` for a field constraint, `.../constraint/<Name>-<keyword>` for a type constraint, and `.../<KernelScalar>` for a kernel scalar definition.
- This rule is stated once, in `docs/semantic-data-system/contracts-v1.md` §Identity minting, and the spec-bundle extraction frontend (FR-095) implements the same rule unchanged, so the two frontends mint one identity for one declaration (issue #87).
- The `variant` slot is this requirement's addition to FR-034's list, because `semantic-ir.schema.json` requires an identity on every enum member and union variant and FR-034's lowering leaves it implicit.
- The frontend SHALL provide no decorator that overrides a minted identity, so an identity is a function of the declaration and its package alone.
- `slug(value)` SHALL replace every character outside `[A-Za-z0-9]` with `-`, collapse runs of `-`, and trim leading and trailing `-`.
- If two declarations mint the same identity, then the frontend SHALL raise `agent-ix.semantic-ir.DUPLICATE_IDENTITY` at the locus of the declaration that is later in the order of package-root-relative source path, then start line, then start column, carrying the earlier locus as a related locus.
- If slugging two distinct declaration names produces one identity, then the frontend SHALL raise `agent-ix.compiler.UNSLUGGABLE_NAME` at the later declaration's locus rather than emitting a colliding identity.
- The frontend SHALL mint a model property's, an operation's and an operation parameter's name verbatim as its member name (`created_at` mints `<Name>/created_at`), and if that name does not match `^[A-Za-z][A-Za-z0-9_]*$` (a property `_tmp`), then the frontend SHALL raise `agent-ix.compiler.UNSLUGGABLE_NAME` at the declaration's locus and emit no identity for it.

### Constraints and minted aliases

- The frontend SHALL lower the TypeSpec core decorators `@minValue`, `@maxValue`, `@minValueExclusive`, `@maxValueExclusive`, `@pattern`, `@minLength`, `@maxLength`, `@minItems`, and `@format` to the closed IR keywords `min`, `max`, `exclusiveMin`, `exclusiveMax`, `pattern`, `minLength`, `maxLength`, `nonEmpty`, and `format`.
- The frontend SHALL carry collection uniqueness in `multiplicity.unique` and SHALL NOT also emit a `unique` constraint. Issue #34's integrity review recorded that the two are one fact with two homes and no rule choosing between them (SR-029 FND-059); an inline collection field has no sequence *definition* for a constraint to apply to, since its `typeRef` is the item type. The `unique` keyword stays in the closed vocabulary for documents other frontends produce, and the reader still checks it.
- The frontend SHALL attach a constraint to a type definition or to the `constraints` list of the field or parameter whose identity its `appliesTo` names, and never to a type definition with an `appliesTo` naming a field or parameter.
- Where a constraint decorator is applied to a model property, or the property is typed directly by an integer width built-in whose bounds [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md) writes as constraints, the frontend SHALL mint an `alias` type definition `ix://<package identity>/<Name><Field>` targeting the property's declared type, set the field's `typeRef` to it, and attach the constraint to the alias with `appliesTo` set to the alias identity, exactly as FR-034 requires of the semantic-core lowering.
- Where an integer indexer's value, a string indexer's value, a union variant or an operation parameter is typed directly by an integer width built-in, the frontend SHALL mint an `alias` over the package-local `Integer` definition carrying the width bounds [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md) writes, at `ix://<package identity>/<Name>Items`, `.../<Name>Values` or `.../<Name><Variant>` (each part slugged, its first character upper-cased) for an indexer value or a variant, with constraint identities `constraint/<Name>-items-<keyword>`, `constraint/<Name>-values-<keyword>` and `constraint/<Name>-<variant>-<keyword>`; and, for an operation parameter, at `.../<Name>/<operation>/<param>/width` with constraint identities `constraint/<Name>/<operation>/<param>/<keyword>`, nested under the parameter's own identity the way member identities nest, so no field alias `<Name><Field>` and no field constraint `constraint/<Name>-<field>-<keyword>`, which never carry a `/` after `<Name>`, can mint either; the parameter alias's `displayName` is the identifier `<Name><Operation><Param>Param`, and a generated identifier it shares with another declaration is refused as the backend's `IDENTIFIER_COLLISION`, never as a shared identity. The frontend SHALL reference that alias from the sequence `items`, map `values`, variant `payloadType` or parameter `typeRef`.
- The frontend SHALL derive each constraint's `diagnosticCode` as `agent-ix.<slug(package name) lower-cased>.<upper snake of the slugged owner parts>_<upper snake of the keyword>`, where every `-` becomes `_` and every letter is upper-cased, so the value always matches the `diagnostic.code` pattern of `common.schema.json`. For a parameter width constraint the owner parts are the type, the operation and the parameter, and the operation and parameter parts are joined by `__` rather than `_` (`cancel(reason)` on `Order` gives `ORDER_CANCEL__REASON_MIN`). A slug has no run of `-` and no leading or trailing `-`, so no field, type or keyword part yields `__`, and no field constraint's code, `cancel_reason` and `cancel_param_reason` included, can equal a parameter constraint's.
- `constraint.diagnosticCode` is a datum of the emitted document naming the code a consumer raises when the constraint fails; it is not a compiler diagnostic code and SHALL NOT be required to appear in the FR-049 registry.
- If a constraint's keyword is not applicable to its resolved subject under the FR-050 applicability table, then the frontend SHALL raise `agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE` at the decorator's locus and SHALL NOT emit the constraint.
- The frontend SHALL read that applicability table from the same module the FR-050 reader reads it from, so the two cannot disagree about which keyword applies to what. Measured during implementation: TypeSpec's own decorators are target-checked by the TypeSpec compiler, so with the nine mapped core decorators this frontend-side check is unreachable — every inapplicable application is refused earlier as a TypeSpec `decorator-wrong-target` error. The check is kept because the shared table is the thing under test and because a later decorator addition could reach it; the rule itself is exercised through the reader, which sees documents from every frontend.

### Relationships, operations, and clauses

- The frontend SHALL lower each `@relationship(verb, category, target, lower, upper?, composite?)` on a `record` declaration to one IR relationship, with `composite` defaulting to `false` and multiplicity defaulting to `{ lower: 0, upper: 1 }`, matching FR-034.
- If `@relationship` names a declaration other than a record, or `@operations` names a declaration other than a record or a model carrying `@stateMachine`, then the frontend SHALL raise `agent-ix.semantic-ir.NODES_ON_NON_RECORD` at the decorator's locus.
- The frontend SHALL lower each TypeSpec `op` declared in an interface carrying `@operations(<owner>)` to one IR operation of the named record or state machine, with `params` lowered as fields, `returns` lowered as `{ typeRef, multiplicity, nullable: false }`, and `pre`/`post` taken from the `@pre` and `@post` applications on the `op`.
- The single-valued `@stateMachine(module, kind, field)` on a model SHALL accept the module's package identity, the construct's identifier and the field's authored member name. `@transition(from, trigger, to, guard?)` on that model SHALL accept the exact nonempty state names, the trigger operation's member name and an optional clause id. The frontend SHALL refuse a `@transition` applied to a model without `@stateMachine` at the application locus.
- The frontend SHALL lower each `@clause(language, clauseId, text)` to one IR clause carrying a `sourceSpan` at the decorator's locus, and SHALL NOT parse `text`.
- If a `@pre` or `@post` argument names a `clauseId` the owning record does not declare, then the frontend SHALL raise `agent-ix.semantic-ir.DANGLING_CLAUSE_REF` at the decorator's locus.
- If two `@clause` applications on one declaration carry the same `clauseId`, then the frontend SHALL raise `agent-ix.semantic-ir.DUPLICATE_CLAUSE_ID` at the second application's locus.

### Extensions

- The frontend SHALL lower `@doc` on a model property to the extension `ix://agent-ix/semantic-core/ext/doc` (version `1.0.0`, `required: false`, payload `{ text }`) on that field, matching FR-034.
- The frontend SHALL lower `@identityField` to `ix://agent-ix/semantic-core/ext/identity` (version `1.0.0`, `required: false`, payload `{ identity: true }`) on the field.
- The frontend SHALL lower `@decimal(precision, scale)` to the `decimal` member `{ precision, scale }` ([FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)) of the scalar it decorates or, on a model property, of the alias minted for the property when it carries a constraint and of the field otherwise; no decimal extension is emitted.
- The frontend SHALL lower `@semanticExtension(identity, version, required, payloadJson)` to one extension carrying those values, with `payloadJson` parsed as JSON, so a package can carry a datum the closed vocabulary does not name.
- If `payloadJson` is not valid JSON, then the frontend SHALL raise `agent-ix.compiler.INVALID_DECORATOR_ARGUMENT` at the decorator's locus.

### Declared loss

- If a declaration carries a datum the IR has no member for — an enum member's assigned value, a TypeSpec template parameter, or a `@doc` on a target the extension table does not cover — then the frontend SHALL raise `agent-ix.compiler.UNSUPPORTED_LOSS` at that declaration's locus, naming the datum, and SHALL NOT emit a document that silently omits it.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-053-CON-1 | The minted identities and the constraint-alias rule SHALL equal those of FR-034, so the TypeSpec frontend and the semantic-core lowering cannot disagree about what a declaration is called. | Consistency | Differential test |
| FR-053-CON-2 | The library SHALL declare no decorator beyond the named vocabulary. A vocabulary addition is a compatibility change under FR-051. | Portability | Test |
| FR-053-CON-3 | The frontend SHALL reach the library by the absolute path it supplies to `additionalImports`, so the library enters neither `package.json` nor a `file:` or `link:` specifier. | Maintainability | Dependency inspection |
| FR-053-CON-4 | The library SHALL declare no decorator that overrides a minted identity or that lets an IR value be derived from a declaration's name, namespace, or file path. | Correctness | Metamorphic test |
| FR-053-CON-5 | Every manifest this requirement adds SHALL declare `"license": "AGPL-3.0-or-later"`. | Legal | Licence inspection |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-053-AC-1 | The library declares exactly the named decorators, including `@presence`, `@fails`, `@stateMachine` and `@transition`. | Test |
| FR-053-AC-2 | A package compiles against the library with no `import` statement of its own and no path containing `..`, driven through `additionalImports`. | Test |
| FR-053-AC-3 | A second application of each single-valued decorator raises `DUPLICATE_DECORATOR` at the second locus with the first as a related locus. | Test |
| FR-053-AC-4 | Every declared argument pattern rejects at least one malformed value with `INVALID_DECORATOR_ARGUMENT` at the decorator's line and column, and accepts at least one well-formed value. | Test |
| FR-053-AC-5 | `@unit("furlong")` is accepted and `@unit("a b")` is rejected on charset, proving UCUM membership is not checked and the charset is. | Test |
| FR-053-AC-6 | For a worked package, every minted identity equals the identity FR-034's rules give the same declaration, computed by a shared table rather than by two hand-written lists. | Test |
| FR-053-AC-7 | Renaming every declaration in a fixture package changes only the identities and display names, and no `role`, `nullable`, `unknownPolicy`, `unit`, `composite`, or `kind` value. | Property |
| FR-053-AC-8 | A constrained model property mints the alias type, retargets the field, and attaches the constraint to the alias with `appliesTo` equal to the alias identity. | Test |
| FR-053-AC-9 | Every derived `diagnosticCode` matches the `common.schema.json` code pattern, including for a package named `core.data` and a field named `a_b.c`. | Property |
| FR-053-AC-10 | Two declarations minting one identity raise `DUPLICATE_IDENTITY` at the later locus by the declared source order, and two names slugging to one identity raise `UNSLUGGABLE_NAME`. | Test |
| FR-053-AC-11 | `NODES_ON_NON_RECORD`, `DANGLING_CLAUSE_REF`, and `DUPLICATE_CLAUSE_ID` each fire at the decorator's locus and emit no node; `@collection(_, true)` emits `multiplicity.unique` and no `unique` constraint; an inapplicable core decorator is refused by TypeSpec itself as `TYPESPEC_COMPILE_ERROR`, and the frontend reads its applicability table from the same module as the FR-050 reader. | Test |
| FR-053-AC-12 | Relationships, operations, and clauses lower with the FR-034 defaults for `composite`, relationship multiplicity, and `returns.nullable`. | Test |
| FR-053-AC-13 | Each of the four extension lowerings produces the identity, version, `required` flag, and payload FR-034 names, and `@semanticExtension` carries an arbitrary parsed payload. | Test |
| FR-053-AC-14 | An enum member with an assigned value raises `UNSUPPORTED_LOSS` at the member's locus, and no document is written. | Test |
| FR-053-AC-15 | Every added manifest declares `AGPL-3.0-or-later`, and `package.json` gains no dependency and no `file:`/`link:` specifier. | Analysis |
| FR-053-AC-16 | A model with properties `created_at` and `created__at` and an operation `reset_all` with parameter `created_at` mints `<Name>/created_at`, `<Name>/created__at`, `<Name>/reset_all` and `<Name>/reset_all/created_at` with no diagnostic; a property `_tmp` raises one `agent-ix.compiler.UNSLUGGABLE_NAME` at its locus and emits no identity for it. | Test (TC-1851) |
| FR-053-AC-17 | Native TypeSpec identity planning refuses an empty raw slug and a collision between distinct authored names before emission. A named scalar `NoteRevision` and a generated width alias of `Note.revision: int32` produce `DUPLICATE_IDENTITY`, with the later source locus primary and the earlier source locus related regardless of declaration order. | Test |
| FR-053-AC-18 | Direct integer-width TypeSpec union payloads and integer or string indexer values reference package-local aliases named for their value sites. Each alias carries both exact bound operands and targets the package-local `Integer`. A generated alias colliding with an authored declaration is refused before emission, with the later source locus primary and the earlier claimant related. | Test |
| FR-053-AC-19 | Direct integer-width operation parameter items reference the nested parameter width alias. Explicit parameter bounds retain a field constraint and narrow the alias at a separate nested constraint identity. A bound on a parameter typed directly as unbounded `integer` stays on the parameter. | Test |
| FR-053-AC-20 | Direct integer-width operation returns and collection items reference a package-local `<Name><Operation>Return` alias with exact bounds in min/max order and operation provenance. A generated operation width alias with a duplicate identity is refused before emission at the later claimant, citing the earlier claimant. | Test |
| FR-053-AC-21 | A decorated model and its `@operations` interface emit the same state-field binding, states and transitions as the spec-bundle route, using the exact loaded construct entry of FR-052-AC-22. Repeated transition triples have distinct FR-095 ordinal identities in source order. A duplicate binding, malformed argument, missing field, state or trigger, or transition on an undecorated model is refused at the application. A model with a base and `@stateMachine` refuses there with `UNSUPPORTED_DECLARATION`. | Test (TC-2392) |

## Dependencies

- **Upstream**: [FR-031](./FR-031-define-the-semantic-core-declaration-grammar.md), [FR-034](./FR-034-lower-semantic-core-declarations-to-ir.md), [FR-028](./FR-028-represent-relationships-operations-and-clauses.md), [FR-029](./FR-029-close-the-constraint-keyword-vocabulary.md), [FR-045](./FR-045-define-the-frontend-seam.md)
- **Downstream**: [FR-046](./FR-046-lower-typespec-to-contract-ir.md), [FR-050](./FR-050-validate-and-normalize-the-emitted-ir.md), [FR-095](./FR-095-mint-package-identity-and-provenance.md)
- **Open questions**: filament-core-data#94 — the TypeSpec frontend's two known deviations from `contracts-v1.md` §Identity minting (`identity.mjs` drops an empty part instead of raising `UNSLUGGABLE_NAME`; `lower.mjs` leaves contract case (c) to the reader's `agent-ix.semantic-ir.DUPLICATE_IDENTITY` instead of refusing it before emission)
- **Constrained by**: [NFR-019](../non-functional/NFR-019-deterministic-contract-compilation.md), [NFR-020](../non-functional/NFR-020-bounded-and-safe-compilation.md)
