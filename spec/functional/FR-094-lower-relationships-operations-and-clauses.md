---
id: FR-094
title: "Lower relationships, operations, and clauses to IR record nodes"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-015"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-092"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-093"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-028"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-020"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/NFR-031"
    type: "constrained_by"
---
# [FR-094] Lower relationships, operations, and clauses to IR record nodes

## Description

The extraction frontend SHALL route each lowered record's selected
relationship declarations to their semantic destinations. It SHALL emit
navigable rows as `relationships[]`, each `OperationDecl` as an `operations[]`
node, and each `ClauseRef` as a `clauses[]` node. The nodes carry identity and
origin. The frontend SHALL take the verb's category from the loaded module
registries and carry the engine's clause text verbatim.

Artifact-axis verbs such as `traces_to`, `implements`, `satisfies`, and
`depends_on` are requirement lineage rather than domain relationships, which is
why only verbs the object type lists under `allowed_links` are lowered.

## Inputs

- The `(target, verb)` pairs `quire_rs::corpus::harvest_edges` returns for each lowered document's frontmatter `relationships:` list
- Quire's semantic-core 0.5.0 located `RelationDecl` stream and the typed record projections with their source spans for modules selecting `relationships` and `located-relationships`
- The `allowed_links` map (verb → target object types) of the document's object type in the loaded module, through `Registry::resolve_allowed_links` called for the object archetype only, never for the artifact axis, whose `allowed_links` would admit `traces_to` and `implements`
- The merged `edge_types` registry of the loaded module set: verb → `EdgeTypeDef { category, inverse }` (`EdgeCategory` is one of `structural`, `behavioral`, `dataflow`, `dependency`, `realization`, `governance`, `traceability`). spec-objects-business `7b7b0bc` declares `allowed_links` and the `edge_types` its object types use, byte-identical to the FR-040 registry in spec-artifacts-iso (lines 872–975 of its manifest), which is vendored as `fixtures/modules/edge-vocabulary/` (FR-098); every lift loads both module roots
- `SemanticExtraction.clauses`, `clause_text`, and `operations` from FR-091
- The resolutions of FR-092, the pass-one lowering outcomes of FR-092, and the record identities of FR-093

## Outputs

- `crates/extraction-frontend/src/edges.rs`: `lower_relationships(record, edges, registries, index) -> Result<Vec<Relationship>, Vec<Diagnostic>>`
- `crates/extraction-frontend/src/clauses.rs`: `lower_clauses(record, extraction) -> Result<Vec<Clause>, LowerError>` (`UNSLUGGABLE_NAME` when a `clauseId` slugs to the empty string) and `lower_operations(record, extraction, resolutions) -> Result<Vec<Operation>, Vec<Diagnostic>>`
- `src/compiler/frontend/typespec/lib/lib.mjs`: the TypeSpec decorator library's edge vocabulary (verb to `category` and optional `inverse`). The relationship decorator checks the vocabulary and records the resolved entry for lowering.
- One `relationship` per navigable declaration and one `operation` or `clause` per corresponding declaration, each carrying `identity` and `origin`
- Resolved identity lists and source-located dependencies for FR-143

## Behavior

### Relationships

For a module selecting both mapping tokens, the frontend SHALL use Quire's
located `RelationDecl` stream for domain relationships. The frontend SHALL
give Quire the object's compiled schema, relationship vocabulary and declared
body locators. Frontmatter edges remain artifact graph edges. A module
without the opt-in SHALL use the legacy frontmatter rules below. A nonempty
positional relationship stream without the located carrier remains a loss.

