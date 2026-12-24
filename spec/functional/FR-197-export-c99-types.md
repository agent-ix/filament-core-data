---
id: FR-197
title: "Export C99 types"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-022"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-196"
    type: "depends_on"
---
# FR-197: Export C99 types

## Description

`generate --target c99` turns an admitted semantic IR document into C99 types
with a reader and a writer of the JSON the model states. It uses the C library
only and never the heap.

## Inputs

- A compiler request over the `c99` target

## Outputs

- `<package>.h` and `<package>.c`, the types and their tables
- `agx_runtime.h` and `agx_runtime.c`, which read, check and write by those tables

## Behavior

- A document the `rust` target refuses SHALL be refused with the same report.
- Each type SHALL have a decode, a validate and an encode function. The tables
  SHALL be constant data, and the runtime SHALL hold the only JSON code.
- A text SHALL be a length and its bytes. An optional or nullable member SHALL
  have an `agx_presence` that tells absent, null and present apart. A union
  SHALL be its kind and a C union of the payloads.
- An integer whose bounds fit `int64_t` SHALL be `int64_t`. A wider one SHALL be
  its decimal digits. The JSON form of an integer SHALL be that of FR-144.
- A member that closes a recursion SHALL be an index into a pool the caller owns.
- An unrestricted value and the unknown members of an open record SHALL be JSON text.
- A package whose document declares extensions, or whose request sets
  `stringBytes`, `rawJsonBytes` and `depth`, SHALL have a type of the extension
  envelope, and a function that decides one over the declared identities and
  admitted capabilities.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-197-AC-1 | The package compiles with `-std=c99 -pedantic -Wall -Wextra -Werror`, its header compiles as C++, and no object names an allocator. | Test |
| FR-197-AC-2 | Every instance generated Rust accepts is read and written back canonically equal, under the address and undefined-behaviour sanitizers. | Test |
| FR-197-AC-3 | Two generations are byte-identical and the manifest lists each file with its identities. | Test |
| FR-197-AC-4 | Hostile names and descriptions stay inside comments and string literals. | Test |

## Dependencies

- [FR-196](FR-196-bound-c99-types.md): the capacities of the types.
