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
  - target: "ix://agent-ix/filament-core-data/FR-071"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-099"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-136"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-155"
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

The semantic compiler release SHALL deliver a versioned command line bundle for
each advertised host. A module author outside the project unpacks it, runs one
setup command, and works in a separate directory that holds their module.

The bundle is built from the exact source archive staged under
[FR-158](./FR-158-rehearse-the-semantic-compiler-release.md). The first
advertised host is Linux x86-64.

## Rationale

The source is public, so a source archive would give an author nothing new. It
would also require Rust, Git, pnpm and Poetry before the first compile.

The bundle carries the locked TypeSpec, Biome and Python packages because
installing them on the author's host would need two more package managers and
network access. Node.js and Python stay host prerequisites: both are common,
and carrying them would add two runtimes whose security updates this project
would then have to ship.

A checksum delivered beside the bundle detects a damaged or altered download.
It gives no protection against someone who can replace the whole release.

## Inputs

- The exact compiler source archive staged under FR-158, with its locked Cargo,
  Node and Python dependencies.
- The author guide, `docs/author-a-module.md`, tracked in the same source
  revision.
- An author workspace with a TypeSpec package, or a spec bundle and its module
  definitions.

## Outputs

One release directory per compiler version, holding:

| File | Content |
|---|---|
| `semantic-compiler-<version>-x86_64-linux.tar.gz` | The bundle for Linux x86-64 |
| `semantic-compiler-<version>-source.tar` | The FR-158 source archive, which is also the corresponding source for the bundle |
| `SHA256SUMS` | The SHA-256 of both archives |

### Bundle content

| Part | Carried in the bundle | Host prerequisite |
|---|---|---|
| Commands | `semantic-compiler` and `module-declarations` ([FR-155](./FR-155-generate-module-declaration-types.md)) | None |
| TypeSpec frontend | The checker, the module bridge, and the locked TypeSpec compiler and JSON Schema emitter with their dependencies | Node.js 22 |
| TypeScript formatter | The locked Biome executable for the host and its configuration | None |
| Python producer | The Python backend, and the locked generator and Pydantic with their dependencies | CPython 3.13 |
| Licences | This project's licence, and a notice for each third-party component | None |

The download, verification and extraction also use `curl`, `sha256sum` and `tar`.
Rust, Git, pnpm, npm and Poetry are not prerequisites of the bundle. The type
checker and the test packages in the lockfiles are not carried, because no
bundled command uses them. The `project` command keeps its own prerequisites
and is outside the author workflow.

## Behavior

### Deliver the bundle

- The staging command SHALL build both commands from the extracted FR-158
  source archive and place them in the bundle with their support files.
- The staging command SHALL write `SHA256SUMS` from the archive digests that
  FR-158 records.
- The bundle and the guide SHALL refer to the release by compiler version. The
  digests are delivered beside the bundle, and the release tag
  `semantic-compiler-v<version>` identifies the source revision.
- The guide SHALL name the intended public location, the GitHub release of that
  tag in `agent-ix/filament-core-data`, and give one command that downloads the
  bundle and `SHA256SUMS` from it without credentials.
- While the publication disposition is on hold, the guide SHALL state that the
  public download is pending the publication decision.
- The guide SHALL advertise only a host for which the rehearsal staged a bundle
  and passed the author workflow.
- The guide SHALL state the lowest supported glibc version of each advertised
  Linux host.

### Verify and set up

- If the bundle's bytes differ from its `SHA256SUMS` entry, then the documented
  command sequence SHALL stop before extraction.
- The guide SHALL set up the bundle with one command, which binds the bundled
  Python packages to the author's CPython 3.13.
- The setup command SHALL download nothing.
- The bundled commands SHALL find every support file at run time relative to
  their own executable.
- When the author moves the unpacked directory after setup, the bundled commands
  SHALL work from the new location without another setup.
- The bundled commands SHALL start Node.js, Python and Biome without passing on
  the author's environment variables, except `PATH`.

### Author a module

