---
id: FR-189
title: "Qualify native contract transport"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/FR-188"
    type: "depends_on"
---

# FR-189: Qualify native contract transport

## Description

The qualification SHALL document the deployment and observed performance
of the checked route on the generated consumers and record portability
constraints of the alternative WebAssembly route.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-189-AC-1 | Reproducible evidence records installed and compressed footprint, real consumer first and warmed phase timings, and direct checked-driver baselines on the same observations. | Test (TC-2570) |
| FR-189-AC-2 | The comparison records exercised native configurations and the checked process boundary on browser-target WebAssembly and WASI, including measurements unavailable due to unsupported transport. | Inspection |

## Dependencies

FR-188 supplies the equivalent checked calls used for the transport comparison.
