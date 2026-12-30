---
id: FR-088
title: "Ship the modular kernel JSON Schema as a package artifact"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-022"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-023"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-024"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-031"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-033"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/US-014"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-081"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-020"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-028"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-029"
    type: "constrained_by"
  - target: "ix://agent-ix/filament-core-data/NFR-030"
    type: "constrained_by"
---
# [FR-088] Ship the modular kernel JSON Schema as a package artifact

## Description

The repository SHALL make every inventory-derived JSON Schema 2020-12
document of `packages/semantic-core/generated/json-schema/` a first-class
package artifact of the semantic kernel — inventoried by an index that names
every document with its path, tied to the package version through the absolute
`$id` base, and guaranteed to resolve entirely offline. The index producer
only reads schema documents. It never regenerates, reorders, reformats, copies,
or edits them; the official emitter owns versioned generation under FR-033. The
candidate package version is 0.4.7; the already published 0.4.5 and 0.4.6
packages each remain a separate, immutable compatibility set. No schema package is published here.

## Inputs

- Every committed document of `packages/semantic-core/generated/json-schema/`, produced by the pinned official `@typespec/json-schema` emitter under [FR-033](./FR-033-emit-semantic-core-json-schema.md) and byte-gated by `make semantic-core-check`
- `packages/semantic-core/package.json`, whose `version` the `base` encodes
- The exact 37-document `@agent-ix/semantic-core@0.4.5` published package at integrity `sha512-7HGKAOjx2RovGIPvI25i7j133m9Jn0AhMHTR/TwLfiSzMxLLJbQBZ/URDhmdLXfemPM1h/tgJKidsJWYuSaD6w==`, retained as an immutable legacy compatibility set
- The exact 38-document `@agent-ix/semantic-core@0.4.6` published package at integrity `sha512-CimBme9SkvRRJyjGyg4RuYglTTZPAsu/4ezoxr2qmtFEb/ZOsSL5/dkBHkhFwmD0Pbu1JjoSpzQkBxH808GQ2g==`, retained the same way
- The kernel bundle declaration of FR-081, which names this bundle as the kernel's structural source
- A versioned [FR-022 profile](./FR-022-define-mappings-profiles-and-transformations.md) for the indexed declaration schemas, carried by a new candidate that seeks credit for this target under [FR-171](./FR-171-qualify-the-supported-compiler-generation.md)

## Outputs

- `packages/semantic-kernel/json-schema/index.json`, with the existing `$comment`, `base`, `license`, `publication` and `documents` fields. Each document row contains `name` and an index-relative `path`.
- `scripts/build-semantic-kernel.mjs`, the orchestrating generator, with a `--check` verb that recomputes the index and fails naming the first differing member
- `make semantic-kernel` and `make semantic-kernel-check`, alongside the existing `semantic-core-generate` and `semantic-core-check`
- A retained declaration-profile report and observations for the new archived candidate

## Behavior

### What this requirement does not touch

- The index producer SHALL read the committed schemas as its inputs, without invoking an emitter or changing their bytes. The [FR-033](./FR-033-emit-semantic-core-json-schema.md) producer owns emission and formatting. The archived candidate check uses that producer's read-only comparison with scratch output.
- The published `@agent-ix/semantic-core@0.4.5` package SHALL remain an immutable 37-document compatibility set and the published 0.4.6 package an immutable 38-document one, each with its original document bytes and versioned identities. No document of one version may be exposed under an identity of another.
- The index SHALL NOT copy the documents into a second location. Each row names the one committed path, so the repository holds one copy of every schema document and a gate over it, rather than two copies and the drift between them. A vendored duplicate under `packages/semantic-kernel/` would be a second bundle with its own `$id`s and its own decay.
- The index SHALL live at `packages/semantic-kernel/json-schema/index.json` and never inside `packages/semantic-core/generated/json-schema/`, which `generate.mjs` deletes outright when regenerating and whose `--check` form reports every `*.json` the emitter did not produce as stale. An index placed there would red the byte gate it exists to depend on.
- If a document's bytes and the index disagree, then `--check` SHALL fail rather than rewrite the index, so the committed documents are the authority and the index is the derived artefact.

### The index

