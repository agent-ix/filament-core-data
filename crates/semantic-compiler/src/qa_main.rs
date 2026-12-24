// SPDX-License-Identifier: AGPL-3.0-or-later
//! Local analytical command line for the semantic compiler.
#![forbid(unsafe_code)]

use agent_ix_semantic_compiler::qa::{self, Format, MeasurementQuery, Profile, Request, Snapshot};
use serde::de::DeserializeOwned;
use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

fn load<T: DeserializeOwned>(path: &str) -> Result<T, Box<dyn Error>> {
    Ok(agent_ix_extraction_frontend::json_input::from_slice(
        &fs::read(path)?,
    )?)
}

fn format(value: &str) -> Result<Format, &'static str> {
    match value {
        "ipc" => Ok(Format::Ipc),
        "parquet" => Ok(Format::Parquet),
        _ => Err("format must be ipc or parquet"),
    }
}

fn output(value: &impl serde::Serialize) -> Result<(), Box<dyn Error>> {
    serde_json::to_writer(std::io::stdout().lock(), value)?;
    println!();
    Ok(())
}

fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    match args {
        [command, root, repo, rev, workload, timestamp] if command == "inventory" => {
            output(&Request {
                repository: repo.clone(), revision: rev.clone(), workload: workload.clone(),
                materialized_at: timestamp.clone(), contract_revision: qa::QUOIN_CONTRACT.to_owned(),
                profile: Profile::Full, inputs: qa::inventory(Path::new(root))?,
            })
        }
        [command, request, root, dataset, validator @ ..] if command == "build" => {
            let validator = match validator {
                [] => None,
                [binary, digest] => Some(qa::Validator::open(Path::new(binary), digest)?),
                _ => return Err("build requires the Quoin executable and its trusted digest".into()),
            };
            output(&qa::publish(load(request)?, Path::new(root), Path::new(dataset), validator.as_ref())?)
        }
        [command, dataset, selected] if command == "read" => {
            let snapshot = Snapshot::open(Path::new(dataset))?;
            output(&qa::read(&snapshot, format(selected)?)?)
        }
        [command, request, root, query] if command == "query-json" => {
            output(&qa::query_json(&load(request)?, Path::new(root), &load(query)?)?)
        }
        [command, dataset, selected, query] if command == "query" => {
            let snapshot = Snapshot::open(Path::new(dataset))?;
            let query: MeasurementQuery = load(query)?;
            output(&qa::query_snapshot(&snapshot, format(selected)?, &query)?)
        }
        [command, dataset, selected, repo, suite, commit] if command == "scan-status" => {
            let snapshot = Snapshot::open(Path::new(dataset))?;
            let rows = qa::read(&snapshot, format(selected)?)?;
            output(&qa::scan_status(&rows, repo, suite, commit))
        }
        [command, dataset, selected, repo, revision] if command == "diagnostics" => {
            let snapshot = Snapshot::open(Path::new(dataset))?;
            let rows = qa::read(&snapshot, format(selected)?)?;
            output(&qa::diagnostics(&rows, repo, revision))
        }

        [command, dataset, selected, selection, artifact, source, schemas] if command == "coverage" => {
            let snapshot = Snapshot::open(Path::new(dataset))?;
            output(&qa::coverage(&snapshot, format(selected)?, &load(selection)?, &fs::read(artifact)?,
                Path::new(source), Path::new(schemas))?)
        }
        _ => Err("usage: semantic-qa inventory ROOT REPO REV WORKLOAD TIMESTAMP | build REQUEST ROOT DATASET [QUOIN SHA256] | read DATASET FORMAT | query-json REQUEST ROOT QUERY | query DATASET FORMAT QUERY | scan-status DATASET FORMAT REPO SUITE COMMIT | diagnostics DATASET FORMAT REPO REV | coverage DATASET FORMAT SELECTION ARTIFACT_FR SOURCE_ROOT ISO_SCHEMAS".into()),
    }
}

fn main() -> ExitCode {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if let Some(error) = error.downcast_ref::<qa::Error>() {
                eprintln!(
                    "{}",
                    serde_json::json!({"state":error.code,"message":error.message})
                );
            } else {
                eprintln!("{error}");
            }
            ExitCode::FAILURE
        }
    }
}
