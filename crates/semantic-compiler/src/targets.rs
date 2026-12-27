//! Schema-checked native generation. The seam returns text and a manifest.

use crate::{
    array, c99, embedded_schema, json_schema, read_ir_with_limits, rust_serde, sysml, typescript,
    ImportedExports, IrLimits,
};
use agent_ix_semantic_ir::{
    diag::{child, index, Located, Severity},
    json::{to_document_string, Json, JsonError, JsonErrorKind},
};
use agent_ix_semantic_schema::{COMMON, COMPILER_REQUEST, MAPPING, PROFILE};
use ix_trace_rs::implements;
use jsonschema::{error::ValidationErrorKind, Validator};
use serde::Serialize;
use std::{collections::HashSet, fmt, str::FromStr, sync::OnceLock};

#[doc(hidden)]
pub mod contracts;
mod python;
pub mod typed_export;
pub use python::{bind_kernel_nullability, bind_structure, Producer};

/// Structural values describe a declaration. They never become instance fields.
#[implements("FR-142-AC-20")]
pub(crate) fn structural_members(
    node: &Json,
) -> impl Iterator<Item = (&'static str, &'static str, &Json)> {
    use agent_ix_semantic_ir::vocabulary::Member;
    [
        (Member::Direction, "DIRECTION"),
        (Member::InterfaceType, "INTERFACE_TYPE"),
        (Member::DeclaredType, "DECLARED_TYPE"),
        (Member::Multiplicity, "MULTIPLICITY"),
        (Member::FlowDirection, "FLOW_DIRECTION"),
        (Member::SourceEnd, "SOURCE_END"),
        (Member::TargetEnd, "TARGET_END"),
        (Member::SourceElement, "SOURCE_ELEMENT"),
        (Member::TargetElement, "TARGET_ELEMENT"),
        (Member::FeatureOrder, "FEATURE_ORDER"),
    ]
    .into_iter()
    .filter_map(|(member, name)| {
        let key = member.name();
        node.get(key).map(|value| (key, name, value))
    })
}

const COMPILER: &str = "ix://agent-ix/filament-core-data/compiler";
/// SPDX expression required for original generated package source.
pub const GENERATED_SOURCE_LICENSE: &str = "AGPL-3.0-or-later";

/// One of the published generation targets.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    /// Draft 2020-12 JSON Schema.
    JsonSchema,
    /// A Rust Serde crate.
    Rust,
    /// A TypeScript package.
    TypeScript,
    /// A Python package with Pydantic models.
    PythonPydantic,
    /// A Python package with dataclass models.
    PythonDataclass,
    /// The one-way SysML v2 text projection.
    SysmlTextual,
    /// Java classes read and written by Jackson.
    Java,
    /// C# types.
    CSharp,
    /// Bounded C99 types.
    C99,
}

impl Target {
    /// The generated-target wire spelling and its owning issue.
    pub const fn registration(self) -> (&'static str, &'static str) {
        match self {
            Self::JsonSchema => ("json-schema", "agent-ix/filament-core-data#85"),
            Self::Rust => ("rust", "agent-ix/filament-core-data#21"),
            Self::TypeScript => ("typescript", "agent-ix/filament-core-data#22"),
            Self::PythonPydantic => ("python-pydantic-v2", "agent-ix/filament-core-data#23"),
            Self::PythonDataclass => ("python-dataclass", "agent-ix/filament-core-data#23"),
            Self::SysmlTextual => ("sysml-v2-textual", "agent-ix/filament-core-data#37"),
            Self::Java => ("java", "agent-ix/filament-core-data#PLAT-3027"),
            Self::CSharp => ("csharp", "agent-ix/filament-core-data#PLAT-3027"),
            Self::C99 => ("c99", "agent-ix/filament-core-data#PLAT-3028"),
        }
    }

    /// All recognized target names in published order.
    pub const ALL: [Self; 9] = [
        Self::JsonSchema,
        Self::Rust,
        Self::TypeScript,
        Self::PythonPydantic,
        Self::PythonDataclass,
        Self::SysmlTextual,
        Self::Java,
        Self::CSharp,
        Self::C99,
    ];

