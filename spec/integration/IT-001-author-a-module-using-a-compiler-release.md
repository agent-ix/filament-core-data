---
id: IT-001
title: "Author a module using a compiler release"
type: IT
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-190"
    type: "verifies"
---
# IT-001: Author a module using a compiler release

## Objective

Verify that a module author can install the staged semantic compiler and use
its documented commands to produce usable artifacts from the author's own
declarations.

## Target Integration

The released source archive, locked host toolchains and dependencies, the
author's module workspace, and independent consumers of the generated Rust,
TypeScript, Python/Pydantic and JSON Schema outputs.

## Preconditions

Use a clean environment on a host type named in the installation guide. The
original compiler checkout is unavailable. Use the guide's public dependency
sources without private credentials. Keep the installer, author workspace and
generated-output consumers in separate directories.

## Inputs

- The exact staged compiler archive, version, source revision and expected
  digest, along with a copy containing altered bytes.
- A TypeSpec package and a spec bundle with module definitions written into the
  author workspace.
- A valid and invalid payload for an author-defined constraint, invalid module
  input and an existing IR output to check refusal behavior.

## Test Procedure

1. Follow the guide to verify and install the selected compiler artifact.
   - IT-001-SC-01: Altered bytes fail the documented check before extraction.
     The matching archive installs using the named host tools and dependencies.
2. Run the documented compile and inspect commands from the author workspace.
   - IT-001-SC-02: Each dialect produces admitted IR 2.0.0 containing the
     author-defined declaration.
3. Generate the four outputs from the compiled IR. Exercise each output using
   a separate consumer.
   - IT-001-SC-03: Each consumer accepts the valid value and rejects the
     invalid value through the generated interface or schema validator.
4. Compile the invalid module using the existing IR output path. Run the
   TypeSpec compile and Python generation commands separately with the helper
   needed by each command missing from the installation.
   - IT-001-SC-04: The invalid module is refused with the expected diagnostic
     and the output remains unchanged. Both missing helper probes produce an
     unsuccessful exit and a diagnostic identifying the failed prerequisite.
5. Record the archive, executable, host, versions, input identities and
   outcomes in the rehearsal evidence.
   - IT-001-SC-05: The release candidate in the evidence matches the artifact
     used for installation, compilation and generation.

## Expected Results

The staged compiler is usable by an outside author with the documented public
prerequisites. Compile and generation succeed from the author workspace.
Failure probes produce the documented unsuccessful outcomes. The rehearsal host
and results are bound to the tested candidate. Program qualification and
publication still follow the separately reviewed release process.
