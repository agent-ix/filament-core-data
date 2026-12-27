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
  - target: "ix://agent-ix/filament-core-data/FR-088"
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
would then have to ship. Node.js 26 is the current long-term support release.
Support for Node.js 22 ends on 2027-04-30.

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
| `semantic-compiler-<version>-source.tar` | The FR-158 source archive |
| `SHA256SUMS` | The SHA-256 of both archives |

### Bundle content

| Part | Carried in the bundle | Host prerequisite |
|---|---|---|
| Commands | `semantic-compiler` and `module-declarations` ([FR-155](./FR-155-generate-module-declaration-types.md)) | None |
| TypeSpec frontend | The checker, the module bridge, and the locked TypeSpec compiler and JSON Schema emitter with their dependencies | Node.js, major version 26 only |
| TypeScript formatter | The locked Biome executable for the host and its configuration | None |
| Python producer | The Python backend, and the locked Python packages listed below | CPython, version 3.13 only |
| Licences | This project's licence, and a notice for each third-party component | None |

The bundle carries these Python packages and no other: `annotated-types`,
`datamodel-code-generator`, `inflect`, `jinja2`, `markupsafe`, `more-itertools`,
`pydantic`, `pydantic-core`, `pyyaml`, `typeguard`, `typing-extensions` and
`typing-inspection`. The lockfile also gives the generator `argcomplete`, `black`,
`genson` and `isort`. The bundle carries neither these four nor a package that
only they need, because the qualified profiles read JSON Schema and use the
generator's built-in formatter.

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
- The bundle for Linux x86-64 SHALL run with glibc 2.35, and the guide SHALL
  state 2.35 as the lowest supported version.
- The two command executables SHALL contain no path of their build directory or
  Cargo home, and no path component that is the building user's name.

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
- The guide SHALL give the commands that prepare the author's module declarations
  with `module-declarations`, from the module's schemas and, with `--typespec`,
  from its TypeSpec source.
- For the `--typespec` route, the guide SHALL state the one version of the public
  npm package `@agent-ix/semantic-core` that goes with the bundle, and give the
  command that downloads it without credentials. Its `main.tsp` is the
  semantic-core input of that route. The bundle does not carry the package.
- The stated version SHALL be the release of the semantic-core source in the
  bundle's own source archive. That package names the TypeSpec version that the
  bundle carries.
- The bundle SHALL resolve each semantic-core schema reference made by an
  author's module schema through the embedded document with the exact
  versioned URI. The local candidate SHALL use semantic-core 0.4.6, with the
  38 indexed documents and all generated IDs and references under version
  0.4.6. The compiler SHALL keep the published semantic-core 0.4.5 package as
  a separate, immutable set of its 37 original documents and IDs. References
  SHALL resolve offline only within their matching version set.
- While the publication disposition is on hold, the guide SHALL state that the
  download of that version is pending the publication decision.
- The guide SHALL list which prerequisite each command needs.

### Refuse and report

- If the author gives invalid input, then the bundled commands SHALL give the
  refusal, diagnostic and exit status of [FR-052](./FR-052-provide-the-compiler-command-line.md)
  and [FR-099](./FR-099-provide-the-extraction-frontend-command-line.md).
- If a prerequisite or a bundled support package is missing, or a prerequisite
  has another version than the bundle content table states, then the affected
  command SHALL exit unsuccessfully, write no output, and name what it needs.
- A compiler that a developer builds to run from its source tree is not a bundle.
  It SHALL refuse a TypeSpec compile without Node.js, and accept Node.js of any
  major version.
- If a generation needs a Python package that the bundle does not carry, then
  `generate` SHALL exit unsuccessfully, write no output, and name that package.
- If the semantic-core package given to `--typespec` is for another TypeSpec
  version than the bundle carries, then `module-declarations` SHALL exit
  unsuccessfully, write no output, and name the semantic-core version and both
  TypeSpec versions. If the `package.json` beside the given `main.tsp` is absent,
  it SHALL name that file.
- If the setup command has not been run with CPython 3.13, then Python generation
  SHALL name CPython 3.13 and the setup command.

### Carry licences

- The bundle SHALL carry a notice for each component it redistributes from
  outside this repository, giving its name, version, licence and licence text.
  These are the linked Cargo packages, the npm packages, Biome, the Python
  packages, and the Rust standard library of the pinned toolchain.
- The notices for `quire-rs` and `ix-trace-rs` SHALL give each repository's public
  location and locked commit.
- If a redistributed component is not covered by the accepted licences below,
  then staging SHALL fail and name the component.

The bundle is AGPL-3.0-or-later. Distributing the executable obliges the
project to offer the corresponding source. That source is the source archive in
the same release directory, plus the public repositories `agent-ix/quire-rs` and
`agent-ix/ix-trace-rs` at the commits that the archive's `Cargo.lock` names. The
carried components keep their own licences.

