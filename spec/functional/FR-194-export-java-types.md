---
id: FR-194
title: "Export Java types"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-022"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-193"
    type: "depends_on"
---
# FR-194: Export Java types

## Description

`generate --target java` turns an admitted semantic IR document into a Java
package whose types read and write the JSON the model states, through Jackson.

## Inputs

- A compiler request over the `java` target

## Outputs

- `src/main/java/<package>/*.java`, where `<package>` is `ix.` followed by the
  segments of the IR package identity
- `pom.xml`, naming the Jackson version the types run with

## Behavior

- The export SHALL project the document to its JSON Schema bundle, set each
  member's Java type in that bundle, and run jsonschema2pojo over the record
  documents. Each other document and each support class SHALL be written by
  the compiler as a whole file. No generated text SHALL be edited.
- Every document of the bundle SHALL have a class of its name. A union SHALL be
  a sealed interface with one record per variant, told apart by `kind`; a string
  enumeration SHALL be a Java enum; a scalar, sequence or map document SHALL be
  a record around its value.
- A nullable member SHALL be `Nullable<T>`: absent is a Java null reference and
  an explicit null is `Nullable.nil()`.
- An integer SHALL be `BigInteger`, a number `BigDecimal`, and `date`,
  `date-time`, `uuid`, decimal and byte text SHALL be `String`, exactly as
  written. An unrestricted value SHALL be `JsonNode`.
- A member whose own restrictions make it a wide integer over a safe integer
  type SHALL be `String`, the wire form of the member (FR-144).
- No field, list element or map value SHALL be typed `Object`, except the
  extra members of a record that preserves unknown members.
- The package SHALL carry a mapper that refuses a fraction read as an integer,
  a number or boolean read as text, a duplicate member and trailing tokens.
- A document name that cannot name a class of the package, a member name that
  holds `\u`, and a reference that names no document of the bundle, SHALL be
  refused with no file written.
- A constraint the JSON Schema bundle cannot state SHALL be reported without
  blocking, because the Java types enforce no constraint.
- The export SHALL run only a toolchain that passes the FR-193 verification,
  and SHALL report `unavailable` when it does not pass.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-194-AC-1 | Every record, union, enumeration, scalar, sequence and map document has a class of its name, and the whole package compiles. | Test |
| FR-194-AC-2 | A union is read and written by its `kind`, with and without a payload. | Test |
| FR-194-AC-3 | Every instance that the target verdicts, the rows of Rust and TypeScript and the instance cases accept is read and written back canonically equal; absent, explicit null, exact integers and exact number text stay distinct. | Test |
| FR-194-AC-4 | The generator writes exactly the record classes and no file is edited after it. | Inspection |
| FR-194-AC-5 | The output manifest lists each file with the identity it declares. | Test |
| FR-194-AC-6 | Hostile names and descriptions stay inside comments and string literals, and a name no class can take refuses the request with no file written. | Test |
| FR-194-AC-7 | The `java`, `javac` and jsonschema2pojo that run report the versions the lock pins. | Test |
| FR-194-AC-8 | A document with a constraint the JSON Schema target refuses still exports, with a non-blocking report of the constraint. | Test |

## Dependencies

- [FR-193](FR-193-pin-the-typed-export-toolchain.md): the pinned JDK, generator and runtime jars.
- The JSON Schema projection of the document.
