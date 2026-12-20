//! Test transport for the canonical Git fetch. All Git operations remain real.

use std::env;
use std::ffi::{OsStr, OsString};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let mut args = env::args_os().skip(1).collect::<Vec<_>>();
    for arg in &mut args {
        if arg == "https://github.com/agent-ix/filament-core-data.git" {
            *arg = env::var_os("FCD_TEST_CANONICAL").expect("canonical fixture repository");
        } else if arg == "protocol.file.allow=never" {
            *arg = OsString::from("protocol.file.allow=always");
        }
    }
    if env::var_os("FCD_TEST_NO_AUTHORITY").is_some()
        && args.iter().any(|arg| arg == OsStr::new("fetch"))
    {
        eprintln!("fixture canonical authority unavailable");
        return ExitCode::FAILURE;
    }
    let result = Command::new(env::var_os("FCD_TEST_REAL_GIT").expect("real Git executable"))
        .args(args)
        .status()
        .expect("invoke real Git");
    ExitCode::from(u8::try_from(result.code().unwrap_or(1)).unwrap_or(1))
}
