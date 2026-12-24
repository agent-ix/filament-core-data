//! Declaration checks and native packages of a complete small module.
use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

#[cfg(feature = "module-qualification")]
#[path = "module_package/qualification.rs"]
mod qualification;
#[cfg(feature = "module-qualification")]
#[path = "module_package/release.rs"]
mod release;

fn successful(command: &mut Command) -> Vec<u8> {
    let output = command
        .output()
        .unwrap_or_else(|error| panic!("{command:?}: {error}"));
    assert!(
        output.status.success(),
        "{command:?}\n{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    output.stdout
}

fn tool() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_module-package"));
    command.env("CARGO_NET_OFFLINE", "true");
    command
}

/// Require a refusal by the named check and return its detail.
fn refused(output: Output, check: &str) -> String {
    let report = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(1), "{report}");
    report
        .strip_prefix(&format!("module-package: {check}: "))
        .unwrap_or_else(|| panic!("expected a refusal by {check}: {report}"))
        .to_owned()
}

fn read(path: &Path) -> Value {
    let bytes = fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_slice(&bytes).unwrap()
}

fn write(path: &Path, document: &Value) {
    fs::write(path, document.to_string()).unwrap();
}

/// Copy the fixture module into a directory that does not exist yet.
fn stage(repository: &Path) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/native_module");
    successful(Command::new("cp").arg("-R").arg(fixture).arg(repository));
}

#[trace("TC-2611", "FR-191-AC-1", "FR-191-CON-1")]
#[test]
fn a_module_needs_one_agreeing_sample_for_each_declaration() {
    let root = tempfile::tempdir().unwrap();
    let repository = root.path().join("module");
    stage(&repository);
    let empty = root.path().join("empty");
    fs::create_dir(&empty).unwrap();
    let check = || {
        tool()
            .args(["check", "--repository"])
            .arg(&repository)
            .arg("--module")
            .arg(&repository)
            .env("PATH", &empty)
            .output()
            .unwrap()
    };
    let complete = check();
    assert!(
        complete.status.success(),
        "{}",
        String::from_utf8_lossy(&complete.stderr)
    );
    assert_eq!(
        String::from_utf8(complete.stdout).unwrap(),
        "3 declarations lowered and generated\n"
    );

    let file = repository.join("native/declarations.json");
    let inputs = read(&file);
    let report = "/samples/artifact_types/Report";
    type Case = (&'static str, &'static str, &'static str, fn(&mut Value));
    let cases: [Case; 5] = [
        (
            "/samples/object_types",
            "inventory",
            "object_types part rust has no sample",
            |entries| {
                entries.as_object_mut().unwrap().remove("part");
            },
        ),
        (
            "/samples/object_types",
            "inventory",
            "object_types other rust has a sample and no declaration",
            |entries| entries["other"] = entries["part"].clone(),
        ),
        (report, "sample", "artifact_types Report", |sample| {
            sample["record"] = json!("samples/refused-report.json");
        }),
        (report, "sample", "accepts the refused record", |sample| {
            sample["refused"] = json!(["samples/report.json"]);
        }),
        (
            report,
            "sample",
            "is not a file in the module repository",
            |sample| sample["record"] = json!("../report.json"),
        ),
    ];
    for (pointer, name, reason, change) in cases {
        let mut changed = inputs.clone();
        change(changed.pointer_mut(pointer).unwrap());
        write(&file, &changed);
        let detail = refused(check(), name);
        assert!(detail.contains(reason), "{reason}: {detail}");
    }
}
