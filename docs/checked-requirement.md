# Check a generated Requirement with FSL

The Rust qualification consumer in
[checked_invariant](../crates/semantic-compiler/tests/checked_invariant)
uses an installed FSL driver. The generated model needs only Serde. Constructing
a value does not run the rule. The clause advisory remains visible.

Install the locked pnpm dependencies and set FSL to the absolute path of
the filament-driver 0.3.1 executable. Cache the packages from the fixture's
Cargo.lock.in for the offline consumer build. Run from the repository root.

```sh
ix-build run --class point -- cargo test --locked -j 4 -p agent-ix-semantic-compiler --features module-qualification --test checked_invariant -- --test-threads=4
```

The test generates a fresh Rust crate from the TypeSpec fixture. It compiles
the reviewed program.fsl against model.fsl in a private temporary directory.
The adapter compares the authored expression to the compiled unit's source
and never executes TypeSpec metadata. FSL owns admission and execution.

This fixture binds package agent-ix/requirement version 1.0.0 and its
Requirement declaration to the full Requirement-HasTest identity. The checked
unit is requirement-v1 at formal revision 1. It has a single state invariant.
The adapter retains the TypeSpec span for diagnostics. An Other declaration
also uses HasTest. The name by itself cannot select an invariant.

Supply a complete list of resolved tests for one criterion. The consumer
projects its length as an integer and keeps an unavailable lookup separate
from an empty list. A proof link alone is not a test reference.

| Verified | Resolved tests | Expected result |
| --- | --- | --- |
| Yes | One | Holds |
| Yes | None | Violated |
| No | None | Holds |
| Either | Lookup unavailable | No verdict |

The qualification checks each verdict against the source route. A fresh
handoff compiled at revision 2 must fail binding before evaluation. Only the
local, single-call fixture owns its files. This example does not load
third-party handoffs or define a general concurrent service. It covers the
Boolean and exact integer projection, leaving operation contracts and host
transports to separate qualification.
