---
id: FR-180
title: "Admit pinned native model inputs"
type: FR
---

# FR-180: Admit pinned native model inputs

## Description

When native model qualification runs, the qualification SHALL read the selected
Quoin and ISO inputs from the fetched `origin/main` commit of each repository and
the semantic-core provider schemas from the commit of the checkout under test,
record the three commits, and resolve the ISO declaration against an offline provider registry.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-180-AC-1 | Quoin Markdown, the ISO mapping and schema bundle and the semantic-core provider resolve from the commits the run records. A missing or incompatible input refuses qualification. The binding identifies the generated declaration and expected provider. | Test (TC-2510) |

## Dependencies

FR-155 supplies module declaration generation and provider resolution.
