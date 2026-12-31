//! End-to-end checks over extraction fixtures using the native compiler command.

#[path = "../../extraction-frontend/tests/common/fixtures.rs"]
mod fixtures;
#[path = "../../extraction-frontend/tests/parity/mod.rs"]
mod parity;

use fixtures::{fixture, module_roots, positive_lifts, read_json, workspace_dir};
use ix_trace_rs::trace;
use parity::{identities, project, projected_bytes, SHARED_PREFIX};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const COMPILER: &str = env!("CARGO_BIN_EXE_semantic-compiler");
const SHARED_CASE: &str = "records-and-scalars";

fn compile_shared(dialect: &str, out: &Path) -> Value {
    compile_package(dialect, &shared_dir(dialect), out)
}

fn compile_package(dialect: &str, package: &Path, out: &Path) -> Value {
    let mut compiler = Command::new(COMPILER);
    compiler
        .args(["compile", "--dialect", dialect, "--package"])
        .arg(package);
    if dialect == "typespec" {
        compiler.args(["--entrypoint", "types/main.tsp"]);
    } else {
        for root in module_roots() {
            compiler.arg("--module").arg(root);
        }
    }
    let run = compiler
        .arg("--out")
        .arg(out)
        .output()
        .expect("semantic-compiler starts");
    assert!(
        run.status.success(),
        "{dialect}: {}: {}",
        run.status,
        String::from_utf8_lossy(&run.stderr)
    );
    read_json(out)
}

fn shared_dir(dialect: &str) -> PathBuf {
    workspace_dir()
        .join("test/fixtures/compiler/shared")
        .join(dialect)
        .join(SHARED_CASE)
}

#[trace("TC-2380", "FR-157-AC-27")]
#[test]
fn fails_rows_and_typespec_decorators_emit_the_same_operations() {
    let scratch = tempfile::tempdir().unwrap();
    let bundle = scratch.path().join("bundle");
    let typespec = scratch.path().join("typespec");
    let artifact = "spec/functional/FR-001-note.md";
    fs::create_dir_all(bundle.join("spec/functional")).unwrap();
    fs::copy(
        shared_dir("spec-bundle").join("spec/spec.md"),
        bundle.join("spec/spec.md"),
    )
    .unwrap();
    let note = fs::read_to_string(shared_dir("spec-bundle").join(artifact)).unwrap();
    let baseline = format!(
        "{note}\n## Operations\n\n### load\n\n### save\n\n### report\n\n### report32\n\n### report64\n"
    );
    fs::write(bundle.join(artifact), &baseline).unwrap();
    fs::write(
        bundle.join("spec/functional/FR-002-rejected.md"),
        "---\nid: FR-002\ntitle: SaveRejected\nobject: entity\ntype: entity\n---\n\n\
         # SaveRejected\n\n## Properties\n\n\
         | Field | Type | Multiplicity | Constraints |\n\
         |---|---|---|---|\n| id | String | 1 | identity |\n| reason | String | 1 | |\n",
    )
    .unwrap();
    let plain = compile_package("spec-bundle", &bundle, &scratch.path().join("plain.json"));

    let with_fails = baseline
        .replace("### save\n", "### save\n\nFails: SaveRejected\n")
        .replace("### report\n", "### report\n\nFails: String\n")
        .replace("### report32\n", "### report32\n\nFails: Float32\n")
        .replace("### report64\n", "### report64\n\nFails: Float64\n");
    fs::write(bundle.join(artifact), &with_fails).unwrap();
    let from_bundle = compile_package("spec-bundle", &bundle, &scratch.path().join("bundle.json"));

    fs::create_dir_all(typespec.join("types")).unwrap();
    fs::copy(
        shared_dir("typespec").join("package-manifest.json"),
        typespec.join("package-manifest.json"),
    )
    .unwrap();
    let note_model = fs::read_to_string(shared_dir("typespec").join("types/main.tsp")).unwrap();
    fs::write(
        typespec.join("types/main.tsp"),
        format!(
            r#"{note_model}
model SaveRejected {{
  @identityField id: string;
  reason: string;
}}

@operations("Note")
interface NoteOps {{
  @fails(SaveRejected) save(): void;
  @fails(string) report(): void;
  @fails(float32) report32(): void;
  @fails(float64) report64(): void;
  load(): void;
}}
"#
        ),
    )
    .unwrap();
    let from_typespec =
        compile_package("typespec", &typespec, &scratch.path().join("typespec.json"));

    fn note_operations(document: &Value) -> &[Value] {
        document["types"]
            .as_array()
            .unwrap()
            .iter()
            .find(|ty| ty["displayName"] == "Note")
            .unwrap()["operations"]
            .as_array()
            .unwrap()
    }
    let projected_bundle = project(&from_bundle);
    assert_eq!(
        note_operations(&projected_bundle),
        note_operations(&project(&from_typespec))
    );
    for (name, identity) in [
        ("save", "ix://shared/SaveRejected"),
        ("report", "ix://filament/native/String"),
        ("report32", "ix://filament/native/Float32"),
        ("report64", "ix://filament/native/Float64"),
    ] {
        let projected = note_operations(&projected_bundle)
            .iter()
            .find(|op| op["name"] == name)
            .unwrap();
        assert_eq!(projected["fails"], json!({"typeRef": identity}), "{name}");
        let emitted = note_operations(&from_bundle)
            .iter()
            .find(|op| op["name"] == name)
            .unwrap();
        let heading = format!("### {name}");
        let heading = with_fails.lines().position(|line| line == heading).unwrap() + 1;
        assert_eq!(
            emitted["origin"]["source"],
            json!({
                "sourceIdentity": "ix://agent-ix/records-and-scalars/spec",
                "path": artifact,
                "startLine": heading,
                "startColumn": 1,
            }),
            "{name}"
        );
    }

    let before = note_operations(&plain)
        .iter()
        .find(|op| op["name"] == "load")
        .unwrap();
    let after = note_operations(&from_bundle)
        .iter()
        .find(|op| op["name"] == "load")
        .unwrap();
    for operation in [before, after] {
        assert!(operation.get("fails").is_none());
    }
    assert_eq!(before, after);
}

