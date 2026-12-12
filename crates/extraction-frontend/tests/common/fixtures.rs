//! Extraction fixtures shared by the native frontend and compiler integration tests.
#![allow(dead_code)]

use std::{
    fs,
    path::{Path, PathBuf},
};

use agent_ix_extraction_frontend::{lift, LiftOutcome, LiftRequest};
use serde_json::Value;

pub fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).with_file_name("extraction-frontend")
}

pub fn workspace_dir() -> PathBuf {
    crate_dir()
        .parent()
        .and_then(Path::parent)
        .expect("crate sits two levels below the workspace root")
        .to_path_buf()
}

pub fn fixture(name: &str) -> PathBuf {
    crate_dir().join("fixtures").join(name)
}

pub fn business_module() -> PathBuf {
    fixture("modules/fixture-domain")
}

pub fn edge_vocabulary() -> PathBuf {
    fixture("modules/fixture-edges")
}

/// The `fixture-systems` module (FR-143 #188): the
/// systems-model kinds `part`, `port`, `connection`, `allocation` and
/// `interface`. Not one of [`module_roots`]: only the systems-lowering tests
/// load it, alongside [`business_module`] and [`edge_vocabulary`].
pub fn soa_module() -> PathBuf {
    fixture("modules/fixture-systems")
}

/// The module roots every lift loads (FR-094: the business objects and the
/// fixture-edges registry).
pub fn module_roots() -> Vec<PathBuf> {
    vec![business_module(), edge_vocabulary()]
}

/// A request lifting the fixture bundle `name` to `<out_dir>/semantic-ir.json`.
pub fn request(name: &str, out_dir: &Path) -> LiftRequest {
    request_at(&fixture(name), out_dir)
}

pub fn request_at(bundle_root: &Path, out_dir: &Path) -> LiftRequest {
    LiftRequest {
        bundle_root: bundle_root.to_path_buf(),
        module_roots: declared_module_roots(bundle_root),
        out: out_dir.join("semantic-ir.json"),
        diagnostics: None,
    }
}

/// Lift the fixture `name` into a fresh scratch directory.
pub fn lift_fixture(name: &str) -> (tempfile::TempDir, LiftRequest, LiftOutcome) {
    let dir = tempfile::tempdir().expect("tempdir");
    let request = request(name, dir.path());
    let outcome = lift(&request);
    (dir, request, outcome)
}

/// Every committed fixture bundle root (a directory holding `spec/spec.md`)
/// under `fixtures/`, as `fixtures/`-relative names in path order.
pub fn bundle_fixtures() -> Vec<String> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<String>) {
        if dir.join("spec/spec.md").is_file() {
            let name = dir
                .strip_prefix(root)
                .expect("under fixtures")
                .to_string_lossy()
                .into_owned();
            out.push(name);
            return;
        }
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .expect("read_dir")
            .map(|e| e.expect("entry").path())
            .filter(|p| p.is_dir())
            .collect();
        entries.sort();
        for entry in entries {
            walk(&entry, root, out);
        }
    }
    let root = crate_dir().join("fixtures");
    let mut out = Vec::new();
    for name in [
        "architecture",
        "business",
        "clauses",
        "snapshot-fence",
        "snapshot-table",
        "edges",
        "legacy",
        "lower",
        "negatives",
        "resolve",
    ] {
        walk(&root.join(name), &root, &mut out);
    }
    out
}

/// Every fixture bundle whose lift writes a document, each lifted into its
/// own scratch directory, in path order. The four core positives must be
/// among them. `legacy` is not one: its only artifact is legacy-form, so
/// `types` is empty and the reader's schema refuses the envelope (EC-140).
pub fn positive_lifts() -> Vec<(String, tempfile::TempDir, LiftRequest, LiftOutcome)> {
    let mut out = Vec::new();
    for name in bundle_fixtures() {
        let (dir, request, outcome) = lift_fixture(&name);
        if matches!(outcome, LiftOutcome::Written { .. }) {
            out.push((name, dir, request, outcome));
        }
    }
    let names: Vec<&str> = out.iter().map(|(n, ..)| n.as_str()).collect();
    for core in [
        "business",
        "snapshot-fence",
        "snapshot-table",
        "lower/collections",
    ] {
        assert!(
            names.contains(&core),
            "{core} lifts to a document: {names:?}"
        );
    }
    out
}

/// The fixture inventory root.
pub fn fixtures_root() -> PathBuf {
    crate_dir().join("fixtures")
}

/// The module roots a fixture bundle is lifted under, exactly as the
/// golden writer decides them (`write::fixture_module_roots`): the roots
/// its `modules.json` names, else its own `modules/*`, else the default
/// pair.
pub fn declared_module_roots(bundle_root: &Path) -> Vec<PathBuf> {
    agent_ix_extraction_frontend::write::fixture_module_roots(
        bundle_root,
        &fixtures_root(),
        &module_roots(),
    )
    .unwrap_or_else(|e| panic!("{}: module roots: {e}", bundle_root.display()))
}

pub fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display())))
        .unwrap_or_else(|e| panic!("{} is not JSON: {e}", path.display()))
}