### Accepted licences

This table is the only list of licences accepted in the bundle.

| Licence | Accepted for | Python classifier with the same meaning |
|---|---|---|
| MIT | Any component | MIT License |
| MIT-0 | Any component | None |
| Apache-2.0 | Any component | Apache Software License |
| BSD-2-Clause | Any component | None |
| BSD-3-Clause | Any component | BSD License |
| ISC | Any component | None |
| Zlib | Any component | None |
| BlueOak-1.0.0 | Any component | None |
| Unicode-3.0 | Any component | None |
| CC0-1.0 | Any component | None |
| PSF-2.0 | Any component | None |
| AGPL-3.0-or-later | `quire-rs` and `ix-trace-rs` only | None |

A component's licence is the one its own package metadata declares: the Cargo
manifest, the npm `package.json`, or the Python licence expression and, where
that is absent, the Python licence classifier. A component is accepted when the
listed licences satisfy its whole licence expression; a slash in an older Cargo
manifest means OR. The Rust standard library is under MIT or Apache-2.0,
and its notice is the library copyright file that the pinned toolchain ships.

### Compare the Python generation

- The rehearsal SHALL generate both Python targets from each IR 2.0.0 document of
  `fixtures/semantic/v1`, once with the staged bundle and once with the same
  executable and every package of the locked Python environment. A document is a
  JSON file, or the `ir` member of one.
- The rehearsal SHALL record, as an observation in the FR-158 receipt, the exit
  status for each document and target, and whether both runs gave the same exit
  status and the same files.
- If a result differs, no document generates for a target, or the receipt has
  no such observation, then the release assessment SHALL hold the technical result.
  The hold SHALL name the target and, for a difference, the document and the
  message of the bundled run. For an absent observation it SHALL name the
  comparison.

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
  download, verification, setup, semantic-core and `--typespec` commands against
  the public locations before announcing it.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-190-AC-1 | Staging writes the bundle, the source archive and `SHA256SUMS`. Each `SHA256SUMS` entry equals the digest FR-158 records for that archive. The set of hosts the guide advertises is not empty and equals the set of staged bundles. A guide that also advertises a host without a bundle is refused. | Test |
