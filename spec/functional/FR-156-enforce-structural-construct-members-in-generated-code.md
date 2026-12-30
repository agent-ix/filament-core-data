---
id: FR-156
title: "Enforce structural construct members in generated code"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-006"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-057"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-066"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-090"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-136"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-141"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-142"
    type: "depends_on"
---
# FR-156: Enforce structural construct members in generated code

## Description

A document can declare `subsets` on a field, `transitions` and guards on a
state machine, and a `frame` on an operation. This requirement states what each
generated target does with them beyond carrying them as data.

A check is **enforced at admission** when it runs unavoidably whenever a value
is built through the target's construction or deserialization path: the Rust
`try_new` and `Deserialize`, the TypeScript `validate<Name>`, and the Python
model constructor and `model_validate*`. A check is **callable** when the
generated code offers it and a consumer must call it. Only an admission check
or an unavoidable generated mutation check withdraws the
`CONSTRUCT_MEMBER_UNENFORCED` advisory of
[FR-142](./FR-142-declare-one-construct-per-object-type.md) for an occurrence.

| Member | Rust, TypeScript, Python | JSON Schema |
|---|---|---|
| `subsets` | enforced at admission, where the two fields have one element type | carried as data |
| `transitions` and guards | callable `check_transition` and `transitions_from`; checked Rust mutation for a bound state field | carried as data |
| operation `frame` | callable: `check_<operation>_frame` for an operation of a `record` or `state_machine` | carried as data |
| clauses, `pre` and `post` | carried as data | carried as data |
| populations | declared loss | declared loss |

Clauses and populations are not generated, so their advisories stay: no
generated code evaluates Filament clause or guard text, and generated code holds
no population store.

A transition relates two states. Construction and deserialization admit a
snapshot containing one state. A Rust instance with a `stateField` has a
generated mutator that validates both endpoints against the effective transitions.
An unbound machine keeps its callable transition check. A frame states what an
operation changes, and the frame check takes a value before and after the
operation. TypeScript object literals and Python assignment remain independent
of their callable transition checks.

Instance refusals are registered in `conformance/instance-codes.json`, under the
`agent-ix.instance.` namespace, separate from the reader diagnostics of
`conformance/diagnostic-codes.json`.

## Inputs

- A semantic IR document at `contractVersion` `2.0.0` declaring `subsets` on a
  field, `transitions` on a type whose construct shape is `state_machine`, or a
  `frame` on an operation. A concrete state machine may also declare a
  `stateField` as [FR-141](./FR-141-carry-the-model-members-in-the-semantic-ir.md) defines it.

## Outputs

- Rust, TypeScript and Python output that refuses a subset violation at
  admission and offers a transition check, a transition table and a frame check.
- Rust output with checked mutation for a concrete state machine that binds its state field.
- One `conformance/instance-codes.json` row per instance code.

## Behavior

- The effective fields of a type are its own fields and those of its transitive
  supertypes, with a redefined field replaced by its redefiner.
- The effective states and transitions of a state machine are those of the type
  and its transitive supertypes, each type counted once.
- Where a guard hook is generated, the hook's answer is the consumer's: no
  target reads or evaluates guard text.
- Equality in a subset or frame check is the equality each target already uses
  for the uniqueness of a multiplicity.