- The guide SHALL give the commands to write a TypeSpec package and a spec bundle
  with its module definition in a separate workspace, compile each, inspect each
  IR, and generate the Rust, TypeScript, Python/Pydantic and JSON Schema outputs.
- The guide SHALL show how to use each generated output and name the tools that a
  consumer of that output needs.
- The guide SHALL give the command that prepares the author's module declarations
  with `module-declarations`.
- The guide SHALL list which prerequisite each command needs.

### Refuse and report

- If the author gives invalid input, then the bundled commands SHALL give the
  refusal, diagnostic and exit status of [FR-052](./FR-052-provide-the-compiler-command-line.md)
  and [FR-099](./FR-099-provide-the-extraction-frontend-command-line.md).
- If a prerequisite or a bundled support package is missing, then the affected
  command SHALL exit 1, write no output, and name what is missing.
- If the setup command has not been run, then Python generation SHALL name
  CPython 3.13 and the setup command.

### Carry licences

- The bundle SHALL carry a notice for each third-party component it
  redistributes, giving its name, version, licence and licence text.
- If a redistributed component has no licence on the reviewed list in
  `THIRD-PARTY-NOTICES.md`, then staging SHALL fail and name the component.

The bundle is AGPL-3.0-or-later. Distributing the executable obliges the
project to offer the corresponding source, which the source archive in the same
release directory provides. The carried components keep their own licences. The
npm packages are under MIT, ISC, BSD, Apache-2.0 or BlueOak-1.0.0 terms, and the
Python packages under MIT, BSD, Apache-2.0 or PSF-2.0 terms, except `pathspec`,
which is under MPL-2.0 and is carried unmodified in source form. The Rust crates
linked into the executables are covered by the same notices and reviewed list.

### Hold the release

- The FR-158 rehearsal SHALL run the author workflow of
  [IT-001](../integration/IT-001-author-a-module-using-a-compiler-release.md)
  on the staged bundle of every advertised host, using the commands read from the
  guide.
- The rehearsal SHALL record the outcome as an observation in the FR-158 receipt,
  bound to the bundle archive that the receipt names. This requirement adds no
  other evidence record.
- If the author workflow of an advertised host failed or has no recorded outcome
  for the staged bundle, then the release assessment SHALL hold the technical
  result and the release recommendation, naming the author workflow and the host.
- When a release has been published, the release team SHALL run the guide's
  download, verification and setup commands against the public location before
  announcing it.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-190-AC-1 | Staging writes the bundle, the source archive and `SHA256SUMS`. Each `SHA256SUMS` entry equals the digest FR-158 records for that archive. The set of hosts the guide advertises is not empty and equals the set of staged bundles. A guide that also advertises a host without a bundle is refused. | Test |
