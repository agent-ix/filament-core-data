---
id: FR-196
title: "Bound C99 types"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-022"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-054"
    type: "depends_on"
---
# FR-196: Bound C99 types

## Description

Every C99 type has a fixed size. The export takes each capacity from the model
or from the request, and refuses a member that neither bounds.

## Inputs

- A compiler request over the `c99` target, with `backend.options.c99Bounds`

## Outputs

- A capacity for each text, byte, sequence, map, unrestricted and recursive member
- Blocking diagnostics for the members without one

## Behavior

- `c99Bounds` SHALL take the defaults `stringBytes`, `bytes`, `items`,
  `mapEntries`, `depth`, `nodes` and `rawJsonBytes`, the limit `maxStructBytes`,
  and `overrides`, which gives the same capacities, without `depth`, to one
  semantic identity. Another key, or an identity the document does not have,
  SHALL be an error.
- The capacity of a member SHALL be its override, else the bound the model
  states, else the default of the request. An override above the model's bound
  SHALL be refused.
- The model bounds a member by `maxLength` (four bytes a code point), the upper
  multiplicity, the longest `enumValues` text, a fixed format, a pattern whose
  program has no loop, integer bounds, and decimal precision and scale.
- A member with no capacity SHALL be refused with
  `agent-ix.c99.UNBOUNDED_MEMBER`. One request SHALL name every such member.
- `nodes` SHALL be the pool size of a recursive type and `depth` the nesting the
  reader admits. A model with no recursion and no unrestricted value states its
  own depth.
- A type larger than `maxStructBytes` SHALL be refused, naming the members that
  lead to its size.
- `generate --target c99 --c99-bounds <file>` SHALL set `c99Bounds`. The flag
  with another target SHALL be an error.
- The header SHALL state each capacity and whether the model or the request set it.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-196-AC-1 | Each source of a capacity gives the capacity it states, in the order override, model, default. | Test |
| FR-196-AC-2 | A document with unbounded members is refused with no file, and one report names each member. | Test |
| FR-196-AC-3 | An override above the model's bound, an unknown key and a type above `maxStructBytes` are refused. | Test |
| FR-196-AC-4 | A model with a plain string is refused from the command line without `--c99-bounds` and generates with it. | Test |

## Dependencies

- [FR-054](FR-054-map-the-semantic-ir-to-rust-serde-declarations.md): the types and constraints the capacities belong to.