/// The first node at which two projections differ, named by its path of
/// identities, so a failure names the node and not a byte offset.
fn first_differing_node(a: &Value, b: &Value, path: &str, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys: std::collections::BTreeSet<&String> = x.keys().chain(y.keys()).collect();
            for key in keys {
                match (x.get(key), y.get(key)) {
                    (Some(l), Some(r)) => first_differing_node(l, r, &format!("{path}/{key}"), out),
                    (Some(_), None) => out.push(format!("{path}/{key}: spec-bundle only")),
                    (None, Some(_)) => out.push(format!("{path}/{key}: typespec only")),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            let id = |v: &Value| {
                v.get("identity")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            };
            let by_id = |items: &[Value]| -> Vec<(Option<String>, Value)> {
                items.iter().map(|v| (id(v), v.clone())).collect()
            };
            let (xs, ys) = (by_id(x), by_id(y));
            if xs.iter().all(|(i, _)| i.is_some()) && ys.iter().all(|(i, _)| i.is_some()) {
                let ids: std::collections::BTreeSet<&Option<String>> =
                    xs.iter().chain(&ys).map(|(i, _)| i).collect();
                for i in ids {
                    let l = xs.iter().find(|(j, _)| j == i).map(|(_, v)| v);
                    let r = ys.iter().find(|(j, _)| j == i).map(|(_, v)| v);
                    let name = format!("{path}[{}]", i.as_deref().unwrap_or("?"));
                    match (l, r) {
                        (Some(l), Some(r)) => first_differing_node(l, r, &name, out),
                        (Some(_), None) => out.push(format!("{name}: spec-bundle only")),
                        (None, Some(_)) => out.push(format!("{name}: typespec only")),
                        (None, None) => {}
                    }
                }
            } else if x != y {
                out.push(format!("{path}: {x:?} != {y:?}"));
            }
        }
        _ => {
            if a != b {
                out.push(format!("{path}: {a} != {b}"));
            }
        }
    }
}

