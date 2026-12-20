---
id: FR-186
title: "Bind native contract hosts to reviewed inputs"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-161"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-185"
    type: "depends_on"
---

# FR-186: Bind native contract hosts to reviewed inputs

## Description

The native host bridge SHALL evaluate through the shared Rust adapter with a
separately approved descriptor and FSL approval. The application configures
the trusted local installation and artifacts.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-186-AC-1 | The bridge admits a versioned request against the reviewed descriptor and approval bytes, and resolves full callable identity and phase from the admitted descriptor. A mismatched descriptor or capture gives a non-verdict before evaluation. | Test (TC-2546) |
| FR-186-AC-2 | The shared adapter verifies the configured executable's pinned version and FSL revision before evaluation and distinguishes missing and incompatible runtime. | Test (TC-2547) |

## Dependencies

FR-161 supplies checked claim binding. FR-185 supplies the generated host artifacts.
