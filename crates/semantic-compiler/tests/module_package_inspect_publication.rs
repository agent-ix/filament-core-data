//! The publication-inspection CLI states the limit of its metadata-only check.
use agent_ix_semantic_compiler::{
    module_package::{
        ArchiveSource, Compiler, Language, ModuleSource, NativeRelease, Origin, Package, Provenance,
    },
    release_support::Artifact,
};
use ix_trace_rs::trace;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path, process::Command};

fn artifact(root: &Path, name: &str, bytes: &[u8]) -> Artifact {
    let path = root.join(name);
    fs::write(&path, bytes).unwrap();
    Artifact::record(root, &path).unwrap()
}

#[test]
#[trace("FR-191-AC-11", "TC-2619")]
fn inspect_publication_cli_disclaims_full_producer_verification() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let module = "agent-ix/widget-module";
    let version = "1.2.3";
    let module_commit = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let compiler_commit = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let packages = [
        (
            Language::Rust,
            "agent-ix-widget-module",
            "agent-ix-widget-module-1.2.3.crate",
        ),
        (
            Language::TypeScript,
            "@agent-ix/semantic-agent-ix__widget-module",
            "agent-ix-semantic-agent-ix__widget-module-1.2.3.tgz",
        ),
        (
            Language::Python,
            "agent-ix-widget-module",
            "agent_ix_widget_module-1.2.3-py3-none-any.whl",
        ),
    ]
    .into_iter()
    .map(|(language, name, filename)| {
        (
            language,
            Package {
                name: name.to_owned(),
                archive: artifact(root, filename, b"opaque staged package bytes"),
                members: Vec::new(),
            },
        )
    })
    .collect::<BTreeMap<_, _>>();
    let record = NativeRelease {
        provenance: Provenance {
            module: ModuleSource {
                package: module.to_owned(),
                release_version: version.to_owned(),
                contract_version: "0.12.0".to_owned(),
                commit: module_commit.to_owned(),
                modified: false,
            },
            archive: ArchiveSource {
                sha256: "c".repeat(64),
                integrity: "sha512-fixture".to_owned(),
                origin: Origin::Published(
                    "https://registry.npmjs.org/@agent-ix/widget-module/-/widget-module-1.2.3.tgz"
                        .to_owned(),
                ),
            },
            compiler: Compiler {
                commit: compiler_commit.to_owned(),
                modified: false,
                sha256: "d".repeat(64),
            },
        },
        tools: BTreeMap::new(),
        codec: artifact(
            root,
            "agent_ix_module_dataclass-0.1.0-py3-none-any.whl",
            b"opaque codec bytes",
        ),
        packages,
    };
    let manifest = serde_json::to_vec_pretty(&record).unwrap();
    let manifest_sha256 = format!("{:x}", Sha256::digest(&manifest));
    fs::write(root.join("native-release.json"), manifest).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_module-package"))
        .args(["inspect-publication", "--bundle"])
        .arg(root)
        .args(["--manifest-sha256", &manifest_sha256, "--module", module])
        .args([
            "--release-version",
            version,
            "--module-commit",
            module_commit,
        ])
        .args(["--compiler-commit", compiler_commit])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        stdout.contains("this metadata inspection does not replace full producer verification"),
        "{stdout}"
    );
}
