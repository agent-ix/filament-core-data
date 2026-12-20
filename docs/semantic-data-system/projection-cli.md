# Qualify a representation

Run `semantic-compiler project --request request.json --out-root result`.
Use a dedicated empty directory or the unmodified result of an earlier run.
A successful run writes `projection.json`, prints the same manifest, and exits
zero. `lossy` is a permitted success only for explicitly declared losses.
An `invalid`, `unsupported` or `unavailable` response carries a blocking
diagnostic and leaves existing output in place.

For JSON Schema, Protobuf and Arrow, install the locked SDKs with
`pnpm install --frozen-lockfile` at a trusted checkout. Set
`FCD_PROJECTION_SDK` to its absolute root, with Node on PATH. An installed
compiler can use this runtime checkout independently of its build directory.
For project archives, install the verified [Sysand 0.2.1 binary](../../plan/Plan-016-governed-projections/plan.md#tools-and-dependencies)
on PATH. The compiler invokes it locally without index or dependency resolution.

## Request

The [end-to-end cases](../../crates/semantic-compiler/tests/projection.rs)
construct complete requests for every format. Each request has one `export`,
a named `boundary`, `format`, consuming contract `targetVersion`, a `source`,
a `fixture`, a [mapping](../../schema/semantic/v1/mapping.schema.json)
and a [profile](../../schema/semantic/v1/profile.schema.json). The source
package binds the mapping and profile versions. Select one source type in
`transformation.selectedIdentities`. Set the transformation kind to
`projection`, declare it pure and deterministic, and match its preservation
rule to the profile round trip. Give each mapped source field one distinct
target locus. List omissions in both `omittedIdentities` and `allowedOmissions`.
All adapters support `one-way`. Markdown, Arrow and Avro also support
`declared-lossy` with explicit omissions. No adapter verifies an inverse
transformation, so all lossless claims fail admission.

| Format | Source and fixture | Output |
|---|---|---|
| `json` | TypeSpec package, selected model, schemaId, valid and invalid payloads. The [known helper case](https://linear.app/agent-ix/issue/PLAT-246) requires an exact workaround record. | Official bytes and a separate validator schema set |
| `protobuf` | TypeSpec package, package and message names, expected descriptor and previous descriptor including cumulative reservations | Official wire text and parsed descriptor |
| `markdown` | Admitted semantic IR record and a document. Loci include `frontmatter.id`, `heading:Title`, `heading:Title/body`, `heading:Title/column:Key` and `relationship:parent`. | Parsed values by source identity |
| `arrow` | Admitted IR, flat required singular string, Boolean or floating fields and an expected schema with field identities and nullability | Empty IPC file carrying the validated schema |
| `avro` | Admitted IR, compatibility-bridge profile, writer and reader schemas, record and expected decoded record. The bridge accepts string, Boolean and signed 64-bit integer data. | Binary datum with schema and decoded-value evidence |
| `kpar` | Admitted IR with one exported record, unchanged field names, expected project and index, `fixture.project.license` set to `AGPL-3.0-or-later`, one-way derived authority | Validated local project archive |

For TypeSpec, supply `source.package`, `source.model` (fully qualified) and
`source.files`, a map of relative paths to TypeSpec text including `main.tsp`.
The export has the form `ix://{package.identity}/{model}`. Field names are
preserved. The compiler accepts one official bundle per invocation and retains
the bytes independently of validation aliases.

Select a Protobuf model directly in a namespace with an explicit `@package`
name. Its scalar fields need explicit `@field` numbers. The descriptor must
match the selected package, model, field types, numbers and optionality.
Nested descriptor history is unsupported.

Supply a complete Avro source record conforming to the selected IR type,
including required fields omitted from the projection. Unknown fields are
invalid. Only required singular fields can be mapped to the writer.

Sysand read-back verifies the project license declaration, the exact
`LICENSES/AGPL-3.0-or-later.txt` member and the repository license bytes.

CSV, TSV and Parquet have graph checks and return unsupported for acyclic
inputs pending dedicated writers. No format selects a consumer transport,
changes storage or restores the retired Avro bindings.
