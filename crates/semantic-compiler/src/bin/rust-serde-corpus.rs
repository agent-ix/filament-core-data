//! Runs the native Rust Serde generator over the declared corpus bases.

#[path = "../generate_output.rs"]
mod generate_output;

use agent_ix_semantic_compiler::{
    package_files::PackageFiles,
    rust_serde,
    targets::{generate_target, Generation, State, Target},
};
use agent_ix_semantic_ir::json::{parse, Json};
use ix_trace_rs::implements;
use serde_json::json;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MAX_INPUT_BYTES: usize = 33_554_432;
const CONSTRUCT_ADVISORY: &str = "agent-ix.compiler.CONSTRUCT_MEMBER_UNENFORCED";
const USAGE: &str = "usage: rust-serde-corpus --bases <directory> --out <directory>";

fn arguments(mut args: impl Iterator<Item = OsString>) -> Option<(PathBuf, PathBuf)> {
    let mut bases = None;
    let mut out = None;
    while let Some(flag) = args.next() {
        match flag.to_str()? {
            "--bases" if bases.is_none() => bases = Some(args.next()?.into()),
            "--out" if out.is_none() => out = Some(args.next()?.into()),
            _ => return None,
        }
    }
    Some((bases?, out?))
}

fn request(case: &Json, base: &str) -> Result<Json, String> {
    let ir = case
        .get("ir")
        .ok_or_else(|| format!("{base}: corpus base has no ir"))?;
    let envelope = json!({
        "contractVersion": "1.0.0",
        "profile": {
            "contractVersion": "1.0.0",
            "identity": "ix://agent-ix/filament-core-data/profile/rust-backend-default",
            "version": "1.0.0",
            "authority": "semantic-source",
            "editDirection": "read-only",
            "roundTrip": "semantic-lossless",
            "unknownPolicy": "reject",
            "allowedOmissions": [],
            "enrichment": false,
            "materializationLifetime": "run"
        },
        "mappings": [],
        "backend": rust_serde::backend(),
        "outputRoot": base,
        "limits": {
            "maxInputBytes": MAX_INPUT_BYTES,
            "maxDepth": 256,
            "maxNodes": 1_000_000,
            "maxCollectionItems": 100_000,
            "maxDiagnostics": 1_000
        },
    });
    let mut request = parse(&envelope.to_string()).map_err(|error| error.to_string())?;
    let Json::Object(members) = &mut request else {
        unreachable!("generation wrapper is an object")
    };
    members.push(("ir".to_owned(), ir.clone()));
    Ok(request)
}

fn io_error(path: &Path, error: impl std::fmt::Display) -> String {
    format!("{}: {error}", path.display())
}

fn install(
    output: &Path,
    base: &str,
    generation: &Generation,
    manifest: &str,
) -> Result<(), String> {
    let root = output.join(base);
    let manifest_path = output.join(format!("{base}.output-manifest.json"));
    if generate_output::blocked(generation) {
        return generate_output::write(generation, &root, manifest, Some(&manifest_path))
            .map_err(|(_, message)| message);
    }

    // Stage the complete replacement before moving any existing crate. The
    // corpus command replaces the directory to remove artifacts from prior runs.
    let scratch = output.join(format!(".{base}.generation"));
    fs::create_dir(&scratch).map_err(|error| io_error(&scratch, error))?;
    let staged_root = scratch.join("crate");
    let staged_manifest = scratch.join("manifest");
    let previous = scratch.join("previous");
    let install = || -> Result<(), String> {
        generate_output::write(generation, &staged_root, manifest, Some(&staged_manifest))
            .map_err(|(_, message)| message)?;
        let backup = match fs::rename(&root, &previous) {
            Ok(()) => true,
            Err(error) if error.kind() == io::ErrorKind::NotFound => false,
            Err(error) => return Err(io_error(&root, error)),
        };
        if let Err(error) = fs::rename(&staged_root, &root) {
            let reason = io_error(&root, error);
            if backup {
                fs::rename(&previous, &root).map_err(|rollback| {
                    format!(
                        "{reason}; previous crate kept at {}: {rollback}",
                        previous.display()
                    )
                })?;
            }
            return Err(reason);
        }
        if let Err(error) = fs::rename(&staged_manifest, &manifest_path) {
            let reason = io_error(&manifest_path, error);
            fs::rename(&root, &staged_root).map_err(|rollback| {
                format!(
                    "{reason}; cannot remove the replacement {}: {rollback}",
                    root.display()
                )
            })?;
            if backup {
                fs::rename(&previous, &root).map_err(|rollback| {
                    format!(
                        "{reason}; previous crate kept at {}: {rollback}",
                        previous.display()
                    )
                })?;
            }
            return Err(reason);
        }
        Ok(())
    };
    let result = install();
    if result.is_ok() || fs::symlink_metadata(&previous).is_err() {
        fs::remove_dir_all(&scratch).map_err(|error| io_error(&scratch, error))?;
    }
    result
}

#[implements("FR-060-AC-1", "FR-060-AC-5", "FR-060-AC-10")]
fn generate(bases: &Path, out: &Path, mut stdout: impl Write) -> Result<(), String> {
    let input = PackageFiles::new(bases, MAX_INPUT_BYTES).map_err(|error| format!("{error:?}"))?;
    let files = input
        .list(Path::new("."))
        .map_err(|error| format!("{error:?}"))?;
    let mut files: Vec<_> = files
        .into_iter()
        .filter(|file| {
            file.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    files.sort_by(|left, right| left.file_name().cmp(&right.file_name()));
    fs::create_dir_all(out).map_err(|error| io_error(out, error))?;
    let total = files.len();
    let mut failures = 0;
    for file in files {
        let base = file
            .file_stem()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("a corpus base file name is not text: {}", file.display()))?;
        let text = input
            .read_text(&file)
            .map_err(|error| format!("{error:?}"))?;
        let case = parse(&text).map_err(|error| format!("{}: {error}", file.display()))?;
        let request = request(&case, base)?;
        let mut generation = generate_target(Target::Rust, &request, |text, _| text.to_owned())?;
        // The direct corpus emitter records backend findings. The general
        // CLI also reports the seam's separate construct enforcement advisory.
        generation
            .diagnostics
            .retain(|finding| finding.blocking || finding.code != CONSTRUCT_ADVISORY);
        let manifest = generation
            .manifest_json()
            .map_err(|error| error.to_string())?;
        install(out, base, &generation, &manifest)?;
        let state = match generation.state {
            State::Success => "success",
            State::Lossy => "lossy",
            State::Invalid => "invalid",
            State::Unsupported => "unsupported",
            State::Unavailable => "unavailable",
        };
        writeln!(
            stdout,
            "{base}: state={state} files={} diagnostics={}",
            generation.files.len(),
            generation.diagnostics.len(),
        )
        .map_err(|error| error.to_string())?;
        for finding in &generation.diagnostics {
            writeln!(
                stdout,
                "  {} {}: {}",
                finding.severity.as_str(),
                finding.code,
                finding.message
            )
            .map_err(|error| error.to_string())?;
        }
        failures += usize::from(generate_output::blocked(&generation));
    }
    if failures > 0 {
        eprintln!("{failures} of the {total} corpus bases carry a blocking diagnostic and emitted no crate");
    }
    Ok(())
}

fn main() -> ExitCode {
    let Some((bases, out)) = arguments(std::env::args_os().skip(1)) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    match generate(&bases, &out, io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