- A bound state field SHALL be explicitly supplied as a case of its declared enum at Rust `try_new` and `Deserialize`, TypeScript validation, JSON Schema validation and both Python profile admissions. Binding excludes semantic defaults under FR-141. Admission checks the state domain and existing instance constraints against the snapshot supplied by the caller.
- Rust generation SHALL make the bound field private, expose it by shared reference, and expose `try_transition` as the only generated public path for mutating that field of a continuing instance. The method SHALL use the instance's current state, the supplied trigger and next state, and the existing guard hook when a transition of the receiver or an ancestor has a guard. It SHALL call the existing transition check before validating the proposed instance against its ordinary admission rules. It SHALL update the bound field only after both checks pass. On `TRANSITION_NOT_DECLARED`, a false guard, or a failed ordinary constraint, the caller receives the corresponding refusal and the receiver keeps its previous value.
- The generated checks SHALL resolve the declared state field as in FR-141 and resolve triggers and guards as in the callable checks. The generated Rust API SHALL preserve the field's declared wire name and enum representation. Generation SHALL refuse reserved public names or unmappable variants through the existing target collision or projection diagnostics.
- Each target SHALL keep the `transitions` advisory when a transition has only callable checks or has no check. The Rust target SHALL withdraw it when every transition declaration has at least one generated concrete receiver and all of its generated concrete receivers enforce it through checked mutation. A bound receiver and an unbound receiver sharing a transition leave the advisory at that occurrence. TypeScript, JSON Schema and both Python profiles SHALL keep the advisory. Guard advisories remain subject to the existing callable rule.
- A member whose JSON Schema is an `allOf` of its type's `$ref` and an object of
  its own restrictions (FR-100) is read by the Python producer as its type alone,
  so the pydantic and dataclass targets SHALL hold the member's own object in a
  validator over the text a document wrote, as they hold a repeated item and a
  malformed date.
- The pydantic and dataclass targets SHALL hold every value of a native `Date`
  or a declared `date` scalar to the wire form and the bounds of its type, with a
  validator on the record member, the union case, the named type, the named
  sequence or the named map that holds it.
- That validator SHALL read every mapping and every collection the producer's
  model reads there.
- That validator SHALL refuse an iterable that is no collection in the place of
  a sequence of days.
- The Python targets SHALL add the checks of a type to the model the producer
  declares for it, which is in a module the package keeps for a cycle of
  references (`_internal`, then `_internal_1`), and not in the module of the
  type's own document, when the type takes part in a cycle that
  spans several documents.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-156-AC-1 | The Rust, TypeScript and Python targets each refuse a value with `agent-ix.instance.SUBSET_VIOLATION` when an element of a subsetting field equals no element of the subsetted field and the two fields have the identical `typeRef` and the same `nullable`. | Test (TC-2000) |
