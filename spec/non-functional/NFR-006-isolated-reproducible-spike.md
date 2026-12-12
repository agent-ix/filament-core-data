---
id: NFR-006
title: "TypeSpec feasibility spike is isolated and reproducible"
type: NFR
quality_attribute: maintainability
verification_method: test
evidence:
  - kind: test_case
    ref: "test/typespec-feasibility.test.ts"
  - kind: analysis_report
    ref: "spikes/typespec-feasibility/evidence/validation.json"
relationships:
  - target: "ix://agent-ix/filament-core-data/spec/functional/FR-014"
    type: "constrains"
  - target: "ix://agent-ix/filament-core-data/spec/functional/FR-017"
    type: "constrains"
---
# [NFR-006] TypeSpec feasibility spike is isolated and reproducible

## Statement

The experiment SHALL run from exact locked dependencies in an isolated spike
directory, regenerate deterministically in a clean temporary output, and publish
or replace zero current schemas, packages, generated bindings, or consumers.

## Scope

- Applies to TypeSpec sources, custom emitter, generated experimental output,
  native compile fixtures, compatibility fixtures, commands, and evidence.
- Applies to the dependency and isolation boundaries of issue #4.

## Rationale

Since issue #27 promoted the prototype emitters into `src/compiler/`, the
spike's isolation means "changes nothing outside itself", not "imports nothing
outside itself": the runner now imports the promoted build interface and stamps
the historical generator identity so its retained evidence is unchanged, while
the emitter package and its `file:` dependency are gone.

The experiment exists to reduce architectural risk. Allowing it to become an
implicit production dependency or to overwrite the Avro baseline would create the
cutover before the decision gate has been reviewed.

## Measurement and Evaluation

| Metric | Target | Threshold | Method |
|---|---|---|---|
| Unpinned direct spike dependencies | 0 | 0 | lock/package inspection |
| Unexplained normalized differences across two clean runs | 0 | 0 | deterministic generation test |
| Package publications or registry/catalog mutations | 0 | 0 | release-state inspection |

## Verification

Tests run generation twice in separate temporary directories, compare normalized
manifests and inspect exact dependency versions. Inspect the experiment for
publication and canonical replacement commands. Use the original review diff
to check changes to current schemas, packages and consumers.

## Dependencies

- **Upstream**: [FR-014](../functional/FR-014-pin-typespec-experiment.md)
- **Downstream**: issue #4 merge gate