- The index SHALL retain its five top-level fields and carry one row per document, in code-point order of file name.
- Each index row SHALL carry the schema filename as `name` and `../../semantic-core/generated/json-schema/<Name>.json` as `path`, relative to the index directory. The checker SHALL resolve that path to the corresponding file within the archived Semantic Core schema directory before reading its contents.
- The index SHALL name every document in that directory and no document that is absent from it; a file present in the directory and absent from the index, or the reverse, SHALL fail the check naming the file.
- The index producer SHALL emit deterministic bytes in the repository's pinned JSON formatting.
- The index SHALL carry no clock reading, host path, user name or host-observed tool version.

### The identity base and the package version

- The index SHALL record `base` as `https://schemas.agent-ix.org/semantic-core/<version>/`. The checker SHALL read the package name `@agent-ix/semantic-core` and version from `packages/semantic-core/package.json`.
- The candidate package version, `@jsonSchema(...)` base, generated document IDs and references, and index base SHALL all be 0.4.7. The candidate is local and unpublished; selecting this version does not approve its first public release.
- The `base` is the `@jsonSchema(...)` argument of `packages/semantic-core/main.tsp`, which `packageBase()` in `packages/semantic-core/scripts/generate.mjs` reads and nothing else, so the version is written in one place. The `@agent-ix/semantic-core` package version is bumped alongside it by hand.
- Every document's `$id` SHALL equal the base concatenated with that document's file name; a document whose `$id` does not SHALL fail the check naming the document, because a document identified outside the versioned base is not part of this package version's bundle.
- A version bump of `@agent-ix/semantic-core` regenerates the projection, which moves every `$id` and every row together. This is the property that makes a consumer's pinned `$id` mean a pinned bundle.

### Schema facts

- The checker SHALL read each absolute `$id` and the Draft 2020-12 dialect from the indexed document.
- The index SHALL record the FR-024 expression as the licence of the emitted documents, matching `packages/semantic-core/package.json`.

### Resolvable offline

- The checker SHALL resolve every `$ref` through the indexed documents. An absolute reference SHALL use the declared base and resolve to an indexed document and any named fragment. A fragment-only reference SHALL resolve within its local document.
- A `$ref` carrying any other scheme, authority, or filesystem path SHALL fail the check naming the document and the JSON pointer.
- The absolute `$id` base SHALL be treated as an identity and not as a location: no consumer, no gate, and no script in this repository SHALL fetch `https://schemas.agent-ix.org/...` to resolve a kernel reference, and the check SHALL assert that it opens no socket while resolving the bundle. A schema bundle that only resolves when a host is reachable is not a package artifact.
- The check SHALL confirm every reference resolves against the local files alone, by loading every indexed document from disk and resolving each reference in that set, so "resolvable offline" is a demonstrated property rather than a claim in a README.
- The declaration-profile report SHALL record the observed counts of references and external resolutions. The external resolution count SHALL be zero.

### Archived declaration profile