#[trace("TC-1291", "FR-098-AC-7")]
#[test]
fn tc_1291_projected_spec_bundle_lift_equals_projected_typespec_compile_byte_for_byte() {
    let scratch = tempfile::tempdir().expect("tempdir");
    let typespec = compile_shared("typespec", &scratch.path().join("ts.json"));
    let spec_bundle = compile_shared("spec-bundle", &scratch.path().join("spec.json"));
    let (a, b) = (projected_bytes(&spec_bundle), projected_bytes(&typespec));
    if a != b {
        let mut nodes = Vec::new();
        first_differing_node(&project(&spec_bundle), &project(&typespec), "", &mut nodes);
        panic!(
            "the projections differ at {} node(s):\n{}",
            nodes.len(),
            nodes.join("\n")
        );
    }
}

/// Both projected paths resolve the same native scalar names.
#[trace("TC-1291", "FR-098-AC-7")]
#[test]
fn tc_1291_both_halves_reference_the_same_kernel_scalars() {
    let scratch = tempfile::tempdir().expect("tempdir");
    let typespec = compile_shared("typespec", &scratch.path().join("ts.json"));
    let spec_bundle = compile_shared("spec-bundle", &scratch.path().join("spec.json"));
    for (label, document) in [("typespec", &typespec), ("spec-bundle", &spec_bundle)] {
        let projected = project(document);
        let mut ids = Vec::new();
        identities(&projected, &mut ids);
        assert!(!ids.is_empty(), "{label}");
        assert!(
            ids.iter().all(|i| i.starts_with(SHARED_PREFIX)),
            "{label}: {ids:?}"
        );
        // No scalar alias is minted for a kernel scalar reference (gap 1 of
        // FCD #199/#200): every field's `typeRef` names the kernel scalar
        // directly, so `types` mints no `scalar`-kind node at all, and both
        // dialects reference the same kernel native identities.
        assert!(
            !projected["types"]
                .as_array()
                .expect("types")
                .iter()
                .any(|t| t["kind"] == "scalar"),
            "{label}: no scalar alias node is minted"
        );
        let mut type_refs: Vec<&str> = Vec::new();
        for record in projected["types"].as_array().expect("types") {
            for field in record["fields"].as_array().into_iter().flatten() {
                if let Some(t) = field["typeRef"].as_str() {
                    type_refs.push(t);
                }
            }
        }
        type_refs.sort_unstable();
        type_refs.dedup();
        assert_eq!(
            type_refs,
            [
                "ix://filament/native/Boolean",
                "ix://filament/native/Date",
                "ix://filament/native/Integer",
                "ix://filament/native/String",
                "ix://filament/native/Timestamp"
            ],
            "{label}"
        );
    }
}

