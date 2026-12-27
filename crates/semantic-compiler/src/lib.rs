//! Native compiler operations over Filament Semantic IR.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod c99;
pub mod compatibility;
mod default_check;
mod embedded_schema;
mod enforcement;
pub mod frontend;
pub mod inspect;
pub mod json_schema;
pub mod module_package;
pub mod package_document;
pub mod package_files;
pub mod package_graph;
pub mod package_resolve;
pub mod package_version;
pub mod projection;
#[cfg(feature = "qa-projection")]
pub mod qa;
mod record_presence;
pub mod release_support;
pub mod rust_serde;
pub mod support;
pub mod sysml;
pub mod targets;

pub mod typescript;

pub use agent_ix_semantic_ir::{ImportedExports, Suppression};

use agent_ix_semantic_ir::diag::{child, index, locus_for, owner_for, Located, Severity};
use agent_ix_semantic_ir::json::{parse_with, Json, JsonError, JsonErrorKind, ReadLimits};
use agent_ix_semantic_ir::{admit_direct, normalize, rules::RuleLimits, Admission};
use ix_trace_rs::implements;

/// Maximum accepted Semantic IR bytes under the default compiler limits.
pub const MAX_IR_BYTES: usize = 16 * 1024 * 1024;

/// Maximum number of reported diagnostics before the truncation warning.
pub const DEFAULT_MAX_DIAGNOSTICS: usize = 1_000;

/// The size limits for admitting one direct Semantic IR document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IrLimits {
    /// The maximum source length in bytes.
    pub max_input_bytes: usize,
    /// The maximum number of enclosing arrays or objects.
    pub max_depth: usize,
    /// The maximum combined number of types, dimensions and units.
    pub max_nodes: usize,
    /// The maximum number of entries in one declaration collection.
    pub max_collection_items: usize,
}

impl Default for IrLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: MAX_IR_BYTES,
            max_depth: 128,
            max_nodes: 100_000,
            max_collection_items: 10_000,
        }
    }
}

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
    read_ir_with_limits(bytes, exports, IrLimits::default())
}

/// Reads and admits direct Semantic IR under caller-selected limits.
#[implements("NFR-020-AC-1", "NFR-020-AC-9", "FR-050-AC-17", "FR-050-AC-18")]
pub fn read_ir_with_limits(
    bytes: &[u8],
    exports: ImportedExports<'_>,
    limits: IrLimits,
) -> Result<ReadIr, JsonError> {
    if bytes.len() > limits.max_input_bytes {
        return Err(JsonError {
            message: format!("input exceeds maxInputBytes {}", limits.max_input_bytes),
            offset: limits.max_input_bytes,
            kind: JsonErrorKind::InputBytes {
                limit: limits.max_input_bytes,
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
            max_bytes: limits.max_input_bytes,
            max_depth: Some(limits.max_depth),
        },
    )
    .map_err(|mut error| {
        if let JsonErrorKind::Depth { limit } = error.kind {
            error.message = format!("input exceeds maxDepth {limit}");
        }
        error
    })?;
    let exceeded = declaration_limit(&document, limits);
    let bundle = Json::Object(vec![("ir".to_owned(), document)]);
    let admission = if let Some((pointer, code, message)) = exceeded {
        Admission {
            diagnostics: vec![Located {
                owner: owner_for(&bundle, &pointer),
                locus: locus_for(&bundle, &pointer),
                pointer,
                code,
                message,
                blocking: true,
                severity: Severity::Error,
            }],
            suppressions: Vec::new(),
        }
    } else {
        admit_direct(&bundle, RuleLimits::default(), exports)
    };
    Ok(ReadIr { bundle, admission })
}

#[implements("NFR-020-AC-1")]
fn declaration_limit(document: &Json, limits: IrLimits) -> Option<(String, &'static str, String)> {
    const COLLECTIONS: &[&str] = &[
        "fields",
        "variants",
        "positions",
        "constraints",
        "relationships",
        "operations",
        "clauses",
        "extensions",
    ];
    let types = array(document, "types");
    let dimensions = array(document, "dimensions");
    let units = array(document, "units");
    if types.len() + dimensions.len() + units.len() > limits.max_nodes {
        return Some((
            "/ir".to_owned(),
            "agent-ix.compiler.LIMIT_MAX_NODES",
            format!(
                "the document declares more nodes than maxNodes {}",
                limits.max_nodes
            ),
        ));
    }
    for (group, declarations, keys) in [
        ("/ir/dimensions", dimensions, &["terms"][..]),
        ("/ir/types", types, COLLECTIONS),
    ] {
        for (position, declaration) in declarations.iter().enumerate() {
            for key in keys {
                let length = array(declaration, key).len();
                if length > limits.max_collection_items {
                    return Some((
                        child(&index(group, position), key),
                        "agent-ix.compiler.LIMIT_MAX_COLLECTION_ITEMS",
                        format!(
                            "the {key} collection has {length} entries, over maxCollectionItems {}",
                            limits.max_collection_items
                        ),
                    ));
                }
            }
        }
    }
    None
}

fn array<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    node.get(key).and_then(Json::as_array).unwrap_or_default()
}
