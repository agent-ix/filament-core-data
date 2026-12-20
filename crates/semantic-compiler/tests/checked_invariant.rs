//! Qualify the optional Rust consumer against a real FSL compiler and evaluator.
use ix_trace_rs::trace;
use std::{env, fs, path::Path, process::Command};

fn run(cmd: &mut Command) -> String {
    let output = cmd.output().unwrap_or_else(|e| panic!("{cmd:?}: {e}"));
    let log = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "{cmd:?}: {log}");
    log
}

#[test]
#[trace(
    "TC-2444",
    "TC-2445",
    "FR-159-AC-1",
    "FR-159-AC-2",
    "FR-159-AC-3",
    "FR-159-AC-4"
)]
fn checked_requirement() {
    let driver =
        fs::canonicalize(env::var_os("FSL").expect("set FSL to the fsl executable")).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/checked_invariant");
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let compiler = env!("CARGO_BIN_EXE_semantic-compiler");
    run(Command::new(compiler)
        .args(["compile", "--dialect", "typespec", "--package"])
        .arg(fixture.join("fixture"))
        .args(["--entrypoint", "types/main.tsp", "--out"])
        .arg(root.join("ir.json"))
        .arg("--diagnostics")
        .arg(root.join("diagnostics.json")));
    let report = run(Command::new(compiler)
        .args(["generate", "--target", "rust", "--ir"])
        .arg(root.join("ir.json"))
        .arg("--out-root")
        .arg(root.join("generated")));
    assert!(
        report.contains("CONSTRUCT_MEMBER_UNENFORCED") && report.contains("/clauses"),
        "{report}"
    );
    let manifest = fs::read_to_string(root.join("generated/Cargo.toml")).unwrap();
    let deps = manifest.split_once("[dependencies]").unwrap().1.trim();
    assert!(
        deps.starts_with("serde = ") && deps.lines().count() == 1,
        "{deps}"
    );
    fs::create_dir(root.join("src")).unwrap();
    for (from, to) in [
        ("Cargo.toml.in", "Cargo.toml"),
        ("Cargo.lock.in", "Cargo.lock"),
        ("consumer.rs", "src/lib.rs"),
        ("adapter.rs", "src/adapter.rs"),
        ("model.fsl", "model.fsl"),
        ("program.fsl", "program.fsl"),
    ] {
        fs::copy(fixture.join(from), root.join(to)).unwrap();
    }
    run(Command::new(env!("CARGO"))
        .current_dir(root)
        .env("FSL", driver)
        .args([
            "test",
            "--lib",
            "--offline",
            "--locked",
            "-j",
            "4",
            "--",
            "--test-threads=4",
        ]));
}
