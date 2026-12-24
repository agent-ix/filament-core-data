---
id: US-022
title: "Consume a data model from Java, C# and C99"
type: US
relationships:
  - target: "ix://agent-ix/filament-core-data/StR-001"
    type: "traces_to"
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "depends_on"
---
# [US-022] Consume a data model from Java, C# and C99

## Story

**As a** consumer whose program is written in Java, C# or C99
**I want** types generated from the data model by a generator of a known version
**So that** the JSON my program reads and writes is the JSON the model states,
and a rebuild on another host produces the same types.

## Context

The Java and C# exports run third-party generators over the model's JSON Schema.
The generator and its runtime are part of the output, so each is pinned by digest
([FR-193](../functional/FR-193-pin-the-typed-export-toolchain.md)). The C99 export
is the compiler's own. Its consumer may have no heap, so every type has a fixed
size ([FR-196](../functional/FR-196-bound-c99-types.md)).
