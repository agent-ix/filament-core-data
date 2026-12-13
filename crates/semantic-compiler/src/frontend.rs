//! Native frontend routes for the compiler's source dialects.

use ix_trace_rs::implements;
use std::{error::Error, fmt, str::FromStr};

pub mod kernel;
pub mod module;
pub mod typespec;

pub use agent_ix_extraction_frontend::{LiftOutcome, LiftRequest};

/// A source dialect admitted by the Semantic IR contract.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Dialect {
    /// TypeSpec declarations.
    #[default]
    TypeSpec,
    /// An authored specification bundle.
    SpecBundle,
}

/// A dialect name outside the closed compiler vocabulary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnknownDialect(String);

impl fmt::Display for UnknownDialect {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "unknown dialect {:?}; expected typespec or spec-bundle",
            self.0
        )
    }
}

impl Error for UnknownDialect {}

impl FromStr for Dialect {
    type Err = UnknownDialect;

    #[implements("FR-045-AC-11")]
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        match name {
            "typespec" => Ok(Self::TypeSpec),
            "spec-bundle" => Ok(Self::SpecBundle),
            _ => Err(UnknownDialect(name.to_owned())),
        }
    }
}

/// Lifts one authored bundle under explicitly named module roots.
///
/// The extraction frontend owns its admission, canonical IR writer and sidecar.
/// Every module root reaches that library in the request's original order.
#[implements("FR-045-AC-11")]
pub fn run_spec_bundle(request: &LiftRequest) -> LiftOutcome {
    agent_ix_extraction_frontend::lift(request)
}
