use agent_ix_semantic_compiler::{IrLimits, DEFAULT_MAX_DIAGNOSTICS};
use agent_ix_semantic_schema::COMMON;
use ix_trace_rs::trace;
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path};

fn codes(text: &str, prefix: &str) -> BTreeSet<String> {
    text.match_indices(prefix)
        .filter_map(|(at, _)| {
            let suffix = &text[at + prefix.len()..];
            let end = suffix
                .find(|ch: char| !ch.is_ascii_uppercase() && !ch.is_ascii_digit() && ch != '_')
                .unwrap_or(suffix.len());
            (end > 0).then(|| format!("{prefix}{}", &suffix[..end]))
        })
        .collect()
}

fn rust_codes(directory: &Path, prefix: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(rust_codes(&path, prefix));
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let source = fs::read_to_string(&path).unwrap();
            found.extend(codes(&source, prefix));
            if prefix == "agent-ix.rust-backend." {
                for call in source.split("rust_error!(").skip(1) {
                    if let Some((name, _)) = call
                        .trim_start()
                        .strip_prefix('"')
                        .and_then(|body| body.split_once('"'))
                    {
                        found.insert(format!("{prefix}{name}"));
                    }
                }
            }
        }
    }
    found
}

#[trace("FR-049-AC-11", "FR-058-AC-10")]
#[test]
fn published_registers_cover_native_diagnostics() {
    let compiler: Value = serde_json::from_str(include_str!("../data/diagnostics.json")).unwrap();
    let backend: Value =
        serde_json::from_str(include_str!("../data/rust-serde/diagnostics.json")).unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for (prefix, registry) in [
        ("agent-ix.c99.", &compiler),
        ("agent-ix.compiler.", &compiler),
        ("agent-ix.rust-backend.", &backend),
    ] {
        let rows = registry["entries"].as_array().unwrap();
        let declared: BTreeSet<_> = rows
            .iter()
            .map(|entry| entry["code"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(declared.len(), rows.len(), "duplicate published codes");
        let live = rust_codes(&root, prefix);
        assert!(!live.is_empty(), "no native codes found for {prefix}");
        let missing: Vec<_> = live.difference(&declared).collect();
        assert!(missing.is_empty(), "unregistered codes: {missing:?}");
    }

    let limits = IrLimits::default();
    assert_eq!(compiler["limits"]["maxInputBytes"], limits.max_input_bytes);
    assert_eq!(compiler["limits"]["maxDepth"], limits.max_depth);
    assert_eq!(compiler["limits"]["maxNodes"], limits.max_nodes);
    assert_eq!(
        compiler["limits"]["maxDiagnostics"],
        DEFAULT_MAX_DIAGNOSTICS
    );
    assert_eq!(
        compiler["limits"]["maxCollectionItems"],
        limits.max_collection_items
    );
}

#[trace("FR-054-AC-11", "FR-058-AC-10")]
#[test]
fn rust_mapping_data_stays_in_sync_with_published_contracts() {
    let common: Value = serde_json::from_str(COMMON).unwrap();
    let patterns: Value =
        serde_json::from_str(include_str!("../data/rust-serde/published-patterns.json")).unwrap();
    let proved: Value =
        serde_json::from_str(include_str!("../data/rust-serde/proved-validators.json")).unwrap();
    let identity_pattern = &common["$defs"]["semanticIdentity"]["pattern"];
    let path_pattern = &common["$defs"]["sourceLocus"]["properties"]["path"]["pattern"];
    assert_eq!(
        &patterns["patterns"]["semanticIdentity"]["regex"],
        identity_pattern
    );
    assert_eq!(
        &patterns["patterns"]["sourceLocusPath"]["regex"],
        path_pattern
    );
    let proved_patterns: Vec<_> = proved["entries"].as_object().unwrap().keys().collect();
    assert_eq!(proved_patterns, [path_pattern.as_str().unwrap()]);

    let registry: Value =
        serde_json::from_str(include_str!("../data/rust-serde/diagnostics.json")).unwrap();
    let registered: BTreeSet<_> = registry["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["code"].as_str().unwrap())
        .collect();
    let mapping: Value =
        serde_json::from_str(include_str!("../data/rust-serde/mapping-table.json")).unwrap();
    let mut keys = BTreeSet::new();
    for row in mapping["rows"].as_array().unwrap() {
        let key = row["rowKey"].as_str().unwrap();
        assert!(keys.insert(key), "duplicate mapping row {key}");
        if let Some(code) = row["diagnosticCode"].as_str() {
            assert!(
                registered.contains(code),
                "unregistered code {code} at {key}"
            );
        }
    }
}

#[trace("TC-655", "FR-054-AC-11", "FR-054-AC-14", "FR-054-CON-1")]
#[test]
fn rust_mapping_rows_cover_the_published_axes_and_reach_the_rendered_page() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let requirement = fs::read_to_string(
        root.join("spec/functional/FR-054-map-the-semantic-ir-to-rust-serde-declarations.md"),
    )
    .unwrap();
    let rendered =
        fs::read_to_string(root.join("docs/semantic-data-system/rust-backend.md")).unwrap();
    let mapping: Value =
        serde_json::from_str(include_str!("../data/rust-serde/mapping-table.json")).unwrap();
    let vocabulary: Value = serde_json::from_str(include_str!(
        "../../../schema/semantic/v1/construct-vocabulary.json"
    ))
    .unwrap();
    let rows = mapping["rows"].as_array().unwrap();
    let selectors = |axis: &str| -> BTreeSet<&str> {
        rows.iter()
            .filter(|row| row["axis"] == axis)
            .map(|row| row["selector"].as_str().unwrap())
            .collect()
    };
    let first_column = |table: &str| {
        let (_, rows) = requirement.split_once(table).unwrap();
        rows.lines()
            .skip(1)
            .take_while(|line| line.starts_with("|"))
            .filter_map(|line| {
                let (name, _) = line.strip_prefix("| `")?.split_once("` |")?;
                (!name.contains('`')).then_some(name)
            })
            .collect::<BTreeSet<_>>()
    };
    let mut kinds = first_column("| `kind`, or identity × shape | Rust form | Serde |\n");
    kinds.retain(|name| !name.contains(' '));
    assert_eq!(selectors("kind"), kinds);
    let mut scalars = first_column("| `scalar` | Rust base `B` | Wire form |\n");
    // The implementation also retains the numeric family selector.
    scalars.insert("number");
    assert_eq!(selectors("scalar"), scalars);
    for (axis, terms) in [("shape", "shapes"), ("identity", "identities")] {
        let declared = vocabulary[terms]
            .as_array()
            .unwrap()
            .iter()
            .map(|node| node.as_str().unwrap())
            .collect();
        assert_eq!(selectors(axis), declared);
    }
    for row in rows {
        let key = row["rowKey"].as_str().unwrap();
        let selector = row["selector"].as_str().unwrap_or(key);
        assert!(
            rendered.contains(key) || rendered.contains(selector),
            "{key} is not rendered"
        );
    }
    let forms: BTreeSet<_> = rows
        .iter()
        .filter(|row| row["selector"].get("collection").is_some())
        .map(|row| row["rustForm"].as_str().unwrap())
        .collect();
    assert_eq!(forms.len(), 8);

    let manifest = include_str!("../src/rust_serde/templates/Cargo.toml.txt");
    let (_, dependencies) = manifest.split_once("[dependencies]\n").unwrap();
    let direct: Vec<_> = dependencies
        .lines()
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(direct.len(), 1);
    // A caret requirement of a full version, so one consumer can resolve the
    // crates of several generator releases together with its own serde.
    assert_eq!(
        direct[0],
        "serde = { version = \"1.0.230\", features = [\"derive\"] }"
    );
}

#[trace("TC-697", "FR-058-AC-10", "FR-058-CON-5")]
#[test]
fn rust_backend_spec_and_error_matrix_use_registered_spellings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec");
    let generator: Value =
        serde_json::from_str(include_str!("../data/rust-serde/diagnostics.json")).unwrap();
    let reader: Value =
        serde_json::from_str(include_str!("../../../conformance/diagnostic-codes.json")).unwrap();
    let leaves = |registry: &Value, member: &str, prefix: &str| -> BTreeSet<String> {
        registry[member]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|row| {
                row["code"]
                    .as_str()?
                    .strip_prefix(prefix)
                    .map(str::to_owned)
            })
            .collect()
    };
    const BACKEND: &str = "agent-ix.rust-backend.";
    const READER: &str = "agent-ix.semantic-ir.";
    let generator_only = leaves(&generator, "entries", BACKEND);
    let shared_reader = leaves(&reader, "codes", READER);
    let generator_reader = leaves(&generator, "entries", READER);
    assert!(generator_only.is_disjoint(&shared_reader));
    assert!(generator_reader.is_subset(&shared_reader));

    let functional = root.join("functional");
    let mut requirement_text = String::new();
    for entry in fs::read_dir(functional).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let id = name
            .to_str()
            .and_then(|name| name.strip_prefix("FR-"))
            .and_then(|name| name.split_once('-'))
            .and_then(|(id, _)| id.parse::<u8>().ok());
        if id.is_some_and(|id| (54..=62).contains(&id)) {
            requirement_text.push_str(&fs::read_to_string(entry.path()).unwrap());
        }
    }
    let matrix = fs::read_to_string(root.join("tests.md")).unwrap();
    let error_rows: Vec<_> = matrix
        .lines()
        .filter(|line| {
            let id = line
                .strip_prefix("| ERR-")
                .and_then(|row| row.split_once(" |"))
                .and_then(|(id, _)| id.parse::<u16>().ok());
            id.is_some_and(|id| (114..=131).contains(&id))
        })
        .collect();
    assert!(
        !error_rows.is_empty(),
        "Rust generator error rows are absent"
    );
    for line in &error_rows {
        requirement_text.push_str(line);
        for name in line.split('`').skip(1).step_by(2).filter(|name| {
            name.len() >= 5
                && name
                    .bytes()
                    .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit() || ch == b'_')
        }) {
            assert!(
                generator_only.contains(name) || shared_reader.contains(name),
                "unregistered code {name}"
            );
        }
    }
    for (prefix, registry) in [(BACKEND, generator_only), (READER, shared_reader)] {
        for code in codes(&requirement_text, prefix) {
            assert!(
                registry.contains(code.strip_prefix(prefix).unwrap()),
                "unregistered code {code}"
            );
        }
    }
}

