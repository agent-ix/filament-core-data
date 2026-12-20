//! Qualifies the emitted companion and reviewed binding through the public CLI.

use ix_trace_rs::trace;
use serde_json::Value;
use std::{env, fs, path::Path, process::Command};

fn run(command: &mut Command) -> String {
    let output = command
        .output()
        .unwrap_or_else(|error| panic!("{command:?}: {error}"));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{command:?}\n{stdout}\n{stderr}");
    format!("{stdout}\n{stderr}")
}

fn compile(package: &Path, root: &Path) {
    let compiler = env!("CARGO_BIN_EXE_semantic-compiler");
    run(Command::new(compiler)
        .args(["compile", "--dialect", "typespec", "--package"])
        .arg(package)
        .args(["--entrypoint", "types/main.tsp", "--out"])
        .arg(root.join("ir.json"))
        .arg("--diagnostics")
        .arg(root.join("diagnostics.json")));
}

fn generation(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"));
    command
        .args(["generate", "--target", "rust", "--rust-contracts", "--ir"])
        .arg(root.join("ir.json"))
        .arg("--out-root")
        .arg(root.join("generated"))
        .arg("--manifest")
        .arg(root.join("manifest.json"));
    command
}

fn write_edit(fixture: &Path, root: &Path, edit: (&str, &str)) {
    fs::create_dir_all(root.join("fixture/types")).unwrap();
    fs::copy(
        fixture.join("fixture/package-manifest.json"),
        root.join("fixture/package-manifest.json"),
    )
    .unwrap();
    let authored = fs::read_to_string(fixture.join("fixture/types/main.tsp")).unwrap();
    assert!(authored.contains(edit.0));
    fs::write(
        root.join("fixture/types/main.tsp"),
        authored.replacen(edit.0, edit.1, 1),
    )
    .unwrap();
}

fn generate_edit(fixture: &Path, root: &Path, edit: (&str, &str), destination: &str) {
    write_edit(fixture, root, edit);
    compile(&root.join("fixture"), root);
    run(&mut generation(root));
    fs::copy(
        root.join("generated/contracts/checked.rs"),
        root.parent().unwrap().join(destination),
    )
    .unwrap();
}

#[test]
#[trace("TC-2446", "TC-2447", "FR-055-AC-5", "FR-160-AC-1", "FR-160-AC-2")]
fn checked_operation_projection_refuses_invalid_rust_names() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/checked_contracts");
    for (edit, code, operation, parameter) in [
        (
            ("probe(n: integer)", "`self`(n: integer)"),
            "UNRENDERABLE_NAME",
            "self",
            None,
        ),
        (
            ("set(flag: boolean)", "Probe(flag: boolean)"),
            "NAME_COLLISION",
            "probe",
            None,
        ),
        (
            ("probe(n: integer)", "probe(`self`: integer)"),
            "UNRENDERABLE_NAME",
            "probe",
            Some("self"),
        ),
        (
            ("probe(n: integer)", "probe(n: integer, N: integer)"),
            "NAME_COLLISION",
            "probe",
            Some("n"),
        ),
    ] {
        let workspace = tempfile::tempdir().unwrap();
        let root = workspace.path();
        write_edit(&fixtures, root, edit);
        compile(&root.join("fixture"), root);
        assert_operation_refusal(root, code, operation, parameter);
    }
}

