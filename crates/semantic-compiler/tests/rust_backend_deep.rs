//! Reproducible assurance for the native Rust/Serde backend.

use agent_ix_semantic_compiler::{
    read_ir, rust_serde,
    targets::{generate_target, Generation, State, Target},
    ImportedExports,
};
use agent_ix_semantic_ir::json::{parse, Json};
use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::{collections::BTreeSet, fs, path::Path, process::Command};

const CORE: &str = include_str!("../../../conformance/bases/core-2-0.json");
const REQUEST: &str = include_str!("../../../fixtures/semantic/v1/positive/compiler-request.json");
const PROFILE: &str = include_str!("../../../fixtures/semantic/v1/positive/profile.json");
const SEED: u64 = 0x947f_0945_6482_13ca;
const DOCUMENTS: usize = 256;
const LOCALE_REPORT: &str = "derived identifiers: ";

const AXES: [(&str, bool, bool, bool, &str); 8] = [
    ("one", false, false, false, "crate::Text"),
    ("maybe_one", false, false, true, "Option<crate::Text>"),
    (
        "null_one",
        false,
        true,
        false,
        "crate::support::Nullable<crate::Text>",
    ),
    (
        "maybe_null_one",
        false,
        true,
        true,
        "Option<crate::support::Nullable<crate::Text>>",
    ),
    ("many", true, false, false, "Vec<crate::Text>"),
    ("maybe_many", true, false, true, "Option<Vec<crate::Text>>"),
    (
        "null_items",
        true,
        true,
        false,
        "Vec<crate::support::Nullable<crate::Text>>",
    ),
    (
        "maybe_null_items",
        true,
        true,
        true,
        "Option<Vec<crate::support::Nullable<crate::Text>>>",
    ),
];

fn samples() -> impl Iterator<Item = u64> {
    std::iter::successors(Some(SEED), |&state| {
        Some(
            state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1),
        )
    })
    .take(DOCUMENTS)
}

#[trace("FR-062-AC-13")]
#[test]
fn locale_does_not_change_seeded_identifier_derivation() {
    let names = |locale| {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "derive_seeded_names", "--ignored", "--nocapture"])
            .env("LANG", locale)
            .env_remove("LC_ALL")
            .env_remove("LC_CTYPE")
            .output()
            .unwrap();
        assert!(output.status.success(), "{locale}: {output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        stderr
            .lines()
            .find_map(|line| line.strip_prefix(LOCALE_REPORT))
            .unwrap_or_else(|| panic!("{locale}: missing seeded identifier report"))
            .to_owned()
    };
    assert_eq!(names("C"), names("tr_TR.UTF-8"), "seed {SEED:#x}");
}

#[test]
#[ignore = "called with a chosen locale by locale_does_not_change_seeded_identifier_derivation"]
fn derive_seeded_names() {
    use rust_serde::names::{derive, NameCase};

    let authored = ["Istanbul", "İzmir", "ışık", "IndexOfİtem"];
    let mut names = Vec::new();
    for sample in samples() {
        let mut ir = document(sample);
        ir["types"][0]["displayName"] =
            format!("{}_{sample}", authored[sample as usize % 4]).into();
        for definition in ir["types"].as_array().unwrap() {
            let identity = definition["identity"].as_str().unwrap();
            let name = definition["displayName"].as_str().unwrap();
            for case in [NameCase::Pascal, NameCase::Snake, NameCase::Constant] {
                names.push(derive(name, identity, case).unwrap());
            }
        }
    }
    assert!(names.len() >= 3 * DOCUMENTS);
    eprintln!("{LOCALE_REPORT}{}", serde_json::to_string(&names).unwrap());
}

