use agent_ix_semantic_compiler::frontend::{run_spec_bundle, Dialect, LiftOutcome, LiftRequest};
use ix_trace_rs::trace;
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn fixture(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../extraction-frontend/fixtures")
        .join(relative)
}

fn modules() -> [PathBuf; 2] {
    [
        fixture("modules/fixture-domain"),
        fixture("modules/fixture-edges"),
    ]
}

fn compile(bundle: &Path, module_roots: &[PathBuf], out: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"));
    command
        .args(["compile", "--dialect", "spec-bundle", "--package"])
        .arg(bundle);
    for root in module_roots {
        command.arg("--module").arg(root);
    }
    command.arg("--out").arg(out);
    command
}

#[trace("FR-045-AC-11", "FR-052-AC-18")]
#[test]
fn native_spec_bundle_matches_extraction_bytes_and_named_sidecar() {
    assert_eq!("typespec".parse(), Ok(Dialect::TypeSpec));
    assert_eq!("spec-bundle".parse(), Ok(Dialect::SpecBundle));
    assert!("json-schema".parse::<Dialect>().is_err());

    let directory = tempfile::tempdir().expect("temporary output");
    let bundle = fixture("snapshot-table");
    let out = directory.path().join("lib.json");
    let expected_ir = fs::read(bundle.join("expected/semantic-ir.json")).expect("golden IR");
    let expected_diagnostics =
        fs::read(bundle.join("expected/diagnostics.json")).expect("golden diagnostics");
    let request = LiftRequest {
        bundle_root: bundle.clone(),
        module_roots: modules().into(),
        out: out.clone(),
        diagnostics: None,
    };
    let LiftOutcome::Written {
        document,
        diagnostics,
        ..
    } = run_spec_bundle(&request)
    else {
        panic!("fixture must lift");
    };
    assert_eq!(document, expected_ir);
    assert_eq!(fs::read(out).expect("written IR"), expected_ir);
    assert_eq!(
        fs::read(directory.path().join("lib.json.diagnostics.json")).expect("default sidecar"),
        expected_diagnostics
    );

    let out = directory.path().join("cli.json");
    let sidecar = directory.path().join("named.json");
    let result = compile(&bundle, &modules(), &out)
        .arg("--diagnostics")
        .arg(&sidecar)
        .output()
        .expect("compile");
    assert_eq!(result.status.code(), Some(0), "{result:?}");
    assert_eq!(fs::read(out).expect("written IR"), expected_ir);
    assert_eq!(
        fs::read(sidecar).expect("named diagnostics"),
        expected_diagnostics
    );
    assert!(!directory.path().join("cli.json.diagnostics.json").exists());
    let lines: Vec<_> = diagnostics.iter().map(ToString::to_string).collect();
    assert_eq!(
        String::from_utf8(result.stderr)
            .expect("UTF-8 diagnostics")
            .lines()
            .collect::<Vec<_>>(),
        lines
    );
}

#[trace("FR-045-AC-11", "FR-052-AC-18")]
#[test]
fn native_spec_bundle_preserves_blocked_and_refused_outcomes() {
    let directory = tempfile::tempdir().expect("temporary output");
    let out = directory.path().join("blocked.json");
    fs::write(&out, b"existing document").expect("pre-existing output");
    let blocked = compile(
        &fixture("negatives/UNRESOLVED_TYPE_TOKEN"),
        &modules(),
        &out,
    )
    .output()
    .expect("compile");
    assert_eq!(blocked.status.code(), Some(1), "{blocked:?}");
    assert_eq!(
        fs::read(&out).expect("unchanged document"),
        b"existing document"
    );
    assert!(directory
        .path()
        .join("blocked.json.diagnostics.json")
        .is_file());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("UNRESOLVED_TYPE_TOKEN"));

    let out = directory.path().join("refused.json");
    let bundle = fixture("snapshot-table");
    let missing = directory.path().join("missing-module-a");
    let other = directory.path().join("missing-module-b");
    for ordered in [[&missing, &other], [&other, &missing]] {
        let roots = [ordered[0].clone(), ordered[1].clone()];
        let refused = compile(&bundle, &roots, &out).output().expect("compile");
        assert_eq!(refused.status.code(), Some(2), "{refused:?}");
        let stderr = String::from_utf8(refused.stderr).expect("UTF-8 diagnostics");
        assert!(
            stderr.contains(
                ordered[0]
                    .file_name()
                    .expect("module name")
                    .to_str()
                    .expect("UTF-8 name")
            ),
            "{stderr}"
        );
        assert!(
            !stderr.contains(
                ordered[1]
                    .file_name()
                    .expect("module name")
                    .to_str()
                    .expect("UTF-8 name")
            ),
            "{stderr}"
        );
    }
    assert!(!out.exists());
    assert!(!directory
        .path()
        .join("refused.json.diagnostics.json")
        .exists());
}

#[trace("FR-045-AC-11", "FR-052-AC-18")]
#[test]
fn native_spec_bundle_rejects_missing_modules_and_other_dialects() {
    let directory = tempfile::tempdir().expect("temporary output");
    let out = directory.path().join("no-output.json");
    let bundle = fixture("snapshot-table");
    let missing = compile(&bundle, &[], &out).output().expect("compile");
    assert_eq!(missing.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&missing.stderr).contains("--module is required"));
    let inapplicable = compile(&bundle, &modules(), &out)
        .args(["--profile", "default"])
        .output()
        .expect("compile");
    assert_eq!(inapplicable.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&inapplicable.stderr).contains("--profile"));

    let unknown = compile(&bundle, &modules(), &out)
        .args(["--dialect", "json-schema"])
        .output()
        .expect("compile");
    assert_eq!(unknown.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&unknown.stderr).contains("unknown dialect"));
    let default = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["compile", "--package"])
        .arg(bundle)
        .arg("--out")
        .arg(&out)
        .output()
        .expect("compile");
    assert_eq!(default.status.code(), Some(1));
    let default_stderr = String::from_utf8_lossy(&default.stderr);
    assert!(default_stderr.contains("INVALID_MANIFEST"));
    assert!(default_stderr.contains("package-manifest.json"));
    assert!(!out.exists());
}
