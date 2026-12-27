---
id: FR-171
title: "Qualify the supported compiler generation"
type: FR
org: agent-ix
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-170"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-051"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-090"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-088"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-024"
    type: "depends_on"
---
# FR-171: Qualify the supported compiler generation

## Description

The release and compatibility routes SHALL evaluate program compatibility for
the reviewed release boundary under [FR-170](./FR-170-resolve-the-supported-compiler-generation.md).

## Inputs

- The authorized candidate and predecessor subjects, or the authorized
  initial candidate, the reviewed family applicability, and the complete
  required matrix declared in the catalog.
- Exact reviewed evidence subjects and disposition for each gate family.
- The candidate's archived local qualification and recovery observations.

## Outputs

- Separate structural, technical, program and publication assessments, with
  evidence subjects and unresolved findings.
- The qualified matrix rows, each naming source format, compiler and
  frontend, IR contract, backend and profile, runtime and packager,
  generated artifact version and identity, and source, schema, IR, and
  dependency lock subjects.

## Behavior

- When the catalog selects a predecessor, both routes SHALL require current
  IR admission for both inputs and an exact-pair strict patch or additive
  result under [FR-051](./FR-051-diff-and-evolve-the-semantic-ir.md).
- When the catalog selects an initial boundary, both routes SHALL require
  admission and qualification for the initial candidate. The assessment
  records that the initial boundary has no in-generation comparison.
- If the initial candidate fails IR admission, then both routes SHALL hold
  qualification and retain the candidate-side admission diagnostics. No
  strict comparison report is produced.
- Both routes SHALL apply the FR-051 `requiredGates` result and the catalog's
  applicable gate families to the program assessment.
- If an applicable family lacks current matching evidence with a passing
  disposition, then both routes SHALL hold program qualification and
  identify the family and reason. Conditional, unknown, breaking, invalid
  and unresolved dispositions hold.
- When a review determines a family is inapplicable, both routes SHALL
  require the authoritative catalog to bind the decision and inventory to
  the generation, exact pair or initial scope, family and affected targets.
- The assessor SHALL accept exactly one catalog-reviewed disposition for
  each applicable boundary, family and target. Submitted evidence must
  match the source revision and reviewed retained artifact subject before
  it supplies any observations.
- If matching dispositions are ambiguous, then both routes SHALL hold
  and name the family and target. Duplicate or conflicting records are
  ambiguous.
- The authorized catalog SHALL enumerate all required source-format,
  compiler, IR, backend, profile, runtime and generated-package rows for the
  supported line. It names the expected acceptance or refusal with its
  stable diagnostic where a refusal is expected, for each required fixture
  and promised writer/reader direction on each row.
- If coverage of the required matrix is incomplete, then both routes SHALL
  hold and name the missing row or direction.
- If a matrix outcome differs, then the assessor SHALL hold and name that
  row and direction.
- The catalog SHALL list only active consumers of the selected compiler and
  generated targets in the required consumer inventory.
- While a required consumer disposition is pending, both routes SHALL hold
  the program result. The release assessment names that consumer in its
  publication hold.
- For the initial compiler release, a consumer disposition SHALL identify
  its exposure to the selected release and whether adoption occurs in this
  campaign. When consumer migration is
  outside the campaign, the disposition SHALL record that boundary and the
  future canary and rollback plan without requiring a dependency upgrade.
  Such a disposition SHALL NOT claim executed adoption or reader/writer
  compatibility for the new candidate.
- The assessment SHALL retain the exact semantic-kernel-v0.3.1 strict
  admission refusal with its seven diagnostics and no strict report as
  historical evidence. Exploratory comparisons carry their own input
  revisions and an exploratory label. Neither is an in-line comparison.

### Applicable gate evidence

All observations bind to the applicable release identities and artifact
subjects. The initial qualification uses the same current evidence for
each applicable family, with the cross-release comparisons omitted.

| Family | Evidence |
|---|---|
| Profile and authority | Admitted versioned profile subjects, authorities and allowed omissions by export, with observed preservation and authority for the selected targets and a comparison for a subsequent release. For a new candidate that selects the [FR-088 index](./FR-088-ship-the-modular-kernel-json-schema.md), the reviewed gate subject binds the native profile observations and the admitted declaration-profile report for the exact boundary. |
| Mapping and loss | For a boundary that selects a mapped projection, record its mapping revision, edit direction, correspondences, omissions and observed losses. The initial target inventory contains no mapped projection in scope and requires a reviewed inapplicability disposition. |
| Constraint vocabulary and scalar types | Closed vocabulary and scalar inventories, with registered acceptance and refusal witnesses on the admitted schemas and generated targets. |
| Generated API | Installed Rust, npm/TypeScript and Python outcomes, and JSON Schema validation for declared rows. A later release includes per-target compatibility dispositions and supported old-writer/new-reader and new-writer/old-reader checks. A row claiming the npm semantic-schema-v0.6.0 or Rust agent-ix-semantic-schema-v0.3.1 validator identifies and executes that exact archived validator. |
| Protobuf reservations | Reservation registries and observations of retained names/numbers and refused reuse for supported Protobuf surfaces. A surface outside the matrix requires a reviewed applicability disposition supported by the target/profile inventory. |
| Deployed consumers | An exact active-consumer inventory, installed artifact and lock inputs, release-impact and adoption disposition, and applicable reader/writer and rollback observations. Where migration is outside this campaign, retain the future canary and rollback plan instead of requiring migration execution. Record any excluded-generation exposure separately from the supported evidence. |

