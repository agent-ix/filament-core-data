---
id: FR-191
title: "Package and verify native module declarations"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-019"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-155"
    type: "depends_on"
---
# FR-191: Package and verify native module declarations

## Description

A module maintainer needs the generated declaration types of a module release as
archives that a Rust, TypeScript or Python project can install. A consumer needs
to know which module release and which compiler produced an archive. One tool,
`module-package`, packs and checks the archives of every module.

## Inputs

- The module's npm archive, which holds its manifest and schemas.
- For a published archive, the npm registry record of that version.
- The module repository, with `native/declarations.json`: the schema providers,
  one sample record per declaration and the pinned presence codec wheel.
- The compiler checkout that the tool was built from.
- For publication review, an expected `native-release.json` digest and the
  module identity, release version, module commit and compiler commit reviewed
  for the staged assets.

## Outputs

- One bundle per module release: a Rust crate, an npm package, one Python wheel
  with the Pydantic v2 and dataclass profiles, the pinned platform codec wheel,
  and `native-release.json`, which records the provenance, the tools and each
  archive's checksum and members.
- The presence codec wheel, built once for all modules.
- A refusal that names the check that failed.

## Behavior

- The tool SHALL lower the declarations of the npm archive under the release version in the archive's `package.json`.
- When a registry record is given, the tool SHALL accept the archive only if the bytes match the record's SHA-512 integrity value and the record names the archive's package and version.
- When a registry record is given, the tool SHALL build only from unmodified module and compiler checkouts, with the module checkout at the record's commit.
- When no registry record is given, the tool SHALL mark the bundle as local and use the release part of the archive's version.
- The tool SHALL require one sample for each declaration.
- If the module's schema refuses a sample, then the tool SHALL refuse the module.
- The packed TypeScript package SHALL contain compiled modules and type declarations in place of the generated sources.
- The packed wheel SHALL accept each Pydantic 2 release from 2.12.5.
- The packed wheel SHALL name the presence codec in its `dataclass` extra.
- Each package SHALL contain the provenance that the bundle records.
- The tool SHALL verify archives by installing them in a new consumer that holds no generated source.
- `module-package inspect-publication` SHALL check a staged bundle without
  unpacking, installing or executing its packages. It SHALL verify the exact
  reviewed `native-release.json` digest, all three package archive digests and
  the codec wheel digest, then require the expected module identity, published
  nonzero release version, module commit and compiler commit. It SHALL refuse
  local or modified producer metadata. Its output SHALL state that this is a
  metadata inspection and does not replace full producer verification.
- If a check fails during packing, then the tool SHALL write no bundle.
- If a check fails, then the tool SHALL name that check in its refusal.
- The tool SHALL publish nothing.

The two JSON files are private to the tool. One declared type writes and reads
each of them. Modules and release workflows call the tool and do not parse the files.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-191-CON-1 | The declarations check SHALL need no Node or Python installation. | Portability | Test |
| FR-191-CON-2 | Verification SHALL compute the expected names, versions and inventory from the npm archive, independently of the bundle. | Integrity | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-191-AC-1 | The declarations check of a module directory passes for a complete sample inventory. It is refused, naming the registry and entry, for a declaration without a sample, a sample without a declaration, a sample that the schema refuses and a listed refusal that the schema accepts. It runs with neither Node nor Python on the path. | Test (TC-2611) |
| FR-191-AC-2 | A published archive is refused when one byte differs from the registry integrity value, the registry record names another package or version, the module checkout is at another commit, or the checkout is modified. A matching archive records its download address and commit. An archive without a registry record is recorded as local, and version `0.0.0-managed` becomes `0.0.0`. | Test (TC-2612) |
| FR-191-AC-3 | The three archives carry the names derived from the module identity, the release version and the FR-024 license. The npm package exports only `.js` and `.d.ts` files. The wheel holds both profiles, requires `pydantic>=2.12.5,<3` and names the codec in its `dataclass` extra. | Test (TC-2613) |
| FR-191-AC-4 | The Rust, strict TypeScript, Pydantic v2 and dataclass types installed from the archives return each sample unchanged. They do the same for each record that differs from a sample by one absent or null member at any depth and that the module's schema accepts. Each refuses a record without its first required member. | Test (TC-2614) |
| FR-191-AC-5 | In the dataclass profile, a member that was absent when a record was decoded and is assigned afterwards appears in the encoded record, at any depth. | Test (TC-2614) |
| FR-191-AC-6 | Verification refuses a bundle and names the check: `checksum` for one changed byte in an archive, `missing-archive` for a removed one, `identity` for another module's archive with a correct new checksum, `contents` for an unrecorded member, `provenance` for a package whose provenance differs, and `inventory` for an archive rebuilt without one declaration and with a correct new checksum. | Test (TC-2615) |
| FR-191-AC-7 | The bundle and each package record the module identity, release and contract versions, module commit, npm archive digests and origin, compiler commit and compiler digest. | Test (TC-2613) |
| FR-191-AC-8 | Two builds of the same input in different directories with the same tools produce byte-identical bundles. | Test (TC-2616) |
| FR-191-AC-9 | The codec wheel carries the version of its crate and the tag of its interpreter and platform. A build with a codec wheel that differs from the module's pin is refused with the check `codec`, and so is a published build without a pin. | Test (TC-2617) |
| FR-191-AC-10 | An unknown member in `native/declarations.json` or `native-release.json` is refused. | Test (TC-2618) |
| FR-191-AC-11 | Publication inspection accepts a digest-bound `NativeRelease` for the expected published module/version/source/compiler, with exactly the recorded crate, npm tarball, Python wheel and codec wheel present; it refuses a changed manifest or asset, an extra or missing asset, mismatched identity/version/source/compiler, modified or local producer metadata, and the 0.0.0 demo release. It does not unpack, install or execute package contents, and its CLI output says metadata inspection does not replace full producer verification. | Test (TC-2619) |

## Dependencies

[Module declaration types](./FR-155-generate-module-declaration-types.md) governs
lowering and the generated types. [The crate manifest](./FR-056-emit-the-generated-rust-crate.md)
and [the TypeScript package](./FR-065-generate-the-esm-package-and-export-surface.md) govern
the generated files. Checksums inside a bundle do not detect the replacement of the
whole bundle. That needs a signature from the release run, which is outside this requirement.
