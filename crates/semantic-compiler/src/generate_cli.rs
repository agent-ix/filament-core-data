use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use agent_ix_semantic_compiler::{
    sysml,
    targets::{generate_with_producer, Producer, Target},
    IrLimits, DEFAULT_MAX_DIAGNOSTICS,
};
use agent_ix_semantic_ir::{diag::Located, json::Json};
use ix_trace_rs::implements;
use serde_json::{json, Value};

use crate::{read_json_flag as flag_document, read_wire_flag, value};

#[path = "generate_output.rs"]
mod generate_output;

mod formatter;
mod python;

pub(crate) struct GenerateArgs {
    ir: PathBuf,
    out_root: PathBuf,
    target: Target,
    profile: Option<PathBuf>,
    limits: Option<PathBuf>,
    manifest: Option<PathBuf>,
    rust_contracts: bool,
    checked_contracts: bool,
    c99_bounds: Option<PathBuf>,
}

#[implements("FR-071-AC-6", "FR-071-AC-7", "FR-160-AC-1")]
pub(crate) fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<GenerateArgs, String> {
    let mut ir = None;
    let mut out_root = None;
    let mut target = Target::TypeScript;
    let mut profile = None;
    let mut limits = None;
    let mut manifest = None;
    let mut rust_contracts = false;
    let mut checked_contracts = false;
    let mut c99_bounds = None;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--ir") => ir = Some(value(&mut args, "--ir")?.into()),
            Some("--out-root") => out_root = Some(value(&mut args, "--out-root")?.into()),
            Some("--profile") => profile = Some(value(&mut args, "--profile")?.into()),
            Some("--limits") => limits = Some(value(&mut args, "--limits")?.into()),
            Some("--manifest") => manifest = Some(value(&mut args, "--manifest")?.into()),
            Some("--rust-contracts") => rust_contracts = true,
            Some("--c99-bounds") => c99_bounds = Some(value(&mut args, "--c99-bounds")?.into()),
            Some("--checked-contracts") => checked_contracts = true,
            Some("--target") => {
                target = value(&mut args, "--target")?
                    .to_string_lossy()
                    .parse::<Target>()
                    .map_err(|error| error.to_string())?;
            }
            _ => return Err(format!("unknown flag: {}", flag.to_string_lossy())),
        }
    }
    if rust_contracts && target != Target::Rust {
        return Err("--rust-contracts requires --target rust".to_owned());
    }
    if c99_bounds.is_some() && target != Target::C99 {
        return Err("--c99-bounds requires --target c99".to_owned());
    }
    if checked_contracts
        && matches!(
            target,
            Target::JsonSchema | Target::SysmlTextual | Target::Java | Target::CSharp | Target::C99
        )
    {
        return Err("--checked-contracts requires a native model target".to_owned());
    }
    Ok(GenerateArgs {
        ir: ir.ok_or("--ir is required")?,
        out_root: out_root.ok_or("--out-root is required")?,
        target,
        profile,
        limits,
        manifest,
        rust_contracts,
        checked_contracts,
        c99_bounds,
    })
}

fn default_profile(target: Target) -> Value {
    let (identity, version, round_trip) = if target == Target::SysmlTextual {
        (
            "ix://agent-ix/filament-core-data/profile/sysml-v2-textual-2.0",
            "2.0.0",
            "one-way",
        )
    } else {
        (
            "ix://agent-ix/filament-core-data/profile/generated-typescript",
            "1.0.0",
            "semantic-lossless",
        )
    };
    json!({"contractVersion":"1.0.0", "identity": identity, "version": version,
        "authority":"semantic-source", "editDirection":"read-only", "roundTrip":round_trip,
        "unknownPolicy":"reject", "allowedOmissions":[], "enrichment":false,
        "materializationLifetime":"durable"})
}