fn document(sample: u64) -> Value {
    let mut bundle: Value = serde_json::from_str(CORE).unwrap();
    let types = bundle["ir"]["types"].as_array_mut().unwrap();
    let text = types
        .iter_mut()
        .find(|node| node["displayName"] == "Text")
        .unwrap();
    text["constraints"][0]["operands"]["value"] = json!(1 + (sample >> 32) % 13);
    let node = types
        .iter_mut()
        .find(|node| node["displayName"] == "Node")
        .unwrap();
    let fields = node["fields"].as_array_mut().unwrap();
    let mut base = fields[0].clone();
    for (at, (name, collection, nullable, optional, _)) in AXES.iter().enumerate() {
        let mut field = base.clone();
        field["identity"] = json!(format!("ix://agent-ix/conformance/Node/{name}"));
        field["name"] = json!(name);
        field["nullable"] = json!(nullable);
        field["presence"] = json!(if *optional { "optional" } else { "required" });
        field["origin"]["source"]["startLine"] = json!(50 + at + (sample as usize & 0xff_ffff));
        field["multiplicity"]["lower"] = json!(u8::from(!optional));
        field["multiplicity"]["upper"] = json!(if *collection { 3 } else { 1 });
        fields.push(field);
    }
    base["identity"] = json!("ix://agent-ix/conformance/Node/recursive");
    base["name"] = json!("recursive");
    base["presence"] = json!("optional");
    base["typeRef"] = json!("ix://agent-ix/conformance/Node");
    base["multiplicity"]["lower"] = json!(0);
    fields.push(base);
    bundle["ir"].take()
}

fn generate(ir: Json) -> Generation {
    let mut envelope: Value = serde_json::from_str(REQUEST).unwrap();
    envelope["profile"] = serde_json::from_str(PROFILE).unwrap();
    envelope["mappings"] = json!([]);
    envelope["backend"] = rust_serde::backend();
    let mut envelope = parse(&envelope.to_string()).unwrap();
    let Json::Object(members) = &mut envelope else {
        unreachable!()
    };
    members.iter_mut().find(|(name, _)| name == "ir").unwrap().1 = ir;
    generate_target(Target::Rust, &envelope, |text, _| text.to_owned()).unwrap()
}

fn generate_value(ir: &Value) -> Generation {
    generate(parse(&ir.to_string()).unwrap())
}

fn artifact<'a>(generation: &'a Generation, path: &str) -> &'a str {
    &generation
        .files
        .iter()
        .find(|file| file.path == path)
        .unwrap()
        .text
}

fn reverse_object_keys(node: &mut Json) {
    if let Json::Object(members) = node {
        members.reverse();
        for (key, value) in members {
            // These members can hold opaque instance JSON whose spelling the
            // metadata contract preserves. Reverse the IR schema members only.
            if !matches!(key.as_str(), "value" | "payload" | "defaultValue") {
                reverse_object_keys(value);
            }
        }
    } else if let Json::Array(values) = node {
        for value in values {
            reverse_object_keys(value);
        }
    }
}

fn constrained_text(text: &str) -> Result<(), &'static str> {
    if text.contains("pub struct Text(String);") && text.contains("constraint/text-min-length") {
        return Ok(());
    }
    Err("ix://agent-ix/conformance/Text degraded: expected the constrained Text newtype")
}

#[trace("TC-1419", "FR-133-AC-2", "FR-133-AC-3", "FR-133-AC-7")]
#[trace("TC-659", "FR-055-AC-2")]
#[test]
fn prelude_names_keep_their_meaning_in_declarations_and_references() {
    let mut bundle: Value =
        serde_json::from_str(include_str!("../../../conformance/bases/minimal-2-0.json")).unwrap();
    let types = bundle["ir"]["types"].as_array_mut().unwrap();
    let scalar = types[0].clone();
    let field = types[1]["fields"][0].clone();
    let prelude = [
        "Box", "Vec", "Option", "Some", "None", "Result", "Ok", "Err",
    ];
    for name in prelude.into_iter().chain(["String", "bool", "type"]) {
        let mut local = scalar.clone();
        local["displayName"] = json!(name);
        local["identity"] = json!(format!("ix://agent-ix/conformance/{name}"));
        if name == "bool" {
            local["scalar"] = json!("boolean");
        }
        types.push(local);
    }
    for name in prelude {
        let mut reference = field.clone();
        reference["name"] = json!(name);
        reference["identity"] = json!(format!("ix://agent-ix/conformance/Leaf/{name}"));
        reference["typeRef"] = json!(format!("ix://agent-ix/conformance/{name}"));
        reference["presence"] = json!("optional");
        types[1]["fields"].as_array_mut().unwrap().push(reference);
    }
    let generation = generate_value(&bundle["ir"]);
    assert_eq!(
        generation.state,
        State::Success,
        "{:?}",
        generation.diagnostics
    );
    let leaf = artifact(&generation, "src/types/leaf.rs");
    for name in prelude {
        let path = format!("src/types/{}.rs", name.to_lowercase());
        let source = artifact(&generation, &path);
        assert!(source.contains(&format!("pub struct Conformance{name}(String);")));
        assert!(source.contains(&format!(
            "Semantic identity: ix://agent-ix/conformance/{name}."
        )));
        assert!(leaf.contains(&format!("Option<crate::Conformance{name}>")));
    }
    assert!(artifact(&generation, "src/types/string.rs")
        .contains("pub struct String(::std::string::String);"));
    assert!(artifact(&generation, "src/types/bool.rs").contains("pub struct Bool(bool);"));
    assert!(artifact(&generation, "src/types.rs").contains("pub mod r#type;"));
    assert!(artifact(&generation, "src/types/type.rs").contains("pub struct Type(String);"));
}

