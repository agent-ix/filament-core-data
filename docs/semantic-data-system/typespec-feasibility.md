---
id: ARCH-009
title: "TypeSpec feasibility gate"
status: historical
superseded_by: ADR-0005
---
# TypeSpec feasibility gate

> **Historical.** This gate was resolved on 2026-09-03 by the owner decision on
> [issue #4](https://github.com/agent-ix/filament-core-data/issues/4) and
> recorded in [ADR-0005](adr/0005-typespec-structural-source.md). TypeSpec is
> the structural schema source. The matrix is kept as the record of what the
> spike measured.

## Capability matrix

| Capability | Pass evidence | Spike result |
|---|---|---|
| Reusable packages and imports | Two independent module packages import a small semantic core without flattening identity/version ownership | pass |
| Rust generation | Native Serde-compatible structs/enums preserve constraints and discriminated unions | pass |
| TypeScript generation | Static types and runtime validation agree on golden fixtures | pass |
| Python generation | Ordinary typed models validate golden fixtures without authoring decorators/custom `@` tags | pass |
| JSON Schema 2020-12 | Stable `$id`, modular references, constraints, and unknown-field policy round-trip | partial: official emitter `$id` defect, tracked in [issue #31](https://github.com/agent-ix/filament-core-data/issues/31) |
| Protobuf mapping | Stable field numbers/reservations can be declared outside language-specific source | pass (parser-validated; native `protoc` not run) |
| Markdown metadata | Frontmatter, heading, prose, table, and extraction mappings survive without forcing renderer ownership into Quire | pass |
| Determinism | Repeated generation is byte-identical after normalized tool metadata | pass |
| Compatibility diff | Patch/additive/breaking examples classify consistently across targets | pass |
| Toolchain operation | Pinned, reproducible CLI/library integration works in CI and Rust-oriented orchestration | pass |

## Pass rule

The gate passed if all P0 capabilities—package/import identity, four core
consumer surfaces, deterministic generation, and reproducible CI operation—pass
with checked-in fixtures.

## Result

The spike under `spikes/typespec-feasibility/` met the rule above. Its report
recommended a hold under a stricter rule added during the spike (a capability
needing custom code counted as partial without a pre-accepted owner and budget).
The owner rejected that rule; the retained spike outputs are unchanged and record
what was measured on 2026-08-30.

## Prototype qualification

Issue #27 promoted the prototype emitters into `src/compiler/`. The promoted
Rust and TypeScript backends remain qualified against the issue #4
representative slice only: no conformance corpus, no property/fuzz suite, no
release compatibility matrix, and no independent downstream adoption qualify
these frozen prototype modules. The TypeScript backend uses textual substitution
over the strings returned by `getTypeName`, so a compiler upgrade can change its
output even when the IR golden remains unchanged.

The contract-IR backends are separate implementations. Qualification against the
conformance corpus for a contract-IR backend does not qualify its frozen
prototype counterpart.

## Retained evidence

The retained tree under `spikes/typespec-feasibility/{generated,evidence}` and
`report.md` is the historical issue #4 record. Issue #27 does **not** update it
to match the promotion: `capabilities.json` and `report.md` still say what was
measured on 2026-08-30, including statements the promotion supersedes (that no
separate compiler source exists, and that promotion would require a separate
gated change — which is this ticket). The superseding statement lives here, not
in the evidence.

Exactly one retained byte range changed: the `command` field of
`evidence/custom.json`, because the emitter package that command named no longer
exists. Before and after:

```text
pnpm exec tsp compile spikes/typespec-feasibility/main.tsp --emit @agent-ix/typespec-semantic-ir-emitter-spike
node src/compiler/cli.mjs emit-ir --entrypoint spikes/typespec-feasibility/main.tsp --generator @agent-ix/typespec-semantic-ir-emitter-spike@0.0.0 --out generated/custom/semantic-ir.json
```

PLAT-17 retired that command. Replay uses the archived prototype artifact and
its TypeScript and Rust source. The supported `compile` command writes
Semantic IR 2.0.0.

### Host reproducibility

[Issue #42](https://github.com/agent-ix/filament-core-data/issues/42) recorded
three sources of host-dependent replay failures.

1. Rust transitive dependencies drifted when a run generated a new lockfile.
   Issue #27 seeded the retained `Cargo.lock` for the offline locked checks.
2. Observed Node, Rust and Python versions appeared in the compared evidence.
   The toolchain inventory was later retired in
   [PR #252](https://github.com/agent-ix/filament-core-data/pull/252).
3. The Python models target 3.13 and import `StrEnum`, which Python 3.10
   lacks. The runner uses the repository-local Python 3.13 environment
   provisioned from `poetry.lock` for generation and for both consumers.

`pnpm run spike:typespec:check` replays the spike in temporary output and
compares it with the retained evidence. The
[spike README](../../spikes/typespec-feasibility/README.md) records the
locked installs and the prerequisites for the check.
