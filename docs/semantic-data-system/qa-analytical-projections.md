# Qualify QA analytical projections

Build the compiler's local analytical command with the optional qa-projection feature. It consumes retained Quoin evidence and measurement records under the pinned source contracts. It writes a derived snapshot for analysis and leaves evidence, authored requirements and transactional data under their owning systems.

```sh
ix-build run --class block -- cargo build --locked --release -j 4 -p agent-ix-semantic-compiler --features qa-projection --bin semantic-qa --example qa_workload
target/release/semantic-qa inventory SOURCE_ROOT REPOSITORY REVISION WORKLOAD MATERIALIZED_AT > request.json
target/release/semantic-qa build request.json SOURCE_ROOT DATASET_ROOT QUOIN_0_25_0 QUOIN_SHA256
target/release/semantic-qa read DATASET_ROOT parquet
```

A request selects the source contract, workload, preservation profile and exact source files by relative path and raw digest. It records the source checkout revision separately from the observed revision. Each input selects its export, schema revision and partition spec. The inventory command profiles the measurement directory. For retained run and finding records, select run or finding for the individual input, with Quoin stored schema version 1. The measurement route accepts stored versions 1 and 2. Quoin's historical stored validator checks the complete v2 attestation where required.

The qualification operator verifies the release archive and supplies the expected digest of the executable extracted from that verified archive as QUOIN_SHA256, including the sha256 prefix. The compiler verifies that digest before launching Quoin and records the version and digest. Quoin v0.25.0 has the measurement, evidence and store implementation at approved Quoin contract 82cb52b6. Quoin v0.42.1 expects an array of names in the v2 verification stack and refuses the historical map of digests. [Quoin v0.25.0 release](https://github.com/agent-ix/quoin/releases/tag/v0.25.0)

For measurements, the compiler requests a series from a disposable one-record store and requires a nonempty result with matching source provenance. For run and finding records it uses the published read-only evidence GC dry-run on a disposable store. The answer must list exactly one deliberately unreadable sentinel and retain the record being qualified. Refusal, an ambiguous answer, a wrong family or wire version, or a missing validator blocks publication. The exact decimal control uses the local fixture contract and needs no external executable.

The mapping keeps one row per collection, run or scan. Its nested Arrow lists preserve original child order. Query results identify children by scoped record identity and source ordinal. The scoped diagnostics command returns findings sorted by native rule and severity, with their original location and evidence lineage. The scan-status command considers the stored envelope even when findings is empty.

For coverage, qualify an ISO ArtifactFR against the intended repository at the exact revision, then prepare a trusted selection file from that artifact independently of the artifact supplied for a query. The selection carries repository, revision, artifactId, artifactDigest, sourcePath, sourceDigest, criterion, schemaFiles (relative names and SHA-256 pins, including FR.json and its dependencies), and scoped bindings. Use the original checkout and the pinned ISO schema directory. The command checks the scope, pins and source bytes, validates the artifact against the ISO schema, and joins the selected criterion to its exact revision. Pass and fail establish observed execution. Skip and error remain visible outcomes.

```sh
target/release/semantic-qa coverage DATASET_ROOT parquet SELECTION_JSON ARTIFACT_FR_JSON AUTHORED_ROOT ISO_SCHEMAS
```

Select full to preserve every modeled source field. For a report input projection, measurement_report explicitly removes rawEvidence and records the affected source digest. The qualification validates the source before removing that field. A local decimal control declares scale 4 and precision 18, retaining sign and trailing zeros without float conversion. Existing Quoin numeric measurements retain their producer-native floating point semantics. Missing optional fields use a nullable struct, so an explicit null and an empty list remain distinguishable. A declared open locus, such as population extensions, retains its JSON structure without inferring new typed columns.

Each immutable generation contains both Arrow IPC and Parquet shards, plus projection.json. CURRENT contains the generation name and the digest of its manifest. The writer validates both native formats before a single local rename publishes CURRENT. It refuses overlapping source and destination roots and unrelated pointers. Readers open CURRENT once. Schema revision 2 adds the optional sourceUri lineage member. Partition spec 1 groups records by UTC day and spec 2 by UTC month. Use canonical YYYY-MM-DD for query bounds. Unknown historical dates remain in the inventory and full scan, outside time ranges. Readers validate each shard under its own registered revision and preserve the original transformer as provenance. Published generations remain available to pinned readers.

## Reproduce the workload measurements

Use the pinned source revisions from the benchmark recipe. The benchmark checks the revision, working-tree cleanliness for the retained inputs and expected file counts. Pass a fresh directory outside the source checkout for each run.

```sh
target/release/examples/qa_workload qa target/release/semantic-qa QUOIN_0_25_0 QUOIN_SHA256 QA_CORPUS_ROOT QA_OUTPUT_ROOT
target/release/examples/qa_workload quoin target/release/semantic-qa QUOIN_0_25_0 QUOIN_SHA256 QUOIN_ROOT QUOIN_OUTPUT_ROOT
```

FR-169-AC-1 and FR-169-AC-2 are exercised by qa_workload. The recipe runs five fresh processes per query and format, verifies the ordered result digests and records the raw samples in measurements.json. It also records immutable artifact bytes and separately measures conversion with validation. The untimed QA pass runs Quoin's JSON reporter on retained source pairs and on semantic JSON recovered from each format. It checks the existing report oracles for definition and configuration changes, changed and incomplete populations, and not-computed observations. A labeled fixture variation changes only corpus revision and compares the resulting provenance and decisions. Reports normalize staging path locations only. Benchmark outputs can be removed after measurements are retained.

| Boundary | Intended use |
| --- | --- |
| Arrow IPC | Batch interchange between analytical clients that use Arrow |
| Parquet | Durable compressed analytical snapshots where a measured workload benefits |
| Semantic JSON | Portable fixtures, audit comparisons and existing interchange |
| PostgreSQL | Operational queries and state owned by transactions |

## Measured qualification

Measured on Apple M5 Pro (64 GiB), macOS 26.4.1 arm64 and Rust 1.98.1, with Arrow IPC and Parquet 55.2.0. Each row reports the median and observed range across five fresh release-mode processes against a warm filesystem. Scan timing includes process startup and output of the result digest. Parquet uses Zstandard at the library default and at most 16 collection rows per row group. IPC uses uncompressed batches of at most 16 collection rows. Queries pruned candidate shards by UTC dates and kind and decoded every column and row group in those shards. The retained JSON baseline opens each source file for the same predicates and result fields.

All 55 input files passed the historical Quoin reader at the pinned QA and Quoin revisions. The two request files that list exact source paths and raw source digests had SHA-256 values 9618f79da66eee8f03cf18525a1360112864c4edac6e14cdbe5566aba1a68667 (qa-corpus) and 5545f87bc0ed9442e9248f48be0ecce9f1f984c9eda529f3200f27bcae9a30ef (Quoin). The validated Quoin macOS executable had SHA-256 d38ca7c0bf2a623a37f75d9abf64baccd66173b771a022a3374fb5d8fd788a68.

| Corpus | Input files | Source JSON bytes | IPC bytes | Parquet bytes | Dual conversion, including validation |
| --- | ---: | ---: | ---: | ---: | --- |
| qa-corpus 6ed4c3be | 4 | 2,068,527 | 1,343,847 | 1,813,845 | 134 ms, 61 MB peak RSS |
| Quoin 82cb52b6 | 51 | 61,043,011 | 39,973,949 | 19,382,087 | 1,649 ms, 573 MB peak RSS |

IPC and Parquet totals each include the shared pointer and manifest. The runs used the full-preservation profile.

| Query | Matched observations | Format | Files opened | Scan ms, median (range) | Peak RSS MB, median (range) |
| --- | ---: | --- | ---: | ---: | ---: |
| QA full | 919 | JSON | 4 | 16.08 (15.82–16.58) | 18.9 (18.9–21.0) |
| QA full | 919 | IPC | 2 | 17.71 (17.41–18.37) | 24.1 (21.9–24.2) |
| QA full | 919 | Parquet | 2 | 19.95 (19.71–20.68) | 25.5 (25.2–27.6) |
| QA gap count, Aug 29 | 3 | JSON | 4 | 13.45 (13.15–13.93) | 17.4 (17.0–17.5) |
| QA gap count, Aug 29 | 3 | IPC | 1 | 12.68 (12.54–13.17) | 19.9 (19.8–21.4) |
| QA gap count, Aug 29 | 3 | Parquet | 1 | 14.11 (13.82–14.94) | 24.6 (23.1–24.7) |
| QA detection recall, Aug 29 | 783 | JSON | 4 | 15.44 (15.23–15.70) | 19.8 (18.2–19.8) |
| QA detection recall, Aug 29 | 783 | IPC | 1 | 15.62 (15.15–16.52) | 21.6 (20.1–21.7) |
| QA detection recall, Aug 29 | 783 | Parquet | 1 | 16.56 (16.37–16.91) | 24.9 (23.3–25.0) |
| Quoin full | 15,145 | JSON | 51 | 288.91 (288.24–292.76) | 345.6 (316.8–345.6) |
| Quoin full | 15,145 | IPC | 6 | 324.72 (322.71–330.48) | 348.9 (317.7–349.6) |
| Quoin full | 15,145 | Parquet | 6 | 319.77 (308.06–320.31) | 374.4 (374.1–379.1) |
| Quoin finding precision, Aug 26 | 275 | JSON | 51 | 248.05 (245.23–265.47) | 280.3 (280.2–280.8) |
| Quoin finding precision, Aug 26 | 275 | IPC | 1 | 16.09 (15.87–16.50) | 21.2 (20.5–21.3) |
| Quoin finding precision, Aug 26 | 275 | Parquet | 1 | 15.68 (15.49–16.50) | 24.6 (24.0–24.6) |

The three QA gap observations were all measured zeroes. The QA detection-recall slice included 678 measured and 105 not-computed observations. The Quoin finding-precision slice included 233 measured and 42 not-computed observations. Within each query all measured formats matched the independently scanned JSON result digest. The Quoin selective improvement comes from opening one dated shard. The JSON baseline scanned the original file layout, so the measured improvement includes the effect of partition pruning. Source JSON had the fastest full scan and lowest full-scan median memory in both corpora. Parquet reduced durable storage for the 51-file workload by 68%. These results support local qualification. Production selection would also need the expected query mix and storage lifetime.

The real Quoin SUITE-001 retained run yielded 541 entries in both formats. The ISO FR-135 record and its two traces at Quoin 5fde4dcf gave one criterion, two distinct bindings and zero same-revision retained executions. The labeled synthetic run at that revision separately yielded two executions, one passing and one failing. Diagnostic correctness controls exercised clean, vacuous, unknown-coverage and absent scans.