fn generation_request(arguments: &GenerateArgs) -> Result<Json, (u8, String)> {
    let ir = read_wire_flag(&arguments.ir, "--ir")?;
    let profile = arguments
        .profile
        .as_deref()
        .map(|path| flag_document(path, "--profile"))
        .transpose()?
        .unwrap_or_else(|| default_profile(arguments.target));
    let defaults = IrLimits::default();
    let mut limits = json!({"maxInputBytes": defaults.max_input_bytes, "maxDepth": defaults.max_depth,
        "maxNodes": defaults.max_nodes, "maxCollectionItems": defaults.max_collection_items,
        "maxDiagnostics": DEFAULT_MAX_DIAGNOSTICS});
    if let Some(path) = arguments.limits.as_deref() {
        let supplied = flag_document(path, "--limits")?;
        let supplied = supplied
            .as_object()
            .ok_or_else(|| (2, "--limits must be a JSON object".to_owned()))?;
        for (key, value) in supplied {
            limits[key] = value.clone();
        }
    }
    let target = arguments.target.registration().0;
    let mut backend = if arguments.target == Target::SysmlTextual {
        json!({"identity":sysml::IDENTITY, "version":sysml::VERSION, "supportedIrVersions":["2.0.0"],
            "supportedFeatures":["record", "enum", "alias", "scalar"], "options":{}})
    } else if arguments.target == Target::Rust {
        let mut backend = agent_ix_semantic_compiler::rust_serde::backend();
        if arguments.rust_contracts {
            backend["options"][agent_ix_semantic_compiler::rust_serde::CONTRACTS_OPTION] =
                true.into();
        }
        backend
    } else if arguments.target == Target::TypeScript {
        json!({"identity":"ix://agent-ix/filament-core-data/backend/typescript", "version":"0.1.0",
            "supportedIrVersions":["2.0.0"],
            "supportedFeatures":["scalar", "record", "enum", "union", "alias", "sequence",
                "map", "reference", "supertypes", "feature-redefinition", "operation-contract",
                "populations", "recursion", "multiplicity", "nullability", "unknown-policy",
                "constraint", "relationship", "extension", "occurrence", "runtime-validation",
                "identity-metadata"], "options":{}})
    } else if matches!(
        arguments.target,
        Target::JsonSchema | Target::Java | Target::CSharp | Target::C99
    ) || arguments.target.python_profile().is_some()
    {
        let identity = match arguments.target {
            Target::JsonSchema => agent_ix_semantic_compiler::json_schema::IDENTITY.to_owned(),
            Target::Java | Target::CSharp | Target::C99 => {
                format!("ix://agent-ix/filament-core-data/backend/{target}")
            }
            _ => "ix://agent-ix/filament-core-data/backend/python".to_owned(),
        };
        json!({"identity":identity, "version":"0.1.0",
            "supportedIrVersions":["2.0.0"], "supportedFeatures":["scalar", "record", "enum", "union", "alias", "sequence", "map", "reference", "multiplicity", "nullability", "constraint", "unknown-policy", "extension", "identity-metadata"], "options":{}})
    } else {
        json!({"identity":format!("ix://agent-ix/filament-core-data/backend/{target}"), "version":"0.0.0",
            "supportedIrVersions":[], "supportedFeatures":[], "options":{}})
    };
    if let Some(path) = arguments.c99_bounds.as_deref() {
        backend["options"][agent_ix_semantic_compiler::c99::BOUNDS_OPTION] =
            flag_document(path, "--c99-bounds")?;
    }
    if arguments.checked_contracts {
        backend["options"][agent_ix_semantic_compiler::rust_serde::CONTRACTS_OPTION] = true.into();
    }
    let wrapper = json!({"contractVersion":"1.0.0", "profile":profile, "mappings":[], "backend":backend,
        "outputRoot":format!("generated/{target}"), "limits":limits});
    let mut inner = agent_ix_semantic_ir::json::parse(&wrapper.to_string())
        .map_err(|error| (1, error.to_string()))?;
    let Json::Object(members) = &mut inner else {
        unreachable!("generation wrapper must be an object")
    };
    members.push(("ir".to_owned(), ir));
    Ok(inner)
}