| FR-156-AC-2 | The Rust, TypeScript and Python targets each do not refuse under FR-156-AC-1 a value in which every element of the subsetting field equals an element of the subsetted field. | Test (TC-2000) |
| FR-156-AC-3 | A subsets declaration is checked against the instance's effective field that is the subsetted identity or redefines it, directly or transitively. | Test (TC-2000) |
| FR-156-AC-4 | A subsets declaration applies to every subtype whose effective fields contain the subsetting field or a redefinition of it. | Test (TC-2000) |
| FR-156-AC-5 | A subsetting field written `null` counts as empty and satisfies a subsets declaration. | Test (TC-2000) |
| FR-156-AC-6 | An absent subsetted field counts as empty in a subsets check. | Test (TC-2000) |
| FR-156-AC-7 | A subsets declaration whose fields differ in `typeRef` or in `nullable` generates no check, and its advisory stays at that occurrence. | Test (TC-2001) |
| FR-156-AC-8 | Each target generates, for a type whose construct shape is `state_machine`, a transition check that accepts a from state, a trigger and a to state if and only if an effective transition has that from state, trigger and to state and either has no guard or the guard hook answers true for its guard key. | Test (TC-2002) |
| FR-156-AC-9 | The transition check refuses every other triple with `agent-ix.instance.TRANSITION_NOT_DECLARED`. | Test (TC-2002) |
| FR-156-AC-10 | When a `state_machine` declares several transitions with one from state and trigger, the transition check accepts the to state of each of them. | Test (TC-2002) |
| FR-156-AC-11 | Each target generates a `transitions_from` lookup that lists every declared to state of a from state and trigger. | Test (TC-2002) |
| FR-156-AC-12 | A `state_machine` with no guarded effective transition takes no guard hook. | Test (TC-2002) |
| FR-156-AC-13 | The generated state type of a `state_machine` lists the states of the type and of its transitive supertypes, each state once. | Test (TC-2003) |
| FR-156-AC-14 | The generated trigger type of a `state_machine` lists the triggers of the effective transitions of the type and of its transitive supertypes, each trigger once. | Test (TC-2003) |
| FR-156-AC-15 | The effective types of a `state_machine` are ordered by type identity as UTF-8 bytes, and the declarations of one type keep their position, and a supertype reached twice counts once. | Test (TC-2003) |
| FR-156-AC-16 | A guard is keyed by its declaring type and its clause id, so two effective types that reuse one clause id generate two guard keys. | Test (TC-2003) |
| FR-156-AC-17 | Each target generates, for an operation with a `frame` owned by a type of shape `record` or `state_machine`, a frame check over a before and an after value of that type. | Test (TC-2004) |
| FR-156-AC-18 | The frame check refuses with `agent-ix.instance.FRAME_VIOLATION`, naming the first differing field, when an effective field that neither `modifies_receiver` nor a `modifies` entry names differs between the two values. | Test (TC-2004) |
| FR-156-AC-19 | No target generates a frame check for an operation owned by an interface, a namespace or any shape other than `record` or `state_machine`. | Test (TC-2004) |
| FR-156-AC-20 | Every `agent-ix.instance.` code a target emits is a row of `conformance/instance-codes.json`. | Test (TC-2005) |
| FR-156-AC-21 | Every target a row of `conformance/instance-codes.json` lists emits that row's code. | Test (TC-2005) |
| FR-156-AC-22 | The `agent-ix.instance.` namespace is disjoint from the namespace of every other conformance registry. | Test (TC-2005) |
| FR-156-AC-23 | The Rust error's keyword, the TypeScript error's `code` and the Python validation error's `type` are each the registered code of an admission refusal. | Test (TC-2000) |
| FR-156-AC-24 | For a document that declares no subsets, no transitions and no frame, each target generates the output of the committed goldens. | Test (TC-2006) |
| FR-156-AC-25 | For a document that declares no subsets, no transitions, no frame, no optional member that is not nullable, no member of a safe integer, float, boolean, UUID, date or date-time subject, and no union case, named type, sequence or map of a date subject, the Python enforcement pass returns the files it received unchanged. | Test (TC-2006) |
| FR-156-AC-26 | The advisory of a member kind that a target does not enforce at admission sits at the first occurrence of that kind with no generated check, and names a callable check only when every unenforced occurrence of the kind has one. | Test (TC-2007) |
| FR-156-AC-27 | No target generates a transition check for an abstract state machine, and no advisory names one. | Test (TC-2002) |
| FR-156-AC-28 | A concrete state machine generates the transition check over the effective transitions it inherits from its abstract supertypes. | Test (TC-2003) |
| FR-156-AC-29 | The Python enforcement pass returns a backend contract violation and no files when a class it must edit is missing from the producer output. | Test (TC-2006) |
| FR-156-AC-30 | The Python checks read each field through the attribute the producer declared for it, including a field the producer renamed because its name is a reserved word. | Test (TC-2004) |
| FR-156-AC-31 | A subsetted field written `null` counts as empty in a subsets check. | Test (TC-2000) |
| FR-156-AC-32 | For two instances read from a document, the frame check treats an absent member and a member written `null` as different values. | Test (TC-2072) |
| FR-156-AC-33 | The frame check treats an absent member and a member written with a value, including an empty collection, as different values. | Test (TC-2072) |
| FR-156-AC-34 | The frame check treats a member written `null` and a member written with a value, including an empty collection, as different values. | Test (TC-2072) |
| FR-156-AC-35 | The frame check treats two decimal values as the same when they are equal by numeric value at the declared scale. | Test (TC-2072) |
| FR-156-AC-36 | A frame check over an instance and its copy made by `model_copy` or `dataclasses.replace`, with no member changed, passes, whether a member of the original was absent or written `null`. | Test (TC-2072) |
| FR-156-AC-37 | In the Rust, TypeScript, pydantic and dataclass targets, a member of a string, integer, decimal, boolean or enumeration subject, of a subject that is an alias of one of them, or of a timestamp, date, duration, UUID or bytes subject, single or collection, that declares a default and is absent in an instance read from a document reads as that default and compares in the frame check as that default. | Test (TC-2101) |
| FR-156-AC-38 | In the Python dataclass profile, the frame check decides an absent member and a member written `null` as different only for two instances read from a mapping; an instance built by the constructor, or copied from one, reads them as the same. | Test (TC-2072) |
| FR-156-AC-39 | In the pydantic and dataclass targets, a member whose value holds a sequence that states a `unique` constraint, in its own list or in a list that names it, or whose multiplicity states `unique`, refuses a document in which that sequence repeats an item with the pydantic error `unique_items_violated`, as the JSON Schema, Rust and TypeScript targets do. The member may be single, an element of a collection, typed by an alias of the sequence, a map value, or the item of another named sequence. Two items repeat when their wire values are the same, so a record that omits a member differs from one that writes it null, and a number written with an integral fraction is the same value as the integer. The constructor of each profile refuses such a repeat as validating a document does. A named sequence validated as a document root, an alias that states `unique` over such a sequence and is validated as a document root, or a sequence built as an instance and given to a model, is walked the same way. | Test (TC-2134, TC-2137, TC-2162) |
| FR-156-AC-40 | In the pydantic and dataclass targets, a member whose JSON Schema is an `allOf` of its type's `$ref` and its own restrictions (FR-100-AC-36), single, nullable or an element of a collection, refuses a document whose value breaks any restriction the member states, with the pydantic error `restated_constraint_violated`, in the restrictions `enumValues`, `pattern`, a grammar-backed or `date` or `date-time` `format`, `minLength`, `maxLength`, `minimum`, `maximum`, `exclusiveMinimum` and `exclusiveMaximum`. A pattern ends at the end of the text, so a value that ends in a line feed does not match a pattern that ends in `$`. A member whose restrictions one schema object holds beside its type's carries no such validator. | Test (TC-2210) |
| FR-156-AC-41 | In the pydantic and dataclass targets, a constructor-built instance of a record that has a member of FR-156-AC-40 is refused with `restated_constraint_violated` when a keyword argument breaks a restriction the member states, and in the dataclass target when a positional argument does; the validator holds only text and number values, and leaves any other value to the type check of the profile. | Test (TC-2210) |
| FR-156-AC-42 | In the pydantic and dataclass targets, a pattern the validator of FR-156-AC-40 reads as an ECMA-262 pattern has its `\cX` control escapes written as `\xHH` for Python's `re`, so `^\cJ$` matches a line feed; a pattern that `re` still cannot compile refuses every value of its member with `restated_constraint_violated` and never raises out of the validator. | Test (TC-2210, TC-2255) |
| FR-156-AC-43 | In the pydantic and dataclass targets, a member, single, nullable or an element of a collection, whose type lists its values and states a length, a pattern or a bound in the same document refuses a value that breaks it with `restated_constraint_violated`, as the producer's enumeration does not carry it. | Test (TC-2244) |
| FR-156-AC-44 | In the pydantic and dataclass targets, a member of a safe integer or float subject refuses a JSON string or a JSON boolean, and a member of a boolean subject refuses any other value, with the pydantic error `wire_malformed`, as the other targets do. | Test (TC-2245) |
| FR-156-AC-45 | In the pydantic and dataclass targets, a document root that is an enumeration, or an alias of one, stating a length, a pattern or a bound in its chain refuses a value that breaks it with `restated_constraint_violated`, as the producer's enumeration does not carry it. | Test (TC-2254) |
| FR-156-AC-46 | In the pydantic and dataclass targets, the validator of FR-156-AC-45 holds only the restrictions stated beside the values, not the values, so a value that is not a member fails with the profile's own enumeration error, and an enumeration whose only other restrictions are the implied safe-integer bounds gets no validator. | Test (TC-2258) |
| FR-156-AC-47 | Each current target independently admits both nonterminal and terminal snapshots with an explicitly supplied in-domain state and refuses an unknown, absent or null state. Rust admission retains the same wire field and state names. A terminal snapshot needs no predecessor or transition history. | Test (TC-2394) |
| FR-156-AC-48 | A generated Rust consumer cannot write the state field directly or borrow it mutably through the accessor. Two valid receivers with the same source state attempt the same declared inherited edge with a true guard. The receiver whose proposed state satisfies its ordinary subset rule commits the change and a retry returns `TRANSITION_NOT_DECLARED` from the new state. The receiver whose proposed state violates its subset rule returns `SUBSET_VIOLATION` and retains its value. Separate undeclared-trigger, undeclared-target and false-guard probes return their respective refusals and retain the receiver's value. | Test (TC-2395) |
| FR-156-AC-49 | A Rust fixture with all transition occurrences covered by checked mutation produces no transitions advisory and retains the guard advisory. Adding an unbound inheritor restores the transitions advisory for the shared transition. Among uncovered occurrences the advisory points to the first one with no generated check, including an abstract transition with no concrete receiver. It points to the first callable-only occurrence and names the helper if every uncovered occurrence has one, following FR-142-AC-8. On the fully bound fixture, TypeScript, JSON Schema and both Python profiles retain the transitions advisory. | Test (TC-2396) |
| FR-156-AC-50 | A document with transitions and without a state-field binding retains its existing generated package bytes and transition advisory in every target. | Test (TC-2396) |
| FR-156-AC-51 | In the pydantic and dataclass targets, a native `Date` or a declared `date` scalar that is the payload of a union case, a branch of an untagged union, a document root of its own or through aliases, or a value of a map that is a document root refuses the number `86400`, the text `86400`, a date-time and a day that does not exist, with the pydantic error `wire_malformed` for the value, as a member of a record does; a constructor refuses a number, bytes or a `Decimal` in its place and takes a `datetime.date`. An alias of such a union generates: where its own module writes the case or the branch that holds the day, the check is there too. | Test (TC-2686) |
| FR-156-AC-52 | In the pydantic and dataclass targets, a value of a native `Date` or a declared `date` scalar outside a `min`, `max`, `exclusiveMin` or `exclusiveMax` bound that its type's chain or its member states is refused, compared as days, with the pydantic error `bound_violated`, in a member that is required, optional, nullable or repeated, in a document root, a sequence item, a map value and the payload of a union case, whether read from a document or given to a constructor. A document root that lists its values refuses a listed day outside its bounds with `restated_constraint_violated`. A sequence of days is held to its form and its bounds in a list, a tuple, a set, a frozen set, a deque and a view of a `dict`, and a record or a map in any mapping its model reads; a generator or another iterator in the place of a sequence of days is refused with `wire_malformed`, whatever it yields. Not held are a record that pydantic reads from the attributes of an object (`from_attributes`), an instance built or changed without validation, and a union read through an alias whose generated class does not state its cases (see the limits below). | Test (TC-2688) |
| FR-156-AC-53 | In the pydantic and dataclass targets, a record and a union, tagged or untagged, that refer to each other generate, and a native `Date` that is a member of the record or a payload of the union is held to its form and its bounds at every depth, also when another union of the cycle has a case of the same name whose payload is no day. | Test (TC-2697) |

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-156-CON-1 | No target SHALL evaluate clause or guard text. | Correctness | Analysis |
| FR-156-CON-2 | Every target SHALL enforce a declared construct alike or refuse generation with one diagnostic. For a `stateField` binding, mutation enforcement follows FR-156-AC-49 and unsupported mutation surfaces retain their advisory. | Correctness | Test |

