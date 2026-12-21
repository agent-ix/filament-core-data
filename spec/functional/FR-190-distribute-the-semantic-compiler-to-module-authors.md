---
id: FR-190
title: "Distribute the semantic compiler to module authors"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-006"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/US-010"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-052"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-136"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-158"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-171"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-040"
    type: "constrained_by"
---
# FR-190: Distribute the semantic compiler to module authors

## Description

The semantic compiler release SHALL include a versioned source archive that a
module author can install and run from a directory they control. The installation
includes the extracted compiler sources and generator support files. The author
works in a separate directory containing their module.

## Inputs

- An exact compiler candidate and its source archive staged under
  [FR-158](./FR-158-rehearse-the-semantic-compiler-release.md).
- An author workspace with TypeSpec declarations or a spec bundle and its
  module definitions.
- The host tools, dependency sources and locked versions declared by the
  candidate's installation guide.

## Outputs

- A release asset and acquisition instructions that identify its version,
  source revision and archive SHA-256.
- An installation guide with a host and prerequisite list, an authoring
  example, and instructions for using the generated outputs.
- Rehearsal evidence for the installed executable, author inputs, supported
  host and tool versions, and outputs used for verification.

## Behavior

- The installation guide SHALL give commands to obtain the selected release
  asset and check its expected SHA-256 before extracting it.
- If the archive digest differs from the expected digest, then the documented
  installation sequence SHALL stop before extraction.
- The installation guide SHALL identify at least one tested host by operating
  system and architecture.
- The installation guide SHALL give commands to install the compiler
  executable and its locked TypeSpec and Python generator prerequisites from
  the extracted tree using publicly obtainable dependencies on each declared
  host.
- The installation guide SHALL identify the dependencies downloaded during
  setup and the files the author must retain for the TypeSpec frontend and
  Python generator.
- The installation guide SHALL give an example showing how to write module
  inputs in a separate workspace, compile them, inspect the admitted IR and
  generate Rust, TypeScript, Python/Pydantic and JSON Schema outputs.
- The authoring example SHALL pass the author's explicit module roots to the
  spec-bundle route.
- The authoring example SHALL generate outputs through the existing public
  command and registered target profiles, including the qualified
  Python/Pydantic producer.
- When the release team evaluates a distribution candidate, the release team SHALL
  run the documented installation and authoring example for every advertised host.
- The rehearsal SHALL record the source archive digest, host architecture and
  tool versions, installed executable digest, module inputs and each route's
  result.
- If the author gives invalid module input, then the installed compiler SHALL
  return the CLI's established refusal and diagnostic behavior under
  [FR-052](./FR-052-provide-the-compiler-command-line.md).
- If a helper or prerequisite is unavailable, then the affected command SHALL
  exit unsuccessfully and identify the failed prerequisite or helper.
- While the publication disposition is on hold, the release team SHALL retain
  the distribution artifact and rehearsal locally according to
  [FR-158](./FR-158-rehearse-the-semantic-compiler-release.md) and
  [FR-171](./FR-171-qualify-the-supported-compiler-generation.md).

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-190-AC-1 | On every advertised host the guide identifies an exact asset by compiler version, source revision and SHA-256. The documented digest check fails on altered bytes before extraction. The matching archive installs with the documented host tools and locked dependencies, in a fresh environment without an original checkout, private package source or private credentials. | Test |
| FR-190-AC-2 | From a workspace outside the installation, the installed executable compiles a TypeSpec declaration and a spec bundle with its explicitly supplied module definitions. Inspect admits each IR as version 2.0.0. Each IR includes a field or type declared in the author workspace. The compiler and its dependencies use the installed tree for compiler support files. | Test |
| FR-190-AC-3 | Using IR from the author workspace, the guide's generation commands produce Rust, TypeScript and Python/Pydantic outputs and a JSON Schema. Separate consumers exercise a valid and an invalid value through the generated native interfaces or schema validator. The generated outputs admit the valid value and refuse the invalid value. | Test |
| FR-190-AC-4 | An invalid module input exits unsuccessfully, emits the expected diagnostic and leaves a pre-existing IR output byte-for-byte unchanged. Run separate probes with the required TypeSpec helper and Python producer unavailable in turn. Each affected command exits unsuccessfully and reports the unavailable helper or prerequisite. | Test |
| FR-190-AC-5 | The retained observations bind the installation and all author workflow results to one candidate archive, an installed executable, the named host and exact tool versions. A successful author workflow leaves the program qualification and publication disposition calculations under the established release gates. | Inspection |

## Dependencies

- [FR-052](./FR-052-provide-the-compiler-command-line.md) owns the compiler
  command contract.
- [FR-136](./FR-136-register-the-python-backends-in-the-generation-seam.md)
  owns the qualified Python route.
- [IT-001](../integration/IT-001-author-a-module-using-a-compiler-release.md)
  verifies the installed author workflow.
