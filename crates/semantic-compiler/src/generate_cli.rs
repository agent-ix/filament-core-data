use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use agent_ix_extraction_frontend::write::write_atomic;
use agent_ix_semantic_compiler::{
    sysml,
    targets::{generate_target, State, Target},
    IrLimits,
};
use agent_ix_semantic_ir::json::{parse_with, ReadLimits};
use ix_trace_rs::implements;
use serde_json::{json, Value};

use crate::{read_file, value};

pub(crate) struct GenerateArgs {
    ir: PathBuf,
    out_root: PathBuf,
    target: Target,
    profile: Option<PathBuf>,
    limits: Option<PathBuf>,
    manifest: Option<PathBuf>,
}

#[implements("FR-071-AC-6", "FR-071-AC-7")]
pub(crate) fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<GenerateArgs, String> {
    let mut ir = None;
    let mut out_root = None;
    let mut target = Target::TypeScript;
    let mut profile = None;
    let mut limits = None;
    let mut manifest = None;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--ir") => ir = Some(value(&mut args, "--ir")?.into()),
            Some("--out-root") => out_root = Some(value(&mut args, "--out-root")?.into()),
            Some("--profile") => profile = Some(value(&mut args, "--profile")?.into()),
            Some("--limits") => limits = Some(value(&mut args, "--limits")?.into()),
            Some("--manifest") => manifest = Some(value(&mut args, "--manifest")?.into()),
            Some("--target") => {
                target = value(&mut args, "--target")?
                    .to_string_lossy()
                    .parse::<Target>()
                    .map_err(|error| error.to_string())?;
            }
            _ => return Err(format!("unknown flag: {}", flag.to_string_lossy())),
        }
    }
    Ok(GenerateArgs {
        ir: ir.ok_or("--ir is required")?,
        out_root: out_root.ok_or("--out-root is required")?,
        target,
        profile,
        limits,
        manifest,
    })
}

fn flag_document(path: &Path, label: &str) -> Result<Value, (u8, String)> {
    let refusal = |message| (2, format!("{label} {}: {message}", path.display()));
    let bytes = read_file(path).map_err(|error| refusal(error.to_string()))?;
    let text = std::str::from_utf8(&bytes).map_err(|error| refusal(error.to_string()))?;
    let limits = IrLimits::default();
    parse_with(
        text,
        ReadLimits {
            max_bytes: limits.max_input_bytes,
            max_depth: Some(limits.max_depth),
        },
    )
    .map_err(|error| refusal(error.to_string()))?;
    serde_json::from_str(text).map_err(|error| refusal(error.to_string()))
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

fn generation_request(arguments: &GenerateArgs) -> Result<String, (u8, String)> {
    let ir = flag_document(&arguments.ir, "--ir")?;
    let profile = arguments
        .profile
        .as_deref()
        .map(|path| flag_document(path, "--profile"))
        .transpose()?
        .unwrap_or_else(|| default_profile(arguments.target));
    let defaults = IrLimits::default();
    let mut limits = json!({"maxInputBytes": defaults.max_input_bytes, "maxDepth": defaults.max_depth,
        "maxNodes": defaults.max_nodes, "maxCollectionItems": defaults.max_collection_items,
        "maxDiagnostics": 1000});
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
    let backend = if arguments.target == Target::SysmlTextual {
        json!({"identity":sysml::IDENTITY, "version":sysml::VERSION, "supportedIrVersions":["2.0.0"],
            "supportedFeatures":["record", "enum", "alias", "scalar"], "options":{}})
    } else {
        json!({"identity":format!("ix://agent-ix/filament-core-data/backend/{target}"), "version":"0.0.0",
            "supportedIrVersions":[], "supportedFeatures":[], "options":{}})
    };
    Ok(json!({"contractVersion":"1.0.0", "ir":ir, "profile":profile, "mappings":[], "backend":backend,
        "outputRoot":format!("generated/{target}"), "limits":limits}).to_string())
}

fn output_path(root: &Path, relative: &Path) -> Result<PathBuf, (u8, String)> {
    let refusal = || {
        (
            1,
            format!("output path escapes its root: {}", relative.display()),
        )
    };
    let mut parent = root.to_owned();
    let file = relative.file_name().ok_or_else(refusal)?;
    for component in relative.components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(refusal());
        }
    }
    if let Some(relative_parent) = relative.parent() {
        for part in relative_parent.components() {
            parent.push(part);
            match fs::symlink_metadata(&parent) {
                Ok(metadata) if metadata.is_dir() => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    fs::create_dir(&parent)
                        .map_err(|error| (1, format!("{}: {error}", parent.display())))?;
                }
                _ => return Err(refusal()),
            }
        }
    }
    Ok(parent.join(file))
}

#[implements("FR-071-AC-3", "FR-071-AC-5", "FR-071-AC-7")]
pub(crate) fn run(arguments: GenerateArgs, stdout: &mut impl Write) -> Result<u8, (u8, String)> {
    let request = generation_request(&arguments)?;
    let request =
        agent_ix_semantic_ir::json::parse(&request).map_err(|error| (1, error.to_string()))?;
    let generation = generate_target(arguments.target, &request, |text, _path| text.to_owned())
        .map_err(|error| (1, error))?;
    for diagnostic in &generation.diagnostics {
        eprintln!("{} {}", diagnostic.code, diagnostic.message);
    }
    let manifest = generation
        .manifest_json()
        .map_err(|error| (1, error.to_string()))?;
    if let Some(path) = arguments.manifest {
        write_atomic(&path, manifest.as_bytes())
            .map_err(|error| (1, format!("{}: {error}", path.display())))?;
    } else {
        stdout
            .write_all(manifest.as_bytes())
            .map_err(|error| (1, error.to_string()))?;
    }
    if generation.state != State::Success
        || generation
            .diagnostics
            .iter()
            .any(|finding| finding.blocking)
    {
        return Ok(1);
    }
    if !generation.files.is_empty() {
        fs::create_dir_all(&arguments.out_root)
            .map_err(|error| (1, format!("{}: {error}", arguments.out_root.display())))?;
    }
    for file in generation.files {
        let path = output_path(&arguments.out_root, Path::new(file.path))?;
        write_atomic(&path, file.text.as_bytes())
            .map_err(|error| (1, format!("{}: {error}", path.display())))?;
    }
    Ok(0)
}
