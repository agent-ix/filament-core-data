use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use agent_ix_extraction_frontend::write::write_atomic;
use agent_ix_semantic_compiler::frontend::typespec::{lower, Severity, Span};
use agent_ix_semantic_compiler::frontend::{run_spec_bundle, Dialect, LiftOutcome, LiftRequest};
use agent_ix_semantic_compiler::package_document::PackageDocumentError;
use agent_ix_semantic_compiler::package_resolve::{
    resolve_packages, select_profile, ResolveError, ResolvedPackages,
};
use agent_ix_semantic_compiler::{IrLimits, DEFAULT_MAX_DIAGNOSTICS};
use agent_ix_semantic_ir::diag::Located;
use agent_ix_semantic_ir::json::{to_document_string, ReadLimits};
use ix_trace_rs::implements;
use serde_json::{json, Value};

use crate::{read_json_flag, value};

pub(crate) enum CompileArgs {
    SpecBundle(LiftRequest),
    TypeSpec(TypeSpecArgs),
}

pub(crate) struct TypeSpecArgs {
    root: PathBuf,
    module_roots: Vec<PathBuf>,
    search_paths: Vec<PathBuf>,
    profile: Option<String>,
    entrypoint: PathBuf,
    limits: Option<PathBuf>,
    out: PathBuf,
    diagnostics: Option<PathBuf>,
}

#[implements("FR-052-AC-11", "FR-052-AC-18", "FR-052-AC-22")]
pub(crate) fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<CompileArgs, String> {
    let mut dialect = Dialect::default();
    let mut root = None;
    let mut out = None;
    let mut diagnostics = None;
    let mut module_roots = Vec::new();
    let mut search_paths = Vec::new();
    let mut profile = None;
    let mut entrypoint = None;
    let mut limits = None;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--dialect") => {
                dialect = value(&mut args, "--dialect")?
                    .to_string_lossy()
                    .parse::<Dialect>()
                    .map_err(|error| error.to_string())?
            }
            Some("--package") => root = Some(value(&mut args, "--package")?.into()),
            Some("--out") => out = Some(value(&mut args, "--out")?.into()),
            Some("--diagnostics") => diagnostics = Some(value(&mut args, "--diagnostics")?.into()),
            Some("--module") => module_roots.push(value(&mut args, "--module")?.into()),
            Some("--package-path") => search_paths.push(value(&mut args, "--package-path")?.into()),
            Some("--profile") => {
                profile = Some(
                    value(&mut args, "--profile")?
                        .to_string_lossy()
                        .into_owned(),
                )
            }
            Some("--entrypoint") => entrypoint = Some(value(&mut args, "--entrypoint")?.into()),
            Some("--limits") => limits = Some(value(&mut args, "--limits")?.into()),
            _ => return Err(format!("unknown flag: {}", flag.to_string_lossy())),
        }
    }
    let root = root.ok_or("--package is required")?;
    let out = out.ok_or("--out is required")?;
    match dialect {
        Dialect::SpecBundle if module_roots.is_empty() => Err("--module is required".to_owned()),
        Dialect::SpecBundle
            if !search_paths.is_empty()
                || profile.is_some()
                || entrypoint.is_some()
                || limits.is_some() =>
        {
            Err(
                "--package-path, --profile, --entrypoint and --limits require the typespec dialect"
                    .to_owned(),
            )
        }
        Dialect::SpecBundle => Ok(CompileArgs::SpecBundle(LiftRequest {
            bundle_root: root,
            module_roots,
            out,
            diagnostics,
        })),
        Dialect::TypeSpec => Ok(CompileArgs::TypeSpec(TypeSpecArgs {
            root,
            module_roots,
            search_paths,
            profile,
            entrypoint: entrypoint.unwrap_or_else(|| "main.tsp".into()),
            limits,
            out,
            diagnostics,
        })),
    }
}

pub(crate) fn run(arguments: CompileArgs) -> Result<u8, (u8, String)> {
    match arguments {
        CompileArgs::SpecBundle(request) => Ok(run_bundle(&request)),
        CompileArgs::TypeSpec(request) => run_typespec(request),
    }
}

#[implements("FR-052-AC-18")]
fn run_bundle(request: &LiftRequest) -> u8 {
    let outcome = run_spec_bundle(request);
    for diagnostic in outcome.diagnostics() {
        eprintln!("{diagnostic}");
    }
    match outcome {
        LiftOutcome::Refused(_) => 2,
        LiftOutcome::Blocked { .. } => 1,
        LiftOutcome::Written { .. } => 0,
    }
}