| FR-190-AC-2 | The guide's download command, run without credentials against a local server that holds only the release directory, fetches the bundle and `SHA256SUMS`. It fails when the bundle is absent. The guide's verification accepts the exact bundle, and one altered byte stops the sequence with no extracted file. The release assessment lists the public download as pending. | Test |
| FR-190-AC-3 | With an empty home directory, the network denied, the source tree and the build tree unreadable, and only the stated prerequisites on `PATH`, the guide's setup succeeds. After the unpacked directory is moved, both dialects compile, `module-declarations` runs, and the four targets generate the same bytes as before the move. Neither executable contains the path of its build directory. | Test |
| FR-190-AC-4 | With an unrelated Python environment active, and `PYTHONPATH`, `PYTHONHOME`, `NODE_PATH`, `NODE_OPTIONS` and `BIOME_BINARY` set to values that break an unprotected run, the setup, compile, declaration and generation commands succeed and give the same outputs as in AC-3. | Test |
| FR-190-AC-5 | In the author workspace the bundled compiler compiles the TypeSpec package and the spec bundle with its explicit module definition. `inspect` admits each IR as version 2.0.0, and each IR contains the type and the required field declared in that workspace. | Test |
| FR-190-AC-6 | `module-declarations` prepares the author's module from its schemas and from its TypeSpec source. Both results map the author's declared type, and `inspect` admits the IR of each. | Test |
| FR-190-AC-7 | Each of the two IR documents of AC-5 generates the Rust, TypeScript, Python/Pydantic and JSON Schema outputs. For each of the eight outputs a separate consumer accepts a valid value and refuses a value that breaks a rule the author declared. | Test |
| FR-190-AC-8 | Each input in the invalid input table gives the listed exit status and diagnostic, and leaves an existing IR output byte-for-byte unchanged. | Test |
| FR-190-AC-9 | Each case in the missing prerequisite table exits 1, writes no generated file or IR, and names the listed item in its message. With neither Node.js nor Python available, spec bundle compilation, `inspect`, and Rust and JSON Schema generation succeed. | Test |
| FR-190-AC-10 | The bundle carries this project's licence and a notice with licence text for every component that the FR-158 bill of materials lists for the bundle. Removing one notice, or giving a component a licence outside the reviewed list, fails staging and names the component. | Test |
| FR-190-AC-11 | With all other technical checks passing, a failed author workflow, an absent one, and one bound to a different bundle each hold the technical result and the recommendation, and the hold names the author workflow and the host. Removing a compile command from the guide makes the author workflow fail. With a passing author workflow and no program evidence, the program and publication results still hold. | Test |
| FR-190-AC-12 | The highest glibc symbol version that any native file in the bundle requires is no higher than the version the guide states for that host. | Test |
| FR-190-AC-13 | Before a published release is announced, the guide's download, verification and setup commands succeed against the public location without credentials. | Demonstration |

### FR-190-AC-8

| Dialect | Invalid input | Exit | Diagnostic |
|---|---|---|---|
| TypeSpec | A field whose type is not declared | 1 | `agent-ix.compiler.TYPESPEC_COMPILE_ERROR` at the field's file and line |
| Spec bundle | A document field whose type is not declared | 1 | `agent-ix.extraction-frontend.UNRESOLVED_TYPE_TOKEN` |
| Spec bundle | A module manifest without a `semantic` block | 2 | `agent-ix.extraction-frontend.MODULE_WITHOUT_SEMANTIC_BLOCK` naming the module |
| Spec bundle | A module manifest whose `semantic` block the engine refuses | 2 | `agent-ix.extraction-frontend.MODULE_REFUSED` at the manifest path |

### FR-190-AC-9

| Missing item | Command | Named in the message |
|---|---|---|
| Node.js on `PATH` | TypeSpec `compile` | Node.js |
| Node.js on `PATH` | `module-declarations --typespec` | Node.js |
| Bundled TypeSpec packages | TypeSpec `compile` | `@typespec/compiler` |
| Setup not run | `generate --target python-pydantic-v2` | CPython 3.13 and the setup command |
| Host Python removed after setup | `generate --target python-pydantic-v2` | CPython 3.13 and the setup command |
| Bundled Python generator package | `generate --target python-pydantic-v2` | `datamodel-code-generator` |
| Bundled Biome executable | `generate --target typescript` | Biome |

## Dependencies

- [FR-052](./FR-052-provide-the-compiler-command-line.md) and
  [FR-099](./FR-099-provide-the-extraction-frontend-command-line.md) own the
  compile and inspect contract, with their diagnostics and exit statuses.
- [FR-071](./FR-071-provide-the-generate-command-and-surface-fixtures.md) and
  [FR-136](./FR-136-register-the-python-backends-in-the-generation-seam.md) own
  generation and the qualified Python route.
- [FR-155](./FR-155-generate-module-declaration-types.md) owns what
  `module-declarations` accepts and returns. This requirement owns its delivery
  and how the bundled command finds its bridge.
- [FR-158](./FR-158-rehearse-the-semantic-compiler-release.md) owns the source
  archive, the receipt and the release recommendation.
- [FR-171](./FR-171-qualify-the-supported-compiler-generation.md) owns the
  program result, which a passing author workflow does not change.
- [IT-001](../integration/IT-001-author-a-module-using-a-compiler-release.md)
  verifies the author workflow.
