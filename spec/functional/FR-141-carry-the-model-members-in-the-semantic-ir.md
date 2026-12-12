---
id: FR-141
title: "Carry the model members in the semantic IR"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-006"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-028"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-106"
    type: "depends_on"
---
# FR-141: Carry the model members in the semantic IR

## Description

This requirement answers the model-member part of
[filament-core-data#93](https://github.com/agent-ix/filament-core-data/issues/93).

The semantic IR at contract `2.0.0` SHALL carry the model members that the
filament-spec model definition (AD-006) declares, so that a checked model reads
generalization, feature presence, subsetting, redefinition, operation frames,
inline pre- and postconditions and populations from the IR rather than from
prose. The members are:

| Member | Node | Meaning |
|---|---|---|
| `supertypes` | `typeDefinition` | The types this type specializes; the generalization graph is acyclic |
| `abstract` | `typeDefinition` | Whether the type has direct instances |
| `presence` | `field` | Whether the member must appear, authored (FR-106) |
| `subsets` | `field` | Fields of the owning type or a transitive supertype whose values include this field's values |
| `redefines` | `field`, `operation` | The supertype field or operation this member narrows; an operation narrows by its return multiplicity |
| `textProfile` | `field`, `typeDefinition` | The text profile (`unicode-scalars`, `nfc`, `nfd`, `nfkc`, `nfkd`, `binary-utf8`, FR-141 of the filament-specification text contract) a text field or a text value type binds; a type definition carries it only as a scalar of `string` |
| `frame` | `operation` | The declarations the operation `modifies`, `creates` and `deletes`, required arrays, and three optional receiver-scoped members `modifies_receiver` (strings), `deletes_receiver` (boolean) and `deletes_parameters` (strings): each `modifies`, `creates` and `deletes` entry is the node identity of a declared field or relationship (`modifies`) or of a declared object type or process (`creates`, `deletes`), never an access path |
| inline `pre`, `post` items | `operation` | A `pre` or `post` item that is an inline clause with a language and text, beside the clause-id items |
| `populations` | document | Named instance extents, each bound by its own `kind` (`{module, name}`, FSpec FR-154 row 2/AC-7, FR-208) for FSpec intake to key on, a flat set of unique member type references, and a single `extent` (`closed` or `open`, FSpec FR-153/AD-006) for the population as a whole |
| scalar `any` | `typeDefinition` | An unconstrained JSON value (FR-139) |
| `identity` | `typeDefinition` | The node identity; a spec-bundle lift mints it from the artifact id (FR-143) |

Clauses are Filament. A clause language is one of `filament`, `ocl`, `sysml`,
`fretish` or a registered `namespace:name`. `filament` is the one checked language;
a clause in any other admitted language is carried as authored, unchecked, with
an advisory, and a reader never re-reads its text in another language.

`frame` names only what FSpec has settled: each entry is a declaration's
node identity, never a dotted access path, resolved against every field,
relationship or type the document declares — FSpec FR-340 admits any
declared field or relationship node in the package as a `modifies` target,
and FR-013 has no reachability limit, so resolution is never narrowed to
the operation's own type or its supertypes. The frame's body encoding and
its grant-range semantics (what a `modifies` entry ranges over, what
`creates`/`deletes` differ over, and relationship-end scope) are open in
agent-ix/filament-specification#101 (Q3 still open with Peter) and
agent-ix/filament-specification#106; this requirement carries no shape for
either question until FSpec decides it.

## Inputs

- A semantic IR document declaring `contractVersion`

## Outputs

- Reader diagnostics for every violated member rule, each at a JSON pointer

## Behavior

- The schema SHALL admit each member of the table only in a `2.0.0` document; FR-050's `contractVersion` rule refuses every other document with `SCHEMA_VIOLATION` before a reader evaluates any member, so no member of the table is ever evaluated against a document declaring another `contractVersion`.
- A reader SHALL raise `UNRESOLVED_CONSTRUCT_REF` for a supertype naming no declared type, `CONSTRUCT_TARGET_KIND` for a supertype of another kind, and `SUPERTYPE_CYCLE` for a type that reaches itself through `supertypes`.
- A reader SHALL admit a `subsets` entry naming a field of the owning type or a transitive supertype, regardless of the two fields' declaration order.
- A reader SHALL raise `UNRESOLVED_FEATURE_REF` at the `subsets` entry when it names no field, a field of an unrelated type, or a declaration that is not a field.
- A reader SHALL raise `UNRESOLVED_FEATURE_REF` for a `redefines` entry naming no field of a transitive supertype, and `INVALID_REDEFINITION` for a redefinition whose multiplicity lies outside the redefined field's bounds. A field of the owning type is not a valid `redefines` target. An operation's `redefines` is read the same way against the operations of its transitive supertypes, and its return multiplicity is the one compared. An operation that declares no `returns` returns no value, a return multiplicity of `0..0`: redefining an operation that returns with one that does not, or the reverse, leaves the redefined bounds and raises `INVALID_REDEFINITION`, and two operations that both return nothing agree.
- The schema SHALL admit `textProfile` only from the closed set above, on a field or on a scalar type definition of scalar `string`; any other value, and the member on any other kind of type, is `SCHEMA_VIOLATION` at the member. A field's `typeRef` must resolve, through aliases, to a scalar of `string`; the JSON Schema cannot follow a `typeRef`, so the reader raises `SCHEMA_VIOLATION` at the field's `textProfile` where it resolves to anything else.
- A reader SHALL raise `UNRESOLVED_FRAME_PATH` for a `modifies` entry naming no field or relationship the document declares, and for a `creates` or `deletes` entry naming no type the document declares. Resolution ranges over the whole document, not only the operation's own type or its supertypes: FSpec FR-340 admits any declared field or relationship node in the package, and FR-013 has no reachability limit.
- A reader SHALL raise `UNRESOLVED_TYPE_REF` for a population member naming no declared type.
- The spec-bundle frontend SHALL lower each authored population through [FR-143](./FR-143-lift-object-type-artifacts-to-their-constructs.md) to one document-level population with the authored extent and unique references to the types declared in that document.
- The Node, Python and Rust readers SHALL agree on the schema verdict of every document.
- The TypeSpec frontend SHALL lower a member of the intrinsic type `unknown` to the kernel scalar `any`, named `JsonObject` as a spec bundle names it, never to a record.
- Each item of an operation's `pre` or `post` SHALL be either a clause id or an inline clause; a reader SHALL resolve only the id items against the owning type's clauses and SHALL carry each inline item's language and text unchanged, and each backend SHALL carry the inline items as clause text.
- If an inline `pre` or `post` clause declares an admitted language other than `filament`, then each reader SHALL accept the document and raise the advisory `agent-ix.semantic-ir.CLAUSE_LANGUAGE_UNCHECKED` (severity `info`, non-blocking) at that clause's `language`: the IR reader form of the engine's `semantic.clause-language-unchecked`.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-141-CON-2 | A reader SHALL NOT approximate a clause language: a language outside the admitted set is refused by the schema, and an admitted language other than `filament` is carried unchecked with `CLAUSE_LANGUAGE_UNCHECKED`, never read as `filament`. `agent-ix.semantic-ir.CLAUSE_LANGUAGE_UNCHECKED` is the IR reader's spelling of the Quire engine's `semantic.clause-language-unchecked`: the two name one condition, a clause whose language the reader carries without checking it as Filament. | Integrity | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-141-AC-1 | A `2.0.0` document carrying every member of the table is accepted by the Rust, Node and Python readers. | Test (TC-1740) |
| FR-141-AC-2 | A supertype naming no type, a supertype of another kind and a two-type generalization cycle raise `UNRESOLVED_CONSTRUCT_REF`, `CONSTRUCT_TARGET_KIND` and `SUPERTYPE_CYCLE` at the `supertypes` pointer. | Test (TC-1741) |
| FR-141-AC-3 | A `subsets` entry naming a field of its owning type is admitted with the target field before or after the subsetting field, and an entry naming a field of a transitive supertype is admitted. A `subsets` entry naming an unknown field, a field of an unrelated type or a non-field declaration raises `UNRESOLVED_FEATURE_REF` at that entry. A `redefines` naming a field of the owning type raises `UNRESOLVED_FEATURE_REF` at `redefines`, while a `redefines` naming a field of a transitive supertype is admitted and one widening the redefined upper bound raises `INVALID_REDEFINITION` at `redefines`. | Test |
| FR-141-AC-4 | A `modifies` entry naming no field or relationship the document declares, or a `creates`/`deletes` entry naming no declared type, raises `UNRESOLVED_FRAME_PATH`; a `modifies` entry naming a field or relationship of a type other than the operation's own, or one of its supertypes, resolves; and a population member naming no type raises `UNRESOLVED_TYPE_REF`. | Test (TC-1743) |
| FR-141-AC-6 | A `2.0.0` document whose inline `pre` clause declares `ocl`, or whose inline `post` clause declares `acme:tla`, is accepted by the Rust, Node and Python readers with exactly one non-blocking `CLAUSE_LANGUAGE_UNCHECKED` at that clause's `language`; the same clause in `filament` raises nothing. | Test (TC-1759) |
| FR-141-AC-7 | A TypeSpec model member of type `unknown` compiles without a blocking diagnostic to a field whose `typeRef` resolves to a `scalar` definition of scalar `any` whose identity ends `/JsonObject`, the identity a spec bundle mints for the same scalar, and no zero-field record is emitted for it. | Test (TC-1761) |
| FR-141-AC-8 | A `2.0.0` operation whose `pre` lists a clause id and an inline clause is accepted by the Rust, Node and Python readers; a dangling id item raises `DANGLING_CLAUSE_REF` at that item and no inline item is resolved as an id. | Test (TC-1795) |
| FR-141-AC-9 | For the same operation, the Rust, TypeScript and JSON Schema backends each carry the id item as a clause reference, and those three and the Python backend each carry every inline item's language and text in their output. | Test (TC-1796) |
| FR-141-AC-10 | An operation whose `redefines` names an operation of a supertype is accepted; one naming no such operation raises `UNRESOLVED_FEATURE_REF`, one whose return multiplicity is wider than the redefined operation's, or with `returns` on only one of the two operations, raises `INVALID_REDEFINITION`, and a value that is no identity is `SCHEMA_VIOLATION`, each at the `redefines` pointer. | Test (TC-1823) |
| FR-141-AC-11 | A text field and a scalar-`string` type definition each accept every profile of the closed set; a profile outside it, and a `textProfile` on a non-string scalar or on a record, and on a field whose type resolves to a non-text scalar, raise `SCHEMA_VIOLATION`. | Test (TC-1824) |

## Dependencies

- **Upstream**: [FR-028](./FR-028-represent-relationships-operations-and-clauses.md), [FR-106](./FR-106-author-field-presence-independently.md), [FR-139](./FR-139-express-an-unconstrained-value-in-the-semantic-ir.md)
- **Downstream**: [FR-142](./FR-142-declare-one-construct-per-object-type.md)
