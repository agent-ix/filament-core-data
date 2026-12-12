use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use agent_ix_extraction_frontend::write::{stage_output, StagedOutput};
use agent_ix_semantic_compiler::{
    sysml,
    targets::{generate_with_producer, Producer, State, Target},
    IrLimits,
};
use agent_ix_semantic_ir::{
    diag::Located,
    json::{to_document_string, Json},
};
use ix_trace_rs::implements;
use serde_json::{json, Value};

use crate::{read_json_flag as flag_document, read_wire_flag, value};

#[cfg(test)]
mod formatter;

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
    } else if arguments.target == Target::Rust {
        json!({"identity":agent_ix_semantic_compiler::rust_serde::IDENTITY, "version":"0.1.0",
            "supportedIrVersions":["2.0.0"],
            "supportedFeatures":["kind:scalar", "kind:record", "kind:enum", "kind:union", "kind:alias", "kind:sequence", "kind:map", "kind:reference"], "options":{}})
    } else if arguments.target == Target::JsonSchema || arguments.target.python_profile().is_some()
    {
        let identity = if arguments.target == Target::JsonSchema {
            agent_ix_semantic_compiler::json_schema::IDENTITY
        } else {
            "ix://agent-ix/filament-core-data/backend/python"
        };
        json!({"identity":identity, "version":"0.1.0",
            "supportedIrVersions":["2.0.0"], "supportedFeatures":["scalar", "record", "enum", "union", "alias", "sequence", "map", "reference", "multiplicity", "nullability", "constraint", "unknown-policy", "extension", "identity-metadata"], "options":{}})
    } else {
        json!({"identity":format!("ix://agent-ix/filament-core-data/backend/{target}"), "version":"0.0.0",
            "supportedIrVersions":[], "supportedFeatures":[], "options":{}})
    };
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

fn qualified_python(request: &Json) -> Result<BTreeMap<String, String>, String> {
    const STDOUT_LIMIT: usize = 256 * 1024 * 1024;
    const STDERR_LIMIT: usize = 64 * 1024;
    #[derive(serde::Deserialize)]
    struct Reply {
        files: BTreeMap<String, String>,
    }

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
    let request = to_document_string(request);
    let output = thread::scope(|scope| -> Result<Vec<u8>, String> {
        let stdout = scope.spawn(move || read_bounded(stdout, STDOUT_LIMIT));
        let stderr = scope.spawn(move || read_bounded(stderr, STDERR_LIMIT));
        let written = stdin.write_all(request.as_bytes());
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
    serde_json::from_slice::<Reply>(&output)
        .map(|reply| reply.files)
        .map_err(|error| error.to_string())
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
    let generation = generate_with_producer(
        arguments.target,
        &request,
        |text, _path| text.to_owned(),
        producer,
    )
    .map_err(|error| (1, error))?;
    for diagnostic in &generation.diagnostics {
        eprintln!("{}", diagnostic_line(diagnostic));
    }
    let manifest = generation
        .manifest_json()
        .map_err(|error| (1, error.to_string()))?;
    let blocked = generation.state != State::Success
        || generation
            .diagnostics
            .iter()
            .any(|finding| finding.blocking);
    let mut staged = Vec::new();
    if !blocked && !generation.files.is_empty() {
        fs::create_dir_all(&arguments.out_root)
            .map_err(|error| (1, format!("{}: {error}", arguments.out_root.display())))?;
        for file in generation.files {
            let path = output_path(&arguments.out_root, Path::new(&file.path))?;
            staged.push(stage(&path, file.text.as_bytes())?);
        }
    }
    if let Some(path) = &arguments.manifest {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent)
                .map_err(|error| (1, format!("{}: {error}", parent.display())))?;
        }
        staged.push(stage(path, manifest.as_bytes())?);
    }
    for (path, output) in staged {
        output
            .commit()
            .map_err(|error| (1, format!("{}: {error}", path.display())))?;
    }
    if arguments.manifest.is_none() {
        stdout
            .write_all(manifest.as_bytes())
            .map_err(|error| (1, error.to_string()))?;
    }
    Ok(u8::from(blocked))
}

fn stage(path: &Path, bytes: &[u8]) -> Result<(PathBuf, StagedOutput), (u8, String)> {
    stage_output(path, bytes)
        .map(|output| (path.to_owned(), output))
        .map_err(|error| (1, format!("{}: {error}", path.display())))
}
