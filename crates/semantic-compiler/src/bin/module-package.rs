//! Pack and verify the native packages of a module release.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

use agent_ix_semantic_compiler::module_package::{self, Refusal, Release};

const USAGE: &str = "\
Usage: module-package check --repository <dir> --module <dir>
       module-package codec --out <dir>
       module-package build --repository <dir> --archive <npm archive> [--registry <npm view JSON>] --codec <wheel> --out <new dir>
       module-package verify --repository <dir> --archive <npm archive> [--registry <npm view JSON>] --codec <wheel> --bundle <dir>";

enum Failure {
    Usage(String),
    Refused(Refusal),
}

impl From<Refusal> for Failure {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

/// Path options by name. Commands take the ones they know.
struct Options(BTreeMap<String, PathBuf>);

impl Options {
    fn parse(mut arguments: impl Iterator<Item = OsString>) -> Result<Self, Failure> {
        let mut options = BTreeMap::new();
        while let Some(flag) = arguments.next() {
            let flag = flag.to_string_lossy().into_owned();
            let value = arguments
                .next()
                .ok_or_else(|| Failure::Usage(format!("{flag} needs a value")))?;
            let path = std::path::absolute(value)
                .map_err(|error| Failure::Usage(format!("{flag}: {error}")))?;
            if options.insert(flag.clone(), path).is_some() {
                return Err(Failure::Usage(format!("{flag} is repeated")));
            }
        }
        Ok(Self(options))
    }

    fn take(&mut self, flag: &str) -> Result<PathBuf, Failure> {
        self.0
            .remove(flag)
            .ok_or_else(|| Failure::Usage(format!("{flag} is required")))
    }

    fn finish(self) -> Result<(), Failure> {
        match self.0.into_keys().next() {
            Some(flag) => Err(Failure::Usage(format!("unknown option {flag}"))),
            None => Ok(()),
        }
    }
}

fn run() -> Result<String, Failure> {
    let mut arguments = env::args_os().skip(1);
    let command = arguments.next().unwrap_or_default();
    let mut options = Options::parse(arguments)?;
    match command.to_str() {
        Some("check") => {
            let repository = options.take("--repository")?;
            let module = options.take("--module")?;
            options.finish()?;
            let count = module_package::check(&repository, &module)?;
            Ok(format!("{count} declarations lowered and generated"))
        }
        Some("codec") => {
            let out = options.take("--out")?;
            options.finish()?;
            let wheel = module_package::codec(&out)?;
            Ok(wheel.display().to_string())
        }
        Some("build") => {
            let out = options.take("--out")?;
            release(options, |release| module_package::build(release, &out))?;
            Ok(out.display().to_string())
        }
        Some("verify") => {
            let bundle = options.take("--bundle")?;
            release(options, |release| module_package::verify(release, &bundle))?;
            Ok(format!("{} is verified", bundle.display()))
        }
        _ => Err(Failure::Usage("unknown command".into())),
    }
}

fn release<T>(
    mut options: Options,
    step: impl FnOnce(&Release<'_>) -> module_package::Result<T>,
) -> Result<T, Failure> {
    let repository = options.take("--repository")?;
    let archive = options.take("--archive")?;
    let codec = options.take("--codec")?;
    let registry = options.0.remove("--registry");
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
