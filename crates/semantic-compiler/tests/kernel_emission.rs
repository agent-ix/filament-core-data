//! Exercise the actual kernel emitter without giving it the checkout as its root.

use ix_trace_rs::trace;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const CORE: &str = "packages/semantic-core";
const KERNEL: &str = "packages/semantic-kernel/python";

type Tree = BTreeMap<PathBuf, Vec<u8>>;

fn snapshot(root: &Path) -> Tree {
    let mut files = Tree::new();
    let mut pending = vec![root.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                if entry.file_name() != "__pycache__" && entry.file_name() != "node_modules" {
                    pending.push(path);
                }
            } else if kind.is_file() {
                let relative = path.strip_prefix(root).unwrap().to_owned();
                files.insert(relative, fs::read(path).unwrap());
            }
        }
    }
    assert!(!files.is_empty(), "empty fixture {}", root.display());
    files
}

fn stage(root: &Path, files: &Tree) {
    for (relative, bytes) in files {
        let file = root.join(relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
}

fn assert_matches(root: &Path, expected: &Tree) {
    let actual = snapshot(root);
    assert_eq!(
        actual.keys().collect::<Vec<_>>(),
        expected.keys().collect::<Vec<_>>()
    );
    for (path, bytes) in expected {
        assert!(
            actual[path] == *bytes,
            "changed {}",
            root.join(path).display()
        );
    }
}

#[trace("FR-007-AC-4")]
#[test]
fn compatibility_gate_requires_full_package_agreement() {
    // The preceding parity check reproduces both reports from the four packages.
    let agreement: serde_json::Value = serde_json::from_str(include_str!(
        "../../../packages/semantic-kernel/parity/agreement.json"
    ))
    .unwrap();
    let divergences: serde_json::Value = serde_json::from_str(include_str!(
        "../../../packages/semantic-kernel/parity/divergences.json"
    ))
    .unwrap();
    let packages = serde_json::json!(["json-schema", "typescript", "python", "rust"]);
    assert_eq!(agreement["packages"], packages);
    let rows = agreement["rows"].as_array().expect("kernel agreement rows");
    assert!(!rows.is_empty(), "the kernel corpus is empty");
    assert_eq!(agreement["documents"], rows.len());
    assert_eq!(agreement["agreeing"], rows.len());
    for row in rows {
        assert_eq!(row["agreement"], true, "{}", row["document"]);
        assert_eq!(row["decidedBy"], 4, "{}", row["document"]);
    }
    assert_eq!(divergences["rows"], serde_json::json!([]));

    let target_verdicts: serde_json::Value = serde_json::from_str(include_str!(
        "../../../fixtures/semantic/v1/target-verdicts.json"
    ))
    .unwrap();
    assert_eq!(target_verdicts["knownDivergences"], serde_json::json!([]));
}

#[trace("TC-1064", "FR-087-AC-13")]
#[trace("TC-1065", "FR-087-AC-14")]
#[trace("FR-087-AC-20", "FR-090-AC-5")]
#[test]
fn kernel_emission_and_drift_checks_are_confined_to_scratch() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let python = repo.join(".venv/bin/python");
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    let core = snapshot(&repo.join(CORE));
    let kernel = snapshot(&repo.join(KERNEL));

    // The emitter resolves paths from its module, so changing cwd alone is unsafe.
    stage(
        &root.join("python_backend"),
        &snapshot(&repo.join("python_backend")),
    );
    stage(&root.join(CORE), &core);
    stage(&root.join(KERNEL), &kernel);
    let kernel_ir = "packages/semantic-kernel/semantic-ir.json";
    fs::copy(repo.join(kernel_ir), root.join(kernel_ir)).unwrap();
    let run = |options: &[&str], args: &[&str]| {
        Command::new(&python)
            .current_dir(root)
            .env(
                "SEMANTIC_COMPILER_BIN",
                env!("CARGO_BIN_EXE_semantic-compiler"),
            )
            .args(["-E", "-s", "-B"])
            .args(options)
            .args(["-m", "python_backend.kernel.emit"])
            .args(args)
            .output()
            .expect("install the Python 3.13 project environment with make install")
    };
    // -S hides installed distributions. The real failure occurs after the
    // emitter has cleared its output, which must only be the temporary copy.
    let missing = run(&["-S"], &[]);
    assert!(!missing.status.success());
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(
        stderr.contains("datamodel-code-generator is not installed"),
        "{stderr}"
    );
    assert_matches(&repo.join(KERNEL), &kernel);
    assert_matches(&root.join(CORE), &core);

    let generated = run(&[], &[]);
    assert!(generated.status.success(), "{generated:?}");
    assert_matches(&root.join(KERNEL), &kernel);
    assert_matches(&root.join(CORE), &core);

    let parity = Path::new("packages/semantic-kernel/parity");
    stage(&root.join(parity), &snapshot(&repo.join(parity)));
    for checkout in [repo.as_path(), root] {
        let measured = Command::new(&python)
            .current_dir(checkout)
            .arg(parity.join("emitters/python.py"))
            .output()
            .unwrap();
        assert!(measured.status.success(), "{measured:?}");
        let answers: Vec<serde_json::Value> = serde_json::from_slice(&measured.stdout).unwrap();
        for (case, wire_path) in [
            ("PAR-0018", "/wire"),
            ("PAR-0019", "/wire"),
            ("PAR-0022", "/wire/doc"),
            ("PAR-0023", "/wire"),
            ("PAR-0024", "/wire"),
        ] {
            let golden = fs::read(
                checkout
                    .join(parity)
                    .join("golden")
                    .join(format!("{case}.json")),
            )
            .unwrap();
            let golden: serde_json::Value = serde_json::from_slice(&golden).unwrap();
            let answer = answers.iter().find(|row| row["id"] == case).unwrap();
            let expected = &golden["expected"];
            assert_eq!(answer["resultState"], expected["resultState"], "{case}");
            assert_eq!(
                answer.pointer(wire_path),
                expected.pointer(wire_path),
                "{case}"
            );
        }
    }

    let relative = Path::new("pydantic_v2_basemodel/README.md");
    let victim = root.join(KERNEL).join(relative);
    let mut stale = kernel[relative].clone();
    stale.push(b'\n');
    fs::write(&victim, &stale).unwrap();
    let checked = run(&[], &["--check"]);
    assert_eq!(checked.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&checked.stderr);
    assert!(stderr.contains(relative.to_str().unwrap()), "{stderr}");
    assert_eq!(fs::read(victim).unwrap(), stale);
    assert_matches(&repo.join(KERNEL), &kernel);
    assert_matches(&repo.join(CORE), &core);
}