    /// Whether this native compiler has a renderer for the selected target.
    pub const fn is_implemented(self) -> bool {
        matches!(
            self,
            Self::JsonSchema
                | Self::Rust
                | Self::SysmlTextual
                | Self::TypeScript
                | Self::PythonPydantic
                | Self::PythonDataclass
                | Self::Java
                | Self::CSharp
                | Self::C99
        )
    }

    /// The qualified external producer profile, for either Python target.
    pub const fn python_profile(self) -> Option<&'static str> {
        match self {
            Self::PythonPydantic => Some("pydantic_v2_basemodel"),
            Self::PythonDataclass => Some("pydantic_v2_dataclass"),
            _ => None,
        }
    }

    fn backend(self) -> String {
        match self {
            Self::JsonSchema => json_schema::IDENTITY.to_owned(),
            Self::Rust => rust_serde::IDENTITY.to_owned(),
            Self::SysmlTextual => sysml::IDENTITY.to_owned(),
            Self::PythonPydantic | Self::PythonDataclass => python::IDENTITY.to_owned(),
            _ => format!(
                "ix://agent-ix/filament-core-data/backend/{}",
                self.registration().0
            ),
        }
    }
}

/// A name outside the published target vocabulary.
#[derive(Debug, Eq, PartialEq)]
pub struct UnknownTarget(String);

impl fmt::Display for UnknownTarget {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<_> = Target::ALL
            .iter()
            .map(|target| target.registration().0)
            .collect();
        write!(
            out,
            "unknown generated target {:?}; the contract declares {}",
            self.0,
            names.join(", ")
        )
    }
}

impl std::error::Error for UnknownTarget {}

impl FromStr for Target {
    type Err = UnknownTarget;

    #[implements("FR-063-AC-1", "FR-063-AC-2")]
    fn from_str(target: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|entry| entry.registration().0 == target)
            .ok_or_else(|| UnknownTarget(target.to_owned()))
    }
}

/// A generation result's state in the output manifest.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// The target emitted all supported files.
    Success,
    /// The target emitted files after admission reported nonblocking findings.
    Lossy,
    /// The request or its IR was refused.
    Invalid,
    /// The target cannot represent the admitted document.
    Unsupported,
    /// The target could not finish evaluation.
    Unavailable,
}

/// One output file and its semantic reconciliation.
pub struct File {
    /// Target-relative path, guaranteed by the seam.
    pub path: String,
    /// Media type of the emitted text.
    pub media_type: &'static str,
    /// The declarations represented by this file.
    pub semantic_identities: Vec<String>,
    /// The final text after the caller's formatter.
    pub text: String,
}

/// The result of running a target; no output has been written.
pub struct Generation {
    backend: String,
    /// The target's state.
    pub state: State,
    /// The files to write on success, empty on every refusal.
    pub files: Vec<File>,
    /// Stable, ordered diagnostics; pointers are retained for API callers.
    pub diagnostics: Vec<Located>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Manifest<'a> {
    contract_version: &'static str,
    backend: &'a str,
    state: State,
    files: Vec<ManifestFile<'a>>,
    diagnostics: Vec<ManifestDiagnostic<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManifestFile<'a> {
    path: &'a str,
    media_type: &'a str,
    semantic_identities: &'a [String],
}

#[derive(Serialize)]
struct ManifestDiagnostic<'a> {
    code: &'a str,
    severity: &'a str,
    message: &'a str,
    owner: &'a str,
    blocking: bool,
    causes: [(); 0],
    related: [(); 0],
    #[serde(skip_serializing_if = "Option::is_none")]
    locus: Option<serde_json::Value>,
}

