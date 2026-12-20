// SPDX-License-Identifier: AGPL-3.0-or-later
//! Reproduce the QA and Quoin analytical measurements with fresh query processes.
#![forbid(unsafe_code)]

use agent_ix_semantic_compiler::qa::{
    self, Artifact, Format, Manifest, Profile, Request, Snapshot, Validator, QUOIN_CONTRACT,
};
use ix_trace_rs::implements;
use serde_json::{json, Value};
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

const RUNS: usize = 5;

struct Workload {
    repository: &'static str,
    revision: &'static str,
    files: usize,
    total: u64,
    slices: &'static [Slice],
}

struct Slice {
    title: &'static str,
    date: &'static str,
    end: &'static str,
    metric: &'static str,
    tool: Option<&'static str>,
    observations: u64,
    measured: u64,
}

const QA: Workload = Workload {
    repository: "agent-ix/qa-corpus",
    revision: "6ed4c3be3c9220864c8a9bcd533f4637b93b5fcf",
    files: 4,
    total: 919,
    slices: &[
        Slice {
            title: "zero-gap",
            date: "2026-08-29",
            end: "2026-08-30",
            metric: "bounds.gap_count",
            tool: Some("qa-corpus measurement exporter"),
            observations: 3,
            measured: 3,
        },
        Slice {
            title: "detection-recall",
            date: "2026-08-29",
            end: "2026-08-30",
            metric: "detection.recall",
            tool: Some("qa-corpus measurement exporter"),
            observations: 783,
            measured: 678,
        },
    ],
};
const QUOIN: Workload = Workload {
    repository: "agent-ix/quoin",
    revision: QUOIN_CONTRACT,
    files: 51,
    total: 15_145,
    slices: &[Slice {
        title: "finding-precision",
        date: "2026-08-26",
        end: "2026-08-27",
        metric: "finding_precision",
        tool: None,
        observations: 275,
        measured: 233,
    }],
};

fn git(root: &str, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned().into());
    }
    Ok(String::from_utf8(output.stdout)?)
}

fn timed(binary: &str, args: &[&str]) -> Result<(Value, u64, u128), Box<dyn Error>> {
    let mut time = Command::new("/usr/bin/time");
    if cfg!(target_os = "macos") {
        time.arg("-l");
    } else {
        time.args(["-f", "rss_kib=%M"]);
    }
    let start = Instant::now();
    let result = time.arg(binary).args(args).output()?;
    let elapsed = start.elapsed().as_micros();
    let stderr = String::from_utf8(result.stderr)?;
    if !result.status.success() {
        return Err(stderr.into());
    }
    let rss = stderr
        .lines()
        .find_map(|line| {
            if let Some(value) = line.trim().strip_suffix(" maximum resident set size") {
                return value.trim().parse::<u64>().ok();
            }
            line.strip_prefix("rss_kib=")
                .and_then(|n| n.parse::<u64>().ok())
                .map(|n| n * 1024)
        })
        .ok_or("time did not report process RSS")?;
    Ok((serde_json::from_slice(&result.stdout)?, rss, elapsed))
}

fn measure(
    binary: &str,
    args: &[&str],
    expected: u64,
    measured: Option<u64>,
    expected_answer: &mut Option<Value>,
) -> Result<Value, Box<dyn Error>> {
    let mut times = Vec::new();
    let mut rss_values = Vec::new();
    let mut observed = Value::Null;
    for _ in 0..RUNS {
        let (result, rss, elapsed) = timed(binary, args)?;
        if result["observations"] != expected
            || measured.is_some_and(|count| result["measured"] != count)
        {
            return Err(format!("query differs from source census: {result}").into());
        }
        let mut comparable = result.clone();
        comparable
            .as_object_mut()
            .ok_or("query response must be an object")?
            .remove("filesOpened");
        let expected = expected_answer.get_or_insert(comparable.clone());
        if *expected != comparable {
            return Err(
                format!("query result differs: expected {expected}, got {comparable}").into(),
            );
        }
        times.push(elapsed);
        rss_values.push(rss);
        observed = result;
    }
    times.sort_unstable();
    rss_values.sort_unstable();
    Ok(json!({"result":observed,"elapsed_us":times,"peak_rss_bytes":rss_values}))
}

fn bytes(artifacts: &[Artifact], format: Format, overhead: u64) -> u64 {
    overhead
        + artifacts
            .iter()
            .filter(|file| file.format == format)
            .map(|file| file.bytes)
            .sum::<u64>()
}