- When staging a new candidate that selects this index, the rehearsal SHALL select the companion by its fixed tracked path `packages/semantic-kernel/profiles/fr-088-declaration-schema.json`. The selected identity is `ix://agent-ix/filament-core-data/profile/fr088-declaration-schema`, version `1.0.0`.
- The rehearsal SHALL enforce the existing [NFR-020](../non-functional/NFR-020-bounded-and-safe-compilation.md) byte and parse limits on this input. The rehearsal SHALL read at most the configured `maxInputBytes` plus one byte. If the extra byte is present, then the rehearsal SHALL report the blocking limit diagnostic before parsing.
- The rehearsal SHALL admit the bounded companion under the published representation profile schema.
- The companion SHALL declare `derived-projection` authority, `read-only` edit direction, `one-way` round trip, `reject` unknown policy, an empty `allowedOmissions` list, disabled enrichment and durable materialization. The authored TypeSpec grammar governs source semantics. The indexed schemas govern structural validation. Each indexed export inherits the companion's authority and omission policy.
- When the companion passes generic admission, the rehearsal SHALL validate the exact profile identity and version, every required profile-level value for this route, and the [FR-023 JSON options](./FR-023-specify-representation-contracts.md). The option `target` is `json-schema`. The option `indexPath` selects the canonical FR-088 index, and `semanticCoreVersion` matches the archived Semantic Core package version. `schemaMediaType` is `application/schema+json`. The index and instances both use `application/json`, recorded as `indexMediaType` and `instanceMediaType`. The option `schemaIdentity` is `indexed-absolute-id`. The option `discriminator` is `kind` for the declared adjacent `{kind,value}` envelopes. The option `canonicalization` is `validation-only`. Validation preserves the supplied structure and values without coercion, default insertion or normalization. The existing producer normalization governs schema IDs.
- If the selected profile is absent, exceeds a limit, or fails generic or scoped validation, then the rehearsal SHALL record a blocking finding naming the affected path, field or limit. Only the canonical tracked path can supply the profile observation.
- The archived check SHALL bind every emitted schema to the archived producer and its locked inputs. The producer comparison covers the full Semantic Core generated directory, including the internal wire unions. The check compares the unique, sorted index entries with the complete inventory and the generated files. The offline validator resolves every referenced document and fragment through that exact local set.
- The archived validator SHALL reject an undeclared member at a modeled declaration root and at a selected adjacent-union envelope. The recorded diagnostic identifies the added member and the applicable closure rule. Under [FR-031-CON-2](./FR-031-define-the-semantic-core-declaration-grammar.md), structural validation leaves the content of `DefaultDecl.value` open for the target scalar while the enclosing declaration remains closed.
- When the profile, producer and validator checks pass, the rehearsal SHALL record a declaration-profile report bound to the candidate's source revision and verified archive. The report lists the tracked profile, producer, lock, index, inventory and member paths at that revision. It records the package name and version, schema dialect and offline resolution facts derived from the archived inputs. It records the semantic identity, absolute schema ID, authority and allowed omissions for every indexed document. The report carries the archived producer and validator observations independently of the preserved index bytes.

### Publication