impl Generation {
    /// Serializes the published output manifest with the compiler's tab indentation.
    #[implements("FR-063-AC-5", "FR-063-AC-23")]
    pub fn manifest_json(&self) -> Result<String, serde_json::Error> {
        let manifest = Manifest {
            contract_version: "1.0.0",
            backend: &self.backend,
            state: self.state,
            files: self
                .files
                .iter()
                .map(|file| ManifestFile {
                    path: &file.path,
                    media_type: file.media_type,
                    semantic_identities: &file.semantic_identities,
                })
                .collect(),
            diagnostics: self
                .diagnostics
                .iter()
                .map(|entry| {
                    let locus = entry
                        .locus
                        .as_ref()
                        .map(|locus| serde_json::from_str(&to_document_string(locus)))
                        .transpose()?;
                    Ok(ManifestDiagnostic {
                        code: entry.code,
                        severity: entry.severity.as_str(),
                        message: &entry.message,
                        owner: &entry.owner,
                        blocking: entry.blocking,
                        causes: [],
                        related: [],
                        locus,
                    })
                })
                .collect::<Result<Vec<_>, serde_json::Error>>()?,
        };
        let mut bytes = Vec::new();
        let mut serializer = serde_json::Serializer::with_formatter(
            &mut bytes,
            serde_json::ser::PrettyFormatter::with_indent(b"\t"),
        );
        manifest.serialize(&mut serializer)?;
        bytes.push(b'\n');
        String::from_utf8(bytes).map_err(|error| {
            serde_json::Error::io(std::io::Error::new(std::io::ErrorKind::InvalidData, error))
        })
    }
}

/// Validates and renders the published request over the selected target.
///
/// The caller supplies the formatter and handles placing files on disk. An
/// error means the embedded schema or request representation could not load.
#[implements("FR-063-AC-3", "FR-063-AC-4", "FR-063-AC-23")]
pub fn generate_target(
    target: Target,
    request: &Json,
    format: impl FnMut(&str, &str) -> String,
) -> Result<Generation, String> {
    generate_with_producer(target, request, format, None)
}

/// Generates after validating the request, using an explicit producer for Python.
///
/// The producer is invoked only after the native schema projection succeeds.
#[implements("FR-050-AC-17", "FR-063-AC-4", "FR-063-AC-10", "FR-142-AC-19")]
pub fn generate_with_producer(
    target: Target,
    request: &Json,
    mut format: impl FnMut(&str, &str) -> String,
    producer: Option<&mut Producer<'_>>,
) -> Result<Generation, String> {
    let mut findings = request_findings(request)?;
    let ir = request.get("ir");
    if let Some(version) = ir.and_then(|node| node.get("contractVersion")) {
        if version.as_str() != Some("2.0.0") {
            let version = version.as_str().map_or_else(
                || to_document_string(version).trim_end().to_owned(),
                str::to_owned,
            );
            findings.push(diagnostic(
                "/ir/contractVersion".to_owned(),
                "agent-ix.compiler.UNKNOWN_CONTRACT_VERSION",
                format!("the IR document declares contract version {version}; this compiler supports 2.0.0"),
            ));
        }
    }
    if !findings.is_empty() {
        return Ok(result(target, State::Invalid, Vec::new(), findings));
    }
    if !target.is_implemented() {
        let (name, owner) = target.registration();
        let finding = diagnostic(
            "".to_owned(),
            "agent-ix.compiler.BACKEND_NOT_IMPLEMENTED",
            format!("the {name} generation backend is not implemented in this repository; it is {owner}"),
        );
        return Ok(result(
            target,
            State::Unavailable,
            Vec::new(),
            vec![finding],
        ));
    }

    let Some(ir) = ir else {
        return Err("a validated compiler request has no IR".to_owned());
    };
    let limits = request.get("limits");
    let defaults = IrLimits::default();
    let limit = |key, default| {
        limits
            .and_then(|node| node.get(key))
            .and_then(Json::as_i64)
            .and_then(|value| usize::try_from(value).ok())
            .unwrap_or(default)
    };
    let limits = IrLimits {
        max_input_bytes: limit("maxInputBytes", defaults.max_input_bytes),
        max_depth: limit("maxDepth", defaults.max_depth),
        max_nodes: limit("maxNodes", defaults.max_nodes),
        max_collection_items: limit("maxCollectionItems", defaults.max_collection_items),
    };
    // The compiler owns refusals for shapes that no target renders. Admit
    // those documents through the shared reader before any target can project.
    let unsupported = unrendered_shape(ir, target);
    let admitted = match read_ir_with_limits(
        to_document_string(ir).as_bytes(),
        ImportedExports::Unknown,
        limits,
    ) {
        Ok(admitted) => admitted,
        Err(error) => return Ok(read_refusal(target, error)),
    };
    if admitted.diagnostics().iter().any(|entry| entry.blocking) {
        return Ok(result(
            target,
            State::Invalid,
            Vec::new(),
            admitted.diagnostics().to_vec(),
        ));
    }
    if let Some(finding) = unsupported {
        return Ok(result(
            target,
            State::Unsupported,
            Vec::new(),
            vec![finding],
        ));
    }

    let mut findings = admitted.diagnostics().to_vec();
    let include_contracts = contracts::enabled(request);
    if target == Target::TypeScript {
        let mut projected = typescript::generate_with_contracts(&admitted, include_contracts);
        for file in &mut projected.files {
            if file.path != contracts::DESCRIPTOR {
                file.text = format(&file.text, &file.path);
            }
        }
        return Ok(result(
            target,
            projected.state,
            projected.files,
            projected.diagnostics,
        ));
    }
    if let Some(profile) = target.python_profile() {
        return python::render(
            target,
            profile,
            admitted.document(),
            findings,
            producer,
            format,
            include_contracts,
        );
    }
    if matches!(target, Target::Java | Target::CSharp) {
        return Ok(generate_typed(
            target,
            ir,
            admitted.document(),
            findings,
            format,
        ));
    }
    if target == Target::C99 {
        let projected = c99::generate(request, admitted.document());
        findings.extend(projected.diagnostics);
        return Ok(result(target, projected.state, projected.files, findings));
    }
    if target == Target::Rust {
        return Ok(generate_rust(
            request,
            admitted.document(),
            findings,
            format,
        ));
    }
    if target == Target::JsonSchema {
        let projected = json_schema::project(admitted.document());
        findings.extend(projected.diagnostics);
        if findings.iter().any(|finding| finding.blocking) {
            return Ok(result(target, State::Unsupported, Vec::new(), findings));
        }
        let files = projected
            .files
            .into_iter()
            .map(|file| {
                let text = format(&file.text, &file.path);
                File {
                    path: file.path,
                    media_type: file.media_type,
                    semantic_identities: file.semantic_identities,
                    text,
                }
            })
            .collect();
        return Ok(result(target, State::Success, files, findings));
    }
    let rendered = sysml::project(admitted.document());
    let Some(mut file) = rendered.file else {
        return Ok(result(
            target,
            State::Unsupported,
            Vec::new(),
            rendered.diagnostics,
        ));
    };
    if file.semantic_identities.is_empty() {
        if let Some(identity) = ir
            .get("package")
            .and_then(|package| package.get("identity"))
            .and_then(Json::as_str)
        {
            file.semantic_identities.push(format!("ix://{identity}"));
        }
    }
    let file = File {
        path: file.path.to_owned(),
        media_type: file.media_type,
        semantic_identities: file.semantic_identities,
        text: format(&file.text, file.path),
    };
    findings.extend(rendered.diagnostics);
    Ok(result(target, State::Success, vec![file], findings))
}

