---
id: TM-001
type: index
title: "filament-core-data test index"
---
# Test Index

## Contents

This file indexes the repository's test cases. Each row names a test case id,
what the test checks, and the acceptance criteria and constraints it traces.
A test carries the same id in its `#[trace]` marker or its name. Coverage is
computed by `quire matrix` from those trace tags.

Per-ticket path limits guide inspection of the original review diff under
[NFR-043](./non-functional/NFR-043-retire-the-per-ticket-changed-path-gates.md).
Where a row describes the scope of an original change, that scope is reviewed
against its recorded diff.

TC-1578 verifies that the retired gates are absent. NFR-039's history criteria
apply to any gate in scope under NFR-043. There are currently no such gates or
active test cases for those criteria.

## Test Matrix Rules

1. Every acceptance criterion and named constraint has at least one test case.
2. Authority, status, projection, and gate options are tested in their valid combinations.
3. Qualitative constraints are tested at their allowed and prohibited boundaries.
4. Missing status, ownership, provenance, disposition, and gate paths fail validation.
5. Provisional, normative, superseded, and historical state transitions are tested.
6. Cross-plane concepts, lossy transformations, high corpus failure, and stale decisions are covered as edge cases.

## Test Case Summary

| Test ID | Title | Type | Priority | Traces To |
|---|---|---|---|---|
| TC-001 | Root index contains every required artifact | Static | P0 | FR-001-AC-1, FR-001-CON-1 |
| TC-002 | Indexed artifacts use exactly one allowed status | Static | P0 | FR-001-AC-2 |
| TC-003 | Provisional artifacts link their resolution gate | Static | P0 | FR-001-AC-3 |
| TC-004 | Superseded decisions retain history and one successor | Static | P1 | FR-001-AC-4 |
| TC-005 | Authority matrix covers every required concern | Manual | P0 | FR-002-AC-1 |
| TC-006 | Authored knowledge and runtime authority remain distinct | Manual | P0 | FR-002-AC-2 |
| TC-007 | Generated types and schemas are derived artifacts | Static | P0 | FR-002-AC-3 |
| TC-008 | Analytical projections require source and transform provenance | Static | P1 | FR-002-AC-4 |
| TC-009 | Ownership table includes owners and non-responsibilities | Static | P0 | FR-003-AC-1 |
| TC-010 | Quire boundary preserves the rendering-removal decision | Manual | P0 | FR-003-AC-2, FR-003-CON-1 |
| TC-011 | Quoin distribution and module vocabulary ownership are distinct | Manual | P0 | FR-003-AC-3 |
| TC-012 | Persistence, UI, and shared-contract authority remain downstream concerns | Manual | P1 | FR-003-AC-4, FR-003-CON-2 |
| TC-013 | Compiler metamodel and kernel types are separately inventoried | Static | P0 | FR-004-AC-1 |
| TC-014 | Example concepts retain identity across one primary data plane | Manual | P1 | FR-004-AC-2 |
| TC-015 | Structural kind and semantic role are independent | Static | P0 | FR-004-AC-3 |
| TC-016 | Static and dynamic extension behavior does not conflict | Manual | P0 | FR-004-AC-4 |
| TC-017 | Core and module package topology has explicit version ownership | Static | P0 | FR-005-AC-1 |
| TC-018 | Four required generated consumer surfaces are specified | Static | P0 | FR-005-AC-2 |
| TC-019 | Authoring model excludes Python schema decorators | Static | P1 | FR-005-AC-3 |
| TC-020 | Generated packages exclude application-framework adapters | Static | P0 | FR-005-AC-4 |
| TC-021 | Export, target, mapping, and profile concepts are distinct | Manual | P0 | FR-006-AC-1 |
| TC-022 | Each representation includes a best-fit use and non-use | Manual | P0 | FR-006-AC-2 |
| TC-023 | Markdown mapping covers frontmatter, headings, prose, and tables | Static | P0 | FR-006-AC-3 |
| TC-024 | Lossy transformations require declaration and provenance | Static | P0 | FR-006-AC-4 |
| TC-025 | Compatibility policy covers schema evolution and Avro preservation | Manual | P0 | FR-007-AC-1, FR-007-CON-1 |
| TC-026 | TypeSpec gate includes explicit pass criteria cited by ADR-0005 | Static | P0 | FR-007-AC-2 |
| TC-027 | Corpus-review method accounts for the complete declared scope | Manual | P0 | FR-007-AC-3 |
| TC-028 | A high corpus failure rate pauses promotion rather than weakening the contract | Manual | P0 | FR-007-CON-2 |
| TC-029 | Required ADR inventory and statuses are complete | Static | P0 | FR-008-AC-1 |
| TC-030 | Every known Quire conflict has a disposition | Manual | P0 | FR-008-AC-2 |
| TC-031 | ADRs keep rendering and generation outside Quire core | Static | P0 | FR-008-AC-3 |
| TC-032 | TypeSpec ADR links its resolution ticket and superseding ADR | Static | P0 | FR-008-AC-4 |
| TC-033 | Root-index walkthrough satisfies the stakeholder governance need | Manual | P0 | StR-001-VC-1 |
| TC-034 | Authored requirement resolves to Markdown authority | Manual | P0 | US-001-AC-1 |
| TC-035 | Verification run resolves to runtime authority and report projection | Manual | P0 | US-001-AC-2 |
| TC-036 | Undecided TypeSpec gate resolves to provisional plus resolution ticket | Manual | P0 | US-002-AC-1 |
| TC-037 | Ungated database cutover resolves to blocked | Manual | P0 | US-002-AC-2 |
| TC-038 | Required-artifact inventory reaches 100 percent | Static | P0 | NFR-001-AC-1 |
| TC-039 | Internal-link scan reports zero broken links | Static | P0 | NFR-001-AC-2 |
| TC-040 | Index scan reports zero missing or ambiguous statuses | Static | P0 | NFR-001-AC-3 |
| TC-041 | Conflict review reports zero missing dispositions | Manual | P0 | NFR-001-AC-4 |
| TC-042 | Standalone review answers every required architecture topic | Manual | P1 | NFR-002-AC-1 |
| TC-043 | Terminology review reports zero undefined normative terms | Manual | P1 | NFR-002-AC-2 |
| TC-044 | Decision review requires no chat-history context | Manual | P0 | NFR-002-AC-3 |
| TC-045 | Issue diff contains no runtime or generated source changes | Static | P0 | NFR-003-AC-1 |
| TC-046 | Release inspection reports zero issue #8 publications | Manual | P0 | NFR-003-AC-2 |
| TC-047 | Repository inspection reports zero external mutations | Manual | P0 | NFR-003-AC-3 |
| TC-048 | Review finds no provisional decision labeled final | Manual | P0 | NFR-003-AC-4 |
| TC-049 | Identity model separates package, type, definition, and occurrence | Manual | P0 | FR-004-AC-5 |
| TC-050 | Artifact relocation and rendering preserve semantic identity | Property | P0 | FR-004-AC-6 |
| TC-051 | Transformation failures remain explicit and non-authoritative | Manual | P0 | FR-006-AC-5 |
| TC-052 | Transformation declarations expose purity and external effects | Manual | P1 | FR-006-AC-6 |
| TC-053 | Supersession cycles fail without arbitrary resolution | Property | P0 | FR-001-AC-5 |
| TC-054 | Repository snapshot fields are complete | Static | P0 | FR-009-AC-1 |
| TC-055 | Corpus and module pins are immutable and complete | Static | P0 | FR-009-AC-2 |
| TC-056 | In-flight contract work is source-cited | Analysis | P0 | FR-009-AC-3 |
| TC-057 | Unavailable and unstable inputs retain consequences | Static | P0 | FR-009-AC-4 |
| TC-058 | Pre-sign-off drift is explicitly recorded | Static | P0 | FR-009-AC-5 |
| TC-059 | Every repository and contract family has a disposition | Static | P0 | FR-010-AC-1 |
| TC-060 | Every contract resolves to source or generated evidence | Static | P0 | FR-010-AC-2 |
| TC-061 | Unknown and unavailable contract properties stay explicit | Static | P0 | FR-010-AC-3 |
| TC-062 | Contract representations retain their data-plane role | Static | P1 | FR-010-AC-4 |
| TC-063 | Inventory IDs and evidence references are valid | Static | P0 | FR-010-AC-5 |
| TC-064 | Every contract has one allowed fit disposition | Static | P0 | FR-011-AC-1 |
| TC-065 | Repeated concepts have parity or not-comparable evidence | Static | P0 | FR-011-AC-2 |
| TC-066 | Field and semantic mismatches reach the conflict ledger | Analysis | P0 | FR-011-AC-3 |
| TC-067 | Unproven equivalence cannot be classified fit | Static | P0 | FR-011-AC-4 |
| TC-068 | Dynamic-schema findings reuse existing issues | Manual | P1 | FR-011-AC-5 |
| TC-069 | Repository and concept impacts are complete | Static | P0 | FR-012-AC-1 |
| TC-070 | Disruptive findings name controls and gates | Analysis | P0 | FR-012-AC-2 |
| TC-071 | Active-work overlaps include sequencing consequences | Manual | P0 | FR-012-AC-3 |
| TC-072 | Recommendations never imply migration approval | Static | P0 | FR-012-AC-4 |
| TC-073 | SpecReview links all required evidence artifacts | Static | P0 | FR-013-AC-1 |
| TC-074 | Issue acceptance criteria receive source-cited dispositions | Analysis | P0 | FR-013-AC-2 |
| TC-075 | Contract-affecting drift prevents ready status | Static | P0 | FR-013-AC-3 |
| TC-076 | Remaining program gates are named | Manual | P0 | FR-013-AC-4 |
| TC-077 | Unknown and low-confidence findings remain visible | Manual | P0 | FR-013-AC-5 |
| TC-078 | External repository source changes remain zero | Static | P0 | NFR-005-AC-1 |
| TC-079 | Existing runtime and contract source changes remain zero | Static | P0 | NFR-005-AC-2 |
| TC-080 | Publication, catalog, and enforcement changes remain zero | Manual | P0 | NFR-005-AC-3 |
| TC-081 | Requirements remain intact when findings are adverse | Manual | P0 | NFR-005-AC-4 |
| TC-082 | Every machine-readable evidence artifact validates | Static | P0 | NFR-004 |
| TC-083 | Unchanged pinned inputs produce identical normalized evidence | Property | P0 | NFR-004 |
| TC-084 | Evidence references resolve at recorded revisions | Static | P0 | NFR-004 |
| TC-085 | Manual assessments carry method, rationale, and confidence | Manual | P1 | NFR-004 |
| TC-086 | Reviewer compares a repeated concept end to end | Manual | P0 | US-003-AC-1 |
| TC-087 | Unconfirmed consumer remains explicit and non-compatible | Manual | P0 | US-003-AC-2 |
| TC-088 | Volatile external collections prove access and full enumeration | Static | P0 | FR-009-AC-6 |
| TC-089 | Exact compiler, emitter, generator, validator, and native tool versions are retained | Static | P0 | FR-014-AC-1 |
| TC-090 | Two source packages import a versioned semantic core without flattening ownership | Static | P0 | FR-014-AC-2 |
| TC-091 | Slice contains an artifact and semantic object with separate identity and role | Static | P0 | FR-014-AC-3 |
| TC-092 | Slice contains a recursive relation with a stable identity reference | Static | P0 | FR-014-AC-3 |
| TC-093 | Slice contains a versioned event with provenance and causation | Static | P0 | FR-014-AC-3 |
| TC-094 | Slice contains verification run and evidence records | Static | P0 | FR-014-AC-3 |
| TC-095 | Slice contains a discriminated result with success, failure, and not-computed variants | Static | P0 | FR-014-AC-3 |
| TC-096 | Slice distinguishes extension policy, optional absence, and explicit null | Static | P0 | FR-014-AC-3 |
| TC-097 | Official JSON Schema output declares draft 2020-12 and stable modular IDs/refs | Static | P0 | FR-015-AC-1 |
| TC-098 | JSON Schema preserves constraints, sealed objects, recursion, and optional-versus-null | Static | P0 | FR-015-AC-1 |
| TC-099 | JSON Schema preserves the discriminated result alternatives | Static | P0 | FR-015-AC-1 |
| TC-100 | Official Protobuf output preserves package, field numbers, and reservations | Static | P0 | FR-015-AC-2 |
| TC-101 | Protobuf optionality and wire-only limitations receive explicit dispositions | Static | P0 | FR-015-AC-2 |
| TC-102 | Invalid or unsupported TypeSpec produces a source-located nonzero diagnostic | Static | P0 | FR-015-AC-3 |
| TC-103 | Package versioning and deprecation compile or retain a precise limitation | Analysis | P1 | FR-015-AC-4 |
| TC-104 | Custom semantic IR is versioned, deterministic, and source-located | Static | P0 | FR-016-AC-1 |
| TC-105 | Semantic IR keeps structural kind, semantic role, identity, optionality, nullability, constraints, recursion, and provenance | Static | P0 | FR-016-AC-1 |
| TC-106 | Generated TypeScript compiles and exposes ordinary importable types | Static | P0 | FR-016-AC-2 |
| TC-107 | Generated Python/Pydantic compiles and exposes ordinary importable models | Static | P0 | FR-016-AC-2 |
| TC-108 | Generated Rust/Serde compiles and exposes ordinary importable structs and enums | Static | P0 | FR-016-AC-2 |
| TC-109 | Custom JSON Schema disposition agrees with official output or names each mismatch | Static | P0 | FR-016-AC-3 |
| TC-110 | Protobuf mapping disposition agrees with official output or names each mismatch | Static | P0 | FR-016-AC-3 |
| TC-111 | Arrow projection declares authority, flattening, recursion loss, and provenance | Analysis | P0 | FR-016-AC-4 |
| TC-112 | Markdown mapping declares locations and preservation without rendering ownership | Analysis | P0 | FR-016-AC-4 |
| TC-113 | Two clean generations have identical normalized bytes and no unexplained diff | Property | P0 | FR-017-AC-1, NFR-006 |
| TC-114 | Native Rust, TypeScript, and Python consumers compile and construct the shared valid fixture | Static | P0 | FR-017-AC-2 |
| TC-115 | Applicable targets agree on valid and invalid golden fixture dispositions | Static | P0 | FR-017-AC-3 |
| TC-116 | Generated cross-package references resolve in every native package | Static | P0 | FR-017-AC-4 |
| TC-117 | Patch, additive, and breaking revisions classify consistently | Static | P0 | FR-017-AC-4 |
| TC-118 | Source diagnostics, generation duration, and output size are retained without production claims | Analysis | P1 | FR-017-AC-5 |
| TC-119 | Every required capability has command, version, sample, result, disposition, and rationale | Analysis | P0 | FR-018-AC-1, NFR-007 |
| TC-120 | Recommendation states extension maintenance cost and cost of being wrong | Analysis | P0 | FR-018-AC-2, NFR-007 |
| TC-121 | Owner decision is recorded in a normative ADR that supersedes the conditional ADR and names TypeSpec | Static | P0 | FR-018-AC-3, NFR-007 |
| TC-122 | The spike cannot self-promote or self-reject an ADR; the owner decides | Manual | P0 | FR-018-AC-4 |
| TC-124 | The spike package is private, has no publish configuration, and the retained validation record reports zero publication and repository mutations | Static | P0 | NFR-006 |
| TC-125 | Evidence schema rejects missing methods, versions, results, limits, consequences, rationales, or confidence | Static | P0 | NFR-007 |
| TC-126 | Adverse evidence remains failed or partial and requirements remain unchanged | Manual | P0 | NFR-007 |
| TC-127 | Reviewer runs one command and observes equivalent native consumer construction | Manual | P0 | US-004-AC-1 |
| TC-128 | Toolchain-defect partial is retained with its workaround, tracked as a defect, and leaves Avro/consumers unchanged | Manual | P0 | US-004-AC-2 |
| TC-129 | Root-index walkthrough resolves the evidence, recommendation, and recorded owner decision | Manual | P0 | StR-001-VC-1 |
| TC-130 | V1 contract names TypeSpec as the structural source per ADR-0005 | Static | P0 | FR-019-AC-1 |
| TC-131 | Source, IR, package, mapping, profile, and lock identities and versions remain distinct | Static | P0 | FR-019-AC-2 |
| TC-132 | Every semantic IR node retains stable identity and source or generated origin | Unit | P0 | FR-019-AC-3, FR-019-CON-1 |
| TC-133 | Unknown source or IR contract version emits diagnostics and zero target artifacts | Unit | P0 | FR-019-AC-4, FR-019-CON-2 |
| TC-134 | V1 contract changes no current Avro authority | Static | P0 | FR-019-AC-5 |
| TC-135 | Every structural kind has one normative IR shape and valid/invalid fixtures | Static | P0 | FR-020-AC-1 |
| TC-136 | Structural kind and namespaced semantic roles vary independently | Unit | P0 | FR-020-AC-2 |
| TC-137 | Required, optional, nullable, and defaulted states remain distinct across core targets | Property | P0 | FR-020-AC-3 |
| TC-138 | Generated-name and source-path renames preserve stable semantic identities | Property | P0 | FR-020-AC-4, FR-020-CON-1 |
| TC-139 | Recursive references and namespaced extensions preserve graph identity | Property | P0 | FR-020-AC-5 |
| TC-140 | Open and closed unknown values never become known zero/default values | Unit | P0 | FR-020-AC-6, FR-020-CON-2 |
| TC-141 | Compatible package graphs resolve to one deterministic identity-ordered graph without writing a second lock | Property | P0 | FR-021-AC-1 |
| TC-142 | Identity, version, export, and cycle conflicts report every locus | Unit | P0 | FR-021-AC-2 |
| TC-143 | Profile selection never mutates semantic definitions | Property | P0 | FR-021-AC-3 |
| TC-144 | Unknown manifest keys fail while namespaced extension keys preserve | Unit | P0 | FR-021-AC-4 |
| TC-145 | Dynamic and static consumption share one resolved identity graph | Analysis | P0 | FR-021-AC-5 |
| TC-146 | Shared package contract excludes Quoin registry transport and install policy | Static | P0 | FR-021-AC-6 |
| TC-2685 | The schema and Rust semantic-IR reader accept the existing owner/name package identity and hierarchical owner/name/path identities with valid lowercase segments. | Unit | P0 | FR-021-AC-8 |
| TC-2686 | The schema and Rust semantic-IR reader refuse empty, uppercase, trailing, doubled, and invalid-character package identity segments. | Unit | P0 | FR-021-AC-8 |
| TC-2687 | The generated npm package name preserves all legacy two-component names exactly, including underscores, and encodes hierarchical names in a collision-free distinct scope. | Unit | P0 | FR-065-AC-4 |
| TC-2690 | The semantic-IR reader admits hierarchical package, construct-module, population-module and type identities and reports exact malformed package/module sites. | Unit | P0 | FR-021-AC-8 |
| TC-2691 | A package manifest and dependency graph with hierarchical root, package and import identities is accepted. | Unit | P0 | FR-021-AC-8 |
| TC-2692 | Malformed package manifest and dependency graph identities are refused at their exact schema paths. | Unit | P0 | FR-021-AC-8 |
| TC-2693 | The embedded v2 module manifest schema accepts hierarchical imports and import_types keys. | Unit | P0 | FR-021-AC-8 |
| TC-2694 | The embedded v2 module manifest schema rejects malformed imports and import_types keys at the propertyNames locus. | Unit | P0 | FR-021-AC-8 |
| TC-2695 | The hierarchical npm mapping is collision-free and a valid identity whose mapping exceeds npm's 214-character package-name limit is refused with the typed package-name error. | Unit | P0 | FR-065-AC-4 |
| TC-147 | Exports, targets, mappings, and profile options validate independently | Unit | P0 | FR-022-AC-1 |
| TC-148 | Every transformation kind has distinct required fields and semantics | Static | P0 | FR-022-AC-2 |
| TC-149 | Lossy output requires profile permission and complete omission identities | Unit | P0 | FR-022-AC-3 |
| TC-150 | Bidirectional mappings satisfy declared get/put lens laws | Property | P0 | FR-022-AC-4 |
| TC-151 | Pure transforms cannot hide external effects and effectful transforms record provenance | Unit | P0 | FR-022-AC-5 |
| TC-152 | Invalid, unsupported, unavailable, partial, and lossy outcomes remain distinct | Unit | P0 | FR-022-AC-6 |
| TC-153 | Every representation declares mapping fields, fit/non-use, and compatibility method | Static | P0 | FR-023-AC-1 |
| TC-154 | Markdown fixtures cover semantic loci and an unrepresentable construct | Snapshot | P0 | FR-023-AC-2 |
| TC-155 | Removed Protobuf names/numbers stay reserved and declaration order never assigns them | Unit | P0 | FR-023-AC-3 |
| TC-156 | SQL mapping cannot claim physical DDL or migration state as semantic source | Static | P0 | FR-023-AC-4 |
| TC-157 | Columnar and delimited fixtures reject undeclared loss and implicit type inference | Unit | P0 | FR-023-AC-5 |
| TC-158 | Specialized formats remain unselected without a concrete measured boundary | Analysis | P0 | FR-023-AC-6 |
| TC-159 | Independent backends consume one IR and return one output/diagnostic envelope | Integration | P0 | FR-024-AC-1 |
| TC-160 | Core target contracts define native API and runtime validation behavior | Static | P0 | FR-024-AC-2 |
| TC-161 | Generated semantic packages contain no application/framework dependency | Static | P0 | FR-024-AC-3 |
| TC-162 | Unsupported target features cannot degrade to any, generic maps, or empty models | Unit | P0 | FR-024-AC-4 |
| TC-163 | Backend qualification distinguishes upstream generation from custom retention | Analysis | P0 | FR-024-AC-5 |
| TC-164 | Agent IX custom compiler and codegen source contract requires AGPL-3.0-or-later | Static | P0 | FR-024-AC-6 |
| TC-165 | Compatibility corpus covers every change family and disposition | Unit | P0 | FR-025-AC-1 |
| TC-166 | Cross-target disagreement yields the most restrictive disposition | Property | P0 | FR-025-AC-2 |
| TC-167 | Open/closed enum and unknown-field policies control compatibility explicitly | Unit | P0 | FR-025-AC-3 |
| TC-168 | Authority and loss changes can break identical structural schemas | Unit | P0 | FR-025-AC-4 |
| TC-169 | Unknown and stale consumers remain visible and block promotion | Unit | P0 | FR-025-AC-5 |
| TC-170 | Avro readers remain compatibility inputs until their retirement gate | Static | P0 | FR-025-AC-6 |
| TC-171 | Dynamic and generated consumers agree on one fixture and normalized IR | Integration | P0 | FR-026-AC-1 |
| TC-172 | Static consumers apply preserve/reject/surface unknown-module policy exactly | Unit | P0 | FR-026-AC-2 |
| TC-174 | Existing Avro positive and negative fixtures cross the bridge without widening | Integration | P0 | FR-026-AC-4 |
| TC-175 | Missing versions, imports, adapters, and identity conflicts emit no empty model | Unit | P0 | FR-026-AC-5 |
| TC-176 | Quire, Quoin, module, compiler, and consumer ownership remains allocated | Static | P0 | FR-026-AC-6 |
| TC-177 | Two isolated locked contract-normalization passes have byte-identical normalized documents | Property | P0 | NFR-008 |
| TC-178 | Locked contract validation resolves only declared local inputs and refuses undeclared acquisition | Integration | P0 | NFR-008 |
| TC-179 | Every emitted file is reconciled by exactly one output-manifest entry | Static | P0 | NFR-008 |
| TC-180 | Retained output contains no environment-specific absolute path | Static | P0 | NFR-008 |
| TC-181 | All core target contracts declare the same verdict for each shared conformance fixture | Integration | P0 | NFR-009 |
| TC-182 | Accepted fixture expectations normalize to one canonical semantic value across target contracts | Property | P0 | NFR-009 |
| TC-183 | No core target contract permits an unsupported feature to widen silently | Unit | P0 | NFR-009 |
| TC-184 | Every target contract requires generated API elements to link to stable semantic identity metadata | Static | P0 | NFR-009 |
| TC-185 | Compiler request and output contracts reject hostile names, absolute paths, and traversal outside the output root | Integration | P0 | NFR-010 |
| TC-186 | Locked contract validation has zero undeclared remote references or acquisition paths | Integration | P0 | NFR-010 |
| TC-187 | Hostile schema, template, example, and option fixtures remain inert data during contract validation | Fuzz | P0 | NFR-010 |
| TC-188 | Issue #9 adds no executable generator dependency; future generator contracts require exact locks and provenance | Static | P0 | NFR-010 |
| TC-189 | Target and compiler contracts require explicit disposition of high/critical generator dependency findings | Static | P0 | NFR-010 |
| TC-190 | Every public contract has a versioned schema and positive/negative examples | Static | P0 | NFR-011 |
| TC-191 | Independent reader passes core fixtures without private compiler state | Integration | P0 | NFR-011 |
| TC-192 | Extension keys require namespaced identity and version | Static | P0 | NFR-011 |
| TC-193 | Unknown required capabilities fail before target generation | Unit | P0 | NFR-011 |
| TC-194 | Unknown preservable extensions survive a no-op round trip unchanged | Property | P0 | NFR-011 |
| TC-196 | Current Avro, package, and module fixture suites remain unchanged and passing | Integration | P0 | NFR-012 |
| TC-197 | Issue #9 publishes no package and changes no catalog pin | Static | P0 | NFR-012 |
| TC-198 | Every compiler, publication, enforcement, database, migration, and retirement action retains its own gate | Static | P0 | NFR-012, NFR-012-AC-2 |
| TC-199 | Owner records the v1 structural-source decision before merge | Manual | P0 | NFR-012-AC-1 |
| TC-200 | Independent adapters and backends share stable diagnostic codes and causal envelopes | Unit | P0 | FR-024-AC-7 |
| TC-202 | Oversized and cyclic hostile inputs terminate at declared resource limits | Fuzz | P0 | NFR-010 |
| TC-203 | A `0..1` field with `presence: optional` authored explicitly validates and re-serializes byte-identically; the same field with `presence` omitted fails validation | Property | P0 | FR-027-AC-1, FR-020-AC-7, US-006-EX-1 |
| TC-204 | A `1..*` field preserves `ordered` and `unique` flags | Unit | P0 | FR-027-AC-2 |
| TC-206 | `upper < lower` and `lower < 0` fail at the field locus; `0..0` validates | Unit | P0 | FR-027-AC-4 |
| TC-207 | `unit` validates on a scalar field and fails on a record field | Unit | P0 | FR-027-AC-5, FR-027-CON-2 |
| TC-208 | Every fixture declaring `2.0.0` validates, with `multiplicity` authored directly and never derived from `presence` | Integration | P0 | FR-027-AC-6 |
| TC-209 | FR-006 `ConfigVersion` fields express as fields with zero declared loss | Analysis | P0 | FR-027-AC-7 |
| TC-210 | A `belongs_to` structural relationship validates and round-trips byte-identically | Property | P0 | FR-028-AC-1, FR-020-AC-7, US-006-EX-2 |
| TC-211 | An unknown relationship `category` fails at the relationship locus | Unit | P0 | FR-028-AC-2 |
| TC-212 | An operation with params, bounded return, and present pre/post clauses validates | Unit | P0 | FR-028-AC-3 |
| TC-213 | An operation whose `post[]` names an absent clause fails at the operation locus | Unit | P0 | FR-028-AC-4 |
| TC-214 | An `ocl` clause with `text` and `sourceSpan` validates, a `filament` clause validates and its `text` round-trips byte-identical with no parsed-content property, and the schema declares no parsed-content property | Static | P0 | FR-028-AC-5, FR-028-CON-2, US-006-EX-3 |
| TC-215 | A namespaced clause language validates and a bare unknown language fails | Unit | P0 | FR-028-AC-6 |
| TC-216 | `relationships[]` or `operations[]` on a non-record type definition fails | Unit | P0 | FR-028-AC-7 |
| TC-217 | Absent `relationships[]`, `operations[]`, and `clauses[]` read as empty on a type definition | Unit | P0 | FR-028-CON-1 |
| TC-218 | FR-006 `overlay` relationship and an `ocl` invariant express with zero declared loss | Analysis | P0 | FR-028-AC-8 |
| TC-219 | Every closed constraint keyword has a positive fixture whose operands validate | Unit | P0 | FR-029-AC-1 |
| TC-220 | Keyword `mnimum` fails at the constraint locus | Unit | P0 | FR-029-AC-2, US-006-EX-4 |
| TC-221 | A `min` constraint with a string operand fails | Unit | P0 | FR-029-AC-3 |
| TC-222 | A `pattern` constraint without `dialect` fails | Unit | P0 | FR-029-AC-4 |
| TC-223 | The v1.1 schema has no `keyword: string` path and no untyped `operands` path | Static | P0 | FR-029-AC-5 |
| TC-224 | Every v1 fixture constraint uses a closed keyword, or its correction is recorded | Static | P0 | FR-029-CON-1 |
| TC-225 | Keyword addition classifies additive; removal or retyping classifies breaking | Unit | P0 | FR-029-CON-2 |
| TC-226 | FR-006 `versionNumber` `min: 1` expresses as a typed constraint | Analysis | P1 | FR-029-AC-6 |
| TC-227 | A `2.0.0` document with `source.dialect: typespec` validates, and one with `spec-bundle` validates | Unit | P0 | FR-030-AC-1 |
| TC-228 | The JSON Schema `$schema` URI as `source.dialect` fails with a diagnostic citing ADR-0005 | Unit | P0 | FR-030-AC-2 |
| TC-229 | Manifest targets `rust`/`markdown` validate; target `go` fails at its entry | Unit | P0 | FR-030-AC-3 |
| TC-230 | Manifest, target-contract, and representation schemas reference the shared common enumerations | Static | P0 | FR-030-AC-4, FR-030-CON-2 |
| TC-232 | Withdrawn (retired in PLAT-2337): The TypeScript Ajv reader and the Python `jsonschema` reader (`tests/`) agree on every golden and negative fixture | Integration | P0 | FR-020-AC-8 |
| TC-233 | Generated `2.0.0` documents with all five new node kinds round-trip the normalized serialization byte-identically | Property | P0 | FR-020-AC-7 |
| TC-1803 | Withdrawn (retired in PLAT-2337): The Python reader materializes `nullable: true` only for the input `true`, and `nullable: false` for each of `1`, `"true"`, `null`, `{}`, and an absent `nullable` member (fcd#187) | Unit | P0 | FR-020-AC-7 |
| TC-237 | `ordered: true` or `unique: true` on a `1..1` field fails at the field locus | Unit | P0 | FR-027-AC-8 |
| TC-238 | Multiplicity narrowing classifies breaking; widening classifies additive | Unit | P0 | FR-027-AC-9 |
| TC-239 | A relationship `target` resolving to no type definition or selected package graph export fails at the relationship locus | Unit | P0 | FR-028-AC-9 |
| TC-240 | A composite cycle or composite self-reference fails at the closing relationship; a non-composite self-reference validates | Unit | P0 | FR-028-AC-10 |
| TC-241 | Two clauses sharing a `clauseId` in one type definition fail validation | Unit | P0 | FR-028-AC-11 |
| TC-242 | The IR `category` enumeration equals the quire-rs FR-040 `EdgeCategory` registry | Integration | P0 | FR-028-AC-12 |
| TC-243 | Added relationship classifies conditional; added operation/clause classifies additive; removed or retargeted classifies breaking | Unit | P0 | FR-028-AC-13 |
| TC-244 | `minLength` applied to an `integer` scalar fails at the constraint locus | Unit | P0 | FR-029-AC-7 |
| TC-245 | A `pattern` whose `regex` does not compile under `ecma-262` fails validation | Unit | P0 | FR-029-AC-8 |
| TC-246 | `contractVersion: "1.3.0"` fails before emission; `2.0.0` with `source.dialect: avro` fails at `source.dialect` | Unit | P0 | FR-030-AC-5, FR-030-AC-6 |
| TC-248 | `tsp compile packages/semantic-core` exits 0 with zero diagnostics under the pinned compiler | Compile | P0 | FR-031-AC-1 |
| TC-249 | Compiled models, unions, enums and scalars exactly equal inventory.json; ConstraintDecl is reported under unions and each of the six named adjacent-envelope helpers under wireUnions, nowhere under unions; each helper has its specified purpose, and adding Entity, Any or another helper fails naming the undeclared declaration | Unit | P0 | FR-031-AC-2, NFR-014-AC-1 |
| TC-250 | `ConstraintKeyword` and the eleven constraint models match the FR-029 keyword set and operand shapes; the emitted schema rejects a twelfth | Unit | P0 | FR-031-AC-3 |
| TC-251 | `EdgeCategory`, `ConstraintKeyword`, and `ClauseLanguage` equal the IR schema enumerations in a contract test | Unit | P0 | FR-031-AC-4 |
| TC-252 | No property in the compiled program resolves to `unknown` or an untyped record except `DefaultDecl.value` | Static | P0 | FR-031-AC-5, FR-031-CON-2 |
| TC-253 | Adding one independent model at a new minor changes only its schema and the bundle index; a deliberate wire-form change may change the owning model and referenced helper-union schemas, while unrelated prior schemas remain byte-identical | Snapshot | P0 | FR-031-AC-6 |
| TC-254 | The grammar lives under `packages/semantic-core/` (every shipped path resolves inside it), is compiled by the root-installed toolchain, is published rather than `private`, and no `spikes/` file imports it | Static | P0 | FR-031-CON-1 |
| TC-255 | `kernel-scalars.json` has exactly one entry per `KernelScalar` member and only `JsonObject` names `any` | Static | P0 | FR-032-AC-1 |
| TC-256 | The semantic-core reader rejects `Decimal` without `decimal` and `String` with `decimal` | Unit | P0 | FR-032-AC-2 |
| TC-257 | Every entry's `irScalar` is in the IR v1 scalar enumeration, except `JsonObject` → `any` | Static | P0 | FR-032-AC-3 |
| TC-258 | A further enum member `Any` added to the source fails the inventory test | Unit | P0 | FR-032-AC-4, US-007-EX-3 |
| TC-259 | Every `type.target` in the committed FR-006 `FieldDecl[]` fixture is `UUID`, `Integer`, `String`, `Timestamp`, `JsonObject`, or a `SemanticId` | Unit | P1 | FR-032-AC-5 |
| TC-260 | A `KernelScalar` addition classifies additive; removal or re-representation classifies breaking, keyed on member name | Unit | P0 | FR-032-CON-1 |
| TC-261 | One schema file exists per inventory model, public union, wireUnion and enum with an absolute `$id` under the package base | Static | P0 | FR-033-AC-1 |
| TC-262 | Every element of the FR-006 `FieldDecl[]` fixture validates against `FieldDecl.json` under Ajv strict mode with no alias; TypeRef.target and constraint values use their adjacent {kind, value} forms | Unit | P0 | FR-033-AC-2, US-007-EX-1 |
| TC-263 | Each negative fixture fails against its named model or union schema; every model and union has a negative fixture, including malformed and untagged adjacent-union forms | Unit | P0 | FR-033-AC-3 |
| TC-264 | Regenerating twice yields byte-identical output; a mutated byte makes the `check` script fail naming the file | Snapshot | P0 | FR-033-AC-4, FR-033-CON-1 |
| TC-1914 | The staged npm archive uses the requested version in its manifest, TypeSpec and complete Draft 2020-12 schema graph. An invalid schema, stale identifier or missing reference fragment fails offline validation. The independently selectable carrier and committed projections stay outside the release staging operation. | Integration | P0 | FR-033-AC-5 |
| TC-266 | The normalization step is isolated (one function, one call site) | Analysis | P1 | FR-033-CON-2 |
| TC-267 | `lowering.json` has one row per grammar-model property, including helper-union branch selection and payload unwrapping; every `loss` is `none`, no helper creates an IR node, and a `loss` row fails the gate | Unit | P0 | FR-034-AC-1, FR-034-CON-1 |
| TC-268 | Reference lowerer mints identities, origins, kernel definitions, alias-per-constrained-field, and clause text per the FR-034 rules on the FR-006 set | Unit | P0 | FR-034-AC-2 |
| TC-269 | After adjacent helper-union envelopes are unwrapped, the lowered FR-006 document equals `config-version-v2.json` in the structural comparison ignoring minted identities and semantic-core extensions | Unit | P0 | FR-034-AC-3 |
| TC-270 | `UnitSymbol` rejects ``, `k g`, `kg²` and accepts `kg`, `m/s`, `ms`, `10*3.m` | Unit | P0 | FR-034-AC-4 |
| TC-271 | A `Decimal` field lowers with the `decimal` extension carrying `precision` and `scale`; the table records no loss for `TypeRef.decimal` | Unit | P0 | FR-034-AC-5, US-007-EX-2 |
| TC-272 | A lowering row recording `loss` fails the fixture gate | Unit | P0 | FR-034-AC-1 |
| TC-273 | The compiled program declares nothing outside `inventory.json` (kernel scope) | Unit | P0 | NFR-014-AC-1 |
| TC-274 | ARCH-005 and ADR-0002 each gain exactly one amendment paragraph naming the grammar and the module-vocabulary rule | Manual | P0 | NFR-014-AC-2 |
| TC-276 | `tspconfig.yaml` lists only official `@typespec/*` emitters and no custom emitter dependency exists | Static | P0 | NFR-014-AC-4 |
| TC-277 | Each reader-enforced grammar rule (bounds, flags, decimal presence, unit applicability, returns.unit, uniqueness keys, identity flag) has a negative fixture rejected at its locus; the FR-006 set reads clean | Unit | P0 | FR-031-AC-7, FR-032-AC-10, US-007-EX-4 |
| TC-278 | `spike:typespec:check` output is byte-identical before and after the semantic-core change | Snapshot | P0 | NFR-014-AC-5 |
| TC-279 | The lowered FR-006 document validates as `2.0.0` and both IR readers return zero diagnostics when the lowerer runs from the committed `FieldDecl[]` fixture | Integration | P0 | FR-034-AC-2 |
| TC-280 | Every case file, base bundle, and the corpus manifest validate against their conformance schemas | Unit | P0 | FR-035-AC-1 |
| TC-281 | Every base bundle validates against the published schemas it composes and yields zero oracle diagnostics | Unit | P0 | FR-035-AC-2, FR-035-CON-1 |
| TC-282 | Every case's `derivedFrom` names an existing artifact and its `quote` occurs verbatim; a quote that no longer occurs fails the gate | Unit | P0 | FR-035-AC-3, US-008-EX-1 |
| TC-284 | No case sets `provenance.blessedFromRun` | Unit | P0 | FR-035-AC-5 |
| TC-285 | No case's `ops` exceeds the 64-node budget, and the depth boundary case stays inside it using `x-repeat` | Unit | P1 | FR-035-AC-6 |
| TC-286 | An indexed `replace` or `remove` with no preceding `test` op fails the gate; a `test` op that no longer matches its base fails the run | Unit | P0 | FR-035-AC-7 |
| TC-287 | Deleting a case a `defect` row names fails the gate | Unit | P0 | FR-035-AC-8 |
| TC-288 | Every expected diagnostic validates against `common.schema.json#/$defs/diagnostic` and its `pointer` resolves in the built bundle | Unit | P0 | FR-035-AC-9 |
| TC-289 | Case ids are unique, match the declared pattern, and sit in the directory their `family` names | Unit | P0 | FR-035-AC-10, FR-035-CON-2, FR-035-CON-3 |
| TC-290 | The oracle's verdict equals every case's authored `expected` block, including codes, order, pointers, severities, and loci | Unit | P0 | FR-036-AC-1 |
| TC-291 | Two oracle runs over the corpus are byte-identical and the diagnostic order is unchanged under `LC_ALL=tr_TR.UTF-8` | Property | P0 | FR-036-AC-2, FR-036-CON-2 |
| TC-292 | Self-referential and mutual aliases report `ALIAS_CYCLE`. The oracle resolves a chain at the corpus bound and reports `DEPTH_LIMIT_EXCEEDED` above it. The oracle declares the corpus bound. The Node compiler's JSON nesting limit applies independently of alias hops. | Unit | P0 | FR-036-AC-3, FR-068-AC-22, NFR-020-AC-2 |
| TC-293 | Duplicate identity, alias cycle, unresolved occurrence definition, unresolved union payload, and unresolved sequence or map element are five distinct codes | Unit | P0 | FR-036-AC-4 |
| TC-294 | The oracle and harness import no judged implementation, read no clock, network, or environment, and add no dependency | Static | P0 | FR-036-AC-5, FR-036-CON-1 |
| TC-295 | For every `2.0.0` document whose `nullable` members are all already booleans, `normalized` is byte-identical to the corpus canonical form of the input and adds no member; for any other `2.0.0` document, `normalized` differs only in materializing each such `nullable` as `=== true` | Property | P0 | FR-036-AC-6 |
| TC-296 | An optional plus required addition classifies `breaking` naming both; the optional addition alone is `additive` under a preserving policy and `conditional` with none | Unit | P0 | FR-036-AC-7 |
| TC-297 | Every diagnostic the oracle emits validates against the published diagnostic schema and carries `owner`, `blocking`, `causes`, and `related` | Unit | P0 | FR-036-AC-8 |
| TC-298 | Each of the five package-context rules fires on a bundle supplying its member and stays silent on one that omits it | Unit | P0 | FR-036-AC-9 |
| TC-299 | A schema-decided case yields one diagnostic at the deepest failing instance location and no ancestor location beside it | Unit | P0 | FR-036-AC-10 |
| TC-300 | Every emitted code has a `diagnostic-codes.json` row citing a contract clause, and the sixteen frozen `reader-cases.json` codes are reused verbatim | Unit | P0 | FR-036-AC-11, FR-036-CON-3 |
| TC-301 | A value that is not an input bundle returns `invalid` with exactly one `INVALID_DOCUMENT` diagnostic at pointer `""` | Unit | P1 | FR-036-AC-1 |
| TC-302 | The harness runs the whole corpus against every registered adapter and exits zero on the committed corpus, registry, and register | Integration | P0 | FR-037-AC-1 |
| TC-303 | A stub result seeded with an extra, missing, reordered, repointed, relocated, or reclassified diagnostic fails, naming case, adapter, and locus | Unit | P0 | FR-037-AC-2, US-008-EX-2 |
| TC-304 | Two stub adapters that agree with each other but disagree with the oracle both fail | Unit | P0 | FR-037-AC-3, US-008-EX-4 |
| TC-305 | An `unavailable` adapter is an unmet row naming its owning issue and is no pass; an `available` adapter returning `unavailable` fails | Unit | P0 | FR-037-AC-4, US-008-EX-3 |
| TC-306 | A divergence entry the run does not reproduce fails the run, and the audit target reports an entry whose `reviewBy` date has passed | Unit | P0 | FR-037-AC-5 |
| TC-307 | Two harness runs over an unchanged corpus produce byte-identical reports and the harness source reads no clock | Property | P0 | FR-037-AC-6 |
| TC-308 | An adapter exiting non-zero, or emitting a result failing its schema, fails per case with a non-zero harness exit rather than a skip | Unit | P0 | FR-037-AC-7 |
| TC-309 | An `unsupported` result is accepted only where the case declares that adapter in `unsupportedBy`; an undeclared one fails | Unit | P0 | FR-037-AC-8 |
| TC-310 | A source analysis of `conformance/runner/` finds no adapter-to-adapter comparison and no import of adapter internals | Static | P0 | FR-037-AC-9, FR-037-CON-2 |
| TC-311 | An adapter answer for a case the corpus does not declare is rejected | Unit | P0 | FR-037-AC-7 |
| TC-312 | A `pointerCompatible: false` adapter passes on a different pointer scheme when code, severity, locus, classification, and bytes match, and fails on a wrong locus | Unit | P0 | FR-037-AC-11 |
| TC-313 | The registry declares the three adapter slots with owning issues, statuses, and the note that supplying a command is the owning issue's obligation | Static | P0 | FR-037-CON-1, FR-037-CON-3 |
| TC-314 | Every register row carries four case classes or a justified `notApplicable`; removing a case fails and names the row and class | Unit | P0 | FR-038-AC-1 |
| TC-315 | Unresolved import, package cycle, unknown mapping, duplicate identity, and undeclared loss each fail at an exact source locus | Unit | P0 | FR-038-AC-2 |
| TC-316 | Four cases realize the four `presence` by `nullable` combinations and the oracle distinguishes all four normalized forms | Unit | P0 | FR-038-AC-3 |
| TC-317 | Direct and mutual recursion are accepted; alias and composite cycles are rejected; a package cycle carries a different code from a recursive type graph | Unit | P0 | FR-038-AC-4 |
| TC-318 | Every `documentExpressible` defect row has a reproducing case that fails, and every other row names the static check that detects it | Unit | P0 | FR-038-AC-5, US-008-EX-5 |
| TC-319 | Every register row declares its deciding layer and the layer that produced its cases' diagnostics is the declared one | Unit | P1 | FR-038-AC-6 |
| TC-331 | The narrow build interface exports exactly six symbols | Static | P0 | FR-041-AC-1 |
| TC-332 | A seventh export fails the export-set assertion | Unit | P0 | FR-041-AC-1 |
| TC-333 | `buildSemanticIr` reproduces the committed semantic IR byte-for-byte | Snapshot | P0 | FR-041-AC-2 |
| TC-334 | An unresolved reference rejects with its locus and writes no output | Unit | P0 | FR-041-AC-3 |
| TC-335 | Two compiler CLI runs over one entrypoint are byte-identical | Property | P0 | FR-041-AC-4 |
| TC-336 | `tsp --emit` by absolute path with `--option` equals `compileSemanticIr` | Integration | P0 | FR-041-AC-5 |
| TC-337 | Neither `src/compiler/` nor anything else imports a module under `spikes/` | Static | P0 | FR-041-AC-6 |
| TC-338 | Emitted IR keeps the 1.0.0 envelope and the caller's generator | Unit | P0 | FR-041-AC-7, FR-041-CON-1 |
| TC-339 | Omitting the generator stamps the emitter package `name@version` | Unit | P0 | FR-041-AC-8 |
| TC-340 | Non-`AgentIx.Semantic` types are absent; locationless types are `synthetic` | Unit | P0 | FR-041-AC-9 |
| TC-341 | Two `baseDir` values relativise loci as `<path>:<line>` | Unit | P0 | FR-041-AC-10 |
| TC-342 | Emitted order matches under two `Intl.Collator` locales | Property | P0 | FR-041-AC-11 |
| TC-343 | `make lint` formats and typechecks `src/compiler/` | Static | P0 | FR-041-AC-12 |
| TC-344 | A deliberate declaration mismatch fails `tsc --noEmit` | Compile | P0 | FR-041-AC-12 |
| TC-345 | Every `src/compiler/**` manifest in the tree, and every added manifest, declares AGPL-3.0-or-later and no dependency is added | Static | P0 | FR-041-AC-13, FR-041-CON-5 |
| TC-346 | The compiler imports only `@typespec/*` packages declared in `package.json` | Static | P0 | FR-041-CON-3 |
| TC-347 | `@typespec/*` stay devDependencies and no runtime entry point is added | Static | P0 | FR-041-CON-4 |
| TC-348 | The promoted IR is never validated against the v1 IR schema | Static | P1 | FR-041-CON-2 |
| TC-349 | `emitTypeScript` reproduces the committed TypeScript golden | Snapshot | P0 | FR-042-AC-1 |
| TC-350 | `emitRust` reproduces the committed Rust golden | Snapshot | P0 | FR-042-AC-2 |
| TC-351 | Repeated backend calls on one IR return identical strings | Property | P0 | FR-042-AC-3 |
| TC-352 | Neither backend touches the filesystem, environment, clock, or network | Unit | P0 | FR-042-AC-4, FR-042-CON-2 |
| TC-353 | Each backend throws naming a base model absent from the IR | Unit | P0 | FR-042-AC-5 |
| TC-354 | `emitRust` throws naming a base-chain cycle instead of recursing | Unit | P0 | FR-042-AC-6 |
| TC-355 | A non-snake_case field receives a `#[serde(rename)]` attribute | Unit | P1 | FR-042-AC-7 |
| TC-356 | An enum renders as a union of its member values as string literals | Unit | P1 | FR-042-AC-8 |
| TC-357 | An optional field renders `Option<…>` in Rust and `?` in TypeScript | Unit | P1 | FR-042-AC-9 |
| TC-358 | Inventory records both backends as representative-slice-only | Static | P0 | FR-042-AC-10, FR-042-CON-1, FR-042-CON-3 |
| TC-360 | The ordered substitution table is the recorded rendering mechanism | Static | P1 | FR-042-CON-5 |
| TC-361 | The adapter reproduces the committed Python input schema | Snapshot | P0 | FR-043-AC-1 |
| TC-362 | `x-python-import` throws naming the offending key | Unit | P0 | FR-043-AC-2, FR-043-CON-1 |
| TC-363 | `customTypePath` and `default_factory` throw, including when nested | Unit | P0 | FR-043-AC-2, FR-043-CON-1 |
| TC-364 | Output carries the urn `$id`, no `$defs` `$id`/`$schema`, a title each | Unit | P0 | FR-043-AC-3 |
| TC-365 | `RecordString` is localised and carries `additionalProperties` | Unit | P0 | FR-043-AC-4, FR-043-CON-2 |
| TC-366 | The adapter is pure and leaves its input document unmutated | Property | P0 | FR-043-AC-5 |
| TC-369 | No module under `src/compiler/` spawns a process | Static | P0 | FR-043-AC-8, FR-043-CON-3 |
| TC-370 | `spike:typespec:check` matches the retained evidence with the documented locked dependencies | Integration | P0 | FR-044-AC-1 |
| TC-371 | The committed `evidence/custom.json` differs from the frozen issue #4 record in `command` alone | Static | P0 | FR-044-AC-2, FR-044-CON-1 |
| TC-372 | The runner seeds the committed `Cargo.lock` before its generate-lockfile branch | Static | P0 | FR-044-AC-3, FR-044-CON-2 |
| TC-373 | Seeding leaves the lockfile identical after `cargo check --offline --locked` | Integration | P0 | FR-044-AC-3 |
| TC-374 | With no committed lockfile, `--check` exits non-zero naming it | Unit | P0 | FR-044-AC-4 |
| TC-375 | Neither manifest names the spike emitter and its directory is gone | Static | P0 | FR-044-AC-5 |
| TC-376 | The lockfile holds no `file:`/`link:` and installs frozen | Integration | P0 | FR-044-AC-6, FR-044-CON-3 |
| TC-377 | The spike runner imports the promoted backends and defines none | Static | P0 | FR-044-AC-7 |
| TC-380 | Tree evidence that the promotion is in place and the root manifest lacks publish configuration | Static | P0 | FR-044-AC-10 |
| TC-381 | The feasibility doc carries the `## Retained evidence` note | Static | P1 | FR-044-AC-11 |
| TC-382 | A cargo cache missing a pinned crate is an unmet host prerequisite | Manual | P1 | FR-044-CON-4, FR-044-CON-5 |
| TC-383 | Compiler, backends, and adapter all repeat identically | Property | P0 | NFR-017-AC-1 |
| TC-384 | Only `command` differs between `evidence/custom.json` and the frozen issue #4 record | Static | P0 | NFR-017-AC-2 |
| TC-385 | Emitted ordering is unchanged under two collator locales | Property | P0 | NFR-017-AC-3 |
| TC-386 | `baseDir` is an explicit parameter, not an ambient read | Unit | P0 | NFR-017-AC-4 |
| TC-387 | A seeded lockfile survives `cargo check --offline --locked` unchanged | Integration | P0 | NFR-017-AC-5 |
| TC-388 | No dependency added, no `file:`/`link:` | Static | P0 | NFR-017-AC-6 |
| TC-389 | All three issue #42 host couplings are named in the feasibility doc | Static | P0 | NFR-017-AC-7 |
| TC-393 | Every promoted `src/compiler/**` manifest and every added package manifest declares AGPL-3.0-or-later | Static | P0 | NFR-018-AC-4 |
| TC-396 | No workflow, tag, or registry publication is added or triggered | Static | P0 | NFR-018-AC-7 |
| TC-397 | NFR-006 gains one paragraph recording the spike's new import direction | Static | P1 | FR-044-AC-12 |
| TC-398 | `FRONTEND_DIALECTS` equals the `frontendDialect` enum read from `common.schema.json`; a test that reads both fails when either changes alone | Unit | P0 | FR-045-AC-1 |
| TC-399 | `selectFrontend("json-schema")` throws a `TypeError` naming the value and the two permitted dialects | Unit | P0 | FR-045-AC-2 |
| TC-400 | `runFrontend` for `spec-bundle` returns `ir: null` and exactly one blocking diagnostic coded `agent-ix.compiler.FRONTEND_NOT_IMPLEMENTED` | Unit | P0 | FR-045-AC-3 |
| TC-401 | For a package whose TypeSpec sources fail to compile, the `typespec` frontend returns diagnostics and `ir: null` and does not throw | Unit | P0 | FR-045-AC-4 |
| TC-402 | Every shared fixture case runs through every implemented dialect it supplies | Unit | P0 | FR-045-AC-5 |
| TC-403 | No file under `src/compiler/frontend/` imports a module under `src/compiler/backends/`, and no frontend imports `@typespec/json-schema` | Static | P0 | FR-045-AC-6 |
| TC-404 | A frontend that returns a blocking diagnostic together with a non-null `ir` fails the seam's own contract test | Unit | P0 | FR-045-AC-7 |
| TC-405 | A `FrontendRequest` carrying a `resolution` for a package with two exports makes both export identities visible to the frontend | Unit | P0 | FR-045-AC-8 |
| TC-406 | Every read a frontend performs during a fixture compile is observed by the injected `host` | Unit | P0 | FR-045-AC-9 |
| TC-407 | Over 256 mutated inputs the seam returns a `FrontendResult` and never throws | Fuzz | P0 | FR-045-AC-10 |
| TC-408 | The seam SHALL NOT implement the `spec-bundle` frontend; that work is issue #36. The registration exists so the harness and the diagnostic exist | Static | P1 | FR-045-CON-1 |
| TC-409 | A `FrontendResult` SHALL carry `ir: null` whenever any of its diagnostics is `blocking`, so no caller can consume a partial document as a complete one | Property | P1 | FR-045-CON-2 |
| TC-410 | No frontend SHALL read a decorator defined by `@typespec/json-schema`, `@typespec/protobuf`, `@typespec/openapi` | Static | P1 | FR-045-CON-3 |
| TC-411 | The seam SHALL distinguish a caller defect, which throws, from an input defect, which is a diagnostic | Fuzz | P1 | FR-045-CON-4 |
| TC-412 | The library declares exactly the fifteen named decorators; a test reading `main.tsp` fails when a sixteenth appears | Unit | P0 | FR-053-AC-1 |
| TC-413 | A package compiles against the library with no `import` statement of its own and no path containing `..`, driven through `additionalImports` | Unit | P0 | FR-053-AC-2 |
| TC-414 | A second application of each single-valued decorator raises `DUPLICATE_DECORATOR` at the second locus with the first as a related locus | Unit | P0 | FR-053-AC-3 |
| TC-415 | Every declared argument pattern rejects at least one malformed value with `INVALID_DECORATOR_ARGUMENT` at the decorator's line and column | Unit | P0 | FR-053-AC-4 |
| TC-416 | `@unit("furlong")` is accepted and `@unit("a b")` is rejected on charset, proving UCUM membership is not checked and the charset is | Unit | P0 | FR-053-AC-5 |
| TC-417 | For a worked package, every minted identity equals the identity FR-034's rules give the same declaration | Unit | P0 | FR-053-AC-6 |
| TC-418 | Renaming every declaration in a fixture package changes only the identities and display names, and no `role`, `nullable`, `unknownPolicy`, `unit` | Property | P0 | FR-053-AC-7 |
| TC-419 | A constrained model property mints the alias type, retargets the field | Unit | P0 | FR-053-AC-8 |
| TC-420 | Every derived `diagnosticCode` matches the `common.schema.json` code pattern, including for a package named `core.data` and a field named `a_b.c` | Property | P0 | FR-053-AC-9 |
| TC-421 | Two declarations minting one identity raise `DUPLICATE_IDENTITY` at the later locus by the declared source order | Unit | P0 | FR-053-AC-10 |
| TC-422 | `CONSTRAINT_NOT_APPLICABLE`, `NODES_ON_NON_RECORD`, `DANGLING_CLAUSE_REF` | Unit | P0 | FR-053-AC-11 |
| TC-423 | Relationships, operations, and clauses lower with the FR-034 defaults for `composite`, relationship multiplicity, and `returns.nullable` | Unit | P0 | FR-053-AC-12 |
| TC-424 | Each of the four extension lowerings produces the identity, version, `required` flag, and payload FR-034 names | Unit | P0 | FR-053-AC-13 |
| TC-425 | An enum member with an assigned value raises `UNSUPPORTED_LOSS` at the member's locus, and no document is written | Unit | P0 | FR-053-AC-14 |
| TC-426 | Every added manifest declares `AGPL-3.0-or-later`, and `package.json` gains no dependency and no `file:`/`link:` specifier | Static | P0 | FR-053-AC-15 |
| TC-427 | The minted identities and the constraint-alias rule SHALL equal those of FR-034 | Integration | P1 | FR-053-CON-1 |
| TC-428 | The library SHALL declare no decorator beyond the fifteen named here; adding one is a compatibility change under FR-051 | Unit | P1 | FR-053-CON-2 |
| TC-429 | The frontend SHALL reach the library by the absolute path it supplies to `additionalImports` | Static | P1 | FR-053-CON-3 |
| TC-430 | The library SHALL declare no decorator that overrides a minted identity or that lets an IR value be derived from a declaration's name, namespace | Property | P1 | FR-053-CON-4 |
| TC-431 | Every manifest this requirement adds SHALL declare `"license": "AGPL-3.0-or-later"` | Static | P1 | FR-053-CON-5 |
| TC-432 | The IR produced for `test/fixtures/compiler/packages/assurance` validates against `semantic-ir.schema.json` with `contractVersion` `2.0.0` | Unit | P0 | FR-046-AC-1 |
| TC-433 | Every row of the structural-kind table is exercised by a declaration in the fixture package and yields the stated `kind` and additional members | Unit | P0 | FR-046-AC-2 |
| TC-434 | Every row of the built-in scalar mapping yields the stated IR `scalar` | Unit | P0 | FR-046-AC-3 |
| TC-435 | A record named `AuditEvent` with no `@role` has `roles: []`, and a record named `Thing` with `@role("agent-ix:event")` has `roles: | Unit | P0 | FR-046-AC-4 |
| TC-436 | A property typed `Text \| null` is `nullable: true` and a property typed `NullableText` (a declared alias of `Text`) is `nullable: false` | Unit | P0 | FR-046-AC-5 |
| TC-437 | Unannotated TypeSpec fields derive the specified bounds and presence for optional and required collections and singletons. Required `0..*` and optional `1..*` fields retain their presence and bounds when presence comes from explicit `@presence` or syntactic optionality. | Unit | P0 | FR-046-AC-6 |
| TC-438 | `@collection` on a single-valued property clamps `ordered`/`unique` to `false` rather than refusing; `@multiplicity(2, 1)` raises `INVALID_MULTIPLICITY` | Unit | P0 | FR-046-AC-7 |
| TC-439 | `@unit("s")` on a field resolving through an alias to a scalar is emitted | Unit | P0 | FR-046-AC-8 |
| TC-440 | A property with a TypeSpec default emits `defaultKind: "semantic"` and that `defaultValue`; `@defaultKind("migration")` overrides the kind | Unit | P0 | FR-046-AC-9 |
| TC-441 | A field typed by a built-in scalar directly mints no package-local definition; its `typeRef` names the kernel scalar's native reference over the closed FR-032 set (gap 1 of FCD #199/#200) | Unit | P0 | FR-046-AC-10 |
| TC-442 | A property typed by an export of a resolved imported package resolves, and one typed by an unexported type of that package raises | Unit | P0 | FR-046-AC-11 |
| TC-443 | The source block omits digest and the package block omits manifestDigest and lockDigest; remaining members equal FR-047 and FR-048 values, asserted field by field | Unit | P0 | FR-046-AC-12 |
| TC-444 | `occurrences` is the empty array for every fixture package | Unit | P0 | FR-046-AC-13 |
| TC-445 | Every emitted array is sorted by `identity` under code-point comparison | Property | P0 | FR-046-AC-14 |
| TC-446 | `src/compiler/ir.mjs`, `compile.mjs`, `identity.mjs`, `emitters/**`, and `backends/**` are byte-unchanged from `origin/main` | Static | P0 | FR-046-AC-15 |
| TC-447 | No file under `src/compiler/frontend/` imports a target-facing TypeSpec library or `node:fs`, `package.json` gains no dependency | Static | P0 | FR-046-AC-16 |
| TC-448 | A package whose entrypoint imports a file outside its root raises `PATH_ESCAPE` | Unit | P0 | FR-046-AC-17 |
| TC-449 | A declaration reached through an imported package carries a generated origin naming the frontend and that package's source identity, not a `..` path | Unit | P0 | FR-046-AC-18 |
| TC-450 | A lowering that would emit a document failing `semantic-ir.schema.json` returns `ir: null` with the validation diagnostics | Unit | P0 | FR-046-AC-19 |
| TC-451 | The prototype IR of FR-041 — `schemaVersion` `1.0.0`, the `{schemaVersion, generator, types}` envelope | Snapshot | P1 | FR-046-CON-1 |
| TC-452 | The lowering SHALL take every `role`, `nullable`, `unit`, `unknownPolicy`, `composite` | Property | P1 | FR-046-CON-2 |
| TC-453 | The frontend SHALL import only `@typespec/compiler` and `@typespec/versioning` from the pinned toolchain, and no target-facing TypeSpec library | Static | P1 | FR-046-CON-3 |
| TC-454 | The frontend SHALL reach the file system only through `restrictedHost`, which delegates to the injected host | Static | P1 | FR-046-CON-4 |
| TC-455 | The lowering SHALL be a pure function of the compiled program and the resolved package, reading no clock, environment variable, hostname | Static | P1 | FR-046-CON-5 |
| TC-456 | The concrete tree for the `order-independent` case resolves to the same ordered result under both permutations named in the case index | Property | P0 | FR-047-AC-1 |
| TC-457 | The `version-conflict` tree yields exactly one `IMPORT_VERSION_CONFLICT` naming both requiring loci | Unit | P0 | FR-047-AC-2 |
| TC-459 | The `package-cycle` tree yields exactly one `PACKAGE_CYCLE` naming both import loci and starting at the least package identity | Unit | P0 | FR-047-AC-4 |
| TC-460 | The `recursive-type-is-not-package-cycle` tree resolves successfully and emits no cycle diagnostic | Unit | P0 | FR-047-AC-5 |
| TC-461 | A manifest failing its schema yields one `INVALID_MANIFEST` per schema error, each at the line and column of the failing pointer's key | Unit | P0 | FR-047-AC-6 |
| TC-462 | `locateJsonPointer` returns exact positions for a pointer into an object, an array element, a nested array element, and a tab-indented document | Unit | P0 | FR-047-AC-7 |
| TC-463 | `IMPORT_NOT_FOUND`, `IMPORT_VERSION_UNSATISFIED`, `IMPORT_EXPORT_MISSING`, `IMPORT_EXPORT_PRIVATE` | Unit | P0 | FR-047-AC-8 |
| TC-464 | `UNKNOWN_PROFILE`, `UNKNOWN_MAPPING`, `UNKNOWN_TARGET`, and `UNDECLARED_LOSS` each fire on a fixture at the declared locus | Unit | P0 | FR-047-AC-9 |
| TC-465 | `DUPLICATE_EXPORT` fires for a repeated identity within one manifest and for the same identity exported by two packages | Unit | P0 | FR-047-AC-10 |
| TC-466 | A version constraint of `>=1.0.0` yields `UNSUPPORTED_VERSION_CONSTRAINT` rather than a resolution | Unit | P0 | FR-047-AC-11 |
| TC-467 | A search directory entry that is a symlink to a directory outside the search root yields `PATH_ESCAPE` and no resolved package | Unit | P0 | FR-047-AC-12 |
| TC-468 | A full fixture compile reads no path outside the package root and search directories, and opens no network connection | Integration | P0 | FR-047-AC-13 |
| TC-469 | Every locus the resolver emits carries a `sourceIdentity` and a relative `path` free of `..`, including a locus inside an imported package | Unit | P0 | FR-047-AC-14 |
| TC-470 | Exceeding `maxNodes`, `maxInputBytes`, and `maxDepth` each terminates resolution with the corresponding blocking limit diagnostic | Unit | P0 | FR-047-AC-15 |
| TC-471 | Two permutations of the search-path order, where no two directories supply the same identity at the same version, produce identical output | Property | P0 | FR-047-AC-16 |
| TC-472 | Resolution SHALL work offline, opening no network connection and reading nothing outside the declared package root and search directories | Integration | P1 | FR-047-CON-1 |
| TC-473 | A resolved package path SHALL NOT escape its search directory through `..` or a symbolic link; an escape is `agent-ix.compiler.PATH_ESCAPE` | Unit | P1 | FR-047-CON-2 |
| TC-474 | The resolver SHALL implement version-constraint satisfaction in this repository against the two accepted forms, adding no semver dependency | Static | P1 | FR-047-CON-3 |
| TC-475 | The resolver SHALL NOT execute any file it reads; manifests, mappings, profiles, and locks are data | Integration | P1 | FR-047-CON-4 |
| TC-476 | `fixtures/semantic/v1/package-graph-cases.json` SHALL remain byte-unchanged; it is the read-only case index | Static | P1 | FR-047-CON-5 |
| TC-477 | `canonicalize` reproduces every vector in `test/fixtures/compiler/rfc8785/vectors.json` for string escaping, number formatting, and key ordering | Unit | P0 | FR-048-AC-1 |
| TC-478 | Permuting object keys or a declared identity set, cwd, or locale leaves canonical graph bytes unchanged; changing an ordered sequence changes them | Property | P0 | FR-048-AC-2 |
| TC-479 | Changing an import, export, selected package version, profile selection, or contract version changes the canonical resolved graph | Property | P0 | FR-048-AC-3 |
| TC-480 | The resolved graph names every selected package exactly once with selected version and dependencies in identity order | Unit | P0 | FR-048-AC-4 |
| TC-482 | Package resolution creates or rewrites no second lock file | Unit | P0 | FR-048-AC-6 |
| TC-483 | Two resolutions of the same graph produce identical canonical bytes | Snapshot | P0 | FR-048-AC-7 |
| TC-484 | `sourceFiles` is unchanged when a package's files are enumerated in a different order and excludes files outside `sourceRoots` | Property | P0 | FR-048-AC-8 |
| TC-485 | Compiled IR omits source.digest and every package content digest | Unit | P0 | FR-048-AC-9 |
| TC-486 | Compiled IR omits package.lockDigest and package-lock fingerprint verification | Unit | P0 | FR-048-AC-10 |
| TC-487 | A value nested past `maxDepth` terminates `canonicalize` with the blocking limit diagnostic | Unit | P0 | FR-048-AC-11 |
| TC-489 | The canonical form SHALL be produced by this repository; no canonical-JSON dependency is added | Static | P1 | FR-048-CON-2 |
| TC-490 | Package resolution works offline and reads only files named by its injected host and selected graph | Integration | P1 | FR-048-CON-3 |
| TC-492 | Every entry of `DIAGNOSTIC_CODES` matches the code pattern and validates as a `diagnostic` against `common.schema.json` when instantiated | Unit | P0 | FR-049-AC-1 |
| TC-493 | The set of codes named under `src/compiler/` equals the registry set, extracted statically from `DIAGNOSTIC_CODES` member accesses | Static | P0 | FR-049-AC-2 |
| TC-494 | Every registry code is emitted by at least one test case in the suite, asserted by a coverage set collected at run time | Unit | P0 | FR-049-AC-3 |
| TC-495 | `sortDiagnostics` produces the same order for a list and for its reverse, and for at least two `Intl.Collator` locales | Property | P0 | FR-049-AC-4 |
| TC-496 | Two compiles of a three-defect fixture produce identical diagnostic bytes | Snapshot | P0 | FR-049-AC-5 |
| TC-497 | No message emitted across a full fixture-corpus run contains an absolute path, a timestamp, a hostname, or a duration | Unit | P0 | FR-049-AC-6 |
| TC-498 | A defect caused by another is emitted once with the cause nested | Unit | P0 | FR-049-AC-7 |
| TC-499 | With `maxDiagnostics: 2`, a fixture producing five defects emits the two lowest in sort order plus `DIAGNOSTIC_LIMIT_REACHED` | Unit | P0 | FR-049-AC-8 |
| TC-500 | A blocking diagnostic leaves a fresh `--out` path absent and exits non-zero, leaves a pre-existing `--out` byte-unchanged | Unit | P0 | FR-049-AC-9 |
| TC-501 | A 4000-character input string never appears in a message longer than 120 characters | Unit | P0 | FR-049-AC-10 |
| TC-502 | The published registry document lists every code with its severity, blocking disposition, and owner, and the five limit defaults | Unit | P0 | FR-049-AC-11 |
| TC-503 | Withdrawn (retired in PLAT-2337): Every code `reader-cases.json` names appears in the registry, and every `agent-ix.semantic-ir.*` code in the registry is one the issue #34 TypeScript reader can emit | Unit | P0 | FR-049-AC-12 |
| TC-504 | A diagnostic located by a JSON pointer into an IR node carries that node's `origin.source` as its locus | Unit | P0 | FR-049-AC-13 |
| TC-505 | `DIAGNOSTIC_LIMIT_REACHED` is non-blocking, and the four size limits are blocking, asserted against the registry | Unit | P0 | FR-049-AC-14 |
| TC-506 | The registry is a compatibility surface: a code's spelling and its `blocking` disposition SHALL NOT change without a compatibility-report entry in | Static | P1 | FR-049-CON-1 |
| TC-507 | The `diagnostic` constructor SHALL truncate every input-derived string to 120 characters before it enters a message; input data beyond identities | Unit | P1 | FR-049-CON-2 |
| TC-508 | The set of codes the registry declares and the set the compiler emits SHALL be equal, with every declared code reached by at least one test | Unit | P1 | FR-049-CON-3 |
| TC-509 | Withdrawn (retired in PLAT-2337): The `agent-ix.semantic-ir.*` spellings SHALL be exactly those the issue #34 readers already emit, extracted from the byte-unchanged `fixtures/semantic/v1/negative/reader-cases.json` and `test/semantic-ir-v1-1-reader.ts` | Unit | P1 | FR-049-CON-4 |
| TC-510 | Every positive `2.0.0` fixture under `fixtures/semantic/v1/positive/` validates and yields zero reader diagnostics | Unit | P0 | FR-050-AC-1 |
| TC-511 | Every case in `negative/reader-cases.json` yields the expected diagnostic code from the compiler's reader | Unit | P0 | FR-050-AC-2 |
| TC-512 | Withdrawn (retired in PLAT-2337): For every case in `negative/reader-cases.json`, the compiler's reader, the issue #34 TypeScript reader | Integration | P0 | FR-050-AC-3 |
| TC-513 | `src/compiler/ir/reader.mjs` imports no module under `test/` or `tests/` | Static | P0 | FR-050-AC-4 |
| TC-514 | `normalizeIr` materializes `multiplicity`, `presence`, and `nullable` on every `2.0.0` field and operation parameter | Unit | P0 | FR-050-AC-5 |
| TC-515 | `normalizeIr(normalizeIr(d))` equals `normalizeIr(d)` for every positive fixture and for generated documents | Property | P0 | FR-050-AC-6 |
| TC-516 | Two documents differing only in object-key order have equal normalized bytes; changed semantic values or ordered sequences do not | Property | P0 | FR-050-AC-7 |
| TC-517 | An emitted document that fails validation is not written, and the failure is a blocking diagnostic naming the failing pointer | Unit | P0 | FR-050-AC-8 |
| TC-518 | A document whose alias chain is cyclic, one whose composite relationships are cyclic, one exceeding `maxNodes` | Unit | P0 | FR-050-AC-9 |
| TC-519 | `INVALID_IR` diagnostics name the failing instance pointer, verified against a hand-computed pointer for a malformed fixture | Unit | P0 | FR-050-AC-10 |
| TC-520 | Every rule of the code table fires on a constructed document and produces exactly its named code | Unit | P0 | FR-050-AC-11 |
| TC-521 | With `importedExports` set to `unknown`, a relationship target absent from the document produces no diagnostic and one recorded suppression | Unit | P0 | FR-050-AC-12 |
| TC-522 | Over 512 mutated documents the reader returns diagnostics and never throws | Fuzz | P0 | FR-050-AC-13 |
| TC-523 | Withdrawn (retired in PLAT-2337): The compiler's reader is deliberately a third implementation beside the issue #34 TypeScript and Python readers; it SHALL NOT import either | Integration | P1 | FR-050-CON-1 |
| TC-524 | Withdrawn (retired in PLAT-2337): This requirement SHALL NOT edit `test/semantic-ir-v1-1-reader.ts` or `tests/semantic_ir_reader.py`. Invoking the Python reader from a test under | Static | P1 | FR-050-CON-2 |
| TC-525 | Normalization SHALL be idempotent: normalizing a normalized document yields identical bytes | Property | P1 | FR-050-CON-3 |
| TC-526 | The reader SHALL terminate on every cyclic or oversized input rather than recursing without bound | Fuzz | P1 | FR-050-CON-4 |
| TC-527 | Every case in `fixtures/semantic/v1/compatibility/cases.json` is reproduced by a constructed input pair whose diff yields the case's `expected` | Unit | P0 | FR-051-AC-1 |
| TC-528 | Every family the report schema declares is produced by at least one such case | Unit | P0 | FR-051-AC-2 |
| TC-529 | The `target-disagreement` case yields the most restrictive of its `targetResults` | Unit | P0 | FR-051-AC-3 |
| TC-530 | A diff run with no profile, mapping, reservation, or target-result inputs omits the `profile`, `authority`, `mapping`, `protobuf-reservation` | Unit | P0 | FR-051-AC-4 |
| TC-531 | Every produced report validates against `compatibility-report.schema.json` | Unit | P0 | FR-051-AC-5 |
| TC-532 | Diffing a document against itself yields one `patch` change identified by `source.identity` and an aggregate of `patch` | Unit | P0 | FR-051-AC-6 |
| TC-537 | Two runs of the diff over the same inputs produce byte-identical reports | Snapshot | P0 | FR-051-AC-11 |
| TC-541 | A revision that removes a member, retypes a member, or narrows a closed vocabulary is classified `breaking` | Unit | P0 | FR-051-AC-15 |
| TC-542 | The diff SHALL NOT classify a family from an input it was not given; an absent input is a named gap, never a `patch` | Unit | P1 | FR-051-CON-1 |
| TC-543 | The disposition rank SHALL be exactly `patch < additive < conditional < unknown < breaking < invalid` | Unit | P1 | FR-051-CON-2 |
| TC-545 | The diff SHALL NOT import a target backend; per-target dispositions are an input | Static | P1 | FR-051-CON-4 |
| TC-546 | `fixtures/semantic/v1/compatibility/cases.json` SHALL remain byte-unchanged; it is the read-only case index | Static | P1 | FR-051-CON-5 |
| TC-547 | Native `emit-ir` exits 2 without creating its requested output, and the archived TypeSpec spike IR remains readable as format 1.0 | Integration | P0 | FR-052-AC-21 |
| TC-548 | `compile` over the fixture package writes a valid `2.0.0` document and exits `0`; running it twice produces identical IR and diagnostic bytes | Integration | P0 | FR-052-AC-2 |
| TC-549 | `compile` over a fixture with a blocking defect exits `1`, leaves a fresh `--out` absent, leaves a pre-existing `--out` byte-unchanged | Integration | P0 | FR-052-AC-3 |
| TC-552 | A manifest with two profiles and no `--profile` yields `AMBIGUOUS_PROFILE` and exit `1` | Unit | P0 | FR-052-AC-6 |
| TC-553 | `inspect` output is byte-identical across two runs and lists every type sorted by identity with its five node counts | Snapshot | P0 | FR-052-AC-7 |
| TC-554 | `inspect --json` output parses, is canonical, and carries the same values as the text form | Unit | P0 | FR-052-AC-8 |
| TC-555 | `inspect` over an invalid document prints its reader diagnostics and exits `1` | Unit | P0 | FR-052-AC-9 |
| TC-556 | `diff` writes a schema-valid report, exits `0` for an additive aggregate and `1` for a breaking one | Integration | P0 | FR-052-AC-10 |
| TC-557 | An unknown command, an unknown flag, a missing required flag, and an unreadable `--limits` file each exit `2` and print the usage text | Unit | P0 | FR-052-AC-11 |
| TC-558 | The narrow interface declares fifteen symbols that `tsc --noEmit` checks | Compile | P0 | FR-052-AC-12 |
| TC-560 | A compile with every environment variable cleared but `PATH` produces identical output | Integration | P0 | FR-052-AC-14 |
| TC-561 | `compilePackage` runs its five phases in the declared order and stops at the first blocking phase, asserted by an instrumented phase recorder | Unit | P0 | FR-052-AC-15 |
| TC-562 | Every path the CLI creates during a fixture compile is a caller-named path or its `.tmp` sibling | Integration | P0 | FR-052-AC-16 |
| TC-563 | The narrow interface SHALL export exactly the six FR-041 symbols plus the nine named here | Unit | P1 | FR-052-CON-1 |
| TC-565 | The CLI SHALL read no environment variable to decide behavior; every input is a flag or a file | Static | P1 | FR-052-CON-3 |
| TC-566 | The CLI SHALL be the one place that constructs the injected host, passing it down to every module below it | Static | P1 | FR-052-CON-4 |
| TC-567 | Two `compile` runs over the same package produce identical IR and diagnostic bytes | Unit | P0 | NFR-019-AC-1 |
| TC-568 | Two `inspect` runs and two `diff` runs produce identical bytes | Unit | P0 | NFR-019-AC-2 |
| TC-569 | No module in scope references `Date`, `Date.now`, `process.env`, `process.cwd`, `process.platform`, `os.hostname`, `Math.random`, `localeCompare` | Static | P0 | NFR-019-AC-3 |
| TC-570 | Two permutations of the search-path order that select the same packages produce identical output | Unit | P0 | NFR-019-AC-4 |
| TC-571 | Two injected directory-enumeration orders produce identical output | Unit | P0 | NFR-019-AC-5 |
| TC-572 | The emitted identity order is unchanged when compared against `Intl.Collator` orderings for at least two distinct locales | Unit | P0 | NFR-019-AC-6 |
| TC-573 | A compile with every environment variable cleared but `PATH`, and a compile with `TZ`, `LANG` | Unit | P0 | NFR-019-AC-7 |
| TC-574 | A compile driven from a different working directory produces identical output | Unit | P0 | NFR-019-AC-8 |
| TC-575 | A compile through an injected host reporting a `\` path separator produces identical emitted paths | Unit | P0 | NFR-019-AC-9 |
| TC-576 | Every file-system read and every JavaScript module load a fixture compile performs is observed by the injected host, counted at run time | Unit | P0 | NFR-019-AC-10 |
| TC-578 | `package.json` gains no dependency, every `@typespec/*` specifier is an exact version, no `.npmrc` is committed | Static | P0 | NFR-019-AC-12 |
| TC-579 | Each of the four size limits — `maxInputBytes`, `maxDepth`, `maxNodes`, `maxCollectionItems` — is enforced | Unit | P0 | NFR-020-AC-1 |
| TC-580 | `DEFAULT_LIMITS` applies where the caller supplies none, its five values are those FR-049 declares, and the published registry document carries them | Unit | P0 | NFR-020-AC-2 |
| TC-581 | A manifest whose `sourceRoots` contains `..` and one that is a symlink out of the package root each yield `PATH_ESCAPE` | Unit | P0 | NFR-020-AC-3 |
| TC-582 | A package shipping a `.mjs` file that its sources import is refused by the injected `getJsImport`, which never delegates for it | Unit | P0 | NFR-020-AC-4 |
| TC-583 | No module in scope imports a network-capable or code-executing built-in, and a fixture compile with `globalThis.fetch` stubbed never calls it | Unit | P0 | NFR-020-AC-5 |
| TC-584 | The instrumented writer records only caller-named paths and their `.tmp` siblings over a full fixture compile | Unit | P0 | NFR-020-AC-6 |
| TC-585 | A cyclic alias chain, a cyclic composite relationship graph, a cyclic package import graph, a self-referential JSON pointer | Unit | P0 | NFR-020-AC-7 |
| TC-586 | A fuzz run of at least 512 mutations over the manifest and IR readers produces zero uncaught exceptions and no code outside the registry | Fuzz | P0 | NFR-020-AC-8 |
| TC-587 | An input of exactly `maxInputBytes` parses and one byte more terminates with the limit diagnostic before parsing | Unit | P0 | NFR-020-AC-9 |
| TC-588 | Input string content reaching a diagnostic message is truncated to 120 characters, so an adversarial name cannot flood the output | Unit | P0 | NFR-020-AC-10 |
| TC-589 | Every read the pinned TypeSpec compiler performs during a fixture compile passes through the injected host, counted at run time | Unit | P0 | NFR-020-AC-11 |
| TC-596 | Every added package manifest declares `"license": "AGPL-3.0-or-later"` | Static | P0 | NFR-021-AC-7 |
| TC-597 | No package was published and no downstream repository was changed | Static | P0 | NFR-021-AC-8 |
| TC-598 | Multiplicity, nullability, and default kind are independent across their permutations | Property | P0 | FR-046-AC-6, FR-046-AC-9 |
| TC-599 | A property with no `@collection` decorator emits `multiplicity.ordered: false` and `multiplicity.unique: false`, whether single-valued or a collection | Unit | P1 | FR-046-AC-7 |
| TC-600 | Constraint applicability is exercised across every structural kind | Unit | P1 | FR-050-AC-11 |
| TC-601 | Implemented and unimplemented dialects behave as declared in the shared harness | Unit | P1 | FR-045-AC-3, FR-045-AC-5 |
| TC-602 | Enum addition is classified against every consumer policy and evidence status | Unit | P1 | FR-051-AC-1 |
| TC-603 | `@multiplicity(0)` and `@multiplicity(0, 0)` are accepted at the lower boundary | Unit | P1 | FR-046-AC-6, FR-046-AC-7 |
| TC-604 | `@minLength(0)` is accepted and a negative length is refused | Unit | P1 | FR-053-AC-4 |
| TC-605 | `maxDiagnostics` of 1 truncates and a value below the schema minimum is refused | Unit | P1 | FR-049-AC-8, NFR-020-AC-1, NFR-020-AC-2 |
| TC-606 | `maxDepth` at the limit passes and one past it terminates with the limit diagnostic | Unit | P1 | NFR-020-AC-1 |
| TC-607 | `maxInputBytes` at the exact size passes and one byte over terminates | Unit | P1 | NFR-020-AC-9 |
| TC-608 | A 120-character input string survives and a 121-character one is truncated | Unit | P1 | FR-049-AC-10 |
| TC-609 | Every registry code fires at least once across the fixture corpus | Unit | P0 | FR-049-AC-3 |
| TC-610 | A manifest that is not JSON at all yields `INVALID_MANIFEST` at line 1 | Unit | P1 | FR-047-AC-6 |
| TC-611 | An IR document at an unknown `contractVersion` is refused with a pointer | Unit | P1 | FR-050-AC-10 |
| TC-614 | A package with one type and no imports compiles | Unit | P2 | FR-046-AC-1 |
| TC-615 | A diamond import graph resolves each package once | Unit | P1 | FR-047-AC-1, FR-047-AC-16 |
| TC-616 | Two cycles sharing an edge yield two diagnostics and no duplicate | Unit | P1 | FR-047-AC-4 |
| TC-617 | A relationship target resolving to an imported export validates | Unit | P1 | FR-050-AC-1, FR-050-AC-12 |
| TC-618 | A caret constraint selects the highest satisfying version across two search directories | Unit | P1 | FR-047-AC-11 |
| TC-622 | A union variant whose `payloadType` no type declares is rejected at that variant's locus; two variants sharing one payload type are accepted | Unit | P0 | FR-038-AC-7 |
| TC-623 | An export added and removed produces the stated result | Unit | P0 | FR-038-AC-8 |
| TC-624 | Every register row's `sources` resolve, and every listed issue #19 criterion is quoted in its row and covered by a case | Unit | P0 | FR-038-AC-9, FR-038-CON-1, FR-038-CON-2 |
| TC-625 | The register omits the closed serialization parity area and its linked closure evidence matches the agreement and divergence reports for all 115 kernel documents | Static | P0 | FR-038-CON-3 |
| TC-626 | Adding a case to the corpus raises the coverage account's `totalCases` by one | Unit | P0 | FR-039-AC-1 |
| TC-627 | `thresholds.json` declares a `proposed` row for each of issues #19, #21, #22, and #23 with all four thresholds and an owning issue | Unit | P0 | FR-039-AC-2 |
| TC-628 | Every catalogued mutation is detected by at least one case; suppressing a detecting case drops the score and fails the gate | Unit | P0 | FR-039-AC-3, FR-039-CON-3 |
| TC-629 | The mutation catalogue carries at least one mutation for every construct-register family | Unit | P0 | FR-039-AC-4 |
| TC-630 | A consumer importing `conformance/oracle/index.mjs` from another working directory loads the corpus, builds an input, and obtains a verdict | Integration | P0 | FR-039-AC-5 |
| TC-631 | `loadCase` on an unknown id throws naming the id and the corpus version; mutating a returned case does not affect a later load | Unit | P0 | FR-039-AC-6, FR-039-CON-2 |
| TC-632 | A registry adapter with no threshold row, and a threshold row with no registry adapter, each fail the gate | Unit | P0 | FR-039-AC-7 |
| TC-633 | `package.json` gains no `exports` or `files` entry for `conformance/`, and the coverage account reports the manifest's remaining unmet areas with their owning issues | Unit | P0 | FR-039-AC-8 |
| TC-634 | The coverage account is byte-identical when computed from a different working directory | Property | P0 | FR-039-AC-9 |
| TC-635 | No case is blessed from a run and every `derivedFrom` quote occurs verbatim in the named contract artifact | Unit | P0 | NFR-015-AC-1 |
| TC-636 | Oracle verdicts, the harness report, and the coverage account are byte-identical across two runs, two locales, and two working directories | Property | P0 | NFR-015-AC-2 |
| TC-637 | The oracle and the harness import no judged implementation and read no clock, network, or environment outside the audit target | Static | P0 | NFR-015-AC-3 |
| TC-638 | Every divergence entry carries an owner and a verdict, and every contract or merged-artifact disagreement sits in `contract-gaps.json` with its owning issue | Manual | P0 | NFR-015-AC-4 |
| TC-639 | An expected result changes only under a `corpus-defect` verdict carrying the major `corpusVersion` bump | Static | P0 | NFR-015-AC-5 |
| TC-641 | `package.json` names no dependency | Static | P0 | NFR-016-AC-2 |
| TC-642 | The conformance suites run from `make test` and `poetry run pytest` with no network connection and no clock read | Integration | P0 | NFR-016-AC-3 |
| TC-643 | No corpus script names a publish command | Static | P0 | NFR-016-AC-4 |
| TC-745 | `BACKEND_TARGETS` equals the published `target` enum and registers one entry for each of the five declared targets | Unit | P0 | FR-063-AC-1, FR-063-CON-1 |
| TC-746 | A target outside the closed vocabulary throws a `TypeError` naming the value and the five permitted targets | Unit | P0 | FR-063-AC-2 |
| TC-747 | A target registered as declared-unimplemented returns `state: "unavailable"`, zero files, and one blocking `BACKEND_NOT_IMPLEMENTED` naming its registered owner, exercised over a synthetic registration; and every registry entry names an owner that `isBackendImplemented` agrees with | Unit | P0 | FR-063-AC-3, FR-063-AC-19 |
| TC-748 | A request failing `compiler-request.schema.json` returns `state: "invalid"` with one diagnostic per schema error at the failing instance pointer and no file | Unit | P0 | FR-063-AC-4 |
| TC-749 | Every manifest the seam returns validates against `output-manifest.schema.json`, and the five states are each reached: `success` for an admitted representable document, `lossy` for an admissible one, `unsupported` for a representability loss, `invalid` for a schema-failing request, and `unavailable` for an unimplemented target | Property | P0 | FR-063-AC-5, FR-063-AC-17, FR-063-AC-18 |
| TC-750 | Each `files[]` entry carries a path under `outputRoot`, its media type, and a non-empty identity set, and the text the injected formatter returned is the text recorded | Integration | P0 | FR-063-AC-7, FR-063-AC-20 |
| TC-751 | `assertBackendContract` rejects a backend missing any contract member and one naming a path outside `outputRoot`, and a `1.0.0` request against the TypeScript backend returns `state: "invalid"` with `UNKNOWN_CONTRACT_VERSION` (TC-748 exercises this clause directly) | Unit | P0 | FR-063-AC-8, FR-063-AC-9, FR-063-AC-10 |
| TC-752 | `target-contract.json` validates against its schema and carries the member values of the committed `typescript` target row, whose declared runtime validator is satisfied in-package | Unit | P0 | FR-063-AC-11, FR-063-CON-2 |
| TC-753 | The seam imports no frontend and neither prototype backend, the narrow interface keeps exactly fifteen symbols, and `package.json` metadata is unchanged | Analysis | P0 | FR-063-AC-12, FR-063-CON-4, FR-063-CON-5, FR-063-CON-6 |
| TC-754 | Every read goes through the injected host, no backend module reads a clock, environment, cwd, filesystem or socket, no module below the injected formatter starts a child process, 256 mutated requests never throw, and every code is a declared register member | Fuzz | P0 | FR-063-AC-13, FR-063-AC-14, FR-063-AC-15, FR-063-AC-16, FR-063-AC-21, FR-063-CON-3 |
| TC-755 | A model carrying one definition of each of the eight IR kinds renders eight declarations matching their committed snapshots, an unhandled kind fails the renderer's contract test, and `buildModel` over both conformance bases carries every declared node including occurrences, document extensions, and field units | Snapshot | P0 | FR-064-AC-1, FR-064-AC-18, FR-064-CON-3, FR-064-CON-7 |
| TC-756 | Each of the nine `scalar` values renders its declared TypeScript primitive, `bytes` renders as `string` and its JSDoc names the canonical padded base64 form, and a record renders as an interface with no `extends` clause | Unit | P0 | FR-064-AC-2, FR-064-AC-3, FR-064-AC-20 |
| TC-757 | An enum renders as a union of its variants' names as string literals in code-point order of variant identity | Unit | P0 | FR-064-AC-4 |
| TC-758 | A union renders both `kind`/`value` member shapes and a `switch` over the exported discriminant constant narrows the default arm to `never` | Compile | P0 | FR-064-AC-5 |
| TC-759 | A `reference` renders as a branded type that refuses a plain `string` and accepts a value from the generated constructor | Compile | P0 | FR-064-AC-6 |
| TC-760 | The four presence and nullability combinations render four distinct property forms with no `undefined` in a required field, and `multiplicity.upper` decides array against scalar | Unit | P0 | FR-064-AC-7, FR-064-AC-8 |
| TC-761 | A `typeRef` cycle spanning three records renders three mutually recursive interfaces that `tsc` accepts, and the renderer terminates | Compile | P0 | FR-064-AC-9 |
| TC-762 | The three `unknownPolicy` values render three distinguishable forms with no index signature under `reject`, a `union` at `surface` and a `map` at `preserve` render no unknown-member marker, and no rendered output uses `any` in a type position | Unit | P0 | FR-064-AC-10, FR-064-AC-17, FR-064-AC-21 |
| TC-763 | A `doc` extension renders as JSDoc on its declaration or property, and a record's relationships render as one readonly descriptor rather than an interface member | Snapshot | P0 | FR-064-AC-11, FR-064-AC-12 |
| TC-764 | A reserved-word `displayName` mangles deterministically, two identities deriving one identifier produce a blocking `IDENTIFIER_COLLISION` naming both before any file map exists, and changing only a `displayName` moves the generated identifier while the recorded identity does not move | Unit | P0 | FR-064-AC-13, FR-064-AC-14, FR-064-AC-22 |
| TC-765 | Rendering and model building are order-independent, pure, and argument-preserving, read no prototype-IR module, decide no value from a name heuristic, name no decorator, write no file, and `buildModel` is the only module that walks the raw document | Property | P0 | FR-064-AC-15, FR-064-AC-16, FR-064-AC-19, FR-064-CON-1, FR-064-CON-2, FR-064-CON-4, FR-064-CON-5, FR-064-CON-6 |
| TC-766 | Generating the fixture package emits exactly the seven declared files — `package.json`, `index.ts`, `types.ts`, `validators.ts`, `errors.ts`, `identity.ts`, and `LICENSE` — and no other path | Integration | P0 | FR-065-AC-1 |
| TC-767 | The generated `package.json` declares the five required members with their declared values and carries no dependency block, no `overrides`, no `file:` or `link:` specifier, and no upper bound | Unit | P0 | FR-065-AC-2, FR-065-CON-2 |
| TC-768 | Every `exports` entry lists `types` before `default` in parsed key order, and hierarchical package names round-trip while legacy two-component names retain their exact spelling | Property | P0 | FR-065-AC-3, FR-065-AC-4 |
| TC-769 | `index.ts` carries no `export *`, its re-exported names equal the union of the five source modules' public names, and the exported set equals the identity-derived exports plus the declared fixed API surface, with an export outside both failing the check | Unit | P0 | FR-065-AC-5, FR-065-AC-20, FR-065-CON-5 |
| TC-770 | Every generated import specifier is relative, no generated module names a package in the seven prohibited categories, and the check is static rather than a runtime probe | Static | P0 | FR-065-AC-6, FR-065-AC-7, FR-065-CON-3 |
| TC-771 | Every corpus model FR-068 admits typechecks as one compiler-API program under the fixture `tsconfig.json` with `strict` and `exactOptionalPropertyTypes`, assigning `undefined` to an optional non-nullable property fails that typecheck, and the root `tsconfig.json` excludes that fixture directory | Compile | P0 | FR-065-AC-8, FR-065-AC-9, FR-065-AC-21, FR-065-AC-22 |
| TC-772 | Every generated file begins with the SPDX header, the emitted `LICENSE` is byte-identical to this repository's AGPL-3.0-or-later text, and the repository's pinned `biome format` reports no change over the committed fixture | Snapshot | P0 | FR-065-AC-10, FR-065-AC-11, FR-065-AC-18, FR-065-CON-6 |
| TC-773 | A static reachable-symbol walk from a one-type entry export over a ten-type package reaches that type's symbols and none of the other nine, and fails loudly when any one of its four enabling conditions is removed | Integration | P0 | FR-065-AC-12, FR-065-CON-4 |
| TC-774 | A model carrying a representability loss yields an empty file map while a `lossy` admissible model yields the full eight-file map, `renderPackage` is repeatable and writes nothing, and the generated modules have no import cycle | Unit | P0 | FR-065-AC-13, FR-065-AC-14, FR-065-AC-15 |
| TC-775 | The manifest's `semanticIdentities` for `types.ts` equals the declared identity set, `package.json` and `LICENSE` each carry the package's own identity, and the branch adds no lockfile entry, no `package.json` byte, and no workspace member | Analysis | P0 | FR-065-AC-16, FR-065-AC-17, FR-065-AC-19, FR-065-CON-1 |
| TC-776 | Every positive case of the authored instance corpus is accepted and returned unchanged except for applied semantic defaults, and a `lossy` admissible document still generates validators while a representability loss generates none | Integration | P0 | FR-066-AC-1, FR-066-AC-28, FR-066-CON-7 |
| TC-777 | Every negative case of the authored instance corpus is rejected at its expected pointer and code without a thrown exception, and the generated validator reaches the same verdict as `ajv@8.20.0` running that case's authored JSON Schema | Integration | P0 | FR-066-AC-2, FR-066-AC-18, FR-066-CON-8 |
| TC-778 | The four presence and nullability combinations produce the twelve accept and reject decisions of the declared table, asserted cell by cell | Unit | P0 | FR-066-AC-3 |
| TC-779 | A property present with the value `undefined` is rejected for a required and an optional field alike, while an absent property is accepted only where `presence` is `optional` | Unit | P0 | FR-066-AC-4 |
| TC-780 | Each of the eleven constraint keywords fires on a constructed value and reports that constraint's own `diagnosticCode` at the expected pointer with no check weakened to pass a fixture, and the closed structural-code list ships as `errors.ts`, the eighth file, behind its own `exports` subpath | Unit | P0 | FR-066-AC-5, FR-066-AC-19, FR-066-CON-3 |
| TC-781 | An unanchored `pattern` matches an embedded substring while an anchored one rejects it; an unimplemented `format` and a `duration` ordering constraint each become a declared representability loss; a `bytes` length counts decoded octets; and an `integer` rejects a non-integral, non-finite, or unsafe magnitude while accepting negative zero | Unit | P0 | FR-066-AC-6, FR-066-AC-7, FR-066-AC-20, FR-066-AC-21, FR-066-AC-22 |
| TC-782 | `unknownPolicy` `reject`, `surface`, and `preserve` produce a pointed rejection, a surfaced finding with `ok` true, and a separately named readonly member that keeps the four presence and nullability forms distinct; the policy on a `union` and on a `map` has no validation effect and appears only in the metadata | Unit | P0 | FR-066-AC-8, FR-066-AC-26, FR-066-AC-27 |
| TC-783 | A `unique: true` collection rejects two structurally equal members and accepts two differing only in key order, and an `ordered: false` collection returns the caller's order | Property | P0 | FR-066-AC-9, FR-066-AC-10 |
| TC-784 | A `semantic` default is applied to an absent property while a `representation` or `migration` default is not | Unit | P0 | FR-066-AC-11 |
| TC-785 | A validator over a self-referential type terminates past the declared depth limit reporting the exceeded-depth code, a null-prototype input, an inherited accessor, a throwing getter, a `Symbol.toPrimitive` object, and `__proto__`, `constructor` and `prototype` members are each decided without a thrown exception or a mutated prototype, and 512 mutated payloads never throw | Fuzz | P0 | FR-066-AC-12, FR-066-AC-13, FR-066-AC-23, FR-066-AC-24, FR-066-AC-25, FR-066-CON-4, FR-066-CON-6 |
| TC-786 | The generated source carries no type assertion, `any` type, non-null assertion or suppression while keeping the mandated `as const`, its runtime closure is empty, its error order is locale-independent, `result.ok` gates narrowing, and the union discriminator is spelled by one exported constant | Static | P0 | FR-066-AC-14, FR-066-AC-15, FR-066-AC-16, FR-066-AC-17, FR-066-CON-1, FR-066-CON-2, FR-066-CON-5, FR-066-CON-9 |
| TC-787 | The generated type-identity map carries one entry per exported type with the document's identity copied verbatim, and an audit walking every node of a fixture document finds each one rendered or named in a declared representability loss | Unit | P0 | FR-067-AC-1, FR-067-AC-16, FR-067-CON-5, FR-067-CON-6 |
| TC-788 | The generated field-identity map carries one entry per field of every exported record, keyed `<Type>.<field>` | Unit | P0 | FR-067-AC-2 |
| TC-789 | Both identity maps are ordered by key under code-point comparison and keep that order under `LC_ALL=tr_TR.UTF-8` | Property | P0 | FR-067-AC-3 |
| TC-790 | A package with a type missing from the identity map, and one with an entry for an unexported name, each fail `tsc --noEmit` | Compile | P0 | FR-067-AC-4, FR-067-CON-2 |
| TC-791 | the generated identity module exposes each document's occurrences, document-level extensions, and field units byte-equal to the document | Unit | P0 | FR-067-AC-14 |
| TC-793 | No emitted byte matches a date, time, hostname, user, or absolute-path pattern, and two runs at different wall-clock times agree | Static | P0 | FR-067-AC-7, FR-067-AC-8, FR-067-CON-1 |
| TC-794 | Roles, relationship descriptors, per-type and per-field extension descriptors, and each type's `unknownPolicy` are exposed per type; a metadata-only import retains no validator symbol; a `displayName` rename moves no identity; and the metadata module typechecks | Unit | P0 | FR-067-AC-9, FR-067-AC-10, FR-067-AC-12, FR-067-AC-13, FR-067-AC-15, FR-067-AC-17, FR-067-CON-3 |
| TC-795 | Every positive fixture and every conformance base yields `resultState` `success` with zero diagnostics, and a bundle carrying only `ir` records one suppression per absent-input rule, emits no diagnostic for any of them, and returns the same result state | Integration | P0 | FR-068-AC-1, FR-068-AC-18, FR-068-AC-19, FR-068-CON-8 |
| TC-796 | Every rule of the code table fires on a constructed document producing exactly its named code at a hand-computed pointer, and the derivation ledger names for every registered code either the published clause its rule was read from or the corpus register | Unit | P0 | FR-068-AC-2, FR-068-AC-20, FR-068-AC-21, FR-068-CON-7 |
| TC-797 | Three schema errors at one instance location collapse to one `SCHEMA_VIOLATION` at the deepest failing location, and a structurally invalid document yields no cross-field code | Unit | P0 | FR-068-AC-3, FR-068-AC-4 |
| TC-798 | A document that is both alias-cyclic and past the depth bound yields `ALIAS_CYCLE` and never `DEPTH_LIMIT_EXCEEDED` | Unit | P0 | FR-068-AC-5 |
| TC-799 | The three `resultState` values are produced by a clean, an erroring, and a non-erroring document, no other value is ever returned, and a non-error-only document generates with manifest state `lossy` and a non-empty file set | Unit | P0 | FR-068-AC-6, FR-068-AC-23 |
| TC-800 | Diagnostic order is byte-identical under `LC_ALL=tr_TR.UTF-8`, from another working directory, and with every environment variable cleared but `PATH` | Integration | P0 | FR-068-AC-7, FR-068-AC-16 |
| TC-801 | Every emitted diagnostic validates against the published definition, carries no pointer member, severity `error` and `blocking` true, and a `locus` exactly when an enclosing node supplies one; every emitted code is registered and a deliberately minted code fails the check | Property | P0 | FR-068-AC-8, FR-068-AC-9, FR-068-AC-17, FR-068-CON-2 |
| TC-802 | An operation, a clause, an unimplemented `format`, and a `migration` default yield four declared losses under the backend's own prefix that block generation and add nothing to the admissibility answer, while an `unknownPolicy` on a `union` or a `map` yields neither a diagnostic nor a loss | Unit | P0 | FR-068-AC-10, FR-068-AC-11, FR-068-AC-24 |
| TC-803 | `REFERENCE_POLICY` at `strict` yields `UNRESOLVED_TYPE_REF` at the reference target pointer and at `open` yields none, with no other line of the backend differing between the runs | Unit | P0 | FR-068-AC-12, FR-068-CON-3 |
| TC-804 | `admit.mjs` and `loss.mjs` import no compiler reader, schema layer, applicability table, or diff module, and nothing under `conformance/`, and edit no corpus file | Static | P0 | FR-068-AC-13, FR-068-CON-1, FR-068-CON-4 |
| TC-805 | Each of the four declared limits returns a bounded answer without throwing, the depth bound is the declared 256 rather than the compiler's `DEFAULT_LIMITS`, and 512 mutated documents leave the input byte-unchanged and never throw | Fuzz | P0 | FR-068-AC-14, FR-068-AC-15, FR-068-AC-22, FR-068-CON-5, FR-068-CON-6 |
| TC-806 | Object-key permutations preserve normalized bytes; permuting distinct members of any array changes them, including identity-keyed containers and ordered sequences | Property | P0 | FR-069-AC-1, FR-069-AC-2 |
| TC-807 | `normalizeIrForTarget` is idempotent over every positive fixture and every generated document | Property | P0 | FR-069-AC-3 |
| TC-808 | Every field and operation parameter gains literal `nullable` regardless of `contractVersion`; `multiplicity` and `presence` are never derived from one another; only authored `true` materializes true (fcd#187) | Unit | P0 | FR-069-AC-4 |
| TC-809 | Canonicalizing every conformance base and case input is byte-identical on a second run, from another working directory, and under `LC_ALL=tr_TR.UTF-8` | Integration | P0 | FR-069-AC-5 |
| TC-810 | A non-finite number and a value past the depth bound are each refused with a named error, negative zero canonicalizes as positive zero, and canonicalization leaves its argument byte-identical | Unit | P0 | FR-069-AC-6, FR-069-AC-7, FR-069-AC-21, FR-069-CON-5 |
| TC-811 | Each declared classification rule fires on a constructed pair at a hand-computed pointer — a removed field, an added required field, a removed variant and a removed relationship `breaking`; an added optional field `conditional` with no consumer policy and `additive` under one admitting unknown members; an added variant `additive` under such a policy and, with none, `breaking` under the `contract` setting of `VARIANT_ADDITION_POLICY` and `conditional` under its default `corpus` setting, with the constant read in exactly one place — and a rule absent from the exported `MODELLED_CHANGES` data fails the module's contract test | Unit | P0 | FR-069-AC-8, FR-069-AC-17, FR-069-AC-19, FR-069-AC-25, FR-069-CON-7 |
| TC-812 | A mixed pair aggregates to the most restrictive classification, an inadmissible side on either end aggregates `invalid`, and an unmodelled change aggregates `unknown` rather than `patch` | Unit | P0 | FR-069-AC-9, FR-069-AC-10, FR-069-AC-11 |
| TC-813 | An added optional field classifies `conditional` with no policy and `additive` under a policy admitting unknown members, a contract-version move classifies `additive` only when its down-projection round-trips, and the twenty-five corpus compatibility cases agree with the oracle or report a divergence | Integration | P0 | FR-069-AC-12, FR-069-AC-13, FR-069-AC-18 |
| TC-814 | Neither module imports the compiler's normalization, canonicalization, diff or evolution module nor anything under `conformance/`, declares the key-ordering rule once as data, canonicalizes every case with no admissibility answer computed, reads no clock, and adds no lockfile entry | Static | P0 | FR-069-AC-14, FR-069-AC-15, FR-069-AC-20, FR-069-CON-1, FR-069-CON-4, FR-069-CON-6 |
| TC-815 | `make conformance` runs the TypeScript adapter over every registered case and reports each case matched, with no adapter problems or unsuppressed divergences | Integration | P0 | FR-070-AC-1, FR-070-AC-11 |
| TC-816 | Every document the adapter emits validates against `conformance/schema/adapter-result.schema.json` | Integration | P0 | FR-070-AC-2 |
| TC-817 | The adapter answers `support: "supported"` for all 114 cases and `unavailable` for none | Integration | P0 | FR-070-AC-3 |
| TC-818 | The measured match, failure and divergence counts are recorded with the command that produced them and read from the regenerated coverage account rather than restated, and the first-run divergence count is measured before the first fix and never remeasured | Analysis | P0 | FR-070-AC-4, FR-070-AC-17, FR-070-CON-6, FR-070-CON-8 |
| TC-819 | Neither the adapter nor any module it reaches references `oracleVerdict`, `compare`, or the oracle's own modules, and the harness starts it as a process rather than importing it | Static | P0 | FR-070-AC-5, FR-070-CON-1, FR-070-CON-5 |
| TC-820 | Substituting the oracle's answer for the backend's makes a deliberately seeded backend defect invisible, showing the independence constraint is load-bearing | Integration | P0 | FR-070-AC-6 |
| TC-821 | Two adapter runs from different working directories and under `LC_ALL=tr_TR.UTF-8` are byte-identical. The run report gives the TypeScript adapter a match for each registered case and no unmet cases. | Test | P0 | FR-070-AC-7, FR-070-AC-8, FR-070-AC-20, FR-070-CON-7 |
| TC-822 | The ten named corpus paths, `conformance/divergences.json`, the three sibling registry rows and the Rust inventory component are byte-unchanged, and no corpus file is edited to make the backend agree | Analysis | P0 | FR-070-AC-9, FR-070-AC-14, FR-070-AC-18, FR-070-CON-2 |
| TC-823 | Every admitted case generates a package and all of them typecheck as one compiler program, and a case refused on representability emits no file and names the construct; instance-level acceptance and rejection are FR-066's authored corpus, because the conformance corpus supplies no payloads | Compile | P0 | FR-070-AC-10, FR-070-AC-12 |
| TC-824 | A seeded disagreement is registered as a divergence with an owner and a verdict and fails once unreproduced, the inventory discharges only the conformance clause, and nothing is published | Integration | P0 | FR-070-AC-13, FR-070-AC-15, FR-070-AC-16, FR-070-CON-3, FR-070-CON-4 |
| TC-825 | `generate` over the committed fixture IR writes the expected package byte for byte and exits `0`, `biome format .` reports no change over it, `biome.json` is unchanged, and the committed fixture is never regenerated to make a comparison pass | Snapshot | P0 | FR-071-AC-1, FR-071-AC-17, FR-071-CON-5 |
| TC-826 | Runs into two directories, from another working directory, under `LC_ALL=tr_TR.UTF-8`, and with every environment variable cleared but `PATH` all produce identical bytes and manifests | Integration | P0 | FR-071-AC-2, FR-071-AC-3 |
| TC-827 | A blocking diagnostic, and a formatter exiting non-zero, each write no file under a fresh `--out-root`, leave a pre-existing file byte-unchanged, exit `1` with an empty `files` array, and create only caller-named paths and their `.tmp` siblings | Integration | P0 | FR-071-AC-4, FR-071-AC-5, FR-071-AC-18 |
| TC-828 | An unknown command, unknown flag, missing flag and unreadable `--limits` each exit `2` with usage text; a `--target` naming a registered declared-unimplemented target prints that target and its registered owning issue and exits `1`; a `--target` outside the vocabulary exits `2` | Unit | P0 | FR-071-AC-6, FR-071-AC-7 |
| TC-830 | The type-level fixtures compile, the four deliberately-uncompilable ones each fail with the expected diagnostic code, the four presence and nullability forms are proved by assignability probes, and the whole check runs as one compiler program whose added wall-clock time the run records | Compile | P0 | FR-071-AC-9, FR-071-AC-10, FR-071-AC-20 |
| TC-831 | The committed reachable-symbol record matches the walk for every declared entry module, adding an export fails the check, removing `"sideEffects": false` makes the walk fail rather than report a set, and the measurement adds no dependency to either lockfile | Analysis | P0 | FR-071-AC-11, FR-071-CON-7 |
| TC-832 | `make generate-typescript-check` leaves `git status --porcelain` unchanged, and no target of this requirement rewrites a committed artifact inside the tree | Integration | P0 | FR-071-AC-12, FR-071-CON-3 |
| TC-833 | The four existing verbs keep their flags, exit codes and output; `package.json` metadata is unchanged against the range's base endpoint; the root `tsconfig.json` differs by exactly one `exclude` entry; and the command reads no environment variable, opens no socket, and starts no child program but the pinned formatter | Integration | P0 | FR-071-AC-13, FR-071-AC-14, FR-071-AC-15, FR-071-AC-16, FR-071-AC-19, FR-071-CON-1, FR-071-CON-2, FR-071-CON-4, FR-071-CON-6, FR-071-CON-8 |
| TC-834 | Two generation runs, a run from a scratch working directory, and a run under `LC_ALL=tr_TR.UTF-8` all produce byte-identical files and manifests | Snapshot | P0 | NFR-024-AC-1, NFR-024-AC-2, NFR-024-AC-3 |
| TC-835 | Two packed artifacts are identical after normalizing exactly `mtime`, `uid`, `gid`, `uname`, and `gname`, and no other member | Integration | P0 | NFR-024-AC-4 |
| TC-836 | The generated import graph names no prohibited-category identifier, every specifier is relative, and the generated manifest declares no dependency block | Static | P0 | NFR-024-AC-5, NFR-024-AC-6 |
| TC-837 | Generated source carries no `any`, cast, or suppression, no backend module reads a clock, environment, cwd, filesystem, or socket, and none calls `localeCompare` | Static | P0 | NFR-024-AC-7, NFR-024-AC-8, NFR-024-AC-9 |
| TC-838 | Every generated file carries the AGPL-3.0-or-later SPDX header, is a formatter no-op, and the package typechecks under `strict` with `exactOptionalPropertyTypes`, and the single-type reachable-symbol set matches the committed fixture | Compile | P0 | NFR-024-AC-10, NFR-024-AC-11, NFR-024-AC-12, NFR-024-AC-13 |
| TC-842 | The narrow interface exports the exact thirteen-symbol set named by NFR-025-AC-5 | Snapshot | P0 | NFR-025-AC-5 |
| TC-843 | `npm pack --dry-run` lists the added `src/compiler/` modules as source and no generated-package or fixture file | Analysis | P0 | NFR-025-AC-8 |
| TC-844 | Every generated manifest and added source file declares AGPL-3.0-or-later | Integration | P0 | NFR-025-AC-9 |
| TC-645 | Every structural kind maps to its declared Rust form | Unit | P0 | FR-054-AC-1, FR-054-CON-1 |
| TC-646 | Every kernel scalar maps to its declared Rust base | Unit | P0 | FR-054-AC-2 |
| TC-647 | The collection, nullability and presence axes compose the declared Rust type and stay distinct | Unit | P0 | FR-054-AC-3 |
| TC-648 | An absent member and a present null stay distinguishable through a round trip | Unit | P0 | FR-054-AC-4 |
| TC-649 | A union round-trips adjacently tagged as `kind` and `value`, with and without a payload, and refuses the externally tagged form | Unit | P1 | FR-054-AC-5 |
| TC-650 | The three unknown policies behave as declared and never fill a known field | Unit | P0 | FR-054-AC-6 |
| TC-651 | Recursive type graphs compile and box a stable field set across two runs | Integration | P0 | FR-054-AC-7 |
| TC-652 | Relationships, operations, clauses, roles, origins and occurrences survive into metadata | Unit | P0 | FR-054-AC-8 |
| TC-653 | A semantic default applies and a representation or migration default does not | Unit | P1 | FR-054-AC-9 |
| TC-654 | A field whose multiplicity.upper is 0 raises UNSUPPORTED_MULTIPLICITY | Unit | P0 | FR-054-AC-10 |
| TC-655 | The published mapping table, the requirement's rows and the serde-only dependency set agree | Analysis | P0 | FR-054-AC-11, FR-054-AC-14, FR-054-CON-4 |
| TC-656 | A construct with no mapping row is refused and writes no file | Unit | P0 | FR-054-AC-12 |
| TC-657 | The mapping model is invariant under key and identity-set reordering and reads no ambient input | Property | P0 | FR-054-AC-13, FR-054-CON-3 |
| TC-658 | Case renderings segment acronyms, separators and digits as declared | Unit | P0 | FR-055-AC-1 |
| TC-659 | Reserved words render raw, and the four with no raw form are refused | Unit | P0 | FR-055-AC-2 |
| TC-660 | A name rendering to the empty string is refused naming its identity | Unit | P1 | FR-055-AC-3 |
| TC-661 | A digit-leading name is prefixed and the crate compiles | Unit | P1 | FR-055-AC-4 |
| TC-662 | A colliding pair raises one NAME_COLLISION naming both identities and writes no file | Unit | P0 | FR-055-AC-5, FR-055-CON-1 |
| TC-663 | Every renamed member carries a serde rename back to the contract name | Unit | P0 | FR-055-AC-6 |
| TC-664 | Derivation is position-independent, order-independent, ambient-free and injective-or-refusing | Property | P0 | FR-055-AC-7..FR-055-AC-9, FR-055-CON-3 |
| TC-665 | The pinned reserved-word list matches the language reference for the declared edition | Analysis | P1 | FR-055-AC-10, FR-055-CON-2 |
| TC-666 | Each corpus base generates a crate that builds offline with warnings denied | Integration | P0 | FR-056-AC-1 |
| TC-667 | The emitted manifest declares the licence, publish false, one dependency with a caret requirement and the MSRV | Analysis | P0 | FR-056-AC-2, FR-056-CON-3 |
| TC-669 | The SemanticType export is exhaustive and an added type breaks a consumer match | Compile | P0 | FR-056-AC-4 |
| TC-670 | The output manifest names exactly the files written | Unit | P0 | FR-056-AC-5 |
| TC-671 | A blocking diagnostic writes zero files and leaves the output root empty | Unit | P0 | FR-056-AC-6 |
| TC-672 | Emitted bytes carry no clock, host, path, user or environment value | Unit | P0 | FR-056-AC-7, FR-056-CON-2 |
| TC-673 | Each declared limit raises its diagnostic and writes no file | Unit | P0 | FR-056-AC-8 |
| TC-674 | The only open-typed members the crate exposes are the three declared ones | Static | P0 | FR-056-AC-9, FR-054-CON-2 |
| TC-675 | Generation writes nothing outside the output root and refuses an escaping root | Unit | P0 | FR-056-AC-10, FR-056-CON-5 |
| TC-676 | The emitted licence is byte-identical and the pure emitter touches no filesystem | Static | P0 | FR-056-AC-11, FR-056-AC-12, FR-056-CON-1, FR-056-CON-4 |
| TC-677 | Every constraint keyword on every applicable subject accepts and rejects through both entry points | Unit | P0 | FR-057-AC-1 |
| TC-678 | An inapplicable constraint is refused rather than silently dropped | Unit | P0 | FR-057-AC-2 |
| TC-679 | classifyPattern separates the supported subset from lookaround and backreferences | Unit | P0 | FR-057-AC-3 |
| TC-680 | An unregistered lookahead pattern raises UNSUPPORTED_PATTERN and writes no file | Unit | P0 | FR-057-AC-4, FR-057-CON-2 |
| TC-681 | The generated matcher agrees with an ECMA-262 engine over the declared pattern set | Property | P0 | FR-057-AC-5 |
| TC-682 | SourceLocusPath decides exactly the language the published locus pattern denotes | Property | P0 | FR-057-AC-6 |
| TC-683 | The published path fields and Rust and Node reject every line terminator, and valid generated Rust paths are traversal-free | Unit | P0 | FR-057-AC-7, FR-057-CON-5 |
| TC-684 | The matcher stays inside its step bound over a catastrophic-backtracking catalogue | Fuzz | P0 | FR-057-AC-8, FR-057-CON-4 |
| TC-685 | ValidationError names the constraint, keyword, path and operand and bounds echoed input | Unit | P1 | FR-057-AC-9 |
| TC-686 | An unregistered format name is refused | Unit | P1 | FR-057-AC-10 |
| TC-687 | Removing the proved-validator entry turns the locus pattern into a refusal | Unit | P0 | FR-057-AC-11 |
| TC-688 | Perturbing the hand-written validator makes the differential harness fail naming the input | Unit | P0 | FR-057-AC-12, FR-057-CON-3 |
| TC-689 | The generated crate depends on no regex engine | Analysis | P0 | FR-057-AC-13, FR-057-CON-1 |
| TC-690 | Every registered diagnostic code is raised by a constructed input | Unit | P0 | FR-058-AC-1 |
| TC-691 | An unregistered diagnostic entry throws and no live path spells a code as a literal | Static | P0 | FR-058-AC-2, FR-058-CON-1 |
| TC-692 | Each blocking code yields zero files, the declared result state and a diagnostic | Unit | P0 | FR-058-AC-3 |
| TC-693 | Three distinct blocking defects are all reported in one run | Unit | P1 | FR-058-AC-4 |
| TC-694 | The degradation scan finds a degraded type only where the mapping table declares one | Static | P0 | FR-058-AC-5, FR-058-CON-2 |
| TC-695 | Declared loss warns and undeclared loss blocks | Unit | P0 | FR-058-AC-6 |
| TC-696 | Diagnostic order and truncation are locale- and traversal-independent and bounded | Unit | P0 | FR-058-AC-7..FR-058-AC-9, FR-058-CON-3 |
| TC-697 | The published code table matches the registry, and reverting the refusal branch fails a test | Analysis | P0 | FR-058-AC-10, FR-058-AC-11, FR-058-CON-4 |
| TC-698 | The rust-backend adapter runs as a process and matches the oracle on every judged case | Integration | P0 | FR-059-AC-1 |
| TC-699 | The adapter answers every manifest case once, and an omission is reported | Integration | P0 | FR-059-AC-2, FR-059-CON-3 |
| TC-700 | The adapter's normalized string is byte-identical to the oracle's | Integration | P0 | FR-059-AC-3 |
| TC-701 | The adapter's diagnostic codes and severities equal the oracle's in order | Integration | P0 | FR-059-AC-4 |
| TC-702 | The adapter's compatibility classification equals the oracle's | Integration | P0 | FR-059-AC-5 |
| TC-703 | PROV-002 is answered unsupported and counted unmet rather than passed | Integration | P0 | FR-059-AC-6 |
| TC-704 | The Rust reader's module graph reaches neither the oracle nor the compiler reader | Static | P0 | FR-059-AC-7, FR-059-CON-1 |
| TC-705 | Every success case generates a compiling crate and round-trips its own document | Integration | P0 | FR-059-AC-8 |
| TC-706 | Every invalid case is rejected naming a registered code | Integration | P0 | FR-059-AC-9 |
| TC-707 | The rust column of every published target verdict row is decided by the generated crate, and every code the fixture names is a registry member | Unit | P0 | FR-059-AC-10 |
| TC-708 | The reader returns diagnostics and never panics over mutated documents | Fuzz | P0 | FR-059-AC-11, FR-059-CON-5 |
| TC-709 | Review the original Rust adapter change for the conformance registry and coverage restrictions | Manual | P0 | FR-059-AC-12, FR-059-CON-2 |
| TC-710 | Removing the adapter command returns the slot to unmet, and the withdrawn divergence budget is recorded | Integration | P0 | FR-059-AC-13, FR-059-AC-14, FR-059-CON-4 |
| TC-1802 | The Rust reader's `normalized` materializes `nullable: true` only for the input `true`, and `nullable: false` for each of `1`, `"true"`, `null`, `{}`, and an absent `nullable` member (fcd#187) | Unit | P0 | FR-059-AC-16 |
| TC-711 | Two generations of one request are byte-identical over an actual second run | Snapshot | P0 | FR-060-AC-1, FR-060-CON-2 |
| TC-712 | Generation is byte-unchanged across the declared environment perturbations | Unit | P0 | FR-060-AC-2 |
| TC-713 | The formatter reports no change over every generated crate | Integration | P0 | FR-060-AC-3 |
| TC-1587 | Match arms over identities too long for one line survive `rustfmt --check` | Integration | P0 | FR-060-AC-3, FR-060-CON-2 |
| TC-714 | The committed goldens equal a fresh generation and an emitter edit fails the check | Snapshot | P0 | FR-060-AC-4, FR-060-CON-1 |
| TC-715 | The golden check leaves the working tree clean | Integration | P0 | FR-060-AC-5 |
| TC-716 | The generator's live graph reaches no clock, RNG, environment, cwd or child process | Static | P0 | FR-060-AC-6, FR-060-CON-4 |
| TC-717 | The emitted Cargo.toml carries the backend's declared rust-version | Analysis | P0 | FR-060-AC-7 |
| TC-718 | Output is invariant under document reordering and the manifest file list is sorted | Property | P0 | FR-060-AC-9, FR-060-AC-10 |
| TC-719 | The packaged crate unpacks and both consumers build offline with a clean tree | Integration | P0 | FR-061-AC-1, FR-061-CON-4 |
| TC-720 | An added type breaks the exhaustive match and a changed count breaks the const assertion | Compile | P0 | FR-061-AC-2, FR-061-AC-3, FR-061-CON-3 |
| TC-721 | Every positive fixture round-trips canonically equal through the generated crate | Integration | P0 | FR-061-AC-4 |
| TC-722 | Each of the eight invalid classes is rejected with the expected error | Integration | P0 | FR-061-AC-5 |
| TC-723 | A preserved unknown member survives a round trip and a rejecting type refuses it | Integration | P0 | FR-061-AC-6 |
| TC-724 | No step reaches a registry or the network and no consumer path escapes the scratch directory | Analysis | P0 | FR-061-AC-7..FR-061-AC-9, FR-061-CON-1, FR-061-CON-2 |
| TC-725 | Every mapping row and register code has an outcome table input asserting an independently stated expectation | Unit | P0 | FR-062-AC-16, FR-062-CON-1 |
| TC-726 | Every register flag and row diagnosticCode mutant is caught by one table detector | Unit | P0 | FR-062-AC-17 |
| TC-727 | Every mutant is caught by exactly one named detector, and suppressing it leaves the mutant uncaught | Unit | P0 | FR-062-AC-3, FR-062-AC-4 |
| TC-728 | Each declared property holds over the generated document set with a printed seed | Property | P0 | FR-062-AC-5, FR-062-CON-3 |
| TC-729 | A deliberately degrading emitter is caught by a property and by a mutation row | Unit | P0 | FR-062-AC-6 |
| TC-730 | The mutation run leaves the tree clean | Analysis | P0 | FR-062-AC-7, FR-062-CON-2 |
| TC-731 | Byte differences across two runs, four environment perturbations and every evidenced matrix row are zero | Snapshot | P0 | NFR-022 |
| TC-732 | The generator's live module graph reaches no ambient input | Static | P0 | NFR-022 |
| TC-733 | A generated crate's runtime dependency set is serde alone | Analysis | P0 | NFR-022 |
| TC-734 | Generation, build and consumption complete with the network denied | Integration | P0 | NFR-022-AC-4 |
| TC-735 | The degradation scan is measured against published sources, not its own output | Analysis | P0 | NFR-022-AC-2 |
| TC-736 | A gate that cannot resolve its inputs fails naming them rather than passing vacuously | Unit | P0 | NFR-022-AC-1 |
| TC-741 | Every emitted crate manifest carries publish false, and removing that emission fails a test | Unit | P0 | NFR-023-AC-5 |
| TC-742 | No crate was published, no downstream repository changed, and every added manifest is AGPL-3.0-or-later | Analysis | P0 | NFR-023-AC-6, NFR-023-AC-7 |
| TC-845 | The installed `datamodel-code-generator` distribution declares the MIT licence and is neither vendored nor forked into this repository | Unit | P0 | FR-072-AC-1, FR-072-CON-3 |
| TC-846 | `advisories.json` carries both advisory ids with their published ranges and first-patched versions, and derives the floor 0.64.0 | Unit | P0 | FR-072-AC-2 |
| TC-847 | A synthesized installed version inside either published advisory range fails the gate naming the advisory, the version, and the range | Unit | P0 | FR-072-AC-3, FR-072-CON-1 |
| TC-848 | A synthesized version below the derived floor but outside both published ranges still fails, because the floor is compared by version order | Unit | P0 | FR-072-AC-4 |
| TC-849 | With the generator distribution absent the advisory gate fails with a provisioning message and does not skip | Unit | P0 | FR-072-AC-5, FR-072-CON-4 |
| TC-851 | Neither the `http` nor the `httpx2` generator extra is present in the resolved dependency set | Static | P0 | FR-072-AC-7 |
| TC-853 | Every advisory vector key appears in the refusal register | Unit | P0 | FR-072-AC-10 |
| TC-854 | `profiles.json` declares exactly one profile per output family, all five are present, and every id is unique | Unit | P0 | FR-073-AC-1 |
| TC-855 | Every profile declares `--disable-timestamp`, `--strict-refs`, `--no-allow-remote-refs`, and `--formatters builtin` | Unit | P0 | FR-073-AC-2 |
| TC-856 | Every profile declares the five annotation and nullability options and declares neither `--extra-fields` nor `--use-missing-sentinel` | Unit | P0 | FR-073-AC-3, FR-073-CON-1 |
| TC-857 | No profile declares a prohibited generator option, matched by exact option token rather than by substring | Static | P0 | FR-073-AC-4, FR-073-CON-2 |
| TC-858 | A generation request naming an undeclared profile id is refused naming the id and listing the declared ids | Unit | P0 | FR-073-AC-5 |
| TC-859 | A generation request supplying its own generator option is refused whether the option is prohibited, permitted, or already present | Unit | P0 | FR-073-AC-6 |
| TC-861 | Every profile's output model type and declared Python version are values the installed generator's own option parser accepts | Integration | P1 | FR-073-AC-8 |
| TC-862 | Mutating the value `load_profiles` returns at any depth does not change what a second call returns, and every declared profile id appears in the qualification report | Property | P0 | FR-073-AC-9, FR-073-AC-10, FR-073-CON-3 |
| TC-863 | The prepared committed adapter output differs from the committed file only by the declared rewrites, each named by pointer in the preparation record | Unit | P0 | FR-074-AC-1 |
| TC-864 | `unevaluatedProperties` at any depth and inside any applicator becomes `additionalProperties`, and no `unevaluatedProperties` key survives | Property | P0 | FR-074-AC-2 |
| TC-865 | The prepared adapter output yields a closed model where the unprepared file yields an open one, for both Pydantic families and for TypedDict | Integration | P0 | FR-074-AC-3 |
| TC-866 | A subschema stating closure twice with differing values raises naming its pointer, while deep-equal duplicates do not | Unit | P0 | FR-074-AC-4 |
| TC-867 | The preparation record names every rewrite with its rule, document, and pointer, and is empty for a document needing none | Unit | P1 | FR-074-AC-5 |
| TC-868 | Calling the preparation pass twice returns deep-equal results and leaves every input document deep-equal to its pre-call state | Property | P0 | FR-074-AC-6 |
| TC-869 | The `sourceLocus` path pattern survives the pass byte-for-byte, lookaheads included, and compiles under Python's `re` | Unit | P0 | FR-074-AC-7 |
| TC-870 | Over the thirteen published documents the prepared set carries the same constraint-keyword multiset and the same `$ref` set as the input | Property | P0 | FR-074-AC-8, FR-074-CON-2 |
| TC-871 | The pass opens no socket, reads no clock, reads only the files it was given, and no adapter module edits generated Python text | Unit | P0 | FR-074-AC-9, FR-074-AC-11, FR-074-CON-1 |
| TC-873 | Each of the five forbidden schema keys is refused at a generated position drawn from the root, every `$defs` entry, and every applicator keyword | Property | P0 | FR-075-AC-1 |
| TC-874 | Every key the refusal register names is bound by the installed generator's own source, and FR-043's three keys are all present | Integration | P0 | FR-075-AC-2, FR-075-CON-2 |
| TC-875 | A `$ref` carrying a URI scheme, an absolute path, a `..`-relative path, or a drive-letter path is refused naming the pointer | Unit | P0 | FR-075-AC-3 |
| TC-876 | A local pointer `$ref` and a sibling-filename `$ref` into the input set are both accepted | Unit | P0 | FR-075-AC-4 |
| TC-877 | Every prohibited option is refused in both spellings at a generated position in the argument vector, naming the token and its index | Property | P0 | FR-075-AC-5 |
| TC-878 | An option token absent from the allow-list is refused naming the token and its index | Unit | P0 | FR-075-AC-6, FR-075-CON-3 |
| TC-879 | Every declared profile's argument vector passes the argument guard, so the declared set and the guard cannot disagree | Unit | P0 | FR-075-AC-7 |
| TC-880 | A refused request writes no file and spawns no process, asserted by an instrumented spawn and an instrumented writer | Unit | P0 | FR-075-AC-8 |
| TC-881 | The malicious-schema regression corpus refuses every document and generates nothing, covering each key, each refused ref shape, and each prohibited option | Unit | P0 | FR-075-AC-9 |
| TC-882 | Refusal codes are unique, complete, and each raisable, and the entry point calls both guards before any other work | Unit | P0 | FR-075-AC-10, FR-075-AC-11, FR-075-CON-1 |
| TC-883 | Two generations of the same prepared input set into fresh scratch roots yield byte-identical file maps and identical bytes | Integration | P0 | FR-076-AC-1 |
| TC-884 | No generated file contains a date, a time, an absolute path from the generating host, a user name, or a hostname | Integration | P0 | FR-076-AC-2 |
| TC-885 | A refused schema raises before any subprocess is spawned, asserted by an instrumented spawn counter reading zero | Unit | P0 | FR-076-AC-3 |
| TC-886 | A timed-out generation terminates the subprocess, names the timeout, removes the scratch root, and leaves the output directory unchanged; the scratch root is absent after every outcome | Integration | P0 | FR-076-AC-4, FR-076-AC-13 |
| TC-887 | An input set of exactly the declared maximum proceeds and one byte larger fails naming the limit before any spawn | Unit | P0 | FR-076-AC-5 |
| TC-888 | A generator run that writes zero files fails rather than reporting success | Unit | P0 | FR-076-AC-6 |
| TC-889 | A standard-error diagnostic outside the allow-list fails the run naming it, and the result enumerates the allow-list | Integration | P0 | FR-076-AC-7, FR-076-CON-3 |
| TC-890 | No socket is opened during a generation, asserted by instrumenting `socket.socket`, and every gate input is a committed local document | Integration | P0 | FR-076-AC-8, FR-076-CON-4 |
| TC-891 | With a shadowing `datamodel-codegen` earlier on `PATH`, the pinned distribution's entry point is still the one invoked | Integration | P0 | FR-076-AC-9 |
| TC-892 | The subprocess environment carries exactly the allow-listed names, no proxy variable, no caller `PYTHONPATH`, and a fixed `PYTHONHASHSEED` | Unit | P0 | FR-076-AC-10 |
| TC-893 | With the generator absent the runner fails with a provisioning message, and the runner reads every limit from `limits.json` rather than a literal | Unit | P0 | FR-076-AC-11, FR-076-AC-14, FR-076-CON-5 |
| TC-894 | No module under `src/compiler/` spawns a process or imports the generator, and the runner lives outside `src/compiler/` | Static | P0 | FR-076-AC-12, FR-076-CON-1, FR-076-CON-2 |
| TC-895 | Every named construct area has at least one probe, and every probe declares a detector and an expected retention for all five families | Unit | P0 | FR-077-AC-1 |
| TC-896 | `report.json` carries one verdict per declared profile, each citing the profile digest | Unit | P0 | FR-077-AC-2 |
| TC-897 | Measured retention equals every probe's declared expectation, and a mutated expectation makes the gate red | Integration | P0 | FR-077-AC-3 |
| TC-898 | Every construct-and-family pair measured as lost has a `gaps.json` row with severity, closability, and disposition; removing a row reds the gate | Unit | P0 | FR-077-AC-4 |
| TC-899 | The Pydantic BaseModel and Pydantic dataclass artefacts each import, accept a conforming value, and raise on a non-conforming one | Integration | P0 | FR-077-AC-5 |
| TC-900 | The stdlib dataclass verdict enumerates the constructs it drops, including bounds, patterns, formats, closure, discriminated unions, and aliases | Integration | P0 | FR-077-AC-6 |
| TC-901 | Every `qualified-with-conditions` condition names an option present in that profile or a rule present in the preparation pass | Unit | P0 | FR-077-AC-7 |
| TC-902 | The qualification report is byte-identical on a second measurement, and `--check` fails on a mutated committed artefact | Snapshot | P0 | FR-077-AC-8 |
| TC-905 | `gaps.json` records no hand-written generator as a disposition absent a reviewed P0 decision naming the reviewer and the date | Unit | P0 | FR-077-AC-11, FR-077-CON-1 |
| TC-906 | A probe whose construct no family retains yields five `gaps.json` rows, one per family, rather than one row or a corpus defect | Unit | P1 | FR-077-AC-12 |
| TC-907 | No verdict word outside the declared three appears in the report, the profiles, the gap register, or the Test Matrix | Static | P0 | FR-077-AC-13 |
| TC-908 | In enforcing mode an attribute annotated `Any` where the schema declares a string raises, naming module, symbol, and schema pointer | Unit | P0 | FR-078-AC-1, FR-078-CON-1 |
| TC-909 | Each of the four sanctioned schema shapes is classified sanctioned and fails in neither mode | Unit | P0 | FR-078-AC-2 |
| TC-910 | The thirteen published documents under every profile yield zero degraded and zero unattributed findings, each sanctioned pointer independently confirmed unconstrained | Integration | P0 | FR-078-AC-3 |
| TC-911 | A permissive annotation at any depth of a union, a list, a dict, or an Annotated form is reported | Property | P0 | FR-078-AC-4 |
| TC-912 | A generated module importing `os` is refused naming the import; one importing a sibling generated module is not | Unit | P0 | FR-078-AC-5, FR-078-CON-2 |
| TC-913 | A module-level call other than `model_rebuild` is refused naming the statement and its line | Unit | P0 | FR-078-AC-6 |
| TC-914 | Neither inspection mode imports or executes the module under inspection, asserted by instrumenting the import machinery | Unit | P0 | FR-078-AC-7, FR-078-CON-3 |
| TC-915 | The report's ordering is identical across two runs over the same files presented in a different order | Property | P1 | FR-078-AC-8 |
| TC-916 | An unattributable annotation raises in enforcing mode and becomes an unattributed census entry with no failure in reporting mode | Unit | P0 | FR-078-AC-9 |
| TC-917 | Disabling the degraded branch through the injected classifier seam makes the degradation probe pass, and restoring it makes the probe fail; a numbered symbol variant is attributed to the name it varies | Unit | P0 | FR-078-AC-10, FR-078-AC-11 |
| TC-918 | Each demonstrated profile has one module per input document, a sorted complete `__all__`, and a duplicate type name across documents raises naming both | Unit | P0 | FR-079-AC-1, FR-079-AC-10 |
| TC-919 | Each generated package imports under the declared interpreter with no exception and no warning, and no model retains an unresolved forward reference | Integration | P0 | FR-079-AC-2 |
| TC-921 | Regenerating an unchanged input reproduces the committed tree byte-for-byte, and `--check` fails on a mutated committed file | Snapshot | P0 | FR-079-AC-4, FR-079-CON-2 |
| TC-922 | Each example constructs a conforming value, round-trips it through serialization, and raises on a non-conforming value | Integration | P0 | FR-079-AC-5 |
| TC-923 | A `not-qualified` family has no emitted package and a recorded reason, and a degraded tree is refused before any file is written | Unit | P0 | FR-079-AC-6, FR-079-AC-11 |
| TC-925 | No path under the backend directory is reachable from any published package manifest, checked against the packed file list | Static | P0 | FR-079-AC-8 |
| TC-927 | The pinned type checker reports zero errors over every emitted module and every example under strict settings | Analysis | P0 | FR-080-AC-1 |
| TC-928 | No generated or example source carries a `type: ignore`, and the checker configuration declares no override and no relaxation of strict | Static | P0 | FR-080-AC-2, FR-080-CON-1 |
| TC-929 | Every generated type in a validating profile is exercised with a conforming and a non-conforming value; an unexercised type reds the gate | Integration | P0 | FR-080-AC-3 |
| TC-930 | For each retained constraint a non-conforming value is rejected by the family's own runtime, naming the constraint | Integration | P0 | FR-080-AC-4 |
| TC-931 | For each lost constraint, scratch generation from the corresponding probe produces a surface that accepts the forbidden value | Integration | P0 | FR-080-AC-5 |
| TC-932 | The validation measurement records static-only and undemonstrated families as such and counts neither as runtime-covered | Unit | P0 | FR-080-AC-6 |
| TC-933 | With the type checker absent the gate fails with a provisioning message and does not skip | Unit | P0 | FR-080-AC-7 |
| TC-934 | The added suites report zero skipped tests read from the run's own report, and the coverage account counts no skip | Unit | P0 | FR-080-AC-8, FR-080-CON-2 |
| TC-935 | Removing a constraint from a probe schema produces, in a scratch directory, a surface that accepts the previously rejected value and the gate reports the difference | Integration | P0 | FR-080-AC-9 |
| TC-936 | The malicious-schema regression corpus refuses every document before any spawn, covering every key, ref shape, and prohibited option, and the advisory gate fails inside each range and below the floor | Unit | P0 | NFR-026-AC-1, NFR-026-AC-2, NFR-026-AC-7 |
| TC-937 | Generation opens zero sockets and touches nothing outside its scratch root and the caller-named output, and no file is written before the enforcing inspection returned | Integration | P0 | NFR-026-AC-3, NFR-026-AC-4, NFR-026-AC-11 |
| TC-938 | The inspection executes no generated module, refuses an out-of-allow-list import, and the refusal register is a measured superset of FR-043's keys | Unit | P0 | NFR-026-AC-5, NFR-026-AC-6, NFR-026-AC-10 |
| TC-939 | Removing each declared tool in turn makes its gate fail with a provisioning message, and no gate skips | Unit | P0 | NFR-026-AC-8 |
| TC-940 | Two clean generations of every demonstrated profile agree byte-for-byte, and no committed artefact encodes a clock, host, user, absolute path, patch interpreter, or formatter version | Integration | P0 | NFR-027-AC-1, NFR-027-AC-2 |
| TC-941 | Re-measuring the qualification report reproduces the committed one, and a mutated committed artefact fails `--check` | Snapshot | P0 | NFR-027-AC-3 |
| TC-942 | Nothing was published, and no merged permitted-path list gained an entry | Analysis | P0 | NFR-027-AC-9, NFR-027-AC-11 |
| TC-944 | A recorded human review confirms the three irreducibly manual obligations: probe expectations are derived from the contract, the layout is reconciled with the merged generated-target contract, and non-conforming values are drawn from the contract rather than from what the code rejects | Manual | P0 | FR-077-CON-2, FR-079-CON-4, FR-080-CON-3 |
| TC-1000 | Edits no file under packages/semantic-core/generated/, schema/semantic/v1/, or fixtures/semantic/v1/. The projection is the pinned official emitter's | Static | P0 | FR-081-CON-1, FR-081-CON-2, FR-081-CON-3 |
| TC-1001 | Edits neither the repository root package.json nor packages/semantic-core/package.json, so no packed surface changes and packages/semantic-kernel/ is | Static | P0 | FR-081-CON-4, FR-081-CON-5, FR-081-CON-6 |
| TC-1002 | Writes only under packages/semantic-kernel/, src/compiler/frontend/json-schema/, scripts/build-semantic-kernel.mjs, test/semantic-kernel.test.ts, src/ | Property | P0 | FR-081-CON-7, FR-081-CON-8, FR-081-AC-1 |
| TC-1003 | Adding a name to inventory.json without the enumeration, and the reverse, each produce KERNEL_INVENTORY_MISMATCH naming the offending name | Property | P0 | FR-081-AC-3, FR-081-AC-4 |
| TC-1004 | The bundle declares exactly the four targets json-schema, rust, typescript, and python-pydantic-v2, each a member of the published target enum, with python-dataclass recorded out of scope | Property | P0 | FR-081-AC-6, FR-081-AC-7 |
| TC-1005 | The declared artifact paths are exactly packages/semantic-kernel/typescript/, packages/semantic-kernel/rust/, packages/semantic-kernel/python/, and pa | Property | P0 | FR-081-AC-8 |
| TC-1006 | With one byte changed in any committed generated file `make semantic-kernel-check` exits non-zero naming that file; and `packages/semantic-kernel/json-schema/index.json` names every enumerated document by file name, both sets equal to the bundle declaration | Property | P0 | FR-081-AC-12, FR-081-AC-13 |
| TC-1007 | The branch changes no file under packages/semantic-core/, schema/, fixtures/, conformance/, src/compiler/backends/, src/compiler/frontend/typespec/, o | Property | P0 | FR-081-AC-14, FR-081-AC-15, FR-081-AC-16 |
| TC-1008 | KERNEL_INVENTORY_MISMATCH is a member of DIAGNOSTIC_CODES in src/compiler/diagnostics.mjs | Property | P0 | FR-081-AC-17, FR-081-AC-18 |
| TC-1009 | Leave byte-unchanged every file under schema/**, packages/semantic-core/**, fixtures/**, and conformance/**, together with src/compiler/cli.mjs, src/c | Static | P0 | FR-082-CON-1, FR-082-CON-2, FR-082-CON-3 |
| TC-1010 | The lowering compute presence from multiplicity.lower at exactly one call site and at no other, assigning presence from no other module. Two independe | Static | P0 | FR-082-CON-4, FR-082-CON-5, FR-082-CON-6 |
| TC-1011 | The two declared representability losses | Unit | P0 | FR-082-CON-7, FR-082-AC-1, FR-082-AC-2 |
| TC-1012 | FR-054 adjacent oneOf envelopes are accepted at top-level, property and array-item positions; the committed `ConstraintDecl.json` exercises the top-level form, with each kind/value branch lowering to its declared variant and payload. Malformed branches (too few or duplicate tags, non-object branch, missing/non-string/non-constant kind, extra property, mismatched required list, non-exact closure, unsupported payload or extra keyword) and oneOf elsewhere each refuse with one UNSUPPORTED_SCHEMA_SHAPE at its pointer; additionalProperties, allOf, $defs, format and maxLength each refuse with UNSUPPORTED_SCHEMA_KEYWORD | Property | P0 | FR-082-AC-3, FR-082-AC-4, FR-082-AC-5 |
| TC-1013 | Every lowered type from a document carrying unevaluatedProperties: {"not": {}} has unknownPolicy: "reject" | Property | P0 | FR-082-AC-6, FR-082-AC-7, FR-082-AC-8 |
| TC-1014 | Every fields[] member and every operation parameter of the emitted document carries multiplicity | Property | P0 | FR-082-AC-9, FR-082-AC-10, FR-082-AC-11 |
| TC-1015 | The emitted document declares source.dialect of spec-bundle and the bundle's own version | Snapshot | P0 | FR-082-AC-12, FR-082-AC-13, FR-082-AC-14 |
| TC-1016 | Every emitted list | Property | P0 | FR-082-AC-15, FR-082-AC-16, FR-082-AC-17 |
| TC-1017 | Every read performed during a full kernel lowering is observed by the injected host | Property | P0 | FR-082-AC-18, FR-082-AC-19, FR-082-AC-20 |
| TC-1018 | RunFrontend called with no sourceForm selects the dialect's default form | Property | P0 | FR-082-AC-21, FR-082-AC-22, FR-082-AC-23 |
| TC-1020 | Mint.mjs does not read a file, a clock, an environment variable, or a network socket | Snapshot | P0 | FR-083-CON-1, FR-083-CON-2, FR-083-CON-3 |
| TC-1021 | Minting introduce no diagnostic code of its own | Static | P0 | FR-083-CON-4, FR-083-CON-5, FR-083-CON-6 |
| TC-1022 | A collision does not be resolved by dropping either construct or by merging two distinct canonical forms into one type | Unit | P0 | FR-083-CON-7, FR-083-AC-1, FR-083-AC-2 |
| TC-1023 | MinConstraintKeyword is an enum with exactly one variant whose name is the string min, equal to the const in MinConstraint.json | Unit | P0 | FR-083-AC-3, FR-083-AC-4, FR-083-AC-5 |
| TC-1024 | Multiplicity.lower, Multiplicity.upper | Unit | P0 | FR-083-AC-6, FR-083-AC-7, FR-083-AC-8 |
| TC-1025 | Minting the bundle with its documents supplied in reversed order | Snapshot | P0 | FR-083-AC-9, FR-083-AC-10, FR-083-AC-11 |
| TC-1026 | Every identity in types | Snapshot | P0 | FR-083-AC-12, FR-083-AC-13, FR-083-AC-14 |
| TC-1027 | Over 256 mutated bundles mintAll returns a mint table or a refusal and never throws | Property | P0 | FR-083-AC-15, FR-083-AC-16 |
| TC-1028 | KERNEL_LOSSES is closed with zero active entries and matches the registered kernel loss codes in both directions | Static | P0 | FR-084-CON-1, FR-084-CON-2, FR-084-CON-3 |
| TC-1029 | The kernel representability module does not throw for any input | Static | P0 | FR-084-CON-6 |
| TC-1030 | NOT relax, reorder, or reword any existing member of DIAGNOSTIC_CODES | Static | P0 | FR-084-CON-7, FR-084-CON-8, FR-084-CON-9 |
| TC-1031 | The frozen kernel loss register and the generated loss file are empty and in bijection with the registered loss codes | Unit | P0 | FR-084-AC-9 |
| TC-1032 | The kernel loss bijection check reports a registered code with no corresponding loss row | Unit | P0 | FR-084-AC-9 |
| TC-1033 | A construct missing from the kernel loss register is refused with UNSUPPORTED_LOSS | Unit | P0 | FR-084-AC-14 |
| TC-1034 | The retired unconstrained-value and required-collection-presence codes are absent from the compiler diagnostic registry | Unit | P0 | FR-084-AC-12 |
| TC-1035 | A synthetic document carrying a keyword outside the closed set | Unit | P0 | FR-084-AC-13, FR-084-AC-14, FR-084-AC-15 |
| TC-1036 | No caller-supplied option, environment variable, or flag turns any refusal in AC-13, AC-14, or AC-15 into a document | Property | P0 | FR-084-AC-16, FR-084-AC-17, FR-084-AC-18 |
| TC-1037 | Over 512 mutated bundles representability.mjs does not throw, each returns an answer | Snapshot | P0 | FR-084-AC-19, FR-084-AC-20, FR-084-AC-21 |
| TC-1038 | Adds no TypeScript emitter, no module under src/compiler/backends/typescript-v1/, and no kernel-specific branch inside the existing backend. A constru | Static | P0 | FR-085-CON-1, FR-085-CON-2, FR-085-CON-3 |
| TC-1039 | Records the strict typecheck criterion as blocked on agent-ix/filament-core-data#22 with the defect named | Snapshot | P0 | FR-085-CON-4, FR-085-CON-5, FR-085-CON-6 |
| TC-1040 | The generated package declare no third-party runtime dependency and keep every import specifier in every committed module relative, so the kernel's Ty | Property | P0 | FR-085-CON-7, FR-085-CON-8, FR-085-AC-1 |
| TC-1041 | The committed packages/semantic-kernel/typescript/ path set is exactly LICENSE, errors.ts, identity.ts, index.ts, package.json, types.ts, | Snapshot | P0 | FR-085-AC-2, FR-085-AC-3, FR-085-AC-4 |
| TC-1042 | The committed package name equals packageNameFor(package.identity) for the kernel document's identity | Property | P0 | FR-085-AC-5, FR-085-AC-6, FR-085-AC-7 |
| TC-1043 | The committed identity.ts exposes every kernel type's roles[] and unknownPolicy, every record's relationship descriptors, every field's | Property | P0 | FR-085-AC-8, FR-085-AC-9, FR-085-AC-10 |
| TC-1044 | Every committed file begins with the SPDX-License-Identifier: AGPL-3.0-or-later header | Snapshot | P0 | FR-085-AC-11, FR-085-AC-12, FR-085-AC-13 |
| TC-1045 | Every import specifier in every committed module begins with ./ or ../, and no committed module names a package in any of the seven prohibited depende | Snapshot | P0 | FR-085-AC-14, FR-085-AC-15, FR-085-AC-16 |
| TC-1046 | Hand-editing one byte of a committed generated file makes make semantic-kernel-check fail naming that file, so the tree cannot drift from the emitter | Property | P0 | FR-085-AC-17, FR-085-AC-18, FR-085-AC-19 |
| TC-1047 | Docs/semantic-data-system/semantic-kernel-packages.md carries one row per blocked criterion | Unit | P0 | FR-085-AC-20 |
| TC-1048 | Adds no module under src/compiler/backends/rust-serde/ and no kernel-specific branch inside the existing emitter. A construct the backend cannot rende | Static | P0 | FR-086-CON-1, FR-086-CON-2, FR-086-CON-3 |
| TC-1049 | The kernel crate is written through the writing half of the emitter | Static | P0 | FR-086-CON-6 |
| TC-1050 | No step contact a package registry, either to publish or to resolve | Static | P0 | FR-086-CON-7, FR-086-CON-8, FR-086-CON-9 |
| TC-1051 | The committed kernel crate equals a fresh generation | Unit | P0 | FR-086-AC-1, FR-086-AC-2 |
| TC-1052 | The committed Cargo.toml carries publish = false | Property | P0 | FR-086-AC-3, FR-086-AC-4, FR-086-AC-5 |
| TC-1053 | Introducing a missing_docs violation | Unit | P0 | FR-086-AC-6, FR-086-AC-7, FR-086-AC-8 |
| TC-1054 | Make semantic-kernel-check leaves git status --porcelain empty, in the passing case and in each failing case, with no Cargo.lock and no target/ left i | Property | P0 | FR-086-AC-9, FR-086-AC-10, FR-086-AC-11 |
| TC-1055 | THIRD-PARTY-NOTICES.md carries a row for serde with its SPDX identifier and the location of its preserved upstream licence | Snapshot | P0 | FR-086-AC-12, FR-086-AC-13, FR-086-AC-14 |
| TC-1056 | The committed crate name equals the value crate.mjs derives from the kernel document's package.identity | Snapshot | P0 | FR-086-AC-15, FR-086-AC-16, FR-086-AC-17 |
| TC-1057 | make semantic-kernel-check reports Rust publication as blocked pending a separate owner decision and identifies publish = false in the generated manifest as the enforcing guard | Property | P0 | FR-086-AC-18, FR-086-AC-20 |
| TC-1058 | The guard, the refusal register and the profiles match their pinned digests, the committed semantic-core bundle equals the generator's emission and is unchanged by localization, and the localization pass is schema-to-schema: it imports nothing that can reach generated source | Static | P0 | FR-087-CON-1, FR-087-CON-2, FR-087-CON-3 |
| TC-1059 | No not-qualified family emits and no distribution manifest names the tree, and the generator stays one pinned attributed third-party dependency | Static | P0 | FR-087-CON-4, FR-087-CON-5, FR-087-CON-6 |
| TC-1060 | The committed bundle is refused with PY-REF-010 on the scheme, and the same unmodified guard admits the localized bundle | Snapshot | P0 | FR-087-AC-1 |
| TC-1061 | After localize_bundle no document carries a root $id, every $ref names a sibling present in the input set, every document carries the title its filename states, a foreign $ref survives byte-identical and is refused, and the two passes walk the same subschema vocabulary | Snapshot | P0 | FR-087-AC-2, FR-087-AC-3 |
| TC-1062 | localize_bundle is pure and deep-equal on every call; its record accounts for each rewritten ref, dropped root $id and restored title by document and pointer with no unrecorded change; the FR-074 closure pass seals every declared sealed object | Property | P0 | FR-087-AC-5, FR-087-AC-6, FR-087-AC-7 |
| TC-1063 | A tree exists for exactly the qualified-with-conditions families, NOT-QUALIFIED.md records each refused family, each __init__.py __all__ is sorted complete and collision-free, and every module imports with no warning and no unresolved forward reference | Property | P0 | FR-087-AC-8, FR-087-AC-9, FR-087-AC-10 |
| TC-1064 | Strict mypy reports one F1 error per recorded kernel family and no other errors. No `type: ignore` exists. Two scratch roots and the committed tree agree byte-for-byte. FR-087-AC-12 remains blocked. | Snapshot | P0 | FR-087-AC-12, FR-087-AC-13, FR-087-AC-19 |
| TC-1065 | A full generation leaves every byte of the semantic-core bundle unchanged; every example runs clean under -W error; msgspec decodes, encodes and round-trips TypeRef and ConstraintDecl adjacent-union values | Snapshot | P0 | FR-087-AC-14, FR-087-AC-16 |
| TC-1066 | python_backend/kernel/emit.py reaches the route only by import, its re-derived layout rules produce byte-identical exports and __init__.py text, and no emitted file carries a date, host path, user name or hostname | Unit | P0 | FR-087-AC-17, FR-087-AC-18 |
| TC-1067 | Change no byte anywhere under packages/semantic-core/. Those documents are the official emitter's output under ADR-0005 and FR-033, and an index that | Static | P0 | FR-088-CON-1, FR-088-CON-2, FR-088-CON-3 |
| TC-1068 | The index names the documents and carries no second `$id` normalization step and no copy of any document body | Static | P0 | FR-088-CON-5, FR-088-CON-6 |
| TC-1069 | No registry publication and no publication workflow change happen here | Unit | P0 | FR-088-CON-7, FR-088-CON-8, FR-088-AC-1 |
| TC-1070 | A document present in packages/semantic-core/generated/json-schema/ and absent from the index | Unit | P0 | FR-088-AC-2, FR-088-AC-4 |
| TC-1071 | Every document's $id equals the index's base concatenated with its file name | Property | P0 | FR-088-AC-5, FR-088-AC-6 |
| TC-1072 | Every $ref in every document either begins with the declared base and names a listed document, or is a local #-fragment | Property | P0 | FR-088-AC-8, FR-088-AC-9, FR-088-AC-10 |
| TC-1073 | Every document declares https://json-schema.org/draft/2020-12/schema | Snapshot | P0 | FR-088-AC-11, FR-088-AC-12, FR-088-AC-13 |
| TC-1074 | Regenerating the index from unchanged inputs reproduces the committed file byte-for-byte | Snapshot | P0 | FR-088-AC-14, FR-088-AC-15, FR-088-AC-16 |
| TC-1075 | No path under packages/semantic-kernel/ appears in the packed file list of any distribution this repository builds | Snapshot | P0 | FR-088-AC-17 |
| TC-1076 | Each example import its generated package by that package's public surface only | Static | P0 | FR-089-CON-1, FR-089-CON-2, FR-089-CON-3 |
| TC-1077 | No example be skipped, marked expected-to-fail, or disabled by a condition to obtain a green run | Static | P0 | FR-089-CON-4, FR-089-CON-5, FR-089-CON-6 |
| TC-1078 | No example read a clock, an environment variable, a network socket, or a host-observed version, so that a run in CI and a run on a maintainer's machin | Static | P0 | FR-089-CON-7, FR-089-CON-8, FR-089-CON-9 |
| TC-1079 | Writes no file under conformance/, which NFR-030 makes a prohibited path for issue #11 in its entirety | Property | P0 | FR-089-CON-10, FR-089-AC-1, FR-089-AC-2 |
| TC-1080 | Each example constructs a FieldDecl carrying a multiplicity and asserts its member values | Property | P0 | FR-089-AC-3, FR-089-AC-4, FR-089-AC-5 |
| TC-1081 | Each example reads its package's semantic identity, source version | Unit | P0 | FR-089-AC-6, FR-089-AC-7, FR-089-AC-8 |
| TC-1082 | The Rust example declares the generated kernel crate and serde_json as a dev-dependency and nothing else | Property | P0 | FR-089-AC-9, FR-089-AC-10, FR-089-AC-11 |
| TC-1083 | No example is skipped, marked expected-to-fail, or conditionally disabled, checked over the collected test inventory of all three suites rather than b | Compile | P0 | FR-089-AC-12, FR-089-AC-13, FR-089-AC-14 |
| TC-1084 | No example's source matches Date.now, new Date, process.env, process.cwd, datetime.now, os.environ, std::time, std::env, or any socket API, and two ru | Snapshot | P0 | FR-089-AC-15, FR-089-AC-16, FR-089-AC-17 |
| TC-1085 | Where the Python package excludes a colliding type name from __all__, the example reaches that type as <module>.<Name> and no example re-exports the e | Unit | P0 | FR-089-AC-18 |
| TC-1086 | Every one of the four kernel packages decides every golden document; an undecided answer is counted unmet; the run writes nothing under conformance/ and imports only conformance/oracle/index.mjs | Static | P0 | FR-090-CON-1, FR-090-CON-2, FR-090-CON-3 |
| TC-1087 | No package decision emitter reaches conformance/, oracleVerdict or compare, and the harness defines no verdict, canonicalization or comparison of its own | Static | P0 | FR-090-CON-4, FR-090-CON-5, FR-090-CON-6 |
| TC-1088 | No published schema or docs/semantic-data-system/ artifact is written, no publication command is recorded, and a contract disagreement is reported as a filed issue rather than a contract-gaps.json row | Static | P0 | FR-090-CON-7, FR-090-CON-8, FR-090-CON-9 |
| TC-1089 | Nothing under packages/semantic-kernel/, packages/semantic-core/generated/ or conformance/ appears in the npm files or exports, or in the Python distribution | Static | P0 | FR-090-CON-10, FR-090-CON-11, FR-090-CON-12 |
| TC-1090 | The golden corpus carries positive, negative and boundary documents over every declaration in the kernel inventory, each grounded in a quoted line of a published artifact | Property | P0 | FR-090-AC-1, FR-090-AC-2, FR-090-AC-3 |
| TC-1091 | All five properties are measured, the report's property account equals the corpus's declared properties, and the headline figure is the row count | Property | P0 | FR-090-AC-4, FR-090-AC-5, FR-090-AC-6 |
| TC-1092 | Every package states an unknown-member fate for every document, and agreement is text equality of two substantive projections | Snapshot | P0 | FR-090-AC-7, FR-090-AC-8, FR-090-AC-9 |
| TC-1093 | A full run leaves conformance/ byte-unchanged, adds no adapter slot, and every divergence row names the document, the property, both decisions, the wrong side and an adjudicating issue | Property | P0 | FR-090-AC-10, FR-090-AC-11, FR-090-AC-12 |
| TC-1094 | An unadjudicated row fails the run, an adjudication entry the run does not reproduce throws, and the evidence document names the issue filed against the corpus owner | Unit | P0 | FR-090-AC-13, FR-090-AC-14, FR-090-AC-15 |
| TC-1095 | A full run leaves schema/semantic/v1/ and docs/semantic-data-system/ unchanged, the recorded command list carries no publication command, and every manifest keeps its non-publishable marker | Property | P0 | FR-090-AC-16, FR-090-AC-17, FR-090-AC-18 |
| TC-1096 | The publication record keeps all four packages blocked pending a separate owner decision and labels quoin#290 historical. Package documentation reports the blocked state. The artifact scope is unchanged and the parity harness reads no clock, environment variable or socket. | Property | P0 | FR-090-AC-19, FR-090-AC-20, FR-090-AC-21 |
| TC-1097 | Two consecutive full runs produce a byte-identical agreement.json, and git status names no path under conformance/ after a run | Snapshot | P0 | FR-090-AC-22 |
| TC-1098 | Two generations of the same kernel bundle, from different working directories and under different locales, produce byte-identical trees for all four t | Snapshot | P1 | NFR-028-AC-1, NFR-028-AC-2, NFR-028-AC-3 |
| TC-1099 | Every --check verb regenerates into a directory outside the working tree | Snapshot | P1 | NFR-028-AC-4, NFR-028-AC-5, NFR-028-AC-6 |
| TC-1100 | The generated trees carry no generation timestamp, build date, hostname, machine identifier, user name, home directory, working directory, absolute pa | Property | P1 | NFR-028-AC-7, NFR-028-AC-8 |
| TC-1101 | The transitive dependency closure of each emitted package contains no persistence layer, ORM, Tauri, UI framework, application package, or network tra | Unit | P1 | NFR-029-AC-1, NFR-029-AC-2, NFR-029-AC-3 |
| TC-1102 | The emitted Python package's closure adds nothing beyond the declared Pydantic pin | Property | P1 | NFR-029-AC-4, NFR-029-AC-5, NFR-029-AC-6 |
| TC-1103 | Each package's static export surface equals the kernel's declared type set plus the minted types, checked in both directions so a missing export and a | Property | P1 | NFR-029-AC-7, NFR-029-AC-8, NFR-029-AC-9 |
| TC-1104 | Each consumer example of [FR-089](../functional/FR-089-provide-independent-consumer-examples.md) satisfies the same closure assertion as the package i | Unit | P1 | NFR-029-AC-10 |
| TC-1107 | No generated manifest permits registry publication, and no package was published | Unit | P1 | NFR-030-AC-8, NFR-030-AC-9 |
| TC-1200 | Loading the snapshot-table fixture under the fixture-domain module yields one extraction for FR-006 (fields available, seven fields) and one for FR-005, keyed by id. The same artifact bytes supplied through an inventory yield identical extraction without opening a source directory. | Integration | P0 | FR-091-AC-1 |
| TC-1201 | A module root whose manifest carries no semantic block refuses with MODULE_WITHOUT_SEMANTIC_BLOCK naming the module and lowers nothing | Unit | P1 | FR-091-AC-2 |
| TC-1203 | With a conflicting module planted under HOME/.ix and QUIRE_MODULES, the fixture lifts byte-identically to the explicit-module lift; the control lift with the conflicting module supplied explicitly differs | E2E | P0 | FR-091-AC-4 |
| TC-1204 | A spec.md lacking org refuses with BUNDLE_UNIDENTIFIED at spec/spec.md; a name of Config Service refuses with BUNDLE_UNIDENTIFIED naming Config Service | Unit | P1 | FR-091-AC-5 |
| TC-1205 | A document with object: widget, declared by no module, yields UNKNOWN_OBJECT_TYPE and is not lowered; a document with no object yields no diagnostic | Unit | P1 | FR-091-AC-6 |
| TC-1206 | The BundleIndex handed to extraction names every object-typed artifact by id and title, and a Type cell naming a sibling by title resolves | Integration | P1 | FR-091-AC-7 |
| TC-1207 | grep of src/ finds no struct FieldDecl/TypeRef/ClauseRef/OperationDecl, no extract_semantic_json, no section-heading parser, and load_repo/load_module_set only in bundle.rs; a planted struct TypeRef fails the gate | Static | P0 | FR-091-AC-8, FR-091-CON-1, FR-091-CON-3 |
| TC-1208 | Every SemanticDiagnostic the engine returns for the legacy-form control appears as one ENGINE_DIAGNOSTIC whose message opens with the engine code and reason and whose causes is empty, with the mapped severity and the engine's line and column | Property | P1 | FR-091-AC-9 |
| TC-1209 | The legacy free-column FR-006 yields fields unavailable with reason legacy-form and the engine's semantic.legacy-properties-form warning at line 17, and is not lowered | Integration | P1 | FR-091-AC-10 |
| TC-1210 | Every kernel scalar name resolves to KernelScalar; the snapshot-table fixture emits exactly UUID, Integer, String, Timestamp at type/<KernelScalar> with the kernel-scalar extension, plus the JsonObject record, each once | Property | P1 | FR-092-AC-1 |
| TC-1211 | SnapshotGroup in a Type cell resolves to Object(FR-005) by title or by an identifier-shaped id; a cell reading FR-005 is rejected upstream as semantic.invalid-type-token | Unit | P1 | FR-092-AC-2 |
| TC-1212 | A Type cell reading Sting yields Unresolved::UnknownToken and one blocking UNRESOLVED_TYPE_TOKEN at that row's line and column naming Sting; no document is written | Unit | P0 | FR-092-AC-3 |
| TC-1213 | Two artifacts titled Status make the engine emit semantic.ambiguous-type; the referring artifact yields ARTIFACT_NOT_LOWERED plus one ENGINE_DIAGNOSTIC, and no Resolution is produced for the dropped row | Unit | P1 | FR-092-AC-4 |
| TC-1214 | A cell naming ix://acme/other/type/Thing yields Unresolved::ImportUnsupported("acme/other") and blocking IMPORT_UNSUPPORTED naming acme/other | Unit | P1 | FR-092-AC-5 |
| TC-1215 | In a two-document bundle where FR-006 refers by title to a legacy-form FR-005, the referring cell yields Unresolved::Stale and STALE_TYPE_TOKEN naming FR-005 with related at FR-005's ARTIFACT_NOT_LOWERED locus | Unit | P1 | FR-092-AC-6 |
| TC-1216 | An object: enumeration artifact named in a cell resolves to Enumeration with its type/ identity as typeRef, and the same title under object: entity resolves to Object | Unit | P1 | FR-092-AC-7 |
| TC-1217 | An artifact titled String yields one KERNEL_NAME_SHADOWED warning at its frontmatter at the resolve layer, a cell reading String resolves to KernelScalar, and a lift using no String cell is not blocked | Unit | P1 | FR-092-AC-8 |
| TC-1218 | Over 256 mutated tokens the resolver returns a Resolution and never panics, every Unresolved value maps to exactly one code, and ImportUnsupported(package) is the only string-carrying variant | Property | P1 | FR-092-AC-9, FR-092-CON-1 |
| TC-1219 | The FR-050 reader and agent_ix_semantic_ir::decide each return zero UNRESOLVED_TYPE_REF over every emitted fixture document, so no typeRef names an undeclared identity | Integration | P1 | FR-092-AC-10 |
| TC-1220 | The line-aligned snapshot-table and snapshot-fence bundle roots lift to byte-identical types[] and diagnostics, so fields_form influences no node byte | Snapshot | P0 | FR-093-AC-1, FR-093-CON-1 |
| TC-1221 | The lifted Snapshot record carries roles business:domain-object, business:entity, business:persistable, unknownPolicy reject, and seven fields in declaration order | Unit | P1 | FR-093-AC-2 |
| TC-1222 | The id UUID 1 identity row lowers to {1,1}, required, nullable false, defaultKind none, and the identity-field extension; parent Snapshot 0..1 lowers to {0,1} optional | Unit | P1 | FR-093-AC-3 |
| TC-1223 | versionNumber Integer 1 min: 1 emits one kind: alias type/SnapshotVersionNumber targeting type/Integer at the row, carrying one min constraint with operands.value 1, appliesTo the alias identity, and diagnosticCode agent-ix.docs-service.SNAPSHOT_VERSIONNUMBER_MIN under the shared rule; the field typeRef is the alias, the record constraints are [], and no unconstrained field mints an alias | Unit | P1 | FR-093-AC-4 |
| TC-1224 | maxLength: 64 emits {value: 64} with diagnosticCode agent-ix.docs-service.SNAPSHOT_CREATEDBY_MAXLENGTH on the alias type/SnapshotCreatedBy targeting type/String, a pattern /^[a-z]+$/ cell emits {regex, dialect: ecma-262}, an enumValues a or b cell emits {values: [a, b]}, and a two-keyword row yields one alias carrying both constraints | Unit | P1 | FR-093-AC-5 |
| TC-1225 | A min constraint on a String field raises the frontend's own blocking CONSTRAINT_NOT_APPLICABLE at the row with no document written, decide agrees on the same pair over a type-scoped subject and over an alias targeting it, and the two applicability tables agree over the full RULES.md (kind, keyword) cross product | Unit | P1 | FR-093-AC-6, FR-093-CON-4 |
| TC-1226 | A `JsonObject` field references `ix://filament/native/JsonObject` directly. The document admits without a package-local `JsonObject` definition or an `unconstrained-value` loss. The closed register covers every emitted loss. | Unit | P1 | FR-093-AC-7, FR-093-CON-3 |
| TC-1227 | The public lift preserves explicit required presence on a `0..*` Properties field and optional presence on a `1..*` Properties field without loss. Without explicit presence, `1..*` defaults to required and `0..*` or `*` defaults to optional with one `required-collection-presence` diagnostic at the field or operation parameter row. Invalid Presence cells and cells without a declared mapping block with the engine diagnostic. | Integration | P1 | FR-093-AC-8, FR-106-AC-5 |
| TC-1228 | The legacy free-column FR-006 emits no record and one non-blocking ARTIFACT_NOT_LOWERED naming legacy-form; a both-forms artifact emits a blocking one naming both-forms | Unit | P1 | FR-093-AC-9 |
| TC-1229 | Renaming every field to a random identifier changes only name, identity, diagnosticCode, and for a constrained field the alias identity, displayName, and appliesTo its typeRef names, never multiplicity, presence, nullable, an unconstrained typeRef, or an alias target, origin, or operands; no other value derives from a name or path | Property | P1 | FR-093-AC-10, FR-093-CON-2 |
| TC-1230 | Every emitted fixture document passes the FR-050 reader and decide with zero agent-ix.semantic-ir.* diagnostics | Integration | P1 | FR-093-AC-11 |
| TC-1231 | The FR-006 frontmatter entry {target: FR-005, type: references} lowers to one relationship references, traceability, composite false, target the SnapshotGroup identity, multiplicity {1,1}, origin at FR-006 line 1 column 1 | Unit | P1 | FR-094-AC-1 |
| TC-1232 | Under the fixture-domain and fixture-edges module roots, a contains edge under a domain and an aggregates edge under an aggregate_root lower to structural, composite true (inverse part_of); a composes edge under a value_object lowers to structural, composite false | Unit | P1 | FR-094-AC-2 |
| TC-1233 | A references edge lowers to traceability, composite false; an owns edge under an entity lowers to dependency, composite false | Unit | P1 | FR-094-AC-3 |
| TC-1234 | Under a test module whose entity allowed_links lists frobnicates while no edge_types declares it, a frobnicates edge raises UNKNOWN_EDGE_VERB at line 1 column 1, blocking, and no document is written | Unit | P1 | FR-094-AC-4 |
| TC-1235 | A references edge targeting Nonesuch raises UNRESOLVED_RELATIONSHIP_TARGET at line 1 column 1 naming Nonesuch, blocking; one targeting a legacy-form artifact raises the same code naming it | Unit | P1 | FR-094-AC-5 |
| TC-1236 | An entity carrying traces_to, implements, and depends_on edges lowers with zero relationships and zero diagnostics from them; adding one references edge yields exactly one relationship; no body list is read | Unit | P1 | FR-094-AC-6, FR-094-CON-1 |
| TC-1237 | Two frontmatter entries with the same (verb, target) yield one relationship; two entries with the same target and different allowed verbs yield two relationships with distinct identities | Unit | P1 | FR-094-AC-7 |
| TC-1238 | The parent Snapshot 0..1 row appears as a field, not a relationship; relationships[] carries no parent relationship, and the remaining node carries the target and multiplicity the #34 hand fixture independently verified | Snapshot | P1 | FR-094-AC-8 |
| TC-1239 | The immutable ocl fence lowers to one clause with language ocl, clauseId immutable, text byte-identical to clause_text, the engine's sourceSpan, and origin at the span start | Unit | P1 | FR-094-AC-9 |
| TC-1240 | A clause whose text carries leading whitespace, trailing newlines, and a tab reaches the IR byte-identical to the engine's clause_text | Unit | P1 | FR-094-AC-10, FR-094-CON-3 |
| TC-1241 | The operations fixture lowers each OperationDecl with params as fields under <Name>/<operation>/<param> and no param/ identity, returns nullable false, pre and post as clauseId lists, and no second clause node | Unit | P1 | FR-094-AC-11 |
| TC-1242 | An operation whose Returns: names an unresolved token raises the FR-092 diagnostic at the Returns: line | Unit | P1 | FR-094-AC-12 |
| TC-1243 | Every relationship, operation, parameter, and clause identity on the fixture matches the FR-095 slot grammar under the shared rule (a clause under <Name>/<clauseId>, a parameter under <Name>/<operation>/<param>), asserted by regex over every emitted node | Property | P1 | FR-094-AC-13 |
| TC-1244 | Renaming a verb's target changes only target and the relationship identity, never category or composite; renaming the registry inverse from part_of flips composite with no code change | Property | P1 | FR-094-AC-14, FR-094-CON-2 |
| TC-1245 | Every emitted fixture document passes the FR-050 reader and decide with zero UNRESOLVED_RELATIONSHIP_TARGET, UNKNOWN_EDGE_CATEGORY, COMPOSITE_CYCLE, DANGLING_CLAUSE_REF, or MISSING_SOURCE_SPAN | Integration | P1 | FR-094-AC-15 |
| TC-1246 | The snapshot-table fixture lifts with source.identity ix://agent-ix/docs-service/spec, source.dialect spec-bundle as the only stamped value, and package.identity agent-ix/docs-service | Unit | P0 | FR-095-AC-1, FR-095-CON-3 |
| TC-1247 | A spec.md with version: 2.1.0 yields source.version and package.version 2.1.0; one without yields 0.0.0 | Unit | P1 | FR-095-AC-2 |
| TC-1248 | The emitted source block omits digest, including when one loaded document changes by one byte | Unit | P1 | FR-095-AC-3 |
| TC-1249 | The emitted package block omits manifestDigest and lockDigest for one or multiple loaded modules | Unit | P1 | FR-095-AC-4 |
| TC-1250 | mappingVersions is [1.0.0] for the fixture-domain module, profileVersions is [], and occurrences and top-level extensions are [] | Unit | P1 | FR-095-AC-5 |
| TC-1251 | Every identity in the emitted business fixture document matches the closed slot grammar (type, field, operation, clause, state, transition and step nested under their owner; variant, relationship, constraint under their NodeKind segment) and semanticIdentity, a parameter appears under <Name>/<operation>/<param> and an enumeration member under variant/, and no identity occupies a param/, clause/, state/, transition/ or step/ slot, asserted by regex over every node | Property | P1 | FR-095-AC-6 |
| TC-1252 | slug("Snap Shot") is Snap-Shot, slug("A__B--C") is A-B-C, slug("versionNumber") is versionNumber, slug("--") and slug("_") are Unsluggable (no part is dropped), and an enumeration value reading _ raises UNSLUGGABLE_NAME at its locus, blocking; an artifact id is verbatim, so type_identity("AR_001") is AR_001 and state_identity("SM_001", "placed") is SM_001/placed, while an id carrying a character no segment admits is Unsluggable; a "---" title fails earlier as UNNAMEABLE_ARTIFACT | Unit | P1 | FR-095-AC-7 |
| TC-1253 | Lifting one checkout twice from two working directories and two HOME values yields documents byte-identical to each other and to the committed golden | Snapshot | P0 | FR-095-AC-8, FR-095-CON-1 |
| TC-1255 | A pattern scan over the document finds no absolute path, ISO 8601 timestamp, hostname, or username, including when invoked with an absolute BUNDLE= path | Unit | P1 | FR-095-AC-10 |
| TC-1256 | Swapping caller module-root order leaves the source and package blocks unchanged, with no digest members | Property | P1 | FR-095-AC-11 |
| TC-1257 | grep of src/ finds no git2, no Command::new("git"), no std::env::var, no env!, and no option_env!; planting env!("CARGO_PKG_VERSION") in envelope.rs fails the gate | Static | P1 | FR-095-AC-12, FR-095-CON-2 |
| TC-1258 | The emitted envelope of every positive fixture passes agent_ix_semantic_ir::decide at lift time with zero INVALID_IR diagnostics | Unit | P1 | FR-095-AC-13 |
| TC-1259 | Every Code variant, DUPLICATE_IDENTITY included, serialises to a code matching the published pattern and, instantiated with and without a locus, validates as a diagnostic against common.schema.json | Property | P1 | FR-096-AC-1 |
| TC-1260 | The severity and blocking table holds variant by variant as a function of Code alone plus the engine severity and the ARTIFACT_NOT_LOWERED reason, including the six error-blocking codes named by FR-096-AC-2 (DUPLICATE_IDENTITY among them) and KERNEL_NAME_SHADOWED | Unit | P0 | FR-096-AC-2, FR-096-CON-1 |
| TC-1261 | grep of src/ finds no string literal beginning agent-ix.extraction-frontend., agent-ix.compiler., or agent-ix.semantic-ir.; the enum's Display is the only spelling; a planted literal in lower.rs fails the gate | Static | P1 | FR-096-AC-3 |
| TC-1262 | The legacy fixture yields one warning ENGINE_DIAGNOSTIC whose message begins semantic.legacy-properties-form (reason: ...) followed by the engine message, whose causes is empty, and whose locus is line 17 column 1 | Unit | P1 | FR-096-AC-4 |
| TC-1263 | An engine advisory maps to info, non-blocking; an engine error maps to error, blocking; the wire code of each is agent-ix.extraction-frontend.ENGINE_DIAGNOSTIC | Unit | P1 | FR-096-AC-5 |
| TC-1264 | A Type cell Sting at row 14 yields UNRESOLVED_TYPE_TOKEN with locus path, startLine 14, startColumn 3 and sourceIdentity ix://agent-ix/docs-service/spec | Unit | P0 | FR-096-AC-6 |
| TC-1265 | A refused module yields MODULE_REFUSED with locus at the manifest, line 1, column 1 | Unit | P1 | FR-096-AC-7 |
| TC-1266 | sort_diagnostics yields the same order for a list and its reverse, and across two LC_ALL settings, with every locus-free diagnostic first | Property | P1 | FR-096-AC-8 |
| TC-1267 | The negatives/DUPLICATE_TYPE_NAME fixture, re-authored as two documents both titled Status under distinct ids, lifted twice produces diagnostic bytes identical to each other and to its committed expected/diagnostics.json | Snapshot | P1 | FR-096-AC-9, FR-096-CON-3 |
| TC-1268 | A blocking lift leaves a fresh --out absent and a pre-existing --out byte-unchanged and exits 1; a warning-only lift writes the file and exits 0 | E2E | P0 | FR-096-AC-10 |
| TC-1269 | A 4000-character type token appears in no message longer than 120 characters | Unit | P1 | FR-096-AC-11 |
| TC-1270 | A pattern scan over every diagnostic emitted across the fixture corpus finds no absolute path, timestamp, hostname, or duration | Property | P1 | FR-096-AC-12 |
| TC-1271 | extraction-frontend-diagnostics.md lists every code (27, DUPLICATE_IDENTITY included) with severity, blocking, and owner, and regenerating it from the enum reproduces the committed file byte for byte | Snapshot | P1 | FR-096-AC-13 |
| TC-1272 | The set of fixtures/negatives/<CODE>/ directories FR-098 lists equals the set of Code variants, negatives/DUPLICATE_IDENTITY included, so every registry code has one fixture or one named constructing test | Static | P1 | FR-096-AC-14 |
| TC-1273 | Cargo.toml names agent-ix-semantic-ir under [dependencies] with path = "../semantic-ir" and no jsonschema; agent-ix-semantic-ir appears on that one manifest line only; cargo tree lists no direct jsonschema edge, lists agent-ix-semantic-ir as a direct edge, and every jsonschema line sits under quire-rs | Static | P0 | FR-097-AC-1, FR-097-CON-1 |
| TC-1274 | A fault-injected document missing unknownPolicy on one type yields exactly one blocking INVALID_IR naming that type's instance pointer, and no document is written | Unit | P1 | FR-097-AC-2 |
| TC-1275 | The bytes written for snapshot-table equal decide({"ir": doc}).normalized and the committed expected/semantic-ir.json; parsing them and calling normalized again reproduces them | Snapshot | P1 | FR-097-AC-3 |
| TC-1276 | Every node list in the written document is sorted by identity under code-point order and equals the code-point sort computed in node under LC_ALL en_US.UTF-8 and de_DE.UTF-8; an Intl.Collator disagrees on at least one emitted list, which is why it is not the reference | Property | P1 | FR-097-AC-4 |
| TC-1277 | node -e importing src/compiler/ir/normalize.mjs and applying FR-050 normalizeIr to every emitted fixture document returns the emitted bytes unchanged | Integration | P1 | FR-097-AC-5 |
| TC-1279 | Two consecutive lifts of the snapshot-table fixture produce documents and sidecars byte-identical to each other and to the committed expected/ goldens | Snapshot | P0 | FR-097-AC-7 |
| TC-1280 | A lift run with a different CARGO_TARGET_DIR, working directory, HOME, and LC_ALL produces the same bytes as TC-1279 and as the committed golden | Snapshot | P0 | FR-097-AC-8 |
| TC-1281 | A blocking lift leaves a pre-existing document byte-unchanged, writes the diagnostics sidecar, and leaves no other new file in the output directory | E2E | P0 | FR-097-AC-9, FR-091-AC-13 |
| TC-1282 | A lift into a directory that does not exist refuses with OUTPUT_UNWRITABLE naming the path and exits 2 | E2E | P1 | FR-097-AC-10, FR-091-AC-13 |
| TC-1283 | node src/compiler/cli.mjs inspect --ir reports zero diagnostics for every emitted fixture document, and the test fails naming node when it is absent | Integration | P1 | FR-097-AC-11 |
| TC-1284 | decide returns success with zero diagnostics for every emitted positive fixture, asserted from the lift's own verdict and again by the test calling decide on the written bytes | Integration | P1 | FR-097-AC-12 |
| TC-1286 | Regenerating every fixture whose root holds a spec/spec.md into a scratch directory reproduces each committed expected/ file byte for byte and equals decide normalized; a one-byte golden change fails naming the fixture and offset | Snapshot | P0 | FR-098-AC-2, FR-091-AC-13 |
| TC-1287 | The business golden carries record, enum, scalar, and alias definitions, one enum with at least two variants, one operation with params and a returns, one ocl clause, and one structural and one dependency relationship | Unit | P1 | FR-098-AC-3 |
| TC-1288 | Every FR-096 code, DUPLICATE_IDENTITY included, is emitted by its negatives/<CODE>/ bundle or the test constructed.json names, at the golden's recorded line and column or with no locus, as exactly its code as the first blocking diagnostic in FR-096 order (DUPLICATE_TYPE_NAME from two documents both titled Status; DUPLICATE_IDENTITY from NoteRevision beside Note.revision) | Snapshot | P1 | FR-098-AC-4, FR-091-AC-13 |
| TC-1289 | After lifting a committed copy of each fixture bundle, git status --porcelain is empty and every file hash under the bundle and module roots is unchanged, for a clean lift and for a blocking lift | E2E | P0 | FR-098-AC-5 |
| TC-1290 | cases.json carries records-and-scalars with both source trees and both typespec and spec-bundle non-null, and spec-bundle null with a reason naming scalar for each of the three existing cases; the parity test finds exactly one two-dialect case and compares it; the projection materialises absent relationships, operations, and clauses as [] | Integration | P1 | FR-098-AC-6 |
| TC-1291 | For records-and-scalars, normalized of the projected spec-bundle lift equals normalized of the projected node cli.mjs compile output byte for byte, every identity, the type/NoteRevision alias, and every diagnosticCode included, and the test fails naming node when it is absent | Integration | P0 | FR-098-AC-7 |
| TC-1292 | The generic CLI over the lifted snapshot-table document exits zero with only the non-blocking clauses advisory for --target rust (writing src/lib.rs) and for --target typescript, and the rust-serde backend run through its own writer by the harness rust-generate verb exits zero with zero diagnostics | Integration | P0 | FR-098-AC-8 |
| TC-1293 | A Snapshot payload validates against the test-derived schema, versionNumber 0 fails at versionNumber, and the helper is not reachable from the crate's public surface | Unit | P0 | FR-098-AC-9 |
| TC-1295 | lift over snapshot-table exits 0 and writes the document and .diagnostics.json; with --diagnostics d.json it writes that in its place with the same document bytes | E2E | P0 | FR-099-AC-1, FR-091-AC-13 |
| TC-1296 | lift over negatives/UNRESOLVED_TYPE_TOKEN exits 1 writing only the diagnostics sidecar; lift without --module, under negatives/MODULE_WITHOUT_SEMANTIC_BLOCK, and with --out under the bundle root each exit 2 writing nothing | E2E | P1 | FR-099-AC-2, FR-091-AC-13 |
| TC-1297 | inspect --ir over a lifted document prints one line per type in types order and exits 0; over a document missing contractVersion it prints INVALID_IR naming the reader's SCHEMA_VIOLATION at /ir ("a required member contractVersion is absent") and exits 1 | E2E | P1 | FR-099-AC-3 |
| TC-1300 | Two lifts of snapshot-table, within one run and across two runs, produce IR and diagnostic bytes identical to each other, to the committed expected/ goldens, and to decide normalized | Snapshot | P0 | NFR-031-AC-1, FR-145-AC-7 |
| TC-1301 | A lift with the working directory changed, HOME at an empty directory, and TZ, LANG, LC_ALL, and CARGO_TARGET_DIR varied produces bytes identical to the committed golden | Snapshot | P0 | NFR-031-AC-2, FR-145-AC-7 |
| TC-1302 | The line-aligned snapshot-table and snapshot-fence bundle roots lift to identical types[] and diagnostics bytes | Snapshot | P0 | NFR-031-AC-3 |
| TC-1303 | The crate enumerates no directory itself: every document and module arrives through load_repo and load_module_set, whose results are path-sorted (quire-rs walk.rs, TC-473), so enumeration order cannot reach the output | Static | P1 | NFR-031-AC-4 |
| TC-1304 | No module under src/ references SystemTime, Instant, std::env, env!, option_env!, a hostname API, an RNG, std::net, or Command; std::fs only in write.rs (reads: manifest.yaml per module root, the golden walk, inspect --ir; writes: the atomic outputs), every other module std::fs-free; the gate fails on a planted std::env::var in lower.rs | Static | P0 | NFR-031-AC-5 |
| TC-1305 | For each of the five limits.json limits, a bundle one past it yields exactly one blocking LIMIT_* diagnostic at the offending document within 512 MiB and 30 s, naming the file's value | Unit | P0 | NFR-031-AC-6 |
| TC-1306 | The offline locked normal dependency tree contains the extraction crate and no package named in the SOCKET_CRATES audit list | Test | P1 | NFR-031-AC-7 |
| TC-1307 | The HashMap audit over src/ reports zero hits with an empty exemption list, fails on a planted HashMap in lower.rs, and every map whose iteration order reaches the output is a BTreeMap or IndexMap | Static | P1 | NFR-031-AC-8 |
| TC-1308 | The crate root carries #![forbid(unsafe_code)] and a compile_fail doctest proves an injected unsafe block does not build | Compile | P0 | NFR-031-AC-9 |
| TC-1309 | Over 256 bundle trees generated by the crate's proptest bundle-tree strategy the frontend returns a result or a diagnostic and never panics | Fuzz | P0 | NFR-031-AC-10 |
| TC-1311 | Cargo metadata shows no reverse edge from the reader or adapter to the extraction frontend. The frontend declares and resolves the reader as its sole production path edge and semantic schema as its sole dev path edge. | Unit | P1 | NFR-032-AC-2 |
| TC-1314 | After the full crate suite runs, git status --porcelain is empty in this repository's fixture directories | E2E | P0 | NFR-032-AC-5 |
| TC-1320 | The crate manifest declares rust-version 1.98.1, license AGPL-3.0-or-later, publish = false, edition 2021; the workspace rust-version is not inherited. The base-to-current Cargo.lock comparison passes when no member manifest moves its quire-rs revision. When one does, every member moves to the same revision, the lock resolves it, and only resolver consequences move with it: duplicate-source removal, dependency-name de-versioning and new entries the moved pin reaches through its new dependencies. A workspace member the same change adds brings its own entry and the edges to it that member manifests declare; an entry for an undeclared package still fails. Controls over synthetic manifests and locks: no move, a lock change without a move, a new user of the same revision and a complete move pass; members on two revisions, a lock left on the old revision, an unrelated shared entry moved, a surviving duplicate changed, a new entry the pin does not reach and a dropped edge to a new entry fail, each for its own reason. | Static | P1 | NFR-033-AC-1 |
| TC-1323 | make extraction-frontend-deny passes with zero errors against a deny.toml whose allowlist is exactly the permitted set, with quire-rs AGPL-3.0-or-later admitted by an explicit entry | Static | P1 | NFR-033-AC-4 |
| TC-1324 | make extraction-frontend-audit reports zero advisories against the locked graph | Static | P1 | NFR-033-AC-5 |
| TC-1325 | The crate ships a LICENSE file carrying AGPL-3.0-or-later | Static | P1 | NFR-033-AC-6 |
| TC-1326 | cargo clippy --no-deps --all-targets --locked -- -D warnings and cargo fmt --check both pass | Static | P1 | NFR-033-AC-7 |
| TC-1327 | Every requirement test has a tc_NNNN_ name and traces the matching local test cases and a local acceptance criterion or constraint. The local test cases are registered in this matrix. Trace attributes can carry several references, including supplemental FSpec references. | Static | P1 | NFR-033-AC-8 |
| TC-1329 | cargo build --locked --offline succeeds from a warm cache, so every dependency resolves without a network | Integration | P1 | NFR-033-AC-10 |
| TC-1330 | grep of src/ finds load_repo and load_module_set only in bundle.rs and std::fs only in write.rs; resolve.rs classifies from the engine target, reason, index, object, pass-one outcomes, and scalar table alone; the binary reads no environment | Static | P1 | FR-091-CON-2, FR-092-CON-2, FR-099-CON-3 |
| TC-1331 | A bundle holding two documents with id: FR-006 refuses with DUPLICATE_ARTIFACT_ID at the second path naming both; an engine diagnostic injected with line: 0 reaches the array with no locus and the path in related, validating against the schema | Unit | P1 | FR-091-AC-11 |
| TC-1332 | A one-pass implementation is refuted: with pass one stubbed to report every artifact as lowered, TC-1215 fails; with the real pass one it passes | Unit | P1 | FR-092-AC-11 |
| TC-1333 | The business enumeration artifact lowers to one kind: enum with one variant per ## Values row named verbatim at variant/<Name>-<value> with origin at the row line column 3; no ## Values emits blocking ARTIFACT_NOT_LOWERED; every kind: alias in a fixture document is a constrained field's alias at type/<slug(DisplayName)><Field> with displayName <DisplayName> plus the verbatim field name capitalised, targeting a non-alias, named by exactly that field's typeRef, carrying a constraint | Unit | P1 | FR-093-AC-12 |
| TC-1334 | Two documents both titled Status under distinct ids (the re-authored negatives/DUPLICATE_TYPE_NAME fixture) raise DUPLICATE_TYPE_NAME at the second path naming both, while Status and status raise nothing here; a row reading min: 1, min: 2 raises DUPLICATE_CONSTRAINT at that row; fields versionNumber and version_number each carrying min yield the distinct codes VERSIONNUMBER_MIN and VERSION_NUMBER_MIN and raise nothing; fields created_at and created__at on one record mint two identities and raise nothing, a field row _tmp raises UNSLUGGABLE_NAME at that row and its artifact lifts to no definition, and enumeration rows a b and a_b raise UNSLUGGABLE_NAME at the second row; two distinct artifact ids FR_001 and FR__001 mint two distinct type identities and raise nothing, because an id is its identity segment verbatim | Unit | P1 | FR-093-AC-13 |
| TC-1335 | A domain artifact with no ## Properties (fields.state not_applicable) lowers to a record with fields: [] that the reader accepts; an extraction with availability.fields.lossy true yields one DECLARED_LOSS naming lossy-extraction | Unit | P1 | FR-093-AC-14 |
| TC-1336 | grep of src/ finds no serde_json::to_string, to_vec, or to_writer and no serializer other than agent_ix_semantic_ir::normalize::normalized, and every write of the document is dominated by a decide call with a success verdict | Static | P1 | FR-097-CON-2, FR-097-CON-3 |
| TC-1337 | The json-schema target accepts the lifted snapshot-table document, exits zero, writes `Snapshot.json`, and records a success manifest (issue #36 AC-5, delivered by #85) | Integration | P0 | FR-100-AC-2 |
| TC-1338 | The payload-schema helper lives under crates/extraction-frontend/tests/ only, is exported by no module under src/, and is unreachable from the lift and inspect commands, asserted by grep over src/ and the public surface | Static | P1 | FR-098-CON-3 |
| TC-1339 | lift --out o.json --diagnostics o.json refuses with OUTPUT_UNWRITABLE naming both colliding options, exit 2, and write nothing | E2E | P1 | FR-097-AC-16 |
| TC-1340 | A lift with --out under the bundle root, and one with --out under a module root, each refuse with OUTPUT_UNWRITABLE naming the path before any document is loaded and write nothing | E2E | P0 | FR-097-AC-13 |
| TC-1341 | A warning-only lift with no --diagnostics option writes the document and .diagnostics.json, and those two are the only new files in the output directory | E2E | P1 | FR-097-AC-14, FR-091-AC-13 |
| TC-1342 | The negatives/INVALID_IR bundle whose frontmatter declares A contains B and B contains A refuses at lift time with INVALID_IR carrying the reader's COMPOSITE_CYCLE in causes[0] and writes no document | Integration | P1 | FR-097-AC-15 |
| TC-1343 | The set of directories under fixtures/, fixtures/negatives/, and fixtures/modules/ equals the FR-098 inventory (negatives/DUPLICATE_IDENTITY added, identity-cases/identity-cases.json), and every constructed.json names a test function that exists under crates/extraction-frontend/tests/ | Static | P1 | FR-098-AC-11 |
| TC-1344 | parity::project applied to the snapshot-table golden yields types as its only member, no origin or extensions at any depth, every identity beginning ix://shared/, and is idempotent when applied twice | Property | P1 | FR-098-AC-12 |
| TC-1345 | An engine diagnostic injected with line: Some(0) serialises with no locus, with the document path in its message, and validates against common.schema.json | Unit | P1 | FR-096-AC-15 |
| TC-1346 | A reader diagnostic returned by decide at lift time appears as exactly one INVALID_IR with no locus, the reader's code and instance pointer in the message, and the reader's diagnostic in causes[0], and under no other code | Unit | P1 | FR-096-AC-16, FR-096-CON-2 |
| TC-1347 | Two records titled Status and status, each carrying a field id with min, mint distinct type/Status and type/status with distinct field/Status-* and field/status-* sets and two constraints sharing the one code STATUS_ID_MIN, and a bundle holding both lifts with zero diagnostics about them; an artifact whose displayName is a kernel scalar the bundle uses is refused with DUPLICATE_TYPE_NAME before any identity is minted (contract case (a), FR-093-AC-13) | Unit | P1 | FR-095-AC-14, FR-093-AC-13 |
| TC-1349 | extraction-frontend-deny exits non-zero when a crate with a licence outside the deny.toml allow list is planted in a scratch manifest, extraction-frontend-audit (--deny yanked) exits non-zero when a yanked version is planted, and each exits zero on the committed one | Static | P1 | FR-099-AC-6 |
| TC-1350 | cargo check -p agent-ix-extraction-frontend --locked --offline exits zero, so a --workspace build still compiles the crate and make rust-build and rust-test are not broken by it (CR-036-1) | Integration | P1 | NFR-033-AC-11 |
| TC-1373 | A required `0..*` field and an optional `1..*` field compile to a `2.0.0` document both readers accept; through the rendered JSON Schema a present empty collection is admitted and an absent required member refused, and the optional field admits absence and refuses a present empty list | Unit | P0 | FR-106-AC-1, FR-106-CON-1 |
| TC-1374 | An optional `1..*` field admits an absent member and refuses a present empty collection | Unit | P0 | FR-106-AC-2, FR-106-CON-1 |
| TC-1375 | Two fields differing only in `presence` produce distinct IR `Field` declarations and distinct generated declarations | Integration | P0 | FR-106-AC-3 |
| TC-1377 | A source field with no authored presence yields a named loss naming the field and its locus | Integration | P1 | FR-106-AC-5 |
| TC-1378 | Changing only one of `presence`, `nullable`, or default kind changes only that member of the emitted `Field`, and none is derived from another | Unit | P1 | FR-106-AC-6, FR-106-CON-2 |
| TC-1351 | The negatives/DUPLICATE_IDENTITY bundle, an artifact NoteRevision beside a record Note with a constrained field revision (contract case (c): distinct names, distinct slugs, one identity), is refused at the later path with DUPLICATE_IDENTITY naming both type/NoteRevision identities and carrying the earlier locus in related, blocking, and no document is written | Snapshot | P1 | FR-095-AC-14 |
| TC-1352 | A Rust test in crates/extraction-frontend/tests/ asserts every row of crates/extraction-frontend/fixtures/identity-cases/identity-cases.json (identity, alias, diagnosticCode, and refusal rows, including Snap Shot, Config_Version, created_at, minLength, package core.data, and the part _ refusing as UNSLUGGABLE_NAME, with every owner part id-shaped because only a name part is slugged) against identity.rs, and a planted row the crate fails turns the test red naming identity.rs | Unit | P0 | FR-095-AC-16 |
| TC-1353 | The shared Rust minter matches the published identity table for ordinary field and value-type constraints and produces the two distinct expected identities for the A-b/min and A/b/min paths. | Unit | P0 | FR-095-AC-16, FR-095-AC-18 |
| TC-1354 | The alias row Note, created_at of identity-cases/identity-cases.json asserts identity `ix://agent-ix/docs-service/NoteCreated-at` and display name `NoteCreated_at` through the shared Rust minter. | Unit | P1 | FR-095-AC-16 |
| TC-1355 | admitIr admits a document whose three kind: scalar definitions each carry the ext/kernel-scalar extension with success and zero diagnostics, and reports two ext/doc extensions on one field as exactly one DUPLICATE_IDENTITY at /ir/types/N/fields/M/extensions/1/identity with nothing at any type's extensions pointer (CR-088-1) | Unit | P0 | FR-068-AC-25 |
| TC-1356 | generate --target typescript over the lifted snapshot-table IR exits zero with zero diagnostics and a non-empty file set, so the TypeScript half of TC-1292 unblocks (CR-088-1) | Integration | P0 | FR-068-AC-26 |
| TC-1357 | A scalar: uuid definition deriving UUID, and date, datetime, and duration definitions deriving Date, DateTime, and Duration, each generate with zero diagnostics, no newtype, and every typeRef rendered as crate::support::<Support> (CR-090-1) | Unit | P0 | FR-055-AC-15 |
| TC-1358 | A scalar: string definition deriving Uuid, and a record deriving Date, each raise one NAME_COLLISION naming the reserved identity and the definition's identity and write no file (CR-090-1) | Unit | P1 | FR-055-AC-16 |
| TC-1359 | Withdrawn (the branch register was deleted with FR-062-AC-15) | Analysis | P1 | FR-062-AC-15 |
| TC-1388 | A rust target request over an accepted IR document returns state success with a non-empty file set, src/lib.rs among the paths, and zero blocking diagnostics | Unit | P0 | FR-130-AC-1 |
| TC-1389 | The manifest a rust target request returns names the Rust backend's own identity and no TypeScript identity | Unit | P0 | FR-130-AC-2 |
| TC-1390 | Generating one document through the seam and through generateRust yields the same path set and a byte-identical digest at every path | Integration | P0 | FR-130-AC-3, FR-130-CON-1 |
| TC-1392 | A target with no implementation returns state unavailable, zero files, and BACKEND_NOT_IMPLEMENTED naming the owning issue | Unit | P1 | FR-130-AC-5 |
| TC-1393 | A rust request whose IR declares contract version 1.0.0 returns state invalid with an UNKNOWN_CONTRACT_VERSION diagnostic naming 1.0.0, and the backend declares 2.0.0 alone | Unit | P1 | FR-130-AC-6, FR-130-CON-3 |
| TC-1394 | A rust request with no injected host returns state invalid with at least one diagnostic and zero files | Unit | P1 | FR-130-AC-7 |
| TC-1395 | The registered rust backend module imports no file-system module, and the seam's rust entry resolves to it as implemented | Unit | P1 | FR-130-AC-8, FR-130-CON-2 |
| TC-1396 | make test-rust names rust and extraction-frontend-test; make rust names check, build, clippy, test and conformance; make test-node names neither rust nor cargo | Unit | P0 | NFR-038-AC-1, NFR-038-AC-5 |
| TC-1397 | Every workflow declares workflow_dispatch and no push, pull_request or schedule trigger | Unit | P0 | NFR-038-AC-2, FR-150-AC-5 |
| TC-1398 | The Rust lane's matrix names ubuntu-latest and macos-latest with fail-fast false, so a single-platform defect reports rather than cancelling its sibling | Unit | P0 | NFR-038-AC-3 |
| TC-1399 | rust-clippy runs --workspace --no-deps with -D warnings, so every member is linted and no dependency's lints are reported | Unit | P0 | NFR-038-AC-4 |
| TC-1400 | Both platforms upload their generated crates and an empty upload is an error, so the cross-platform comparison has evidence to run over | Unit | P1 | NFR-038-AC-6 |
| TC-1401 | The toolchain check exits non-zero naming the toolchain it could not run, and every Rust gate depends on it | Unit | P1 | NFR-038-AC-7 |
| TC-1403 | A producer exiting non-zero with no diagnostic, and one exiting zero with no document, each yield exactly FRONTEND_CONTRACT_VIOLATION; a producer refusing with a reason has its own diagnostics forwarded unchanged | Unit | P0 | FR-131-AC-4, FR-131-AC-5 |
| TC-1404 | The spec-bundle dialect is registered implemented and the seam routes a request for it to the frontend | Unit | P0 | FR-131-AC-1 |
| TC-1405 | A request whose producer returns a document yields that document, its diagnostics, and exactly one producer call carrying what the request named | Unit | P0 | FR-131-AC-2 |
| TC-1406 | A request naming no bundle root is refused with INVALID_REQUEST and the producer is never called | Unit | P1 | FR-131-AC-3 |
| TC-1407 | A dialect registered unimplemented is refused with FRONTEND_NOT_IMPLEMENTED naming its owner, over a synthetic registration rather than whichever dialect is unbuilt today | Unit | P1 | FR-131-AC-6 |
| TC-1408 | No module under src/compiler/frontend/ imports a process-starting built-in, and extraction.mjs is unreachable from the frontend seam | Unit | P0 | FR-131-AC-7, FR-131-CON-1, FR-131-CON-2 |
| TC-1409 | A request supplying no producer raises rather than returning a diagnostic | Unit | P1 | FR-131-AC-8 |
| TC-1586 | One markdown bundle lifted by the extraction producer generates files in every declared target, and all five targets receive the same normalized IR bytes from that single lift | Integration | P0 | FR-131-AC-9 |
| TC-1414 | Withdrawn (retired in PLAT-2337): The Python reader answers every corpus case, the slot's unmet count reaches zero, and its code set equals the published registry in both directions | Integration | P0 | FR-132-AC-1, FR-132-AC-2 |
| TC-1415 | Withdrawn (retired in PLAT-2337): UNRESOLVED_TYPE_REF and COMPOSITE_CYCLE are each emitted by at least one case, and the reader's normalized form agrees with the Rust and TypeScript adapters or the disagreement is a recorded finding | Integration | P0 | FR-132-AC-3, FR-132-AC-4 |
| TC-1416 | Withdrawn (retired in PLAT-2337): An undecidable document yields an undecided verdict counted as neither pass nor failure; with the reader absent the slot reports unavailable naming its issue and no case passes | Unit | P1 | FR-132-AC-5, FR-132-AC-7, FR-132-CON-3 |
| TC-1417 | Withdrawn (retired in PLAT-2337): The Python reader imports no module of the generated Python package and shares no code with the TypeScript or Rust readers | Unit | P1 | FR-132-AC-6, FR-132-CON-1 |
| TC-1418 | The Rust kernel crate generates from the kernel IR with zero blocking diagnostics, and both the reserved identifier and the minted construct are present naming different types | Integration | P0 | FR-133-AC-1, FR-133-AC-2 |
| TC-1419 | Every typeRef to the minted construct renders the resolved identifier and none renders the reserved one; every affected semantic identity is byte-unchanged | Unit | P0 | FR-133-AC-3, FR-133-AC-7, FR-133-CON-1 |
| TC-1420 | A pair the rule does not cover still raises NAME_COLLISION naming both identities and writes no file | Unit | P1 | FR-133-AC-4 |
| TC-1421 | Over arbitrary minted and reserved names, no two distinct constructs share one generated identifier, and the register carries the resolution bound to a case | Property | P1 | FR-133-AC-5, FR-133-AC-6, FR-133-CON-2 |
| TC-1422 | Every compiler, bundle and canary archive carries verifiable provenance. Independent stages with equal recorded inputs yield byte-identical final archives. Each swapped archive refuses use | Integration | P0 | NFR-040-AC-1, NFR-040-AC-3, NFR-040-M-1, NFR-040-M-3, FR-158-AC-5 |
| TC-1423 | The IR 2.0.0 corpus accounts for every registered comparison and identifies the extracted candidate executable, which is the one in the candidate bundle, for each compiler adapter. A checkout executable or an unavailable required adapter fails qualification | Integration | P0 | NFR-040-AC-2, NFR-040-M-2, FR-158-AC-4, FR-158-CON-3 |
| TC-1424 | Successful and failed candidate checks both restore the original retained baseline, and a failed restore is recorded separately. Both archives remain retrievable after withdrawal. The rehearsal performs only local operations | Integration | P0 | NFR-040-AC-4, NFR-040-AC-5, NFR-040-M-4, NFR-040-M-5, FR-158-AC-6, FR-158-CON-1, FR-158-CON-2 |
| TC-1425 | Each independent consumer installs its native archive and exercises one admission and one refusal through the installed API | Integration | P0 | NFR-040-AC-6, FR-158-AC-3 |
| TC-1426 | Every known producer and consumer carries a disposition and an owner; every P0 compatibility finding is resolved and each accepted lower finding names an owner and an expiry condition | Manual | P0 | FR-135-AC-1, FR-135-AC-2 |
| TC-1427 | The candidate schema set and locks are published before the decision, and the compatibility window names each retained legacy representation exactly | Manual | P0 | FR-135-AC-3, FR-135-AC-4, FR-135-CON-2 |
| TC-1428 | Changing a published schema byte within the frozen major is detected and refused | Unit | P0 | FR-135-AC-5, FR-135-CON-1 |
| TC-1429 | The recorded decision names a human and its conditions, no artifact treats silence as approval, and the rollback is rehearsed rather than described | Manual | P1 | FR-135-AC-6, FR-135-AC-7, FR-135-CON-3 |
| TC-1430 | Every known consumer is migrated, deferred with a named owner, or proven retired, and a census re-measured before a removal agrees with the plan or stops it | Manual | P0 | FR-134-AC-1, FR-134-AC-2 |
| TC-1431 | No persisted payload is readable only by removed code over the retained corpus, and a boundary with a remaining reader keeps its legacy representation | Integration | P0 | FR-134-AC-3, FR-134-AC-4, FR-134-CON-1, FR-134-CON-2 |
| TC-1432 | Reverting any single removal restores that boundary without reverting another | Manual | P1 | FR-134-AC-5, FR-134-CON-3 |
| TC-1433 | Each consumer the re-measured census names reads the generated contract and no longer reads the legacy one, or is recorded as retired with its evidence, and the records name the retired and retained boundaries | Integration | P0 | FR-134-AC-6, FR-134-AC-7 |
| TC-1530 | Both Python targets are registered implemented and select a backend naming ix://agent-ix/filament-core-data/backend/python | Unit | P0 | FR-136-AC-1 |
| TC-1531 | A python-pydantic-v2 request over an accepted IR document returns state success with a non-empty file set, __init__.py among the paths, and zero blocking diagnostics | Integration | P0 | FR-136-AC-2 |
| TC-1532 | A python-dataclass request over the same document returns state success under the pydantic_v2_dataclass profile | Integration | P0 | FR-136-AC-3 |
| TC-1533 | A Python request with no injected producer returns state unavailable with BACKEND_CONTRACT_VIOLATION and zero files, rather than an empty package | Unit | P0 | FR-136-AC-4 |
| TC-1534 | A producer that exits non-zero returns state invalid with BACKEND_CONTRACT_VIOLATION naming the profile, and zero files | Unit | P0 | FR-136-AC-5 |
| TC-1535 | The documents handed to the producer are the json-schema target's own documents under its own names, and exclude its index.json manifest | Unit | P0 | FR-136-AC-6, FR-136-CON-3 |
| TC-1536 | The registered Python backend module imports no file-system and no child-process module | Unit | P1 | FR-136-AC-7, FR-136-CON-2 |
| TC-1538 | A generated Rust crate declares TypeMeta, FieldMeta and TYPES in src/identity.rs, emits no src/metadata.rs, and its lib.rs names no metadata module | Unit | P0 | FR-137-AC-2 |
| TC-1540 | Every export the retired metadata.ts declared is declared by a module of the generated package, under the same name | Unit | P0 | FR-137-AC-4, FR-137-CON-1 |
| TC-1541 | No emitted artifact of any implemented target carries a name denoting metadata, across the Rust goldens, the TypeScript expected package and the semantic kernel | Unit | P0 | FR-137-AC-5 |
| TC-1542 | Each implemented backend's specification carries an ADR-0007 emitted-set section with a non-empty row for each of the five concepts | Unit | P1 | FR-137-AC-6 |
| TC-1544 | The fixed TypeScript API surface carries no SEMANTIC_METADATA, and the barrel names no metadata module | Unit | P0 | FR-137-AC-8, FR-137-CON-2 |

| TC-1360 | The `json-schema` registry entry generates the lifted Snapshot golden through the seam, returning a success manifest with a SHA-256 digest for every emitted file. | Integration | P0 | FR-063-AC-22 |
| TC-1797 | A request naming a registered, implemented backend whose declared `supportedIrVersions` excludes the request's `ir.contractVersion`, exercised over a synthetic registration, returns `state: "unsupported"` with a blocking `UNSUPPORTED_IR_VERSION` diagnostic and no file. | Unit | P0 | FR-063-AC-23 |
| TC-1361 | A synthetic IR containing all eight structural kinds and every kernel scalar emits one Ajv-compilable JSON Schema 2020-12 document per definition. | Unit | P0 | FR-100-AC-1 |
| TC-1362 | The lifted snapshot-table golden emits `Snapshot.json` with its seven properties, six required fields, and declared minimum constraint. | Unit | P0 | FR-100-AC-2 |
| TC-1363 | Generated sibling schemas accept a valid Snapshot payload and reject a zero `versionNumber`. | Unit | P0 | FR-100-AC-3 |
| TC-1364 | `reject` records refuse extra properties; `preserve` and `surface` accept them and retain their distinct policy annotations. | Unit | P0 | FR-100-AC-4 |
| TC-1365 | Every generated reference is a sibling `./*.json` path and no emitted reference has a parent traversal. | Unit | P0 | FR-100-AC-5, FR-100-CON-3 |
| TC-1366 | A required extension without an annotation mapping yields `UNDECLARED_LOSS` and no schema file. | Unit | P0 | FR-100-AC-6, FR-100-CON-2 |
| TC-1367 | Reversing the admitted IR type order leaves every emitted JSON Schema byte-identical; static inspection confirms the backend imports neither a source frontend nor a filesystem module. | Unit | P0 | NFR-034-AC-1, FR-100-CON-1 |

| TC-1545 | The seam registers the sysml-v2-textual target implemented, and a request for it over an accepted document returns a non-empty file set with zero blocking diagnostics | Integration | P0 | FR-138-AC-1 |
| TC-1546 | Every emitted .sysml file carries exactly one top-level package declaration | Unit | P0 | FR-138-AC-2 |
| TC-1547 | The pinned SysML v2 pilot validator accepts every package emitted from the kernel and from one domain bundle, and runs in the gate alone rather than as a package dependency | Integration | P0 | FR-138-AC-3, FR-138-CON-3 |
| TC-1548 | Two runs over one input produce byte-identical output across working directory, locale and time zone | Integration | P0 | FR-138-AC-4, FR-138-CON-1 |
| TC-1549 | Every IR node either maps to a named SysML construct or produces a diagnostic carrying its source locus | Unit | P0 | FR-138-AC-5 |
| TC-1550 | A node with no mapping produces a diagnostic and no silently truncated file is written | Unit | P0 | FR-138-AC-6 |
| TC-1551 | SysML output stays one-way. Only opaque packaging and validation read the emitted bytes, with no semantic import. | Static | P1 | FR-138-AC-7, FR-138-CON-2 |
| TC-1552 | A default of a number, string, boolean, null and array each round-trips through the IR without narrowing to an object | Unit | P0 | FR-139-AC-1 |
| TC-1553 | An unconstrained value and a zero-field record produce distinct IR documents and distinct generated declarations, and compare unequal at every layer: the IR node, the normalized bytes, the compatibility report, the JSON Schema declaration and the Rust declaration; the spec-bundle lift emits the `any` scalar | Unit | P0 | FR-139-AC-2, FR-139-CON-1 |
| TC-1554 | A valid 2.0.0 document preserves its zero-field record through IR reading and normalization | Integration | P0 | FR-139-AC-3 |
| TC-1555 | The IR schema rejects a document with contractVersion 1.1.0 at /contractVersion and the direct reader refuses it before inspecting declarations | Unit | P0 | FR-139-AC-4 |
| TC-1556 | A backend unable to carry the declaration records a named loss naming the construct and its locus, and emits no narrowed substitute | Unit | P0 | FR-139-AC-5, FR-139-CON-3 |
| TC-1557 | The contract document states the normative reading, and no emitter is the only place it can be found | Manual | P1 | FR-139-AC-6 |
| TC-1558 | The compiler-frontend slot reports available and answers every corpus case | Integration | P0 | FR-140-AC-1 |
| TC-1559 | The slot's unmet count reaches zero | Integration | P0 | FR-140-AC-2 |
| TC-1560 | Every recorded divergence carries a disposition, a named owner and a review date | Manual | P0 | FR-140-AC-3 |
| TC-1561 | The reference-target resolution rule is recorded in the contract before the slot reports available | Manual | P0 | FR-140-AC-4 |
| TC-1562 | A corpus expectation changed by the reference-target ruling moves with a major corpus version increment and a recorded verdict | Integration | P0 | FR-140-AC-5, FR-140-CON-3 |
| TC-1563 | The adapter imports no module of the oracle and the oracle imports no module of the compiler | Static | P0 | FR-140-AC-6, FR-140-CON-1 |
| TC-1564 | With the adapter command removed the slot reports unavailable and no case is counted as passing | Unit | P1 | FR-140-AC-7, FR-140-CON-2 |
| TC-1565 | One named command regenerates every shared generated artifact | Static | P0 | NFR-041-AC-1 |
| TC-1566 | On a clean trunk every committed shared generated artifact reproduces byte for byte | Integration | P0 | NFR-041-AC-2 |
| TC-1567 | Each shared artifact perturbed by one byte fails the gate, and the failure names the generator to re-run rather than only the differing path | Integration | P0 | NFR-041-AC-3 |
| TC-1568 | The regeneration rule is recorded where a rebase will find it | Manual | P1 | NFR-041-AC-4 |
| TC-1569 | No acceptance criterion in any bundle asserts a whole-corpus absolute that a sibling merge falsifies | Manual | P1 | NFR-041-AC-5 |
| TC-1570 | Two branches regenerating one shared artifact reconcile by regeneration, and a committed textual merge of the two is reported rather than accepted | Integration | P0 | NFR-041-AC-6 |
| TC-1571 | An artifact derived at check time rather than committed passes without a reproduction gate | Unit | P1 | NFR-041-AC-7 |
| TC-1572 | One named command runs every declared gate in every language | Static | P0 | NFR-042-AC-1 |
| TC-1573 | The dispatchable lane invokes that command and runs no gate outside it | Static | P0 | NFR-042-AC-2 |
| TC-1574 | A deliberately broken assertion in each language fails that command, demonstrated per language rather than asserted once | Integration | P0 | NFR-042-AC-3 |
| TC-1575 | A missing toolchain fails the command naming the toolchain it could not run, and never skips | Integration | P0 | NFR-042-AC-4 |
| TC-1576 | The trigger decision and its reasoning are recorded, and no workflow gains an event trigger | Static | P0 | NFR-042-AC-5 |
| TC-1577 | No gate is reachable only through a target named for another language | Static | P1 | NFR-042-AC-6 |
| TC-1578 | No suite, crate test or harness script computes a changed-path range | Static | P0 | NFR-043-AC-1 |
| TC-1579 | Every affected requirement retains and verifies each property it stated other than the path assertion | Manual | P0 | NFR-043-AC-2 |
| TC-1580 | The prohibited-path lists remain as review guidance and are verified by no gate | Manual | P1 | NFR-043-AC-3 |
| TC-1581 | No matrix row or review disposition cites a removed measurement as its evidence | Manual | P1 | NFR-043-AC-4 |
| TC-1582 | No surviving permitted-path list gains an entry as part of the retirement | Static | P0 | NFR-043-AC-5 |
| TC-1583 | The zero-publication and unchanged-surface properties are each still verified by at least one case | Integration | P0 | NFR-043-AC-6 |
| TC-1740 | A `2.0.0` document carrying `supertypes`, `abstract`, `subsets`, `redefines`, `frame`, inline `pre` and `post` clauses, `populations` and a `filament` clause is accepted by the Rust IR reader | Unit | P0 | FR-141-AC-1 |
| TC-1741 | An unresolved supertype, a supertype of another kind and a generalization cycle raise `UNRESOLVED_CONSTRUCT_REF`, `CONSTRUCT_TARGET_KIND` and `SUPERTYPE_CYCLE` | Unit | P0 | FR-141-AC-2 |
| TC-1742 | An unresolved `subsets` entry raises `UNRESOLVED_FEATURE_REF` and a widening `redefines` raises `INVALID_REDEFINITION` | Unit | P0 | FR-141-AC-3 |
| TC-1743 | An unresolved `modifies`, `creates` or `deletes` entry each raise `UNRESOLVED_FRAME_PATH`, an unresolved population member raises `UNRESOLVED_TYPE_REF`, a `modifies` entry naming a relationship together with a `creates` entry naming a declared type both resolve, and a `modifies` entry naming a field of a type other than the operation's own or its supertypes also resolves, because resolution ranges over the whole document | Unit | P0 | FR-141-AC-4 |
| TC-1804 | A revision changing a type's `supertypes` (added or removed), `abstract`, a field's `subsets` or `redefines`, an operation's `frame`, a population's `kind`, `members` or `extent`, or a construct table entry's `identity`, `shape`, `members`, `rules`, `references`, `immutable` or `meaning` is classified through `diffSemanticContract`, each disposition matching the FR-051 table and each pinned by an exact `changes` projection | Unit | P0 | FR-051-AC-16, FR-051-AC-17 |
| TC-1745 | A `2.0.0` document with one construct of each of the ten kinds is accepted by the Rust IR reader | Unit | P0 | FR-142-AC-1 |
| TC-1746 | Each kind missing a required member, or carrying a member of another kind, is refused with `SCHEMA_VIOLATION` | Unit | P0 | FR-142-AC-2, FR-142-CON-1 |
| TC-1747 | Owner, aggregate member, persisted type and domain member of an excluded kind, or naming no type, raise their reader code at the member pointer; a `sourceElement` naming an operation of a declared type is admitted, the same identity named by `targetElement` is refused, and a `sourceElement` naming no such operation is refused | Unit | P0 | FR-142-AC-3 |
| TC-1748 | A non-`datetime` occurrence field, an undeclared transition state or trigger, a dangling guard and a type in two domains raise their reader codes | Unit | P0 | FR-142-AC-4 |
| TC-1749 | The Rust, TypeScript and JSON Schema backends generate one construct of every kind with state `success` and no blocking diagnostic, rendering none as another kind | Unit | P0 | FR-142-AC-5, FR-142-CON-2 |
| TC-1750 | `contracts-v1.md` states the construct vocabulary, its rules, and the declaration and Filament meaning of every business construct kind | Manual | P1 | FR-142-AC-6 |
| TC-1751 | The `business` fixture lifts to one construct of each kind with the identity fields, members, owner, occurrence field and persisted types its fields and edges name, accepted by the reader | Integration | P0 | FR-143-AC-1, FR-143-CON-2, FR-091-AC-13 |
| TC-1752 | Every `business` type identity ends in its artifact id and every `displayName` is its declared name; a declared-name rename leaves relationships byte-identical | Property | P0 | FR-143-AC-2, FR-143-CON-1 |
| TC-1753 | Each broken declared rule yields one blocking `ARTIFACT_NOT_LOWERED` naming it, and no type of that artifact is emitted | Unit | P0 | FR-143-AC-3 |
| TC-1754 | A `nested_entity` with no owner and one with two owners are each refused naming the owner rule; a nested entity owned only by a refused one is refused too at the fixed point, keeping its own declared loss, and no emitted owner or relationship names a refused artifact | Unit | P0 | FR-143-AC-4 |
| TC-1755 | `SM_001` lifts its four states and three transitions, `PR_001` its three ordered steps, and `DM_001` a non-empty vocabulary | Unit | P1 | FR-143-AC-5 |
| TC-1756 | A document still declaring the deleted contract `1.0.0` or `1.1.0` is refused with `SCHEMA_VIOLATION` at `contractVersion` | Integration | P0 | NFR-044-AC-1 |
| TC-1757 | A `1.1.0` to `2.0.0` contract-version move over a document declaring types classifies conditional, and so does the reverse move | Unit | P0 | NFR-044-AC-2 |
| TC-1758 | An artifact with id _ and one with a non-ASCII-only id each raise one blocking UNSLUGGABLE_NAME at the frontmatter and lower to no definition, with no panic; an artifact with id UUID in a bundle using UUID raises DUPLICATE_TYPE_NAME naming type/UUID | Unit | P1 | FR-095-AC-17 |
| TC-1759 | An inline pre clause in ocl and an inline post clause in acme:tla are each accepted by the Rust IR reader with exactly one non-blocking info CLAUSE_LANGUAGE_UNCHECKED at the clause language; a filament clause raises nothing | Unit | P0 | FR-141-AC-6, FR-141-CON-2 |
| TC-1761 | A TypeSpec member of type `unknown` lowers to a field whose type is the kernel scalar `any`, identified `type/JsonObject` as the spec bundles identify it, with no blocking diagnostic and no zero-field record | Unit | P0 | FR-141-AC-7 |
| TC-1762 | A `2.0.0` entity selects the Rust `kind:entity` row: its struct renders as a record's and its module declares `IDENTITY_FIELDS` naming the identity fields in declared order, while a record declares none | Unit | P0 | FR-054-AC-16, FR-058-AC-13 |
| TC-1763 | A `2.0.0` entity renders as a TypeScript interface with a record validator that compiles under `tsc`, `TYPE_KIND` records `entity`, and `TYPE_IDENTITY_FIELDS` names its identity fields while a record has no entry | Unit | P0 | FR-064-AC-23, FR-067-AC-19 |
| TC-1764 | A `2.0.0` entity renders as an object schema filed under its declared name, carrying `x-agent-ix-kind: entity` and its identity field names in `x-agent-ix-identity-fields`, while a record carries neither | Unit | P0 | FR-100-AC-7 |
| TC-1765 | Both Python targets generate an entity as the record's model class, and `constructs.py` records its kind and identity fields | Integration | P0 | FR-136-AC-8 |
| TC-1766 | The lifted config-version-table golden generates a Rust crate whose `ConfigVersion` struct and `config_version` module are named by display name, with no artifact-id-named module or type, while `SemanticType::ConfigVersion` maps to the `FR-006` identity | Unit | P0 | FR-055-AC-17 |
| TC-1767 | The lifted config-version-table golden generates a TypeScript package exporting `validateConfigVersion` whose `TYPE_IDENTITY` maps `ConfigVersion` to the `FR-006` identity, with no exported name derived from an artifact id | Integration | P0 | FR-064-AC-24 |
| TC-1768 | The lifted config-version-table golden renders `ConfigVersion.json` with a display-name `$id` and the `FR-006` semantic id | Unit | P0 | FR-100-AC-8 |
| TC-1769 | Both Python targets generate the lifted config-version-table golden with display-name modules, including `JsonObject.py`, and no artifact-id-named module | Integration | P0 | FR-136-AC-9 |
| TC-1770 | The inspection sanctions a `RootModel[Any]` over an `any` kernel scalar document carrying only descriptive annotations and the `kernel-scalar` extension, and refuses the same document carrying `x-agent-ix-constraints` or any other extension as degraded | Unit | P0 | FR-078-AC-12 |
| TC-1771 | Two display names deriving one JSON Schema file name, including names differing only in case, are refused with both identities named, and a definition named `index` is refused as colliding with the backend's `index.json`, each writing no file | Unit | P0 | FR-100-AC-9 |
| TC-1772 | Every construct kind and model member of the constructs fixture selects the Rust form its mapping-table row states, with zero diagnostics, and `identity.rs` declares `POPULATIONS` | Unit | P0 | FR-054-AC-17, FR-058-AC-14 |
| TC-1773 | Every construct kind and model member of the constructs fixture renders in TypeScript by its own form: value equality, identity equality, an abstract interface with no validator, readonly event, state enum, repository interface, no type for a domain, and each construct map, compiling under `tsc` | Unit | P0 | FR-064-AC-25, FR-067-AC-20 |
| TC-1774 | Every construct kind and model member renders in JSON Schema by its own annotations, a state `$defs` for a state machine and `not: {}` for a repository and a domain | Unit | P0 | FR-100-AC-10 |
| TC-1775 | Both Python targets generate the constructs fixture with every class named by its display name, a state enum, no module for a repository or a domain, and `constructs.py` carrying each construct row and the repository protocol | Integration | P0 | FR-136-AC-10 |
| TC-1776 | The Rust, TypeScript, JSON Schema and Python backends each generate the constructs fixture with one non-blocking `CONSTRUCT_MEMBER_UNENFORCED` per clauses, guards, transitions, frames and populations, and JSON Schema also for subsets, each naming its pointer and owning issue, and the v1.1 ConfigVersion fixture with none | Unit | P0 | FR-142-AC-8 |
| TC-1777 | Each identified construct of the constructs fixture renders `PartialEq`, `Eq` and `Hash` over its identity fields with no derived `PartialEq`, a value object derives `PartialEq`, a newtype an identity field reaches derives `Eq` and `Hash`, and a `number` identity field is refused | Unit | P0 | FR-054-AC-18 |
| TC-1778 | The abstract `Party` renders as a trait of accessors that `Order` implements, with no struct; a `reference` targeting `Party` generates; a field naming `Party` and a redefinition changing the accessor's Rust type are refused | Unit | P0 | FR-054-AC-19 |
| TC-1779 | An event member named `validate` or `try_new`, and a type named `OrderLifecycleState`, each raise `NAME_COLLISION` and write no file | Unit | P0 | FR-055-AC-18 |
| TC-1780 | A repository operation with an empty frame takes `&self` and one with no frame takes `&mut self` | Unit | P0 | FR-054-AC-20 |
| TC-1781 | The TypeScript backend refuses a type named for another's `State` or `Equals`, a field holding an abstract type, and an inherited field collision, writing no file, generates a `reference` to an abstract type, and keys an inherited field's subsets by its declaring type | Unit | P0 | FR-064-AC-26 |
| TC-1782 | JSON Schema reads a subtype's construct annotations from the authored document and refuses an inherited field collision, emitting no file | Unit | P0 | FR-100-AC-11 |
| TC-1783 | Both Python targets compare identified constructs by their identity fields, register a subtype with its abstract `abc` supertype, refuse to construct the abstract class, keep identity fields read-only, and freeze an event and declare it unhashable | Integration | P0 | FR-136-AC-11 |
| TC-1784 | `constructs.py` keys every table by the generated class name for spaced display names, and refuses a generated `constructs.py` in any case, a held abstract type (allowing a reference to one) and an undeclared identity field | Unit | P0 | FR-136-AC-12 |
| TC-1785 | A transition emitting or a step consuming a name that is no event artifact id, one event named twice in a cell, a `Presence` column, a `Modifies:` line, an aggregate or population `Members` table (the population refusal is retired by filament-core-data#171), a transition to an undeclared state (model unavailable), an engine transition record with an unknown trigger or a dangling guard, a transition emitting an event that lowers to nothing, an inline expression as a transition `Guard` or an operation `Pre:`, and `## Relationships` rows under a module declaring `relationships` without the located carrier each refuse the artifact with one blocking `ARTIFACT_NOT_LOWERED` naming the declaration; under a module not declaring the mapping the rows are the engine's blocking `feature-not-extractable` | Unit | P0 | FR-143-AC-6, FR-143-AC-12 |
| TC-1786 | The Rust, Node and Python readings of the core construct vocabulary each equal `construct-vocabulary.json` and the schema's `constructDeclaration`: identities, shapes, presences, member defaults, reference items, rule requirements and flag defaults, and the Rust and Node readings refuse an identity or shape whose required member presence is undeclared, and a flag that is not a boolean, at the same pointer | Unit | P0 | FR-142-AC-11, FR-142-AC-14 |
| TC-1787 | No business construct kind name appears as a string literal in `src/`, `crates/*/src` or `python_backend/` outside fixtures, goldens, generated code and tests, a name that is also a core shape term counting as that shape, and a listed line using the word as a record member, column or generated-code keyword counting as that; a planted `kind.name === "entity"` fails the gate | Unit | P0 | FR-142-AC-7 |
| TC-1788 | Reading a construct declaration refuses an unknown identity, an unknown member, a rule whose member presence is undeclared, a reference to a forbidden member, a wildcard or repeated role, a reference on a non-reference member, a repeated rule, an unknown declaration member and a missing required member at their pointers, and reads a declaration without `references` and `rules` and with each flag at its default | Unit | P0 | FR-142-AC-12, FR-142-AC-14 |
| TC-1789 | A type's or a population's kind with no `constructs` entry, an unused entry outside the recognized `filament.meaning.model.population/v1` meaning, a duplicate entry, a `2.0.0` document without `constructs`, a wildcard role and an undeclared rule presence each refuse with `SCHEMA_VIOLATION`; widening admitted roles admits a reference its former roles refused, and removing the role from the target type refuses it; a `sourceElement` resolved through FR-152's operation fallback is checked by the same role admission, against the role of the operation's owning type | Unit | P0 | FR-142-AC-9 |
| TC-1790 | The `business` fixture lifts with one `constructs` entry per used kind carrying module version and the manifest declaration with roles qualified `business:<role>`, read through the one manifest seam | Integration | P0 | FR-143-AC-7 |
| TC-1791 | A systems `port` kind carrying `owner`, `direction`, `interfaceType` and `multiplicity`, and a `connection` carrying `flowDirection` and two ends, read clean in the Rust and Node readers and render by shape and identity; a `direction` outside `in`/`out`/`inout`, a missing required member and an owner without the admitted role refuse | Unit | P0 | FR-142-AC-10 |
| TC-1792 | A manifest declaration missing `meaning`, naming a member or rule outside the vocabulary, selecting a rule whose member presence it does not declare, admitting `*`, or referencing an undeclared role yields one blocking diagnostic naming the module and object type, and no artifact of that type lowers | Unit | P0 | FR-143-AC-8 |
| TC-1793 | A `featureOrder` naming its type's own fields and operations each once reads clean; an omitted operation raises `INCOMPLETE_FEATURE_ORDER`, another type's operation `UNRESOLVED_CONSTRUCT_REF`, and a repeated entry, an empty order, an order the declaration forbids and a missing required order `SCHEMA_VIOLATION` | Unit | P0 | FR-142-AC-13 |
| TC-1794 | Under a module whose `entity` declaration requires `featureOrder`, every `entity` artifact of the `business` fixture (declaring no `Features` table) is refused with one blocking `ARTIFACT_NOT_LOWERED` naming `featureOrder` as a member the artifact declares none of, and emits no type | Unit | P0 | FR-143-AC-9 |
| TC-1799 | A `specializes` edge to a same-kind target and an authored `abstract: true` each lower `supertypes` and `abstract` from the engine's FR-075 generalization declarations, on a `record`-shaped artifact and on an `enumeration`-shaped one, the enumeration artifact reaching `enumeration::lower_enum` rather than `constructs::shape` | Unit | P0 | FR-143-AC-10 |
| TC-1800 | The five `fixture-systems` systems kinds lower `owner`, `declaredType`, `direction`, `interfaceType`, `multiplicity`, `sourceEnd`, `targetEnd`, `flowDirection`, `sourceElement`, `targetElement` and `featureOrder` from the engine's FR-075 `part`/`port`/`connection`/`allocation`/`featureOrder` extraction, each reference member naming a bundle-local artifact id admitted by role, an allocation source naming an operation lowering to that operation's identity, and the lowered bundle also lifted and read back by both readers; a member naming an artifact of another package, and a reference member naming a since-refused type, are each refused. Over the committed `architecture` fixture (filament-core-data#173): the lift produces contract `2.0.0`, at least one artifact of each of the five systems kinds (ports and a connection between components included), every one module-qualified `agent-ix/spec-objects-architecture`, an embedded `constructs` table naming each kind used, and `agent_ix_semantic_ir::decide` raises nothing over it | Unit | P0 | FR-143-AC-11 |
| TC-1801 | An `interface` artifact with a `Contract` but no `Features` table, under a declaration requiring `featureOrder`, is refused `ARTIFACT_NOT_LOWERED` naming `featureOrder` as a member it declares none of, one artifact at a time, never emitted empty | Unit | P0 | FR-143-AC-9 |
| TC-1802 | An `enumeration` construct edited to require `supertypes`, with `EN_001` declaring no `specializes` edge, is refused `ARTIFACT_NOT_LOWERED` naming `supertypes` as a member it declares none of — the `lower_generalization` required-source check no other test exercised directly | Unit | P0 | FR-143-AC-9 |
| TC-1795 | A `pre` list mixing a clause id and an inline clause is accepted by the Rust IR reader; a dangling id item raises `DANGLING_CLAUSE_REF` at its own slot, and a repeated inline clause or a non-clause item is refused by the schema | Unit | P0 | FR-141-AC-8 |
| TC-1796 | For an operation whose `pre` mixes a clause id and an inline clause, the Rust, TypeScript and JSON Schema outputs carry the id and every inline language and text, and the Python output carries every inline language and text | Unit | P0 | FR-141-AC-9 |
| TC-1584 | Every issue the programme issue backing register names resolves to a requirement artifact that exists, over a register proven non-empty | Unit | P0 | NFR-001-AC-5 |
| TC-1585 | Every requirement the register names carries that issue's own link, and a row whose requirement omits it is reported | Unit | P0 | NFR-001-AC-6 |
| TC-1588 | Every live adapter agrees with the independent oracle on every corpus case, with zero failed and zero unmet rows | Integration | P0 | FR-090-CON-1 |
| TC-1589 | An adapter declared unavailable records zero matched and every case unmet, never agreement | Integration | P0 | FR-090-CON-1 |
| TC-1590 | The corpus unmet total is the sum of the unavailable slots times the case total | Unit | P0 | FR-090-CON-1 |
| TC-1591 | The corpus reports how much of the agreement claim four of four declared slots actually cover | Unit | P0 | FR-090-CON-1 |
| TC-1592 | The corpus run exits clean over every case of the committed corpus | Integration | P0 | FR-090-CON-1 |
| TC-1805 | Two fields whose `typeRef`s name each other, with `unit` on one, do not overflow the stack; `decide` returns, the cycle resolves to no scalar and each field's `typeRef` is reported unresolved | Unit | P0 | FR-059-AC-11 |
| TC-1806 | `ordered`/`unique` are required on every multiplicity and are never refused by the reader: `true`/`true` on a field whose upper bound is at most one, the mandatory `false`/`false` pair on that same shape, and `ordered`/`unique` on an actual collection all decide with no diagnostic | Unit | P0 | FR-027-AC-8 |
| TC-1807 | The Rust reader's `NATIVE_SCALARS` carries the names and `irScalar` mapping of `packages/semantic-core/kernel-scalars.json` and, beside them, the model document's `Text` (scalar `string`), FR-146's `Rational` (scalar `string`) and FR-146's `Clock` (no IR scalar) | Unit | P1 | FR-032-AC-3, FR-146-AC-1 |
| TC-1808 | The Node IR reader's `NATIVE_SCALARS` carries the names and `irScalar` mapping of `packages/semantic-core/kernel-scalars.json` and, beside them, the model document's `Text` (scalar `string`), FR-146's `Rational` (scalar `string`) and FR-146's `Clock` (no IR scalar) | Unit | P1 | FR-032-AC-3, FR-146-AC-1 |
| TC-1809 | The JSON-Schema backend's `NATIVE_SCALARS` carries the names and `irScalar` mapping of `packages/semantic-core/kernel-scalars.json` and, beside them, the model document's `Text` (scalar `string`) and FR-146's `Clock` (no IR scalar) | Unit | P1 | FR-032-AC-3, FR-146-AC-8 |
| TC-1810 | The rust-serde backend's `NATIVE_SCALARS` carries the names and `irScalar` mapping of `packages/semantic-core/kernel-scalars.json` and, beside them, the model document's `Text` (scalar `string`) and FR-146's `Clock` (no IR scalar) | Unit | P1 | FR-032-AC-3, FR-146-AC-8 |
| TC-1811 | Withdrawn (retired in PLAT-2337): The Python reader's `NATIVE_SCALARS` carries the names and `irScalar` mapping of `packages/semantic-core/kernel-scalars.json` and, beside them, the model document's `Text` (scalar `string`), FR-146's `Rational` (scalar `string`) and FR-146's `Clock` (no IR scalar) | Unit | P1 | FR-032-AC-3, FR-146-AC-1 |
| TC-1812 | Withdrawn (retired in PLAT-2337): The v1-1 TS reader's `NATIVE_SCALARS` carries the names and `irScalar` mapping of `packages/semantic-core/kernel-scalars.json` and, beside them, the model document's `Text` (scalar `string`), FR-146's `Rational` (scalar `string`) and FR-146's `Clock` (no IR scalar) | Unit | P1 | FR-032-AC-3, FR-146-AC-1 |
| TC-1813 | A `min` constraint inline on a field's own `constraints` array, naming a `String`-valued field as `appliesTo`, is refused `CONSTRAINT_NOT_APPLICABLE` by the Rust reader, the same as a type-level constraint | Unit | P1 | FR-093-AC-6, FR-093-CON-4 |
| TC-1814 | Withdrawn (retired in PLAT-2337): The same inline field constraint is refused `CONSTRAINT_NOT_APPLICABLE` by the Python reader | Unit | P1 | FR-093-AC-6, FR-093-CON-4 |
| TC-1815 | Withdrawn (retired in PLAT-2337): The same inline field constraint is refused `CONSTRAINT_NOT_APPLICABLE` by the v1-1 TS reader | Unit | P1 | FR-093-AC-6, FR-093-CON-4 |
| TC-1816 | The TypeSpec decorator library declares valid edge categories and inverse roles, including an entry with no inverse and the absence of an undeclared verb | Unit | P1 | FR-094-AC-14 |
| TC-1817 | A relationship's `targetEnd.role` and `composite` derive from the loaded edge vocabulary's `inverse` for the verb, not from a decorator argument | Unit | P1 | FR-094-AC-14, FR-094-CON-2 |
| TC-1818 | A `@relationship` verb the loaded edge vocabulary does not declare is refused `UNKNOWN_EDGE_VERB` | Unit | P1 | FR-094-AC-4 |
| TC-1820 | The reader reads, clones, compares, writes, formats and drops a million levels and refuses at a configured limit with a typed error | Unit | P1 | FR-059-AC-17, FR-059-AC-18 |
| TC-1821 | Cycles of any length are reported and an alias chain is depth-limited only by configuration | Unit | P1 | FR-059-AC-19, FR-059-AC-20 |
| TC-1822 | `decide` returns for a bundle nested a million levels deep | Unit | P1 | FR-059-AC-21 |
| TC-1823 | An operation's `redefines` resolves against supertype operations and compares return multiplicity | Unit | P1 | FR-141-AC-10 |
| TC-1824 | A text field and a scalar-string type carry a closed-set `textProfile`; other values and kinds are refused | Unit | P1 | FR-141-AC-11 |
| TC-1825 | An integer value site is a canonical integer string at every magnitude within the i128 ceiling, and a non-canonical spelling or a JSON number is refused | Unit | P1 | FR-050-AC-14, FR-144-AC-2 |
| TC-1826 | The generated Rust field matrix compiles and deserializes float32 and float64 scalar and collection fields, a nullable float, bounded integer and enum values, and a semantic default | Unit | P0 | FR-144-AC-3, FR-144-AC-7, FR-144-AC-13, FR-144-AC-18 |
| TC-1827 | The shared supplementary-plane golden has RFC 8785 UTF-16 member ordering and no `digest` member; the extraction frontend and Semantic IR reader consume the same canonical bytes and emit no digest sidecar | Integration | P0 | FR-145-AC-3, FR-145-AC-7, FR-145-CON-3 |
| TC-1829 | Withdrawn (retired in PLAT-2337): The Python and TypeScript normalized forms use RFC 8785 binary64 spelling at the fixed/exponent boundaries, including 1e-7 | Unit | P0 | FR-145-CON-3 |
| TC-1830 | Withdrawn (retired in PLAT-2337): The Python, compiler, TypeScript backend, and second TypeScript reader canonicalizers reject unpaired UTF-16 surrogates in member names and values while accepting a supplementary-plane pair | Unit | P0 | FR-145-CON-3 |
| TC-1831 | The published schema and reader accept exactly `{"algorithm":"rfc8785-v1"}` and refuse an absent descriptor, absent or unknown algorithm, `digest`, and another extra member with a located diagnostic; normalization materializes the exact descriptor | Unit | P0 | FR-145-AC-2 |
| TC-1832 | The TypeScript normalized bytes ignore object member order, preserve array order, and change when a semantic value changes | Unit | P0 | FR-145-AC-4 |
| TC-1833 | The independent conformance oracle refuses a schema-valid normalized document with an unpaired UTF-16 surrogate in a type display name; its canonical writer refuses malformed member names, accepts a valid supplementary-plane pair, and spells number boundaries as RFC 8785 requires | Unit | P0 | FR-145-CON-3 |
| TC-1834 | The Rust semantic IR reader refuses a schema-valid document whose type display name carries an unpaired surrogate escape rather than replacing it with U+FFFD; a valid surrogate pair remains a supplementary-plane scalar | Unit | P0 | FR-145-CON-3 |
| TC-1835 | The Rust semantic IR reader refuses a number outside finite binary64 rather than normalizing it to null, writes 1e-7 with RFC 8785 spelling, and refuses a programmatically constructed invalid number | Unit | P0 | FR-145-CON-3 |
| TC-1836 | Withdrawn (retired in PLAT-2337): The second TypeScript semantic IR reader refuses non-finite numbers rather than normalizing them to null, while preserving RFC 8785 spelling for finite numbers | Unit | P0 | FR-145-CON-3 |
| TC-1837 | The business fixture's states, transitions, steps and clause lift to <owner identity>/<member name> (states draft, placed, shipped, cancelled; transitions transition0..transition2 in row order with from, to and trigger naming state and operation identities; steps placed, picked, shipped; clause single_root), every such identity is its declaring type's identity and one member name matching the identifier pattern, and a name or clauseId equals the member name | Unit | P0 | FR-095-AC-19 |
| TC-1838 | A state beside an operation, a state named like a transition member, a step beside a field and a clause beside a field of one owner each raise one blocking DUPLICATE_IDENTITY with the earlier locus in related; the same member name under two owners mints two identities and raises nothing | Unit | P0 | FR-095-AC-20 |
| TC-1839 | A state named _hold, a step named _pick and a clause _tight each raise one blocking UNSLUGGABLE_NAME located at the declaring row, and the declaring artifact's identity is absent from the output; a state named on_hold mints SM_001/on_hold | Unit | P1 | FR-095-AC-21 |
| TC-1840 | Two transition rows with equal from, to and trigger lift as transition<i> and transition<j> with no diagnostic | Unit | P1 | FR-095-AC-22 |
| TC-1841 | A standalone public lift consumer has no activated normal/build path to Quire source parsers; restoring defaults at the same frontend dependency edge in a full Git snapshot activates parsers and fails the same graph check | Integration | P0 | FR-091-AC-12 |
| TC-1842 | A Call object type with a field x typed ix://filament/native/Clock, multiplicity {1,1,false,false}, required, not nullable, no default, is accepted by the Rust IR reader and declares no type node; kernel-scalars.json has no Clock entry. A record with a field, an operation parameter and an operation result typed ix://filament/native/Rational is accepted by the Rust reader with no diagnostic, a misspelled `rational` is refused, a `min` constraint on Rational is CONSTRAINT_NOT_APPLICABLE and a `minLength` one is admitted; kernel-scalars.json has no Rational entry | Unit | P0 | FR-146-AC-1, FR-146-CON-1 |
| TC-1843 | Withdrawn (retired in PLAT-2337): Clock as an operation parameter, result, alias target, sequence items, map values, tuple position and variant payload is accepted; as a reference target and as a constraint appliesTo it is accepted (TC-1866); an optional clock field is accepted; a clock member breaking every shape member refuses exactly one INVALID_CLOCK_MEMBER per member at its pointer, parameters and results included, and none of the overlapping older codes or constraint rules; multiplicities with no upper bound or above 1 are accepted and a reversed multiplicity refuses exactly INVALID_MULTIPLICITY | Unit | P0 | FR-146-AC-2, FR-146-CON-1 |
| TC-1844 | Withdrawn (retired in PLAT-2337): A document declaring base Time, derived Rate = Time^-1, dimensionless Ratio, root unit s and ms at scale 1/1000 of s is accepted by every reader; without them it serializes with neither member | Unit | P0 | FR-146-AC-3, FR-146-CON-1 |
| TC-1845 | Withdrawn (retired in PLAT-2337): Each unresolved reference and each dimension and unit graph defect, mis-minted unit and dimension identities included, refuses exactly one diagnostic at its stated pointer; a cycle, or a term-graph strongly connected component, is reported once at its lowest-index member; several defects are all reported; duplicate unit names refuse DUPLICATE_IDENTITY; a unitless dimension is accepted | Unit | P0 | FR-146-AC-4, FR-146-CON-1 |
| TC-1846 | Non-canonical rational and exponent spellings refuse exactly INVALID_OPERAND, a JSON number refuses exactly SCHEMA_VIOLATION, an out-of-i128 numerator refuses exactly INTEGER_OUTSIDE_I128, and canonical spellings are accepted | Unit | P1 | FR-146-AC-5, FR-146-CON-1 |
| TC-1847 | Withdrawn (retired in PLAT-2337): ix://filament/unit/ms on a field, parameter, result, alias target, sequence items, map values and variant payload is accepted with or without document units; as a reference target (directly or through an alias), or malformed, it refuses exactly UNRESOLVED_TYPE_REF, and as a constraint appliesTo it is accepted (TC-1868); a unit-typed field breaking every shape member refuses exactly one INVALID_QUANTITY_MEMBER per member and none of the overlapping older codes or constraint rules, while INVALID_MULTIPLICITY still fires | Unit | P0 | FR-146-AC-6, FR-146-CON-1 |
| TC-1848 | Construct valid old/new IR documents with dimension, unit and dimensionEquivalences entries: additions yield one type/semantic additive entry at the new identity; removals yield one type/semantic breaking entry at the old identity; dimension/unit renames and equivalence-pair changes yield old-identity breaking plus new-identity additive entries and aggregate breaking, with no identity-family entry; each changed dimension base/terms, unit dimension/target/scale/offset and same-identity equivalence rootScale yields one type/semantic breaking entry at that identity. Assert the three graph map entries and that unit still means the FR-027 field annotation; reordered arrays change normalized bytes while positive fixture bytes remain stable | Unit | P0 | FR-146-AC-7, FR-146-CON-2 |
| TC-1849 | Every generation backend generates the clock and unit-typed documents with no UNDECLARED_LOSS and every file written; a member named by allowedOmissions gets one DECLARED_LOSS; a clock field of an omitted type and clock or unit-typed parameters and results of an omitted operation or type raise no loss of their own beside the owner's DECLARED_LOSS; an inherited clock field is generated unless named; dimensions and units generate nothing; the JSON Schema and rust-serde native lists carry Clock | Integration | P1 | FR-146-AC-8 |
| TC-1850 | Field created_at, operation reset_all and its parameter created_at of FR-001 mint FR-001/created_at, FR-001/reset_all and FR-001/reset_all/created_at on the Rust and Node minters and in the shared identity table; fields created_at and created__at of one record mint two identities; a field _tmp raises one blocking UNSLUGGABLE_NAME at its row and FR-001 lifts to no definition; a field and a state created_at of one machine raise DUPLICATE_IDENTITY at the state; the alias is FR-001Created-at | Unit | P0 | FR-095-AC-23 |
| TC-1851 | The TypeSpec frontend mints model properties created_at and created__at, operation reset_all and its parameter created_at verbatim with no diagnostic, and a property _tmp raises one agent-ix.compiler.UNSLUGGABLE_NAME at its locus with no identity | Unit | P0 | FR-053-AC-16 |
| TC-1852 | Withdrawn (retired in PLAT-2337): Unit typeRefs qualified by a package identity whose segments hold a hyphen or a dot (agent-ix/time-units/ms, acme/rpc.v2/ms) are accepted on a field, a parameter and a result; a unit-name segment with a hyphen or a leading digit, an earlier segment starting with a hyphen or a dot, and an empty segment each refuse exactly UNRESOLVED_TYPE_REF at the typeRef | Unit | P0 | FR-146-AC-9, FR-146-CON-1 |
| TC-1853 | A field typed `ix://filament/native/Bytes`, one typed `ix://filament/native/Duration` and one typed `ix://filament/native/JsonObject` are admitted by FSpec domain-package intake with no `malformed-declaration`; `kernel-scalars.json` records `Bytes` → `bytes` (padded base64, `unitAllowed` false), `Duration` → `duration`, `JsonObject` → `any` | Unit | P0 | FR-032-AC-7 |
| TC-1854 | `PT0S`, `PT1.5S`, `-PT0.000000001S`, `P1DT2H3M4.5S`, `PT36H` are `Duration` values of `0`, `3/2`, `-1/1000000000`, `93784.5`, `129600` seconds and `P1Y`, `P1M`, `P1W`, `P`, `PT`, `PT1.0000000001S`, `1S`, `pt1s` are outside the domain; `` (empty), `AP8=`, `AQID` are `Bytes` of 0, 2, 3 octets and `AP8`, `AP8==`, `A P8=` are outside it; `{"a":1,"b":[true,null]}` equals `{"b":[true,null],"a":1}` as `JsonObject`, and `[]`, `3`, `"x"`, `null` are `JsonObject` values | Unit | P0 | FR-032-AC-8 |
| TC-1855 | A document declaring base dimensions Time and Duration with their roots and the Duration/Time equivalence (with its rootScale) is accepted by every reader with no diagnostic, and a document of another package declaring its own Time is accepted after it with no diagnostic | Unit | P0 | FR-146-AC-10, FR-146-CON-1 |
| TC-1856 | The JSON Schema backend writes clock members as the null schema with x-agent-ix-clock (in required for a required clock) and unit-typed members, aliases and operation parameters and results as the canonical-rational string schema with x-agent-ix-unit; the pattern admits and rejects the listed spellings by shape, including admitting `2/4`; the normalization check refuses `2/4` and `-6/9` with NON_CANONICAL_RATIONAL in the Rust, TypeScript and Python outputs; the Python backends generate None, str with the pattern and `check_canonical_rational`, QUANTITY_UNITS and no Any | Integration | P0 | FR-146-AC-11 |
| TC-1857 | The Rust backend writes Clock, Option<Clock>, Rational, their alias newtypes and QUANTITY_UNITS, serializes a clock as null and a quantity as its canonical string and rejects a non-canonical or out-of-range string; the TypeScript backend writes null, string and type aliases and its validator accepts and rejects the listed values and keeps the unit typeRef | Integration | P0 | FR-146-AC-12 |
| TC-1858 | The SysML v2 backend writes attribute def Clock once, clock attributes of type Clock, quantity attributes of ScalarValues::Real with the unit in a doc comment and one non-blocking DECLARED_LOSS for each, no blocking diagnostic, and byte-identical output on two runs | Integration | P1 | FR-146-AC-13 |
| TC-1859 | The extraction frontend lifts Clock and Quantity<unit> cells, a type alias of each, and dimension and unit artifacts to the IR members of FR-146 and refuses an unknown unit token, a constrained clock row and each unit-graph defect at its artifact row; a bundle with none writes neither list | Integration | P0 | FR-146-AC-14, FR-146-AC-15 |
| TC-1860 | Clock fields of every ordered and unique combination with a bounded or unbounded multiplicity, clock parameters and results with a collection multiplicity, a sequence and a map over Clock, and a record with a clock field held at a collection multiplicity are accepted by every reader with no clock node; a reversed multiplicity refuses exactly INVALID_MULTIPLICITY | Unit | P0 | FR-146-AC-16, FR-146-CON-1 |
| TC-1861 | Every generation backend writes the clock collections of the AC-16 document as arrays and maps of the clock form with the count bounds, uniqueness and order flags, serializes one null for each element, validates counts and elements, and is byte-identical across two runs with no UNDECLARED_LOSS | Integration | P0 | FR-146-AC-17 |
| TC-1862 | The extraction frontend lifts Clock rows of multiplicity 0..3, * and 2..4, a collection parameter row, a type alias over a sequence of Clock and a sequence artifact over Clock to the IR members of FR-146 and decide accepts the document | Integration | P0 | FR-146-AC-18 |
| TC-1863 | The `Bytes` strings of FR-032-AC-9 are classified identically by the Bytes pattern, the TypeScript validator, the Rust `Bytes` support type and the JSON Schema `pattern`; `maxLength` 3 and `minLength` 2 count octets in the TypeScript validator and the JSON Schema `pattern`; the Rust values `00 ff`, `01 02 03 04` and the empty sequence serialize as `AP8=`, `AQIDBA==` and the empty string | Unit | P0 | FR-032-AC-9, FR-054-AC-22, FR-064-AC-20, FR-066-AC-20, FR-100-AC-16 |
| TC-1864 | The union wire form `{"kind":"a","value":"x"}` and `{"kind":"b"}` is accepted and `{}`, `{"kind":"c"}`, `{"kind":"a"}`, `{"kind":"a","value":1}`, `{"kind":"b","value":"x"}`, `{"kind":"b","value":null}`, `{"a":"x"}` and `{"kind":"b","extra":1}` are refused identically by the TypeScript validator, the JSON Schema `oneOf` and the Rust adjacently tagged enum | Unit | P0 | FR-066-AC-29, FR-100-AC-17, FR-054-AC-5, FR-064-AC-5 |
| TC-1865 | Dimension equivalence pairs of equal and unequal normalized maps, the three-pair set, a wrong identity, a descending pair, a pair of one dimension, an unresolved entry, another package's dimension and a repeated pair are decided as FR-146-AC-19 states, and the root ratios (equal and unequal roots, a non-positive, non-canonical or out-of-range rootScale, a node missing rootScale or carrying a further member (SCHEMA_VIOLATION at the node), a consistent and an inconsistent three-pair cycle, a derived pair with the ratio its base roots fix and with another) as FR-146-AC-25 states; the normalizer keeps equivalence order, the classifier classifies added, removed and changed equivalences, and members typed by the qualified units of two packages are accepted | Unit | P0 | FR-146-AC-19, FR-146-AC-20, FR-146-AC-25, FR-146-CON-1, FR-146-CON-2 |
| TC-1866 | Withdrawn (retired in PLAT-2337): A reference whose target is Clock or an alias of it, and a max or min constraint with a canonical non-negative rational operand whose appliesTo is Clock or an alias of it, are accepted by every reader with no diagnostic and no clock node; minLength on Clock is CONSTRAINT_NOT_APPLICABLE at the keyword, and a negative, non-canonical or non-string operand is INVALID_OPERAND at operands/value | Unit | P0 | FR-146-AC-21, FR-146-AC-2 |
| TC-1867 | A Clock reference renders as each backend's reference form over ix://filament/native/Clock, and a Clock constraint is carried as x-agent-ix-clock-max or x-agent-ix-clock-min in JSON Schema, as CLOCK_BOUNDS in Rust, TypeScript and Python, and as a doc comment with one non-blocking DECLARED_LOSS in SysML v2, with a null clock valid whatever the bound | Unit | P0 | FR-146-AC-22 |
| TC-1868 | Withdrawn (retired in PLAT-2337): A min or max constraint with a canonical rational operand of any sign whose appliesTo is a unit reference or an alias of one is accepted with no diagnostic; pattern on it is CONSTRAINT_NOT_APPLICABLE at the keyword, a non-canonical or non-string operand is INVALID_OPERAND at operands/value, and a unit reference as a reference target is UNRESOLVED_TYPE_REF | Unit | P0 | FR-146-AC-23, FR-146-AC-6 |
| TC-1869 | A quantity constraint is carried as x-agent-ix-quantity-min or -max in JSON Schema and enforced by exact rational comparison in the Rust, TypeScript and Python validators (equality satisfies both keywords), and carried as a doc comment with one non-blocking DECLARED_LOSS in SysML v2 | Unit | P0 | FR-146-AC-24 |
| TC-1870 | A document with type: FR and object: entity or object: enumeration, and one with type: FR and no object, yield no extraction, diagnostic or BundleIndex entry; type: FR with undeclared object: widget is skipped without UNKNOWN_OBJECT_TYPE while type: widget with object: widget emits it; type: entity with no object yields no extraction; documents with type: entity and type: enumeration naming their own object are extracted | Unit | P1 | FR-091-AC-15 |
| TC-1872 | A `2.0.0` document declaring a `tuple` construct and the tuples `Pair(Boolean, Integer)`, `Swap(Integer, Boolean)`, `Nest(Pair, Shape)` and the recursive `Cell(Integer, List)` beside the union `Shape { Flag(Boolean), Empty, Both(Pair) }`, the enumeration `Color` and the union `List { Nil, Cons(Cell) }` is accepted by the Rust and Node readers and the published JSON Schema, with no diagnostic. | Unit | P0 | FR-147-AC-1 |
| TC-1873 | The vocabulary, the schema's `constructDeclaration` and the Rust, Node and Python readings each name the shape `tuple`, the member `positions` and the requirement that a `tuple` declares `positions` `required`; a `tuple` declaration without a required `positions` and a non-`tuple` declaration with a required `positions` are each refused at the shape or member pointer, by the Rust and the Node reading alike. | Unit | P0 | FR-147-AC-2 |
| TC-1874 | A tuple type with an empty `positions`, with a position missing `identity`, `typeRef` or `origin`, with a position carrying an extra member, with `positions` on a core-kind type, on a construct whose declaration forbids it, or missing from a `tuple` construct is `SCHEMA_VIOLATION`. | Unit | P0 | FR-147-AC-3 |
| TC-1875 | A tuple whose identity is not `ix://<package.identity>/<Name>`, or whose name does not match `^[A-Za-z][A-Za-z0-9_]*$`, and a tuple carrying `fields`, `identityFields`, `operations`, `supertypes`, `clauses`, `relationships` or `variants` each raise `INVALID_TUPLE` once per defect at the identity or member pointer. | Unit | P0 | FR-147-AC-4 |
| TC-1876 | A position at index 1 with identity `…/p2` (a gap), a pair `p1`, `p0` (out of order), `…/p01`, `…/P1`, `…/p-1` and a position under another tuple's prefix each raise `INVALID_TUPLE_POSITION` at the position's `identity`; two positions both `…/p0` raise exactly one `DUPLICATE_IDENTITY` at the later position's `identity` and no `INVALID_TUPLE_POSITION`. | Unit | P0 | FR-147-AC-5 |
| TC-1877 | A position naming no type raises `UNRESOLVED_POSITION_TYPE`; a malformed unit reference raises `UNRESOLVED_TYPE_REF`; a decimal position with no policy raises `DECIMAL_POLICY_MISSING` and one typed by an alias carrying the policy raises nothing; a native, a unit, a record, an enumeration, a union, an alias, a tuple and the tuple itself are accepted. | Unit | P0 | FR-147-AC-6 |
| TC-1878 | A field, an operation parameter and result, an alias `target`, a sequence `items`, a map `values`, a reference `target` and a variant `payloadType` naming a tuple are accepted, and each is visited by the type traversal exactly once together with every tuple position (the traversal inventory test counts `TuplePosition`). | Unit | P0 | FR-147-AC-7 |
| TC-1879 | A union mixing a nullary variant with payload-bearing variants, and an enumeration none of whose variants carries a payload, are accepted by the Rust and Node readers; a `payloadType` naming no type raises `UNRESOLVED_VARIANT_PAYLOAD`; reordering `variants` leaves the normalized bytes unchanged. | Unit | P0 | FR-147-AC-8 |
| TC-1880 | The Rust and Node normalizers and the TypeScript normalizer keep the authored order of `positions` (a tuple of eleven positions keeps `p10` after `p9`), normalizing a normalized document is the identity, the written bytes of a document with no `positions` are unchanged, and `positions` stays in authored order. | Unit | P0 | FR-147-AC-9 |
| TC-1881 | The classifier reports `breaking` for a tuple that gains a position, loses a position, has its position types swapped, or has one position retyped, `patch` for an unchanged tuple and for a tuple whose only change is an `origin`, and `breaking` for a variant that gains, loses or changes a `payloadType`, in the Rust and Node classifiers alike. | Unit | P0 | FR-147-AC-10 |
| TC-1882 | A request whose IR declares a construct of the shape `tuple` is refused for every target by the generation seam with state `unsupported` and one blocking `UNSUPPORTED_CONSTRUCT_SHAPE`, writes no file, and a request with no such construct is unchanged. | Unit | P0 | FR-147-AC-11 |
| TC-1883 | An enumeration artifact whose `## Payloads` table (the source form of a variant payload) has a type token for a value lowers that value to a variant with `payloadType` and every other value to a variant with none, resolving a native name, a `Quantity<u>` and a bundle artifact as a `Type` cell is resolved, raises one blocking `UNRESOLVED_TYPE_TOKEN` at the row of an unresolved token, and writes the same bytes as before for an artifact with no `## Payloads` table. | Unit | P0 | FR-147-AC-12 |
| TC-1884 | A tuple artifact lifts to one type with `positions` in table order, identities `<tuple identity>/p<i>` and the origin at the row; a tuple artifact with no row or a non-conforming artifact id raises the blocking `ARTIFACT_NOT_LOWERED` at its artifact, and a position whose token resolves to no type raises the blocking `UNRESOLVED_TYPE_TOKEN` at its row; two runs write identical bytes. | Unit | P0 | FR-147-AC-13 |
| TC-1885 | The shared vectors `cases.json` beside `tuple-union.json` record, for every case, the Node reader verdict (refused or admitted) and the Rust reader codes and pointers, and the Node and Rust suites each assert their recorded verdicts. | Unit | P0 | FR-147-AC-14 |
| TC-1886 | A union variant typed `ix://filament/native/Clock` and a tuple position typed `ix://filament/native/Clock`, each directly or through an alias, are admitted with no diagnostic in the Rust and Node readers (FSpec FR-322 "Clock positions and payloads"), the normalized form keeps the Clock type reference, and `ix://filament/unit/<name>` and a nullary variant raise nothing. | Unit | P0 | FR-147-AC-15 |
| TC-1887 | The vector documents OP-09, OP-10 and OP-20 of FSpec `model-option-type-vectors.json` (read by git ref), translated to a `2.0.0` IR, are accepted by the reader and by the extraction frontend's lift gate with no diagnostic, and OP-10 carries the option at a sequence `items`, map `values`, tuple position and variant payload. | Unit | P0 | FR-148-AC-1 |
| TC-1888 | Vectors OP-25 to OP-32 and OP-34 to OP-39 each raise exactly one `SCHEMA_VIOLATION` at the member the vector names (the type for an absent `inner`) and the lift gate refuses each. | Unit | P0 | FR-148-AC-2 |
| TC-1889 | Vectors OP-11 to OP-17 and OP-33 each raise exactly one `INVALID_OPTION_INNER` or `UNRESOLVED_OPTION_INNER` at `inner`. | Unit | P0 | FR-148-AC-3 |
| TC-1890 | Vectors OP-18, OP-19 and OP-41 each raise exactly one `INVALID_OPTION_PRESENCE` at the field's `presence`, and OP-20 raises nothing. | Unit | P0 | FR-148-AC-4 |
| TC-1891 | Vectors OP-21 to OP-24, OP-39 and OP-40 each raise exactly the one refusal FR-148 assigns at the member the vector names. | Unit | P0 | FR-148-AC-5 |
| TC-1892 | Vectors OP-01 to OP-08 read back through `Document::option_inner` and `Document::member_option` as the types the vectors state, and `a` and `b` name one `T` through two spellings. | Unit | P0 | FR-148-AC-6 |
| TC-1893 | The schema kind enumeration is exactly `scalar`, `record`, `enum`, `union`, `alias`, `sequence`, `map`, `reference`, `option` with a typed `inner` member, the extraction frontend's `Kind::Option` serializes as `option`, and a kind outside the enumeration is refused; the test fails if `option` is dropped. | Unit | P0 | FR-148-AC-1 |
| TC-1894 | `TypeDefinition` of `Kind::Option` serializes `kind` `option` and `inner`, `option_inner` returns the `inner`, and a record exposes none and serializes no `inner`. | Unit | P0 | FR-148-AC-7 |
| TC-1895 | A generation request whose IR declares an option value type is refused for every target with `unsupported` and one blocking `UNSUPPORTED_CONSTRUCT_SHAPE`; a request with none is unchanged. | Unit | P0 | FR-148-AC-8 |
| TC-1896 | Over FSpec OP-01 to OP-41 read by ref at fa6be9cd or later, the Rust reader gives admission and each rejection's code and located member through a documented mapping of its envelope to the Rust vector mapping. Accepted rows have no diagnostic; rejections have exactly one mapped canonical vector result, not necessarily one raw native diagnostic, preserving vector path and cause, published ABIs, and original code and path plus severity and blocking where exposed. Shape rows OP-23, OP-25 to OP-32 and OP-34 to OP-39 inspect the compiler INVALID_IR envelope's original schema errors and pointers when mapping to SCHEMA_VIOLATION. Every native schema diagnostic is retained and checked; only documented duplicate or ancestor representations of the same violation normalize, and any extra distinct violation fails. | Integration | P0 | FR-148-AC-9 |
| TC-1897 | A fixture-domain `Transition` record carrying a `guardExpression`, and a record of each type that declares operations carrying `operationExpressions` with a `pre` or `post` slot, validate against the declaration schemas; an expression of another kind and an unknown slot are refused | Unit | P1 | FR-143-AC-12 |
| TC-1898 | An artifact type's `data_schema` accepts an inline schema and a module-relative `.json` reference and refuses an ambiguous reference, a `digest`, an unsafe or non-`.json` path, an empty path and a non-object. | Unit | P0 | FR-149-AC-1 |
| TC-1899 | `lexicon`, `observable_verbs`, `vacuous_predicates`, `ambiguity_terms` and `property_idioms` accept their stated entry shapes and refuse a missing `definition`, a wrong member type, an unknown idiom `shape`, and an extra member on an ambiguity term only. | Unit | P0 | FR-149-AC-2 |
| TC-1900 | `grammar_severity` accepts `<grammar>:<check>` keys with `off`, `warning` or `error` and refuses a malformed key or an unknown level. | Unit | P0 | FR-149-AC-3 |
| TC-1901 | `verification_catalog` accepts a full entry and refuses a missing or blank `class`, an empty `name`, an undeclared member and wrongly typed `applicability` or `tooling`. | Unit | P0 | FR-149-AC-4 |
| TC-1902 | `traceability` accepts Rust attribute and Python decorator implementations in a full block and refuses mismatched syntax, syntax on markers, an undeclared member, an empty `section`, a malformed obligation source, relation, marker, status or document reference. | Unit | P0 | FR-149-AC-5 |
| TC-1903 | A locator `assert` accepts each of `optional_columns`, `max_rows`, `matches`, `choices`, `column_choices`, `column_patterns`, `from_vocabulary` and `column_vocabularies` and refuses a value of the wrong type. | Unit | P0 | FR-149-AC-6 |
| TC-1904 | An `edge_types` entry accepts boolean `composite` and `symmetric` and refuses a non-boolean. | Unit | P0 | FR-149-AC-7 |
| TC-1905 | `lint_rules` accepts the three `type`-tagged rules with a string `pattern` and refuses an untagged rule, an unknown `type`, an object `pattern` on any rule type, a `table_column_values` rule missing `column` or `allowed`, and a `section_body_pattern` rule missing `pattern`. | Unit | P0 | FR-149-AC-8 |
| TC-1906 | `plain_language_profiles`, `clause_sets` and `crosswalk_sets` are accepted and an undeclared profile member, a zero limit and a non-list `clause_sets` or `crosswalk_sets` are refused. | Unit | P0 | FR-149-AC-9 |
| TC-1907 | A required relation accepts `where: {field, values}` and refuses an extra `where` member, a missing `field` or `values`, an empty `values`, a blank `field` and a blank `values` entry. | Unit | P0 | FR-149-AC-10 |
| TC-1908 | Entries of `artifact_types`, `object_types` and `archetypes` accept `record_validation: {schema, locate_absence_at}` and each refuses a missing or empty `schema`, a missing or empty `locate_absence_at` and an unknown member. | Unit | P0 | FR-149-AC-11 |
| TC-1922 | Check the open record, required type, optional strings, UUID and date formats under Draft 2020-12. | Unit | P0 | FR-150-AC-1 |
| TC-1923 | Check edge targets, omitted and supplied verbs, malformed entries and extension keys. | Unit | P0 | FR-150-AC-2 |
| TC-1924 | Validate optional module pins, exact versions and profile ownership and values. | Unit | P0 | FR-150-AC-3 |
| TC-1925 | Pack the module, compare generated and embedded bytes, and refuse release drift. | Integration | P0 | FR-150-AC-4 |
| TC-1926 | Stage npm 0.1.0 and 0.1.1 from one source, compare the unchanged 1.0.0 contract and profile, and reject an incorrect baseline, malformed, prerelease or earlier npm version. | Integration | P0 | FR-150-AC-4, FR-150-AC-5 |
| TC-1819 | A `@relationship` whose decorator `category` disagrees with the loaded edge vocabulary's declared `category` for that verb is refused `EDGE_CATEGORY_MISMATCH` | Unit | P1 | FR-094-AC-16 |

## Option Permutation Matrix

| Test Case | Concern or State | Authority or Status | Projection or Gate | Expected Behavior |
|---|---|---|---|---|
| TC-006, TC-034 | authored knowledge | typed Markdown | generated schema or language type | Authority and derived view remain distinct |
| TC-006, TC-035 | runtime run | owning runtime store | Markdown report | Store is authoritative; report is derived |
| TC-049, TC-050 | semantic definition | stable semantic identity | file path or rendered view changes | Identity remains stable |
| TC-002 | current accepted decision | normative | no unresolved gate | Exactly one current normative status |
| TC-003, TC-036 | candidate mechanism | provisional | named resolution ticket | Candidate cannot be presented as final |
| TC-004 | superseded decision | historical | one current successor | History remains linked but non-normative |
| TC-037 | disruptive migration | blocked | unmet human gate | Cutover cannot be promoted |
| TC-061, TC-087 | suspected consumer | unknown | incomplete source evidence | Unknown remains explicit and lowers confidence |
| TC-061 | contract property | none or not-applicable | source proves absence or irrelevance | Explicit state is retained without inventing a value |
| TC-064, TC-067 | repeated definition | conflict or unknown | equivalence not proven | Fit is prohibited |
| TC-064 | representation-local definition | representation-local | semantic scope is intentionally local | No shared replacement is implied |
| TC-097, TC-121 | TypeSpec P0 capabilities pass under the ADR rule | recommended | owner decision | TypeSpec may be proposed, never self-promoted |
| TC-102, TC-128 | Official emitter output needs a workaround | partial with tracked defect | owner decision | Defect and workaround are retained; the source is not rejected |
| TC-100, TC-110 | concrete Protobuf interface | wire projection | explicit field mapping | Stable numbered projection may pass without becoming universal |
| TC-111 | recursive semantic graph | analytical projection | declared flattening/loss | Arrow remains derived and source/provenance linked |
| TC-137 | field state | required/optional | nullable/non-null/defaulted | Every valid combination retains a distinct semantic state |
| TC-143 | same semantic definitions | profile A/B | exports/targets/mappings differ | Definitions and stable identities remain byte-equivalent |
| TC-149, TC-154 | authored Markdown | byte/structure/semantic/lossy | mapping permits or forbids loss | Outcome and edit authority follow the selected profile |
| TC-155, TC-158 | concrete service boundary absent | Protobuf unselected | no descriptor mapping | Wire format remains absent without speculative generation |
| TC-167 | enum/record evolution | open/closed | preserve/ignore/reject unknown | Compatibility follows declared capability, not language default |
| TC-171, TC-172 | module known/unknown | dynamic/static consumer | preserve/reject/surface policy | Same identity graph, policy-specific handling |
| TC-203..205 | field multiplicity | `0..1` / `1..1` / `0..*` / `1..*` | nullable true/false, default none/semantic | Presence and multiplicity are each authored, never derived from one another; nullable and default stay independent |
| TC-204, TC-216 | collection flags | `ordered` / `unique` | upper absent or > 1 vs upper ≤ 1 | Flags allowed only on collections |
| TC-214, TC-215 | clause language | `filament` / `ocl` / `sysml` / `fretish` / `ns:name` | bare unknown token | Closed core set plus namespaced extension; bare unknown fails |
| TC-227, TC-228 | IR source dialect | `typespec` / `spec-bundle` | v1 JSON Schema URI constant | Frontend identity accepted; stale constant rejected with ADR-0005 citation |
| TC-256, TC-271 | `TypeRef.target` | `KernelScalar` member / `SemanticId` | with or without `decimal` policy | `Decimal` requires `decimal`; any other target forbids it; both lower without loss |
| TC-277 | `TypeRef.unit` | unit-allowed scalar / other scalar / `SemanticId` / `returns` | present or absent | Allowed only on `Integer`, `Decimal`, `Float32`, `Float64`, `Timestamp`, `Duration` fields |
| TC-250, TC-251 | closed enumerations | eleven keywords / seven categories | member vs non-member | Members accepted, non-members rejected by the emitted schema |
| TC-253, TC-264 | package version | `v1` / `v1` + independent addition or deliberate wire-form amendment | regenerate | Independent addition preserves all prior schemas; a wire-form amendment changes only owning and referenced helper schemas |
| TC-316 | field presence and nullability | `required` / `optional` | `nullable: true` / `nullable: false` | All four combinations are distinct normalized forms; neither is inferable from the other |
| TC-305, TC-309 | adapter answer | `supported` / `unsupported` / `unavailable` | declared in the case or the registry, or undeclared | Declared `unsupported` and registry-declared `unavailable` are recorded; every undeclared answer fails |
| TC-296 | compatibility change | optional addition / required addition / removal | consumer policy preserving, rejecting, or absent | Most restrictive classification wins, an optional addition is additive only under a preserving policy, and every contributing change is named |
| TC-312 | adapter pointer scheme | `pointerCompatible: true` / `false` | matching or mismatched locus | The pointer is compared only for a compatible adapter; a wrong locus always fails |
| TC-333, TC-336 | IR production route | programmatic / CLI / `tsp --emit` | same entrypoint and generator | All three routes produce the same IR document |
| TC-338, TC-339 | generator identity | caller-supplied / defaulted | spike replay or production build | The stamped identity follows the caller, never the call site |
| TC-341, TC-386 | `baseDir` | repository root / another directory | same entrypoint | Loci are relative to the declared base, never to an ambient cwd |
| TC-357 | field state | required / optional / nullable | Rust and TypeScript backends | Optional and nullable reach `Option<…>`; TypeScript uses `?` |
| TC-372, TC-374 | committed Rust lockfile | present / absent | `--check` mode or generate mode | Present lockfile is seeded; absent lockfile fails `--check` and generates once otherwise |
| TC-437, TC-598 | field state | collection / single-valued × optional / required | nullable true/false, default none/semantic/migration | TypeSpec derives presence from explicit `@presence` or syntactic optionality. Authored multiplicity, nullability, and default kind are independent of presence. |
| TC-438, TC-599 | collection flags | `ordered` / `unique` | collection vs single-valued property | Both flags are required on every multiplicity; a producer clamps them to `false` on a single-valued property, and passes through a declared value on an actual collection |
| TC-433, TC-600 | structural kind | scalar / alias / record / sequence / map / enum / union / reference | constraint keyword applicability | Every kind lowers once by first-match precedence; an inapplicable keyword is refused, not coerced |
| TC-400, TC-601 | frontend dialect | `typespec` implemented / `spec-bundle` unimplemented | shared fixture harness | Implemented dialects are compared; the unimplemented one is named, not guessed |
| TC-527, TC-602 | enum member addition | consumer policy `reject` / `surface` / `preserve` | consumer evidence current / stale / unknown | Disposition follows declared policy and evidence, never a language default |
| TC-466, TC-618 | version constraint | exact / caret | one or two search directories offering candidates | Highest satisfying version wins; the earlier declared directory breaks a tie |
| TC-760, TC-778 | field state | `presence` required / optional | `nullable` true / false | All four combinations are four distinct rendered forms and four distinct runtime decisions |
| TC-762, TC-782 | `unknownPolicy` | `preserve` / `reject` / `surface` | one undeclared member in the payload | Carried through unchanged, rejected at its own pointer, or surfaced without failing the value |
| TC-755 | IR structural kind | scalar / record / enum / union / alias / sequence / map / reference | the declared rendering table | Each kind renders once by its declared form; an unhandled kind fails the renderer's contract test |
| TC-745, TC-747 | generation target | `typescript` implemented / `rust`, `python-pydantic-v2`, `python-dataclass`, `json-schema` declared-unimplemented | `generateTarget` | The implemented target generates; each other names its owning issue and emits nothing |
| TC-760 | field multiplicity | `upper` absent / `upper` = 1 / `upper` > 1 | rendered property type | Absent or greater than one renders a readonly array; exactly one renders a scalar property |
| TC-784 | `defaultKind` | `none` / `semantic` / `representation` / `migration` | property absent at validation | Only a `semantic` default is applied; the other two belong to the representation layer |
| TC-817, TC-822 | adapter answer | `supported` / `unsupported` / `unavailable` | registry `status` and the case's own `unsupportedBy` | An available slot must answer `supported`; every other answer must be declared or the run fails |
| TC-803 | `REFERENCE_POLICY` | `strict` / `open` | a `reference` target no type, import, or selected package graph export supplies | `UNRESOLVED_TYPE_REF` or no diagnostic; the constant is the only line that differs between the runs |
| TC-779 | field presence and member state | `required` / `optional` | absent / `null` / explicitly `undefined` / a conforming value | Six accept-or-reject decisions; absent and explicitly `undefined` never collapse into one another |
| TC-782 | `unknownPolicy` against structural kind | `preserve` / `reject` / `surface` | `record` / `union` / `map` | Only a `record` carries a validation effect; the other kinds record the policy in metadata and validate identically |
| TC-781 | constraint subject after alias resolution | `string` / `bytes` / `integer` / `number` / `duration` | `minLength` / `maxLength` / `min` / `max` | Length counts code points for a `string` and decoded octets for `bytes`; an ordering keyword on a `duration` is a representability loss |
| TC-645, TC-646 | IR type definition | one of the eight structural kinds, nine kernel scalars | Rust declaration form | Each kind and scalar takes exactly its mapping-table row; no fallback exists |
| TC-647, TC-648 | field shape | collection x nullable x presence x bounded | composed Rust type | The three axes compose independently; absent, null and empty stay distinct |
| TC-650 | unknown member | reject / preserve / surface | deserialization outcome | Refused, retained silently, or retained with one non-blocking diagnostic |
| TC-653 | field default | none / semantic / representation / migration | serde default | Only a semantic default reaches the wire boundary; the other two stay metadata |
| TC-677, TC-678 | constraint keyword | one of eleven | resolved subject kind or scalar | Applicable pairs generate a check; inapplicable pairs are refused, never dropped |
| TC-679, TC-680 | ECMA-262 pattern | expressible / proved / unsupported | generated matcher, hand-written validator, or refusal | Exactly one of three outcomes; there is no unvalidated fourth |
| TC-698, TC-703 | conformance case | supported / unsupported-by-declaration | adapter answer | A supported case is judged against the oracle; a declared-unsupported case is unmet, never a pass |
| TC-854, TC-899 | `pydantic_v2.BaseModel` | qualified | full profile | Constraints, closure, aliases, and discriminated unions all retained |
| TC-854, TC-899 | `pydantic_v2.dataclass` | qualified | full profile | Same retention as `BaseModel`; the union renders as an annotated alias rather than a root model |
| TC-854, TC-900 | `dataclasses.dataclass` | not qualified | full profile | Every constraint, format, alias, closure, and discriminator dropped; static shape only |
| TC-854, TC-932 | `typing.TypedDict` | not qualified | full profile | Closure and aliases retained, constraints and formats dropped, and no runtime validation exists |
| TC-854, TC-930 | `msgspec.Struct` | qualified with conditions | full profile | Constraints and tagged unions retained; formats, closure, and pattern-keyed maps recorded as gaps |
| TC-865 | sealed object schema | `unevaluatedProperties` only | preparation pass applied | Generated model is closed |
| TC-865 | sealed object schema | `unevaluatedProperties` only | preparation pass skipped | Generated model is open, which is the defect the pass closes |
| TC-856, TC-865 | open object schema | `additionalProperties` absent | `--extra-fields` not declared | Generated model stays open, so closure is decided by the schema and not by a blanket flag |
| TC-856 | non-nullable field with a default | `--strict-nullable` declared | Pydantic family | Renders `T` rather than `T | None`, so no null the contract forbids is admitted |
| TC-1220, TC-1302 | typed declaration | table form, in its own bundle root | `ARTIFACT_NOT_LOWERED` disposition `warning` | Lowered; bytes identical to the fence-form root under the same module |
| TC-1220, TC-1302 | typed declaration | `sysml` fence form, in its own bundle root | `ARTIFACT_NOT_LOWERED` disposition `warning` | Lowered; bytes identical to the table-form root |
| TC-1209, TC-1228 | legacy free-column table | engine reason `legacy-form` | `ARTIFACT_NOT_LOWERED` disposition `warning` | No record; one non-blocking diagnostic; document written, exit 0 |
| TC-1228, TC-1260 | legacy free-column table | engine reason other than `legacy-form` (`both-forms`, `missing`) | `ARTIFACT_NOT_LOWERED` disposition `error` | No record; blocking diagnostic; diagnostics sidecar only, exit 1 |
| TC-1295 | `--module` count | one module root | `lift` | Bundle loaded under exactly that module; exit 0 |
| TC-1256, TC-1295 | `--module` count | two module roots | `lift` | source and package blocks unchanged when module arguments swap, without digest members |
| TC-1296 | `--module` count | zero | `lift` | Exit 2 naming the missing option; no ambient module location is tried |
| TC-1268, TC-1296 | diagnostic set | at least one blocking, lift not refused | `lift` | Diagnostics sidecar written and nothing else; pre-existing output unchanged; exit 1 |
| TC-1268, TC-1341 | diagnostic set | non-blocking only | `lift` | Document and two sidecars written, diagnostics reported on stderr, exit 0 |
| TC-1296, TC-1340 | refusal before lowering | `MODULE_*`, `BUNDLE_UNIDENTIFIED`, `DUPLICATE_ARTIFACT_ID`, `OUTPUT_UNWRITABLE`, or a malformed option | `lift` | No file written; exit 2 |
| TC-1263, TC-1262 | engine diagnostic severity | `advisory` / `warning` / `error` | `ENGINE_DIAGNOSTIC` mapping | `info` non-blocking / `warning` non-blocking / `error` blocking; never dropped or re-ranked |
| TC-1295, TC-1341 | `lift` sidecar options | `--diagnostics` given or absent | `lift` | Given: the sidecar is written at the named path instead; absent: at `<out>.diagnostics.json`; always written on a non-blocking lift |
| TC-1290, TC-1291 | shared case dialects | `spec-bundle: null` with an issue #87 reason (`records-and-scalars`, both source trees present) / `spec-bundle: null` with a `scalar` reason (three existing cases) | parity projection | Zero two-dialect cases until issue #87 decides a shared identity rule; single-dialect cases recorded with their reason, never compared on a remainder |
| TC-1290, TC-1291 | shared case dialects | both dialects non-null (`records-and-scalars`, both source trees present) / `spec-bundle: null` with a `scalar` reason (three existing cases) | parity projection | Exactly one two-dialect case, compared byte for byte after `normalized` under the shared identity rule (issue #87, CR-087-1); single-dialect cases recorded with their reason, never compared on a remainder |

## Constraint Boundary Tests

| Constraint | Boundary Type | Test Value | Test Case | Expected |
|---|---|---|---|---|
| FR-001-CON-1 | Allowed | Root index and repository artifacts only | TC-001, TC-044 | Pass without chat history |
| FR-001-CON-1 | Prohibited | Decision requires prior chat context | TC-044 | Fail review |
| FR-003-CON-1 | Allowed | Quire parses, validates, extracts, and byte-splices Markdown | TC-010 | Pass architecture review |
| FR-003-CON-1 | Prohibited | Quire renders templates or generates language packages | TC-010 | Fail architecture review |
| FR-003-CON-2 | Allowed | Consumer owns an adapter over a shared versioned contract | TC-012 | Pass architecture review |
| FR-003-CON-2 | Prohibited | Consumer forks a shared semantic contract as canonical | TC-012 | Fail architecture review |
| FR-007-CON-1 | Allowed | Avro retained while a known consumer remains | TC-025 | Pass compatibility review |
| FR-007-CON-1 | Prohibited | Avro removed before all consumers pass cutover | TC-025 | Fail compatibility review |
| FR-007-CON-2 | Allowed | High corpus failure pauses promotion | TC-028 | Hold gate remains closed |
| FR-007-CON-2 | Prohibited | Contract weakens automatically after high failure | TC-028 | Fail safety review |
| NFR-004 | Allowed | Two validations of identical pinned inputs produce byte-equivalent normalized evidence | TC-083 | Pass reproducibility gate |
| NFR-004 | Prohibited | A repeated validation changes ordering or content | TC-083 | Fail reproducibility gate |
| NFR-005 | Allowed | Audit-only files are added in `filament-core-data` | TC-079 | Pass read-only gate |
| NFR-005 | Prohibited | An examined schema, DTO, migration, corpus file, or catalog pin changes | TC-078..080 | Fail read-only gate |
| NFR-006 | Allowed | Exact pinned spike dependency and isolated generated output | TC-089, TC-113 | Pass reproducibility gate |
| NFR-006 | Prohibited | Spike overwrites the Avro schema, generated package, or consumer | TC-124 and review inspection | Refuse the change in review |
| NFR-007 | Allowed | P0 limitation remains partial/fail with consequence and cost | TC-119..121, TC-126 | Pass evidence review |
| NFR-007 | Prohibited | Requirement or pass rule is weakened after an adverse result | TC-121, TC-126 | Fail evidence review |
| FR-019-CON-1 | Allowed | Source adapter preserves exactly source and package semantics | TC-132 | Pass semantic-origin check |
| FR-019-CON-1 | Prohibited | Adapter invents role, default, identity, or constraint | TC-132 | Fail IR construction |
| FR-019-CON-2 | Allowed | Known source and IR contract versions | TC-133 | Continue to target validation |
| FR-019-CON-2 | Prohibited | Unknown source or IR version | TC-133 | Diagnostic and zero target output |
| FR-020-CON-1 | Allowed | Target identifier changes while stable identity stays fixed | TC-138 | Non-semantic or target-local change |
| FR-020-CON-1 | Prohibited | Generated identifier becomes semantic identity | TC-138 | Fail identity validation |
| FR-020-CON-2 | Allowed | Unsupported feature is rejected or declared lossy | TC-140, TC-162 | Explicit outcome |
| FR-020-CON-2 | Prohibited | Unsupported feature coerces silently | TC-140, TC-162 | Fail target conformance |
| NFR-008 | Allowed | Same lock and tools under different paths/locales | TC-177..180 | Byte-identical normalized output |
| NFR-008 | Prohibited | Network, host path, or ordering changes output | TC-177..180 | Fail reproducibility gate |
| NFR-010 | Allowed | Writes remain in a new regular-file output root | TC-185 | Pass sandbox check |
| NFR-010 | Prohibited | Traversal, symlink, template, or option escapes sandbox | TC-185, TC-187 | Reject with source-located diagnostic |
| FR-027-CON-2 | Prohibited | `unit` on a record-typed field | TC-207 | Fail validation, never drop the unit |
| FR-027 multiplicity | Min | `lower: 0`, `upper: 0` | TC-206 | Valid empty-only multiplicity (positive case in the same test) |
| FR-027 flags | Prohibited | `ordered: true` on `1..1` | TC-237 | Fail validation at the field locus |
| FR-027 multiplicity | Below min | `lower: -1` | TC-206 | Fail validation |
| FR-027 multiplicity | Inverted | `lower: 2`, `upper: 1` | TC-206 | Fail validation at the field locus |
| FR-028-CON-1 | Allowed | v1 document without the three arrays | TC-217 | Read as empty |
| FR-028-CON-2 | Prohibited | Parsed clause AST property in the schema | TC-214 | Schema inspection fails |
| FR-029-CON-1 | Allowed | Every v1 fixture keyword in the closed set | TC-224 | Pass |
| FR-029-CON-1 | Prohibited | v1 fixture keyword outside the closed set with no recorded correction | TC-224 | Fail |
| FR-029-CON-2 | Allowed | Keyword added to the enumeration | TC-225 | Classified additive |
| FR-029-CON-2 | Prohibited | Keyword removed or operand retyped | TC-225 | Classified breaking |
| FR-029 operands | Min | `minLength: 0` | TC-219 | Valid |
| FR-029 operands | Below min | `minLength: -1` | TC-221 | Fail validation |
| FR-029 applicability | Prohibited | `minLength` on `integer`, `min` on `record` | TC-244 | Fail validation at the constraint locus |
| FR-030 contractVersion | Allowed | `"2.0.0"` | TC-227 | Pass under the single schema file |
| FR-030 contractVersion | Prohibited | `"1.3.0"`, `"0.9.0"` | TC-246 | Fail before emission |
| FR-031-CON-1 | Allowed | Grammar under `packages/semantic-core/` | TC-254 | Pass |
| FR-031-CON-1 | Prohibited | `spikes/` importing the grammar | TC-254 | Fail |
| FR-031-CON-2 | Prohibited | Property typed `unknown` or `Record<unknown>` | TC-252 | Fail static scan |
| FR-032-CON-1 | Allowed / Prohibited | Member added / member removed | TC-260 | additive / breaking |
| FR-033-CON-1 | Allowed | Same toolchain on two hosts | TC-264 | Byte-identical |
| FR-033-CON-2 | Prohibited | Normalization weakened instead of removed | TC-266 | Fail review |
| FR-034-CON-1 | Prohibited | Grammar property with no lowering row | TC-267 | Fail completeness |
| FR-034 UnitSymbol | Allowed | `kg`, `m/s`, `ms`, `10*3.m` | TC-270 | Pass |
| FR-034 UnitSymbol | Prohibited | ``, `k g`, `kg²` | TC-270 | Fail pattern |
| Multiplicity (grammar) | Inverted | `lower: 1, upper: 0` | TC-277 | Reader rejects at the declaration |
| Multiplicity (grammar) | Min / Below min | `lower: 0` / `lower: -1` | TC-263 | Pass / fail `Multiplicity.json` |
| FR-030-CON-2 | Prohibited | Manifest and target-contract enumerations diverge | TC-230 | Schema inspection fails |
| FR-035-AC-6 minimization budget | Max / Above max | 64 `ops` nodes / 65 `ops` nodes | TC-285 | Pass / fail the corpus gate |
| FR-036 single violation | Allowed / Prohibited | one seeded violation / two seeded violations | TC-290 | Exactly one oracle diagnostic / gate fails |
| FR-036 expansion depth | Max / Above max | acyclic alias chain of 256 / of 257 | TC-292 | Verdict returned / `DEPTH_LIMIT_EXCEEDED` at the exceeding node |
| FR-037 divergence `reviewBy` | Allowed / Reported | a future date / a past date | TC-306 | Audit target silent / audit target reports the entry |
| FR-038-AC-1 class coverage | Min / Below min | four classes, or three plus a justified `notApplicable` / three unjustified | TC-314 | Pass / fail naming the row and the missing class |
| FR-039-AC-3 mutation score | Min / Below min | every catalogued mutation detected / one undetected | TC-628 | Pass / fail naming the mutation |
| FR-041 export set | Min / Above max | Exactly six exports / a seventh export | TC-331, TC-332 | Pass / fail the export-set assertion |
| FR-041-CON-4 | Prohibited | Any added `dependencies` entry | TC-347, TC-394 | Dependency inspection fails |
| FR-042-CON-1 | Allowed | Backends recorded as representative-slice-only | TC-358 | Inventory test passes |
| FR-042-CON-1 | Prohibited | A backend described as production-qualified | TC-358 | Inventory test fails |
| FR-042-CON-4 | Prohibited | Any regenerated issue #4 golden | TC-359 | Review rejects a rebaseline |
| FR-042 base chain | Min / Above max | Declared base present / absent, and a cycle | TC-353, TC-354 | Pass / throw naming the base or the cycle |
| FR-043-CON-1 | Allowed | A schema with none of the three forbidden keys | TC-364 | Adapter returns the normalized document |
| FR-043-CON-1 | Prohibited | `x-python-import`, `customTypePath`, `default_factory`, nested or top level | TC-362, TC-363 | Adapter throws naming the key |
| FR-044-CON-1 | Allowed | One changed retained-evidence field | TC-371, TC-384 | Retained-evidence diff passes |
| FR-044-CON-1 | Prohibited | Any second changed retained-evidence byte | TC-371, TC-384 | Retained-evidence diff fails |
| FR-044-CON-2 | Prohibited | The runner regenerates a committed `Cargo.lock` | TC-372, TC-373 | Lockfile seeding checks fail |
| FR-044-CON-3 | Prohibited | Any `file:` or `link:` dependency specifier | TC-376, TC-388 | Dependency inspection fails |
| FR-046-AC-6 | Allowed | `@multiplicity(0)` and `@multiplicity(0, 0)` | TC-603 | Bounds accepted at the lower boundary |
| FR-046-AC-7 | Prohibited | `@multiplicity(2, 1)` | TC-438 | `INVALID_MULTIPLICITY` at the decorator locus |
| FR-053-AC-4 | Allowed | `@minLength(0)` | TC-604 | `minLength` operand `0` emitted |
| FR-053-AC-4 | Prohibited | A negative length operand | TC-604 | `INVALID_DECORATOR_ARGUMENT`, no constraint emitted |
| FR-049-AC-8 | Allowed | `maxDiagnostics` of 1 | TC-605 | One diagnostic plus `DIAGNOSTIC_LIMIT_REACHED` |
| FR-049-AC-8 | Prohibited | `maxDiagnostics` of 0 | TC-605 | Refused below the schema minimum, exit `2` |
| NFR-020-AC-1 | Allowed | Graph depth equal to `maxDepth` | TC-606 | Compile completes |
| NFR-020-AC-1 | Prohibited | Graph depth one past `maxDepth` | TC-606 | Blocking limit diagnostic naming the limit |
| NFR-020-AC-9 | Allowed | Input of exactly `maxInputBytes` | TC-607 | Document parsed |
| NFR-020-AC-9 | Prohibited | Input one byte over `maxInputBytes` | TC-607 | Blocking limit diagnostic, no parse |
| FR-049-AC-10 | Allowed | A 120-character input string in a message | TC-608 | String survives intact |
| FR-049-AC-10 | Prohibited | A 121-character input string in a message | TC-608 | String truncated to 120 characters |
| FR-052-CON-1 | Allowed | Exactly fifteen exported symbols | TC-563 | Export-set assertion passes |
| FR-052-CON-1 | Prohibited | A sixteenth exported symbol | TC-563 | Export-set assertion fails |
| FR-053-CON-2 | Allowed | Exactly fifteen declared decorators | TC-412 | Vocabulary assertion passes |
| FR-053-CON-2 | Prohibited | A sixteenth declared decorator | TC-412 | Vocabulary assertion fails |
| FR-063-CON-6 | Allowed | Exactly fifteen exported symbols on the narrow build interface | TC-753 | Export-set assertion passes |
| FR-063-CON-6 | Prohibited | A sixteenth exported symbol | TC-753 | Export-set assertion fails |
| FR-065-AC-1 | Allowed | Exactly the seven declared generated files | TC-766 | File-set assertion passes |
| FR-065-AC-1 | Prohibited | An eighth emitted path | TC-766 | File-set assertion fails |
| FR-064-AC-8 | Allowed | `multiplicity.upper` of `1` | TC-760 | Scalar property, not an array |
| FR-064-AC-8 | Allowed | `multiplicity.upper` of `2` | TC-760 | `readonly` array property |
| FR-066-AC-5 | Allowed | `minLength` operand `0` against the empty string | TC-780 | Accepted |
| FR-066-AC-5 | Prohibited | A string one code point past `maxLength` | TC-780 | The constraint's own `diagnosticCode` at the field's pointer |
| FR-066-AC-5 | Allowed | A value equal to `min`, and a value one step past `exclusiveMin` | TC-780 | Accepted |
| FR-066-AC-5 | Prohibited | A value equal to `exclusiveMin`, and a value one step below `min` | TC-780 | The constraint's own `diagnosticCode` at the field's pointer |
| FR-066-CON-4 | Allowed | A value nested exactly to the generated validator's declared depth limit | TC-785 | Accepted |
| FR-066-CON-4 | Prohibited | A value nested one level past that limit | TC-785 | Exceeded-depth code; the validator terminates rather than recursing |
| FR-068-AC-2 | Prohibited | A `multiplicity` whose `upper` is below its `lower` | TC-796 | `INVALID_MULTIPLICITY` at the multiplicity pointer |
| FR-068-AC-2 | Prohibited | An `enumValues` operand carrying an empty `values` array | TC-796 | `SCHEMA_VIOLATION` below the published minimum |
| FR-068-AC-14 | Allowed | A document producing exactly `maxDiagnostics` findings | TC-805 | Every finding returned, no truncation |
| FR-068-AC-14 | Prohibited | A document producing one finding past `maxDiagnostics` | TC-805 | Bounded answer naming the limit, with no throw |
| FR-069-AC-6 | Prohibited | A non-finite number in a document being canonicalized | TC-810 | Named refusal rather than a serialized value |
| FR-066-AC-20 | At bound | A `bytes` subject at `maxLength` 3 given `AQID`, a four-character base64 string decoding to exactly three octets | TC-781 | Accepted; the octet count, not the character count, is the measured length |
| FR-066-AC-20 | Above max | The same subject given a base64 string decoding to four octets | TC-781 | Rejected with that constraint's own `diagnosticCode` |
| FR-066-AC-21 | Above max | An `integer` subject given `Number.MAX_SAFE_INTEGER + 2` | TC-781 | Rejected with its own structural code rather than accepted as a `number` |
| FR-066-AC-21 | Boundary | An `integer` subject given `-0` where it accepts `0` | TC-781 | Accepted, and canonicalizing to the same bytes as `0` |
| FR-068-AC-22 | At bound | A document nested to the declared depth of 256 | TC-805 | Admitted, because the bound is the corpus's declared 256 and not the compiler's `DEFAULT_LIMITS` of 128 |
| FR-068-AC-22 | Above max | The same document nested to 257 | TC-805 | `DEPTH_LIMIT_EXCEEDED`, and a cycle at the same depth reports `ALIAS_CYCLE` instead |
| FR-054-CON-1 | Allowed | Every construct has a mapping row | TC-655 | Generation proceeds |
| FR-054-CON-1 | Prohibited | A construct has no row | TC-656 | UNSUPPORTED_CONSTRUCT, zero files |
| FR-054-CON-2 | Allowed | A degraded type at a position the table declares | TC-694 | Scan passes |
| FR-054-CON-2 | Prohibited | String substituted for a constrained scalar | TC-694, TC-729 | Scan fails naming the declaration |
| FR-054-CON-4 | Allowed | serde as the sole runtime dependency | TC-655 | Manifest inspection passes |
| FR-054-CON-4 | Prohibited | A second runtime dependency | TC-655, TC-689 | Manifest inspection fails |
| FR-055-CON-1 | Allowed | Distinct identities derive distinct identifiers | TC-664 | Generation proceeds |
| FR-055-CON-1 | Prohibited | Two identities derive one identifier | TC-662 | NAME_COLLISION, zero files |
| FR-056-CON-3 | Allowed | Emitted manifest carries publish = false | TC-667, TC-741 | Gate passes |
| FR-056-CON-3 | Prohibited | Emitted manifest omits publish = false | TC-741 | Gate fails |
| FR-056-CON-5 | Boundary | outputRoot containing a parent segment | TC-675 | Refused before any write |
| FR-057-CON-2 | Allowed | Pattern inside the supported subset | TC-681 | Matcher generated |
| FR-057-CON-2 | Prohibited | Pattern relaxed to make it compile | TC-680, TC-687 | UNSUPPORTED_PATTERN, zero files |
| FR-057-CON-3 | Boundary | Proved validator perturbed by one rule | TC-688 | Differential harness fails naming the input |
| FR-057-CON-4 | Boundary | Pattern and subject at the step bound | TC-684 | Bound-exceeded error, never a hang |
| FR-058-CON-1 | Prohibited | Diagnostic constructed from an unregistered entry | TC-691 | Construction throws |
| FR-058-CON-3 | Boundary | Message echoing a 10000-character member | TC-696 | Truncated at 120 code points |
| FR-059-CON-1 | Prohibited | Rust reader reaches the oracle or the compiler reader | TC-704 | Static scan fails |
| FR-059-CON-2 | Allowed | The original adapter change touches only the conformance files it names | TC-709 | Review confirms scope |
| FR-059-CON-2 | Prohibited | The original adapter change also touches an unrelated conformance file | TC-709 | Review rejects the scope expansion |
| FR-059-CON-3 | Prohibited | A case answered with a fabricated verdict or omitted | TC-699, TC-703 | Reported as missing-answer or failure |
| FR-060-CON-1 | Prohibited | Golden check compares a file to itself | TC-714, TC-715 | Check regenerates into a scratch directory |
| FR-061-CON-1 | Prohibited | Any registry contact during package or build | TC-724 | Offline run fails the step |
| FR-062-CON-2 | Boundary | Mutation harness run to completion | TC-730 | Working tree unchanged |
| FR-072-CON-1 | Allowed | Installed generator above the derived floor | TC-845, TC-846 | Advisory gate passes |
| FR-072-CON-1 | Prohibited | Installed generator 0.63.0, the last version inside GHSA-5578-w22f-pfx9 | TC-847 | Advisory gate fails naming the advisory |
| FR-072-CON-1 | Boundary | Installed generator 0.64.0, the first patched version | TC-848 | Advisory gate passes |
| FR-072-CON-1 | Boundary | Installed generator 0.63.9, below the floor and outside both published ranges | TC-848 | Advisory gate fails on ordered comparison |
| FR-072-CON-4 | Prohibited | Generator distribution absent | TC-849 | Gate fails with a provisioning message rather than skipping |
| FR-073-CON-2 | Allowed | A profile declaring only reviewed options | TC-855, TC-857 | Profile gate passes |
| FR-073-CON-2 | Prohibited | A profile declaring `--custom-template-dir` | TC-857 | Profile gate fails naming the option |
| FR-073-CON-1 | Prohibited | A profile declaring `--extra-fields forbid` or `--use-missing-sentinel` | TC-856 | Profile gate fails; closure and absence are schema decisions, not flags |
| FR-075-CON-2 | Allowed | A schema with no executable extension key | TC-876 | Guard admits |
| FR-075-CON-2 | Prohibited | A schema carrying any of the five executable keys at any depth | TC-873 | Guard refuses naming the key and pointer |
| FR-075-CON-3 | Prohibited | An option token the guard does not recognise | TC-878 | Guard refuses rather than passing it through |
| FR-076-CON-5 | Boundary | An input set of exactly the declared maximum size | TC-887 | Generation proceeds |
| FR-076-CON-5 | Prohibited | An input set one byte over the declared maximum | TC-887 | Fails naming the limit before any spawn |
| FR-076-CON-5 | Boundary | A generation finishing just inside the declared timeout | TC-886 | Generation proceeds and the scratch root is removed |
| FR-076-CON-5 | Prohibited | A generation exceeding the declared timeout | TC-886 | Subprocess terminated, then killed after the grace period |
| FR-077-CON-1 | Prohibited | A `gaps.json` row disposing a gap to a hand-written generator with no reviewed decision | TC-905 | Gate fails |
| FR-078-CON-1 | Allowed | `Any` at a `true`-schema position | TC-909 | Classified sanctioned |
| FR-078-CON-1 | Prohibited | `Any` at a constrained position | TC-908 | Classified degraded and refused in enforcing mode |
| FR-078-CON-2 | Prohibited | A generated module importing outside the allow-list | TC-912 | Inspection refuses naming the import |
| FR-080-CON-1 | Prohibited | A `type: ignore` in generated or example source | TC-928 | Static gate fails |
| FR-079-CON-1 | Prohibited | A generated path added to a published manifest | TC-924, TC-925 | Packaging gate fails |
| NFR-031-AC-6 | Allowed | A bundle one document under `maxDocuments` | TC-1305 | Lift proceeds |
| NFR-031-AC-6 | Boundary | A bundle of exactly `maxDocuments` documents | TC-1305 | Lift proceeds |
| NFR-031-AC-6 | Prohibited | A bundle one document over `maxDocuments` | TC-1305 | One blocking `LIMIT_MAX_DOCUMENTS` naming the file's value; no document |
| NFR-031-AC-6 | Allowed | A document one byte under `maxDocumentBytes` | TC-1305 | Lift proceeds |
| NFR-031-AC-6 | Boundary | A document of exactly `maxDocumentBytes` | TC-1305 | Lift proceeds |
| NFR-031-AC-6 | Prohibited | A document one byte over `maxDocumentBytes` | TC-1305 | One blocking `LIMIT_MAX_DOCUMENT_BYTES` at that document |
| NFR-031-AC-6 | Allowed | A record one field under `maxFieldsPerRecord` | TC-1305 | Lift proceeds |
| NFR-031-AC-6 | Boundary | A record of exactly `maxFieldsPerRecord` fields | TC-1305 | Lift proceeds |
| NFR-031-AC-6 | Prohibited | A record one field over `maxFieldsPerRecord` | TC-1305 | One blocking `LIMIT_MAX_FIELDS_PER_RECORD` at that document |
| NFR-031-AC-6 | Allowed | A clause fence one byte under `maxClauseBytes` | TC-1305 | Lift proceeds |
| NFR-031-AC-6 | Boundary | A clause fence of exactly `maxClauseBytes` | TC-1305 | Lift proceeds |
| NFR-031-AC-6 | Prohibited | A clause fence one byte over `maxClauseBytes` | TC-1305 | One blocking `LIMIT_MAX_CLAUSE_BYTES` at the fence |
| NFR-031-AC-6 | Allowed | A bundle tree one level under `maxDepth` | TC-1305 | Lift proceeds |
| NFR-031-AC-6 | Boundary | A bundle tree of exactly `maxDepth` | TC-1305 | Lift proceeds |
| NFR-031-AC-6 | Prohibited | A bundle tree one level over `maxDepth` | TC-1305 | One blocking `LIMIT_MAX_DEPTH`; terminates within 512 MiB and 30 s |
| FR-093-AC-3 | Allowed | Multiplicity `1` | TC-1222 | `{lower: 1, upper: 1}`, `presence: required` |
| FR-093-AC-3 | Allowed | Multiplicity `0..1` | TC-1222 | `{lower: 0, upper: 1}`, `presence: optional` |
| FR-093-AC-8 | Allowed | Properties field with `0..*` and explicit required presence | TC-1227 | `lower: 0`, `upper` absent, `presence: required`, and no loss at the row |
| FR-093-AC-8 | Allowed | Properties field with `1..*` and explicit optional presence | TC-1227 | `lower: 1`, `upper` absent, `presence: optional`, and no loss at the row |
| FR-093-AC-8 | Allowed | Field or operation parameter with `0..*` or `*` and no explicit presence | TC-1227 | `lower: 0`, `upper` absent, `presence: optional`, and one `required-collection-presence` loss at the row |
| FR-093-AC-8 | Allowed | Field with `1..*` and no explicit presence | TC-1227 | `lower: 1`, `upper` absent, `presence: required` |
| FR-094-AC-1 | Boundary | A frontmatter relationship, which authors no bound | TC-1231 | `multiplicity {1,1}` always; no suffix grammar exists on the frontmatter axis |
| FR-093-AC-13 | Prohibited | One field row carrying `min` twice | TC-1334 | `DUPLICATE_CONSTRAINT` at that row, blocking |
| FR-093-AC-13 | Allowed | Two fields `versionNumber` and `version_number` each carrying `min` | TC-1334 | Distinct codes `…VERSIONNUMBER_MIN` and `…VERSION_NUMBER_MIN`; no diagnostic, because the shared rule (issue #87) does not split a case boundary |
| FR-093-AC-13 | Prohibited | A field `_tmp` on one record | TC-1334 | `UNSLUGGABLE_NAME` at that row, blocking; the name is outside the member-name rule, and the declaring artifact lifts to no definition |
| FR-096-AC-11 | Boundary | A 100-character type token in a diagnostic | TC-1269 | Token appears whole; no truncation mark |
| FR-096-AC-11 | Prohibited | A 101-character type token in a diagnostic | TC-1269 | Token truncated with `…`; message at most 120 characters |
| FR-096-AC-11 | Prohibited | A 4000-character type token in a diagnostic | TC-1269 | Message at most 120 characters |

## State Transition Matrix

| Initial State | Event | Required State | Test Case |
|---|---|---|---|
| provisional | named evidence gate passes and decision is accepted | normative | TC-002, TC-003 |
| provisional | evidence gate has not passed | provisional | TC-003, TC-036 |
| normative | successor ADR is accepted | historical with one current successor | TC-004 |
| historical chain | a successor points to its predecessor | validation failure | TC-053 |
| blocked migration | all named gates pass and a human promotes it | eligible for later implementation | TC-037 |
| pinned input | pre-sign-off refresh finds no contract-affecting drift | evidence remains current | TC-058, TC-075 |
| pinned input | pre-sign-off refresh finds contract-affecting drift | affected evidence invalid until refreshed | TC-058, TC-075 |
| suspected consumer | source evidence confirms consumer | known consumer with revised confidence | TC-087 |
| suspected consumer | evidence remains inconclusive | explicit unknown with consequence | TC-061, TC-087 |
| TypeSpec candidate | P0 capabilities pass under the ADR rule | recommended, still provisional | TC-119..120 |
| TypeSpec candidate | official emitter defect found | partial with tracked defect | TC-128 |
| provisional ADR-0004 | owner records the decision | historical; ADR-0005 normative | TC-121, TC-122, TC-129 |
| proposed v1 contract | owner records the structural-source decision (ADR-0005) | contract becomes eligible for merge, not implementation | TC-130, TC-199 |
| package graph | successful deterministic resolution | immutable resolved graph | TC-141 |
| package graph | any identity/version conflict | failed resolution with all loci | TC-142 |
| known extension capability | no-op dynamic/static processing | payload preserved according to profile | TC-144, TC-194 |
| unknown required capability | load or compile attempt | explicit unsupported diagnostic and no target output | TC-193 |
| legacy manifest | later human enforcement promotion | native v1 validation may become required in the later ticket | TC-198 |
| semantic-core `v1` | grammar addition under `Versions.v2` | `v1` projection byte-identical; `v2` additive | TC-253 |
| raw official bundle | #31 normalization applied | absolute `$id` bundle that validates without alias | TC-262 |
| normalized bundle | issue #31 fixed upstream | normalization removed; raw bundle validates | TC-266 |
| adapter `status: unavailable` | the owning backend ships | `status: available`; every `unavailable` answer now fails | TC-305 |
| divergence entry open | the owning issue fixes the defect | the entry no longer reproduces and the run fails until it is removed | TC-306 |
| corpus `1.x.y` | a case is added | minor bump, the coverage account counts the case | TC-626 |
| package version `v1` | an export is added and another removed | additive plus breaking; the pair classifies `breaking` | TC-321 |
| spike emitter package present | promotion removes the `file:` dependency | spike replays through `src/compiler/` and stays byte-identical | TC-371, TC-375, TC-377 |
| promoted compiler in the tree | every path differing from the pre-promotion commit is restored from it | the spike emitter returns as the only generator | TC-395 |
| committed Rust lockfile | crates.io index publishes a newer transitive crate | seeded lockfile keeps the retained bytes and the check unaffected | TC-372, TC-373, TC-387 |
| retained evidence | promotion supersedes a `capabilities.json` claim | claim stays as the historical record; the doc carries the superseding note | TC-381, TC-389 |
| `typescript-backend` slot `status: unavailable` | the backend ships a command and the row flips to `available` | every case must answer `supported`; an `unavailable` answer now fails the run | TC-817 |
| generation target registered declared-unimplemented | its owning issue ships a backend | the target dispatches instead of returning `state: "unavailable"` | TC-747 |
| admissible document with no diagnostic | a non-error diagnostic is introduced | `resultState` moves `success` to `lossy` | TC-799 |
| lossy document | an error diagnostic is introduced | `resultState` moves `lossy` to `invalid` | TC-799 |
| divergence entry open against this backend | the backend defect is fixed | the entry stops reproducing and the run fails until it is removed | TC-824 |
| generated package export present | the IR drops the type that declared it | the pair classifies `breaking` and the type-level fixture stops compiling | TC-812, TC-830 |
| `REFERENCE_POLICY` at `strict` | A later ruling replaces the reading ADR-0009 states with the open reading | the constant moves to `open` and corpus cases REF-001..004 move with it under a `corpus-defect` verdict and a major `corpusVersion` bump | TC-803 |
| An admissibility rule suppressed for an absent input | the bundle later supplies that input | the suppression is replaced by a decided answer, and the recorded `resultState` for a satisfied input is unchanged | TC-795 |
| generation started | every construct maps and no diagnostic blocks | success, crate written, manifest emitted | TC-666, TC-670 |
| generation started | a construct has no mapping row | unsupported, zero files, at least one diagnostic | TC-656, TC-692 |
| generation started | the document is ill-formed | invalid, zero files, at least one diagnostic | TC-671, TC-692 |
| generation refused | the refusing construct is removed and generation is re-run | success, crate written | TC-687 |
| rust-backend slot unavailable | an adapter command is supplied and the slot is marked available | every case judged against the oracle | TC-698, TC-710 |
| rust-backend slot available | the adapter command is removed | 111 unmet rows and zero passes | TC-710 |
| value constructed through try_new | a constraint is violated | ValidationError naming the constraint | TC-677, TC-685 |
| measured family | every probe expectation met with no condition | verdict `qualified` | TC-897, TC-899 |
| measured family | expectation met only under a declared profile option or preparation rule | verdict `qualified-with-conditions` with that condition named | TC-901 |
| measured family | a contract construct is lost with no closing rule | verdict `not-qualified`, no emitted package, and a `gaps.json` row per losing family | TC-898, TC-900, TC-923 |
| `not-qualified` family | package emission requested | no package emitted, reason recorded | TC-923 |
| generated tree | a degraded annotation is found in enforcing mode | nothing written under the generated tree | TC-923, TC-937 |
| extraction `fields` `available` | artifact lowered | one `record` emitted with its fields; no `ARTIFACT_NOT_LOWERED` | TC-1200, TC-1221 |
| extraction `fields` `unavailable`, reason `legacy-form` | lowering attempted | not lowered; one non-blocking `ARTIFACT_NOT_LOWERED`; document still written, exit 0 | TC-1209, TC-1228 |
| extraction `fields` `unavailable`, reason `both-forms` | lowering attempted | not lowered; blocking `ARTIFACT_NOT_LOWERED`; diagnostics sidecar only, exit 1 | TC-1228, TC-1268 |
| extraction `fields` `missing` | lowering attempted | not lowered; blocking `ARTIFACT_NOT_LOWERED` naming the engine reason; diagnostics sidecar only, exit 1 | TC-1228, TC-1260 |
| extraction `fields` `not_applicable` (object type requires no `## Properties`) | lowering attempted | lowered as a record with `fields: []`; no diagnostic | TC-1335 |
| extraction `fields` `available`, `lossy` `true` | lowering attempted | lowered; one `DECLARED_LOSS` naming `lossy-extraction` | TC-1335 |
| pass one incomplete | a token is classified | never: `Stale` is decidable only after every artifact's outcome is known | TC-1332 |
| pass one complete, target artifact not lowered | token classified | `Unresolved::Stale` with `related` at the cause | TC-1215, TC-1332 |
| module supplied, `semantic` block present and accepted | `lift` | bundle loaded, extraction proceeds | TC-1200, TC-1295 |
| module supplied, no `semantic` block | `lift` | refused with `MODULE_WITHOUT_SEMANTIC_BLOCK`; nothing lowered; no file; exit 2 | TC-1201, TC-1296 |
| module supplied, `semantic` block refused by the engine | `lift` | refused with `MODULE_REFUSED` carrying the engine code; nothing lowered as empty; exit 2 | TC-1265 |
| `--out` under the bundle root or a module root | `lift` | refused with `OUTPUT_UNWRITABLE` before the bundle is loaded; no file; exit 2 | TC-1340, TC-1296 |
| bundle assembled, node lists sorted | `decide` | success verdict: write proceeds; any reader diagnostic: one blocking `INVALID_IR` each, no document | TC-1284, TC-1342, TC-1346 |
| bundle assembled, no blocking diagnostic | write | diagnostics, then document renamed into place in that order; exit 0 | TC-1279, TC-1295, TC-1341 |
| bundle assembled, at least one blocking diagnostic | write | diagnostics sidecar written; no temporary file left; pre-existing document byte-unchanged; exit 1 | TC-1268, TC-1281 |
| bundle assembled, output directory absent or unwritable | write | `OUTPUT_UNWRITABLE` naming the path; nothing written; exit 2 | TC-1282 |
| written document | `inspect --ir` | one line per type in `types` order; exit 0 | TC-1297 |
| document missing `contractVersion` | `inspect --ir` | `INVALID_IR` printed (reader's schema layer rejects at `/ir`, naming the absent `contractVersion` member); exit 1 | TC-1297 |

## Error Paths

| Error ID | Invalid Condition | Expected Result | Test Case |
|---|---|---|---|
| ERR-001 | Indexed artifact has no status or multiple statuses | Validation fails | TC-002, TC-040 |
| ERR-002 | Provisional artifact has no resolution gate | Validation fails | TC-003 |
| ERR-003 | Lossy transform omits declaration or provenance | Validation fails | TC-024 |
| ERR-004 | Known conflict omits a disposition | Review fails | TC-030, TC-041 |
| ERR-005 | Disruptive step omits a human promotion gate | Review fails | TC-037 |
| ERR-006 | A spike report adds a pass condition the ADR does not state | Review fails | TC-026, TC-036 |
| ERR-007 | Transformation cannot satisfy its declared preservation level | Explicit non-authoritative outcome | TC-024, TC-051 |
| ERR-008 | Decision supersession graph contains a cycle | Validation fails | TC-053 |
| ERR-009 | Repository or corpus input has no immutable revision | Input is marked unpinned with consequence and reduced confidence | TC-055, TC-057 |
| ERR-010 | Contract record has no resolvable source or generated locus | Inventory validation fails | TC-060, TC-063 |
| ERR-011 | Contract property is blank where evidence is unknown | Inventory validation fails | TC-061 |
| ERR-012 | Repeated contracts are labeled fit without equivalence evidence | Parity validation fails | TC-066, TC-067 |
| ERR-013 | Contract-affecting drift appears after evidence collection | Ready disposition is withheld | TC-058, TC-075 |
| ERR-014 | Audit finding is implemented or published in the audit delivery | Read-only merge gate fails | TC-078..081 |
| ERR-015 | External collection is capped, paginated, rate-limited, or access-denied without an incomplete disposition | Snapshot validation fails | TC-057, TC-088 |
| ERR-016 | TypeSpec source is invalid or target construct unsupported | Nonzero source-located diagnostic and failed/partial capability | TC-102 |
| ERR-017 | Official and custom outputs disagree without a retained mapping disposition | Feasibility gate fails | TC-109..110, TC-115 |
| ERR-018 | Clean regeneration differs for unchanged inputs | Determinism capability fails | TC-113 |
| ERR-019 | Native package does not compile or fixture meaning differs | Consumer-surface capability fails | TC-114..116 |
| ERR-020 | Report marks a partial/failing P0 result as pass | Recommendation validation fails | TC-119..120, TC-126 |
| ERR-021 | Spike attempts publication or canonical replacement | Refuse the change in review | TC-124 and review inspection |
| ERR-022 | Structural-source or semantic-IR version is unknown | Source-located diagnostic and zero target output | TC-133 |
| ERR-023 | Package graph has unresolved import, duplicate identity, cycle, or version conflict | Resolution fails and lists every conflicting locus | TC-142 |
| ERR-024 | Manifest uses an unknown non-namespaced key | Manifest validation fails | TC-144 |
| ERR-025 | Mapping claims lossless behavior but omits a semantic identity | Qualification fails as undeclared loss | TC-149 |
| ERR-026 | Bidirectional mapping violates a get/put law | Lens qualification fails | TC-150 |
| ERR-027 | Target backend lacks an IR feature | Explicit unsupported/lossy result; never any/map/empty-model widening | TC-162, TC-183 |
| ERR-028 | Compatibility evidence is incomplete or a consumer is stale | Conditional/unknown result and promotion remains gated | TC-169 |
| ERR-029 | Legacy adapter, version, or identity is missing/contradictory | Explicit failure and zero-value success prohibited | TC-175 |
| ERR-030 | Locked generation attempts network access or filesystem escape | Sandbox terminates generation and records the offending locus | TC-178, TC-185..187 |
| ERR-031 | Required extension capability is unknown | Package load/compile fails before emission | TC-193 |
| ERR-032 | Field `upper < lower` | Validation fails at the field locus | TC-206 |
| ERR-033 | `unit` declared on a non-scalar field | Validation fails at the field locus | TC-207 |
| ERR-034 | Relationship category outside the FR-040 closed set, or on a non-record type | Validation fails at the relationship locus | TC-211, TC-216 |
| ERR-035 | Operation pre/post references an absent clause identity | Validation fails at the operation locus | TC-213 |
| ERR-036 | Clause language is a bare unknown token | Validation fails at the clause locus | TC-215 |
| ERR-037 | Constraint keyword unknown or operands malformed for the keyword | Validation fails at the constraint locus | TC-220..222 |
| ERR-038 | `source.dialect` carries the retired JSON Schema constant on a v1.1 document | Validation fails citing ADR-0005 | TC-228 |
| ERR-039 | Manifest names a target outside the shared enumeration | Validation fails at the target entry | TC-229 |
| ERR-040 | Relationship `target` resolves to no definition in the document or export in the selected package graph | Validation fails at the relationship locus | TC-239 |
| ERR-041 | Composite relationship graph contains a cycle | Validation fails at the closing relationship | TC-240 |
| ERR-042 | Duplicate `clauseId` within one type definition | Validation fails at the second clause | TC-241 |
| ERR-043 | Constraint keyword applied outside its applicability, or regex fails to compile | Validation fails at the constraint locus | TC-244, TC-245 |
| ERR-044 | `contractVersion` outside `2.0.0`, or a dialect outside `typespec`/`spec-bundle` | Fails before emission with a machine-readable diagnostic | TC-246 |
| ERR-045 | Kernel declares a domain archetype or an `Any` scalar | Scope test fails naming the declaration | TC-249, TC-258, TC-273 |
| ERR-046 | Emitted projection differs from committed bytes | `check` script exits non-zero naming the file | TC-264 |
| ERR-047 | `Decimal` `TypeRef` without `decimal`, or `decimal` on a non-Decimal target | Semantic-core reader rejects at the declaration | TC-256, TC-277 |
| ERR-048 | Lowering row records `loss` | Fixture gate fails | TC-272 |
| ERR-049 | `UnitSymbol` outside the UCUM charset, or `unit` on a non-unit scalar or on `returns` | Pattern validation or reader rejects | TC-270, TC-277 |
| ERR-050 | Duplicate field/operation/param name, relation (verb, target), enum value, or clauseId | Reader rejects at the second declaration | TC-277 |
| ERR-053 | The compiler entrypoint fails to compile | `compileSemanticIr` rejects with the diagnostics and writes no output | TC-334 |
| ERR-054 | The IR names a base model absent from the same document, or a base cycle | The backend throws naming the base or the cycle | TC-353, TC-354 |
| ERR-055 | The JSON Schema carries an executable extension key at any depth | The adapter throws naming the key and produces no output | TC-362, TC-363 |
| ERR-056 | A second retained-evidence byte changes | The comparison against the frozen issue #4 record fails; the change is a defect, not a rebaseline | TC-371, TC-384 |
| ERR-057 | A `file:` or `link:` specifier remains after the promotion | Dependency inspection fails | TC-376, TC-388 |
| ERR-058 | No committed `Cargo.lock` while the runner is in `--check` mode | The runner exits non-zero naming the missing lockfile | TC-374 |
| ERR-060 | The declarations in `index.d.mts` drift from `index.mjs` | `tsc --noEmit` fails | TC-344 |
| ERR-061 | An import names a package the selected package graph does not resolve | Oracle rejects at the import's locus | TC-298, TC-315 |
| ERR-101 | The selected package graph closes a cycle | Oracle rejects with a package-cycle code distinct from a recursive type graph | TC-315, TC-317 |
| ERR-063 | A mapping names an identity no declaration owns | Oracle rejects at the mapping's locus | TC-298, TC-315 |
| ERR-064 | The same semantic identity is declared twice anywhere in the document | Oracle rejects at the second declaration | TC-293, TC-315 |
| ERR-105 | An entity-role type is neither exported nor declared an allowed omission | Oracle rejects as undeclared loss | TC-298, TC-315 |
| ERR-106 | An alias chain closes on itself | Oracle emits `ALIAS_CYCLE`, not an unresolved reference or a depth error | TC-292, TC-293 |
| ERR-107 | A union variant's `payloadType` resolves to nothing | Oracle rejects at that variant's locus | TC-622 |
| ERR-108 | An adapter command exits non-zero or emits a result failing its schema | Harness fails that adapter per case and exits non-zero | TC-308 |
| ERR-109 | An adapter answers `unsupported` or `unavailable` where nothing declares it | Harness fails naming the case and the adapter | TC-305, TC-309 |
| ERR-110 | A divergence entry reproduces nothing, or its `reviewBy` has passed | Harness fails, or the audit target reports it | TC-306 |
| ERR-112 | `loadCase` is called with an id the corpus does not declare | The import API throws naming the id and the corpus version | TC-631 |
| ERR-075 | An indexed `replace` or `remove` op carries no preceding `test` op | Corpus gate fails naming the case | TC-286 |
| ERR-061 | A caller names a source dialect outside the closed vocabulary | `selectFrontend` throws a `TypeError` naming the permitted set | TC-399 |
| ERR-062 | A caller names the registered but unimplemented `spec-bundle` dialect | One blocking `FRONTEND_NOT_IMPLEMENTED` naming issue #36 | TC-400 |
| ERR-063 | A TypeSpec declaration extends a built-in scalar outside the mapping | `UNSUPPORTED_SCALAR_BASE` at the declaration locus | TC-434 |
| ERR-064 | A declaration matches no row of the structural-kind table | `UNSUPPORTED_DECLARATION` at the declaration locus | TC-433 |
| ERR-066 | `@multiplicity` declares an upper bound below its lower bound | `INVALID_MULTIPLICITY` at the decorator locus | TC-438 |
| ERR-068 | `@unit` is applied to a field that does not resolve to a scalar | `UNIT_ON_NON_SCALAR` at the decorator locus | TC-439 |
| ERR-069 | `@defaultKind` is applied to a property with no declared default | `DEFAULT_KIND_WITHOUT_VALUE` at the decorator locus | TC-440 |
| ERR-070 | A decorator argument fails its declared shape or pattern | `INVALID_DECORATOR_ARGUMENT` at the decorator locus | TC-415 |
| ERR-071 | A single-valued decorator is applied twice to one target | `DUPLICATE_DECORATOR` at the second locus | TC-414 |
| ERR-072 | A constraint keyword is not applicable to its resolved subject | `CONSTRAINT_NOT_APPLICABLE` from the reader; from the frontend, TypeSpec's own `decorator-wrong-target` refuses the application first | TC-422, TC-600 |
| ERR-073 | Two declarations mint the same semantic identity | `DUPLICATE_IDENTITY` at the later locus, earlier as related | TC-421 |
| ERR-074 | Two distinct names slug to one identity | `UNSLUGGABLE_NAME` at the later locus | TC-421 |
| ERR-075 | A `@pre` or `@post` names an undeclared `clauseId` | `DANGLING_CLAUSE_REF` at the decorator locus | TC-422 |
| ERR-076 | A declaration carries a datum the IR has no member for | `UNSUPPORTED_LOSS` at the declaration locus, no document written | TC-425 |
| ERR-077 | A declaration's source file lies beneath no declared root | `SOURCE_OUTSIDE_PACKAGE` at the declaration locus | TC-448 |
| ERR-078 | A compiled package's sources import a JavaScript module | `UNTRUSTED_MODULE`; the injected host never delegates | TC-448, TC-582 |
| ERR-079 | A manifest, mapping, or profile fails its published schema | One `INVALID_MANIFEST`/`INVALID_MAPPING`/`INVALID_PROFILE` per error at the failing pointer | TC-461, TC-610 |
| ERR-080 | An imported package identity is supplied by no search directory | `IMPORT_NOT_FOUND` at the import entry locus | TC-463 |
| ERR-081 | No candidate for an identity satisfies its constraint | `IMPORT_VERSION_UNSATISFIED` naming the versions found | TC-463 |
| ERR-082 | Two manifests constrain one identity and no candidate satisfies both | One `IMPORT_VERSION_CONFLICT` naming every requiring locus | TC-457 |
| ERR-084 | An import names an absent, private, or uncapable export | `IMPORT_EXPORT_MISSING`, `IMPORT_EXPORT_PRIVATE`, or `IMPORT_CAPABILITY_MISSING` | TC-463 |
| ERR-085 | The import graph contains a cycle | One `PACKAGE_CYCLE` per back edge, starting at the least identity | TC-459, TC-616 |
| ERR-086 | A type identity is exported twice in one graph | `DUPLICATE_EXPORT` at the second declaring locus | TC-465 |
| ERR-087 | A version constraint is neither exact nor caret | `UNSUPPORTED_VERSION_CONSTRAINT`, no interpretation | TC-466 |
| ERR-088 | A resolved or imported path escapes its declared root | `PATH_ESCAPE`, no read | TC-467, TC-581 |
| ERR-089 | A selected profile names an unknown profile, mapping, or target | `UNKNOWN_PROFILE`, `UNKNOWN_MAPPING`, or `UNKNOWN_TARGET` | TC-464 |
| ERR-090 | A strict profile selects a mapping declaring lossy preservation | `UNDECLARED_LOSS` at the mapping locus | TC-464 |
| ERR-092 | A module asks for a diagnostic code the registry does not declare | `diagnostic` throws; it is a compiler defect, not an input defect | TC-492 |
| ERR-093 | The diagnostic count exceeds `maxDiagnostics` after sorting | Truncation plus the non-blocking `DIAGNOSTIC_LIMIT_REACHED` | TC-499, TC-505, TC-605 |
| ERR-094 | An emitted or read IR document fails its published schema | Blocking `INVALID_IR` naming the pointer, no file written | TC-517, TC-519, TC-611 |
| ERR-095 | An IR document breaks a cross-field rule of the code table | The rule's own `agent-ix.semantic-ir.*` code | TC-520 |
| ERR-096 | A generation request's `ir.contractVersion` is outside the published contract, `2.0.0` | Blocking `UNKNOWN_CONTRACT_VERSION`, no document | TC-748 |
| ERR-097 | A manifest declares two profiles and the caller names none | `AMBIGUOUS_PROFILE` and exit `1` | TC-552 |
| ERR-098 | An unknown command, unknown flag, missing flag, or unreadable `--limits` | Usage text and exit `2` | TC-557 |
| ERR-099 | An input exceeds one of the four size limits | A distinct blocking limit diagnostic naming the limit | TC-579, TC-587, TC-606 |
| ERR-144 | A generation request names a target outside the published vocabulary | `TypeError` naming the value and the five permitted targets; the seam does not dispatch | TC-746, TC-828 |
| ERR-145 | A generation request names a registered but unimplemented target | `state: "unavailable"`, zero files, one blocking `BACKEND_NOT_IMPLEMENTED` naming the owning issue | TC-747, TC-828 |
| ERR-146 | A generation request fails `compiler-request.schema.json` | `state: "invalid"` with one diagnostic per schema error at the failing pointer, and no file | TC-748 |
| ERR-147 | A request's `contractVersion` is outside the backend's `supportedIrVersions` | `state: "unsupported"` naming the version, and no file | TC-751 |
| ERR-148 | A registered backend omits a contract member or returns a path outside `outputRoot` | `assertBackendContract` rejects the backend before it runs | TC-751 |
| ERR-149 | Two distinct identities mint the same TypeScript identifier | Blocking `IDENTIFIER_COLLISION` naming both identities; no declaration is emitted | TC-764 |
| ERR-150 | An IR document carries a construct the TypeScript target has no representation for | Declared loss under the backend's own prefix, an empty file map, and no write | TC-802, TC-774 |
| ERR-151 | A `pattern` operand names a dialect other than `ecma-262` | The document is inadmissible; no approximate check is generated | TC-781 |
| ERR-152 | A constraint names a `format` the backend does not implement | Declared loss and no generated package, never a check that accepts every value | TC-781 |
| ERR-153 | A payload omits a required field, or passes `null` to a non-nullable one | Rejection with the pointer at that member and a code from the closed structural list | TC-778 |
| ERR-154 | A property is present with the value `undefined` | Rejection for a required and for an optional field alike | TC-779 |
| ERR-155 | An undeclared member reaches a type declaring `unknownPolicy: "reject"` | Rejection with a pointer at that member | TC-782 |
| ERR-156 | A value nests past the generated validator's declared depth limit | The exceeded-depth code; the validator terminates rather than exhausting the stack | TC-785 |
| ERR-157 | A document is both alias-cyclic and past the depth bound | `ALIAS_CYCLE`, never `DEPTH_LIMIT_EXCEEDED`; the cycle is the more specific fact | TC-798 |
| ERR-158 | A `reference` target resolves to no document type, no import, and no selected package graph export | `UNRESOLVED_TYPE_REF` at `/ir/types/<index>/target` under `REFERENCE_POLICY` `strict` | TC-803 |
| ERR-159 | A canonicalization input carries a non-finite number or exceeds the depth bound | A named refusal rather than a serialized value | TC-810 |
| ERR-160 | A compatibility pair carries a change the classification rules do not model | Aggregate `unknown`, never `patch` | TC-812 |
| ERR-161 | An available adapter slot answers `unavailable`, or answers an undeclared `unsupported` | The harness records a problem and the run fails | TC-817 |
| ERR-133 | A registered divergence no longer reproduces | `unreproduced-divergence` problem; the run fails until the entry is removed | TC-824 |
| ERR-134 | `generate` produces a blocking diagnostic while `--out-root` already holds a file | Exit `1`, no file written, and the pre-existing file byte-unchanged | TC-827 |
| ERR-135 | `generate` is given an unknown flag, a missing required flag, or an unreadable `--limits` | Usage text and exit `2` | TC-828 |
| ERR-136 | A declared member is present with the value `undefined` rather than absent | Rejected for a required and an optional field alike, because absent and explicitly `undefined` are different values under `exactOptionalPropertyTypes` | TC-779 |
| ERR-137 | An ordering constraint resolves to a `duration` subject, for which ISO-8601 designators supply no total order | A declared representability loss and no generated package, rather than an invented comparison | TC-781, TC-802 |
| ERR-138 | A `bytes` value is outside the Bytes wire form of FR-032 (not canonical padded base64), or its decoded length exceeds a `maxLength` | Rejected with that constraint's own `diagnosticCode`, the length counted in decoded octets | TC-781 |
| ERR-139 | An `integer` subject receives a non-integral, non-finite, or above-`Number.MAX_SAFE_INTEGER` value | Rejected with its own structural code rather than silently truncated | TC-781 |
| ERR-140 | A validated input carries a getter that throws, an inherited accessor for a declared member, or a `Symbol.toPrimitive` coercion | A returned rejection, never a thrown exception and never a coerced accept | TC-785 |
| ERR-141 | An admissibility rule's declared input — a manifest, a package graph, a mapping, or a consumer policy — is absent from the bundle | A recorded suppression, never a diagnostic and never a silent pass | TC-795 |
| ERR-142 | The injected formatter exits non-zero during a generation | No file written and a blocking diagnostic naming the formatter | TC-827 |
| ERR-143 | A generated identifier collides with the exported discriminant constant or with another identity's minted identifier | One blocking `IDENTIFIER_COLLISION` naming both, raised while the model is built and before a file map exists | TC-764 |
| ERR-114 | A construct selects no mapping row and no named refusal; an `enum` variant carries a `payloadType` | `UNSUPPORTED_CONSTRUCT` or `PAYLOAD_ON_ENUM_VARIANT`, zero files | TC-650, TC-656 |
| ERR-115 | An ECMA-262 pattern uses a lookahead, a backreference, a named group or a Unicode property escape and is not a proved-registry key | `UNSUPPORTED_PATTERN`, zero files | TC-680, TC-687 |
| ERR-116 | A `kind: "scalar"` names a value outside the kernel scalars | `UNSUPPORTED_SCALAR`, zero files | TC-646, TC-690 |
| ERR-117 | A `format` operand names an unregistered format | `UNKNOWN_FORMAT`, zero files | TC-686 |
| ERR-118 | A name renders to the empty string, to a keyword with no raw form, or carries a character the renderer cannot carry | `UNRENDERABLE_NAME`, zero files | TC-659, TC-660 |
| ERR-119 | Two identities in one declared scope derive the same Rust identifier | `NAME_COLLISION` naming both, zero files | TC-662 |
| ERR-120 | A field's `multiplicity.upper` is `0` | `UNSUPPORTED_MULTIPLICITY`, zero files | TC-654 |
| ERR-121 | A `typeRef`, `appliesTo`, `items`, `values`, `payloadType` or `target` resolves to nothing | `UNRESOLVED_TYPE_REF`, zero files | TC-690, TC-706 |
| ERR-122 | A construct would be dropped that the profile does not list as an allowed omission; or a `defaultValue` is not a value the mapped Rust type admits | `UNDECLARED_LOSS` or `INVALID_DEFAULT_VALUE`, zero files | TC-653, TC-695 |
| ERR-123 | A constraint keyword is not applicable to its resolved subject; a bound names a subject the contract does not order; an operand's JSON type the subject does not admit | `CONSTRAINT_NOT_APPLICABLE`, `UNORDERED_SUBJECT` or `INVALID_OPERAND`, zero files | TC-677, TC-678 |
| ERR-124 | A document exceeds `maxInputBytes`, `maxNodes`, `maxDepth` or `maxCollectionItems` | `agent-ix.compiler.LIMIT_MAX_*` naming the limit, zero files | TC-673, TC-692 |
| ERR-125 | A compiler request's `outputRoot` escapes the repository root or is not traversal-free | `agent-ix.compiler.INVALID_REQUEST` at `/outputRoot`, refused before any write | TC-675, TC-683 |
| ERR-126 | A generated matcher exceeds its step bound on a pathological subject | Bound-exceeded error, never a hang | TC-684 |
| ERR-127 | The adapter omits an answer for a manifest case, answers one twice, or truncates its output | `missing-answer` or `duplicate-answer`; the run fails | TC-699, TC-708 |
| ERR-129 | A crate manifest omits `publish = false`, emitted or hand-written | The publication gate fails | TC-741 |
| ERR-132 | An installed generator version falls inside a published advisory range | Advisory gate fails naming the advisory | TC-847 |
| ERR-133 | A pinned tool is absent from the environment | Gate fails with a provisioning message; it never skips | TC-849, TC-893, TC-932 |
| ERR-134 | A schema carries an executable Python extension key | Guard refuses before any spawn; no file written | TC-873, TC-880 |
| ERR-135 | A schema carries a remote or path-escaping `$ref` | Guard refuses naming the pointer | TC-875 |
| ERR-136 | A caller supplies a generator option | Request refused; only profile options reach the generator | TC-858 |
| ERR-137 | A subschema states closure twice with different values | Preparation pass throws naming the pointer | TC-866 |
| ERR-138 | The generator exceeds its declared timeout or input-size limit | Subprocess terminated; failure names the limit | TC-886, TC-887 |
| ERR-139 | The generator writes zero files or warns outside the allow-list | Run fails rather than reporting success | TC-888, TC-889 |
| ERR-140 | A generated annotation degrades to `Any` at a constrained position | Generation fails naming module, symbol, and pointer | TC-907 |
| ERR-141 | A generated annotation cannot be attributed to any schema pointer | Classified unattributed and fails | TC-915 |
| ERR-142 | A construct measured as lost is missing from `gaps.json` | Qualification gate fails | TC-898 |
| ERR-250 | A supplied module manifest carries no `semantic` block | `MODULE_WITHOUT_SEMANTIC_BLOCK` naming the module; refusal; no file; exit 2 | TC-1201, TC-1296 |
| ERR-251 | quire-rs refuses a module's `semantic` block | `MODULE_REFUSED` whose message opens with the engine's `semantic.*` code, `causes` empty, at the manifest, line 1, column 1; no artifact lowered as empty; exit 2 | TC-1265 |
| ERR-252 | `spec/spec.md` is absent, lacks `org` or `name`, or carries one outside the `packageIdentity` grammar; an object-typed document has no `id` | `BUNDLE_UNIDENTIFIED` at `spec/spec.md` or the document's frontmatter naming the offending value; refusal; exit 2 | TC-1204 |
| ERR-253 | Two loaded documents carry the same frontmatter `id` | `DUPLICATE_ARTIFACT_ID` at the second document in path order naming both paths; refusal; exit 2 | TC-1331 |
| ERR-254 | A document's `object` names a type no loaded module declares | `UNKNOWN_OBJECT_TYPE` at the frontmatter; document not lowered | TC-1205 |
| ERR-255 | A `Type` cell or `Returns:` token is an unknown token, has no bundle index, or names an import the engine could not resolve | `UNRESOLVED_TYPE_TOKEN` at the row's line and column naming the token; blocking | TC-1212, TC-1242, TC-1264 |
| ERR-256 | A token names an artifact whose pass-one outcome is not a definition | `STALE_TYPE_TOKEN` naming the artifact with `related` at the cause; blocking | TC-1215, TC-1332 |
| ERR-257 | A token names `ix://<package>/type/<Name>` for a package other than the bundle | `IMPORT_UNSUPPORTED` naming the package; blocking | TC-1214 |
| ERR-258 | A bundle artifact's `title` or `name` equals a kernel scalar name | `KERNEL_NAME_SHADOWED` `warning`, non-blocking, at that artifact's frontmatter | TC-1217 |
| ERR-259 | Neither the artifact's frontmatter `name` nor its `title` is a semantic-core `Identifier` | `UNNAMEABLE_ARTIFACT` at the frontmatter; blocking; exercised by its `negatives/` bundle | TC-1272, TC-1288 |
| ERR-260 | `availability.fields` is `unavailable` or `missing`, an enumeration's `values` locator is unsatisfied, or the engine dropped a row on `semantic.ambiguous-type` | `ARTIFACT_NOT_LOWERED` naming the engine reason; `warning` for `legacy-form`, `error` and blocking otherwise | TC-1209, TC-1213, TC-1228, TC-1333 |
| ERR-261 | Two documents lower to the same verbatim `displayName` (`Status` and `status` are two names), or a document's `displayName` equals a kernel scalar the bundle uses (contract case (a)) | `DUPLICATE_TYPE_NAME` at the second document naming both, before any identity is minted; blocking | TC-1334, TC-1347 |
| ERR-262 | Two constraints of one record yield the same `diagnosticCode`, or one row carries a keyword twice | `DUPLICATE_CONSTRAINT` at the second row; blocking | TC-1334 |
| ERR-263 | A constraint keyword is not applicable to the resolved kind under the RULES.md table | `CONSTRAINT_NOT_APPLICABLE` at the row; blocking; the reader agrees at the same field | TC-1225 |
| ERR-264 | A `0..*` or `*` field or operation parameter has no explicit presence, or `availability.fields.lossy` is `true` | One non-blocking `DECLARED_LOSS` at severity `info` per occurrence, naming `required-collection-presence` or `lossy-extraction` | TC-1227, TC-1335 |
| ERR-265 | A frontmatter edge's target resolves to no indexed artifact or to one whose pass-one outcome is not a definition | `UNRESOLVED_RELATIONSHIP_TARGET` at line 1, column 1 naming the target; blocking | TC-1235 |
| ERR-266 | A verb the object type lists under `allowed_links` is declared by no loaded module's `edge_types` | `UNKNOWN_EDGE_VERB` at line 1, column 1; blocking; no category guessed | TC-1234 |
| ERR-267 | A part slugs to the empty string (`_`, `--`), or two distinct enumeration rows on one owner slug alike (`a_b` and `a__b`; contract case (b)), or a field, operation or operation parameter name is outside `^[A-Za-z][A-Za-z0-9_]*$` (`_tmp`) | `UNSLUGGABLE_NAME` at the declaration, or at the later of the two; blocking; no part is dropped | TC-1252, TC-1334, TC-1352, TC-1353 |
| ERR-268 | The output directory does not exist or is not writable, or `--out` or a sidecar lies under the bundle or a module root | `OUTPUT_UNWRITABLE` naming the path; refusal before any load or write; exit 2 | TC-1282, TC-1340 |
| ERR-269 | A bundle carries more documents than `maxDocuments` | `LIMIT_MAX_DOCUMENTS` naming the `limits.json` value; blocking | TC-1305 |
| ERR-270 | A document exceeds `maxDocumentBytes` | `LIMIT_MAX_DOCUMENT_BYTES` at that document; blocking | TC-1305 |
| ERR-271 | A record declares more fields than `maxFieldsPerRecord` | `LIMIT_MAX_FIELDS_PER_RECORD` at that document; blocking | TC-1305 |
| ERR-272 | A clause fence exceeds `maxClauseBytes` | `LIMIT_MAX_CLAUSE_BYTES` at the fence; blocking | TC-1305 |
| ERR-273 | The bundle tree exceeds `maxDepth` | `LIMIT_MAX_DEPTH`; blocking; terminates within the declared budget | TC-1305 |
| ERR-274 | The engine returns a `SemanticDiagnostic`, with or without a usable line | `ENGINE_DIAGNOSTIC` whose message is `<engine code> (reason: <reason>): <engine message>` with `causes` empty; severity mapped, blocking iff `error`; no `locus` when `line` is 0 | TC-1208, TC-1262, TC-1263, TC-1345 |
| ERR-275 | `decide` returns any diagnostic at lift time, or `inspect` reads a document the reader rejects | `INVALID_IR` with no `locus`, the reader's code and pointer in the message, and the reader's diagnostic in `causes[0]`; blocking; no document; `inspect` exits 1 | TC-1274, TC-1297, TC-1342, TC-1346 |
| ERR-281 | Two nodes of one lift with distinct names and distinct slugs mint one identity (an artifact `NoteRevision` beside `Note` with a constrained `revision`, whose alias is `type/NoteRevision`; a field beside an operation parameter of one owner; contract case (c)) | `DUPLICATE_IDENTITY` at the later node (kernel definitions first, then path, line, column), naming both identities with the earlier locus in `related`; blocking; neither node emitted under that identity | TC-1351 |
| ERR-282 | One node's `extensions[]`, or the document-level `extensions[]`, carries two entries with one `identity` | `DUPLICATE_IDENTITY` at the second entry's `identity` pointer; an extension identity shared across nodes raises nothing | TC-1355 |
| ERR-283 | A definition derives a reserved support-type name (`Date`, `DateTime`, `Duration`, `Uuid`) with a `scalar` other than the one that support type carries, or with a kind other than `scalar` | `NAME_COLLISION` naming the reserved identity and the definition's identity; zero files | TC-1358 |

## Edge Cases

| ID | Description | Related Req | Test Case | Risk if Untested |
|---|---|---|---|---|
| EC-001 | One semantic concept appears in multiple data planes | FR-004 | TC-014 | Plane becomes mistaken for semantic identity |
| EC-002 | Static and dynamic consumers encounter an unknown extension | FR-004 | TC-016 | Silent incompatibility or closed-world failure |
| EC-003 | A transformation is intentionally lossy | FR-006 | TC-024 | Data loss is mistaken for round-trip fidelity |
| EC-004 | A corpus audit finds a high failure rate | FR-007 | TC-028 | Contract is weakened or migration is rushed |
| EC-005 | A current ADR supersedes an accepted predecessor | FR-001 | TC-004 | Readers follow stale normative guidance |
| EC-006 | Existing Avro consumers outlive the new schema source | FR-007 | TC-025 | Active integrations break during adoption |
| EC-007 | An artifact moves while preserving the same semantic definition | FR-004 | TC-050 | File identity is confused with semantic identity |
| EC-008 | A chain of superseded decisions accidentally points backward | FR-001 | TC-053 | Resolution loops or chooses stale guidance |
| EC-009 | A repository is locally dirty before the audit starts | FR-009 | TC-054, TC-057 | User work is mistaken for the pinned baseline |
| EC-010 | A generated contract has no checked-in source line | FR-010 | TC-060, TC-084 | Generated behavior becomes unverifiable |
| EC-011 | One concept exists in Avro, Rust, TypeScript, SQL, and extracted Markdown with different optionality | FR-011 | TC-065, TC-066 | A breaking mismatch is mistaken for parity |
| EC-012 | A payload consumer is suspected but cannot be confirmed | US-003, FR-010 | TC-061, TC-087 | Unknown compatibility risk silently disappears |
| EC-013 | Active feature work changes a contract after collection | FR-009, FR-013 | TC-058, TC-071, TC-075 | Stale evidence authorizes unsafe planning |
| EC-014 | Optional absence and explicit null collapse in one target | FR-014, FR-016 | TC-096, TC-105, TC-115 | Cross-language fixtures disagree silently |
| EC-015 | Recursive graph cannot be represented by an analytical table | FR-016 | TC-111 | Arrow is mistaken for semantic authority |
| EC-016 | Protobuf requires target-specific numbering and presence semantics | FR-015, FR-016 | TC-100..101, TC-110 | Wire concerns contaminate the semantic core |
| EC-017 | Custom emitter compensates for an absent official language emitter | FR-016, FR-018 | TC-106..108, TC-119..120 | Demo success hides long-term maintenance cost |
| EC-018 | Tool or package version drifts after the experiment | FR-014, NFR-006 | TC-089, TC-113 | Results cannot be reproduced or compared |
| EC-019 | Optional non-null, required nullable, and defaulted absence collapse in a target | FR-020, NFR-009 | TC-137, TC-181..183 | Consumers accept different value domains |
| EC-020 | Source or generated identifier changes while semantic identity does not | FR-020, FR-025 | TC-138, TC-166 | Compatible rename is misclassified breaking or vice versa |
| EC-021 | A recursive graph crosses a lossy flat profile | FR-022, FR-023 | TC-149, TC-157 | Omitted relations appear to round-trip |
| EC-022 | Removed Protobuf field is later reintroduced under a new meaning | FR-023, FR-025 | TC-155, TC-165 | Old bytes deserialize with corrupted semantics |
| EC-023 | Same schema shape changes authored authority or allowed loss | FR-022, FR-025 | TC-168 | Structural diff misses a semantic break |
| EC-024 | Dynamic consumer receives a module absent from static generated exports | FR-021, FR-026 | TC-145, TC-171..172 | Open ecosystem is accidentally closed or data silently discarded |
| EC-025 | Malicious schema name resolves outside output root through traversal or symlink | NFR-010 | TC-185, TC-187 | Generator overwrites user or repository data |
| EC-026 | Extension is optional to one backend but required to another | NFR-009, NFR-011 | TC-181, TC-193..194 | Cross-language success masks capability disagreement |
| EC-027 | Required field (`lower ≥ 1`) that is also `nullable: true` | FR-027 | TC-203 | Multiplicity is mistaken for nullability and one state is lost |
| EC-028 | Self-referential relationship (`parent : ConfigVersion[0..1]`) | FR-028 | TC-210, TC-218, TC-240 | Recursive edge flattened or rejected as a cycle |
| EC-029 | Two clauses with the same `clauseId` in different languages on one type | FR-028 | TC-241 | Operation pre/post binds to the wrong clause |
| EC-030 | A v1 fixture already using a free-form keyword | FR-029 | TC-224 | Closing the vocabulary silently invalidates accepted evidence |
| EC-031 | Target enumeration extended in one schema but not the other | FR-030 | TC-230 | Manifest accepts a target no contract defines |
| EC-032 | Shared `Record<string>` helper emitted with a relative `$id` (issue #31) | FR-033 | TC-262 | Bundle validates on one namespace and fails on another |
| EC-033 | `TypeRef` to a `SemanticId` that names a kernel scalar's own identity | FR-034 | TC-268, TC-271 | Scalar double-declared as reference and kernel type |
| EC-034 | `OperationDecl` `pre` references a clause the extractor has not yet supplied text for | FR-034 | TC-268 | Lowered document dangles until extraction |
| EC-035 | Module vocabulary smuggled in as a "support type" | NFR-014 | TC-249, TC-273 | Kernel grows into the generic entity class ARCH-005 forbids |
| EC-036 | Constraint on a field whose kernel scalar is shared by other fields | FR-034 | TC-268, TC-269 | `min` on one field constrains every `Integer` unless a per-field alias is minted |
| EC-037 | Official emitter is not version-aware | FR-031, FR-033 | TC-253 | A `@versioned` claim cannot be evidenced; package semver carries the version instead |
Issue #20's 62 cases (TC-280..341) are fully mapped and pass. No open mapping gap remains for issues #8, #10, #4, #9, #34, or #35. Issue #35's
| EC-038 | The promoted emitter changes the generator identity stamped into the frozen spike IR | FR-044 | TC-338, TC-339, TC-371 | The frozen issue #4 record is silently rebaselined and stops being historical evidence |
| EC-039 | An unpinned transitive Rust crate publishes a new version | NFR-017, FR-044 | TC-372, TC-373, TC-387 | The retained-evidence gate goes red for reasons unrelated to any change, inviting a rebaseline |
| EC-040 | A prototype component is promoted because its one representative golden passed | FR-042 | TC-358 | Unmeasured recursion, generics, or version transitions misgenerate consumer contracts |
| EC-041 | The promotion is landed alongside a package publication or consumer move | NFR-018 | TC-396 and review inspection | A later compiler defect cannot be backed out without a consumer migration |
| EC-042 | A backend writes files, so a package ticket must edit the backend to change layout | FR-042 | TC-352 | Layout policy leaks into the generator and each target ticket forks it |
| EC-068 | The Python adapter's forbidden-key list is narrowed to make a schema pass | FR-043 | TC-362, TC-363 | Caller-controlled Python reaches the generated models |
| EC-044 | The host's ICU data orders type ids differently from the minting host | NFR-017, FR-041 | TC-342, TC-385 | Every downstream golden and the retained bytes flip on a different host |
| EC-045 | The compiler is invoked from a directory other than the repository root | NFR-017, FR-041 | TC-341, TC-386 | Absolute host paths are written into the IR with every gate green |
| EC-046 | A replay host differs from the minting workstation while using the locked dependencies | NFR-017, FR-044 | TC-370, TC-389 | Replay compares regenerated evidence without comparing the host-version inventory retired after issue #42 |
| EC-047 | A base-model chain in the IR forms a cycle | FR-042 | TC-354 | The backend recurses until the stack is exhausted |
| EC-049 | Exactly one frontend is implemented, so cross-dialect agreement cannot be observed | FR-045 | TC-402, TC-601 | Single-dialect runs are reported as cross-frontend equivalence they never demonstrated |
| EC-050 | A package declares one type and no imports | FR-046 | TC-614 | The resolver's empty-graph path is never exercised |
| EC-051 | An import graph is a diamond, reaching one package by two routes | FR-047 | TC-615 | The package resolves twice, or its digest is compared against itself |
| EC-052 | Two cycles share an edge | FR-047 | TC-616 | One cycle masks the other, or the same cycle is reported twice |
| EC-053 | A relationship target resolves to an imported export rather than a document type | FR-050 | TC-521, TC-617 | A valid cross-package edge is reported as unresolved |
| EC-054 | An alias chain closes on itself | FR-050 | TC-518 | The reader recurses until the stack is exhausted |
| EC-055 | Two IR documents are identical, so the diff has no change to report | FR-051 | TC-532 | The report violates its own `minItems: 1` on `changes` |
| EC-056 | A diff is asked for families it was given no input for | FR-051 | TC-530, TC-542 | An unclassifiable family is silently reported as `patch` |
| EC-057 | A package name or identity is adversarially long, or slugs to a colliding code | FR-049, FR-053, NFR-020 | TC-501, TC-420, TC-588 | Diagnostic output is flooded, or a derived code fails its own pattern |
| EC-058 | The host enumerates a package directory in a different order | NFR-019 | TC-571 | Two hosts disagree on the IR while both call themselves deterministic |
| EC-059 | A declaration reached through an imported package has no root-relative path | FR-046 | TC-449 | A locus carries `..`, which `sourceLocus.path` forbids, or the origin is invented |
| EC-060 | The compiler's own lowering emits a document that fails the published schema | FR-046, FR-050 | TC-450, TC-517 | An invalid document is written and every downstream golden inherits it |
| EC-061 | A compile fails after `--out` already holds a previous run's document | FR-049, FR-052 | TC-500, TC-549 | A stale document is read as the failed run's output |
| EC-062 | `inspect` is given a document whose imported exports it cannot see | FR-050, FR-052 | TC-521, TC-555 | Every cross-package relationship is reported as unresolved, or the check is silently skipped |
| EC-069 | A recursive cycle closes through a `map`'s `values` rather than through a record field | FR-064, FR-066 | TC-761, TC-785 | A field-only cycle check misses the shape and the renderer or the validator recurses without bound |
| EC-070 | Two distinct identities whose display names derive the same TypeScript identifier | FR-064 | TC-764 | One declaration silently overwrites the other and a consumer binds to the wrong type |
| EC-071 | A `displayName` that is a TypeScript reserved word | FR-064 | TC-764 | The generated module does not parse, or the mangling differs between two runs |
| EC-072 | A field named `__proto__` or `constructor` | FR-066 | TC-779, TC-782 | Prototype pollution, or an own-property test that reads an inherited member as if it were declared |
| EC-073 | A `pattern` regex that is valid ECMA-262 and backtracks catastrophically | FR-066, NFR-020 | TC-781, TC-785 | A generated validator hangs on an input the contract admits |
| EC-074 | A `reference` whose target no type, import, or selected package graph export supplies (ADR-0009) | FR-068 | TC-803 | The backend accepts a target the contract's reference rule refuses |
| EC-075 | A document that is admissible and unrepresentable | FR-065, FR-068 | TC-802, TC-774 | An unrepresentable construct is emitted as `unknown` and the refusal never reaches the caller |
| EC-077 | A package declaring one type, and a package declaring a thousand | FR-064, FR-065 | TC-755, TC-766 | The single-type path is never exercised and the large path exhausts a bound unnoticed |
| EC-078 | A generated identifier collides with the generated discriminant constant | FR-064 | TC-758, TC-764 | The discriminated union stops narrowing and `tsc` accepts an unhandled variant |
| EC-080 | The adapter and the oracle agree because the adapter asked the oracle | FR-070 | TC-819, TC-820 | A perfect pass rate that measures nothing and hides every shared defect |
| EC-081 | A document declares two type definitions carrying the same `identity`, while the adapter must still emit a deterministic `normalized` string | FR-069 | TC-806 | Canonicalization changes bytes across identical runs, invalidating the corpus comparison |
| EC-082 | `unknownPolicy` is declared on a kind that has no unknown members — a `union` at `surface` and a `map` at `preserve`, both carried by the committed conformance bases | FR-064, FR-066, FR-067, FR-068 | TC-762, TC-782, TC-802, TC-794 | A policy with no meaning is rendered as a validation rule, or is dropped without a declared loss under a `fail` policy |
| EC-083 | A record declaring `preserve` widens its interface enough that the four presence and nullability forms stop being distinguishable under `exactOptionalPropertyTypes` | FR-064, FR-066 | TC-782 | The optional-versus-null distinction the package exists to carry dissolves at exactly the types that carry unknown data |
| EC-084 | A `reference` target names an identity an imported package legitimately exports, and the case supplies no `importedExports` to resolve it against | FR-068 | TC-795, TC-803 | The policy constant answers a question it was never given the input to decide, and the reference rule acquires a third reading nobody recorded |
| EC-069 | A field is both optional and nullable, and the wire carries an absent member in one document and an explicit null in another | FR-054 | TC-648 | Absent and null collapse to one value and a deliberate null is read as unset |
| EC-070 | A type graph is recursive through a sequence, a map and a direct self-reference at once | FR-054 | TC-651 | The emitter recurses without bound, or boxes a different field set on each run |
| EC-071 | A collection is optional with an unbounded upper and a lower of zero | FR-054 | TC-647 | An empty collection and an absent collection become indistinguishable |
| EC-072 | Two record fields differ only in a separator, so both render one snake_case identifier | FR-055 | TC-662 | A counter suffix is appended and the generated name then depends on document order |
| EC-073 | A field is named for a Rust keyword that has no raw-identifier form | FR-055 | TC-659 | The emitter renames the field and the wire name silently changes |
| EC-074 | A published path contains an ECMAScript line terminator | FR-057 | TC-682, TC-683 | Admission and diagnostic projection must reject the path |
| EC-075 | A locus path embeds a line terminator before a parent-directory segment | FR-057 | TC-683 | The traversal guard can be bypassed if the preceding terminator is accepted |
| EC-076 | A pattern in the supported subset nests quantifiers so a backtracking matcher blows up | FR-057 | TC-684 | Generation or validation hangs on an untrusted document |
| EC-077 | A type declares unknownPolicy preserve and the retained member's name collides with a known field's wire name | FR-054 | TC-650 | An unknown member overwrites a known field or silently disappears |
| EC-078 | A required extension names a capability the crate does not admit | FR-061 | TC-722 | An unsupported capability is accepted and the consumer proceeds on a contract it cannot honour |
| EC-079 | The conformance oracle and the Rust reader disagree on a reference target nothing declares | FR-059 | TC-710 | The reference rule is decided by an implementation rather than by the contract |
| EC-081 | A generated crate is byte-identical on the authoring workstation and different on a clean runner | NFR-022 | TC-712, TC-731 | Determinism is claimed from one host, as issue #42 already records |
| EC-070 | The official emitter states closure with `unevaluatedProperties`, which the generator does not read | FR-074 | TC-864, TC-865 | Every sealed contract type generates as an open Python model |
| EC-071 | A blanket `--extra-fields forbid` closes a model the schema deliberately leaves open | FR-073 | TC-856, TC-865 | Over-restriction in the opposite direction, invisible to a closure gate |
| EC-072 | A schema node is genuinely unconstrained, so `Any` is faithful | FR-078 | TC-909, TC-910 | A correct `Any` is treated as a defect and the check is then disabled |
| EC-073 | `uniqueItems` and string `format` are dropped by families that keep other constraints | FR-077 | TC-898, TC-931 | A partial-fidelity family is recorded as fully qualified |
| EC-074 | The `msgspec` tagged-union rendering replaces the discriminator field rather than keeping it | FR-077 | TC-897, TC-906 | A structural difference is mistaken for a semantic loss, or the reverse |
| EC-075 | An absent field and a null field are the same value in the Pydantic families, and the option that separates them fails strict type checking | FR-077, FR-080 | TC-898, TC-927 | A fidelity gap is closed by an option that silently breaks the type-checking gate |
| EC-076 | The pinned generator warns that its default external formatters become opt-in | FR-073 | TC-855 | Output changes on a future upstream release with no version change here |
| EC-077 | A shadowing `datamodel-codegen` sits earlier on `PATH` | FR-076 | TC-891 | An unpinned generator produces the qualified evidence |
| EC-078 | The published `sourceLocus` pattern uses four ECMAScript lookaheads | FR-074 | TC-869 | A normalizing pass silently drops a pattern Python can honour |
| EC-079 | The generator renames or de-duplicates a symbol, so a generated name is not a schema name | FR-078 | TC-917 | Attribution silently fails and every finding becomes unattributed, or the check is relaxed |
| EC-080 | A patch-level interpreter or formatter bump moves a byte-compared artefact with no input change | NFR-027 | TC-940 | The issue #42 host coupling is reproduced and the gate goes red for nothing |
| EC-140 | A bundle holding only `spec/spec.md` and no artifact document | FR-091, FR-095, FR-097 | TC-1204, TC-1258 | An empty `types[]` envelope is emitted invalid, or the frontend derives a value from the host to fill it |
| EC-141 | A bundle whose every document is a requirement, use-case, or review artifact with no `object` | FR-091 | TC-1205 | Non-domain artifacts are lowered as records, or each raises a diagnostic on a valid bundle |
| EC-142 | An artifact whose typed `## Properties` table has a header row and zero body rows, and a `domain` with no `## Properties` at all | FR-093 | TC-1221, TC-1335, TC-1309 | A record with no fields is confused with `fields` `unavailable`, or the lowering panics on an empty list |
| EC-143 | A field whose target is the declaring record itself (`parent ConfigVersion 0..1`) | FR-092, FR-093 | TC-1222, TC-1245 | Pass two reports the self-reference `Stale` because its own record's outcome is read before pass one completes |
| EC-144 | Two records each declaring a `contains` frontmatter edge to the other | FR-094, FR-097 | TC-1342 | A schema-valid document with a composite cycle is written before the reader sees it |
| EC-145 | An artifact whose title is entirely punctuation and slugs to the empty string | FR-095 | TC-1252 | An identity ending in `/field/-name` is minted and passes the pattern by accident |
| EC-146 | A `Type` cell holding a 4000-character token | FR-096 | TC-1269 | A diagnostic message carries the whole token and the diagnostics file balloons or breaks a line-oriented consumer |
| EC-147 | Documents saved with CRLF line endings | FR-091, FR-096 | TC-1208, TC-1309 | Loci drift by a column, `clause_text` carries `\r`, and the table-form and fence-form lifts differ by a byte |
| EC-148 | A `spec.md` or artifact beginning with a UTF-8 BOM | FR-091 | TC-1204, TC-1309 | Frontmatter is not recognised and a valid bundle refuses with `BUNDLE_UNIDENTIFIED` or lowers nothing |
| EC-150 | Two loaded modules exporting the same type name, or an artifact named like a kernel scalar | FR-092, FR-095 | TC-1213, TC-1217, TC-1256 | The first module on the command line wins and the lift depends on argument order, or the shadowed artifact is silently unreferenceable |
| EC-151 | A bundle root reached through a symlink | FR-095, NFR-031 | TC-1253, TC-1301 | Bundle-root-relative paths differ between the symlinked and real root, changing every locus |
| EC-152 | A bundle directory that is read-only to the lifting process, or an `--out` pointing inside it | FR-097, FR-098, NFR-032 | TC-1289, TC-1314, TC-1340 | A scratch or temporary file is placed inside the bundle and the lift fails, or writes into the corpus when it can |
| EC-153 | An engine diagnostic reported at `line` 0 or with no line | FR-091, FR-096 | TC-1331, TC-1345 | A fabricated locus at line 0 fails the schema, or the diagnostic is dropped for lack of one |
| EC-154 | Two documents whose titles differ only by case (`Status`, `status`) | FR-093, FR-095 | TC-1334, TC-1347 | A lowercasing slug folds two names into one identity set, or a case-only difference is refused as a duplicate name although the shared rule mints two distinct identity sets |
| EC-161 | An author-named artifact whose `displayName` equals the alias a constrained field mints (`NoteRevision` beside `Note.revision`, `DUPLICATE_IDENTITY`), two enumeration values whose slugs coincide (`a_b`, `a__b`, `UNSLUGGABLE_NAME`), and a name carrying `_` (`Config_Version`, slugged to `Config-Version` on both sides) | FR-093, FR-095 | TC-1334, TC-1351, TC-1352, TC-1353, TC-1354 | The frontend assumes the slug is injective and emits two nodes under one identity, which the reader refuses as `DUPLICATE_IDENTITY` only after the document is written; or one frontend keeps the `type` name verbatim and the other slugs it |
| TC-1812 | The emitted `EnumValue` schema accepts a kebab-case spelling and refuses names with a leading digit, leading hyphen, trailing hyphen or repeated hyphens | Unit | P0 | FR-031-AC-9 |
| TC-1909 | Only the `filament.meaning.model.value-type/v1` construct may add optional `target`; a record value type with `target` is refused while aliases and target-free value types retain their existing admission, in the Rust reader, the Node reader and the published schema | Unit | P0 | FR-142-AC-17 |
| TC-1910 | The readers and published schema carry bounded and unbounded Rational value types, defer Filament's bound interpretation, and refuse out-of-scope Rational members and invalid constraint envelopes. | Unit | P0 | FR-142-AC-18 |
| TC-1911 | The public lift preserves authored Boolean and Integer targets and exact Int bounds in a module construct, and refuses missing, duplicate, invalid and unsupported bindings. | Integration | P0 | FR-143-AC-13 |
| TC-1912 | The public lift emits one population per authored artifact with its single extent, resolved members and module-declared kind, and refuses unresolved or duplicate member references. | Integration | P0 | FR-143-AC-14 |
| TC-1913 | The public lift preserves Rational bounds, Text bounds and profiles, and strict exact Float aliases. It refuses invalid or unsupported forms at the authored binding row. | Integration | P0 | FR-143-AC-15 |
| TC-1920 | The public lift preserves named relationship rows, both bounds, both ends of their source spans and the registry's composition flag. It derives one aggregate member from two composite rows to the same target and does not lower the frontmatter graph edge. | Integration | P0 | FR-094-AC-18, FR-094-CON-1, FR-143-AC-16 |
| TC-1921 | When a construct rule refuses the target of a located relationship, the lift also refuses the owner and reports the relationship's authored row span. | Integration | P0 | FR-094-AC-19 |
| TC-1927 | The lift preserves the target identities of located namespace and persistence rows in their declared lists and emits no generic relationship or composite owner from them. It refuses a row whose target has the wrong meaning or role. | Integration | P0 | FR-094-AC-21, FR-143-AC-17 |
| TC-1928 | The lift refuses a namespace or persistence owner at the projected row span when the referenced definition resolves in pass one and a later rule refuses it. | Integration | P0 | FR-094-AC-19, FR-143-AC-17 |
| TC-1929 | Located namespace and persistence rows with a nonzero lower bound, a finite upper bound, or a collection flag on either end refuse at their authored row. | Test | P0 | FR-094-AC-21 |
| TC-1930 | The lift leaves a typed event occurrence row with its authored bound on the Quire surface and refuses a different unprojected verb to the same event at its authored row. | Integration | P0 | FR-094-AC-22 |
| TC-1931 | The lift preserves a Filament invariant fence's id, text and source span. An obsolete Quire fence blocks the lift whether it occurs alone or follows a valid fence. | Integration | P0 | FR-094-AC-17, FR-094-CON-3 |
| TC-1932 | The resolved frontend library graph omits clap by default and includes it when the consumer enables the cli feature. | Integration | P0 | FR-099-AC-7 |
| TC-1933 | The selected 0.5.0 relation carrier accepts a named row with both bounds and its full span and rejects missing or malformed members. Quire's embedded default schemas still accept legacy aggregate relationship and member rows. | Integration | P0 | FR-031-AC-10, FR-031-AC-11 |
| TC-1934 | Both the IR reader and published schema refuse obsolete or unapproved bare clause languages in type clauses and inline operation clauses. | Integration | P0 | FR-028-AC-6 |
| TC-1935 | Compare bounded Rational admission and normalization across readers, then check all target refusals and unrelated types. | Integration | P0 | FR-142-AC-19 |
| TC-1941 | Lint a generated wide record, optional nullable member and zero byte bound with warnings denied. | Integration | P0 | FR-060-AC-16 |
| TC-1960 | Equivalent inline and module-relative schemas produce the same declaration field. | Unit | P0 | FR-155-AC-3 |
| TC-1961 | Refuse a duplicate or missing provider, escaping path, absent record shape or colliding export with a source location. | Unit | P0 | FR-155-AC-3 |
| TC-1962 | Compare the Business and Process registries to their declaration maps and compare both Business frontends. | Integration | P0 | FR-155-AC-1, FR-155-AC-2 |
| TC-1963 | Decode and encode every declaration with Serde, strict TypeScript, BaseModel and Pydantic dataclass consumers. Reject missing required members and unknown comparators and preserve edited values and nested member presence. | Integration | P0 | FR-155-AC-4, FR-155-AC-5, FR-155-AC-6 |
| TC-1964 | Fail the inventory check on an absent, repeated, untyped or unexercised declaration. | Unit | P0 | FR-155-AC-7 |
| TC-1970 | Check effective interface fields and structural declarations across the architecture targets and compile both authored bundles. | Integration | P0 | FR-142-AC-20 |
| TC-1971 | A reference target provided only by a graph export is accepted, an alias target provided only by a graph export is refused, and a reference or relationship target no source provides is refused at its target pointer | Unit | P0 | FR-036-AC-12, FR-036-AC-13, FR-036-AC-14, FR-036-AC-15, FR-036-AC-16 |
| TC-1988 | Answer every corpus case through the compiler-frontend adapter with the corpus alias-depth bound and compare result state, ordered diagnostics and classification with the authored expectation | Integration | P0 | FR-140-AC-8, FR-140-AC-9 |
| TC-1989 | The divergence register carries no compiler-frontend row | Unit | P0 | FR-140-AC-10 |
| TC-1990 | Classify an added optional field, enum member, union variant and relationship under every policy combination, stale and unknown evidence, and an `unknownModules`-only policy | Unit | P0 | FR-051-AC-20, FR-051-AC-21, FR-051-AC-22, FR-051-AC-23, FR-051-AC-33 |
| TC-1991 | Mutate every member the schema declares on each node kind, including populations, dimensions, units and dimension equivalences, and a population `symmetric` flip and require the table's disposition, or `patch` only for the declared non-semantic set | Unit | P0 | FR-051-AC-24, FR-051-AC-26, FR-051-AC-29, FR-051-AC-34, FR-051-AC-35, FR-051-AC-36, FR-051-AC-37, FR-051-AC-38, FR-051-AC-39 |
| TC-1992 | Move a type reference in every position to an alias-equivalent, constrained, reference-kind and different type | Unit | P0 | FR-051-AC-25, FR-051-AC-27, FR-051-AC-28, FR-051-AC-40 |
| TC-1993 | Add, change the operands of, remove and re-keyword every constraint keyword on a string subject | Unit | P0 | FR-051-AC-30, FR-051-AC-31, FR-051-AC-32 |
| TC-1972 | Decide every `target-verdicts.json` row from the generated Rust crate, TypeScript validators, JSON Schema, Pydantic models and dataclass models, require the register to name only driven targets, and fail on an unregistered or unreproduced divergence. | Integration | P0 | FR-090-AC-23, FR-032-AC-9, FR-066-AC-20, FR-100-AC-16, FR-100-AC-17 |
| TC-1973 | The schema admits an operation `fails` holding one identity and refuses an extra member, a missing `typeRef` and a non-identity `typeRef`. | Unit | P0 | FR-157-AC-1, FR-157-AC-2 |
| TC-1974 | An unresolved `fails` type raises `UNRESOLVED_TYPE_REF` in the Rust reader, the TypeScript target reader and the oracle. A `fails` type of shape `interface` or `namespace` raises `INVALID_FAILURE_TYPE` in the Rust reader. | Unit | P0 | FR-157-AC-3, FR-157-AC-4 |
| TC-1975 | `@fails(T)` lowers to `fails.typeRef`. A second `@fails`, a literal argument, an interface target and a namespace target are refused with their codes. | Unit | P0 | FR-157-AC-5, FR-157-AC-6, FR-157-AC-7, FR-157-AC-8 |
| TC-1976 | A generated Rust consumer implements a trait whose method returns `Result<R, F>` or `Result<(), F>`, and a method returning the bare value no longer compiles; a type without a trait lists its failures in `OPERATION_FAILURES`. | Integration | P0 | FR-157-AC-9, FR-157-AC-21 |
| TC-1977 | A strict TypeScript consumer implements an interface whose method returns `OperationResult<R, F>` or `OperationResult<void, F>`, and `OperationResult` is absent from a document without `fails`; a type without an interface lists its failures in `TYPE_OPERATION_FAILURES`. | Integration | P0 | FR-157-AC-10, FR-157-AC-11, FR-157-AC-22 |
| TC-1978 | The generated Python packages of both profiles, imported and run, carry one `<F>Failure` class per failure type (record, union, alias and native scalar), an `OPERATION_FAILURES` table that resolves each operation, and an unchanged Protocol signature. | Integration | P0 | FR-157-AC-12, FR-157-AC-13, FR-157-AC-14 |
| TC-1979 | The Rust deep backend golden and the TypeScript target golden are unchanged, and the Python failure pass returns the producer files unchanged, for a document that declares no `fails`. | Unit | P0 | FR-157-AC-15 |
| TC-1980 | The semantic IR compatibility classifier reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Unit | P0 | FR-157-AC-16 |
| TC-1981 | The JSON Schema projection carries an operation's `fails` unchanged inside `x-agent-ix-operations`. | Unit | P0 | FR-157-AC-20 |
| TC-1982 | The compiler compatibility classifier reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Unit | P0 | FR-157-AC-17 |
| TC-1983 | The TypeScript generation classifier reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Unit | P0 | FR-157-AC-18 |
| TC-1984 | The oracle compatibility classifier reports `breaking` when `fails` is added to, removed from or changed on an existing operation. | Unit | P0 | FR-157-AC-19 |
| TC-1985 | A document type named `OperationResult` is refused by the TypeScript target only when an interface operation declares `fails`. | Unit | P0 | FR-157-AC-23 |
| TC-1986 | A generated Python exception or table name that the construct module or the package root already binds is refused, and the package root exports the generated names. | Unit | P0 | FR-157-AC-24, FR-157-AC-25 |
| TC-1987 | A `fails` type that is the native clock reference or a unit reference is refused with `UNRESOLVED_TYPE_REF` by every reader. | Unit | P0 | FR-157-AC-26 |
| TC-2000 | The cross-target verdict fixture refuses a subset violation in the Rust, TypeScript and both Python targets with `agent-ix.instance.SUBSET_VIOLATION`, accepts a value inside the subsetted field and an absent subsetting field, refuses a value outside an absent subsetted field, and maps a subsets declaration through a redefining field, each target reporting the registered code in its own slot. JSON Schema decides none of these rows by design and its generated schema is run against each. Every target refuses a null element of a nullable collection. | Integration | P0 | FR-156-AC-1, FR-156-AC-2, FR-156-AC-3, FR-156-AC-4, FR-156-AC-5, FR-156-AC-6, FR-156-AC-23 |
| TC-2001 | A subsets declaration whose fields differ in type reference or `nullable` generates no check in the Rust, TypeScript and Python targets, and its advisory stays. | Unit | P0 | FR-156-AC-7, FR-142-AC-8 |
| TC-2002 | The generated transition check of the business order lifecycle accepts both `placed` targets of `advance` and refuses `draft` to `shipped`; the guarded constructs machine accepts a guarded transition only when its hook answers true; `transitions_from` lists every target; a machine with no guard takes no hook. Each runs in a Rust consumer, a `tsc` and node driver and a Python consumer. | Integration | P0 | FR-156-AC-8, FR-156-AC-9, FR-156-AC-10, FR-156-AC-11, FR-156-AC-12, FR-156-AC-27 |
| TC-2003 | An inherited state machine generates the states and triggers of its type and its supertypes once each, in type identity order, with a diamond counted once, and two supertypes that reuse one clause id generate two guard keys; an abstract machine generates no check while its concrete subtype checks the inherited transitions, each target listing the same targets for a from state and trigger. | Unit | P0 | FR-156-AC-13, FR-156-AC-14, FR-156-AC-15, FR-156-AC-16, FR-156-AC-28 |
| TC-2004 | The generated frame check of a record or state machine operation accepts a change to a granted field, refuses a change to any other field with `agent-ix.instance.FRAME_VIOLATION` naming the first differing field, and is not generated for an interface-owned operation; a document whose fields are Python reserved words and soft keywords imports and runs in both Python profiles, and agrees in Rust and TypeScript. | Integration | P0 | FR-156-AC-17, FR-156-AC-18, FR-156-AC-19, FR-156-AC-30 |
| TC-2005 | Every `agent-ix.instance.` literal the compiler emits is a row of `conformance/instance-codes.json`, each row's code appears in the output of every target the row lists, and the namespace is disjoint from the other registries. | Unit | P0 | FR-156-AC-20, FR-156-AC-21, FR-156-AC-22 |
| TC-2006 | A document declaring no subsets, no transitions and no frame generates the committed Rust and TypeScript goldens, and the Python enforcement pass returns the producer's files byte for byte. | Unit | P0 | FR-156-AC-24, FR-156-AC-25, FR-156-AC-29 |
| TC-2007 | The advisory is placed at the first occurrence no generated check covers and names a callable check only where every unenforced occurrence has one, per backend, with JSON Schema reporting all six kinds. | Unit | P0 | FR-156-AC-26, FR-142-AC-8 |
| TC-2010 | The Rust IR reader's locus selection over a table of every precedence rung: addressed origin, ancestor origin, clause span, non-clause span, invalid candidates at each level, every candidate invalid, and none present | Unit | P0 | FR-068-AC-33, FR-068-AC-34, FR-068-AC-35, FR-068-AC-36, FR-068-AC-37, FR-068-AC-38, FR-068-AC-39, FR-068-AC-40, FR-068-AC-41, FR-068-AC-42, FR-068-AC-43, FR-068-AC-44 |
| TC-2011 | Withdrawn (the Rust TypeScript admission was deleted in PLAT-2336): The Rust TypeScript admission selects the same locus as the shared reader over every precedence rung | Unit | P0 | FR-068-AC-33, FR-068-AC-34, FR-068-AC-35, FR-068-AC-36, FR-068-AC-37, FR-068-AC-38, FR-068-AC-39, FR-068-AC-40, FR-068-AC-41, FR-068-AC-42, FR-068-AC-43, FR-068-AC-44 |
| TC-2012 | The oracle's locus selection over every precedence rung and its sourceLocus validity over the invalid path, identity, position and extra-member forms | Unit | P0 | FR-068-AC-33, FR-068-AC-34, FR-068-AC-35, FR-068-AC-36, FR-068-AC-37, FR-068-AC-38, FR-068-AC-39, FR-068-AC-40, FR-068-AC-41, FR-068-AC-42, FR-068-AC-43, FR-068-AC-44 |
| TC-2013 | The locus-precedence corpus cases carry the exact pointer, code, severity and locus, and every adapter without a registered divergence answers them identically | Integration | P0 | FR-068-AC-43 |
| TC-2040 | The oracle reports a schema violation at each of two separate `origin.source` members at different depths, with no ancestor location beside either, over the corpus case PROV-014 | Integration | P0 | FR-036-AC-17 |
| TC-2041 | Withdrawn (the Rust TypeScript admission was deleted in PLAT-2336): The Rust TypeScript admission keeps the schema-violation sites of a table of site sets (nested, sibling, prefix, equal depth, a failing node with several descendants, separate members) as the oracle keeps them, and agrees with the oracle on every schema-decided corpus case | Unit | P0 | FR-068-AC-45 |
| TC-2042 | The Rust IR reader drops a failing location only when another location extends it by whole path segments, over a table of site sets (nested, sibling, equal depth, a sibling whose name begins with another's) | Unit | P0 | FR-068-AC-46 |
| TC-2043 | The shared locus table rows for a `sourceIdentity` ending in a line feed and for positions of 2^53 are decided alike by the Rust IR reader and the oracle | Unit | P0 | FR-068-AC-42, FR-068-AC-47, FR-068-AC-48 |
| TC-2020 | A definition of every kind named for each builtin global renders mangled for `Record` and unmangled for the rest, and each package compiles under `tsc` | Unit | P0 | FR-064-AC-30 |
| TC-2021 | An interface method takes `&mut self` for a frame carrying only `modifies_receiver`, only `deletes_receiver` or only `deletes_parameters`, and `&self` for an all-empty frame | Unit | P0 | FR-054-AC-23 |
| TC-2022 | The Rust target's diagnostic locus is the shared precedence's: an invalid own `origin.source` falls to the valid ancestor's, over a table of the rungs | Unit | P0 | FR-068-AC-33, FR-068-AC-34, FR-068-AC-37, FR-068-AC-38 |
| TC-2023 | A generated crate holding a record with a long-named optional nullable collection field passes `cargo fmt --check` | Integration | P0 | FR-060-AC-3 |
| TC-2060 | The Rust IR reader refuses a constraint naming a field or parameter outside that member's own list with `UNRESOLVED_TYPE_REF` at its `appliesTo` (type list naming a field or a parameter, a field's list naming a sibling field or a parameter), and admits a member's own list naming it and a type list or a field's list naming another type, an alias or a unit, over a table of ten placements asserting (code, pointer) pairs | Unit | P0 | FR-050-AC-20, FR-050-AC-21 |
| TC-2061 | Withdrawn (retired in PLAT-2337): The Rust IR reader, the TypeScript v1-1 reader and the Python reader refuse and admit the placements of TC-2060 alike (neither the Rust IR reader nor the Python reader decides a constraint that names a unit), and the TypeScript v1-1 reader and the Python reader report an unknown keyword as `UNKNOWN_CONSTRAINT_KEYWORD` before the owner is checked | Unit | P0 | FR-050-AC-20, FR-050-AC-21 |
| TC-2062 | The oracle's verdict equals the authored expectation of the corpus cases CONS-009 and CONS-010, `UNRESOLVED_TYPE_REF` at `appliesTo`, and every adapter answers them as the oracle does | Integration | P0 | FR-050-AC-22 |
| TC-2050 | A generated Rust record with a nullable collection field, required and optional, deserializes `null` as a null collection, a list as a value and `["a", null]` as a refusal, and for the optional field an absent member, a written `null` and a value are three distinct states that serialize back as written | Integration | P0 | FR-054-AC-24, FR-054-AC-3 |
| TC-2051 | The cross-target verdict fixture accepts a nullable collection written `null` in every target, also where its lower bound is above zero, and refuses `["a", null]` in a nullable collection in every target; it accepts a subsetting collection written `null` and refuses a subsetting element against a subsetted collection written `null` in the Rust, TypeScript and both Python targets, JSON Schema deciding neither | Integration | P0 | FR-054-AC-24, FR-066-AC-37, FR-156-AC-5, FR-156-AC-31 |
| TC-2052 | A module property `{"type":"array","items":{}}` lowers to a collection field that is not nullable | Unit | P0 | FR-155-AC-8 |
| TC-2443 | Compare ISO string choices, nullable reference identity and presence in both orders, and located refusals of unsupported anyOf forms and lists of types | Unit | P0 | FR-155-AC-9 |
| TC-2444 | Generate the Rust Requirement and compare the real FSL source and package routes, including binding and evidence refusals | Integration | P0 | FR-159-AC-1, FR-159-AC-2, FR-159-AC-3 |
| TC-2445 | Refuse missing, skipped, non-decisive and contradictory FSL outcomes | Unit | P0 | FR-159-AC-4 |
| TC-2053 | The generated frame check of a machine with collections of decimals and strings refuses a change in a field the frame does not grant between a written `null` and an empty collection in the Rust, TypeScript and both Python targets, and between an absent member and a written `null` or an empty collection in Rust, and accepts an unchanged value | Integration | P0 | FR-156-AC-18 |
| TC-2090 | A constraint in a type definition's list whose `appliesTo` names no declared identity (a missing type, in the type list and in a field list) is refused with `UNRESOLVED_TYPE_REF` at its `appliesTo` by the Rust IR reader, over the placement tables of TC-2060 and TC-2061, and by every adapter on the corpus case CONS-011 | Unit | P0 | FR-050-AC-23 |
| TC-2091 | The Rust IR reader admits `"1.5"` and refuses the JSON number `1.5` as a `min` on a decimal field of precision 10 and scale 2 in that field's own list, refuses `"1."` as a bound and as an enumerated value, and decimal bounds at the precision and scale boundaries, and every adapter admits the corpus cases CONS-015 and CONS-016 and refuses CONS-018 | Unit | P0 | FR-050-AC-24 |
| TC-2092 | Withdrawn (the Rust TypeScript admission was deleted in PLAT-2336): The unit row of the placement tables is admitted by the Rust IR reader, the Rust TypeScript admission and the TypeScript v1-1 reader, and the Rust TypeScript admission refuses a keyword other than `min` and `max` on a unit with `CONSTRAINT_NOT_APPLICABLE` at the keyword and a bound that is not a canonical rational with `INVALID_OPERAND` | Unit | P0 | FR-050-AC-21 |
| TC-2093 | The Rust IR reader refuses a mapping transformation with `purity` `pure` and a non-empty `externalReads`, and one with a non-empty `externalWrites`, with `SCHEMA_VIOLATION` at that member, refuses one with both lists non-empty without pinning the sites, and admits an effectful one, and every adapter answers the corpus case PKG-009 as the oracle does | Integration | P0 | FR-022-AC-7 |
| TC-2094 | The oracle admits a field's own constraint aimed at the field, a parameter's own constraint aimed at the parameter and a redefining field's own constraint aimed at it, and still refuses the constraints of CONS-009 and CONS-010; every adapter answers the corpus cases CONS-012 to CONS-018 as the oracle does, among them a parameter bound the type does not admit (CONS-017) and a decimal bound spelled as a JSON number (CONS-018) | Integration | P0 | FR-050-AC-25 |
| TC-2070 | The cross-target verdict fixture refuses an optional, non-nullable collection and an optional, non-nullable single field written `null` in every target, the Python profiles refuse it where a mapping is validated, and the dataclass constructor reads a keyword `None` as absent | Integration | P0 | FR-054-AC-25, FR-066-AC-38, FR-066-AC-39 |
| TC-2071 | A field typed by a constrained string or integer alias, single, in a collection, as a map value and in a nested collection, validates a conforming value in every target and refuses a value that breaks the alias constraint | Integration | P0 | FR-100-AC-18 |
| TC-2072 | The generated frame check refuses a change between an absent member, a written `null` and a written value, including an empty collection, for strings and decimals, and accepts decimal values equal at the declared scale, as single members and as collections, and passes a copy of an instance, in the Rust, TypeScript and both Python targets | Integration | P0 | FR-156-AC-32, FR-156-AC-33, FR-156-AC-34, FR-156-AC-35, FR-156-AC-36, FR-156-AC-38, FR-156-AC-18 |
| TC-2073 | A generated crate with Decimal scalars, unique Decimal collections, Decimal collection defaults and collections with element constraints, over a range of name lengths, passes `cargo fmt --check` | Integration | P0 | FR-060-AC-3 |
| TC-2074 | A decimal is inside a bound by numeric value, and a unique collection of decimals repeats on two spellings of one value, in the Rust and TypeScript targets | Integration | P0 | FR-066-AC-40 |
| TC-2110 | A table of schema-violation sites (conditional, combinator, nested combinator, several violations under one node, across bundle members, envelope, date-time, rational bounds) gives the same `SCHEMA_VIOLATION` pointers in the oracle and the Rust IR reader, and the oracle's walk finds a site exactly when the pinned validator refuses | Integration | P0 | FR-036-AC-18, FR-036-AC-19, FR-068-AC-45, FR-068-AC-46 |
| TC-2111 | A pure transformation with both external lists non-empty, a startLine of 0, a missing `operands`, an `origin.source` with an extra member and two bad positions, and a record whose `kind` is `enum` each yield the sites the rule defines, and a rational bound with a defect is reported at the defect | Integration | P0 | FR-036-AC-20, FR-036-AC-21, FR-036-AC-22, FR-036-AC-23, FR-036-AC-24, FR-036-AC-25, FR-022-AC-7 |
| TC-2112 | A bundle with a schema-violation site gets no construct-obligation, 2^53, rational value-type or package-graph order diagnostic; `mappings` that is not an array and a date-time that is not RFC 3339 are refused; a date-time with a leap second at 23:59:60 UTC, a fraction, the year 0000 or a lower-case `t` or `z` is admitted | Integration | P0 | FR-036-AC-26, FR-036-AC-27, FR-036-AC-28, FR-036-AC-29 |
| TC-2113 | An effectful transformation with both external lists empty is refused at the transformation, or at `provenanceSources` when that is empty too; a decimal policy with `scale` above `precision` is refused at `scale` | Integration | P0 | FR-022-AC-8, FR-022-AC-9, FR-144-AC-5 |
| TC-2114 | The Rust IR reader refuses a manifest with a bad `sourceRoots` or a bad profile `name`, `exports`, `mappings` or `options` at the failing member | Integration | P0 | FR-068-AC-49, FR-068-AC-50, FR-068-AC-51 |
| TC-2115 | The enumerated schema-site sweep stays within its declared bundle count, reaches every `$def` and combinator branch of the bundle schema, and every pointer-compatible adapter agrees with the oracle on every bundle, with a list that is identical across two runs | Integration | P0 | FR-037-AC-12 |
| TC-2116 | Adding a corpus case does not change the bundle list the schema-site sweep enumerates | Integration | P0 | FR-037-AC-12 |
| TC-2100 | A constraint listed on one type that names another type through `appliesTo` refuses a violating value of the named type, single and as a collection element, accepts the declaring type unconstrained, and accepts a conforming value, in every target, including a bound a list states on an alias against its target and a nonEmpty over a minimum length of zero | Integration | P0 | FR-100-AC-19, FR-100-AC-23 |
| TC-2101 | An absent member that declares a string, integer, decimal (scale 0 and above, negative), boolean, enumeration or collection default, or a default on a member typed by an alias, or on a timestamp, duration, UUID or bytes member, reads as that default in Rust, TypeScript and both Python profiles | Integration | P0 | FR-156-AC-37, FR-066-AC-30, FR-054-AC-28 |
| TC-2102 | The generated crate passes `cargo fmt --check` for re-exports whose names share a prefix or differ by a number, constructor-built defaults over type names of every length, a deserializing constructor over fields of every width up to the packing limit, a wide integer scalar, and decimal and collection fields and scalars named with up to 80 characters | Integration | P0 | FR-060-AC-3 |
| TC-2103 | The generated JSON Schema carries the declared default of a string, integer, decimal at scale 0 and above, boolean, enumeration and collection member in wire form, an integer digit for digit, and carries none for a timestamp member | Integration | P0 | FR-100-AC-20, FR-100-AC-21 |
| TC-2104 | A constraint in a type's list that names a native type or a unit is refused with CONSTRAINT_NOT_APPLICABLE at the entry's pointer, and one that names a type of another package with UNRESOLVED_TYPE_REF, by the JSON Schema, Rust, TypeScript and both Python targets, which write no file | Integration | P0 | FR-100-AC-22, FR-054-AC-26, FR-064-AC-31 |
| TC-2105 | A repeated pattern, format or enumValues entry on one type or across an alias and its target, a pattern beside a grammar-backed format in either order, two grammar-backed formats, and a decimal bound or decimal uniqueness in a list that names a decimal type, are refused with UNDECLARED_LOSS by the JSON Schema backend | Integration | P0 | FR-100-AC-24, FR-100-AC-25 |
| TC-2140 | Each counter site (multiplicity lower and upper, map bound lower and upper, a source span's four positions, a minLength and a maxLength operand) is admitted at 9007199254740991 and refused with SCHEMA_VIOLATION at the counter at 9007199254740992 by the oracle and the Rust IR reader, and a decimal policy's precision and scale of 9007199254740992 are refused at the counter by the published schema | Integration | P0 | FR-144-AC-9, FR-144-AC-27 |
| TC-2141 | A counter of 9007199254740992 beside a schema-violation site adds no diagnostic to the sites in the Rust IR reader | Integration | P0 | FR-144-AC-28 |
| TC-2142 | A package graph naming its root twice or not at all, an entry out of identity order, and an imports or exports list out of order are each refused with SCHEMA_VIOLATION at the stated pointer by the Rust IR reader only when the bundle has no schema-violation site | Integration | P0 | FR-068-AC-52, FR-068-AC-53, FR-068-AC-54 |
| TC-2143 | A constraint whose appliesTo is the native Clock or an alias reaching it is admitted for max and min with a canonical non-negative rational, refused with CONSTRAINT_NOT_APPLICABLE for another keyword, with INVALID_OPERAND for a bad operand and with INTEGER_OUTSIDE_I128 for a part outside i128; the native Clock is admitted as a field typeRef, an alias target, a reference target and a result typeRef, and a clock member's own constraints are refused with INVALID_CLOCK_MEMBER; identically in the oracle and the Rust IR reader | Integration | P0 | FR-146-AC-26, FR-146-AC-27, FR-146-AC-28 |
| TC-2144 | A decimal bound at and beyond the subject's precision and scale is admitted and refused with INVALID_OPERAND by the Rust IR reader | Unit | P0 | FR-144-AC-29 |
| TC-2145 | An enumValues item inside and outside the subject's wire domain is admitted and refused by the Rust IR reader | Unit | P0 | FR-144-AC-30 |
| TC-2146 | A type or population whose kind names no constructs entry, a kind declared twice and an unused kind are refused with SCHEMA_VIOLATION at the kind by the oracle and the Rust IR reader, and a type is admitted once its entry is declared | Integration | P0 | FR-142-AC-21 |
| TC-2147 | A Rational scalar and a type-level unit on a type of another meaning are refused at the scalar and at the unit by the Rust IR reader and the oracle, and a Rational scalar on an undeclared kind raises the kind finding alone | Integration | P0 | FR-142-AC-22, FR-142-AC-23 |
| TC-2180 | A constraint naming an alias whose target names no declared type, in a type's list, a field's own list and a parameter's own list, raises nothing at its appliesTo and no CONSTRAINT_NOT_APPLICABLE, and the alias target raises UNRESOLVED_TYPE_REF alone | Integration | P0 | FR-050-AC-26, FR-050-AC-27 |
| TC-2181 | A decimal field, parameter, constraint subject and sequence items with no policy raise DECIMAL_POLICY_MISSING at the member, the constraint and the items, and a policy carried by the member, an alias or the scalar definition admits them | Integration | P0 | FR-144-AC-31, FR-144-AC-32, FR-144-AC-33 |
| TC-2182 | A decimal field that carries a policy over a scalar definition or an alias that carries one raises DECIMAL_POLICY_CONFLICT at the nearer node's decimal | Integration | P0 | FR-144-AC-34, FR-144-AC-35 |
| TC-2183 | enumValues on a boolean field admits boolean items and refuses another item with INVALID_OPERAND at the item, and a min bound raises CONSTRAINT_NOT_APPLICABLE alone | Integration | P0 | FR-144-AC-36 |
| TC-2184 | The native Clock is admitted as a sequence items, a map values and a variant payloadType, directly or through an alias | Integration | P0 | FR-146-AC-29, FR-146-AC-30, FR-146-AC-31 |
| TC-2185 | A nullable clock field, parameter or result and a clock field with a default, unit, decimal or textProfile raise INVALID_CLOCK_MEMBER at that member | Integration | P0 | FR-146-AC-32, FR-146-AC-33 |
| TC-2186 | A map values, a variant payloadType, an operation returns and a reference target that reach decimal with no policy raise DECIMAL_POLICY_MISSING at that member, and a policy on the alias or scalar admits them | Integration | P0 | FR-144-AC-37 |
| TC-2187 | A map values, a variant payloadType, an operation returns and a reference target whose walk passes two policy nodes raise DECIMAL_POLICY_CONFLICT at the nearer node's decimal | Integration | P0 | FR-144-AC-38 |
| TC-2188 | Two walks sharing the nearer policy node raise one DECIMAL_POLICY_CONFLICT at that node | Integration | P0 | FR-144-AC-39 |
| TC-2189 | When a walk passes two policy nodes, the nearer policy judges a bound operand | Integration | P0 | FR-144-AC-40 |
| TC-2190 | A min bound on a string field and on a uuid field, and an uncompilable pattern on an integer field, raise CONSTRAINT_NOT_APPLICABLE alone | Integration | P0 | FR-029-AC-9 |
| TC-2191 | The native Clock is accepted as a tuple position typeRef | Integration | P0 | FR-146-AC-2 |
| TC-2130 | A crate generated for named sequences and maps that state `nonEmpty` or `unique` in their own lists, used as single, optional, nullable and collection members, compiles and passes clippy with warnings denied | Integration | P0 | FR-054-AC-27 |
| TC-2131 | A declared default that is not its member's type spelling or breaks a constraint on the member (alias length, range, timestamp, UUID, duration, boolean, string, bytes, enumeration, unsafe integer, a default on a proved-pattern member, a decimal over its bound by its last digit, a default on a named sequence, and a repeating default on a unique collection) is refused with UNREPRESENTABLE_DEFAULT_VALUE at the default by every target, and a default at the edge is accepted | Integration | P0 | FR-100-AC-27 |
| TC-2132 | The generated crate passes `cargo fmt --check` for default functions whose signatures pass 100 columns over each form of member, guards over member names and wire bindings, serde attributes over record names, each of 1 to 79 characters, and collection defaults of nine to fourteen items, newtype accessors and deserialization over alias target names of 1 to 120 characters, struct, enum and impl headers over record, enumeration, alias, named sequence and named map names of 1 to 120 characters, and date and date-time minimum checks over member names of 1 to 120 characters | Integration | P0 | FR-060-AC-3 |
| TC-2133 | A named sequence or map that states `nonEmpty`, a field of named sequences with multiplicity bounds, and nullable and collection uses of such a type, refuse a violating value and accept a conforming one in every target | Integration | P0 | FR-054-AC-27 |
| TC-2134 | A member that holds a named sequence stating `unique` (in its own list or a list that names it), through an alias, as a map value, as the item of another named sequence, or as a record sequence whose items differ by an absent member and a null one, refuses a repeated item (an integral float repeating its integer, and a field whose multiplicity states unique, included) and accepts distinct items in every target, including both Python profiles | Integration | P0 | FR-156-AC-39, FR-100-AC-26 |
| TC-2135 | A required member whose default is built through a constructor (timestamp, UUID, duration, alias) returns the call as the function's value, and the generated crate passes clippy | Integration | P0 | FR-054-AC-28 |
| TC-2136 | An absent member that declares a default, a null default on a nullable timestamp member included, compares as that default in the frame check of Rust, TypeScript and both Python profiles | Integration | P0 | FR-156-AC-37 |
| TC-2137 | The constructor of the pydantic model and of the dataclass, by keyword and positionally, refuses a repeated item in a unique named sequence | Integration | P0 | FR-156-AC-39 |
| TC-2160 | A bound on a duration member is refused once with UNORDERED_SUBJECT at its pointer by every target; a bound on a timestamp member is a declared loss in JSON Schema and both Python targets, a bound on a date member is one in JSON Schema alone, and the other targets generate | Integration | P0 | FR-100-AC-28, FR-100-AC-31 |
| TC-2161 | `unique` in a type's list, in a list that names a map, over an alias of a map and in a member's own list is refused once with CONSTRAINT_NOT_APPLICABLE at its pointer by every target | Integration | P0 | FR-100-AC-29 |
| TC-2162 | A unique named sequence validated as a document root, or given as a built instance, refuses a repeated item in both Python profiles | Integration | P0 | FR-156-AC-39 |
| TC-2163 | Every target accepts the eight format names, and a name outside them is refused once with UNKNOWN_FORMAT at one pointer by every target | Integration | P0 | FR-100-AC-30, FR-100-AC-32 |
| TC-2164 | Email, URI, duration, date, date-time and UUID values, whether the member names the native type, a declared scalar or a format, are decided alike by JSON Schema (asserting formats), Rust, TypeScript and both Python targets | Integration | P0 | FR-100-AC-30, FR-100-AC-33, FR-100-AC-34, FR-066-AC-41, FR-066-AC-42 |
| TC-2165 | A unique named sequence over a record generates, in every target and both Python profiles, at every alias name length from 1 to 40 characters, and the Python model keeps its walk | Integration | P0 | FR-156-AC-39 |
| TC-2166 | A leap second and a sub-millisecond fraction are ordered by the UTC key against inclusive and exclusive bounds in Rust and TypeScript | Integration | P0 | FR-100-AC-28, FR-066-AC-42 |
| TC-2167 | A unique sequence or multiplicity whose items hold a decimal or float32 member is a declared loss in JSON Schema and both Python targets, and Rust and TypeScript compare by value | Integration | P0 | FR-100-AC-35 |
| TC-2200 | A member restriction beside a type restriction generates in every target with no loss diagnostic, and no target refuses what it can enforce: pattern over pattern (a direct alias, a grammar format, a format over a pattern, an alias chain, a list that names the type, and a nullable and a collection member), format over a format of a grammar or of another name, date-time over date and date over date-time, enumValues over enumValues, enumValues with a pattern, a grammar format, a length, a numeric bound or a date format on either side (a float or integer enumeration beside a min, max, exclusiveMin or exclusiveMax, each way), and a pattern or a length over a date format; a pattern beside a length, and a member over a type with no restriction, generate everywhere; a decimal enumeration over a decimal enumeration, and an integer enumeration beside a wide bound in either direction (a safe number beside a wide string), are each refused once for the member with UNDECLARED_LOSS by the JSON Schema backend and both Python targets, while Rust and TypeScript accept the canonical integer string and refuse the number, and an inherited member is reported once; five-target rows decide two- and three-alias chains | Integration | P0 | FR-100-AC-36, FR-100-AC-41, FR-100-AC-42, FR-100-AC-43, FR-100-AC-44, FR-100-AC-46, FR-100-AC-48, FR-100-AC-51, FR-054-AC-31 |
| TC-2201 | A member that restates a length bound over a string type, a numeric bound over a float32, float64 or integer type, or a pattern or grammar format beside a length, refuses a value that breaks either in JSON Schema, Rust, TypeScript and both Python targets | Integration | P0 | FR-100-AC-37, FR-100-AC-38, FR-100-AC-45, FR-100-AC-47 |
| TC-2202 | Two date-times that differ only after the eighteenth fraction digit are ordered by Rust and TypeScript against inclusive and exclusive bounds, and a default that breaks such a bound is refused | Integration | P0 | FR-100-AC-39, FR-066-AC-44, FR-054-AC-30 |
| TC-2203 | A map whose keys type carries a constraint in its own list, in a list that names it or through an alias chain is refused once with UNSUPPORTED_MAP_KEY at the pointer of its keys by every target, and a map with an unconstrained keys type generates in every target | Integration | P0 | FR-100-AC-40, FR-066-AC-43, FR-054-AC-29 |
| TC-2210 | The generated pydantic and dataclass models hold the restrictions a member states beside its type's in an emitted validator, over single, nullable and collection members, with a pattern ended at the end of the text and a control escape translated, refuse a constructor-built instance (keyword arguments in both, positional in the dataclass), and carry none for a member whose restrictions one schema object holds | Integration | P0 | FR-156-AC-40, FR-156-AC-41, FR-156-AC-42 |
| TC-2211 | Five-target rows decide every pair of a member restriction beside a type restriction in both directions (the value that satisfies both, the value that breaks the type's and the value that breaks the member's) in a plain, a nullable, a collection, a by-name and an alias-chain member | Integration | P0 | FR-100-AC-36, FR-100-AC-41, FR-100-AC-42, FR-100-AC-43, FR-100-AC-44 |
| TC-2212 | An alias of an alias over a native string, float, boolean, uuid, bytes, timestamp or duration, and an integer alias that states an enumeration in its own list or along its chain, are decided by every target as the chain states | Integration | P0 | FR-100-AC-49, FR-100-AC-50 |
| TC-2220 | An enumValues constraint on a field typed JsonObject raises CONSTRAINT_NOT_APPLICABLE alone in every reader and the oracle | Integration | P0 | FR-029-AC-10 |
| TC-2221 | An enumValues constraint on a field typed by an enumeration raises CONSTRAINT_NOT_APPLICABLE alone in every reader and the oracle | Integration | P0 | FR-029-AC-11 |
| TC-2222 | A min bound holding a JSON number on a datetime, date or duration field raises INVALID_OPERAND at the operand in every reader and the oracle | Integration | P0 | FR-029-AC-12 |
| TC-2223 | Withdrawn (the Rust TypeScript admission was deleted in PLAT-2336): The Rust TypeScript admission refuses a map keyed by a declared uuid or duration scalar, and by a bytes scalar, with INVALID_MAP_KEY at keys, and admits a map keyed by a string or integer scalar | Unit | P0 | FR-068-AC-55 |
| TC-2224 | A map keyed by a declared uuid scalar, a declared duration scalar or a constrained bytes scalar is refused once with INVALID_MAP_KEY at keys by all five targets | Integration | P0 | FR-068-AC-56 |
| TC-2225 | An enumValues constraint holding a decimal inside the policy in the own list of a field typed by an alias of a decimal scalar is admitted by every reader and the oracle | Integration | P0 | FR-144-AC-41 |
| TC-2226 | A decimal field or parameter with a defaultValue outside its decimal policy raises INVALID_DEFAULT_VALUE at the defaultValue in every reader and the oracle | Integration | P0 | FR-144-AC-42 |
| TC-2227 | An integer field with a JSON number defaultValue raises INVALID_DEFAULT_VALUE at the defaultValue in the Rust IR reader | Unit | P0 | FR-144-AC-43 |
| TC-2228 | An option whose inner is the native Clock or an alias of it raises INVALID_OPTION_INNER at inner in the oracle | Integration | P0 | FR-148-AC-10 |
| TC-2229 | An alias whose target names a field or an operation parameter raises UNRESOLVED_TYPE_REF at its target in the Rust IR reader | Integration | P0 | FR-050-AC-28 |
| TC-2230 | An operation returns typed the native decimal and carrying its own decimal policy is admitted by every reader and the oracle | Integration | P0 | FR-144-AC-44 |
| TC-2231 | An operation returns carrying a decimal policy over an alias carrying one raises DECIMAL_POLICY_CONFLICT at the returns decimal in every reader and the oracle | Integration | P0 | FR-144-AC-45 |
| TC-2232 | An alias over the native decimal with no policy and no walk start, and an option naming it, are admitted by every reader and the oracle | Integration | P0 | FR-144-AC-46 |
| TC-2233 | An alias chain of any length ending at nothing raises UNRESOLVED_TYPE_REF at the last target only in every reader and the oracle | Integration | P0 | FR-050-AC-29 |
| TC-2234 | Aliases forming a cycle raise ALIAS_CYCLE at the target of each alias in the cycle only, and a constraint naming one raises nothing at appliesTo | Integration | P0 | FR-050-AC-30 |
| TC-2235 | A position naming a declared alias that ends at nothing or in a cycle raises nothing at the position and its own constraints are not judged | Integration | P0 | FR-050-AC-31 |
| TC-2236 | A field typed by an alias whose target names a field raises UNRESOLVED_TYPE_REF at that target and no ALIAS_CYCLE in the Rust IR reader | Integration | P0 | FR-050-AC-32 |
| TC-2237 | An alias whose target names a field or an operation parameter ends its chain there in every reader and the oracle: a constraint naming the alias is not judged and a decimal walk through it ends | Integration | P0 | FR-050-AC-33 |
| TC-2238 | A tuple position typeRef naming the native decimal with no policy raises DECIMAL_POLICY_MISSING, and one over an alias carrying a policy over a decimal that carries one raises DECIMAL_POLICY_CONFLICT, in every reader and the oracle | Integration | P0 | FR-144-AC-47 |
| TC-2239 | Withdrawn (the Rust TypeScript admission was deleted in PLAT-2336): The Rust TypeScript admission refuses a map whose keys names no declared type with UNRESOLVED_MAP_KEY at keys | Integration | P0 | FR-068-AC-57 |
| TC-2240 | A member typed by an alias chain of one, two or three aliases over an integer (a safe and a wide range, an enumeration, a bound, and an enumeration with a bound) and over a `float32` (a bound and an enumeration, alone and together) generates a Rust crate that compiles and is decided alike by JSON Schema, Rust, TypeScript and both Python targets | Integration | P0 | FR-054-AC-32, FR-100-AC-55 |
| TC-2241 | The JSON Schema pattern spells `\d`, `\w`, `\s`, `\D`, `\W`, `\S` and `.` as the characters ECMA-262 gives them, inside and outside a class, and leaves an escaped dot and a class that holds a dot as written | Unit | P0 | FR-100-AC-52 |
| TC-2242 | Five-target rows decide an Arabic-Indic digit against `\d`, `\D`, a non-ASCII letter against `\w`, `\W`, a space, U+00A0, U+FEFF and U+0085 against `\s`, a class that mixes an escape with its negation, a negated class holding one negated escape, a class escape before a dash, a caret after an escape, `\b` and `[` in a class, `[^]`, and a line feed, a carriage return, U+2028 and U+2029 against `.`, in a plain member and in a member over an enumeration | Integration | P0 | FR-100-AC-53 |
| TC-2243 | Five-target rows decide a number that reads as an enumerated binary32 value and one that reads as another, against a member enumeration over a `float32` type with a maximum, and against a `float32` enumeration or maximum in an alias chain of one to three aliases | Integration | P0 | FR-100-AC-54 |
| TC-2244 | Five-target rows decide a value that breaks a length, a pattern or a bound that a later alias states over an alias that lists its values (a string and an integer), through a chain of two and three aliases | Integration | P0 | FR-100-AC-56, FR-156-AC-43 |
| TC-2245 | Five-target rows decide a JSON string, a JSON boolean and a JSON number against a plain, a collection and an alias-typed member of an integer, float32, float64, boolean and string subject | Integration | P0 | FR-156-AC-44 |
| TC-2246 | A byte order mark in an enumeration value or a pattern of a generated TypeScript validator is kept | Integration | P0 | FR-066-AC-45 |
| TC-2247 | Generating a document whose type or member states a pattern with `\b`, a lookahead, a backreference, `\p{L}`, `\u{41}`, a named group or an empty class `[]`, `[]a]`, or a negated class holding a negated escape beside another member is refused by all five targets with exactly one `UNSUPPORTED_PATTERN` | Integration | P0 | FR-100-AC-57 |
| TC-2250 | Generating a document whose type or member states a pattern with a quantifier after a quantifier (`a{1,2}{3}`, `a{2}{3}`, `a+{2}`, `a?{2}`) or a braced quantifier with no atom (`^{3}`, `(?:{3})`, `a|{3}`) is refused by all five targets with exactly one `UNSUPPORTED_PATTERN`, and `a+?`, `a*?`, `a{2}?` generate | Integration | P0 | FR-100-AC-58 |
| TC-2251 | Five-target rows decide values with a character outside the Basic Multilingual Plane against `^.*$`, `^[^"]+$`, `^a.*b$`, `^[^@]+@[^@]+$`, `^[a-z]*$`, `^\d+$`, `^😀$`, `^.$`, `^a.b$`, `^\D$`, `^[^x]$`, `^.?$`, `^[\s\S]$` and `^a.` alike | Integration | P0 | FR-100-AC-59, FR-100-AC-60, FR-100-AC-61 |
| TC-2252 | Generating a document whose type or member states `^.{2}$`, `^.+.+$`, `^.?.?$`, `^[\s\S]{3}$`, `^.*a.$` or `^(?:a|.)*$` is refused by all five targets with exactly one `UNSUPPORTED_PATTERN` naming the construct | Integration | P0 | FR-100-AC-62 |
| TC-2253 | Generating a document whose type or member states `^😀+$`, `^[😀]$`, `^\ud83d$`, `^[\ud83d]$` or a lone surrogate is refused by all five targets with exactly one `UNSUPPORTED_PATTERN` naming the construct | Integration | P0 | FR-100-AC-63 |
| TC-2254 | Five-target rows decide a value that breaks a length, a pattern or a bound of an enumeration document root, a string, an integer and a float, in an alias chain of one to three aliases | Integration | P0 | FR-156-AC-45 |
| TC-2255 | The validator the Python target emits for a restated pattern refuses every value when the pattern does not compile under `re`, and does not raise | Unit | P0 | FR-156-AC-42 |
| TC-2256 | The schema and the Python models write a literal brace, a class that spans the surrogate block, a null escape, a control escape and class set-operation characters so that every target decides the same rows | Integration | P0 | FR-100-AC-59, FR-100-AC-64, FR-100-AC-66 |
| TC-2257 | An identity escape of an ASCII letter or a numbered escape in a class is refused by every target with one UNSUPPORTED_PATTERN | Integration | P0 | FR-100-AC-65 |
| TC-2258 | The validator of an enumeration document root holds the restrictions beside the values, not the values, and is absent when only the implied bounds remain | Integration | P0 | FR-156-AC-46 |
| TC-2259 | Every `pattern` the JSON Schema backend writes for the target-verdict fixture compiles with the `u` flag, and the schema decides the rows that write escaped punctuation, a lone brace or bracket and a negated class spanning the surrogate block | Integration | P0 | FR-100-AC-59, FR-100-AC-67 |
| TC-2260 | A unique constraint over a map, in a type's list, in a list that names the map, over an alias of the map and in a member's own list, raises CONSTRAINT_NOT_APPLICABLE alone in every reader and the oracle | Integration | P0 | FR-029-AC-14 |
| TC-2261 | A decimal policy on a field or parameter typed by an integer scalar raises DECIMAL_POLICY_CONFLICT at its decimal alone in every reader and the oracle | Integration | P0 | FR-144-AC-48 |
| TC-2262 | A decimal policy on an operation returns typed by an integer scalar raises DECIMAL_POLICY_CONFLICT at the returns decimal alone in every reader and the oracle | Integration | P0 | FR-144-AC-49 |
| TC-2263 | A string scalar definition carrying a decimal policy that several fields name raises one DECIMAL_POLICY_CONFLICT at its decimal in every reader and the oracle | Integration | P0 | FR-144-AC-50 |
| TC-2264 | A sequence definition and a record definition carrying a decimal policy each raise one DECIMAL_POLICY_CONFLICT at their decimal in every reader and the oracle | Integration | P0 | FR-144-AC-51 |
| TC-2265 | An alias carrying a decimal policy over an integer scalar raises one DECIMAL_POLICY_CONFLICT at its decimal whether or not a position names it in every reader and the oracle | Integration | P0 | FR-144-AC-52 |
| TC-2266 | An operation returns over the native Clock carrying a decimal policy raises DECIMAL_POLICY_CONFLICT at the returns decimal and no INVALID_CLOCK_MEMBER in every reader and the oracle | Integration | P0 | FR-144-AC-53 |
| TC-2267 | A field carrying a decimal policy whose typeRef names an alias that ends at nothing raises nothing at its decimal in every reader and the oracle | Integration | P0 | FR-144-AC-54 |
| TC-2268 | An integer field whose default is outside i128 raises INTEGER_OUTSIDE_I128 at the defaultValue and no INVALID_DEFAULT_VALUE in every reader and the oracle | Integration | P0 | FR-144-AC-55 |
| TC-2269 | A float32 field whose default is a number that is no binary32 value raises INVALID_DEFAULT_VALUE at the defaultValue in every reader and the oracle | Integration | P0 | FR-144-AC-56 |
| TC-2270 | A collection integer field whose default array holds a JSON number raises INVALID_DEFAULT_VALUE at the defaultValue and not at the element in every reader and the oracle | Integration | P0 | FR-144-AC-57 |
| TC-2271 | A string field whose default is a JSON number and a boolean field whose default is a string raise no diagnostic in every reader and the oracle | Integration | P0 | FR-144-AC-58 |
| TC-2272 | A field carrying a unit whose typeRef names an alias that ends at nothing or closes a cycle raises nothing at its unit in every reader and the oracle | Integration | P0 | FR-050-AC-34 |
| TC-2273 | A map whose keys names an alias that ends at nothing raises nothing at keys in the Rust IR reader and the oracle | Integration | P0 | FR-068-AC-58 |
| TC-2274 | The oracle raises UNRESOLVED_MAP_KEY at the keys of a map that names no declared type or names a field | Integration | P0 | FR-068-AC-59 |
| TC-2275 | The oracle raises INVALID_MAP_KEY at the keys of a map keyed by a record, a decimal, a clock or a sequence, and admits a string, an integer and an enumeration key | Integration | P0 | FR-068-AC-60 |
| TC-2276 | An option whose inner names no declared type raises UNRESOLVED_OPTION_INNER alone in the Rust IR reader and the oracle | Integration | P0 | FR-148-AC-11 |
| TC-2277 | An option whose inner is an option or an alias of one raises INVALID_OPTION_INNER alone in the Rust IR reader and the oracle | Integration | P0 | FR-148-AC-12 |
| TC-2278 | A sequence items, a map values and a variant payloadType that name no declared type raise UNRESOLVED_ELEMENT_TYPE and UNRESOLVED_VARIANT_PAYLOAD in the Rust IR reader and the oracle | Integration | P0 | FR-068-AC-61 |
| TC-2279 | Withdrawn (retired in PLAT-2337): A tuple position typeRef that is the only walk reaching an alias carrying a decimal policy over a decimal scalar carrying one raises DECIMAL_POLICY_CONFLICT at the alias decimal and nothing else in every reader and the oracle | Integration | P0 | FR-144-AC-47 |
| TC-2280 | An alias carrying a decimal policy over the native Clock or over a unit raises one DECIMAL_POLICY_CONFLICT at its decimal in every reader and the oracle | Integration | P0 | FR-144-AC-59 |
| TC-2281 | An alias carrying a decimal policy whose target names a field raises nothing at its decimal and the target raises UNRESOLVED_TYPE_REF in every reader and the oracle | Integration | P0 | FR-144-AC-60 |
| TC-2282 | An integer field whose default array holds an integer outside i128 raises INTEGER_OUTSIDE_I128 whether the element comes first or second in every reader and the oracle | Integration | P0 | FR-144-AC-61 |
| TC-2283 | An array default on a single-valued member and a non-array default on a multi-valued member raise INVALID_DEFAULT_VALUE whatever the subject other than any in every reader and the oracle | Integration | P0 | FR-144-AC-62 |
| TC-2284 | An option inner of a native name outside the library, a well-formed unit and a malformed unit raise INVALID_OPTION_INNER, nothing and UNRESOLVED_TYPE_REF in every reader and the oracle | Integration | P0 | FR-148-AC-13 |
| TC-2285 | Withdrawn (retired in PLAT-2337): A sequence items, a map values and a variant payloadType typed by a unit are admitted by the TypeScript v1-1 reader and the Python reader | Integration | P0 | FR-146-AC-6 |
| TC-2290 | The differential run decides corpus case PROV-026, a `sourceLocus` whose `sourceIdentity` ends in a line feed, as one `SCHEMA_VIOLATION` at the identity in the oracle and the Rust readers | Integration | P0 | FR-068-AC-47 |
| TC-2291 | A single-valued JsonObject field with an array default and a collection JsonObject field whose default holds a null element raise no diagnostic in the Rust IR reader and the oracle (corpus case DEF-023) | Integration | P0 | FR-144-AC-63 |
| TC-2292 | A null default on a member that is not nullable, a collection member and a single-valued integer member, raises no diagnostic in the Rust IR reader and the oracle (corpus case DEF-022) | Integration | P0 | FR-144-AC-64 |
| TC-2293 | A field, a sequence items, a map values and a variant payloadType typed by a unit are admitted by the Rust IR reader and the oracle (corpus case UNIT-006) | Integration | P0 | FR-146-AC-34 |
| TC-2294 | A max constraint whose appliesTo is a unit reference is admitted by the Rust IR reader and the oracle (corpus case CONS-065) | Integration | P0 | FR-146-AC-35 |
| TC-2295 | A max constraint whose appliesTo is a unit reference and whose operand is not a canonical rational raises INVALID_OPERAND at operands/value in the Rust IR reader and the oracle (corpus case CONS-066) | Integration | P0 | FR-146-AC-23 |
| TC-2296 | A reference or relationship target equal to a graph export of an imported package is accepted, and one no source provides beside a declared import is refused with UNRESOLVED_TYPE_REF or UNRESOLVED_RELATIONSHIP_TARGET at the target, by the Rust IR reader and the oracle (corpus cases REF-005, REF-007, REL-010, REL-011); the Rust IR reader also refuses it when the import names that absent export. | Integration | P0 | FR-050-AC-19, FR-036-AC-15, FR-036-AC-16 |
| TC-2297 | A reference or relationship target equal to an export of the root package alone, which the document does not declare, is refused with UNRESOLVED_TYPE_REF or UNRESOLVED_RELATIONSHIP_TARGET at the target by the Rust IR reader and the oracle (corpus cases REF-012, REL-012) | Integration | P0 | FR-050-AC-19, FR-036-AC-15, FR-036-AC-16 |
| TC-2298 | The compiler's package resolver leaves the root package's exports out of the imported exports, and refuses an import naming an export its package lacks with IMPORT_EXPORT_MISSING at that entry | Unit | P0 | FR-050-AC-19, FR-047-AC-8 |
| TC-2299 | A repeated consumer policy export, a repeated enumValues entry, an empty positions list beside a kind that names no entry, and a non-string frame entry are each refused at the site the schema gives, by the Rust IR reader and the oracle (corpus cases ENV-017 to ENV-020) | Integration | P0 | FR-068-AC-46, FR-036-AC-10 |
| TC-2300 | No corpus case builds a bundle declaring a construct of the alias shape | Unit | P1 | FR-036-AC-30 |
| TC-2380 | Spec-bundle `Fails:` rows for a record and both float widths match the equivalent TypeSpec operations. An operation with a row retains its heading origin, and an operation without a row retains its IR. | Integration | P0 | FR-157-AC-27 |
| TC-2381 | Unknown and non-instantiable failure types refuse a spec-bundle lift at the authored type with the FR-157 reader codes in the diagnostics sidecar. | Integration | P0 | FR-157-AC-28 |
| TC-2390 | The shared reader admits a closed enum state field on a concrete mutable machine and refuses wrong shapes, ineffective identities, inadmissible fields and mismatched domains at `stateField`. Binding refuses a semantic default of an otherwise admitted enum case while the unbound control accepts that default. The pre-change schema rejects the new member and the unbound fixture retains its normalized bytes. The updated schema and reader agree on the structural membership cases. | Integration | P0 | FR-141-AC-12, FR-141-AC-13 |
| TC-2391 | The native semantic and TypeScript compatibility classifiers report the addition, removal and retargeting of `stateField` on one type as breaking and classify a newly added bound machine as a type addition. | Integration | P0 | FR-051-AC-43 |
| TC-2392 | Compare the complete normalized used `constructs` entry across public TypeSpec and spec-bundle compilation of the same released module, including a variation with a changed module version that stops selecting `min_operations`. Compare state, trigger and ordinal transition identities, including coincident transition triples. Missing and wrong module selections and a decorated base-model subtype refuse at the decorator. A bound model refuses `@relationship` at its application while the record control accepts it. Undecorated input retains its previous IR. | Integration | P0 | FR-052-AC-22, FR-053-AC-21 |
| TC-2393 | Public lift with the pinned production business module composes the authored state field, state enum and transition tables with FR-095 identities. Assert the value locus for unknown, ambiguous or inadmissible fields, the heading locus for an empty section, and the extraction locus for malformed content. The control with no section retains its IR. | Integration | P0 | FR-143-AC-18 |
| TC-2394 | Exercise snapshot admission independently of mutation on every target. Explicit nonterminal and terminal states are admitted, and absent, null and unknown states are refused. Rust serialization preserves the admitted field representation. | Integration | P0 | FR-156-AC-47 |
| TC-2395 | Generated Rust consumer checks demonstrate field privacy and guarded mutation. A true-guard inherited edge succeeds in one valid instance and returns `SUBSET_VIOLATION` in another that forbids the candidate state through an ordinary subset rule. A retry after success returns `TRANSITION_NOT_DECLARED` from the new state. Assert unchanged values on these refusals and on independent invalid-trigger, invalid-target and false-guard probes. A state getter claiming a generated frame method name refuses generation with `NAME_COLLISION`. The unbound control generates the frame method. | Integration | P0 | FR-156-AC-48 |
| TC-2396 | Rust omits the transitions advisory on the fully covered fixture while retaining its guard advisory. Adding one unbound inheritor restores the advisory for the shared transition. When a later abstract transition has no concrete receiver, the advisory points there ahead of an earlier uncovered callable-only transition. With only callable-only gaps the advisory names the first helper. Other targets retain their transitions advisory, and the unbound golden retains package bytes and advisories. | Integration | P0 | FR-142-AC-8, FR-156-AC-49, FR-156-AC-50 |
| TC-2397 | A generated crate built against real `serde_json` with and without `arbitrary_precision` reads the same numbers into an `any` member, a nested value, an unknown member and a buffered union payload, including 128-bit integers, and refuses a number beyond the `f64` range | Integration | P0 | FR-054-AC-33, FR-054-AC-15 |
| TC-2398 | An object read from text that spells out the number form of `serde_json` stays an object in both builds, whichever order a union payload has; parsed to a `Value` first, it differs only with `arbitrary_precision` | Integration | P0 | FR-054-AC-34 |
| TC-2440 | With the original checkout unavailable, a compiler and bundle built from the archive compile a package to IR 2.0.0 and generate with the bundle's own support files. The installed reader refuses each retired contract version at contractVersion | Integration | P0 | FR-158-AC-1, FR-158-AC-2 |
| TC-2441 | The release assessment requires a passing candidate-specific program disposition, technical checks, including the author workflow, and publication review to recommend go. Mismatched or unresolved evidence, failed checks and a missing author workflow each hold. The assessment records the publication review and pending human decisions | Inspection | P0 | FR-158-AC-7, FR-158-AC-8, NFR-040-AC-7 |
| TC-2442 | The bill of materials names the compiler build dependencies, each canary package's dependencies and every component the bundle redistributes, including the Rust standard library, with the resolved versions exercised | Integration | P0 | FR-158-AC-9 |
| TC-2446 | Generate and inspect the manifested contract companion | Integration | P0 | FR-160-AC-1 |
| TC-2447 | Resolve operation clauses within the owner | Integration | P0 | FR-160-AC-2 |
| TC-2448 | Compile generated model and companion independently | Integration | P0 | FR-160-AC-3 |
| TC-2449 | Refuse checked claims for another owner, operation or phase | Unit | P0 | FR-161-AC-1 |
| TC-2450 | Refuse stale revisions and changed checked artifacts | Unit | P0 | FR-161-AC-2 |
| TC-2451 | Refuse same-version contract edits before launch | Unit | P0 | FR-161-AC-3 |
| TC-2452 | Evaluate both invariant verdicts through FSL | Integration | P0 | FR-162-AC-1 |
| TC-2453 | Evaluate both precondition verdicts with only pre-call input | Integration | P0 | FR-162-AC-2 |
| TC-2454 | Qualify exact input and refuse unsupported presence | Integration | P0 | FR-162-AC-3 |
| TC-2455 | Evaluate postconditions and a void return through FSL | Integration | P0 | FR-163-AC-1 |
| TC-2456 | Refuse discontinuous or uncompleted operations | Integration | P0 | FR-163-AC-2 |
| TC-2457 | Check exact adjacent integer results through FSL | Integration | P0 | FR-163-AC-3 |
| TC-2458 | Preserve missing-input and wrong-kind refusal causes | Unit | P0 | FR-164-AC-1 |
| TC-2459 | Classify decisive outcomes and non-verdicts | Unit | P0 | FR-164-AC-2 |
| TC-2510 | Admit pinned native model inputs and refuse missing providers | Integration | P0 | FR-180-AC-1 |
| TC-2511 | Derive ISO records from the pinned Quoin Markdown | Integration | P0 | FR-181-AC-1 |
| TC-2512 | Map populated aliases, cardinality and annotations and refuse ambiguity | Integration | P0 | FR-181-AC-2 |
| TC-2513 | Check scoped identities, relationship resolution and source losses | Integration | P0 | FR-182-AC-1, FR-182-AC-2 |
| TC-2514 | Construct and validate four generated model profiles with exact scalar values | Integration | P0 | FR-183-AC-1 |
| TC-2515 | Preserve dataclass presence and refuse explicit null in a non-nullable field | Integration | P0 | FR-183-AC-2 |
| TC-2516 | Round-trip native payloads through all directed profile pairs | Integration | P0 | FR-184-AC-1 |
| TC-2517 | Refuse swapped and stale native model envelopes | Integration | P0 | FR-184-AC-2 |
| TC-2540 | Check native companion manifests, independent model use and advisory retention | Integration | P0 | FR-185-AC-1 |
| TC-2541 | Compile and exercise native companions with mapped names and aliases | Integration | P0 | FR-185-AC-2 |
| TC-2546 | Refuse unapproved descriptors and captures before FSL evaluation | Integration | P0 | FR-186-AC-1 |
| TC-2547 | Refuse unavailable and incompatible installed FSL drivers | Integration | P0 | FR-186-AC-2 |
| TC-2552 | Apply explicit population coverage, capture and receiver continuity per phase | Integration | P0 | FR-187-AC-1 |
| TC-2553 | Qualify exact integers and presence from native model admission | Integration | P0 | FR-187-AC-2 |
| TC-2560 | Compare all generated host verdicts and clause diagnostics against FSL | Integration | P0 | FR-188-AC-1 |
| TC-2561 | Require explicit non-verdicts for skipped, unbound, unsupported and failed checks | Integration | P0 | FR-188-AC-2 |
| TC-2570 | Measure the real checked driver and generated native companion routes | Integration | P1 | FR-189-AC-1 |
| TC-2590 | Stage the bundle, source archive and checksums, and refuse a guide that advertises a host without a bundle | Integration | P0 | FR-190-AC-1 |
| TC-2591 | Run the guide's download and verification from a local server, and stop on a missing or altered bundle | Integration | P0 | FR-190-AC-2 |
| TC-2592 | Set up offline with only the stated prerequisites, move the bundle, and repeat every command | Integration | P0 | FR-190-AC-3 |
| TC-2593 | Give the same outputs with an unrelated Python environment and hostile variables set | Integration | P0 | FR-190-AC-4 |
| TC-2594 | Compile and inspect both dialects from the author workspace | Integration | P0 | FR-190-AC-5 |
| TC-2595 | Prepare the author's module declarations from schemas and from TypeSpec | Integration | P0 | FR-190-AC-6 |
| TC-2596 | Generate four outputs from each dialect's IR and exercise eight separate consumers | Integration | P0 | FR-190-AC-7 |
| TC-2597 | Refuse each invalid input with its exit status and diagnostic and keep the existing output | Integration | P0 | FR-190-AC-8 |
| TC-2598 | Name each missing or wrong-version prerequisite and missing support package, and run the commands that need none | Integration | P0 | FR-190-AC-9 |
| TC-2599 | Refuse a bundle with a missing notice or a licence that is not accepted for the component | Unit | P0 | FR-190-AC-10 |
| TC-2600 | Hold the release for a failed, absent or mismatched author workflow, and keep the program and publication holds when it passes | Integration | P0 | FR-190-AC-11 |
| TC-2601 | Refuse a bundle whose native files have a strong glibc reference above 2.35 | Integration | P0 | FR-190-AC-12 |
| TC-2602 | Run the guide against the public location before the release is announced | Manual | P0 | FR-190-AC-13 |
| TC-2603 | Refuse a command executable that contains a build path, the Cargo home or the building user's name | Integration | P0 | FR-190-AC-14 |
| TC-2604 | Refuse a bundle with a Python package that is not listed, or without a listed one | Unit | P0 | FR-190-AC-15 |
| TC-2605 | Compare the bundled Python generation with the complete locked environment, and hold a difference, an empty target or an absent record | Integration | P0 | FR-190-AC-16 |
| TC-2610 | Lower one module for a release version that differs from its manifest version and refuse absent and malformed release versions | Unit | P0 | FR-155-AC-10 |
| TC-2611 | Check a module's sample inventory and Rust target without Node or Python and refuse each incomplete or contradictory sample | Integration | P0 | FR-191-AC-1, FR-191-CON-1 |
| TC-2612 | Accept a published archive that matches its registry record and refuse changed bytes, names, versions, commits and checkouts | Integration | P0 | FR-191-AC-2 |
| TC-2613 | Inspect the names, versions, licenses, exports, dependencies and provenance of the packed archives | Integration | P0 | FR-191-AC-3, FR-191-AC-7 |
| TC-2614 | Install the packed archives in a new consumer and round-trip samples with absent, null and reassigned members in four profiles | Integration | P0 | FR-191-AC-4, FR-191-AC-5 |
| TC-2615 | Refuse tampered, missing, swapped, incomplete and misattributed archives with the name of the failed check | Integration | P0 | FR-191-AC-6, FR-191-CON-2 |
| TC-2616 | Compare two bundles built from the same input in different directories | Integration | P0 | FR-191-AC-8 |
| TC-2617 | Build the presence codec wheel and refuse a wheel that differs from the module's pin and a published build without a pin | Integration | P0 | FR-191-AC-9 |
| TC-2618 | Refuse unknown members in the declaration input and the release record | Unit | P0 | FR-191-AC-10 |
| TC-2650 | A manifest with every `traceability` key and member is accepted by the schema and loads in the pinned quire-rs reader with no dropped declaration. | Integration | P0 | FR-149-AC-12, FR-149-AC-17, FR-149-AC-18, FR-149-AC-19, FR-149-AC-20, FR-149-AC-21 |
| TC-2651 | Each single rule-breaking change to that manifest is refused by the schema at the changed entry and refused or dropped by the pinned quire-rs reader. | Integration | P0 | FR-149-AC-13, FR-149-AC-17, FR-149-AC-18, FR-149-AC-19, FR-149-AC-20, FR-149-AC-21 |
| TC-2652 | The schema's manifest, traceability and locator `assert` keys equal the keys that the pinned quire-rs reader declares, read from its deserializers. | Integration | P0 | FR-149-AC-14 |
| TC-2653 | `path_policies` and `path_families` refuse unknown directions, confidences, declarations and edge-field types, missing members and empty values. | Unit | P0 | FR-149-AC-15 |
| TC-2654 | `key_product` and both forms of an artifact type's `allowed_links` are accepted, and malformed ones are refused. | Unit | P0 | FR-149-AC-16 |
| TC-2655 | The schema package version equals the first change-record version and follows from the previous version and the highest change class. | Unit | P0 | FR-192-AC-1 |
| TC-2656 | Each schema `$id` matches its contract directory and file name. The v1 bundle matches 0.6.0 byte for byte, and a validator can resolve v1 and v2 together. | Unit | P0 | FR-192-AC-2 |
| TC-2657 | A member named as `serde_json` names its number or raw form is refused with its JSON pointer in JSON text and in bundle frontmatter, and the same text as a value is read | Unit | P0 | FR-063-AC-24 |
| TC-2658 | A widened integer or string length bound classifies `conditional` in the Rust reader, a removed string length bound `additive`, and a narrowed bound `breaking` | Unit | P0 | FR-051-AC-44, FR-051-AC-47 |
| TC-2630 | Change a field's `nullable`, `presence` and default in each direction and require the row's disposition | Unit | P0 | FR-051-AC-45 |
| TC-2631 | Retarget the alias an unchanged tuple position names, to a different type and to an alias of the same type | Unit | P0 | FR-051-AC-46 |
| TC-2632 | Add, remove and change every member the schema declares on a construct table entry and its declaration, including `moduleVersion` | Unit | P0 | FR-051-AC-17, FR-051-AC-24 |
| TC-2633 | Add, tighten, widen and remove every constraint keyword the schema declares, with string length on a string subject and the Rational bounds on a rational subject | Unit | P0 | FR-051-AC-30, FR-051-AC-31, FR-051-AC-32, FR-051-AC-44, FR-051-AC-47 |
| TC-2660 | A missing artifact, an altered cache file and a download with another sha256 are refused, and no partial cache entry remains. | Unit | P0 | FR-193-AC-2 |
| TC-2674 | The committed lock pins one file of each tool version by `https` URL and sha256 for darwin-arm64 and linux-x64. | Unit | P0 | FR-193-AC-1 |
| TC-2661 | Two Java generations, and two C# generations, of one document are byte-identical and the manifest equals the committed one. | Integration | P0 | NFR-045-AC-2, FR-194-AC-5, FR-195-AC-6 |
| TC-2662 | Hostile names and descriptions compile as data, and a name no Java class can take refuses the request with no file. | Integration | P0 | FR-194-AC-6, NFR-045-AC-5 |
| TC-2663 | Hostile names and descriptions compile as C# data, and a name no C# type can take refuses the request with no file. | Integration | P0 | FR-195-AC-5, NFR-045-AC-5 |
| TC-2665 | One schema per construct compiles as C#, is accepted and rebuilt from typed accessors, and wrong values are not accepted. | Integration | P0 | FR-195-AC-1, FR-195-AC-2, FR-195-AC-3 |
| TC-2667 | Every accepted instance is rebuilt from the typed accessors of the generated C#. | Integration | P0 | FR-195-AC-1, FR-195-AC-3 |
| TC-2679 | The generated C# decides every target verdict row as the `json-schema` column does. | Integration | P0 | FR-195-AC-8 |
| TC-2664 | One schema per construct compiles as Java and round-trips; lenient readings are refused. | Integration | P0 | FR-194-AC-1, FR-194-AC-2, FR-194-AC-3 |
| TC-2666 | Every accepted instance round-trips through the generated Java, and no member is typed `Object` but an open record's extra members. | Integration | P0 | FR-194-AC-1, FR-194-AC-2, FR-194-AC-3 |
| TC-2678 | A document the JSON Schema target refuses for an unstated bound exports to Java, and its accepted rows round-trip. | Integration | P0 | FR-194-AC-8, FR-194-AC-3 |
| TC-2675 | An outside reference is refused before generation and, handed to each generator, reaches only a trap proxy; a whole bundle makes no connection. | Integration | P0 | NFR-045-AC-1 |
| TC-2676 | The Java and C# tools report the locked versions. | Integration | P0 | FR-194-AC-7, FR-195-AC-7 |
| TC-2677 | A generator run past its time or size limit is refused. | Integration | P0 | NFR-045-AC-4 |
| TC-2668 | Each source of a C99 capacity (override, model bound, request default) gives the capacity the header states. | Integration | P0 | FR-196-AC-1 |
| TC-2669 | A document with unbounded members is refused with no file and one report naming each. | Integration | P0 | FR-196-AC-2 |
| TC-2670 | An override above the model, an unknown key or identity and a type above `maxStructBytes` are refused. | Integration | P0 | FR-196-AC-3 |
| TC-2671 | A plain string is refused without `--c99-bounds`, generates with it, and another target refuses the flag. | Integration | P0 | FR-196-AC-4 |
| TC-2672 | The C99 package compiles under the strict flags, its header as C++, and takes no allocator. | Integration | P0 | FR-197-AC-1 |
| TC-2673 | A value at each C99 capacity is accepted and one past it is refused with its code. | Integration | P0 | FR-198-AC-2 |
| TC-2680 | Generated C99 and generated Rust agree in verdict, code and written JSON over the target verdicts, the shared rows, the instance cases and unrestricted, unknown-member, float and wide-integer values, under the sanitizers. | Integration | P0 | FR-197-AC-2, FR-198-AC-1 |
| TC-2681 | Two C99 generations are byte-identical and the manifest lists each file with its identities. | Integration | P0 | FR-197-AC-3 |
| TC-2682 | Hostile text and member names that are C or C++ keywords compile and stay inside comments and literals. Members with types of their own named `decode`, `validate`, `encode` or `node` in a recursive record compile. | Integration | P0 | FR-197-AC-4 |
| TC-2683 | The C matcher agrees with the Rust matcher on each pattern, and the `SourceLocusPath` port with its constructor over every probe string up to length 5. | Integration | P0 | FR-198-AC-3 |
| TC-2684 | Integers at and one past their bounds are decided exactly, within and beyond `int64_t`, and across the two in a subsets pair. Instants are decided exactly at `min` and `exclusiveMin` bounds with a fraction. | Integration | P0 | FR-198-AC-4 |
| TC-2699 | Every `Date` row of `target-verdicts.json`, `rust-typescript-verdicts.json` and `day-bound-verdicts.json` (FR-032-AC-11) is decided as stated by the targets the row names, both Python profiles hold a day behind an alias of a union or a map, in a class whose header wraps, in an untagged branch and in a constructor, an alias of a tagged or an untagged union generates and is checked where its module reads the day, a default outside the instance domain is refused at generation, and a TypeSpec `plainDate` member resolves to `ix://filament/native/Date`. | Integration | P0 | FR-032-AC-11, FR-046-AC-10, FR-156-AC-51 |
| TC-2700 | A map keyed by a native `Date`, directly and through an alias, raises INVALID_MAP_KEY at its keys in the Rust reader, and the oracle agrees on the corpus case. | Unit | P0 | FR-032-AC-13 |
| TC-2688 | Every row of `day-bound-verdicts.json` is decided as stated by the generated Rust, TypeScript, C99 and both Python profiles, the Python constructors hold the bounds of a member, both Python profiles hold a day in each mapping and collection a model reads and refuse a generator, and a bound that names no day is refused at generation by Rust, TypeScript, C99 and both Python profiles. | Integration | P0 | FR-032-AC-12, FR-156-AC-52 |
| TC-2696 | (PLAT-3330) Under a module that names `field-links`, the links of a field lift to one `field-links` extension on that field, with the verb and the identities in cell order, beside its constraints; a row with an empty cell carries none; two link columns keep their order; without the mapping the column blocks the lift; a link to an artifact that lowers to no type refuses the entity at the row, and whatever links to that entity; a link to another bundle lifts. | Integration | P1 | FR-093-AC-15 |
| TC-2697 | A record and a tagged and an untagged union that refer to each other generate in both Python profiles, which hold each `Date` of each of two cycles to its form and its bounds at the root and nested, and a model the producer moves is found under the name its re-export gives. | Integration | P0 | FR-156-AC-53 |
| TC-2698 | A listed value that names no day, on an alias of a native `Date`, a declared `date` scalar and a member, is refused once with INVALID_OPERAND by Rust, TypeScript, C99 and both Python profiles, and JSON Schema generates. | Integration | P0 | FR-032-AC-14 |
