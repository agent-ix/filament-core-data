# Qualify QA analytical projections

Build the compiler's local analytical command with the optional qa-projection feature. It consumes retained Quoin evidence and measurement records under the pinned source contracts. It writes a derived snapshot for analysis and leaves evidence, authored requirements and transactional data under their owning systems.

```sh
ix-build run --class block -- cargo build --locked --release -j 4 -p agent-ix-semantic-compiler --features qa-projection --bin semantic-qa --example qa_workload
target/release/semantic-qa inventory SOURCE_ROOT REPOSITORY REVISION WORKLOAD MATERIALIZED_AT > request.json
target/release/semantic-qa build request.json SOURCE_ROOT DATASET_ROOT QUOIN_0_25_0
target/release/semantic-qa read DATASET_ROOT parquet
```

A request selects the source contract, workload, preservation profile and exact source files by relative path and raw digest. It records the source checkout revision separately from the observed revision. Each input selects its export, schema revision and partition spec. The inventory command profiles the measurement directory. For retained run and finding records, select run or finding for the individual input, with Quoin stored schema version 1. The measurement route accepts stored versions 1 and 2. Quoin's historical stored validator checks the complete v2 attestation where required.

Use a checksum-verified Quoin v0.25.0 executable for these historical profiles. Its measurement, evidence and store implementation matches the approved Quoin contract at 82cb52b6. In particular, the v2 verification-stack artifact map carries digests. Quoin v0.42.1 expects an array of names and refuses that historical map. The compiler records the selected executable's version and digest in the analytical manifest. See [the Quoin release asset](https://github.com/agent-ix/quoin/releases/tag/v0.25.0).

For measurements, the compiler requests a series from a disposable one-record store and requires a nonempty result with matching source provenance. For run and finding records it uses the published read-only evidence GC dry-run on a disposable store. The answer must list exactly one deliberately unreadable sentinel and retain the record being qualified. Refusal, an ambiguous answer, a wrong family or wire version, or a missing validator blocks publication. The exact decimal control uses the local fixture contract and needs no external executable.

The mapping keeps one row per collection, run or scan. Its nested Arrow lists preserve original child order. Query results identify children by scoped record identity and source ordinal. The scoped diagnostics command returns findings sorted by native rule and severity, with their original location and evidence lineage. The scan-status command considers the stored envelope even when findings is empty. The coverage command accepts PLAT-2351's admitted ISO ArtifactFR JSON and a separate JSON array of scoped trace bindings. It counts the selected criterion once and counts only revision-matched retained entries as executed.

Select full to preserve every modeled source field. For a report input projection, measurement_report explicitly removes rawEvidence and records the affected source digest. The qualification validates the source before removing that field. A local decimal control declares scale 4 and precision 18, retaining sign and trailing zeros without float conversion. Existing Quoin numeric measurements retain their producer-native floating point semantics. Missing optional fields use a nullable struct, so an explicit null and an empty list remain distinguishable. A declared open locus, such as population extensions, retains its JSON structure without inferring new typed columns.

Each immutable generation contains both Arrow IPC and Parquet shards, plus projection.json. CURRENT contains the generation name and the digest of its manifest. The writer validates both native formats before a single local rename publishes CURRENT. Readers open CURRENT once. Schema revision 2 adds the optional sourceUri lineage member. Partition spec 1 groups records by UTC day and spec 2 by UTC month. Unknown historical dates remain in the inventory and full scan, outside time ranges. Generation readers accept registered versions in the same snapshot and validate each shard under its own declaration. Published generations remain available to pinned readers.

## Reproduce the workload measurements

Use the pinned source revisions from the benchmark recipe. The benchmark checks the revision, working-tree cleanliness for the retained inputs and expected file counts. Pass a fresh directory outside the source checkout for each run.

```sh
target/release/examples/qa_workload qa target/release/semantic-qa QUOIN_0_25_0 QA_CORPUS_ROOT QA_OUTPUT_ROOT
target/release/examples/qa_workload quoin target/release/semantic-qa QUOIN_0_25_0 QUOIN_ROOT QUOIN_OUTPUT_ROOT
```

The recipe runs five fresh processes per query and format, verifies the ordered result digests and records the raw samples in measurements.json. It also records immutable artifact bytes and separately measures conversion with validation. Benchmark outputs can be removed after measurements are retained.

| Boundary | Intended use |
| --- | --- |
| Arrow IPC | Batch interchange between analytical clients that use Arrow |
| Parquet | Durable compressed analytical snapshots where a measured workload benefits |
| Semantic JSON | Portable fixtures, audit comparisons and existing interchange |
| PostgreSQL | Operational queries and state owned by transactions |