- Each accepted navigable row SHALL emit one IR relationship. Distinct names on the same verb and target SHALL produce distinct identities under FR-095.
- The frontend SHALL route a namespace's `contains` row to the `members` its declaration admits. It SHALL route a persistence interface's `persists` row to the `persists` its declaration admits when Quire's typed `persists` projection contains the row's exact target. The frontend SHALL check the target against the destination's declared roles and meaning under FR-143. Neither row SHALL emit an IR relationship.
- Each row projected to `members` or `persists` SHALL carry `lower: 0`, no upper bound, `ordered: false` and `unique: false` on both ends. The frontend SHALL refuse any other bound or flag at the authored row because the destination stores only an identity.
- When the owner's Quire typed `emits` projection contains the exact target of an authored `emits` row and the target's declared meaning is `filament.meaning.model.event-type/v1`, the frontend SHALL emit no relationship for that row. The complete row and its authored bounds remain Quire facts. A different verb targeting that event SHALL follow its own destination. An event ID carried by a state transition SHALL continue to come from the engine's transition declaration.
- When a located row of a Filament model construct has no other destination, it SHALL emit a relationship only if the owner's and target's meanings are object type or process. The frontend SHALL refuse other owner or target meanings at the authored row.
- The source and target ends SHALL use the carrier's normalized `sourceMultiplicity` and `multiplicity`. Quire owns the default `0..*` for an omitted or blank source cell.
- The loaded registry SHALL determine the category and explicit `composite` flag. Only its `inverse` SHALL determine the target role, when present.
- A qualified target SHALL resolve to a type definition in the lifted bundle. A target without a pass-one definition SHALL block with `UNRESOLVED_RELATIONSHIP_TARGET` at the authored span. If a later construct rule refuses the target, the frontend SHALL refuse the owner at the referring row under FR-143. The owner and target ends SHALL carry the corresponding IR type identities.
- The relationship's `origin.source` SHALL preserve the row span, including its start and end coordinates.

Legacy frontmatter rules apply to modules without the located mapping:

