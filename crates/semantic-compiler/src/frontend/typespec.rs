//! The native compiler's boundary with the pinned official TypeSpec checker.

use agent_ix_semantic_ir::diag::is_relative_wire_path;
use agent_ix_semantic_ir::json::{parse_with, ReadLimits};
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fmt,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    thread,
};

use crate::support::{self, SupportError};

pub mod identity;
pub mod lower;

const PROTOCOL: u8 = 1;
const REQUEST_BYTES: usize = 64 * 1024;
const STDERR_BYTES: usize = 4096;
const MAX_BYTES: usize = 128 * 1024 * 1024;

/// A UTF-16 source span within one of the authorized package roots.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Span {
    /// Index of the package root in the checker request.
    pub root: usize,
    /// Package-relative source filename.
    pub path: String,
    /// One-based start line.
    pub start_line: usize,
    /// One-based UTF-16 start column.
    pub start_column: usize,
    /// One-based end line.
    pub end_line: usize,
    /// One-based UTF-16 end column.
    pub end_column: usize,
}

impl Span {
    fn valid(&self, roots: usize) -> bool {
        self.root < roots
            && is_relative_wire_path(&self.path)
            && self.start_line > 0
            && self.start_column > 0
            && self.end_column > 0
            && (self.end_line, self.end_column) >= (self.start_line, self.start_column)
    }
}

/// A stable, packet-local index of a checked TypeSpec node.
pub type NodeId = usize;

/// A checked decorator argument or authored default.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
pub enum CheckedValue {
    /// A checked type value.
    Type {
        /// Referenced type.
        #[serde(rename = "type")]
        type_ref: NodeId,
    },
    /// A string literal value.
    StringValue {
        /// Checked contents.
        value: String,
    },
    /// An exact numeric literal value.
    NumericValue {
        /// TypeSpec Numeric's decimal spelling.
        text: String,
    },
    /// A boolean literal value.
    BooleanValue {
        /// Checked contents.
        value: bool,
    },
    /// TypeSpec null.
    NullValue {
        /// The null representation.
        value: (),
    },
    /// A reference to an enum member.
    EnumValue {
        /// Referenced member.
        #[serde(rename = "type")]
        type_ref: NodeId,
    },
    /// An ordered array literal.
    ArrayValue {
        /// Checked items in order.
        items: Vec<CheckedValue>,
    },
    /// An ordered object literal.
    ObjectValue {
        /// Checked property names and values in order.
        fields: Vec<(String, CheckedValue)>,
    },
    /// A scalar constructor application.
    ScalarValue {
        /// Referenced scalar.
        #[serde(rename = "type")]
        type_ref: NodeId,
        /// Checked constructor arguments.
        items: Vec<CheckedValue>,
    },
    /// A checker value the transport recorded without a known v1 payload.
    Unsupported {
        /// The raw checker kind.
        #[serde(rename = "checkerKind")]
        checker_kind: String,
    },
}

impl CheckedValue {
    fn valid(&self, nodes: usize) -> bool {
        match self {
            Self::Type { type_ref } | Self::EnumValue { type_ref } => *type_ref < nodes,
            Self::ScalarValue { type_ref, items } => {
                *type_ref < nodes && items.iter().all(|value| value.valid(nodes))
            }
            Self::ArrayValue { items } => items.iter().all(|value| value.valid(nodes)),
            Self::ObjectValue { fields } => fields.iter().all(|(_, value)| value.valid(nodes)),
            _ => true,
        }
    }
}

/// An argument with its original source location.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Argument {
    /// The checker-evaluated argument.
    pub value: CheckedValue,
    /// Authored span, when TypeSpec has one.
    pub span: Option<Span>,
}

/// An application recorded by the official checker.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decorator {
    /// Checked decorator name, including its leading `@`, when declared.
    pub name: Option<String>,
    /// Checked namespace, when available.
    pub namespace: Option<String>,
    /// Authored application span.
    pub span: Option<Span>,
    /// Arguments in declaration order.
    pub arguments: Vec<Argument>,
}

/// An indexer as resolved by TypeSpec.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Indexer {
    /// Type of an indexer key.
    pub key: NodeId,
    /// Type of an indexer value.
    pub value: NodeId,
}