fn input_limits(path: Option<&Path>) -> Result<(IrLimits, usize), (u8, String)> {
    let mut defaults = IrLimits::default();
    let mut max_diagnostics = DEFAULT_MAX_DIAGNOSTICS;
    let Some(path) = path else {
        return Ok((defaults, max_diagnostics));
    };
    let supplied = read_json_flag(path, "--limits")?;
    let supplied = supplied
        .as_object()
        .ok_or_else(|| (2, "--limits must be a JSON object".to_owned()))?;
    for (key, value) in supplied {
        let limit = value
            .as_u64()
            .and_then(|limit| usize::try_from(limit).ok())
            .filter(|limit| *limit > 0)
            .ok_or_else(|| (2, format!("--limits {key} must be a positive integer")))?;
        match key.as_str() {
            "maxInputBytes" => defaults.max_input_bytes = limit,
            "maxDepth" => defaults.max_depth = limit,
            "maxNodes" => defaults.max_nodes = limit,
            "maxCollectionItems" => defaults.max_collection_items = limit,
            "maxDiagnostics" => max_diagnostics = limit,
            _ => return Err((2, format!("unrecognized --limits key {key}"))),
        }
    }
    Ok((defaults, max_diagnostics))
}

#[implements("FR-052-AC-2", "FR-052-AC-3", "FR-052-AC-6")]
fn run_typespec(request: TypeSpecArgs) -> Result<u8, (u8, String)> {
    let (limits, max_diagnostics) = input_limits(request.limits.as_deref())?;
    let json_limits = ReadLimits {
        max_bytes: limits.max_input_bytes,
        max_depth: Some(limits.max_depth),
    };
    let graph = match resolve_packages(
        &request.root,
        &request.search_paths,
        json_limits,
        limits.max_nodes,
    ) {
        Ok(graph) => graph,
        Err(error) => {
            return refused(
                request.diagnostics.as_deref(),
                package_findings(error),
                max_diagnostics,
            )
        }
    };
    let profile = match select_profile(&graph, request.profile.as_deref(), json_limits) {
        Ok(selection) => selection,
        Err(error) => {
            return refused(
                request.diagnostics.as_deref(),
                package_findings(error),
                max_diagnostics,
            )
        }
    };
    let module_roots: Vec<_> = request.module_roots.iter().map(PathBuf::as_path).collect();
    let compiled = match lower::compile_with_modules(
        &graph,
        profile.as_ref(),
        &request.entrypoint,
        limits,
        &module_roots,
    ) {
        Ok(compiled) => compiled,
        Err(error) => {
            return refused(
                request.diagnostics.as_deref(),
                compiler_findings(error, &graph),
                max_diagnostics,
            )
        }
    };
    report(
        request.diagnostics.as_deref(),
        compiled.diagnostics().iter().map(reader_finding).collect(),
        max_diagnostics,
    )?;
    let mut bytes = compiled
        .normalized()
        .ok_or_else(|| (1, "compiler produced no admitted IR".to_owned()))?;
    bytes.push('\n');
    write_output(&request.out, bytes.as_bytes())?;
    Ok(0)
}

#[implements("FR-047-AC-6")]
fn package_findings(error: ResolveError) -> Vec<Value> {
    match error {
        ResolveError::Document { path, source_identity, code, error } => {
            let at = |line, column| Some(json!({
                "sourceIdentity":source_identity, "path":path, "startLine":line, "startColumn":column,
            }));
            match error {
                PackageDocumentError::Invalid(findings) => findings.into_iter().map(|entry| {
                    finding(
                        entry.code,
                        format!("{path}: {}", entry.message),
                        at(entry.position.line, entry.position.column),
                        Vec::new(),
                    )
                }).collect(),
                error => vec![finding(code, format!("{path}: {error:?}"), at(1, 1), Vec::new())],
            }
        }
        ResolveError::Graph { selection, findings } => selection.into_iter().map(|error| finding(error.code(), format!("{error:?}"), None, Vec::new()))
            .chain(findings.into_iter().map(|entry| finding(entry.code, entry.message, Some(json!({
                "sourceIdentity":format!("ix://{}/source/{}", entry.package, entry.source), "path":entry.path,
                "startLine":entry.position.line, "startColumn":entry.position.column,
            })), Vec::new()))).collect(),
        ResolveError::Selection(error) => vec![finding(error.code(), format!("{error:?}"), None, Vec::new())],
        error => vec![finding("agent-ix.compiler.INVALID_MANIFEST", error.to_string(), None, Vec::new())],
    }
}