- The frontend SHALL take one relationship per `(target, verb)` pair `harvest_edges` returns for the record's document, de-duplicated on `(verb, target)`.
- The frontend SHALL lower a pair only when the record's object type lists its verb under `allowed_links` in the loaded module, resolved for the object archetype only and never for the artifact axis.
- The frontend SHALL skip, without a diagnostic, every pair whose verb the object type does not list under `allowed_links`.
- The frontend SHALL set `sourceEnd.role` to the pair's verb as authored, and SHALL set `sourceEnd.type` to the record's own type identity, computed once per document.
- The frontend SHALL set `sourceEnd.multiplicity` to `{lower: 0, ordered: false, unique: false}` (unbounded `upper`); frontmatter authors no source-side bound, and source-multiplicity authoring is future FCD #201.
- The frontend SHALL set `category` to the `category` of the `EdgeTypeDef` the merged registry declares for that verb.
- If a verb the object type lists under `allowed_links` is declared by no loaded module's `edge_types`, then the frontend SHALL raise `agent-ix.extraction-frontend.UNKNOWN_EDGE_VERB` at the document's line 1, column 1, blocking.
- The frontend SHALL set `composite` to `true` if and only if the verb's `EdgeTypeDef.inverse` is `part_of`.
- The frontend SHALL set `direction` to `source-to-target`; no other direction is produced by this lowering (a symmetric/undirected flag is future quire-rs#466).
- The frontend SHALL resolve `target` through the `BundleIndex` by `id`, `title`, or `name` and classify the resolved artifact by FR-092's pass-one outcome (`Object`, `Enumeration`, or `Stale`), setting `targetEnd.type` to the resolved artifact's type identity.
- If `target` resolves to no indexed artifact, or the artifact's pass-one outcome is not a definition, then the frontend SHALL raise `agent-ix.extraction-frontend.UNRESOLVED_RELATIONSHIP_TARGET` at the document's line 1, column 1, blocking, naming the target token.
- The frontend SHALL set `targetEnd.role` to the verb's `EdgeTypeDef.inverse`, omitted when the verb declares none.
- The frontend SHALL be the party that enforces the biconditional "an `inverse` is declared for the verb if and only if the target end carries a `role`" (R4-READER, review round 2 of fcd#199/#200): the frontend holds the `edge_types` registry that names the verb's `inverse` or its absence, and is the only party positioned to check the other half. A reader has no registry and enforces only that `role` is present on the source end and, where present, is a non-empty string on either end; it enforces nothing about whether a *particular* target `role` agrees with any verb's registered `inverse`, and that reader-side silence is not a relaxation for the frontend to skip its own half of the check.
- The frontend SHALL set `targetEnd.multiplicity` to `{lower: 1, upper: 1, ordered: false, unique: false}`; frontmatter authors no bound.
- The frontend SHALL mint `identity` through FR-095's `relationship_identity` as `ix://<org>/<name>/relationship/<Name>-<verb>-<TargetName>`, where `<Name>` is the owning artifact's id and `<TargetName>` the resolved target artifact's id (FR-143), every part slugged.
- The IR carries no flat `verb`, `target`, or `multiplicity` relationship property; every one of the above is `sourceEnd`, `targetEnd`, `category`, `composite`, or `direction` (`crates/extraction-frontend/src/edges.rs`).
- The frontend SHALL set `origin.source` to the document's path at line 1, column 1, the frontmatter block.
- The frontend SHALL NOT emit a relationship from a `## Properties` row.

### Operations

- The frontend SHALL lower each `OperationDecl` to one `operation` with `name`, `params` lowered as FR-093 fields, `returns` as `{typeRef, multiplicity, nullable: false}` from the FR-092 resolution of `OperationDecl.returns`, `pre` and `post` as the `clause_id` values of the engine's `ClauseRef` lists, and `origin.source` at the `### <name>` heading line; a parameter row's constraint cells are not lowered, because an IR `operation.params[]` item is a `field`, to which `schema/semantic/v1/semantic-ir.schema.json` gives no `constraints` member.
- The frontend SHALL mint the operation's `identity` through FR-095's `operation_identity` as `<owner type identity>/<operation>`, i.e. `ix://<org>/<name>/<Name>/<operation>`: an operation is a member of its receiver type and mints no slot segment of its own.
- The frontend SHALL mint each parameter's `identity` through FR-095's `param_identity` as `<owner operation identity>/<param>`, i.e. `ix://<org>/<name>/<Name>/<operation>/<param>`. Note: a parameter nests one level deeper than its operation under `contracts-v1.md` §Identity minting (issue #87), and there is no `param/` slot.
- If `returns` resolves to an `Unresolved` state, then the frontend SHALL emit the FR-092 diagnostic for that state at the `Returns:` line.

### Clauses

- The frontend SHALL lower each `ClauseRef` carrying a `source_span` to one `clause` with `language` and `clauseId` from the `ClauseRef`, `text` taken byte for byte from `clause_text[clause_id]`, `sourceSpan` from `ClauseRef.source_span` (`sourceIdentity`, `path`, `startLine`, `startColumn`, `endLine`, `endColumn`), and `origin.source` at the span's start.
- The frontend SHALL mint the clause's `identity` through FR-095's `clause_identity` as `ix://<org>/<name>/clause/<Name>-<clauseId>`.
- The frontend SHALL NOT parse, trim, normalize, or typecheck clause text.
- The frontend SHALL take from a `ClauseRef` carried inside an operation's `pre` or `post` (whose `source_span` is `None`) only its `clause_id`, emitting no second clause node.

The hand-authored
issue #34 fixture lifted the `parent` row as a `derives_from`
relationship; this frontend emits `parent` as a field because it is a
`## Properties` row. That fixture's `belongs_to` relationship came from the
removed `## Relationships` bullet grammar and its identity patterns predate
FR-095, so its hand-verified values for the one relationship both documents
share — `target` and `multiplicity` on the edge to `SnapshotGroup` — are
preserved only as FR-094-AC-8's pinned literals rather than as a fixture
file compared node by node; the golden for this frontend is regenerated
under FR-098.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-094-CON-1 | The frontend SHALL use only Quire's located domain rows when the module selects the located carrier, and only harvested frontmatter pairs for legacy relationship lifting. | Compatibility | Test |
| FR-094-CON-2 | The frontend SHALL read `category`, explicit located-row `composite`, and target role from the registry. The registered inverse continues to determine legacy frontmatter composition. | Correctness | Property |
| FR-094-CON-3 | The frontend SHALL emit clause `text` byte-identical to the engine's `clause_text` value. | Integrity | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-094-AC-1 | The `snapshot-table` fixture's `FR-006` frontmatter entry `{target: FR-005, type: references}` lowers to one relationship `verb: references`, `category: traceability`, `composite: false`, `target` the `type/FR-005` identity, `multiplicity {1,1}`, `origin` at `FR-006`'s path, line 1, column 1. | Test (TC-1231) |
| FR-094-AC-2 | Under the two module roots fixture-domain and fixture-edges (the edge registry), a `contains` frontmatter edge under a `domain` artifact lowers to `category: structural`, `composite: true` (registry `inverse: part_of`); an `aggregates` edge under an `aggregate_root` does the same; a `composes` edge under a `value_object` lowers to `category: structural`, `composite: false` (`inverse: composed_by`). | Test (TC-1232) |
| FR-094-AC-3 | Under the same two module roots, a `references` edge lowers to `category: traceability`, `composite: false`; an `owns` edge under an `entity` to `category: dependency`, `composite: false`. | Test (TC-1233) |
| FR-094-AC-4 | Under a test module whose `entity` `allowed_links` lists `frobnicates` while no loaded `edge_types` declares it, a `frobnicates` frontmatter edge raises `UNKNOWN_EDGE_VERB` at line 1, column 1, blocking, and no document is written. | Test (TC-1234) |
| FR-094-AC-5 | A `references` frontmatter edge targeting `Nonesuch` raises `UNRESOLVED_RELATIONSHIP_TARGET` at line 1, column 1 naming `Nonesuch`, blocking; one targeting a legacy-form artifact raises the same code naming that artifact. | Test (TC-1235) |
| FR-094-AC-6 | An `entity` whose frontmatter carries `traces_to`, `implements`, and `depends_on` edges lowers with zero relationships from them and zero diagnostics about them; the same document with one `references` edge added lowers to exactly one relationship. | Test (TC-1236) |
| FR-094-AC-7 | Two frontmatter entries with the same `(verb, target)` yield one relationship; two entries with the same target and different allowed verbs yield two relationships with distinct identities. | Test (TC-1237) |
| FR-094-AC-8 | The `parent` row of type `Snapshot` and multiplicity `0..1` appears as a field and not as a relationship: the emitted `relationships[]` carries no `parent` relationship, and the remaining relationship — the edge to `SnapshotGroup` — carries the `target` and `multiplicity` the #34 hand fixture independently verified. | Test (TC-1238) |
| FR-094-AC-9 | The `immutable` `ocl` fence lowers to one clause with `language: ocl`, `clauseId: immutable`, `text` byte-identical to `clause_text`, `sourceSpan` `{startLine, startColumn: 1, endLine, endColumn}` as the engine reports, and `origin.source` at the span start. | Test (TC-1239) |
| FR-094-AC-10 | A clause whose text carries leading whitespace, trailing newlines, and a `\t` reaches the IR byte-identical. | Test (TC-1240) |
| FR-094-AC-11 | The `operations` fixture (FR-098) lowers each `OperationDecl` to an operation with its params as fields under `field/<Name>-<operation>-<param>` (no `param/` identity is emitted), `returns` from the resolved type with `nullable: false`, and `pre`/`post` as `clauseId` lists; no second clause node is emitted for a `pre`/`post` reference. | Test (TC-1241) |
| FR-094-AC-12 | An operation whose `Returns:` names an unresolved token raises the FR-092 diagnostic at the `Returns:` line. | Test (TC-1242) |
| FR-094-AC-13 | Relationship, operation, parameter, and clause identities on the fixture match the minting patterns of FR-095 exactly, asserted by regex over every emitted node. | Test (TC-1243) |
| FR-094-AC-14 | Renaming a verb's target artifact title leaves the relationship byte-identical, since `target` and the relationship `identity` carry the target's artifact id, and never changes `category` or `composite`; renaming the verb's registry `inverse` from `part_of` to another value flips `composite` with no code change. | Property (TC-1244) |
| FR-094-AC-15 | Every emitted fixture document passes the FR-050 reader and `agent_ix_semantic_ir::decide` (run at lift time under FR-097) with zero `UNRESOLVED_RELATIONSHIP_TARGET`, `UNKNOWN_EDGE_CATEGORY`, `COMPOSITE_CYCLE`, `DANGLING_CLAUSE_REF`, or `MISSING_SOURCE_SPAN` diagnostics. | Test (TC-1245) |
| FR-094-AC-16 | The TypeSpec compiler frontend's `@relationship` decorator (FR-053) is refused `agent-ix.compiler.EDGE_CATEGORY_MISMATCH` when its `category` argument disagrees with the loaded edge vocabulary's declared `category` for that verb — FR-094-CON-2's "never from the verb's spelling" rule applies to this frontend too, so a caller's own say is never silently preferred over, or silently overridden by, the registry. | Test (TC-1819) |
| FR-094-AC-17 | A `filament` invariant fence is lowered with its authored clause id, byte-identical body, original source identity and span; an otherwise equivalent `quire` fence raises the engine's blocking `semantic.clause-language-invalid`, including when it follows a valid `filament` fence, and no successful document is emitted. | Test (TC-1931) |
| FR-094-AC-18 | On a located module, two navigable rows with distinct names and the same verb and target yield two stable IDs, retain target and authored or defaulted source bounds and the full row spans, and use the registry's composite flag independently of its inverse. A frontmatter edge in the same artifact does not produce a domain relationship. | Test (TC-1920) |
| FR-094-AC-19 | A located row whose target does not yield an IR definition is refused at its authored row, including a target which resolves in pass one and is later refused through the FR-143 fixed point. | Test (TC-1921, TC-1928) |
| FR-094-AC-20 | Native TypeSpec `@relationship` preserves optional `sourceLower` and `sourceUpper`, defaulting the source to `0..*` when both are absent. An inverted source range is refused at its upper argument. The vocabulary assigns composition independently of the inverse name. | Test |
| FR-094-AC-21 | Located `contains` on a declared namespace and a typed `persists` row on a declared persistence interface produce only their identity projections. Either end with a nonzero lower, a finite upper, or either flag set blocks at that authored row. | Test (TC-1927, TC-1929) |
| FR-094-AC-22 | A row with verb `emits` and an exact event type target in the owner's typed projection produces no IR relationship, even when its authored bound is `0..1`. A different unprojected verb to that event blocks at its authored row. | Test (TC-1930) |

## Dependencies

- **Upstream**: [FR-092](./FR-092-resolve-type-tokens-to-declared-artifacts.md), [FR-093](./FR-093-lower-field-declarations-to-ir-fields.md), [FR-028](./FR-028-represent-relationships-operations-and-clauses.md), [FR-020](./FR-020-define-semantic-type-system-and-identity.md), `ix://agent-ix/quire-rs/FR-040`, `ix://agent-ix/quire-rs/FR-071`, `ix://agent-ix/quire-rs/FR-076`
- **Downstream**: [FR-097](./FR-097-normalize-validate-and-write-the-lifted-document.md), [FR-098](./FR-098-prove-fixture-goldens-and-cross-frontend-parity.md), [FR-099](./FR-099-provide-the-extraction-frontend-command-line.md)
- **Constrained by**: [NFR-031](../non-functional/NFR-031-deterministic-and-hermetic-lifting.md)