/// A node in the official TypeSpec checker graph.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// The stable index of this node in the packet.
    pub id: NodeId,
    /// Name, including otherwise unusable spellings, when TypeSpec supplies one.
    pub name: Option<String>,
    /// Checked declaration namespace.
    pub namespace: Option<String>,
    /// Raw TypeSpec checker kind.
    pub kind: String,
    /// Whether the checker assigns the node to its standard namespace.
    pub standard: bool,
    /// Authored name span when the checker has one.
    pub span: Option<Span>,
    /// Checked documentation.
    pub documentation: Option<String>,
    /// Ordered decorator applications as recorded by TypeSpec.
    pub decorators: Vec<Decorator>,
    /// Checked members in their TypeSpec order.
    #[serde(default)]
    pub members: Vec<NodeId>,
    /// Checked property, parameter, return or variant type.
    #[serde(rename = "type")]
    pub type_ref: Option<NodeId>,
    /// Base model or scalar, when declared.
    pub base: Option<NodeId>,
    /// A declaration from which this one derives its members or signature.
    pub source: Option<NodeId>,
    /// Presence as checked by TypeSpec.
    pub optional: Option<bool>,
    /// Declared indexer.
    pub indexer: Option<Indexer>,
    /// Declared default value.
    pub default: Option<CheckedValue>,
    /// Checked enum member value.
    pub value: Option<serde_json::Value>,
}

impl Node {
    fn valid(&self, nodes: usize, roots: usize) -> bool {
        self.span.as_ref().is_none_or(|span| span.valid(roots))
            && self
                .members
                .iter()
                .copied()
                .chain(self.type_ref)
                .chain(self.base)
                .chain(self.source)
                .all(|reference| reference < nodes)
            && self
                .indexer
                .as_ref()
                .is_none_or(|indexer| indexer.key < nodes && indexer.value < nodes)
            && self.default.as_ref().is_none_or(|value| value.valid(nodes))
            && self.decorators.iter().all(|decorator| {
                decorator.span.as_ref().is_none_or(|span| span.valid(roots))
                    && decorator.arguments.iter().all(|argument| {
                        argument.span.as_ref().is_none_or(|span| span.valid(roots))
                            && argument.value.valid(nodes)
                    })
            })
    }
}

/// The checker severity in a transport diagnostic.
#[derive(Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// A blocking checker finding.
    Error,
    /// A checker advisory.
    Warning,
}

/// An uninterpreted TypeSpec diagnostic and its optional authored span.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckerDiagnostic {
    /// TypeSpec's diagnostic code.
    pub code: String,
    /// Severity determined by the checker.
    pub severity: Severity,
    /// TypeSpec's diagnostic message.
    pub message: String,
    /// A typed host refusal reported through the checker, if applicable.
    pub refusal: Option<String>,
    /// The authored location supplied by TypeSpec.
    pub span: Option<Span>,
}

/// The validated version 1 checker response.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Packet {
    version: u8,
    /// Checker and host findings.
    pub diagnostics: Vec<CheckerDiagnostic>,
    /// Authored roots, in stable source order.
    pub roots: Vec<NodeId>,
    /// Checked graph, indexed by packet-local IDs.
    pub nodes: Vec<Node>,
}

impl Packet {
    fn validate(&self, roots: usize, node_limit: usize) -> bool {
        if self.version != PROTOCOL || self.nodes.len() > node_limit {
            return false;
        }
        let invalid = self
            .diagnostics
            .iter()
            .any(|finding| finding.severity == Severity::Error);
        if invalid {
            return self.roots.is_empty()
                && self.nodes.is_empty()
                && self
                    .diagnostics
                    .iter()
                    .all(|finding| finding.span.as_ref().is_none_or(|span| span.valid(roots)));
        }
        let mut seen = HashSet::new();
        let valid_roots = self.roots.iter().all(|id| {
            self.nodes
                .get(*id)
                .is_some_and(|node| node.span.is_some() && seen.insert(*id))
        });
        valid_roots
            && self
                .diagnostics
                .iter()
                .all(|finding| finding.span.as_ref().is_none_or(|span| span.valid(roots)))
            && self
                .nodes
                .iter()
                .enumerate()
                .all(|(id, node)| id == node.id && node.valid(self.nodes.len(), roots))
    }
}

/// Bounds shared by the native checker transport.
#[derive(Clone, Copy, Debug)]
pub struct CheckerLimits {
    /// Combined UTF-8 input bytes the checker may read.
    pub max_input_bytes: usize,
    /// Transport bytes the compiler will receive.
    pub max_output_bytes: usize,
    /// Nodes the checker may emit in the packet.
    pub max_nodes: usize,
}

