//! Local process transport for the generated TypeScript and Python companions.

use crate::{
    binding::ApprovedPackage,
    input::{OperationRef, ReceiverModelRef},
    CallableRef, CheckRef, Completion, DecisionRef, Failure, FailureCode, Phase, Receiver, Runtime,
    SourceSpanRef, ValueKind,
};
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path};

/// Identifies this local transport's descriptor and request format.
pub const FORMAT: &str = "core-data/checked-host/1";
const MAX_BYTES: u64 = 16 * 1024 * 1024;

/// Identifies the exact bytes of a reviewed local artifact.
pub fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Native shape and provenance emitted by the compiler.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Descriptor {
    pub format: String,
    pub package: String,
    pub version: String,
    pub content_id: String,
    pub owners: Vec<Owner>,
}

/// The projection for a concrete native receiver.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Owner {
    pub identity: String,
    pub key: Option<String>,
    pub fields: Option<Vec<(String, ValueKind)>>,
    pub invariants: Vec<Clause>,
    pub operations: Vec<Operation>,
}

/// Description of a native operation with checked phases.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operation {
    pub identity: String,
    pub name: String,
    pub arguments: Option<Vec<(String, ValueKind)>>,
    pub result: ResultShape,
    pub before: Vec<Clause>,
    pub after: Vec<Clause>,
}

/// The native result shape admitted by the qualified runtime.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultShape {
    Unsupported,
    Void,
    Scalar(ValueKind),
}

/// Identifies a clause independently of the evaluator's selector.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clause {
    pub identity: String,
    pub supported: bool,
    pub span: Option<Span>,
}

/// Original native source coordinates.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub source: String,
    pub path: String,
    pub start: (i64, i64),
    pub end: (i64, i64),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    format: String,
    descriptor_sha256: String,
    fsl_approval_sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    population: String,
    complete: bool,
    value: Value,
    #[serde(default)]
    unknown_presence: bool,
}

impl Observation {
    fn receiver(&self) -> Result<Receiver<'_, Value>, Failure> {
        if self.unknown_presence {
            return Err(FailureCode::MissingInput.into());
        }
        Ok(if self.complete {
            Receiver::complete_singleton(&self.population, &self.value)
        } else {
            Receiver::partial(&self.population, &self.value)
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArchivedCapture {
    format: String,
    digest: String,
    owner: String,
    operation: String,
    key: String,
    prior: Observation,
    arguments: Value,
}

#[derive(Deserialize)]
#[serde(
    rename_all = "snake_case",
    tag = "kind",
    content = "value",
    deny_unknown_fields
)]
enum HostCompletion {
    Returned(Value),
    Void,
    Missing,
    Skipped,
    Failed,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", tag = "phase", deny_unknown_fields)]
enum Call {
    Invariant {
        current: Observation,
    },
    Prepare {
        prior: Observation,
        arguments: Value,
    },
    Before {
        capture: ArchivedCapture,
    },
    After {
        capture: ArchivedCapture,
        final_state: Option<Observation>,
        completion: HostCompletion,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    format: String,
    digest: String,
    owner: String,
    operation: Option<String>,
    call: Call,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "value")]
enum Outcome<'a> {
    Decisions(Vec<DecisionRef<'a>>),
    Capture(ArchivedCapture),
    Failure(Failure),
}

#[derive(Serialize)]
struct Response<'a> {
    format: &'static str,
    digest: &'a str,
    owner: &'a str,
    operation: Option<&'a str>,
    outcome: Outcome<'a>,
}

impl Request {
    fn reply(&self, outcome: Outcome<'_>) -> Result<Vec<u8>, Failure> {
        let response = serde_json::to_vec(&Response {
            format: FORMAT,
            digest: &self.digest,
            owner: &self.owner,
            operation: self.operation.as_deref(),
            outcome,
        })
        .map_err(|_| FailureCode::Evaluation)?;
        if u64::try_from(response.len()).map_or(true, |length| length > MAX_BYTES) {
            return Err(FailureCode::Evaluation.into());
        }
        Ok(response)
    }
}

/// Local installation selected by the application outside its per-call data.
pub struct Installation<'a> {
    pub driver: &'a Path,
    pub handoff: &'a Path,
    pub approval: &'a Path,
    pub descriptor: &'a Path,
    pub host_approval: &'a Path,
}