#[trace("TC-1420", "FR-133-AC-4")]
#[test]
fn a_taken_prelude_resolution_refuses_both_claimants() {
    let mut bundle: Value =
        serde_json::from_str(include_str!("../../../conformance/bases/minimal-2-0.json")).unwrap();
    let types = bundle["ir"]["types"].as_array_mut().unwrap();
    for name in ["Vec", "ConformanceVec"] {
        let mut local = types[0].clone();
        local["displayName"] = json!(name);
        local["identity"] = json!(format!("ix://agent-ix/conformance/{name}"));
        types.push(local);
    }
    let generation = generate_value(&bundle["ir"]);
    assert!(generation.files.is_empty());
    assert!(
        generation.diagnostics.iter().any(|issue| {
            issue.blocking
                && issue.code == "agent-ix.rust-backend.NAME_COLLISION"
                && issue.message.contains("ix://agent-ix/conformance/Vec")
                && issue
                    .message
                    .contains("ix://agent-ix/conformance/ConformanceVec")
        }),
        "{:?}",
        generation.diagnostics
    );
}

#[trace("TC-1357", "FR-055-AC-15")]
#[test]
fn published_support_scalars_reexport_native_types_and_keep_typed_fields() {
    let mut bundle: Value = serde_json::from_str(CORE).unwrap();
    let types = bundle["ir"]["types"].as_array_mut().unwrap();
    let textual = types
        .iter()
        .find(|node| node["displayName"] == "Text")
        .unwrap()
        .clone();
    let cases = [
        ("bytes", "Bytes", "Bytes"),
        ("date", "Date", "Date"),
        ("datetime", "DateTime", "DateTime"),
        ("duration", "Duration", "Duration"),
        ("uuid", "UUID", "Uuid"),
    ];
    for (scalar, display, rendered) in cases {
        let mut definition = textual.clone();
        let identity = format!("ix://agent-ix/conformance/{rendered}");
        definition["identity"] = json!(identity);
        definition["displayName"] = json!(display);
        definition["scalar"] = json!(scalar);
        definition["constraints"] = json!([]);
        types.push(definition);
        let node = types
            .iter_mut()
            .find(|node| node["displayName"] == "Node")
            .unwrap();
        let fields = node["fields"].as_array_mut().unwrap();
        let mut field = fields[0].clone();
        field["identity"] = json!(format!("ix://agent-ix/conformance/Node/{scalar}"));
        field["name"] = json!(scalar);
        field["typeRef"] = json!(identity);
        fields.push(field);
    }
    let projection = generate_value(&bundle["ir"]);
    assert_eq!(
        projection.state,
        State::Success,
        "{:?}",
        projection.diagnostics
    );
    let node = artifact(&projection, "src/types/node.rs");
    for (scalar, _, rendered) in cases {
        assert!(
            node.contains(&format!("pub {scalar}: crate::support::{rendered},")),
            "wrong support field type for {scalar}"
        );
        let identity = format!("ix://agent-ix/conformance/{rendered}");
        assert!(
            !projection
                .files
                .iter()
                .any(|file| file.path.starts_with("src/types/")
                    && file.semantic_identities.contains(&identity)),
            "redundant facade for {scalar}"
        );
    }
}