fn assert_operation_refusal(root: &Path, code: &str, operation: &str, parameter: Option<&str>) {
    let ir: Value = serde_json::from_slice(&fs::read(root.join("ir.json")).unwrap()).unwrap();
    let operation = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["displayName"] == "Workflow")
        .unwrap()["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["name"] == operation)
        .unwrap();
    let member = parameter.map_or(operation, |name| {
        operation["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|node| node["name"] == name)
            .unwrap()
    });
    let output = generation(root).output().unwrap();
    let diagnostics = String::from_utf8(output.stderr).unwrap();
    assert!(!output.status.success(), "{diagnostics}");
    let manifest: Value =
        serde_json::from_slice(&fs::read(root.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["state"], "unsupported", "{diagnostics}");
    assert_eq!(manifest["files"], serde_json::json!([]));
    let code = format!("agent-ix.rust-backend.{code}");
    let diagnostic = manifest["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|diagnostic| diagnostic["code"] == code && diagnostic["blocking"] == true)
        .unwrap_or_else(|| panic!("{diagnostics}"));
    let origin = &member["origin"]["source"];
    assert_eq!(origin["path"], "types/main.tsp");
    assert_eq!(diagnostic["locus"], *origin);
    assert!(!root.join("generated/contracts/checked.rs").exists());
}

#[test]
#[trace("TC-2447", "FR-160-AC-2")]
fn checked_operation_projection_refuses_unrenderable_returns() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/checked_contracts");
    let workspace = tempfile::tempdir().unwrap();
    let root = workspace.path();
    compile(&fixtures.join("fixture"), root);
    let ir_path = root.join("ir.json");
    let mut ir: Value = serde_json::from_slice(&fs::read(&ir_path).unwrap()).unwrap();
    let operation = ir["types"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|node| node["displayName"] == "Workflow")
        .unwrap()["operations"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|operation| operation["name"] == "probe")
        .unwrap();
    operation["returns"]["multiplicity"]["lower"] = 0.into();
    operation["returns"]["multiplicity"]["upper"] = 0.into();
    fs::write(&ir_path, serde_json::to_vec(&ir).unwrap()).unwrap();
    assert_operation_refusal(root, "UNSUPPORTED_MULTIPLICITY", "probe", None);
}

#[test]
#[trace("FR-060-AC-3")]
#[trace(
    "TC-2446",
    "TC-2447",
    "TC-2448",
    "TC-2449",
    "TC-2450",
    "TC-2451",
    "TC-2452",
    "TC-2453",
    "TC-2454",
    "TC-2455",
    "TC-2456",
    "TC-2457",
    "TC-2458",
    "TC-2459",
    "FR-160-AC-1",
    "FR-160-AC-2",
    "FR-160-AC-3",
    "FR-161-AC-1",
    "FR-161-AC-2",
    "FR-161-AC-3",
    "FR-162-AC-1",
    "FR-162-AC-2",
    "FR-162-AC-3",
    "FR-163-AC-1",
    "FR-163-AC-2",
    "FR-163-AC-3",
    "FR-164-AC-1",
    "FR-164-AC-2"
)]
fn checked_contract_companion() {
    let fsl =
        fs::canonicalize(env::var_os("FSL").expect("set FSL to filament-driver 0.3.1")).unwrap();
    let version = run(Command::new(&fsl).arg("--version"));
    assert!(
        version.starts_with("0.3.1\nFSL revision: b6d0ca0266dc885088d79e7fe696602ca6391b8c"),
        "{version}"
    );

    let compiler_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = compiler_dir.join("tests/checked_contracts");
    let work = tempfile::tempdir().unwrap();
    let root = work.path();
    compile(&fixtures.join("fixture"), root);
    let report = run(&mut generation(root));
    run(
        Command::new(Path::new(env!("CARGO")).with_file_name("rustfmt"))
            .args(["--check", "--edition", "2021"])
            .arg(root.join("generated/contracts/checked.rs")),
    );
    assert!(
        report.contains("CONSTRUCT_MEMBER_UNENFORCED") && report.contains("/clauses"),
        "{report}"
    );
    let manifest: Value =
        serde_json::from_slice(&fs::read(root.join("manifest.json")).unwrap()).unwrap();
    assert!(manifest["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["path"] == "contracts/checked.rs"));
    let model = fs::read_to_string(root.join("generated/Cargo.toml")).unwrap();
    let deps = model.split_once("[dependencies]").unwrap().1.trim();
    assert!(
        deps.starts_with("serde = ") && deps.lines().count() == 1,
        "{deps}"
    );

    generate_edit(
        &fixtures,
        &root.join("clause-change"),
        ("\"n >= 0\"", "\"n > 0\""),
        "changed_clause.rs",
    );
    generate_edit(
        &fixtures,
        &root.join("signature-change"),
        ("probe(n: integer)", "probe(n: boolean)"),
        "changed_signature.rs",
    );

    for file in [
        "model.fsl",
        "program.fsl",
        "compile.json",
        "approval.json",
        "consumer.rs",
    ] {
        fs::copy(fixtures.join(file), root.join(file)).unwrap();
    }
    run(Command::new(&fsl)
        .current_dir(root)
        .args(["compile", "compile.json", "--format", "json"]));
    fs::write(
        root.join("Cargo.toml"),
        format!(
            r#"
[package]
name = "checked-contract-consumer"
version = "0.0.0"
edition = "2021"

[lib]
path = "consumer.rs"

[workspace]
exclude = ["generated", "clause-change/generated", "signature-change/generated"]

[dev-dependencies]
checked_contracts = {{ package = "agent-ix-checked-contracts", path = {:?} }}
contract_model = {{ package = "agent-ix-checked-contract-demo", path = "generated" }}
ix-trace-rs = {{ git = "https://github.com/agent-ix/ix-trace-rs", tag = "v0.1.3" }}
serde = {{ version = "=1.0.230", features = ["derive"] }}
serde_json = "=1.0.151"
"#,
            compiler_dir
                .join("../checked-contracts")
                .canonicalize()
                .unwrap(),
        ),
    )
    .unwrap();
    run(Command::new(env!("CARGO"))
        .current_dir(root)
        .env("FSL", fsl)
        .args(["test", "--offline", "-j", "4", "--", "--test-threads=4"]));
}