- No registry publication of this bundle happens here. There is no schema-registry upload, no publication of the documents to `https://schemas.agent-ix.org/`, and no public npm publication; the index SHALL record publication blocked pending separate owner decision in a `publication` member carrying `published: false`. The index retains `agent-ix/quoin#290` as historical.
- This requirement SHALL change no member of `packages/semantic-core/package.json` — `files`, `exports`, `publishConfig`, and `version` included — and SHALL add no path under `packages/semantic-kernel/` to any npm or Python distribution manifest.
- This requirement SHALL add no publication step to any workflow under `.github/`.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-088-CON-1 | The official emitter under ADR-0005 and FR-033 SHALL produce the candidate 0.4.7 documents. The exact published 0.4.5 and 0.4.6 packages are read-only legacy inputs of 37 and 38 documents with their original bytes and IDs; this requirement has no authority to edit or republish them. | Integrity | Analysis |
| FR-088-CON-2 | The maintainer SHALL NOT resolve an index-versus-documents disagreement by regenerating the documents to match the index; the documents are regenerated only by `make semantic-core-generate` and only for a reason FR-033 owns. | Integrity | Test |
| FR-088-CON-3 | The maintainer SHALL NOT satisfy the offline-resolution criterion by permitting a fetch, a cache, a proxy, or a bundled copy of a remote schema; a reference that does not resolve inside the bundle is a finding. | Security | Test |
| FR-088-CON-5 | This requirement SHALL NOT introduce a second `$id` normalization step; the pinned issue #31 normalization inside `generate.mjs` remains the only one, and FR-033-CON-2 governs its removal. | Compatibility | Static |
| FR-088-CON-6 | The index SHALL NOT duplicate a schema document; it names paths, so there is one copy of the bundle and a drift gate over it. | Integrity | Static |
| FR-088-CON-7 | No registry publication and no publication workflow change happen here. | Compliance | Analysis |
| FR-088-CON-8 | The index SHALL be regenerable and `--check`-verified rather than hand-edited, because an index over a bundle proves nothing if a maintainer can edit the index. | Integrity | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-088-AC-1 | The index names every inventory-derived document in code-point order with its existing `name` and index-relative `path` fields. The checker resolves each row to the corresponding archived schema. | Test |
| FR-088-AC-2 | A document present in `packages/semantic-core/generated/json-schema/` and absent from the index, and an index row naming an absent document, each fail `make semantic-kernel-check` naming the file. | Test |
| FR-088-AC-5 | Every document's `$id` equals the index's `base` concatenated with its file name, and a document given a `$id` outside the base fails the check naming the document. | Property |
| FR-088-AC-6 | The index's `base` equals the `@jsonSchema` argument of `packages/semantic-core/main.tsp`. | Test |
| FR-088-AC-8 | Every `$ref` resolves to an indexed document under the declared base or a local fragment. The declaration-profile report records the inspected reference count and zero external resolutions. | Property |
| FR-088-AC-9 | A document carrying a `$ref` to `https://example.invalid/x.json`, to `../outside.json`, or to `/etc/passwd` fails the check naming the document and the JSON pointer. | Test |
| FR-088-AC-10 | Resolving every reference in the bundle from disk succeeds with the runtime's socket constructor instrumented and asserting zero connections, and with no network available. | Integration |
| FR-088-AC-11 | Every document declares `https://json-schema.org/draft/2020-12/schema`. The declaration-profile report records the dialect read from the documents. | Test |
| FR-088-AC-12 | The candidate package manifest, TypeSpec namespace, generated documents and index all use version 0.4.7, and `make semantic-core-check` passes. The published 0.4.5 and 0.4.6 packages remain separate sets of 37 and 38 documents with their original bytes and IDs; no candidate document is assigned an ID of either. | Test |
| FR-088-AC-13 | The index is byte-identical to what the repository's pinned formatter would write for it, so `make lint` and `make semantic-kernel-check` agree. | Static |
| FR-088-AC-14 | Regenerating the index from unchanged inputs reproduces the committed file byte-for-byte, and the check fails naming the first differing member on a mutated index. | Snapshot |
| FR-088-AC-15 | The index carries `published: false` and retains `agent-ix/quoin#290` as historical, and carries no clock reading, no host path, no user name, and no host-observed tool version. | Test |
| FR-088-AC-16 | No schema document is duplicated: `packages/semantic-kernel/json-schema/` contains `index.json` and no `*.schema.json` or emitter-produced document. | Static |
| FR-088-AC-17 | No path under `packages/semantic-kernel/` appears in the packed file list of any distribution this repository builds, and every file under `.github/` is byte-identical to `origin/main`. | Test |
| FR-088-AC-18 | The conforming companion admits from the fixed path within the byte and parse limits. A missing companion, oversized input, or schema-valid companion with the wrong identity, version, profile-level value or scoped option holds and names the affected input. An oversized input fails before parsing. | Test |
| FR-088-AC-19 | The archived producer byte comparison and offline validator account for all 38 indexed candidate schemas under version 0.4.7, and the retained legacy fixtures account for all 37 published 0.4.5 documents and all 38 published 0.4.6 documents with their original bytes and IDs. The report carries the candidate facts and the archived index retains its bytes and path semantics. Removing a declared field or reopening an object with its index entry and schema identity intact fails the producer comparison. A missing, extra or duplicate document, a cross-version resolution, or an unresolved reference fails the inventory or offline check. | Test |
| FR-088-AC-20 | Adding one undeclared member to a valid instance at the root or selected adjacent-union envelope yields the expected diagnostic locus. A nested value at the declared `DefaultDecl.value` property is accepted structurally, while adding an undeclared sibling is refused. These observations are distinct from the DecimalPolicy matrix pair. | Test |

## Dependencies

- **Upstream**: FR-081, [FR-022](./FR-022-define-mappings-profiles-and-transformations.md), [FR-023](./FR-023-specify-representation-contracts.md), [FR-033](./FR-033-emit-semantic-core-json-schema.md), [FR-031](./FR-031-define-the-semantic-core-declaration-grammar.md), [FR-032](./FR-032-define-the-kernel-scalar-library.md)
- **Downstream**: [FR-087](./FR-087-generate-the-kernel-python-package.md), which localizes this bundle in memory for the Python route and changes none of its bytes
- **Constrained by**: [NFR-020](../non-functional/NFR-020-bounded-and-safe-compilation.md), NFR-028, NFR-029, NFR-030
- **Blocked**: registry publication of this bundle remains pending a separate owner decision
