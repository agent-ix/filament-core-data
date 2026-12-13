---
id: Task-142
title: "Check analytical, Markdown and Avro projections"
type: Task
status: todo
track: C
priority: P1
relationships:
  - { target: "ix://agent-ix/filament-core-data/Task-140", type: depends_on }
  - { target: "ix://agent-ix/filament-core-data/FR-151", type: references }
  - { target: "ix://agent-ix/filament-core-data/FR-151-AC-6", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/FR-151-AC-7", type: verifies }
  - { target: "ix://agent-ix/filament-core-data/FR-151-AC-8", type: verifies }
---
# Task-142: Check analytical, Markdown and Avro projections

## Scope

Resolve mapped fields through the admitted package. Keep the analytical schema, document loci and supplied-schema bridge independent of adoption decisions.

## Subtasks

- [ ] Walk only reachable references with an active path for cycle detection. Parse the emitted Arrow schema and reject unavailable tabular writers explicitly.
- [ ] Use parsed Markdown loci and an Avro codec to prove mappings against real inputs. Check reader compatibility and preserved authority without legacy bindings.

## Deliverables

Arrow schema, CSV, TSV and Parquet interfaces, Markdown mapping, supplied-schema Avro bridge and focused tests.

## Notes

The retired Avro package stays absent. Leave consumer storage and wire selection unchanged.