#[trace("TC-728", "FR-062-AC-11", "FR-062-AC-12")]
#[test]
#[ignore = "run with make rust-deep"]
fn seeded_documents_preserve_native_representation_and_emission() {
    eprintln!("Rust/Serde property seed {SEED:#018x}, {DOCUMENTS} documents");
    for (at, sample) in samples().enumerate() {
        let document = document(sample);
        let ir = parse(&document.to_string()).unwrap();
        let generated = generate(ir.clone());
        let context = || format!("seed {SEED:#018x}, document {at}, sample {sample:#018x}");
        assert_eq!(
            generated.state,
            State::Success,
            "{}: {:?}",
            context(),
            generated.diagnostics
        );
        let node = artifact(&generated, "src/types/node.rs");
        let text = artifact(&generated, "src/types/text.rs");
        assert!(constrained_text(text).is_ok(), "{}", context());
        let forms = AXES
            .iter()
            .map(|(name, _, _, _, expected)| {
                let member = format!("pub {name}: ");
                let rendered = node
                    .lines()
                    .find_map(|line| line.trim_start().strip_prefix(&member))
                    .unwrap_or_else(|| panic!("{}: missing {member}", context()));
                let rendered = rendered.trim_end_matches(',');
                assert_eq!(rendered, *expected, "{}: {name}", context());
                rendered
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(forms.len(), AXES.len(), "{}", context());
        assert!(
            node.contains("pub recursive: Option<Box<crate::Node>>"),
            "{}",
            context()
        );

        let repeat = generate(ir.clone());
        assert_eq!(
            generated.manifest_json().unwrap(),
            repeat.manifest_json().unwrap(),
            "{}",
            context()
        );
        let mut permuted = ir;
        reverse_object_keys(&mut permuted);
        let regenerated = generate(permuted);
        assert_eq!(
            regenerated.state,
            State::Success,
            "{}: {:?}",
            context(),
            regenerated.diagnostics
        );
        assert_eq!(
            generated.manifest_json().unwrap(),
            regenerated.manifest_json().unwrap(),
            "{}",
            context()
        );
        for other in [repeat, regenerated] {
            assert_eq!(generated.files.len(), other.files.len(), "{}", context());
            for (left, right) in generated.files.iter().zip(&other.files) {
                assert!(
                    left.path == right.path
                        && left.semantic_identities == right.semantic_identities
                        && left.text == right.text,
                    "{}: {}",
                    context(),
                    left.path
                );
            }
        }
    }
}

#[trace("FR-058-AC-3", "FR-060-AC-15")]
#[test]
#[ignore = "run with make rust-deep"]
fn seeded_schema_fuzz_refuses_without_emitting_artifacts() {
    const MEMBERS: [&str; 4] = ["canonicalization", "package", "types", "source"];
    eprintln!("Rust/Serde schema fuzz seed {SEED:#018x}, {DOCUMENTS} documents");
    for (at, sample) in samples().enumerate() {
        let mut ir = document(sample);
        let member = MEMBERS[(sample >> 32) as usize % MEMBERS.len()];
        ir[member] = json!([sample, null]);
        let result = generate_value(&ir);
        assert_eq!(
            result.state,
            State::Invalid,
            "seed {SEED:#018x}, case {at}, {member}"
        );
        assert!(
            result.files.is_empty(),
            "seed {SEED:#018x}, case {at}, {member}"
        );
        let pointer = format!("/ir/{member}");
        assert!(
            result.diagnostics.iter().any(|entry| {
                entry.blocking
                    && entry.code == "agent-ix.semantic-ir.SCHEMA_VIOLATION"
                    && (entry.pointer == pointer
                        || member == "types" && entry.pointer.starts_with("/ir/types/"))
            }),
            "seed {SEED:#018x}, case {at}, {member}: {:?}",
            result.diagnostics
        );
    }
}

#[derive(Clone, Copy)]
struct Operator {
    name: &'static str,
    before: &'static str,
    after: &'static str,
    declaration: &'static str,
}

const OPERATORS: &[Operator] = &[
    Operator {
        name: "substitute-string-for-constrained-scalar",
        before: "pub struct Text(String);",
        after: "pub type Text = String;",
        declaration: "Text",
    },
    Operator {
        name: "drop-box-at-cycle-edge",
        before: "pub recursive: Option<Box<crate::Node>>,",
        after: "pub recursive: Option<crate::Node>,",
        declaration: "Node.recursive",
    },
    Operator {
        name: "drop-option-wrapper",
        before: "pub maybe_one: Option<crate::Text>,",
        after: "pub maybe_one: crate::Text,",
        declaration: "Node.maybe_one",
    },
    Operator {
        name: "flip-deny-unknown-fields",
        before: "#[serde(deny_unknown_fields)]\nstruct NodeWire",
        after: "struct NodeWire",
        declaration: "NodeWire",
    },
    Operator {
        name: "drop-deserialize-with",
        before: "#[serde(default, deserialize_with = \"crate::support::present_or_absent\")]\n    label:",
        after: "#[serde(default)]\n    label:",
        declaration: "NodeWire.label",
    },
];

fn inspect_representation(
    path: &str,
    text: &str,
    suppressed: Option<&str>,
) -> BTreeSet<&'static str> {
    let mut findings = BTreeSet::new();
    match path {
        "src/types/text.rs" => findings.extend(
            constrained_text(text)
                .err()
                .filter(|failure| suppressed != Some(*failure)),
        ),
        "src/types/node.rs" => {
            for (expected, failure) in [
                (
                    "pub recursive: Option<Box<crate::Node>>,",
                    "Node.recursive lost its indirection",
                ),
                (
                    "pub maybe_one: Option<crate::Text>,",
                    "Node.maybe_one lost its optional presence",
                ),
                (
                    "#[serde(deny_unknown_fields)]\nstruct NodeWire",
                    "NodeWire no longer rejects unknown fields",
                ),
                (
                    "deserialize_with = \"crate::support::present_or_absent\")]\n    label:",
                    "NodeWire.label lost absent/null distinction",
                ),
            ] {
                if suppressed != Some(failure) && !text.contains(expected) {
                    findings.insert(failure);
                }
            }
        }
        _ => {}
    }
    findings
}

#[trace(
    "FR-062-AC-3",
    "FR-062-AC-4",
    "FR-062-AC-6",
    "FR-062-AC-7",
    "FR-062-AC-10",
    "NFR-022-AC-5"
)]
#[test]
#[ignore = "run with make rust-deep"]
fn native_scratch_catalogue_detects_representation_mutations() {
    let scratch = tempfile::tempdir().unwrap();
    let generation = generate_value(&document(SEED));
    assert_eq!(generation.state, State::Success);
    let mut applied = 0;
    for operator in OPERATORS {
        let mut applicable = 0;
        for file in &generation.files {
            assert!(
                inspect_representation(&file.path, &file.text, None).is_empty(),
                "{}",
                file.path
            );
            for (at, _) in file.text.match_indices(operator.before) {
                let mut mutant = file.text.clone();
                mutant.replace_range(at..at + operator.before.len(), operator.after);
                let candidate = scratch.path().join(format!("mutation-{applied}.rs"));
                fs::write(&candidate, mutant).unwrap();
                let emitted = fs::read_to_string(&candidate).unwrap();
                let detected = inspect_representation(&file.path, &emitted, None);
                let detector = detected
                    .iter()
                    .copied()
                    .find(|entry| entry.contains(operator.declaration))
                    .unwrap_or_else(|| {
                        panic!(
                            "undetected {} at {}:{at}: {detected:?}",
                            operator.name, file.path
                        )
                    });
                eprintln!("detected {}@{}:{at}: {detector}", operator.name, file.path);
                assert_eq!(detected.len(), 1, "mutant must isolate one detector");
                assert!(
                    inspect_representation(&file.path, &emitted, Some(detector)).is_empty(),
                    "suppressing {detector} must leave {} undetected",
                    operator.name
                );
                applied += 1;
                applicable += 1;
            }
        }
        assert!(applicable > 0, "no emitted site for {}", operator.name);
    }
    eprintln!("Native scratch catalogue selected {applied} mutation sites; all detected");
}