impl Default for CheckerLimits {
    fn default() -> Self {
        Self {
            max_input_bytes: 16 * 1024 * 1024,
            max_output_bytes: 32 * 1024 * 1024,
            max_nodes: 100_000,
        }
    }
}

/// A checked TypeSpec package and its permitted import roots.
#[derive(Debug)]
pub struct CheckerRequest {
    /// Canonical or user-named root package directory.
    pub root: PathBuf,
    /// Ordered directories of packages selected by package resolution.
    pub imports: Vec<PathBuf>,
    /// Root-package-relative entrypoint.
    pub entrypoint: PathBuf,
    /// Transport limits.
    pub limits: CheckerLimits,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WireRequest<'a> {
    version: u8,
    roots: &'a [PathBuf],
    entrypoint: &'a Path,
    max_input_bytes: usize,
    max_output_bytes: usize,
    max_nodes: usize,
}

/// A failure that prevented the official checker from returning an admitted packet.
#[derive(Debug)]
pub enum CheckerError {
    /// A request names invalid roots, paths or limits.
    Request(&'static str),
    /// Node.js or the TypeSpec packages are absent or have the wrong version.
    Support(SupportError),
    /// The operating system could not start or communicate with the checker.
    Process(io::Error),
    /// The checker process refused before returning a packet.
    Refused(String),
    /// Output exceeded the admitted byte or graph bounds.
    OutputLimit,
    /// The response was malformed, unrecognized or internally inconsistent.
    Packet(String),
}

impl fmt::Display for CheckerError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Request(message) => write!(out, "invalid TypeSpec checker request: {message}"),
            Self::Support(error) => write!(out, "cannot run the TypeSpec checker: {error}"),
            Self::Process(error) => write!(out, "cannot run the TypeSpec checker: {error}"),
            Self::Refused(message) => write!(out, "the TypeSpec checker refused: {message}"),
            Self::OutputLimit => write!(out, "the TypeSpec checker exceeded its output limit"),
            Self::Packet(message) => write!(out, "invalid TypeSpec checker response: {message}"),
        }
    }
}

impl std::error::Error for CheckerError {}

/// Runs the official checker and verifies the bounded facts it returns.
///
/// This API does not perform Filament lowering or submit partially checked types.
#[implements("FR-046-AC-17", "FR-046-AC-20")]
pub fn check(request: &CheckerRequest) -> Result<Packet, CheckerError> {
    let limits = request.limits;
    if !(1..=MAX_BYTES).contains(&limits.max_input_bytes)
        || !(1..=MAX_BYTES).contains(&limits.max_output_bytes)
        || !(1..=1_000_000).contains(&limits.max_nodes)
    {
        return Err(CheckerError::Request(
            "one or more limits are outside the checker protocol",
        ));
    }
    let Some(path) = request
        .entrypoint
        .to_str()
        .filter(|path| is_relative_wire_path(path))
    else {
        return Err(CheckerError::Request("entrypoint must be package-relative"));
    };
    let roots: Vec<_> = std::iter::once(&request.root)
        .chain(&request.imports)
        .map(std::fs::canonicalize)
        .collect::<Result<_, _>>()
        .map_err(CheckerError::Process)?;
    let Some(root) = roots.first() else {
        return Err(CheckerError::Request("root package is required"));
    };
    let entrypoint = root.join(path);
    let wire = WireRequest {
        version: PROTOCOL,
        roots: &roots,
        entrypoint: &entrypoint,
        max_input_bytes: limits.max_input_bytes,
        max_output_bytes: limits.max_output_bytes,
        max_nodes: limits.max_nodes,
    };
    let bytes =
        serde_json::to_vec(&wire).map_err(|error| CheckerError::Packet(error.to_string()))?;
    if bytes.len() > REQUEST_BYTES {
        return Err(CheckerError::Request(
            "encoded request exceeds the transport limit",
        ));
    }
    let output = invoke(&bytes, limits.max_output_bytes)?;
    decode_packet(&output, roots.len(), limits)
}

