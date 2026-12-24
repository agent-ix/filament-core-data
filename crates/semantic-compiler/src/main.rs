#![forbid(unsafe_code)]

mod compile_cli;
mod corpus_cli;
mod diff_cli;
mod generate_cli;
mod kernel_cli;
mod release_cli;

use agent_ix_semantic_compiler::package_resolve::resolve_packages;
use agent_ix_semantic_compiler::{
    inspect::inspect_ir, read_ir, ImportedExports, IrLimits, MAX_IR_BYTES,
};
use agent_ix_semantic_ir::json::{parse_with, to_document_string, Json, JsonErrorKind, ReadLimits};
use ix_trace_rs::implements;
use std::env;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "Usage: semantic-compiler project --request <file> --out-root <dir>\n       semantic-compiler inspect --ir <file> [--json] [--package <dir>]\n       semantic-compiler compile --package <dir> --out <file> [--entrypoint <file>] [--package-path <dir>]... [--module <dir>]... [--profile <name>] [--limits <file>] [--diagnostics <file>]\n       semantic-compiler compile --dialect spec-bundle --package <dir> --module <dir> [--module <dir>]... --out <file> [--diagnostics <file>]\n       semantic-compiler generate --ir <file> --out-root <dir> [--target <target>] [--profile <file>] [--limits <file>] [--c99-bounds <file>] [--manifest <file>]\n       semantic-compiler diff --old <ir> --new <ir> --out <file> [--consumer-policy <file>]... [--consumer-evidence <status>] [--target-result <target>=<disposition>]... [--require-compatible]";

struct InspectArgs {
    path: PathBuf,
    package: Option<PathBuf>,
    json: bool,
}

enum Command {
    Project(PathBuf, PathBuf),
    Inspect(InspectArgs),
    Generate(generate_cli::GenerateArgs),
    Diff(diff_cli::DiffArgs),
    Compatibility(release_cli::CompatibilityArgs),
    KernelPublication(PathBuf),
    Compile(compile_cli::CompileArgs),
    Conformance(PathBuf),
    ConformanceTypeScript(PathBuf),
    KernelIr(kernel_cli::KernelArgs),
    KernelLosses,
    KernelPythonNullability(PathBuf),
}

#[implements("FR-052-AC-11")]
fn args(mut args: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let command = args.next().unwrap_or_default();
    match command.to_str() {
        Some("project") => {
            let mut request = None;
            let mut root = None;
            while let Some(flag) = args.next() {
                match flag.to_str() {
                    Some("--request") if request.is_none() => {
                        request = Some(value(&mut args, "--request")?.into())
                    }
                    Some("--out-root") if root.is_none() => {
                        root = Some(value(&mut args, "--out-root")?.into())
                    }
                    _ => {
                        return Err(format!(
                            "unknown or repeated projection flag: {}",
                            flag.to_string_lossy()
                        ))
                    }
                }
            }
            Ok(Command::Project(
                request.ok_or("--request is required")?,
                root.ok_or("--out-root is required")?,
            ))
        }
        Some("inspect") => inspect_args(args).map(Command::Inspect),
        Some("compile") => compile_cli::parse_args(args).map(Command::Compile),
        Some("generate") => generate_cli::parse_args(args).map(Command::Generate),
        Some("diff") => diff_cli::parse_args(args).map(Command::Diff),
        Some("compatibility-gate") => release_cli::parse_args(args).map(Command::Compatibility),
        Some("kernel-publication-check") => {
            let path = value(&mut args, "kernel publication record")?;
            if args.next().is_some() {
                return Err("kernel-publication-check takes one record".into());
            }
            Ok(Command::KernelPublication(path.into()))
        }
        Some("kernel-ir") => kernel_cli::parse_args(args).map(Command::KernelIr),
        Some("kernel-losses") if args.next().is_none() => Ok(Command::KernelLosses),
        Some("kernel-python-nullability") => {
            let ir = value(&mut args, "kernel IR file")?;
            if args.next().is_some() {
                return Err("kernel-python-nullability takes one kernel IR file".to_owned());
            }
            Ok(Command::KernelPythonNullability(ir.into()))
        }
        Some("conformance") => {
            let directory = value(&mut args, "conformance input directory")?;
            if args.next().is_some() {
                return Err("conformance takes one materialized input directory".to_owned());
            }
            Ok(Command::Conformance(directory.into()))
        }
        Some("conformance-typescript") => {
            let directory = value(
                &mut args,
                "materialized TypeScript conformance input directory",
            )?;
            if args.next().is_some() {
                return Err(
                    "conformance-typescript takes one materialized input directory".to_owned(),
                );
            }
            Ok(Command::ConformanceTypeScript(directory.into()))
        }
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
    let document = read_wire_flag(path, label)?;
    agent_ix_extraction_frontend::json_input::from_str(&to_document_string(&document))
        .map_err(|error| (2, format!("{label} {}: {error}", path.display())))
}

fn read_wire_flag(path: &Path, label: &str) -> Result<Json, (u8, String)> {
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
    .map_err(|error| refusal(error.to_string()))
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

fn main() -> ExitCode {
    let command = match args(env::args_os().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match command {
        Command::Project(request, root) => {
            let manifest = match read_json_flag(&request, "--request") {
                Ok(input) => agent_ix_semantic_compiler::projection::project(&input, &root),
                Err((_, message)) => {
                    serde_json::json!({"state":"invalid","files":[],"diagnostics":[{"blocking":true,"message":message}]})
                }
            };
            println!("{manifest}");
            ExitCode::from(u8::from(!matches!(
                manifest["state"].as_str(),
                Some("success" | "lossy")
            )))
        }
        Command::Inspect(options) => match inspect(options, &mut io::stdout().lock()) {
            Ok(status) => ExitCode::from(status),
            Err((status, message)) => {
                eprintln!("{message}");
                ExitCode::from(status)
            }
        },
        Command::Compile(arguments) => command_exit(compile_cli::run(arguments)),
        Command::Generate(arguments) => {
            command_exit(generate_cli::run(arguments, &mut io::stdout().lock()))
        }
        Command::Diff(arguments) => command_exit(diff_cli::run(arguments)),
        Command::Compatibility(arguments) => command_exit(release_cli::run(arguments)),
        Command::KernelPublication(path) => {
            command_exit(release_cli::check_publication_record(path))
        }
        Command::Conformance(directory) => {
            command_exit(corpus_cli::run(&directory, &mut io::stdout().lock()))
        }
        Command::ConformanceTypeScript(directory) => command_exit(corpus_cli::run_typescript(
            &directory,
            &mut io::stdout().lock(),
        )),
        Command::KernelIr(arguments) => {
            command_exit(kernel_cli::run(&arguments, &mut io::stdout().lock()))
        }
        Command::KernelLosses => command_exit(kernel_cli::losses(&mut io::stdout().lock())),
        Command::KernelPythonNullability(ir) => command_exit(kernel_cli::python_nullability(
            &ir,
            io::stdin().lock(),
            &mut io::stdout().lock(),
        )),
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

#[cfg(test)]
mod tests {
    use super::read_json_flag;
    use ix_trace_rs::trace;

    #[trace("FR-069-AC-21")]
    #[test]
    fn a_flag_document_reads_negative_zero_as_zero() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("limits.json");
        std::fs::write(&path, r#"{"limit":-0}"#).unwrap();
        let value = read_json_flag(&path, "--limits").unwrap();
        assert_eq!(value["limit"].as_u64(), Some(0));
        assert_eq!(value.to_string(), r#"{"limit":0}"#);
    }
}
