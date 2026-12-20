//! Codec and runner for the pinned FSL CLI contract.

use crate::{
    input::{ReceiverId, Snapshot},
    ApprovedPackage, Check, Failure, FailureCode, ModelSource, NativeValue, Verdict,
};
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path, process::Command};

pub(crate) enum Input<'a> {
    Current(&'a Snapshot),
    Invocation {
        pre: &'a Snapshot,
        post: Option<&'a Snapshot>,
        parameters: &'a BTreeMap<&'static str, NativeValue>,
        result: Option<NativeValue>,
    },
}

#[derive(Serialize)]
struct Request<'a> {
    format: &'static str,
    request: Run<'a>,
}

#[derive(Serialize)]
struct Run<'a> {
    models: Vec<Model<'a>>,
    package: Package,
    clause: Clause<'a>,
}

#[derive(Serialize)]
struct Model<'a> {
    format: &'a str,
    source: Source<'a>,
}

#[derive(Serialize)]
struct Source<'a> {
    file: String,
    authority: &'a str,
    identity: &'a str,
    document: &'a str,
    formal_revision: u64,
}

impl<'a> From<&'a ModelSource> for Model<'a> {
    fn from(model: &'a ModelSource) -> Self {
        Self {
            format: &model.format,
            source: Source {
                file: format!("handoff/{}", model.file),
                authority: &model.authority,
                identity: &model.identity,
                document: &model.document,
                formal_revision: model.formal_revision,
            },
        }
    }
}

#[derive(Serialize)]
struct Package {
    directory: &'static str,
}

#[derive(Serialize)]
struct Clause<'a> {
    selection: Selection<'a>,
    observations: BTreeMap<&'static str, &'static str>,
}

#[derive(Serialize)]
struct Selection<'a> {
    clause: Selected<'a>,
}

#[derive(Serialize)]
struct Selected<'a> {
    name: &'a str,
    observation: &'static str,
    #[serde(rename = "self", skip_serializing_if = "Option::is_none")]
    receiver: Option<&'a ReceiverId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    anchor: Option<Anchor>,
}

#[derive(Clone, Copy, Serialize)]
struct Anchor {
    kind: &'static str,
    name: &'static str,
}

const ANCHOR: Anchor = Anchor {
    kind: "handler",
    name: "validate",
};

#[derive(Serialize)]
struct Identity {
    authority: &'static str,
    identity: &'static str,
}

#[derive(Serialize)]
struct Observed<'a> {
    format: &'static str,
    observation: &'static str,
    identity: Identity,
    anchor: Anchor,
    model: ModelIdentity<'a>,
    populations: [Population<'a>; 1],
}

#[derive(Serialize)]
struct ModelIdentity<'a> {
    identity: &'a str,
}

#[derive(Serialize)]
struct Population<'a> {
    population: &'a str,
    complete: bool,
    objects: [&'a Snapshot; 1],
}

#[derive(Serialize)]
struct SnapshotRef {
    identity: Identity,
}

#[derive(Serialize)]
struct Invocation<'a> {
    format: &'static str,
    identity: Identity,
    model: ModelIdentity<'a>,
    context: &'a str,
    operation: &'a str,
    #[serde(rename = "self")]
    receiver: &'a ReceiverId,
    pre: SnapshotRef,
    #[serde(skip_serializing_if = "Option::is_none")]
    post: Option<SnapshotRef>,
    parameters: &'a BTreeMap<&'static str, NativeValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<NativeValue>,
    created: [(); 0],
    deleted: [(); 0],
}

fn identity(kind: &'static str) -> Identity {
    Identity {
        authority: "core-data",
        identity: kind,
    }
}

fn write<T: Serialize>(directory: &Path, file: &str, value: &T) -> Result<(), Failure> {
    let data = serde_json::to_vec(value).map_err(|_| FailureCode::Evaluation)?;
    fs::write(directory.join(file), data).map_err(|_| FailureCode::Evaluation.into())
}

fn snapshot(
    directory: &Path,
    package: &str,
    snapshot: &Snapshot,
    boundary: &'static str,
    file: &'static str,
) -> Result<(), Failure> {
    write(
        directory,
        file,
        &Observed {
            format: "filament.state.snapshot/v1",
            observation: boundary,
            identity: identity(boundary),
            anchor: ANCHOR,
            model: ModelIdentity { identity: package },
            populations: [Population {
                population: &snapshot.id.population,
                complete: true,
                objects: [snapshot],
            }],
        },
    )
}