fn bounded(reader: impl Read, code: FailureCode) -> Result<Vec<u8>, Failure> {
    let mut data = Vec::new();
    reader
        .take(MAX_BYTES + 1)
        .read_to_end(&mut data)
        .map_err(|_| code)?;
    if u64::try_from(data.len()).map_or(true, |length| length > MAX_BYTES) {
        return Err(code.into());
    }
    Ok(data)
}

fn file(path: &Path) -> Result<Vec<u8>, Failure> {
    bounded(
        File::open(path).map_err(|_| FailureCode::Binding)?,
        FailureCode::Binding,
    )
}

impl Installation<'_> {
    /// Runs one bounded bridge call and encodes a matching response.
    #[implements("FR-186-AC-1", "FR-188-AC-1", "FR-188-AC-2")]
    pub fn call(&self, input: impl Read) -> Result<Vec<u8>, Failure> {
        let bytes = bounded(input, FailureCode::InvalidInput)?;
        let request: Request =
            serde_json::from_slice(&bytes).map_err(|_| FailureCode::InvalidInput)?;
        let result = self.approved(&request);
        let (descriptor, approved) = match result {
            Ok(bound) => bound,
            Err(failure) => return request.reply(Outcome::Failure(failure)),
        };
        let runtime = Runtime::new(self.driver, self.handoff, &approved);
        let execute = || {
            let owner = unique(
                descriptor
                    .owners
                    .iter()
                    .filter(|owner| owner.identity == request.owner),
            )?;
            let fields = borrowed(owner.fields.as_deref());
            let receiver = ReceiverModelRef {
                owner: &owner.identity,
                key: owner.key.as_deref(),
                fields: fields.as_deref(),
            };
            match (&request.call, &request.operation) {
                (Call::Invariant { current }, None) => {
                    let checks = checks(
                        &descriptor,
                        owner,
                        None,
                        Phase::Invariant,
                        &owner.invariants,
                    );
                    let current = current.receiver()?;
                    let decisions = checks
                        .iter()
                        .map(|check| receiver.invariant(&runtime, check, &current))
                        .collect();
                    request.reply(Outcome::Decisions(decisions))
                }
                (call, Some(identity)) => {
                    let operation = unique(
                        owner
                            .operations
                            .iter()
                            .filter(|op| &op.identity == identity),
                    )?;
                    operate(
                        &descriptor,
                        owner,
                        operation,
                        receiver,
                        &runtime,
                        &request,
                        call,
                    )
                }
                _ => Err(FailureCode::Binding.into()),
            }
        };
        execute().or_else(|failure| request.reply(Outcome::Failure(failure)))
    }

    fn approved(&self, request: &Request) -> Result<(Descriptor, ApprovedPackage), Failure> {
        let host: Approval =
            serde_json::from_slice(&file(self.host_approval)?).map_err(|_| FailureCode::Binding)?;
        if host.format != FORMAT || request.format != FORMAT {
            return Err(FailureCode::Binding.into());
        }
        let native = file(self.descriptor)?;
        let fsl = file(self.approval)?;
        if digest(&native) != host.descriptor_sha256
            || request.digest != host.descriptor_sha256
            || digest(&fsl) != host.fsl_approval_sha256
        {
            return Err(FailureCode::Stale.into());
        }
        let descriptor: Descriptor =
            serde_json::from_slice(&native).map_err(|_| FailureCode::Binding)?;
        let approval: ApprovedPackage =
            serde_json::from_slice(&fsl).map_err(|_| FailureCode::Binding)?;
        if descriptor.format != FORMAT {
            return Err(FailureCode::Binding.into());
        }
        if descriptor.content_id != approval.native_content_id
            || descriptor.package != approval.native_package
            || descriptor.version != approval.native_version
        {
            return Err(FailureCode::Stale.into());
        }
        Ok((descriptor, approval))
    }
}

fn unique<T>(mut items: impl Iterator<Item = T>) -> Result<T, Failure> {
    let first = items.next().ok_or(FailureCode::Binding)?;
    if items.next().is_some() {
        return Err(FailureCode::Binding.into());
    }
    Ok(first)
}

