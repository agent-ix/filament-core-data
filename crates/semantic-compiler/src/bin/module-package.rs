//! Pack and verify the native packages of a module release.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use agent_ix_semantic_compiler::module_package::{self, Refusal, Release};
use ix_trace_rs::implements;

const USAGE: &str = "\
Usage: module-package check --repository <dir> --module <dir>
       module-package codec --out <dir>
       module-package build --repository <dir> --archive <npm archive> [--registry <npm view JSON>] --codec <wheel> --out <new dir>
       module-package verify --repository <dir> --archive <npm archive> [--registry <npm view JSON>] --codec <wheel> --bundle <dir>
       module-package inspect-publication --bundle <dir> --manifest-sha256 <hex> --module <owner/name> --release-version <X.Y.Z> --module-commit <sha> --compiler-commit <sha>";

enum Failure {
    Usage(String),
    Refused(Refusal),
}

impl From<Refusal> for Failure {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// Options by name. Commands take the ones they know and parse their values.
struct Options(BTreeMap<String, OsString>);

impl Options {
    #[implements("FR-191-AC-11")]
    fn parse(mut arguments: impl Iterator<Item = OsString>) -> Result<Self, Failure> {
        let mut options = BTreeMap::new();
        while let Some(flag) = arguments.next() {
            let flag = flag.to_string_lossy().into_owned();
            let value = arguments
                .next()
                .ok_or_else(|| Failure::Usage(format!("{flag} needs a value")))?;
            if options.insert(flag.clone(), value).is_some() {
                return Err(Failure::Usage(format!("{flag} is repeated")));
            }
        }
        Ok(Self(options))
    }

    fn take_path(&mut self, flag: &str) -> Result<PathBuf, Failure> {
        let value = self
            .0
            .remove(flag)
            .ok_or_else(|| Failure::Usage(format!("{flag} is required")))?;
        std::path::absolute(value)
            .map_err(|error| Failure::Usage(format!("{flag}: {error}")))
    }

    #[implements("FR-191-AC-11")]
    fn take_text(&mut self, flag: &str) -> Result<String, Failure> {
        self.0
            .remove(flag)
            .ok_or_else(|| Failure::Usage(format!("{flag} is required")))?
            .into_string()
            .map_err(|_| Failure::Usage(format!("{flag} must be valid UTF-8")))
    }

    fn optional_path(&mut self, flag: &str) -> Result<Option<PathBuf>, Failure> {
        self.0
            .remove(flag)
            .map(|value| {
                std::path::absolute(value)
                    .map_err(|error| Failure::Usage(format!("{flag}: {error}")))
            })
            .transpose()
    }

    fn finish(self) -> Result<(), Failure> {
        match self.0.into_keys().next() {
            Some(flag) => Err(Failure::Usage(format!("unknown option {flag}"))),
            None => Ok(()),
        }
    }
}

#[implements("FR-191-AC-11")]
fn run() -> Result<String, Failure> {
    let mut arguments = env::args_os().skip(1);
    let command = arguments.next().unwrap_or_default();
    let mut options = Options::parse(arguments)?;
    match command.to_str() {
        Some("check") => {
            let repository = options.take_path("--repository")?;
            let module = options.take_path("--module")?;
            options.finish()?;
            let count = module_package::check(&repository, &module)?;
            Ok(format!("{count} declarations lowered and generated"))
        }
        Some("codec") => {
            let out = options.take_path("--out")?;
            options.finish()?;
            let wheel = module_package::codec(&out)?;
            Ok(wheel.display().to_string())
        }
        Some("build") => {
            let out = options.take_path("--out")?;
            release(options, |release| module_package::build(release, &out))?;
            Ok(out.display().to_string())
        }
        Some("verify") => {
            let bundle = options.take_path("--bundle")?;
            release(options, |release| module_package::verify(release, &bundle))?;
            Ok(format!("{} is verified", bundle.display()))
        }
        Some("inspect-publication") => {
            let bundle = options.take_path("--bundle")?;
            let manifest_sha256 = options.take_text("--manifest-sha256")?;
            let module = options.take_text("--module")?;
            let release_version = options.take_text("--release-version")?;
            let module_commit = options.take_text("--module-commit")?;
            let compiler_commit = options.take_text("--compiler-commit")?;
            options.finish()?;
            module_package::inspect_publication(
                &bundle,
                &manifest_sha256,
                &module,
                &release_version,
                &module_commit,
                &compiler_commit,
            )?;
            Ok(format!(
                "{} publication metadata is verified; this metadata inspection does not replace full producer verification, and package contents were not installed or executed",
                bundle.display()
            ))
        }
        _ => Err(Failure::Usage("unknown command".into())),
    }
}

fn release<T>(
    mut options: Options,
    step: impl FnOnce(&Release<'_>) -> module_package::Result<T>,
) -> Result<T, Failure> {
    let repository = options.take_path("--repository")?;
    let archive = options.take_path("--archive")?;
    let codec = options.take_path("--codec")?;
    let registry = options.optional_path("--registry")?;
    options.finish()?;
    let release = Release {
        repository: &repository,
        archive: &archive,
        registry: registry.as_deref(),
        codec: &codec,
    };
    Ok(step(&release)?)
}

fn main() -> ExitCode {
    match run() {
        Ok(report) => {
            println!("{report}");
            ExitCode::SUCCESS
        }
        Err(Failure::Refused(refusal)) => {
            eprintln!("module-package: {refusal}");
            ExitCode::FAILURE
        }
        Err(Failure::Usage(message)) => {
            eprintln!("module-package: {message}\n{USAGE}");
            ExitCode::from(2)
        }
    }
}