fn read_refusal(target: Target, error: JsonError) -> Generation {
    let code = match error.kind {
        JsonErrorKind::InputBytes { .. } => "agent-ix.compiler.LIMIT_MAX_INPUT_BYTES",
        JsonErrorKind::Depth { .. } => "agent-ix.compiler.LIMIT_MAX_DEPTH",
        JsonErrorKind::Malformed => "agent-ix.compiler.INVALID_REQUEST",
    };
    result(
        target,
        State::Invalid,
        Vec::new(),
        vec![diagnostic("/ir".to_owned(), code, error.to_string())],
    )
}

/// Why a typed export wrote no package.
struct Refusal {
    state: State,
    message: String,
}

#[implements("FR-194-AC-6", "FR-195-AC-5")]
fn typed_package(
    target: Target,
    identity: &str,
    version: &str,
    projected: &[json_schema::JsonSchemaFile],
) -> Result<Vec<typed_export::Source>, Refusal> {
    let refused = |state| move |message| Refusal { state, message };
    let limits = typed_export::runner::Limits::default();
    let documents = typed_export::documents(projected).map_err(refused(State::Unsupported))?;
    if target == Target::CSharp {
        let plan = typed_export::csharp::plan(identity, &documents)
            .map_err(refused(State::Unsupported))?;
        let toolchain =
            typed_export::runner::csharp_toolchain().map_err(refused(State::Unavailable))?;
        typed_export::csharp::write(&plan, version, &toolchain, limits)
            .map_err(refused(State::Invalid))
    } else {
        let plan =
            typed_export::java::plan(identity, &documents).map_err(refused(State::Unsupported))?;
        let toolchain =
            typed_export::runner::java_toolchain().map_err(refused(State::Unavailable))?;
        typed_export::java::write(&plan, version, &toolchain, limits)
            .map_err(refused(State::Invalid))
    }
}

