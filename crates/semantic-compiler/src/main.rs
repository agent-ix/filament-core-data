#![forbid(unsafe_code)]

mod diff_cli;
mod generate_cli;

use agent_ix_semantic_compiler::frontend::{run_spec_bundle, Dialect, LiftOutcome, LiftRequest};
use agent_ix_semantic_compiler::package_resolve::resolve_packages;
use agent_ix_semantic_compiler::{
    inspect::inspect_ir, read_ir, ImportedExports, IrLimits, MAX_IR_BYTES,
};
use agent_ix_semantic_ir::json::{parse_with, JsonErrorKind, ReadLimits};
use ix_trace_rs::implements;
use std::env;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "Usage: semantic-compiler inspect --ir <file> [--json] [--package <dir>]\n       semantic-compiler compile --dialect spec-bundle --package <dir> --module <dir> [--module <dir>]... --out <file> [--diagnostics <file>]\n       semantic-compiler generate --ir <file> --out-root <dir> [--target <target>] [--profile <file>] [--limits <file>] [--manifest <file>]\n       semantic-compiler diff --old <ir> --new <ir> --out <file> [--consumer-policy <file>]... [--consumer-evidence <status>] [--target-result <target>=<disposition>]...";

struct InspectArgs {
    path: PathBuf,
    package: Option<PathBuf>,
    json: bool,
}

enum Command {
    Inspect(InspectArgs),
    Generate(generate_cli::GenerateArgs),
    Diff(diff_cli::DiffArgs),
    Compile {
        dialect: Dialect,
        request: LiftRequest,
    },
}

#[implements("FR-052-AC-11")]
fn args(mut args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let command = args.next().unwrap_or_default();
    match command.to_str() {
        Some("inspect") => inspect_args(args).map(Command::Inspect),
        Some("compile") => compile_args(args),
        Some("generate") => generate_cli::parse_args(args).map(Command::Generate),
        Some("diff") => diff_cli::parse_args(args).map(Command::Diff),
        _ => Err(format!("unknown command: {}", command.to_string_lossy())),
    }
}

fn inspect_args(mut args: impl Iterator<Item = OsString>) -> Result<InspectArgs, String> {
    let mut path = None;
    let mut package = None;
    let mut json = false;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--ir") => path = Some(value(&mut args, "--ir")?.into()),
            Some("--package") => package = Some(value(&mut args, "--package")?.into()),
            Some("--json") => json = true,
            _ => return Err(format!("unknown flag: {}", flag.to_string_lossy())),
        }
    }
    Ok(InspectArgs {
        path: path.ok_or("--ir is required")?,
        package,
        json,
    })
}

#[implements("FR-052-AC-18")]
fn compile_args(mut args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let mut dialect = Dialect::default();
    let mut bundle_root = None;
    let mut out = None;
    let mut diagnostics = None;
    let mut module_roots = Vec::new();
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--dialect") => {
                dialect = value(&mut args, "--dialect")?
                    .to_string_lossy()
                    .parse::<Dialect>()
                    .map_err(|error| error.to_string())?;
            }
            Some("--package") => bundle_root = Some(value(&mut args, "--package")?.into()),
            Some("--out") => out = Some(value(&mut args, "--out")?.into()),
            Some("--diagnostics") => diagnostics = Some(value(&mut args, "--diagnostics")?.into()),
            Some("--module") => module_roots.push(value(&mut args, "--module")?.into()),
            _ => return Err(format!("unknown flag: {}", flag.to_string_lossy())),
        }
    }
    match dialect {
        Dialect::SpecBundle if module_roots.is_empty() => {
            return Err("--module is required".to_owned())
        }
        Dialect::TypeSpec if !module_roots.is_empty() => {
            return Err("--module requires the spec-bundle dialect".to_owned())
        }
        _ => {}
    }
    Ok(Command::Compile {
        dialect,
        request: LiftRequest {
            bundle_root: bundle_root.ok_or("--package is required")?,
            module_roots,
            out: out.ok_or("--out is required")?,
            diagnostics,
        },
    })
}