fn diagnostic_line(diagnostic: &Located) -> String {
    let location = diagnostic.locus.as_ref().and_then(|locus| {
        let path = locus.get("path").and_then(Json::as_str)?;
        let line = locus.get("startLine").and_then(Json::as_i64)?;
        let column = locus.get("startColumn").and_then(Json::as_i64)?;
        Some(format!("{path}:{line}:{column} "))
    });
    format!(
        "{} {}{}",
        diagnostic.code,
        location.as_deref().unwrap_or_default(),
        diagnostic.message
    )
}

#[implements("FR-142-AC-20")]
fn qualified_python(request: &Json) -> Result<BTreeMap<String, String>, String> {
    const STDOUT_LIMIT: usize = 256 * 1024 * 1024;
    const STDERR_LIMIT: usize = 64 * 1024;
    #[derive(serde::Deserialize)]
    struct Reply {
        files: BTreeMap<String, String>,
    }

    let input = python::protocol_input(request)?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut child = Command::new("poetry")
        .args(["run", "python", "-m", "python_backend.runner.seam"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let (Some(mut stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("producer pipes are unavailable".to_owned());
    };
    let output = thread::scope(|scope| -> Result<Vec<u8>, String> {
        let stdout = scope.spawn(move || read_bounded(stdout, STDOUT_LIMIT));
        let stderr = scope.spawn(move || read_bounded(stderr, STDERR_LIMIT));
        let written = stdin.write_all(input.as_bytes());
        drop(stdin);
        let status = child.wait().map_err(|error| error.to_string())?;
        let stdout = stdout
            .join()
            .map_err(|_| "producer stdout reader panicked")??;
        let stderr = stderr
            .join()
            .map_err(|_| "producer stderr reader panicked")??;
        if !status.success() {
            let reason = String::from_utf8_lossy(&stderr).trim().to_owned();
            return Err(if reason.is_empty() {
                status.to_string()
            } else {
                reason
            });
        }
        written.map_err(|error| error.to_string())?;
        Ok(stdout)
    })?;
    let mut reply = serde_json::from_slice::<Reply>(&output).map_err(|error| error.to_string())?;
    agent_ix_semantic_compiler::targets::bind_structure(request, &mut reply.files)?;
    Ok(reply.files)
}

fn read_bounded(reader: impl Read, limit: usize) -> Result<Vec<u8>, String> {
    let mut output = Vec::new();
    reader
        .take(limit as u64 + 1)
        .read_to_end(&mut output)
        .map_err(|error| error.to_string())?;
    if output.len() > limit {
        Err(format!("producer output exceeded {limit} bytes"))
    } else {
        Ok(output)
    }
}

#[implements("FR-071-AC-3", "FR-071-AC-5", "FR-071-AC-7")]
pub(crate) fn run(arguments: GenerateArgs, stdout: &mut impl Write) -> Result<u8, (u8, String)> {
    let request = generation_request(&arguments)?;
    let mut run_producer = qualified_python;
    let producer = arguments
        .target
        .python_profile()
        .map(|_| &mut run_producer as &mut Producer<'_>);
    let mut generation = generate_with_producer(
        arguments.target,
        &request,
        |text, _path| text.to_owned(),
        producer,
    )
    .map_err(|error| (1, error))?;
    if arguments.target == Target::TypeScript {
        for file in &mut generation.files {
            file.text = formatter::pinned(&file.text, &file.path).map_err(|error| (1, error))?;
        }
    }
    for diagnostic in &generation.diagnostics {
        eprintln!("{}", diagnostic_line(diagnostic));
    }
    let manifest = generation
        .manifest_json()
        .map_err(|error| (1, error.to_string()))?;
    generate_output::write(
        &generation,
        &arguments.out_root,
        &manifest,
        arguments.manifest.as_deref(),
    )?;
    if arguments.manifest.is_none() {
        stdout
            .write_all(manifest.as_bytes())
            .map_err(|error| (1, error.to_string()))?;
    }
    Ok(u8::from(generate_output::blocked(&generation)))
}