fn invoke(request: &[u8], output_limit: usize) -> Result<Vec<u8>, CheckerError> {
    let mut child = support::typespec("checker.mjs")
        .map_err(CheckerError::Support)?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(CheckerError::Process)?;
    let (Some(mut stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(CheckerError::Packet(
            "checker pipes are not available".to_owned(),
        ));
    };
    thread::scope(|scope| {
        let output = scope.spawn(move || read_bounded(stdout, output_limit));
        let errors = scope.spawn(move || read_bounded(stderr, STDERR_BYTES));
        let input = stdin.write_all(request);
        drop(stdin);
        let status = child.wait().map_err(CheckerError::Process)?;
        let output = output
            .join()
            .map_err(|_| CheckerError::Packet("stdout reader panicked".to_owned()))?
            .map_err(CheckerError::Process)?;
        let errors = errors
            .join()
            .map_err(|_| CheckerError::Packet("stderr reader panicked".to_owned()))?
            .map_err(CheckerError::Process)?;
        if output.len() > output_limit || errors.len() > STDERR_BYTES {
            return Err(CheckerError::OutputLimit);
        }
        if !status.success() {
            let reason = String::from_utf8_lossy(&errors).trim().to_owned();
            return Err(CheckerError::Refused(reason));
        }
        input.map_err(CheckerError::Process)?;
        Ok(output)
    })
}

fn read_bounded(stream: impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    stream.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn decode_packet(
    bytes: &[u8],
    roots: usize,
    limits: CheckerLimits,
) -> Result<Packet, CheckerError> {
    let text =
        std::str::from_utf8(bytes).map_err(|error| CheckerError::Packet(error.to_string()))?;
    parse_with(
        text,
        ReadLimits {
            max_bytes: limits.max_output_bytes,
            max_depth: Some(64),
        },
    )
    .map_err(|error| CheckerError::Packet(error.to_string()))?;
    let packet: Packet = agent_ix_extraction_frontend::json_input::from_str(text)
        .map_err(|error| CheckerError::Packet(error.to_string()))?;
    if !packet.validate(roots, limits.max_nodes) {
        return Err(CheckerError::Packet(
            "checker protocol, bounds, node references or spans are invalid".to_owned(),
        ));
    }
    Ok(packet)
}

fn member_shape<'a>(packet: &'a Packet, field: &Node) -> Option<(&'a Node, bool, bool)> {
    let mut target = packet.nodes.get(field.type_ref?)?;
    let mut nullable = false;
    if target.kind == "Union" && target.name.is_none() {
        let mut nonnull = None;
        for id in &target.members {
            let variant = packet.nodes.get(*id)?;
            let item = packet.nodes.get(variant.type_ref?)?;
            if item.kind == "Intrinsic" && item.name.as_deref() == Some("null") {
                nullable = true;
            } else if nonnull.replace(item).is_some() {
                return None;
            }
        }
        target = nonnull?;
    }
    let collection =
        target.standard && target.kind == "Model" && target.name.as_deref() == Some("Array");
    if collection {
        target = packet.nodes.get(target.indexer.as_ref()?.value)?;
    }
    Some((target, nullable, collection))
}

fn integer_width(node: &Node) -> Option<(i128, i128)> {
    if !node.standard || node.kind != "Scalar" {
        return None;
    }
    let (signed, bits) = match node.name.as_deref()? {
        "int8" => (true, 8),
        "int16" => (true, 16),
        "int32" => (true, 32),
        "int64" => (true, 64),
        "uint8" => (false, 8),
        "uint16" => (false, 16),
        "uint32" => (false, 32),
        "uint64" => (false, 64),
        _ => return None,
    };
    if signed {
        let bound = 1_i128 << (bits - 1);
        Some((-bound, bound - 1))
    } else {
        Some((0, (1_i128 << bits) - 1))
    }
}

fn indexer_kind(key: &Node) -> Option<(&'static str, &'static str)> {
    if !key.standard {
        return None;
    }
    match key.name.as_deref() {
        Some("integer") => Some(("sequence", "items")),
        Some("string") => Some(("map", "values")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[trace("FR-046-AC-20")]
    #[test]
    fn checker_rejects_unrecognized_packets_before_semantic_work() {
        for malformed in [
            r#"{"version":2,"diagnostics":[],"roots":[],"nodes":[]}"#,
            r#"{"version":1,"diagnostics":[],"roots":[4],"nodes":[]}"#,
            r#"{"version":1,"diagnostics":[],"roots":[],"nodes":[],"unexpected":true}"#,
        ] {
            let result = decode_packet(malformed.as_bytes(), 1, CheckerLimits::default());
            assert!(matches!(result, Err(CheckerError::Packet(_))), "{result:?}");
        }
    }
}
