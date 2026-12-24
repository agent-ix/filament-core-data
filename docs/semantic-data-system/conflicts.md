---
id: ARCH-012
title: "Quire, Quoin, and module architecture conflict register"
status: normative
---
# Quire, Quoin, and module architecture conflict register

The Quire ADR files cited here are currently marked Proposed even when current
requirements or `docs/USAGE.md` reflect their direction. This register preserves
that metadata distinction: compatibility with an implemented boundary is not a
claim that the originating ADR was formally accepted.

| Existing decision or condition | Evidence snapshot | Apparent conflict | Disposition |
|---|---|---|---|
| Markdown is canonical and authored directly; no template rendering | `quire-rs/docs/USAGE.md` and ADR-0004, observed 2026-08-29 | Concern-specific authority says runtime records may be database-native | **Compatible:** “Markdown canonical” is scoped to authored typed documents, not every semantic occurrence. Preserve direct authoring and no rendering in Quire. |
| Unified compiled archetype shape | Quire ADR-0003 and FR-031 | Semantic packages distinguish compiler metamodel types and runtime kernel types | **Compatible:** Quire's archetype is its generic document-contract node. Generated module types are a different finite consumer projection and do not split Quire's registry. |
| Rendering/templates removed from Quire | Quire FR-031 CR note and current usage guidance | Semantic architecture includes a `rendering` transformation | **Preserve boundary:** rendering is a transformation category owned by presentation adapters/compiler profiles, never restored to Quire core. |
| Quire validates JSON values generically and does not require typed Rust structs per archetype | Quire FR-002 | Program requires generated Rust types | **Compatible:** Quire remains dynamic/generic; static consumers can use separately generated native packages. Quire core does not depend on them. |
| Artifact and object declarations remain separate in current module manifests | Installed module manifests and Quire usage guide, observed 2026-08-29 | ADR-0003 expresses unified-archetype intent | **Preserve current compatibility:** do not rewrite module manifests in issue #8. The manifest sections stay separate; see [Settled since publication](#settled-since-publication). |
| Quoin distributes modules and workflows | Quoin installed catalog behavior and quoin#289 | Compiler also consumes module/package definitions | **Compatible ownership:** Quoin distributes; module repos own vocabulary; `filament-core-data` compiles; consumers adapt. |
| Former shared package was Avro-centered | Historical README, schema, generators, and tests | Target architecture is semantic-first and multi-representation | **Resolved:** the final Project 17 census found zero in-scope readers and the owner approved retirement; the Avro package boundary was removed. |

## No silent supersession

Issue #8 supersedes none of the external Quire or Quoin decisions. It narrows
their scope where wording such as “canonical” could otherwise be read globally,
and records compatible ownership. A future change to Quire rendering, manifest
shape, or generic-data boundary requires an owning Quire/Quoin ADR and cannot be
made indirectly through this repository.

## Open decisions

- The metamodel fields specified under
  [filament-core-data#9](https://github.com/agent-ix/filament-core-data/issues/9)
  stay provisional until the contract freeze under
  [FR-135](../../spec/functional/FR-135-freeze-the-first-contract-major.md).

## Settled since publication

Status on 2026-12-24:

- Unified-archetype intent (Quire ADR-0003): [quoin#289](https://github.com/agent-ix/quoin/issues/289)
  keeps it as a structural parser model, not a universal semantic base class
  (`quoin/docs/semantic-module-architecture/adr/0002-preserve-quire-quoin-boundaries.md`).
- Separate artifact and object manifest sections: they stay. The
  [module manifest schema](../../schema/semantic/v1/module-manifest.schema.json)
  declares `artifact_types` and `object_types` as separate sections, as do
  [FR-149](../../spec/functional/FR-149-type-the-module-manifest-registry-and-traceability-keys.md)
  and [FR-155](../../spec/functional/FR-155-generate-module-declaration-types.md).
  Merging them would take the owning Quire/Quoin ADR described above.
- TypeSpec is the structural schema source per
  [ADR-0005](adr/0005-typespec-structural-source.md); the compiler and emitters
  stay in `filament-core-data` per [ADR-0002](adr/0002-generated-package-ownership.md).