fn write_crate(root: &Path, generation: &Generation, probes: &str) {
    for file in &generation.files {
        let path = root.join(&file.path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, &file.text).unwrap();
    }
    let manifest = root.join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(
        manifest,
        format!("{text}\n[dev-dependencies]\nserde_json = \"=1.0.151\"\n"),
    )
    .unwrap();
    fs::create_dir(root.join("tests")).unwrap();
    fs::write(root.join("tests/wire.rs"), probes).unwrap();
}

#[trace("TC-688", "FR-054-AC-4", "FR-057-AC-12", "FR-062-AC-3")]
#[test]
#[ignore = "run with make rust-deep"]
fn emitted_serde_probes_detect_scalar_nullable_and_path_mutations() {
    let mut bundle: Value = serde_json::from_str(CORE).unwrap();
    let document = bundle["ir"].take();
    let bytes = document.to_string();
    let admitted = read_ir(bytes.as_bytes(), ImportedExports::Unknown).unwrap();
    assert!(admitted.diagnostics().iter().all(|entry| !entry.blocking));
    let generation = generate_value(&document);
    assert_eq!(generation.state, State::Success);
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().join("native-crate");
    write_crate(
        &root,
        &generation,
        include_str!("fixtures/rust-backend-wire.rs"),
    );
    let run = |root: &Path| {
        Command::new(env!("CARGO"))
            .args([
                "test",
                "--offline",
                "-j",
                "4",
                "--test",
                "wire",
                "--",
                "--test-threads=4",
            ])
            .current_dir(root)
            .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc"))
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_TARGET_DIR", scratch.path().join("target"))
            .output()
            .unwrap()
    };
    let baseline = run(&root);
    assert!(baseline.status.success(), "{baseline:?}");
    let present_or_absent = OPERATORS
        .iter()
        .find(|operator| operator.name == "drop-deserialize-with")
        .unwrap();
    for (path, before, after, probes) in [
        (
            "src/types/node.rs",
            present_or_absent.before,
            present_or_absent.after,
            &["absent_and_present_null_stay_distinct"][..],
        ),
        (
            "src/support.rs",
            r"value.contains(['\n', '\r', '\u{2028}', '\u{2029}'])",
            r"value.contains('\n')",
            &[
                "source_path_refuses_carriage_return",
                "source_path_refuses_u2028",
            ][..],
        ),
        (
            "src/support.rs",
            "        let bytes = value.as_bytes();\n        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {\n            return reject(\"a path not beginning with a drive letter\");\n        }\n",
            "",
            &["source_path_refuses_c_drive"][..],
        ),
    ] {
        let path = root.join(path);
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(
            text.matches(before).count(),
            1,
            "must identify one emitted mutation site"
        );
        let altered = text.replacen(before, after, 1);
        fs::write(&path, altered).unwrap();
        let control = run(&root);
        fs::write(&path, text).unwrap();
        let output = String::from_utf8_lossy(&control.stdout);
        assert!(!control.status.success(), "{control:?}");
        for probe in probes {
            assert!(
                output.contains(&format!("{probe} ... FAILED")),
                "mutant must compile, then fail {probe}: {control:?}"
            );
            eprintln!("detected compiled mutant via {probe}");
        }
    }

    let mut scalar = document;
    scalar["types"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["displayName"] == "Text");
    scalar["occurrences"] = json!([]);
    let generation = generate_value(&scalar);
    assert_eq!(
        generation.state,
        State::Success,
        "{:?}",
        generation.diagnostics
    );
    let scalar_root = scratch.path().join("native-scalar");
    write_crate(
        &scalar_root,
        &generation,
        include_str!("fixtures/rust-backend-constrained-text.rs"),
    );
    let baseline = run(&scalar_root);
    assert!(baseline.status.success(), "{baseline:?}");
    fs::write(scalar_root.join("src/types/text.rs"), "//! Seeded scalar representation.\n\n/// Scalar without its declared checks.\npub type Text = String;\n").unwrap();
    let control = run(&scalar_root);
    assert!(!control.status.success(), "{control:?}");
    assert!(
        String::from_utf8_lossy(&control.stdout)
            .contains("constrained_text_checks_wire_values_before_roundtrip ... FAILED"),
        "String mutant must compile and then admit the invalid value: {control:?}"
    );
    eprintln!("detected compiled String substitution via ix://agent-ix/conformance/Text");
}
