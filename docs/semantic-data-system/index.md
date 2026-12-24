---
id: ARCH-INDEX
title: "Semantic data system architecture"
status: normative
---
# Semantic data system architecture

This is the durable entry point for the Agent IX semantic data architecture.
It separates semantic meaning from the documents, database rows, messages,
generated language types, and analytical files that represent it. Start with
[principles](principles.md), then use the concern-specific records below.

The record implements [the issue #8 requirements](../../spec/spec.md). At
publication its scope was architecture only: it did not change the then-current
Avro contract, generated bindings, database state, Quire module enforcement,
published packages, or any consumer. The zero-reader Avro boundary was
subsequently retired under recorded owner approval.

## Status vocabulary

- **normative** — accepted and governing until superseded by an indexed ADR.
- **provisional** — usable for exploration but not settled; the indexed
  resolution gate must pass before adoption.
- **informative** — context or evidence that imposes no requirement.
- **historical** — retained superseded guidance that is normative of nothing.

Every artifact has exactly one document status. A subsection may call a detail
provisional without changing the document's governing status; such details name
their own ticket before they can become implementation input.

## Architecture record

| Artifact | Status | Resolution gate | Purpose |
|---|---|---|---|
| [Principles](principles.md) | normative | — | Governing semantic-first rules |
| [Terminology](terminology.md) | normative | — | Shared vocabulary and status meanings |
| [Concern-specific authority](authority.md) | normative | — | Authority, edit direction, and provenance by concern |
| [Ownership boundaries](ownership.md) | normative | — | Repository and subsystem responsibilities |
| [Metamodel and data planes](metamodel.md) | provisional | [contract freeze, FR-135](../../spec/functional/FR-135-freeze-the-first-contract-major.md) | Semantic IR, kernel, identity, planes, and extensions |
| [Semantic contract v1](contracts-v1.md) | provisional | [contract freeze, FR-135](../../spec/functional/FR-135-freeze-the-first-contract-major.md) | Executable IR, package, mapping, projection, target, compatibility, and legacy contracts |
| [Generated package contract](generated-packages.md) | normative | — | Cross-language package and consumer boundary |
| [Representations and transformations](representations-and-transformations.md) | normative | — | Output selection, mappings, profiles, loss, and provenance |
| [Compatibility policy](compatibility.md) | normative | — | Cross-format evolution and retired-boundary policy |
| [Legacy Avro boundary retirement](legacy-avro-retirement.md) | normative | — | Final census, approval, and retirement scope |
| [TypeSpec feasibility](typespec-feasibility.md) | historical | — | Capability matrix used by the issue #4 spike; resolved by ADR-0005 |
| [Corpus review method](corpus-review-method.md) | normative | — | Evidence format for current-type and contract reviews |
| [Program roadmap](roadmap.md) | normative | — | Gate definitions, gate behavior, database rollback contract, and stop conditions |
| [Conflict register](conflicts.md) | normative | — | Dispositions against existing Quire/module architecture |
| [ADR index](adr/index.md) | normative | — | Current decisions and supersession rules |
| [ADR-0001: Concern-specific authority](adr/0001-concern-specific-authority.md) | normative | — | Reject one universal authoritative format |
| [ADR-0002: Generated-package ownership](adr/0002-generated-package-ownership.md) | normative | — | Place compiler and emitters in `filament-core-data` |
| [ADR-0003: Best-fit representations](adr/0003-best-fit-representations.md) | normative | — | Select wire and analytical formats per boundary |
| [ADR-0004: Conditional TypeSpec source](adr/0004-conditional-typespec-source.md) | historical | — | Superseded by ADR-0005 |
| [ADR-0005: TypeSpec structural source](adr/0005-typespec-structural-source.md) | normative | — | TypeSpec is the structural schema source; compiler and emitters stay here |
| [ADR-0006: Inject the extraction producer, as the formatter is injected](adr/0006-frontend-host-boundary.md) | normative | — | Decision record |
| [ADR-0007: Specify the emitted set as concepts, realised per language](adr/0007-emitted-set-contract.md) | normative | — | Decision record |
| [ADR-0008: Deliver every backend through the seam](adr/0008-one-backend-delivery-path.md) | normative | — | Decision record |
| [ADR-0009: Resolve a reference target by declaring where it lives](adr/0009-reference-target-resolution.md) | normative | — | Decision record |
| [ADR-0010: Resolve a document-derived name against the reserved namespace](adr/0010-reserved-namespace-resolution.md) | normative | — | Decision record |
| [ADR-0011: Domain packages: construct kinds are module data](adr/0011-domain-packages-construct-kinds-are-module-data.md) | normative | — | Decision record |
| [ADR-0012: Select only lift dependency features at the frontend edge](adr/0012-lift-dependency-feature-selection.md) | normative | — | Decision record |
| [ADR-0013: Bind a state machine to its state field](adr/0013-bind-a-state-machine-to-its-state-field.md) | normative | — | Decision record |

The issue #9 work is complete, but the Semantic IR fields have not been frozen.
The metamodel and the semantic contract stay provisional until an ADR or an
explicit review records the contract freeze.

## Program ownership

- Project 17 program epic: [filament-core-data#3](https://github.com/agent-ix/filament-core-data/issues/3).
- Project 18 companion epic: [quoin#286](https://github.com/agent-ix/quoin/issues/286).
- Quire/Quoin companion architecture: [quoin#289](https://github.com/agent-ix/quoin/issues/289).
- Filament contract census: [filament-core-data#10](https://github.com/agent-ix/filament-core-data/issues/10).
- Quire/Quoin corpus review: [quoin#288](https://github.com/agent-ix/quoin/issues/288).

## Change rule

A normative change requires an ADR that names affected requirements,
compatibility consequences, and any superseded decisions. A provisional record
becomes normative only when its named gate passes and an ADR or explicit review
records promotion. Historical records remain linked from their current
successor, and the supersession graph must remain acyclic with at most one
current successor per historical decision.
