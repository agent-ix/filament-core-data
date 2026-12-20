//! Opt-in adapter for evaluating generated Rust models through checked FSL.
#![forbid(unsafe_code)]

mod binding;
mod driver;
mod input;
#[doc(hidden)]
pub mod host;

pub use binding::{ApprovedClaim, ApprovedFile, ApprovedPackage, ModelSource, Runtime};
pub use input::{Capture, Completion, NativeValue, Operation, Receiver, ReceiverModel, ValueKind};

/// Source coordinates of a clause in the native model.
pub type SourceSpan = SourceSpanRef<'static>;

#[doc(hidden)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceSpanRef<'a> {
    /// Semantic source document identity.
    pub source: &'a str,
    /// Package-relative source path.
    pub path: &'a str,
    /// Start (line, column).
    pub start: (i64, i64),
    /// End (line, column).
    pub end: (i64, i64),
}

/// Boundary at which an admitted claim is evaluated.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// A current-state invariant.
    Invariant,
    /// An operation precondition.
    Before,
    /// An operation postcondition.
    After,
}

/// Identifies an operation on its declaring model.
pub type Callable = CallableRef<'static>;

#[doc(hidden)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallableRef<'a> {
    /// Full native operation identity.
    pub identity: &'a str,
    /// Operation name on the declaring model.
    pub name: &'a str,
}

/// A check generated from one admitted native clause.
pub type Check = CheckRef<'static>;

#[doc(hidden)]
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckRef<'a> {
    /// Native package identity.
    pub package: &'a str,
    /// Native package version.
    pub version: &'a str,
    /// Reviewed content ID to match before evaluation.
    pub content_id: &'a str,
    /// Full declaring type identity.
    pub owner: &'a str,
    /// Full clause identity.
    pub clause: &'a str,
    /// Original clause location when one was authored.
    #[serde(borrow)]
    pub span: Option<SourceSpanRef<'a>>,
    /// Contract boundary.
    pub phase: Phase,
    /// Declaring operation for operation boundaries.
    #[serde(borrow)]
    pub callable: Option<CallableRef<'a>>,
    /// Whether the clause language is supported by this adapter.
    pub supported: bool,
}

/// Decisive outcome of a selected FSL claim.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// FSL established the claim.
    Holds,
    /// FSL found a violation.
    Violated,
}

/// Why a checked call produced no verdict.
#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureCode {
    /// The approved native content or revision does not match.
    Stale,
    /// The checked artifact or selected claim does not identify the requested contract.
    Binding,
    /// An input shape or clause cannot be evaluated by the qualified route.
    Unsupported,
    /// A required observation, receiver or argument is unavailable.
    MissingInput,
    /// An observation, receiver or argument is inconsistent or mistyped.
    InvalidInput,
    /// The application skipped its call.
    Skipped,
    /// The application reports that the operation failed.
    OperationFailed,
    /// The driver is unavailable.
    Unavailable,
    /// The configured executable does not identify the qualified FSL revision.
    IncompatibleRuntime,
    /// The driver declined the selected check.
    Refused,
    /// The monitor did not finish evaluation.
    Incomplete,
    /// The monitor produced an indeterminate result.
    Indeterminate,
    /// The driver stopped or failed.
    Evaluation,
    /// The response was malformed or inconsistent.
    InvalidResponse,
}

/// Reason and optional FSL cause without a decisive verdict.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error, serde::Serialize)]
#[error("{code:?}")]
pub struct Failure {
    /// Stable classification for application decisions.
    pub code: FailureCode,
    /// FSL cause code and kind, when present.
    pub cause: Option<(String, String)>,
}

impl From<FailureCode> for Failure {
    fn from(code: FailureCode) -> Self {
        Self { code, cause: None }
    }
}

/// Report from an attempted check with its native diagnostic identity.
pub type Decision = DecisionRef<'static>;

#[doc(hidden)]
#[derive(Debug, serde::Serialize)]
pub struct DecisionRef<'a> {
    /// The selected native clause, owner, phase and source span.
    pub check: &'a CheckRef<'a>,
    /// The verdict or classified non-verdict.
    pub outcome: Result<Verdict, Failure>,
}