## Dependencies

[FR-057](./FR-057-generate-rust-constructors-that-enforce-field-constraints.md)
and [FR-066](./FR-066-generate-runtime-validators.md) define admission for Rust
and TypeScript, and [FR-136](./FR-136-register-the-python-backends-in-the-generation-seam.md)
for Python. [FR-141](./FR-141-carry-the-model-members-in-the-semantic-ir.md) and
[FR-142](./FR-142-declare-one-construct-per-object-type.md) define the members.
[FR-090](./FR-090-run-the-conformance-corpus-against-every-target.md) runs the
cross-target verdict fixture.

Limits of the generated targets: the Python targets do not enforce two constructs that the other targets enforce, a valid leap second and the year 0000, because the date library their models read rejects them; a semantic default is not applied by the readers of every target.

Limits on a `Date` in the Python targets: a record that a caller has pydantic
read from the attributes of an object (`from_attributes`), and an instance built
or changed without validation (`model_construct`, assignment), are not checked.
For an alias of an untagged union the producer writes only the branches that are
records, and for an alias of an alias of any union, or of an untagged union with
no record among its branches, a class with no member, whatever the payloads. Such
a model refuses the text of a day, and the class with no member takes any object
and drops its content unread. The union's own model and a direct alias of a
tagged union read and check the value.