| FR-190-AC-2 | The guide's download command, run without credentials against a local server that holds only the release directory, fetches the bundle and `SHA256SUMS`. It fails when the bundle is absent. The guide's verification accepts the exact bundle, and one altered byte stops the sequence with no extracted file. The release assessment lists the public download as pending. | Test |
| FR-190-AC-3 | With an empty home directory, the network denied, the source tree and the build tree unreadable, and only the stated prerequisites on `PATH`, the guide's setup succeeds. After the unpacked directory is moved, both dialects compile, `module-declarations` runs, and the four targets generate the same bytes as before the move. | Test |
| FR-190-AC-4 | With an unrelated Python environment active, and `PYTHONPATH`, `PYTHONHOME`, `NODE_PATH`, `NODE_OPTIONS` and `BIOME_BINARY` set to values that break an unprotected run, the setup, compile, declaration and generation commands succeed and give the same outputs as in AC-3. | Test |
| FR-190-AC-5 | In the author workspace the bundled compiler compiles the TypeSpec package and the spec bundle with its explicit module definition. `inspect` admits each IR as version 2.0.0, and each IR contains the type and the required field declared in that workspace. | Test |
| FR-190-AC-6 | `module-declarations` prepares the author's module from its schemas and from its TypeSpec source, the latter with `main.tsp` of `@agent-ix/semantic-core`. That package is built from the bundle's source archive at the version the guide states, and served by a local server. The guide states one version only. Both routes use the guide's commands. Both results map the author's declared type, and `inspect` admits the IR of each. | Test |
| FR-190-AC-7 | Each of the two IR documents of AC-5 generates the Rust, TypeScript, Python/Pydantic and JSON Schema outputs. For each of the eight outputs a separate consumer accepts a valid value and refuses a value that breaks a rule the author declared. | Test |
| FR-190-AC-8 | Each input in the invalid input table gives the listed exit status and diagnostic, and leaves an existing IR output byte-for-byte unchanged. | Test |
| FR-190-AC-9 | Each case in the prerequisite table gives the listed exit status, writes no generated file or IR, and names the listed item in its message. A source tree build refuses a TypeSpec compile without Node.js and does not refuse Node.js of another major version. With neither Node.js nor Python available, spec bundle compilation, `inspect`, and Rust and JSON Schema generation succeed. | Test |
| FR-190-AC-10 | The bundle carries this project's licence and a notice with licence text for every component that the FR-158 bill of materials lists for the bundle, including the Rust standard library and Biome. The notices for `quire-rs` and `ix-trace-rs` give the commits in `Cargo.lock`. Removing one notice, or giving a component a licence that is not accepted for it, fails staging and names the component. | Test |
| FR-190-AC-11 | With all other technical checks passing, a failed author workflow, an absent one, and one bound to a different bundle each hold the technical result and the recommendation, and the hold names the author workflow and the host. Removing a compile command from the guide makes the author workflow fail. With a passing author workflow and no program evidence, the program and publication results still hold. | Test |
| FR-190-AC-12 | No native file in the bundle has a glibc version reference above 2.35, not counting references marked weak, and the guide states 2.35. A native file with a strong reference to a later version fails the check. | Test |
| FR-190-AC-13 | Before a published release is announced, the guide's download, verification, setup, semantic-core and `--typespec` commands succeed against the public locations without credentials. | Demonstration |
| FR-190-AC-14 | Neither command executable contains the path of its build directory, the path of the Cargo home, or the building user's name as a path component. | Test |
| FR-190-AC-15 | The Python packages in the bundle are exactly the listed ones. A package that is not listed and a listed package that is absent each fail staging, and the refusal names the package. | Test |
| FR-190-AC-16 | The comparison covers every IR 2.0.0 document of `fixtures/semantic/v1` for both Python targets, and each result is the same with the bundle and with the complete locked environment. A bundled run that fails or gives another file where the complete environment succeeds, a target for which nothing generates, and an absent observation each hold the technical result, and the hold names the target or the absent observation. | Test |
| FR-190-AC-17 | Staging the Linux x86-64 bundle from the locked pnpm layout copies the platform Biome executable reached through the package's pnpm link as a regular file inside the bundle. After the extracted source archive and its installed pnpm tree are unavailable, the executable in the bundle runs. Staging refuses a Biome link that resolves outside the extracted source archive and refuses an unrelated symlink; it does not relax the regular-file rule for other bundle inputs. | Test |
| FR-190-AC-18 | The compiled reader keeps separate versioned semantic-core sets: the exact 37 published 0.4.1 and 0.4.4 documents, the exact 37 published 0.4.5 documents, each with original bytes and IDs, and all 38 candidate 0.4.6 indexed documents with their regenerated 0.4.6 IDs. Every `$ref` resolves offline only within its matching version. `module-declarations` admits a module schema using `NotEnumValuesConstraint.json` under 0.4.6 and refuses that absent document under 0.4.1, 0.4.4 and 0.4.5; modules using existing 0.4.1, 0.4.4 and 0.4.5 declarations still resolve against their matching frozen sets. Unknown versions and cross-versioned documents fail lookup. Omitting or changing any indexed document fails the check. | Test |

### FR-190-AC-8

| Dialect | Invalid input | Exit | Diagnostic |
|---|---|---|---|
| TypeSpec | A field whose type is not declared | 1 | `agent-ix.compiler.TYPESPEC_COMPILE_ERROR` at the field's file and line |
| Spec bundle | A document field whose type is not declared | 1 | `agent-ix.extraction-frontend.UNRESOLVED_TYPE_TOKEN` |
| Spec bundle | A module manifest without a `semantic` block | 2 | `agent-ix.extraction-frontend.MODULE_WITHOUT_SEMANTIC_BLOCK` naming the module |
| Spec bundle | A module manifest whose `semantic` block the engine refuses | 2 | `agent-ix.extraction-frontend.MODULE_REFUSED` at the manifest path |

### FR-190-AC-9

| Case | Command | Exit | Named in the message |
|---|---|---|---|
| No Node.js on `PATH` | TypeSpec `compile` | 1 | Node.js 26 |
| No Node.js on `PATH` | `module-declarations --typespec` | 1 | Node.js 26 |
| Node.js of another major version | TypeSpec `compile` | 1 | Node.js 26 and the version found |
| Bundled TypeSpec packages missing | TypeSpec `compile` | 1 | `@typespec/compiler` |
| semantic-core package for another TypeSpec version | `module-declarations --typespec` | 1 | The semantic-core version, the TypeSpec version it needs and the bundled one |
| No CPython 3.13 on `PATH` | The guide's setup command | 127 | `python3.13` |
| Setup not run | `generate --target python-pydantic-v2` | 1 | CPython 3.13 and the setup command |
| Setup run with another Python version | `generate --target python-pydantic-v2` | 1 | CPython 3.13 and the setup command |
| Host Python removed after setup | `generate --target python-pydantic-v2` | 1 | CPython 3.13 and the setup command |
| Bundled Python generator package missing | `generate --target python-pydantic-v2` | 1 | `datamodel-code-generator` |
| Bundled `pydantic` package missing | `generate --target python-pydantic-v2` | 1 | `pydantic` |
| Bundled Biome executable missing | `generate --target typescript` | 1 | Biome |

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