#[implements("FR-194-AC-5", "FR-195-AC-6")]
fn generate_typed(
    target: Target,
    ir: &Json,
    document: &Json,
    mut findings: Vec<Located>,
    mut format: impl FnMut(&str, &str) -> String,
) -> Generation {
    let mut projected = json_schema::project_shapes(document);
    if projected.diagnostics.iter().any(|finding| finding.blocking) {
        findings.extend(projected.diagnostics);
        return result(target, State::Unsupported, Vec::new(), findings);
    }
    let package = ir.get("package");
    let identity = package
        .and_then(|package| package.get("identity"))
        .and_then(Json::as_str)
        .unwrap_or_default();
    let version = package
        .and_then(|package| package.get("version"))
        .and_then(Json::as_str)
        .filter(|version| {
            version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
        })
        .unwrap_or("0.0.0");
    let sources = match typed_package(target, identity, version, &projected.files) {
        Ok(sources) => sources,
        Err(refusal) => {
            let language = if target == Target::CSharp {
                "C#"
            } else {
                "Java"
            };
            findings.push(diagnostic(
                String::new(),
                "agent-ix.compiler.BACKEND_CONTRACT_VIOLATION",
                format!("the {language} export: {}", refusal.message),
            ));
            return result(target, refusal.state, Vec::new(), findings);
        }
    };
    findings.append(&mut projected.diagnostics);
    let package_identity = format!("ix://{identity}");
    let files = sources
        .into_iter()
        .map(|source| {
            let media_type = match source.path.rsplit('.').next() {
                Some("java") => "text/x-java-source",
                Some("cs") => "text/x-csharp",
                Some("json") => "application/json",
                _ => "application/xml",
            };
            let text = format(&source.text, &source.path);
            File {
                path: source.path,
                media_type,
                semantic_identities: vec![source
                    .identity
                    .unwrap_or_else(|| package_identity.clone())],
                text,
            }
        })
        .collect();
    findings.extend(json_schema::advisories(
        document,
        target.registration().0,
        &crate::enforcement::Generated::default(),
    ));
    result(target, State::Success, files, findings)
}

