---
id: IT-001
title: "Author a module using a compiler release"
type: IT
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-190"
    type: "verifies"
  - target: "ix://agent-ix/filament-core-data/FR-158"
    type: "verifies"
---
# IT-001: Author a module using a compiler release

## Objective

Verify that a module author outside the project can obtain the compiler bundle,
set it up, and turn their own declarations into outputs that work, using only
the author guide.

## Target Integration

The staged command line bundle of
[FR-190](../functional/FR-190-distribute-the-semantic-compiler-to-module-authors.md),
the host's Node.js and CPython, the author's module workspace, and separate
consumers of the generated Rust, TypeScript, Python/Pydantic and JSON Schema
outputs.

## Preconditions

- The host is one the guide advertises.
- The bundle, the author workspace and each consumer have separate directories.
- Every step that downloads, sets up or runs the bundle has an empty home
  directory, no credentials, no package caches and no active Python environment.
  `PATH` holds only the prerequisites the guide states. The compiler checkout,
  the extracted source archive and the build directory are unreadable.
- Those steps have no network access, except in step 1.
- Each consumer in step 6 runs outside that isolation, in its own environment.
  Its toolchain and locked dependencies are supplied before the procedure starts.

## Inputs

- The staged release directory, served by a local server that refuses requests
  carrying credentials, and a copy of the bundle with one altered byte.
- The `@agent-ix/semantic-core` package, built from the source archive at the
  version the guide states and served in the same way.
- The commands of the author guide, read from the guide in the source archive.
- One valid and one invalid value for a rule the author declares in each
  dialect.
- The invalid inputs listed under FR-190-AC-8 and an existing IR output.

## Test Procedure

Steps 1 to 6 run the guide's own commands. The FR-158 rehearsal runs the whole
procedure.

1. Download the bundle, `SHA256SUMS` and the `@agent-ix/semantic-core` package
   from the local server.
   - IT-001-SC-01: All three files arrive without credentials. The bundle
     download fails when the server lacks the bundle.
2. Verify and extract the exact bundle, then the altered copy.
   - IT-001-SC-02: The exact bundle is extracted. The altered copy stops the
     sequence and no file is extracted.
3. Run the setup command, then move the unpacked directory.
   - IT-001-SC-03: Setup succeeds with the network denied. The later steps give
     the same outputs before and after the move.
4. Compile the TypeSpec package and the spec bundle, and inspect each IR.
   - IT-001-SC-04: Each IR is admitted as version 2.0.0 and contains the type
     and the required field the author declared.
5. Prepare the module declarations from the schemas. Repeat from the TypeSpec
   source with `main.tsp` of the downloaded `@agent-ix/semantic-core`.
   - IT-001-SC-05: Both results map the author's type to an admitted IR.
6. Generate the four outputs from each of the two compiled IR documents, and
   use each output in a separate consumer.
   - IT-001-SC-06: All eight consumers accept the valid value and refuse the
     invalid value.
7. Repeat steps 3 to 6 with an unrelated Python environment active and the
   variables of FR-190-AC-4 set.
   - IT-001-SC-07: The outputs equal those of the clean run.
8. Compile each invalid input over the existing IR output.
   - IT-001-SC-08: Each row of the FR-190-AC-8 table gives its exit status and
     diagnostic, and the existing output is unchanged.
9. Set up each case of the FR-190-AC-9 table in turn and run its command.
   - IT-001-SC-09: Each command gives the listed exit status, writes no output,
     and names the listed item.
10. Read the candidate receipt and assess the run.
    - IT-001-SC-10: The receipt holds the author workflow outcome bound to the
      staged bundle. The assessment has no hold for the author workflow, and the
      program and publication holds remain.
11. Stage the Linux x86-64 bundle from the locked pnpm dependency layout, then
    make the extracted source archive and its installed pnpm tree unavailable.
    Inspect the Biome executable in the staged bundle and run it. Repeat staging
    with the platform Biome link redirected outside the extracted source archive
    and with an unrelated bundle input replaced by a symlink.
    - IT-001-SC-11: The staged Biome executable is a regular file inside the
      bundle and runs while the source archive and pnpm tree are unavailable.
      Staging refuses both altered links, and no unrelated bundle input is
      accepted through a symlink.

## Expected Results

Every success criterion holds on every advertised host. A failure in any step is
recorded as a failed author workflow, and the release assessment holds.

## Notes

The hold for a failed, absent or mismatched author workflow is tested on retained
run fixtures under FR-190-AC-11, because a real failing release run would test
the same decision at a much higher cost. The download from the public location is
a separate demonstration under FR-190-AC-13.