fn borrowed(fields: Option<&[(String, ValueKind)]>) -> Option<Vec<(&str, ValueKind)>> {
    fields.map(|fields| {
        fields
            .iter()
            .map(|(name, kind)| (name.as_str(), *kind))
            .collect()
    })
}

/// Constructs the resolved phase checks from approved descriptor metadata.
pub fn checks<'a>(
    descriptor: &'a Descriptor,
    owner: &'a Owner,
    operation: Option<CallableRef<'a>>,
    phase: Phase,
    clauses: &'a [Clause],
) -> Vec<CheckRef<'a>> {
    clauses
        .iter()
        .map(|clause| CheckRef {
            package: &descriptor.package,
            version: &descriptor.version,
            content_id: &descriptor.content_id,
            owner: &owner.identity,
            clause: &clause.identity,
            span: clause.span.as_ref().map(|span| SourceSpanRef {
                source: &span.source,
                path: &span.path,
                start: span.start,
                end: span.end,
            }),
            phase,
            callable: operation,
            supported: clause.supported,
        })
        .collect()
}

#[implements("FR-187-AC-1")]
fn operate(
    descriptor: &Descriptor,
    owner: &Owner,
    operation: &Operation,
    receiver: ReceiverModelRef<'_>,
    runtime: &Runtime<'_>,
    request: &Request,
    call: &Call,
) -> Result<Vec<u8>, Failure> {
    let arguments = borrowed(operation.arguments.as_deref());
    let callable = CallableRef {
        identity: &operation.identity,
        name: &operation.name,
    };
    let shape = OperationRef {
        receiver,
        callable,
        parameters: arguments.as_deref(),
        result: match operation.result {
            ResultShape::Unsupported => None,
            ResultShape::Void => Some(None),
            ResultShape::Scalar(kind) => Some(Some(kind)),
        },
    };
    if let Call::Prepare { prior, arguments } = call {
        let capture = shape.prepare(&prior.receiver()?, arguments)?;
        return request.reply(Outcome::Capture(ArchivedCapture {
            format: FORMAT.to_owned(),
            digest: request.digest.clone(),
            owner: owner.identity.clone(),
            operation: operation.identity.clone(),
            key: capture.receiver_id().key.clone(),
            prior: Observation {
                population: prior.population.clone(),
                complete: prior.complete,
                value: prior.value.clone(),
                unknown_presence: prior.unknown_presence,
            },
            arguments: arguments.clone(),
        }));
    }
    let (archive, phase, clauses) = match call {
        Call::Before { capture } => (capture, Phase::Before, &operation.before),
        Call::After { capture, .. } => (capture, Phase::After, &operation.after),
        _ => return Err(FailureCode::Binding.into()),
    };
    if archive.format != FORMAT
        || archive.digest != request.digest
        || archive.owner != owner.identity
        || archive.operation != operation.identity
    {
        return Err(FailureCode::Binding.into());
    }
    let capture = shape.prepare(&archive.prior.receiver()?, &archive.arguments)?;
    if capture.receiver_id().key != archive.key {
        return Err(FailureCode::Binding.into());
    }
    let checks = checks(descriptor, owner, Some(callable), phase, clauses);
    let decisions = match call {
        Call::Before { .. } => checks
            .iter()
            .map(|check| capture.before(runtime, check))
            .collect(),
        Call::After {
            final_state,
            completion,
            ..
        } => {
            let completion = match completion {
                HostCompletion::Missing => Completion::Missing,
                HostCompletion::Skipped => Completion::Skipped,
                HostCompletion::Failed => Completion::Failed,
                HostCompletion::Void if matches!(operation.result, ResultShape::Void) => {
                    Completion::Returned(&Value::Null)
                }
                HostCompletion::Returned(result)
                    if !matches!(operation.result, ResultShape::Void) =>
                {
                    Completion::Returned(result)
                }
                _ => return Err(FailureCode::InvalidInput.into()),
            };
            let final_state = if matches!(completion, Completion::Returned(_)) {
                final_state
                    .as_ref()
                    .map(Observation::receiver)
                    .transpose()?
            } else {
                None
            };
            checks
                .iter()
                .map(|check| capture.after(runtime, check, final_state.as_ref(), completion))
                .collect()
        }
        _ => return Err(FailureCode::Binding.into()),
    };
    request.reply(Outcome::Decisions(decisions))
}
