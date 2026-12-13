---
id: FR-157
title: "Declare typed operation failures"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-006"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-028"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-050"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-051"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-053"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-054"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-064"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-100"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-136"
    type: "depends_on"
---
# FR-157: Declare typed operation failures

## Description

An operation can declare the one type it fails with. Each generated target maps
that declaration to its language's own failure channel, so a consumer sees the
failure type in the operation's signature where the language can express it.
An operation that declares no failure keeps the signature it has today.

Several failures are authored as one union or enumeration type, so every target
maps a single type.

## Inputs

- A semantic IR document at `contractVersion` `2.0.0` whose operations carry an
  optional `fails` member holding a `typeRef`.
- A TypeSpec source whose operations carry `@fails(T)`.

## Outputs

- Reader diagnostics for an unresolved failure type or a failure type that has
  no instances.
- Rust, TypeScript and Python output in which each declared failure is a typed
  failure channel, and JSON Schema output that carries the declaration.
- A `breaking` compatibility classification when a declaration changes.

## Behavior

- The IR SHALL name the failure type by identity, as `returns` names a return type.
- The contract version SHALL stay `2.0.0`; `fails` is an optional member.
- Rust SHALL render a declared failure as `Result<R, F>`.
- TypeScript SHALL render a declared failure as `OperationResult<R, F>`.
- Python has no checked exceptions, so the Python mapping is a runtime convention that no type checker enforces.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-157-AC-1 | The schema admits an optional `fails` member holding one `typeRef` identity on an operation of a `2.0.0` document. | Test (TC-1973) |
| FR-157-AC-2 | The schema refuses an operation `fails` that carries a member other than `typeRef`, or a `typeRef` that is not an identity, with `SCHEMA_VIOLATION`. | Test (TC-1973) |
| FR-157-AC-3 | The Rust reader, the TypeScript reader and the oracle each raise `UNRESOLVED_TYPE_REF` at the `typeRef` pointer of `fails` when `fails.typeRef` resolves to no declared type, import export or native type. | Test (TC-1974) |
| FR-157-AC-4 | The Rust reader and the TypeScript reader each raise `INVALID_FAILURE_TYPE` at the `typeRef` pointer of `fails` when `fails.typeRef` names a type whose construct shape is `interface` or `namespace`. | Test (TC-1974) |
| FR-157-AC-5 | The TypeSpec frontend lowers `@fails(T)` on an operation to `fails.typeRef` naming the identity of `T`. | Test (TC-1975) |
| FR-157-AC-6 | The TypeSpec frontend raises `DUPLICATE_DECORATOR` for a second `@fails` on one operation. | Test (TC-1975) |
| FR-157-AC-7 | The TypeSpec frontend refuses a `@fails` argument that is a literal or a value rather than a type with `INVALID_DECORATOR_ARGUMENT`. | Test (TC-1975) |
| FR-157-AC-8 | The TypeSpec frontend refuses a `@fails` argument that is an interface or a namespace with `UNSUPPORTED_DECLARATION`. | Test (TC-1975) |
| FR-157-AC-9 | The Rust target renders an interface operation that declares `fails` as `Result<R, F>`, or `Result<(), F>` when the operation declares no `returns`. | Test (TC-1976) |
| FR-157-AC-10 | The TypeScript target renders an interface operation that declares `fails` as `OperationResult<R, F>`, or `OperationResult<void, F>` when the operation declares no `returns`. | Test (TC-1977) |
| FR-157-AC-11 | The TypeScript target emits the `OperationResult` type only when some operation of the document declares `fails`. | Test (TC-1977) |
| FR-157-AC-12 | The Python target emits one `<F>Failure` exception class per failure type, carrying the failure as `.error`. | Test (TC-1978) |
| FR-157-AC-13 | The Python target lists each operation that declares `fails` in an `OPERATION_FAILURES` table mapping it to its exception class. | Test (TC-1978) |
| FR-157-AC-14 | The Python target leaves the Protocol method signature of an operation that declares `fails` unchanged, so no type checker verifies the declared failure. | Test (TC-1978) |
| FR-157-AC-15 | Each of the Rust, TypeScript and Python targets generates, for a document in which no operation declares `fails`, output byte-identical to the output it generated before this requirement. | Test (TC-1979) |
| FR-157-AC-16 | The semantic IR compatibility classifier reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Test (TC-1980) |
| FR-157-AC-17 | The compiler compatibility classifier reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Test (TC-1980) |
| FR-157-AC-18 | The TypeScript generation classifier reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Test (TC-1980) |
| FR-157-AC-19 | The oracle compatibility classifier reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Test (TC-1980) |
| FR-157-AC-20 | The JSON Schema target carries an operation's `fails` unchanged inside `x-agent-ix-operations`. | Test (TC-1981) |
| FR-157-AC-21 | The Rust target lists each operation that declares `fails` on a type it renders without trait methods in an `OPERATION_FAILURES` constant of the type's module, as an operation name and a failure type identity. | Test (TC-1976) |
| FR-157-AC-22 | The TypeScript target lists each operation that declares `fails` on a type it renders without interface methods in a `TYPE_OPERATION_FAILURES` constant, as an operation name and a failure type identity. | Test (TC-1977) |

## Dependencies

[Operations in the IR](./FR-028-represent-relationships-operations-and-clauses.md),
[IR admission](./FR-050-validate-and-normalize-the-emitted-ir.md) and
[IR evolution](./FR-051-diff-and-evolve-the-semantic-ir.md) govern the member.
[The TypeSpec vocabulary](./FR-053-declare-the-typespec-semantic-vocabulary.md)
governs the decorator, and the Rust, TypeScript, JSON Schema and Python
mappings follow [FR-054](./FR-054-map-the-semantic-ir-to-rust-serde-declarations.md),
[FR-064](./FR-064-lower-ir-type-definitions-to-typescript.md),
[FR-100](./FR-100-map-semantic-ir-to-json-schema.md) and
[FR-136](./FR-136-register-the-python-backends-in-the-generation-seam.md).