#[trace("TC-1749", "FR-142-AC-5")]
#[trace("TC-1749", "FR-142-CON-2")]
#[trace("TC-2007", "FR-142-AC-8", "FR-156-AC-26")]
#[test]
fn tc_1749_backends_render_every_construct_kind_and_refuse_none() {
    let ir = workspace_dir().join("fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json");
    let document = read_json(&ir);
    let kinds: std::collections::BTreeSet<&str> = document["types"]
        .as_array()
        .expect("types")
        .iter()
        .filter_map(|t| t["kind"]["name"].as_str())
        .collect();
    assert_eq!(kinds.len(), 10, "one construct of each kind: {kinds:?}");
    let dir = tempfile::tempdir().expect("tempdir");

    for target in ["rust", "typescript", "json-schema"] {
        let out = dir.path().join(target);
        let manifest = generate(&ir, target, &out);
        assert_eq!(manifest["state"], "success", "{target}");
        let diagnostics = manifest["diagnostics"].as_array().expect("diagnostics");
        let enforced = if target == "json-schema" { 0 } else { 1 };
        assert_eq!(diagnostics.len(), 6 - enforced, "{target}: {diagnostics:?}");
        let called = diagnostics
            .iter()
            .filter(|entry| {
                entry["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("refuses a violation only when called"))
            })
            .count();
        assert_eq!(
            called,
            if enforced == 1 { 3 } else { 0 },
            "{target}: {diagnostics:?}"
        );
        assert!(
            diagnostics.iter().all(|entry| {
                enforced == 0
                    || !entry["message"]
                        .as_str()
                        .is_some_and(|message| message.contains("carries subsets"))
            }),
            "{target}: the subsets advisory is withdrawn"
        );
        for entry in diagnostics {
            assert_eq!(
                entry["code"], "agent-ix.compiler.CONSTRUCT_MEMBER_UNENFORCED",
                "{target}"
            );
            assert_eq!(entry["blocking"], false, "{target}");
        }
        let files = manifest["files"].as_array().expect("files");
        assert!(!files.is_empty(), "{target} wrote no file");
    }
}

#[trace("TC-1337", "FR-100-AC-2")]
#[test]
fn tc_1337_json_schema_target_accepts_the_lifted_snapshot_table_document() {
    let out = tempfile::tempdir().expect("tempdir");
    let golden = fixture("snapshot-table/expected/semantic-ir.json");
    let output = generate(&golden, "json-schema", &out.path().join("out"));
    assert_eq!(output["state"], "success");
    assert!(out.path().join("out/Snapshot.json").is_file());
}

#[trace("TC-1283", "FR-097-AC-11")]
#[test]
fn tc_1283_native_inspect_accepts_every_emitted_document_with_empty_path() {
    for (name, _dir, request, _outcome) in positive_lifts() {
        let output = Command::new(COMPILER)
            .args(["inspect", "--ir"])
            .arg(&request.out)
            .arg("--json")
            .env("PATH", "")
            .output()
            .expect("native inspect");
        assert!(
            output.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let summary: Value = serde_json::from_slice(&output.stdout).expect("inspect report");
        assert_eq!(
            summary["diagnostics"],
            Value::Array(Vec::new()),
            "{name}: {summary}"
        );
        assert_eq!(summary["contractVersion"], "2.0.0", "{name}");
    }
}

/// The golden declares clauses and nothing else a backend carries unenforced,
/// so the seam reports exactly one non-blocking advisory naming #159 (FR-142).
fn assert_only_the_clauses_advisory(diagnostics: &[Value]) {
    let seen: Vec<(&str, bool, &str)> = diagnostics
        .iter()
        .map(|one| {
            (
                one["code"].as_str().unwrap_or_default(),
                one["blocking"].as_bool().unwrap_or(true),
                one["message"].as_str().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(seen.len(), 1, "{diagnostics:?}");
    assert_eq!(seen[0].0, "agent-ix.compiler.CONSTRUCT_MEMBER_UNENFORCED");
    assert!(!seen[0].1, "{diagnostics:?}");
    assert!(
        seen[0].2.ends_with("carries clauses as data and enforces none (declared loss, agent-ix/filament-core-data#159)"),
        "{diagnostics:?}"
    );
}

#[trace("TC-1292", "FR-098-AC-8")]
#[test]
fn tc_1292_native_typescript_generates_the_snapshot_table_golden() {
    let out_root = tempfile::tempdir().expect("tempdir");
    let manifest = generate(
        &fixture("snapshot-table/expected/semantic-ir.json"),
        "typescript",
        out_root.path(),
    );
    assert_only_the_clauses_advisory(manifest["diagnostics"].as_array().unwrap());
    assert!(out_root.path().join("index.ts").is_file());
}

#[trace("TC-1292", "FR-098-AC-8")]
#[test]
fn tc_1292_generic_cli_generates_the_rust_target() {
    let out_root = tempfile::tempdir().expect("tempdir");
    let manifest = generate(
        &fixture("snapshot-table/expected/semantic-ir.json"),
        "rust",
        out_root.path(),
    );
    assert_only_the_clauses_advisory(manifest["diagnostics"].as_array().unwrap());
    assert!(out_root.path().join("Cargo.toml").is_file());
    assert!(
        out_root.path().join("src/lib.rs").is_file(),
        "the generated crate has no src/lib.rs under {}",
        out_root.path().display()
    );
}

fn generate(ir: &Path, target: &str, out: &Path) -> Value {
    let output = Command::new(COMPILER)
        .args(["generate", "--target", target, "--ir"])
        .arg(ir)
        .arg("--out-root")
        .arg(out)
        .output()
        .expect("native generate");
    let manifest: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "{target}: {error}; {}",
            String::from_utf8_lossy(&output.stderr)
        )
    });
    assert!(
        output.status.success(),
        "{target}: {manifest}; {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(manifest["state"], "success");
    manifest
}