fn comparison(validator: &str, root: &Path, before: &str) -> Result<Value, Box<dyn Error>> {
    let response = Command::new(validator)
        .args([
            "report",
            "--since",
            before,
            "--format",
            "json",
            "--no-project-config",
            "--repo",
        ])
        .arg(root)
        .output()?;
    if !response.status.success() {
        return Err(String::from_utf8_lossy(&response.stderr)
            .into_owned()
            .into());
    }
    Ok(report_without_locations(serde_json::from_slice(
        &response.stdout,
    )?))
}

fn report_without_locations(mut report: Value) -> Value {
    for side in ["before", "after"] {
        if let Some(envelope) = report[side].as_object_mut() {
            envelope.remove("path");
        }
    }
    report
}

fn compare_reporting_cases(
    validator: &str,
    pin: &str,
    qa_root: &Path,
    output: &Path,
) -> Result<Vec<Value>, Box<dyn Error>> {
    let owner = Validator::open(Path::new(validator), pin)?;
    let scratch = tempfile::tempdir_in(output)?;
    let mut results = Vec::new();
    for case in [
        "definition-version-changed",
        "config-digest-changed",
        "population-changed",
        "incomplete-population",
        "metric-stopped-being-computed",
        "corpus-revision-control",
    ] {
        let corpus_control = case == "corpus-revision-control";
        let fixture = qa_root.join("cases/reporting").join(if corpus_control {
            "definition-version-changed-control"
        } else {
            case
        });
        let mut input = fixture.join("input");
        if corpus_control {
            let altered = scratch.path().join("corpus-control");
            let measurements = altered.join("spec/evidence/measurements");
            fs::create_dir_all(&measurements)?;
            let original = input.join("spec/evidence/measurements");
            fs::copy(
                original.join("before.json"),
                measurements.join("before.json"),
            )?;
            let mut after: Value = serde_json::from_slice(&fs::read(original.join("after.json"))?)?;
            after["corpusRevision"] = json!("analytical-corpus-revision-control");
            fs::write(measurements.join("after.json"), serde_json::to_vec(&after)?)?;
            input = altered;
        }
        let before: Value = serde_json::from_slice(&fs::read(
            input.join("spec/evidence/measurements/before.json"),
        )?)?;
        let before_revision = before["sourceRevision"]
            .as_str()
            .ok_or("missing earlier source revision")?;
        let baseline = comparison(validator, &input, before_revision)?;
        if corpus_control {
            if baseline["before"]["corpusRevision"] == baseline["after"]["corpusRevision"]
                || baseline["after"]["corpusRevision"] != "analytical-corpus-revision-control"
            {
                return Err("corpus revision control did not change report provenance".into());
            }
        } else {
            let expected: Value = serde_json::from_slice(&fs::read(fixture.join("expect.yaml"))?)?;
            if report_without_locations(expected["stdout"].clone()) != baseline {
                return Err(format!("Quoin source report differs from {case} oracle").into());
            }
        }
        let dataset = scratch.path().join(case).join("dataset");
        let request = Request {
            workload: case.to_owned(),
            repository: QA.repository.to_owned(),
            revision: QA.revision.to_owned(),
            contract_revision: QUOIN_CONTRACT.to_owned(),
            materialized_at: "2026-12-20T18:00:00Z".to_owned(),
            profile: Profile::Full,
            inputs: qa::inventory(&input)?,
        };
        qa::publish(request, &input, &dataset, Some(&owner))?;
        let snapshot = Snapshot::open(&dataset)?;
        for format in [Format::Ipc, Format::Parquet] {
            let staged = tempfile::tempdir_in(scratch.path())?;
            let measurements = staged.path().join("spec/evidence/measurements");
            fs::create_dir_all(&measurements)?;
            for row in qa::read(&snapshot, format)? {
                let name = match row["record"]["collectionId"].as_str() {
                    Some("before") => "before.json",
                    Some("after") => "after.json",
                    _ => return Err("unknown comparison collection identity".into()),
                };
                fs::write(measurements.join(name), serde_json::to_vec(&row["record"])?)?;
            }
            if comparison(validator, staged.path(), before_revision)? != baseline {
                return Err(format!("{format:?} disagrees with Quoin in {case}").into());
            }
        }
        results.push(json!({"case":case,"result":baseline}));
    }
    Ok(results)
}