#[trace(
    "TC-1566",
    "TC-1567",
    "TC-1570",
    "NFR-041-AC-2",
    "NFR-041-AC-3",
    "NFR-041-AC-6"
)]
#[test]
fn shared_diagnostics_reconcile_from_the_combined_registry() {
    use std::process::Command;

    const GENERATOR: &str = "scripts/build-compiler-docs.mjs";
    const REGISTRY: &str = "crates/semantic-compiler/data/diagnostics.json";
    const DOCUMENT: &str = "docs/semantic-data-system/compiler-diagnostics.md";

    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    for path in [GENERATOR, REGISTRY, DOCUMENT] {
        let destination = root.join(path);
        fs::create_dir_all(destination.parent().unwrap()).unwrap();
        fs::copy(repo.join(path), destination).unwrap();
    }
    let document = root.join(DOCUMENT);
    let registry = root.join(REGISTRY);
    let baseline = fs::read_to_string(&document).unwrap();
    let source: Value = serde_json::from_slice(&fs::read(&registry).unwrap()).unwrap();
    let check = |valid: bool| {
        let output = Command::new("node")
            .current_dir(root)
            .args([GENERATOR, "--check"])
            .output()
            .unwrap();
        let message = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.success(), valid, "{message}");
        if !valid {
            assert!(message.contains(DOCUMENT), "{message}");
            assert!(
                message.contains("node scripts/build-compiler-docs.mjs"),
                "{message}"
            );
        }
    };
    let render = |codes: &[&str]| {
        let mut data = source.clone();
        let entries = data["entries"].as_array_mut().unwrap();
        for code in codes {
            let mut entry = entries[0].clone();
            entry["code"] = (*code).into();
            entries.push(entry);
        }
        fs::write(&registry, serde_json::to_vec(&data).unwrap()).unwrap();
        assert!(Command::new("node")
            .current_dir(root)
            .arg(GENERATOR)
            .status()
            .unwrap()
            .success());
        fs::read_to_string(&document).unwrap()
    };

    check(true);
    assert_eq!(render(&[]), baseline);
    fs::write(&document, format!("{baseline} ")).unwrap();
    check(false);

    // Both branches insert at the same point. Keeping both rows in branch
    // order preserves the codes but violates the generator's canonical order.
    let a = "agent-ix.compiler.RECONCILE_A";
    let b = "agent-ix.compiler.RECONCILE_B";
    let first = render(&[b]);
    let second = render(&[a]);
    let row = second.lines().find(|line| line.contains(a)).unwrap();
    let at = first.lines().find(|line| line.contains(b)).unwrap();
    let combined = first.replace(at, &format!("{at}\n{row}"));
    let regenerated = render(&[b, a]);
    fs::write(&document, &combined).unwrap();
    check(false);
    assert_eq!(fs::read_to_string(&document).unwrap(), combined);
    assert_eq!(render(&[a, b]), regenerated);
    check(true);
}

