---
id: FR-151
title: "Validate governed representation projections"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-022"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-023"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-024"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-025"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-138"
    type: "depends_on"
---
# FR-151: Validate governed representation projections

## Description

The compiler SHALL produce a validated projection for one selected representation
at a named boundary. The projection qualifies artifacts for inspection and testing.
Consumer adoption and changes to persisted data require separate decisions.

## Inputs

- A source package and its selected exports, an explicit mapping and profile,
  a named consuming boundary, and the target version.
- For official schema and wire emission, the pinned TypeSpec source.
  For semantic projections, the admitted semantic IR.
- A compatibility fixture and, for an evolving wire contract, the prior descriptor
  and its cumulative reservations.

## Outputs

- A machine-readable projection manifest with the outcome, source fingerprint,
  export identities, mapping and profile versions, boundary, representation,
  target and tool versions, authority, round trip, allowed omissions, actual
  losses, artifact paths, content digests and provenance back to source identities.
- Validated artifacts on success. Diagnostics identify the failing input or
  artifact and the reason for refusal. Raw emitter evidence remains distinct
  from artifacts approved for use.

## Behavior

- The compiler SHALL resolve the selected identities against the source before projection.
- The compiler SHALL reject any omission or alteration outside the profile's allowed omissions.
- Where a projection loses information, the manifest SHALL record derived or compatibility authority and a declared-lossy or one-way round trip.
- The compiler SHALL retain official emitter bytes separately from normalized artifacts.
- Where a workaround applies, the compiler SHALL record its exact tool versions, upstream issue, regression case, owner, removal condition and affected artifacts.
- The compiler SHALL validate the proposed artifacts with their format parser or compiler before returning success.
- If a required tool is absent or differs from the pinned version, then the compiler SHALL report an unavailable outcome.
- If validation fails, then the compiler SHALL withhold the proposed artifact set.
- When SysML emission succeeds, the compiler SHALL stage the unchanged members in a fresh project using pinned `sysand`.
- If `fixture.project.license` is absent or differs from the
  [FR-024](./FR-024-define-compilation-and-generated-target-contracts.md)
  source license `AGPL-3.0-or-later`, then the compiler SHALL return a SysML
  archive result with state `invalid` and a blocking diagnostic naming
  `fixture.project.license` before invoking `sysand`.
- The compiler SHALL bind the staged `.project.json` publisher, name and version
  to the selected package identity and version.
- The compiler SHALL pass the accepted license expression to the configured
  `sysand` tool's project initialization and stage the repository license at
  `LICENSES/AGPL-3.0-or-later.txt`.
- The compiler SHALL bind the `.meta.json` index and checksums to the emitted
  package names, relative member paths and bytes.
- The compiler SHALL validate the built archive through a local `sysand` read
  into a fresh directory without dependency resolution or semantic import.
- When the compiler reads back the archive, it SHALL verify the project
  license expression, the exact license member path and the repository
  license bytes before returning the archive.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-151-AC-1 | A source package projected through the compiler produces a manifest whose fingerprint, artifact digests and identity mappings agree with independently read inputs and outputs. Changing the source changes its fingerprint. A missing boundary, unknown export, mismatched mapping or absent compatibility fixture fails before emission. | Test |
| FR-151-AC-2 | A permitted omission names the affected identity and its source in the manifest. Undeclared loss, a lossless claim for altered content or a canonical authority claim for a lossy result fails. | Test |
| FR-151-AC-3 | Pinned official TypeSpec JSON Schema and Protobuf emitters produce byte-identical raw evidence to direct invocation. Normalization preserves the raw bytes. A workaround with a missing record field or a mismatched tool pin cannot qualify the output. | Test |
| FR-151-AC-4 | The draft 2020-12 validator accepts the shared valid payload and rejects the invalid payload. For the affected TypeSpec 1.19.0 bundle only, the emitted relative `RecordString.json` resolves under the semantic-core and assurance 0.1.0 schema bases via validation aliases. A missing helper, conflicting alias or unresolved third namespace fails. The raw bundle remains unchanged. | Test |
| FR-151-AC-5 | Parsing the emitted Protobuf descriptor recovers the mapped package, message, field and enum numbers, types and presence independent of declaration order. An additive compatible field passes. Renumbering, incompatible wire types, removal without reserving both name and number, and reuse of either current or historical reservations fail. | Test |
| FR-151-AC-6 | Reading an emitted Arrow schema with an Arrow implementation recovers field identities, order, types, nullability and metadata. Arrow, CSV, TSV and Parquet interfaces reject direct and indirect recursive graphs. A shared acyclic reference passes the recursion check. CSV, TSV and Parquet requests without an implemented writer report unsupported and emit no data files. | Test |
| FR-151-AC-7 | A Markdown mapping resolves the selected source identities to frontmatter, headings, prose, table columns and relationship loci in a parsed document. Missing or ambiguous required loci fail. The mapping preserves the profile's authority and round-trip limits. | Test |
| FR-151-AC-8 | An Avro bridge encodes a mapped record under a supplied writer schema and decodes it under a compatible reader schema. An incompatible reader fails. The manifest identifies compatibility authority. No retired protocol, package binding or export is required. | Test |
| FR-151-AC-9 | Native `sysand` read-back of the staged `.kpar` recovers the selected project identity and version, exactly the expected indexed members and valid checksums, and byte-identical textual output. The one-way manifest retains source losses. Missing, invalid or refused output, absent or stale metadata, unexpected members, checksum disagreement or failed read-back leaves any previous archive intact and publishes no replacement. | Test |
| FR-151-AC-10 | Missing or wrong-version tools return unavailable. A malformed artifact, failed parser or incompatible descriptor returns a blocking diagnostic. None replaces previously valid output or promotes raw evidence to validated output. | Test |
| FR-151-AC-11 | A request with `AGPL-3.0-or-later` uses the configured accepted Sysand version for init, build and clone. Read-back verifies the agreed metadata expression, exact license path and repository license bytes. A different tool version returns `unavailable`. The old or missing request expression returns state `invalid` with a blocking diagnostic naming `fixture.project.license` and zero tool invocations. An incorrect expression on read-back, old member path or substituted license bytes refuses the archive and preserves previously valid output. | Test |

## Dependencies

[Mapping and profile rules](./FR-022-define-mappings-profiles-and-transformations.md),
[representation contracts](./FR-023-specify-representation-contracts.md) and
[compatibility rules](./FR-025-classify-semantic-and-target-compatibility.md)
govern selection and loss. The official projection uses the
[emitter evidence](./FR-015-exercise-typespec-emitter-paths.md) and
[helper resolution findings](https://linear.app/agent-ix/issue/PLAT-246).
The independent [IR JSON Schema backend](./FR-100-map-semantic-ir-to-json-schema.md)
retains its existing contract. [Avro retirement](../../docs/semantic-data-system/legacy-avro-retirement.md)
excludes the retired package from the bridge. Project packaging consumes
[SysML textual output](./FR-138-emit-the-sysml-v2-textual-target.md)
from [the textual target](https://linear.app/agent-ix/issue/PLAT-242).
