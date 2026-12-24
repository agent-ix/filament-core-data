---
id: FR-195
title: "Export C# types"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-022"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-193"
    type: "depends_on"
---
# FR-195: Export C# types

## Description

`generate --target csharp` turns an admitted semantic IR document into a .NET
project whose types read the JSON the model states, through Corvus.JsonSchema,
and check it against the model's JSON Schema.

## Inputs

- A compiler request over the `csharp` target

## Outputs

- `<Namespace>.csproj`, `packages.lock.json` and `*.cs`, where `<Namespace>` is
  `Ix.` followed by the segments of the IR package identity

## Behavior

- The export SHALL project the document to its JSON Schema bundle and run
  `corvusjson config` with every document of the bundle as a root type, each
  listed under its `$id`. No generated text SHALL be edited.
- Every document of the bundle SHALL have a type of its name. A document whose
  name is a C# keyword, a namespace segment, or a name the generated types use
  for a member or a helper (for example `Kind`, `Match` or `Regex`) SHALL have
  the type `<Name>Model`.
- Each variant of a union SHALL be a document of its own, named `<Union><Variant>`, so that its
  type has a stable name. A nullable member keeps its `anyOf` with `null`.
- The bundle SHALL otherwise be changed only where no verdict changes. A
  document the generator would fold into a built-in type (a bare string,
  boolean, format or unrestricted value) SHALL get an `allOf` that asserts
  nothing. A line terminator in a title, description, comment or example SHALL
  be written as a line feed, so that the text stays in its comment. A `default`
  SHALL be left out, so that an absent member stays absent.
- The package SHALL also have a type of the semantic-IR extension envelope,
  from its definition in the IR contract.
- `EvaluateSchema()` of a type SHALL give the verdict the JSON Schema of the
  document gives, with `format` asserted.
- The typed accessors of a type SHALL give every part of a value it read, so
  that the value can be written again canonically equal.
- The project SHALL name the runtime package of the generator's version and
  carry a package lock, so that a restore in locked mode takes exactly the
  locked packages.
- A document name that is no identifier, two names that differ only in case, and
  a reference that
  names no document of the bundle, SHALL be refused with no file written.
- A constraint the JSON Schema bundle cannot state SHALL be reported without
  blocking.
- The export SHALL run only a toolchain that passes the FR-193 verification,
  and SHALL report `unavailable` when it does not pass.
- The generator's cache file SHALL NOT be part of the package.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-195-AC-1 | Every document of the bundle has a type of its name, and the whole package restores in locked mode and compiles. | Test |
| FR-195-AC-2 | A union is read by its `kind`, and each variant has a named type. | Test |
| FR-195-AC-3 | Every instance that the target verdicts, the rows of Rust and TypeScript and the instance cases accept is rebuilt from typed accessors canonically equal. | Test |
| FR-195-AC-4 | No file of the generator is edited after it, beyond the licence line before it. | Inspection |
| FR-195-AC-5 | Hostile names and descriptions stay inside comments and string literals, and a name no type can take refuses the request with no file written. | Test |
| FR-195-AC-6 | The output manifest lists each file with the identity it declares. | Test |
| FR-195-AC-7 | The `dotnet`, generator and runtime packages that are used have the versions the lock pins. | Test |
| FR-195-AC-8 | `EvaluateSchema()` equals the `json-schema` verdict on every decided row of the target verdicts. | Test |

## Dependencies

- [FR-193](FR-193-pin-the-typed-export-toolchain.md): the pinned SDK, generator and runtime packages.
- The JSON Schema projection of the document.
