//! `export-toolchain fetch|verify`: install or check the pinned generators.

use std::process::ExitCode;

use agent_ix_export_toolchain::{cache_root, fetch, host_platform, verify, Error, Lock, LOCK};

fn run(command: &str) -> Result<(), Error> {
    let lock = Lock::parse(LOCK)?;
    let platform = host_platform()?;
    let root = cache_root()?;
    for artifact in lock.for_platform(platform) {
        let found = if command == "fetch" {
            fetch(artifact, &root)?
        } else {
            verify(artifact, &root)?
        };
        println!(
            "{} {} {}",
            artifact.name,
            artifact.version,
            found.file.display()
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let command = std::env::args().nth(1).unwrap_or_default();
    if command != "fetch" && command != "verify" {
        eprintln!("usage: export-toolchain fetch|verify");
        return ExitCode::from(2);
    }
    match run(&command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