fn compiler_findings(error: lower::CompileError, graph: &ResolvedPackages) -> Vec<Value> {
    let package = &graph.packages[graph.root].identity;
    let imports = graph
        .packages
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != graph.root)
        .map(|(_, package)| package.identity.as_str())
        .collect::<Vec<_>>();
    let locus = |span: &Span| {
        let owner = if span.root == 0 {
            package.as_str()
        } else {
            imports.get(span.root - 1).copied().unwrap_or(package)
        };
        json!({"sourceIdentity":format!("ix://{owner}/source/typespec"), "path":span.path,
            "startLine":span.start_line, "startColumn":span.start_column,
            "endLine":span.end_line, "endColumn":span.end_column})
    };
    match error {
        lower::CompileError::Identity(entries) => entries
            .into_iter()
            .map(|entry| {
                finding(
                    entry.code,
                    entry.message,
                    Some(locus(&entry.span)),
                    entry.related.iter().map(locus).collect(),
                )
            })
            .collect(),
        lower::CompileError::Lowering(entries) => entries
            .into_iter()
            .map(|entry| {
                finding(
                    entry.code,
                    entry.message,
                    entry.span.as_ref().map(locus),
                    entry.related.iter().map(locus).collect(),
                )
            })
            .collect(),
        lower::CompileError::TypeSpec(entries) => entries
            .into_iter()
            .filter(|entry| entry.severity == Severity::Error)
            .map(|entry| {
                let code = entry
                    .refusal
                    .as_deref()
                    .unwrap_or("agent-ix.compiler.TYPESPEC_COMPILE_ERROR");
                finding(
                    code,
                    format!("{}: {}", entry.code, entry.message),
                    entry.span.as_ref().map(locus),
                    Vec::new(),
                )
            })
            .collect(),
        lower::CompileError::Admission(entries) => entries.iter().map(reader_finding).collect(),
        lower::CompileError::Checker(error) => vec![finding(
            "agent-ix.compiler.TYPESPEC_COMPILE_ERROR",
            error.to_string(),
            None,
            Vec::new(),
        )],
        error => vec![finding(
            "agent-ix.compiler.TYPESPEC_COMPILE_ERROR",
            format!("{error:?}"),
            None,
            Vec::new(),
        )],
    }
}

fn reader_finding(entry: &Located) -> Value {
    let locus = entry
        .locus
        .as_ref()
        .and_then(|locus| serde_json::from_str(&to_document_string(locus)).ok());
    let mut output = finding(entry.code, entry.message.clone(), locus, Vec::new());
    output["severity"] = json!(entry.severity.as_str());
    output["owner"] = json!(entry.owner);
    output["blocking"] = json!(entry.blocking);
    output
}

fn finding(code: &str, message: String, locus: Option<Value>, related: Vec<Value>) -> Value {
    let mut output = json!({"code":code, "severity":"error", "message":message, "blocking":true,
        "owner":"ix://agent-ix/filament-core-data/compiler", "causes":[], "related":related});
    if let Some(locus) = locus {
        output["locus"] = locus;
    }
    output
}

fn refused(
    path: Option<&Path>,
    findings: Vec<Value>,
    max_diagnostics: usize,
) -> Result<u8, (u8, String)> {
    report(path, findings, max_diagnostics)?;
    Ok(1)
}

fn report(
    path: Option<&Path>,
    mut findings: Vec<Value>,
    max_diagnostics: usize,
) -> Result<(), (u8, String)> {
    findings.sort_by(|left, right| diagnostic_key(left).cmp(&diagnostic_key(right)));
    if findings.len() > max_diagnostics {
        let dropped = findings.len() - max_diagnostics;
        findings.truncate(max_diagnostics);
        let mut limit = finding("agent-ix.compiler.DIAGNOSTIC_LIMIT_REACHED",
            format!("diagnostic limit {max_diagnostics} reached; {dropped} further diagnostics were dropped"), None, Vec::new());
        limit["blocking"] = json!(false);
        limit["severity"] = json!("warning");
        findings.push(limit);
    }
    if let Some(path) = path {
        use serde::Serialize;
        let mut bytes = Vec::new();
        let formatter = serde_json::ser::PrettyFormatter::with_indent(b"\t");
        findings
            .serialize(&mut serde_json::Serializer::with_formatter(
                &mut bytes, formatter,
            ))
            .map_err(|error| (1, error.to_string()))?;
        bytes.push(b'\n');
        write_output(path, &bytes)
    } else {
        for item in findings {
            let code = item["code"].as_str().unwrap_or_default();
            let message = item["message"].as_str().unwrap_or_default();
            if let Some(path) = item["locus"]["path"].as_str() {
                eprintln!(
                    "{code} {path}:{}:{} {message}",
                    item["locus"]["startLine"], item["locus"]["startColumn"]
                );
            } else {
                eprintln!("{code} {message}");
            }
        }
        Ok(())
    }
}

fn diagnostic_key(value: &Value) -> (bool, &str, u64, u64, &str, &str) {
    let field = |name| value["locus"][name].as_str().unwrap_or_default();
    let coordinate = |name| value["locus"][name].as_u64().unwrap_or_default();
    (
        value.get("locus").is_none(),
        field("path"),
        coordinate("startLine"),
        coordinate("startColumn"),
        value["code"].as_str().unwrap_or_default(),
        value["message"].as_str().unwrap_or_default(),
    )
}

fn write_output(path: &Path, bytes: &[u8]) -> Result<(), (u8, String)> {
    let failure = |error| (1, format!("{}: {error}", path.display()));
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent).map_err(failure)?;
    }
    write_atomic(path, bytes).map_err(failure)
}