#[implements("FR-169-AC-1", "FR-169-AC-2")]
fn main() -> Result<(), Box<dyn Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    let [kind, binary, validator, pin, source, output] = args.as_slice() else {
        return Err(
            "usage: qa_workload qa|quoin SEMANTIC_QA QUOIN_0.25.0 QUOIN_SHA256 SOURCE_ROOT OUTPUT_DIRECTORY"
                .into(),
        );
    };
    let workload = match kind.as_str() {
        "qa" => QA,
        "quoin" => QUOIN,
        _ => return Err("unknown workload".into()),
    };
    if git(source, &["rev-parse", "HEAD"])?.trim() != workload.revision
        || !git(
            source,
            &[
                "status",
                "--porcelain",
                "--",
                "spec/evidence/measurements",
                "cases/reporting",
            ],
        )?
        .is_empty()
    {
        return Err("measurement files must be the clean pinned revision".into());
    }
    fs::create_dir_all(output)?;
    let request_path = Path::new(output).join("request.json");
    let dataset = Path::new(output).join("dataset");
    let query_path = Path::new(output).join("query.json");
    let request = Request {
        workload: kind.clone(),
        repository: workload.repository.to_owned(),
        revision: workload.revision.to_owned(),
        contract_revision: QUOIN_CONTRACT.to_owned(),
        materialized_at: "2026-12-20T18:00:00Z".to_owned(),
        profile: Profile::Full,
        inputs: agent_ix_semantic_compiler::qa::inventory(Path::new(source))?,
    };
    if request.inputs.len() != workload.files {
        return Err("file census differs".into());
    }
    let source_size = request
        .inputs
        .iter()
        .map(|input| fs::metadata(Path::new(source).join(&input.path)).map(|m| m.len()))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .sum::<u64>();
    fs::write(&request_path, serde_json::to_vec_pretty(&request)?)?;
    let request_path = request_path.to_str().ok_or("request path encoding")?;
    let dataset = dataset.to_str().ok_or("dataset path encoding")?;
    let query_path = query_path.to_str().ok_or("query path encoding")?;
    let (manifest, conversion_peak_rss, conversion_elapsed_us) = timed(
        binary,
        &["build", request_path, source, dataset, validator, pin],
    )?;
    let manifest: Manifest = serde_json::from_value(manifest)?;
    let current = fs::read(Path::new(dataset).join("CURRENT"))?;
    let pointer: Value = serde_json::from_slice(&current)?;
    let generation = pointer["generation"]
        .as_str()
        .ok_or("bad benchmark snapshot")?;
    let overhead = fs::metadata(Path::new(dataset).join(generation).join("projection.json"))?.len()
        + current.len() as u64;
    let mut results = Vec::new();
    for slice in std::iter::once(None).chain(workload.slices.iter().map(Some)) {
        let (title, query, observations, measured) = slice.map_or_else(|| ("full", json!({}), workload.total, None),
            |slice| (slice.title, json!({"from":slice.date,"until":slice.end,"metric":slice.metric,"tool":slice.tool}),
                slice.observations, Some(slice.measured)));
        fs::write(query_path, serde_json::to_vec(&query)?)?;
        let mut expected = None;
        let baseline = measure(
            binary,
            &["query-json", request_path, source, query_path],
            observations,
            measured,
            &mut expected,
        )?;
        let ipc = measure(
            binary,
            &["query", dataset, "ipc", query_path],
            observations,
            measured,
            &mut expected,
        )?;
        let parquet = measure(
            binary,
            &["query", dataset, "parquet", query_path],
            observations,
            measured,
            &mut expected,
        )?;
        results.push(
            json!({"query":title,"predicate":query,"json":baseline,"ipc":ipc,"parquet":parquet}),
        );
    }
    let comparisons = if kind == "qa" {
        compare_reporting_cases(validator, pin, Path::new(source), Path::new(output))?
    } else {
        Vec::new()
    };
    let report = json!({"workload":kind,"revision":workload.revision,"files":workload.files,
        "repetitions":RUNS,"cache":"warm filesystem, fresh process per sample",
        "batch_rows":16,"parquet_row_group_rows":16,"ipc_compression":"none","parquet_compression":"zstd default",
        "pruning":"manifest shard range and kind; no column or row-group pruning",
        "bytes":{"json":source_size,"ipc":bytes(&manifest.artifacts, Format::Ipc, overhead),
            "parquet":bytes(&manifest.artifacts, Format::Parquet, overhead),"manifest_and_pointer":overhead},
        "conversion_elapsed_us":conversion_elapsed_us,"conversion_peak_rss_bytes":conversion_peak_rss,
        "results":results,"report_comparisons":comparisons});
    fs::write(
        Path::new(output).join("measurements.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    println!("{}", serde_json::to_string(&report)?);
    Ok(())
}
