---
id: TC-2501
title: "Verify modeled member closure and open default values"
type: TC
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-088"
    type: "verifies"
---
# TC-2501: Verify modeled member closure and open default values

## Description

Verify the structural boundary in
[FR-088-AC-20](../functional/FR-088-ship-the-modular-kernel-json-schema.md).

## Test Procedure

Use the archived pinned Node/Ajv validator and register the exact indexed
schema set. Read the locked Ajv version from the document of the project in
`pnpm-lock.yaml`, which can follow a document for pnpm itself. Validate `PAR-0006` and the two single-member mutations `PAR-0010`
at `/extra` and `PAR-0114` at `/target/extra`. Retain the keyword, schema path,
instance path and parameters for the closure errors. For the nested mutation,
locate the error for the selected `KernelScalar` envelope.

Start with valid `PAR-0015`. Replace only the declared `DefaultDecl.value`
with an object containing nested JSON. Then add an undeclared sibling and
validate again. Keep these probes distinct from the `PAR-0011` and `PAR-0014`
DecimalPolicy matrix observations.

## Expected Results

The original TypeRef validates. The two single-member mutations are refused
and their closure diagnostics locate the respective added members. Structural
validation accepts and preserves the nested value of the declared property.
The enclosing declaration rejects the extra sibling at its locus.