### Declaration-profile evidence identity

- The candidate receipt SHALL verify the source archive and derived declaration-profile report as external artifact subjects under [FR-170](./FR-170-resolve-the-supported-compiler-generation.md). The tracked report inputs use their source revision and repository-relative paths. The reviewed program packet binds the report through the candidate receipt.
- When assessing the declaration-profile evidence, both routes SHALL compare each retained tracked input used by the report against its member in the verified source archive. The routes also verify the report's source revision and archive identity against the receipt. Reassessment uses the retained producer and validator observations.
- Before reading a tracked input, both routes SHALL resolve its repository path and confirm that the source member and corresponding retained file stay within their verified roots.
- If the required report or tracked input is missing, substituted, mismatched, or outside the archive boundary, then both routes SHALL hold and name the affected evidence. The existing initial target evidence retains its original archive and receipt identities. A future initial target follows the separately reviewed [FR-170](./FR-170-resolve-the-supported-compiler-generation.md) path while the qualified line is empty.
- If an earlier retained candidate is supplied with a declaration-profile report from a new candidate, then both routes SHALL refuse credit for the mismatched profile observation while preserving the earlier evidence and its identity.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-171-CON-1 | Technical qualification SHALL confer no publication, lossy conversion, contract-freeze, or migration authority. | Safety | Inspection |
| FR-171-CON-2 | Qualification SHALL preserve registered corpus expectations and historical evidence. | Integrity | Test |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-171-AC-1 | An authorized admitted initial candidate receives a distinct initial structural result with applicable findings. A missing applicable finding holds. An otherwise authorized initial candidate that fails admission holds with its exact admission diagnostics and produces no strict report. | Test |
| FR-171-AC-2 | Both routes pass the structural check for an admitted patch or additive pair, retain the report and hold for a breaking pair. A refused operand leaves diagnostic evidence and no strict report. | Test |
| FR-171-AC-3 | Both routes preserve the patch verdict for an admitted pair while holding the program result for a missing applicable family, then accept the same pair with complete, consistent reviewed evidence. Missing, stale, conditional, unknown, breaking, invalid and conflicting or duplicated dispositions hold and name the affected family and target. | Test |
| FR-171-AC-4 | A reviewed inapplicability decision applies only to the named exact subjects, initial or adjacent boundary, family and targets. Substitution of the boundary or evidence subject holds. | Test |
| FR-171-AC-5 | A pending active-consumer disposition holds the program and publication results and names the consumer despite successful local qualification. | Test |
| FR-171-AC-6 | The historical record preserves the admission failure for the excluded generation with the two obsolete digest members and five disallowed number scalar occurrences. It holds no place in the supported matrix, and the structural exploration is labeled separately. | Test |
| FR-171-AC-7 | Both routes account for every cataloged required support row and promised writer/reader direction, including the expected outcome and diagnostic. A full passing matrix records the exact producer and consumer inputs, installed artifacts and toolchains for the declared targets. A missing target, profile, direction or unexpected outcome holds while the other rows and the structural diff pass. | Test |
| FR-171-AC-8 | Both routes credit the declaration-profile observation only for the exact reviewed candidate archive, report and tracked inputs. A missing or changed report, substituted input, out-of-root input or cross-revision report holds and names the affected subject. An out-of-root input is refused before reading its contents. An unchanged new report supplied for the earlier target earns no declaration-profile credit, and the earlier archive and receipt retain their original digests. The matching observation leaves unresolved consumer and publication decisions held. | Test |
| FR-171-AC-9 | The initial target requires applicable consumer findings for Filament Contract Codegen, Quire, Quoin and Business Spec Objects, including release exposure and adoption disposition. A finding that defers migration records its future canary and rollback plan and makes no executed-adoption claim. Its inventory declares mapping and loss inapplicable and names no hosted Filament or retired Avro consumer. | Test |

## Dependencies

- **Upstream**: [FR-170](./FR-170-resolve-the-supported-compiler-generation.md),
  [FR-051](./FR-051-diff-and-evolve-the-semantic-ir.md),
  [FR-088](./FR-088-ship-the-modular-kernel-json-schema.md), and
  [FR-090](./FR-090-prove-cross-language-agreement.md).