#[implements("FR-162-AC-2", "FR-163-AC-1")]
fn observations<'a>(
    directory: &Path,
    check: &Check,
    selector: &'a str,
    input: &'a Input<'_>,
) -> Result<Clause<'a>, Failure> {
    let mut observations = BTreeMap::new();
    let selected = match input {
        Input::Current(current) => {
            snapshot(directory, check.package, current, "current", "current.json")?;
            observations.insert("current", "current.json");
            Selected {
                name: selector,
                observation: "current",
                receiver: Some(&current.id),
                anchor: Some(ANCHOR),
            }
        }
        Input::Invocation {
            pre,
            post,
            parameters,
            result,
        } => {
            snapshot(directory, check.package, pre, "pre", "pre.json")?;
            observations.insert("pre", "pre.json");
            if let Some(post) = post {
                snapshot(directory, check.package, post, "post", "post.json")?;
                observations.insert("post", "post.json");
            }
            let operation = check.callable.ok_or(FailureCode::Binding)?;
            write(
                directory,
                "invocation.json",
                &Invocation {
                    format: "filament.state.invocation/v1",
                    identity: identity("invocation"),
                    model: ModelIdentity {
                        identity: check.package,
                    },
                    context: check.owner,
                    operation: operation.name,
                    receiver: &pre.id,
                    pre: SnapshotRef {
                        identity: identity("pre"),
                    },
                    post: post.map(|_| SnapshotRef {
                        identity: identity("post"),
                    }),
                    parameters,
                    result: result.clone(),
                    created: [],
                    deleted: [],
                },
            )?;
            observations.insert("invocation", "invocation.json");
            Selected {
                name: selector,
                observation: "invocation",
                receiver: None,
                anchor: None,
            }
        }
    };
    Ok(Clause {
        selection: Selection { clause: selected },
        observations,
    })
}

pub(crate) fn run(
    driver: &Path,
    directory: &Path,
    approval: &ApprovedPackage,
    check: &Check,
    selector: &str,
    input: Input<'_>,
) -> Result<Verdict, Failure> {
    if !driver.is_absolute() {
        return Err(FailureCode::Unavailable.into());
    }
    let clause = observations(directory, check, selector, &input)?;
    let request = Request {
        format: "native-run/1",
        request: Run {
            models: approval.models.iter().map(Model::from).collect(),
            package: Package {
                directory: "handoff",
            },
            clause,
        },
    };
    write(directory, "request.json", &request)?;
    let output = Command::new(driver)
        .current_dir(directory)
        .args(["run", "request.json", "--format", "json"])
        .output()
        .map_err(|_| FailureCode::Unavailable)?;
    let code = output.status.code().ok_or(FailureCode::Evaluation)?;
    if code == 30 {
        return Err(FailureCode::Evaluation.into());
    }
    let report =
        serde_json::from_slice(&output.stdout).map_err(|_| FailureCode::InvalidResponse)?;
    classify(code, selector, report)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Report {
    format: String,
    operation: String,
    last_stage: Option<String>,
    category: String,
    diagnostics: Vec<Value>,
    items: Vec<Item>,
    #[serde(rename = "artifacts")]
    _artifacts: Vec<Value>,
    #[serde(rename = "result")]
    _result: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    clause: String,
    request_index: usize,
    category: String,
    result: String,
    cause: Value,
    axes: Axes,
    #[serde(rename = "witness")]
    _witness: Option<Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Axes {
    activation: String,
    execution: Option<String>,
    settlement: String,
    truth: Option<String>,
}

#[implements("FR-164-AC-1", "FR-164-AC-2")]
fn classify(code: i32, selector: &str, report: Report) -> Result<Verdict, Failure> {
    use FailureCode as Code;
    if report.format != "filament-outcome/1" {
        return Err(Code::InvalidResponse.into());
    }
    let item = match report.items.as_slice() {
        [item]
            if item.clause == selector
                && item.request_index == 0
                && item.category == report.category =>
        {
            Some(item)
        }
        [] => None,
        _ => return Err(Code::InvalidResponse.into()),
    };
    match (code, report.category.as_str()) {
        (20, "refusal") => {
            let cause = item.and_then(|item| {
                Some((
                    item.cause["code"].as_str()?.to_owned(),
                    item.cause["kind"].as_str()?.to_owned(),
                ))
            });
            let code = match cause
                .as_ref()
                .map(|(code, kind)| (code.as_str(), kind.as_str()))
            {
                Some(("invalid_runtime_input", "missing-member")) => Code::MissingInput,
                Some(("invalid_runtime_input", _)) => Code::InvalidInput,
                _ => Code::Refused,
            };
            return Err(Failure { code, cause });
        }
        (11, "indeterminate") => return Err(Code::Indeterminate.into()),
        (21, "unsupported") => return Err(Code::Unsupported.into()),
        (22, "incomplete") => return Err(Code::Incomplete.into()),
        (0, "success") | (10, "violation") => {}
        _ => return Err(Code::InvalidResponse.into()),
    }
    let item = item.ok_or(Code::InvalidResponse)?;
    if report.operation != "monitor"
        || report.last_stage.as_deref() != Some("S6a")
        || !report.diagnostics.is_empty()
    {
        return Err(Code::InvalidResponse.into());
    }
    if item.axes.activation == "inactive" || item.result == "skipped" {
        return Err(Code::Skipped.into());
    }
    if item.axes.activation != "active"
        || item.axes.execution.as_deref() != Some("completed")
        || !item.cause.is_null()
    {
        return Err(Code::InvalidResponse.into());
    }
    match (
        code,
        item.result.as_str(),
        item.axes.truth.as_deref(),
        item.axes.settlement.as_str(),
    ) {
        (0, "tested", Some("true"), "closed-scope" | "decisive-witness") => Ok(Verdict::Holds),
        (10, "refuted", Some("false"), "decisive-counterexample") => Ok(Verdict::Violated),
        _ => Err(Code::InvalidResponse.into()),
    }
}
