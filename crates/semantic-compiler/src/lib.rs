//! Native compiler operations over Filament Semantic IR.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod frontend;
pub mod inspect;

pub use agent_ix_semantic_ir::{ImportedExports, Suppression};

use agent_ix_semantic_ir::diag::Located;
use agent_ix_semantic_ir::json::{parse_with, Json, JsonError, JsonErrorKind, ReadLimits};
use agent_ix_semantic_ir::{admit_direct, normalize, rules::RuleLimits, Admission};
use ix_trace_rs::implements;

/// Maximum accepted Semantic IR bytes under the default compiler limits.
pub const MAX_IR_BYTES: usize = 16 * 1024 * 1024;

static NULL: Json = Json::Null;

/// The parsed original IR together with its admission findings.
#[derive(Debug)]
pub struct ReadIr {
    bundle: Json,
    admission: Admission,
}

impl ReadIr {
    /// The document as submitted, before materialization or serialization.
    pub fn document(&self) -> &Json {
        self.bundle.get("ir").unwrap_or(&NULL)
    }

    /// Ordered diagnostics from admission.
    pub fn diagnostics(&self) -> &[Located] {
        &self.admission.diagnostics
    }

    /// Reference checks suppressed in the absence of package resolution.
    pub fn suppressions(&self) -> &[Suppression] {
        &self.admission.suppressions
    }

    /// The canonical bytes of an admitted IR document.
    pub fn normalized(&self) -> Option<String> {
        (!self.diagnostics().iter().any(|entry| entry.blocking))
            .then(|| normalize::normalized(&self.bundle))
    }
}

/// Reads and admits a direct IR document with the default compiler limits.
///
/// An error returns the byte offset of invalid UTF-8, bad JSON or the
/// configured limit. A parsed but inadmissible document retains its original
/// schema or semantic diagnostics.
#[implements("FR-050-AC-17", "FR-050-AC-18")]
pub fn read_ir(bytes: &[u8], exports: ImportedExports<'_>) -> Result<ReadIr, JsonError> {
    if bytes.len() > MAX_IR_BYTES {
        return Err(JsonError {
            message: format!("input exceeds maxInputBytes {MAX_IR_BYTES}"),
            offset: MAX_IR_BYTES,
            kind: JsonErrorKind::InputBytes {
                limit: MAX_IR_BYTES,
            },
        });
    }
    let text = std::str::from_utf8(bytes).map_err(|error| JsonError {
        message: "invalid UTF-8".to_owned(),
        offset: error.valid_up_to(),
        kind: JsonErrorKind::Malformed,
    })?;
    let document = parse_with(
        text,
        ReadLimits {
            max_bytes: MAX_IR_BYTES,
            max_depth: Some(128),
        },
    )?;
    let bundle = Json::Object(vec![("ir".to_owned(), document)]);
    let admission = admit_direct(&bundle, RuleLimits::default(), exports);
    Ok(ReadIr { bundle, admission })
}