const INSTANCE_NAMESPACE: &str = "agent-ix.instance.";

fn generated_text(directory: &Path) -> String {
    let mut text = String::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            text.push_str(&generated_text(&path));
        } else if let Ok(source) = fs::read_to_string(&path) {
            text.push_str(&source);
        }
    }
    text
}

const C99_BOUNDS: &str = r#"{"stringBytes":64,"bytes":64,"items":8,"mapEntries":8,
    "depth":16,"nodes":8,"rawJsonBytes":256}"#;

/// What `target` generates for the document at `ir`.
fn generate(ir: &Value, target: &str, scratch: &Path) -> String {
    fs::create_dir_all(scratch).unwrap();
    let input = scratch.join(format!("{target}.ir.json"));
    fs::write(&input, serde_json::to_vec(ir).unwrap()).unwrap();
    let out = scratch.join(target);
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_semantic-compiler"));
    command
        .args(["generate", "--target", target, "--ir"])
        .arg(&input)
        .arg("--out-root")
        .arg(&out);
    if target == "c99" {
        let bounds = scratch.join("c99-bounds.json");
        fs::write(&bounds, C99_BOUNDS).unwrap();
        command.arg("--c99-bounds").arg(bounds);
    }
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "{target}: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    generated_text(&out)
}

/// The constructs fixture with a field the operation frame of the state
/// machine does not grant, so the frame check has something to compare.
fn constructs_with_ungranted_field() -> Value {
    let mut ir: Value = serde_json::from_str(include_str!(
        "../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json"
    ))
    .unwrap();
    let machine = ir["types"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|node| node["identity"] == "ix://agent-ix/orders/SM-001")
        .unwrap();
    let origin = machine["fields"][0]["origin"].clone();
    machine["fields"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "identity": "ix://agent-ix/orders/SM-001/note",
            "name": "note",
            "typeRef": "ix://agent-ix/orders/String",
            "presence": "optional",
            "nullable": false,
            "defaultKind": "none",
            "extensions": [],
            "origin": origin,
            "multiplicity": {"lower": 0, "upper": 1, "ordered": false, "unique": false}
        }));
    ir
}

