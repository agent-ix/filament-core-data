//! Entry point for the local checked host bridge.

use agent_ix_checked_contracts::host::Installation;
use std::{
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [driver, handoff, approval, descriptor, host_approval] = args.as_slice() else {
        eprintln!("usage: checked-host DRIVER HANDOFF FSL_APPROVAL DESCRIPTOR HOST_APPROVAL");
        return ExitCode::FAILURE;
    };
    let installation = Installation {
        driver: Path::new(driver),
        handoff: Path::new(handoff),
        approval: Path::new(approval),
        descriptor: Path::new(descriptor),
        host_approval: Path::new(host_approval),
    };
    match installation.call(io::stdin().lock()) {
        Ok(report) => match io::stdout().lock().write_all(&report) {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        },
        Err(failure) => {
            eprintln!("{failure}");
            ExitCode::FAILURE
        }
    }
}
