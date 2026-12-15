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
- A spec bundle whose operations carry `Fails: <Type>` under `## Operations`.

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
- A failure type is a type with instances a caller can receive: a record, union, enumeration, alias or native scalar. A native clock reference, a unit reference, an interface and a namespace are refused.
- The Rust reader, the TypeScript target reader and the oracle decide resolution, and the Rust reader decides `INVALID_FAILURE_TYPE`.
- For a spec bundle, the extraction frontend SHALL lower a quire-rs `Fails:` declaration to `fails.typeRef` using the bundle's existing type-token resolution and native scalar names. An operation without a `Fails:` declaration omits `fails`.
- When the IR reader refuses a spec-bundle failure type, the extraction frontend SHALL attach the authored type's source span to the diagnostic in the `INVALID_IR` cause. The operation's origin is its heading.
- A generated name that a document type or a name the Python package binds already holds is refused rather than shadowed.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-157-AC-1 | The schema admits an optional `fails` member holding one `typeRef` identity on an operation of a `2.0.0` document. | Test (TC-1973) |
| FR-157-AC-2 | The schema refuses an operation `fails` that carries a member other than `typeRef`, or a `typeRef` that is not an identity, with `SCHEMA_VIOLATION`. | Test (TC-1973) |
| FR-157-AC-3 | The Rust reader, the TypeScript target reader and the oracle each raise `UNRESOLVED_TYPE_REF` at the `typeRef` pointer of `fails` when `fails.typeRef` resolves to no declared type, import export or native type. | Test (TC-1974) |
| FR-157-AC-4 | The Rust reader raises `INVALID_FAILURE_TYPE` at the `typeRef` pointer of `fails` when `fails.typeRef` names a type whose construct shape is `interface` or `namespace`. | Test (TC-1974) |
| FR-157-AC-5 | The TypeSpec frontend lowers `@fails(T)` on an operation to `fails.typeRef` naming the identity of `T`. | Test (TC-1975) |
| FR-157-AC-6 | The TypeSpec frontend raises `DUPLICATE_DECORATOR` for a second `@fails` on one operation. | Test (TC-1975) |
| FR-157-AC-7 | The TypeSpec frontend refuses a `@fails` argument that is a literal or a value rather than a type with `INVALID_DECORATOR_ARGUMENT`. | Test (TC-1975) |
| FR-157-AC-8 | The TypeSpec frontend refuses a `@fails` argument that is an interface or a namespace with `UNSUPPORTED_DECLARATION`. | Test (TC-1975) |
| FR-157-AC-9 | The Rust target renders an interface operation that declares `fails` as `Result<R, F>`, or `Result<(), F>` when the operation declares no `returns`. | Test (TC-1976) |
| FR-157-AC-10 | The TypeScript target renders an interface operation that declares `fails` as `OperationResult<R, F>`, or `OperationResult<void, F>` when the operation declares no `returns`. | Test (TC-1977) |
| FR-157-AC-11 | The TypeScript target emits the `OperationResult` type only when some operation of the document declares `fails`. | Test (TC-1977) |
| FR-157-AC-12 | The Python target emits one `<F>Failure` exception class per failure type, carrying the failure as `.error`, in both Python profiles and for a failure type that is a record, a union, an alias or a native scalar. | Test (TC-1978) |
| FR-157-AC-13 | The Python target lists each operation that declares `fails` in an `OPERATION_FAILURES` table mapping it to its exception class. | Test (TC-1978) |
| FR-157-AC-14 | The Python target leaves the Protocol method signature of an operation that declares `fails` unchanged. | Test (TC-1978) |
| FR-157-AC-15 | For a document in which no operation declares `fails`, the Rust target generates the committed golden of the Rust deep backend test, the TypeScript target generates the committed golden of the TypeScript target test, and the Python failure pass returns the files the producer returned byte for byte. | Test (TC-1979) |
| FR-157-AC-16 | The semantic IR compatibility classifier (`compat.rs`) reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Test (TC-1980) |
| FR-157-AC-17 | The compiler compatibility classifier (`compatibility/semantic.rs`) reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Test (TC-1982) |
| FR-157-AC-18 | The TypeScript generation classifier (`typescript/classify.rs`) reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Test (TC-1983) |
| FR-157-AC-19 | The oracle compatibility classifier (`oracle.mjs`) reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Test (TC-1984) |
| FR-157-AC-20 | The JSON Schema target carries an operation's `fails` unchanged inside `x-agent-ix-operations`. | Test (TC-1981) |
| FR-157-AC-21 | The Rust target lists each operation that declares `fails` on a type it renders without trait methods in an `OPERATION_FAILURES` constant of the type's module, as an operation name and a failure type identity. | Test (TC-1976) |
| FR-157-AC-22 | The TypeScript target lists each operation that declares `fails` on a type it renders without interface methods in a `TYPE_OPERATION_FAILURES` constant, as an operation name and a failure type identity. | Test (TC-1977) |
| FR-157-AC-23 | The TypeScript target refuses a document type named `OperationResult` with `IDENTIFIER_COLLISION` at that type when an interface operation of the document declares `fails`, and accepts it when only operations of other types declare `fails`. | Test (TC-1985) |
| FR-157-AC-24 | The Python target returns state `invalid` with `BACKEND_CONTRACT_VIOLATION` and no files when the name of a generated exception class or of `OPERATION_FAILURES` is already bound by the generated construct module or the package root, including as an import. | Test (TC-1986) |
| FR-157-AC-25 | The Python package root exports `OPERATION_FAILURES` and each `<F>Failure` class beside the other construct tables. | Test (TC-1986) |
| FR-157-AC-26 | The Rust reader, the TypeScript target reader and the oracle each raise `UNRESOLVED_TYPE_REF` at the `typeRef` pointer of `fails` when `fails.typeRef` is the native clock reference or a unit reference. | Test (TC-1987) |
| FR-157-AC-27 | Spec-bundle `Fails:` rows for `SaveRejected`, `Float32` and `Float64` lower the same `fails` members as the equivalent TypeSpec `@fails(T)` decorators. A failure-bearing operation retains its heading as its source origin. An operation without a `Fails:` row has the same IR as before. | Test (TC-2380) |
| FR-157-AC-28 | A spec-bundle lift with an unknown or non-instantiable `Fails:` type writes only diagnostics. The `INVALID_IR` cause has `UNRESOLVED_TYPE_REF` for an unknown type or `INVALID_FAILURE_TYPE` for an interface or namespace, with the byte span of the authored type name. | Test (TC-2381) |

## Change record

PLAT-2280 adds the spec-bundle route in FR-157-AC-27 and FR-157-AC-28.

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
