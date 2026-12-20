# Checked Rust contracts

Run `semantic-compiler generate --target rust --rust-contracts` to emit
`contracts/checked.rs` for concrete receivers with clauses. Request documents
can set `backend.options.checkedContracts` to true. The artifact manifest
lists the companion when enabled. Build the generated model
on its own when the application uses only structural validation and Serde.
The companion supplies optional calls, so the compiler retains
`CONSTRUCT_MEMBER_UNENFORCED`.

To use the calls, depend on the generated package as `contract_model` and
on Core Data's `agent-ix-checked-contracts` crate as `checked_contracts`.
The companion uses Serde for its generated arguments. Include the file in a
module of the consumer crate.

```rust
mod contracts {
    include!("../generated/contracts/checked.rs");
}
```

Use filament-driver 0.3.1 at FSL revision
`b6d0ca0266dc885088d79e7fe696602ca6391b8c`. Compile the separately authored FSL
program into a checked handoff using its reviewed model inputs. Record the
companion's `CONTENT_ID` at review along with the native package version,
FSL formal revision, file hashes, and resolved claim names and phases. Use
that approved record when the consumer runs. A new generated content ID
requires renewed pairing with the checked contract. The FSL driver evaluates
the checked package. Core Data keeps the TypeSpec clause text as metadata.

Pass the driver path, handoff directory and approved record to
`checked_contracts::Runtime::new`. Generated modules use names derived from
the owner and operation. Use the operation's `prepare` to capture its
receiver observation and typed arguments before application mutation.
Evaluate its `before` checks, then let the application run the operation.
Pass the same invocation, the final receiver and `Completion::Returned` to
`after`. Use a unit result for void. The pinned driver requires a JSON null
result member for a completed void call. Before omits the result member.
The capture retains its original state
and arguments. After verifies that both snapshots identify the same
receiver. Each result carries the full native clause identity, source span
and phase.

Construct each observation with `Receiver::complete_singleton` only when
the supplied value is the entire population at that phase. This explicit
attestation covers the current, prior and final snapshots independently.
Use `Receiver::partial` when there are other members or membership is
unknown. The adapter returns missing input before invoking FSL for partial
observations.

The pinned route uses complete singleton observations, required non-null
scalar fields and arguments, scalar or void results, and typed integer
strings. Supported keys use one declared integer or text identity field.
Broader observations, optional or nullable wire shapes, and object creation
or deletion require separate qualification. Driver refusals and missing
inputs produce non-verdicts, with the FSL cause when available.

The [qualification fixture](../crates/semantic-compiler/tests/checked_contracts)
contains an independently recorded approval, its FSL source, and a consumer
that uses the emitted companion. Set `FSL` to the absolute path of the
qualified executable and install the locked pnpm dependencies before
running the fixture.

```sh
ix-build run --class block -- cargo test --locked -j 4 -p agent-ix-semantic-compiler --features module-qualification --test checked_contracts -- --test-threads=4
```

For optional TypeScript and Python consumers and a transport comparison, see
[Checked native contracts](checked-native-contracts.md).
