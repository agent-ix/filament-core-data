//! The commands name an absent prerequisite and run without the unneeded ones.

use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ix_trace_rs::trace;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn run(path: &Path, arguments: &[&OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .env("PATH", path)
        .args(arguments)
        .output()
        .expect("compiler started")
}

#[test]
#[trace("FR-190-AC-9", "TC-2598")]
fn a_source_tree_build_needs_node_of_any_major_version() {
    let directory = tempfile::tempdir().unwrap();
    let tools = directory.path().join("bin");
    fs::create_dir(&tools).unwrap();
    let out = directory.path().join("ir.json");
    fs::write(&out, "existing").unwrap();
    let package = repository().join("test/fixtures/compiler/shared/typespec/scalars-and-records");
    let refusal = || {
        let result = run(
            &tools,
            &[
                "compile".as_ref(),
                "--package".as_ref(),
                package.as_os_str(),
                "--entrypoint".as_ref(),
                "types/main.tsp".as_ref(),
                "--out".as_ref(),
                out.as_os_str(),
            ],
        );
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert_eq!(fs::read(&out).unwrap(), b"existing");
        String::from_utf8(result.stderr).unwrap()
    };
    let absent = refusal();
    assert!(
        absent.contains("Node.js 26") && absent.contains("no Node.js"),
        "{absent}"
    );

    let node = tools.join("node");
    fs::write(&node, "#!/bin/sh\necho v22.22.1\n").unwrap();
    fs::set_permissions(&node, fs::Permissions::from_mode(0o755)).unwrap();
    // The stand-in gives no TypeSpec program, so the compile fails after admission.
    let admitted = refusal();
    assert!(!admitted.contains("needs Node.js"), "{admitted}");
}

#[test]
#[trace("FR-190-AC-9", "TC-2598")]
fn a_spec_bundle_compiles_and_generates_without_node_or_python() {
    let directory = tempfile::tempdir().unwrap();
    let tools = directory.path().join("bin");
    fs::create_dir(&tools).unwrap();
    let fixtures = repository().join("crates/extraction-frontend/fixtures");
    let ir = directory.path().join("ir.json");
    let bundle = fixtures.join("lower/constraints");
    let module = fixtures.join("modules/fixture-domain");
    let succeed = |arguments: &[&OsStr]| {
        let result = run(&tools, arguments);
        assert!(result.status.success(), "{arguments:?}: {result:?}");
    };
    succeed(&[
        "compile".as_ref(),
        "--dialect".as_ref(),
        "spec-bundle".as_ref(),
        "--package".as_ref(),
        bundle.as_os_str(),
        "--module".as_ref(),
        module.as_os_str(),
        "--out".as_ref(),
        ir.as_os_str(),
    ]);
    succeed(&["inspect".as_ref(), "--ir".as_ref(), ir.as_os_str()]);
    for target in ["rust", "json-schema"] {
        let out = directory.path().join(target);
        succeed(&[
            "generate".as_ref(),
            "--ir".as_ref(),
            ir.as_os_str(),
            "--target".as_ref(),
            target.as_ref(),
            "--out-root".as_ref(),
            out.as_os_str(),
        ]);
        assert!(fs::read_dir(out).unwrap().next().is_some(), "{target}");
    }
}