#[trace("TC-2005", "FR-156-AC-20", "FR-156-AC-21", "FR-156-AC-22")]
#[test]
fn instance_codes_form_a_closed_register_generated_code_carries() {
    let registry: Value =
        serde_json::from_str(include_str!("../../../conformance/instance-codes.json")).unwrap();
    let rows = registry["codes"].as_array().unwrap();
    let declared: BTreeSet<String> = rows
        .iter()
        .map(|row| row["code"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(declared.len(), rows.len(), "duplicate instance codes");
    for row in rows {
        assert_eq!(row["decidedBy"], "instance");
        assert!(declared
            .iter()
            .all(|code| code.starts_with(INSTANCE_NAMESPACE)));
    }

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let live = rust_codes(&root, INSTANCE_NAMESPACE);
    assert_eq!(
        live, declared,
        "the instance codes in source and in the register"
    );

    let others = [
        include_str!("../../../conformance/diagnostic-codes.json"),
        include_str!("../data/diagnostics.json"),
        include_str!("../data/rust-serde/diagnostics.json"),
    ];
    for other in others {
        assert!(
            codes(other, INSTANCE_NAMESPACE).is_empty(),
            "another register claims the instance namespace"
        );
    }

    let scratch = tempfile::tempdir().unwrap();
    let verdicts: Value = serde_json::from_str(include_str!(
        "../../../fixtures/semantic/v1/target-verdicts.json"
    ))
    .unwrap();
    let documents = [verdicts["ir"].clone(), constructs_with_ungranted_field()];
    for target in [
        "c99",
        "rust",
        "typescript",
        "python-pydantic-v2",
        "python-dataclass",
    ] {
        let emitted: String = documents
            .iter()
            .enumerate()
            .map(|(at, ir)| generate(ir, target, &scratch.path().join(at.to_string())))
            .collect();
        for row in rows {
            let listed = row["targets"].as_array().unwrap();
            let code = row["code"].as_str().unwrap();
            assert_eq!(
                listed.iter().any(|name| name == target),
                emitted.contains(code),
                "{code} for {target}"
            );
        }
    }
}
