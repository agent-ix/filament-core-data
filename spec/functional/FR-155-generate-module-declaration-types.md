---
id: FR-155
title: "Generate native module declaration types"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-019"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-149"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-046"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-050"
    type: "depends_on"
---
# FR-155: Generate native module declaration types

## Description

A module author needs a native type for the declaration record that Quire
extracts from each artifact or object. This record describes the declaration
itself. For example, an entity declaration carries field definitions, while an
instance of the entity carries values for those fields.

## Inputs

- A versioned module manifest with its artifact and object registries, record
  schemas, pinned imports and optional TypeSpec entry point and namespace.
- A generation request selecting a registered native target and a local set of
  schema documents identified by their exact published identifiers.

## Outputs

- One package per module version and selected target, with a mapping from
  module, registry and declaration name to its public native type.
- Source-located diagnostics for a rejected request.

## Behavior

- The compiler SHALL inventory both registries independently of the module's semantic exports.
- Where a declaration supplies a data schema, the compiler SHALL bind it to that inline or module-relative schema.
- Where a declaration omits its data schema, the compiler SHALL use its declared extraction contract and the shared Quire record shape.
- When a TypeSpec source is selected, the frontend SHALL lower declarations owned by the selected module namespace into semantic IR.
- When a schema bundle is selected, the frontend SHALL lower the module's declaration schemas into semantic IR under the module's package identity and version.
- The frontend SHALL resolve references exclusively from the supplied module and pinned dependencies.
- If a declaration has no unambiguous representable binding, then the compiler SHALL refuse the package and identify the declaration.
- The compiler SHALL pass the admitted IR through the existing target generation entry point.
- The generated codecs SHALL preserve the record's JSON values, member presence and array order through decoding and encoding.
- When a record property uses `anyOf` with one or more distinct branches of exactly `{"type":"string","const":<string>}`, the frontend SHALL lower the values in source order as a string choice.
- When a record property uses `anyOf` with exactly one bare schema reference and one `{"type":"null"}` branch in either order, the frontend SHALL mark the referenced field nullable while preserving its required or optional presence.
- If a property uses another `anyOf` form or combines it with a competing constraint, then the frontend SHALL refuse the declaration at the property path. The outer `anyOf` accepts the same annotations as a reference.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-155-AC-1 | Business 0.12.0 yields exactly 13 object mappings and no artifact mappings. Process 0.41.0 yields 18 artifact mappings and one object mapping. The artifact `Standard` and the object `standard` remain distinct. A helper schema adds no registration. | Test |
| FR-155-AC-2 | Lowering Business from `AgentIx.SpecObjects.Business` and from its JSON Schemas yields the same declaration identities, field types, presence and reference targets. Imported kernel declarations retain their exact external schema identifiers in the provider map. Their local helper types receive no module registry bindings. An unrelated namespace contributes no declarations. | Test |
| FR-155-AC-3 | Equivalent inline and file-backed data schemas produce the same record shape. A missing dependency, duplicate schema identifier, escaping path or ambiguous binding produces a located refusal without fetching a document or replacing existing output. | Test |
| FR-155-AC-4 | The generated Rust crate compiles. A consumer uses each mapped public type to deserialize and serialize its fixtures through Serde and passes the record comparisons below. | Test |
| FR-155-AC-5 | The generated TypeScript package and consumer compile under strict checking. Each mapped type passes runtime validation and the record comparisons below after JSON decoding and encoding. | Test |
| FR-155-AC-6 | Each generated Python profile imports and compiles. Its public models decode and encode every mapped type's fixtures and pass the record comparisons below. | Test |
| FR-155-AC-7 | Removing a type, omitting its only fixture, duplicating a mapping or substituting an untyped JSON value for a declaration causes the coverage check to fail with the affected module, registry, type and target. | Test |
| FR-155-AC-8 | A data schema property of type `array` whose `items` is the untyped schema `{}` lowers to a collection field that is not nullable. | Test (TC-2052) |
| FR-155-AC-9 | The ISO criticality choices lower to exactly low, medium and high. A nullable reference keeps its provider and presence in either order. Empty, repeated, mixed, constrained or malformed alternatives and competing siblings fail at the property. | Test (TC-2443) |

### FR-155-AC-4

The same fixture inventory and comparison apply to all three languages.
Derive expected keys from both input registries before invoking the compiler.
Run a separately identified consumer case for each key and target, including
both `python-pydantic-v2` and `python-dataclass`. Use all supplied declaration
records and at least one independently checked record per key. Compare decoded
JSON trees with the original records, ignoring only object member order and
insignificant JSON whitespace. Include optional fields both absent and present,
an explicit null where permitted, and an ordered multi-element list. Check
that dropping a required field fails validation.

## Dependencies

[Manifest bindings](./FR-149-type-the-module-manifest-registry-and-traceability-keys.md),
[TypeSpec lowering](./FR-046-lower-typespec-to-contract-ir.md) and
[IR admission](./FR-050-validate-and-normalize-the-emitted-ir.md) govern
the inputs. The fixtures use Business's semantic-core 0.4.5 references,
Quire's located 0.5.0 `RelationDecl` and Process's 0.4.4 references.
The Process `RoleSpec.record.json` example exercises an artifact declaration.
Module owners declare native targets and publish qualified packages alongside
their module releases. Compiler qualification uses local outputs only.