#[implements("FR-056-AC-5", "FR-056-AC-14", "FR-160-AC-1")]
fn generate_rust(
    request: &Json,
    document: &Json,
    mut findings: Vec<Located>,
    mut format: impl FnMut(&str, &str) -> String,
) -> Generation {
    let omissions: Vec<_> = request
        .get("profile")
        .and_then(|profile| profile.get("allowedOmissions"))
        .and_then(Json::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    let include_contracts = request
        .get("backend")
        .and_then(|backend| backend.get("options"))
        .and_then(|options| options.get(rust_serde::CONTRACTS_OPTION))
        .and_then(Json::as_bool)
        .unwrap_or_default();
    let projected =
        rust_serde::project::project_with_contracts(document, &omissions, include_contracts);
    findings.extend(projected.diagnostics);
    let state = if findings.iter().any(|finding| finding.blocking) {
        State::Unsupported
    } else {
        State::Success
    };
    let files = if state == State::Success {
        projected
            .files
            .into_iter()
            .map(|file| {
                let media_type = match file.path.rsplit_once('.').map(|(_, ext)| ext) {
                    Some("rs") => "text/x-rust",
                    Some("toml") => "application/toml",
                    Some("md") => "text/markdown",
                    _ => "text/plain",
                };
                let text = format(&file.text, &file.path);
                File {
                    path: file.path,
                    media_type,
                    semantic_identities: vec![file.identity],
                    text,
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut generated = result(Target::Rust, state, files, findings);
    let maximum = request
        .get("limits")
        .and_then(|limits| limits.get("maxDiagnostics"))
        .and_then(Json::as_i64)
        .and_then(|maximum| usize::try_from(maximum).ok());
    if let Some(maximum) = maximum.filter(|maximum| generated.diagnostics.len() > *maximum) {
        let omitted = generated.diagnostics.len() - maximum;
        generated.diagnostics.truncate(maximum);
        generated.diagnostics.push(Located {
            pointer: String::new(),
            code: "agent-ix.rust-backend.DIAGNOSTIC_LIMIT_REACHED",
            severity: Severity::Warning,
            message: format!("diagnostic limit {maximum} reached; {omitted} further diagnostics were not reported"),
            owner: rust_serde::IDENTITY.to_owned(),
            blocking: false,
            locus: None,
        });
    }
    generated
}

#[implements("FR-063-AC-4")]
fn request_findings(request: &Json) -> Result<Vec<Located>, String> {
    // Keep the published request's required members and envelope constraints. The
    // target reader validates the original IR and supplies its source locations.
    use serde_json::Value;
    static VALIDATOR: OnceLock<Result<Validator, String>> = OnceLock::new();
    let validator = VALIDATOR
        .get_or_init(|| {
            let mut envelope: Value =
                serde_json::from_str(COMPILER_REQUEST).map_err(|error| error.to_string())?;
            envelope["properties"]["ir"] = Value::Bool(true);
            embedded_schema::validator(&envelope.to_string(), &[COMMON, PROFILE, MAPPING])
        })
        .as_ref()
        .map_err(Clone::clone)?;
    let to_value = |value: &Json| {
        agent_ix_extraction_frontend::json_input::from_str(&to_document_string(value))
            .map_err(|error| error.to_string())
    };
    let instance = if let Some(members) = request.as_object() {
        Value::Object(
            members
                .iter()
                .map(|(name, value)| {
                    let value = if name == "ir" {
                        Value::Null
                    } else {
                        to_value(value)?
                    };
                    Ok((name.clone(), value))
                })
                .collect::<Result<_, String>>()?,
        )
    } else {
        to_value(request)?
    };
    let mut findings = Vec::new();
    for error in validator.iter_errors(&instance) {
        let pointer = error.instance_path().to_string();
        let message = error.to_string();
        let pointers = match error.kind() {
            ValidationErrorKind::AdditionalProperties { unexpected } => {
                unexpected.iter().map(|key| child(&pointer, key)).collect()
            }
            ValidationErrorKind::Required { property } => vec![property
                .as_str()
                .map_or(pointer.clone(), |key| child(&pointer, key))],
            _ => vec![pointer],
        };
        for pointer in pointers {
            let display = if pointer.is_empty() {
                "(document root)"
            } else {
                &pointer
            };
            let detail = format!("{display}: {message}");
            findings.push(diagnostic(
                pointer,
                "agent-ix.compiler.INVALID_REQUEST",
                detail,
            ));
        }
    }
    Ok(findings)
}

#[implements(
    "FR-148-AC-8",
    "FR-147-AC-11",
    "FR-142-AC-19",
    "FR-155-AC-15",
    "FR-155-AC-16"
)]
fn unrendered_shape(ir: &Json, target: Target) -> Option<Located> {
    enum Feature {
        Shape(&'static str),
        RationalBounds,
    }
    let tuple_kinds: HashSet<_> = array(ir, "constructs")
        .iter()
        .filter(|node| {
            node.get("construct")
                .and_then(|contract| contract.get("shape"))
                .and_then(Json::as_str)
                == Some("tuple")
        })
        .filter_map(|node| kind_key(node.get("kind")?))
        .collect();
    let subjects = crate::enforcement::Subjects::new(ir);
    array(ir, "types")
        .iter()
        .enumerate()
        .find_map(|(at, definition)| {
            if target != Target::JsonSchema {
                if let Some((extension_at, extension)) = array(definition, "extensions")
                    .iter()
                    .enumerate()
                    .find(|(_, extension)| {
                        extension.get("identity").and_then(Json::as_str)
                            == Some("ix://agent-ix/semantic-core/extension/json-schema-record-validation")
                    })
                {
                    let presence_target = matches!(target, Target::Rust | Target::TypeScript)
                        || target.python_profile().is_some();
                    let unsupported = crate::record_presence::RecordPresence::from_type(definition)
                        .err()
                        .or_else(|| {
                            (!presence_target)
                                .then_some("this backend has no record-presence enforcement".to_owned())
                        });
                    if let Some(reason) = unsupported {
                        let pointer =
                            format!("{}/extensions/{extension_at}", index("/types", at));
                        return Some(diagnostic(
                            pointer,
                            "agent-ix.compiler.UNSUPPORTED_CONSTRUCT_SHAPE",
                            format!(
                                "backend {} cannot enforce required record-level JSON Schema presence clauses for {}: {reason}",
                                target.registration().0,
                                extension.get("identity").and_then(Json::as_str).unwrap_or("undefined")
                            ),
                        ));
                    }
                }
            }
            let kind = definition.get("kind")?;
            let shape = if kind.as_str() == Some("option") {
                Feature::Shape("option")
            } else if kind_key(kind).is_some_and(|key| tuple_kinds.contains(&key)) {
                Feature::Shape("tuple")
            } else if definition.get("scalar").and_then(Json::as_str) == Some("rational")
                && subjects
                    .of(
                        definition
                            .get("identity")
                            .and_then(Json::as_str)
                            .unwrap_or_default(),
                    )
                    .iter()
                    .any(|constraint| {
                    matches!(
                        constraint.get("keyword").and_then(Json::as_str),
                        Some("minNumerator" | "maxNumerator" | "minDenominator" | "maxDenominator")
                    )
                })
            {
                Feature::RationalBounds
            } else {
                return None;
            };
            let backend = target.backend();
            let pointer = index("/types", at);
            let identity = definition
                .get("identity")
                .and_then(Json::as_str)
                .unwrap_or("undefined");
            let message = match shape {
                Feature::Shape(shape) => format!(
                    "backend {backend} renders no {shape} construct; {identity} at {pointer} is one"
                ),
                Feature::RationalBounds => format!(
                    "backend {backend} ({}) cannot preserve the Rational bounds of {identity} at {pointer}",
                    target.registration().0
                ),
            };
            Some(diagnostic(
                pointer,
                "agent-ix.compiler.UNSUPPORTED_CONSTRUCT_SHAPE",
                message,
            ))
        })
}

pub(crate) fn kind_key(kind: &Json) -> Option<(&str, &str)> {
    Some((kind.get("module")?.as_str()?, kind.get("name")?.as_str()?))
}

pub(crate) fn diagnostic(pointer: String, code: &'static str, message: String) -> Located {
    Located {
        pointer,
        code,
        message,
        owner: COMPILER.to_owned(),
        severity: Severity::Error,
        blocking: true,
        locus: None,
    }
}

/// The longest file name component, in bytes, that the common filesystems hold.
const FILE_NAME_LIMIT: usize = 255;

/// A refusal for the first path whose name no filesystem can hold, so a type
/// name too long to be a file name is refused before any file is written.
#[implements("NFR-010-AC-2")]
fn overlong_file_name<'a>(paths: impl IntoIterator<Item = &'a str>) -> Option<Located> {
    let path = paths
        .into_iter()
        .find(|path| path.split('/').any(|part| part.len() > FILE_NAME_LIMIT))?;
    let shown: String = path.chars().take(60).collect();
    Some(diagnostic(
        String::new(),
        "agent-ix.compiler.BACKEND_CONTRACT_VIOLATION",
        format!("a generated file name is longer than {FILE_NAME_LIMIT} bytes: {shown}…"),
    ))
}

#[implements("NFR-010-AC-2")]
fn result(
    target: Target,
    mut state: State,
    mut files: Vec<File>,
    mut diagnostics: Vec<Located>,
) -> Generation {
    if let Some(refusal) = overlong_file_name(files.iter().map(|file| file.path.as_str())) {
        diagnostics.push(refusal);
        state = State::Invalid;
        files.clear();
    }
    fn locus_key(entry: &Located) -> (bool, &str, i64, i64) {
        let Some(locus) = &entry.locus else {
            return (true, "", 0, 0);
        };
        (
            false,
            locus.get("path").and_then(Json::as_str).unwrap_or_default(),
            locus
                .get("startLine")
                .and_then(Json::as_i64)
                .unwrap_or_default(),
            locus
                .get("startColumn")
                .and_then(Json::as_i64)
                .unwrap_or_default(),
        )
    }
    diagnostics.sort_by(|left, right| {
        locus_key(left)
            .cmp(&locus_key(right))
            .then(left.code.cmp(right.code))
            .then(left.message.cmp(&right.message))
    });
    Generation {
        backend: target.backend(),
        state,
        files,
        diagnostics,
    }
}
