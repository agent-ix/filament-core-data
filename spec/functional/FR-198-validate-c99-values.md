---
id: FR-198
title: "Validate C99 values"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-022"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-197"
    type: "depends_on"
---
# FR-198: Validate C99 values

## Description

The generated C refuses the values generated Rust refuses, with the same
registered code.

## Inputs

- JSON text, or a value of a generated C99 type

## Outputs

- Acceptance, or a status, a registered code where one exists, a reason, the
  JSON pointer and the byte offset

## Behavior

- Decode SHALL refuse what validate refuses. Validate SHALL also refuse a C value
  whose length, kind, presence or pool index is out of range.
- A pattern SHALL be the program FR-057 lowers, run over UTF-16 units in memory
  bounded by the program. It SHALL have no step limit: its time is bounded
  by the program size times the length of the text. Each proved validator SHALL have a C port, and a name
  without one SHALL refuse the request.
- A value the model may admit and the capacity does not hold SHALL be refused
  with `agent-ix.instance.CAPACITY_EXCEEDED`. A value beyond a bound of the model
  SHALL be refused as a constraint of the model.
- Integers, decimals and instants SHALL be compared exactly.
- The generated C SHALL refuse a repeated declared member or map key, malformed
  UTF-8 and trailing text.
- The generated C SHALL keep the repeated names of an object in an unrestricted
  value, as generated Rust does.
- Where unknown members of a record share a name, the generated C SHALL keep the
  last, as generated Rust does.
- The generated C SHALL refuse a number that no double holds, in an
  unrestricted value and among unknown members.
- The generated C SHALL count the order of object members when it compares
  unrestricted values.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-198-AC-1 | Every row of the target verdicts, the rows of Rust and TypeScript and the JSON instance cases gets the verdict and code generated Rust gives. | Test |
| FR-198-AC-2 | A value at each capacity is accepted and one past it is refused with its code, for text, bytes, items, map entries, nodes, depth and raw JSON. | Test |
| FR-198-AC-3 | The C matcher agrees with the Rust matcher on each pattern, and the port of `SourceLocusPath` with its constructor on every string up to length 5 of the probe alphabet. | Test |
| FR-198-AC-4 | Integers at, and one past, their bounds are decided exactly, within and beyond `int64_t`. | Test |

## Dependencies

- [FR-197](FR-197-export-c99-types.md): the types the values have.
- [FR-057](FR-057-enforce-constraints-in-generated-rust.md): the constraint checks and patterns.
