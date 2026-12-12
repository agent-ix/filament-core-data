#![forbid(unsafe_code)]

use agent_ix_semantic_compiler::{inspect::inspect_ir, read_ir, ImportedExports, MAX_IR_BYTES};
use agent_ix_semantic_ir::json::JsonErrorKind;
use ix_trace_rs::implements;
use std::env;
use std::ffi::OsString;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "Usage: semantic-compiler inspect --ir <file> [--json]";

struct InspectArgs {
    path: PathBuf,
    json: bool,
}

#[implements("FR-052-AC-11")]
fn args(mut args: impl Iterator<Item = OsString>) -> Result<InspectArgs, String> {
    let command = args.next().unwrap_or_default();
    if command != "inspect" {
        return Err(format!("unknown command: {}", command.to_string_lossy()));
    }
    let mut path = None;
    let mut json = false;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--ir") => {
                path = Some(PathBuf::from(args.next().ok_or("missing value for --ir")?));
            }
            Some("--json") => json = true,
            _ => return Err(format!("unknown flag: {}", flag.to_string_lossy())),
        }
    }
    Ok(InspectArgs {
        path: path.ok_or("--ir is required")?,
        json,
    })
}

fn read_file(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_IR_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[implements("FR-052-AC-9", "FR-052-AC-17")]
fn inspect(options: InspectArgs, output: &mut impl Write) -> Result<u8, (u8, String)> {
    let path = options.path.display();
    let bytes = read_file(&options.path).map_err(|error| (2, format!("--ir {path}: {error}")))?;
    let document = read_ir(&bytes, ImportedExports::Unknown).map_err(|error| {
        let status = if error.kind == JsonErrorKind::Malformed {
            2
        } else {
            1
        };
        (status, format!("--ir {path}: {error}"))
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
    let options = match args(env::args_os().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    match inspect(options, &mut io::stdout().lock()) {
        Ok(status) => ExitCode::from(status),
        Err((status, message)) => {
            eprintln!("{message}");
            ExitCode::from(status)
        }
    }
}