fn value(args: &mut impl Iterator<Item = OsString>, flag: &str) -> Result<OsString, String> {
    args.next()
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_IR_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn read_json_flag(path: &Path, label: &str) -> Result<serde_json::Value, (u8, String)> {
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

#[implements("FR-052-AC-9", "FR-052-AC-17", "FR-052-AC-19")]
fn inspect(options: InspectArgs, output: &mut impl Write) -> Result<u8, (u8, String)> {
    let path = options.path.display();
    let bytes = read_file(&options.path).map_err(|error| (2, format!("--ir {path}: {error}")))?;
    let limits = IrLimits::default();
    let exports = options
        .package
        .as_deref()
        .map(|root| {
            let limits_json = ReadLimits {
                max_bytes: limits.max_input_bytes,
                max_depth: Some(limits.max_depth),
            };
            resolve_packages(root, &[], limits_json, limits.max_nodes)
                .map(|graph| graph.imported_exports())
                .map_err(|error| (1, format!("--package {}: {error}", root.display())))
        })
        .transpose()?;
    let context = exports
        .as_ref()
        .map_or(ImportedExports::Unknown, ImportedExports::Selected);
    let document = read_ir(&bytes, context).map_err(|error| match error.kind {
        JsonErrorKind::Malformed => (2, format!("--ir {path}: {error}")),
        JsonErrorKind::InputBytes { .. } => (
            1,
            format!("agent-ix.compiler.LIMIT_MAX_INPUT_BYTES: {path}: {error}"),
        ),
        JsonErrorKind::Depth { .. } => (
            1,
            format!("agent-ix.compiler.LIMIT_MAX_DEPTH: {path}: {error}"),
        ),
    })?;
    let inspection = inspect_ir(&document);
    let text = if options.json {
        inspection.json()
    } else {
        inspection.text()
    };
    output
        .write_all(text.as_bytes())
        .map_err(|error| (1, error.to_string()))?;
    Ok(u8::from(
        document.diagnostics().iter().any(|entry| entry.blocking),
    ))
}

#[implements("FR-052-AC-18")]
fn compile(dialect: Dialect, request: &LiftRequest) -> u8 {
    let outcome = match dialect {
        Dialect::TypeSpec => {
            eprintln!("agent-ix.compiler.FRONTEND_NOT_IMPLEMENTED: the native typespec frontend is pending PLAT-17");
            return 1;
        }
        Dialect::SpecBundle => run_spec_bundle(request),
    };
    for diagnostic in outcome.diagnostics() {
        eprintln!("{diagnostic}");
    }
    match outcome {
        LiftOutcome::Refused(_) => 2,
        LiftOutcome::Blocked { .. } => 1,
        LiftOutcome::Written { .. } => 0,
    }
}

fn main() -> ExitCode {
    let command = match args(env::args_os().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match command {
        Command::Inspect(options) => match inspect(options, &mut io::stdout().lock()) {
            Ok(status) => ExitCode::from(status),
            Err((status, message)) => {
                eprintln!("{message}");
                ExitCode::from(status)
            }
        },
        Command::Compile { dialect, request } => ExitCode::from(compile(dialect, &request)),
        Command::Generate(arguments) => {
            command_exit(generate_cli::run(arguments, &mut io::stdout().lock()))
        }
        Command::Diff(arguments) => command_exit(diff_cli::run(arguments)),
    }
}

fn command_exit(result: Result<u8, (u8, String)>) -> ExitCode {
    match result {
        Ok(status) => ExitCode::from(status),
        Err((status, message)) => {
            eprintln!("{message}");
            if status == 2 {
                eprintln!("{USAGE}");
            }
            ExitCode::from(status)
        }
    }
}
