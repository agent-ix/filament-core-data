//! The C# export, compiled and run with the pinned toolchain
//! (`make export-toolchain`).

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Command,
    sync::atomic::Ordering,
};

use agent_ix_export_toolchain::{Lock, LOCK};
use agent_ix_semantic_compiler::json_schema::project_shapes;
use agent_ix_semantic_compiler::targets::typed_export::{
    csharp::{self, Plan},
    runner::{self, csharp_toolchain, dotnet_environment, CsharpToolchain, Limits, CLOSED_PORT},
};
use ix_trace_rs::trace;
use serde_json::{json, Value};

#[path = "typed_export/shared.rs"]
mod shared;

use shared::*;

const HARNESS: &str = include_str!("typed_export/Harness.cs");
const GOLDEN_MANIFEST: &str = include_str!("typed_export/csharp-manifest.json");
const HARNESS_PROJECT: &str = r#"<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <OutputType>Exe</OutputType>
    <TargetFramework>net10.0</TargetFramework>
    <ImplicitUsings>enable</ImplicitUsings>
    <Nullable>disable</Nullable>
    <EnableDefaultCompileItems>false</EnableDefaultCompileItems>
  </PropertyGroup>
  <ItemGroup>
    <Compile Include="Harness.cs" />
    <ProjectReference Include="../package/@NAMESPACE@.csproj" />
  </ItemGroup>
</Project>
"#;

fn toolchain() -> CsharpToolchain {
    csharp_toolchain().expect("the pinned toolchain; run `make export-toolchain`")
}

/// Runs a native generation and returns the exit success and manifest.
fn generate(target: &str, ir: &Value, out: &Path) -> (bool, Value, String) {
    let input = out.with_extension("ir.json");
    fs::write(&input, serde_json::to_vec(ir).unwrap()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", target, "--ir"])
        .arg(&input)
        .arg("--out-root")
        .arg(out)
        .output()
        .expect("native compiler invocation");
    let text = String::from_utf8(result.stdout).unwrap();
    let manifest = serde_json::from_str(&text)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&result.stderr)));
    (result.status.success(), manifest, text)
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        fs::copy(&path, to.join(path.file_name().unwrap())).unwrap();
    }
}

fn dotnet(toolchain: &CsharpToolchain, work: &Path, args: &[&str]) {
    let home = work.join("home");
    fs::create_dir_all(&home).unwrap();
    let mut command = Command::new(&toolchain.dotnet);
    command
        .args(args)
        .current_dir(work)
        .env_clear()
        .env("HOME", &home)
        .env("TMPDIR", &home)
        .envs(dotnet_environment(toolchain, &home, CLOSED_PORT));
    let out = command.output().unwrap();
    assert!(
        out.status.success(),
        "dotnet {args:?}: {}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A package built with its harness, ready to read rows.
struct Built {
    toolchain: CsharpToolchain,
    work: tempfile::TempDir,
    namespace: String,
}

/// Restores the package at `package` from a folder of the locked packages, in
/// locked mode, and builds it with the harness.
fn build(package: &Path, schemas: &[(String, String)]) -> Built {
    let toolchain = toolchain();
    let work = tempfile::tempdir().unwrap();
    let root = work.path();
    copy(package, &root.join("package"));
    let namespace = fs::read_dir(package)
        .unwrap()
        .filter_map(|entry| {
            let name = entry.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".csproj").map(str::to_owned)
        })
        .next()
        .expect("the package has a project");
    fs::create_dir(root.join("feed")).unwrap();
    for file in &toolchain.runtime {
        fs::copy(file, root.join("feed").join(file.file_name().unwrap())).unwrap();
    }
    fs::write(
        root.join("nuget.config"),
        "<configuration><packageSources><clear/><add key=\"locked\" value=\"feed\"/>\
         </packageSources></configuration>",
    )
    .unwrap();
    fs::create_dir(root.join("harness")).unwrap();
    fs::write(root.join("harness/Harness.cs"), HARNESS).unwrap();
    fs::write(
        root.join("harness/Harness.csproj"),
        HARNESS_PROJECT.replace("@NAMESPACE@", &namespace),
    )
    .unwrap();
    fs::create_dir(root.join("schemas")).unwrap();
    for (name, text) in schemas {
        fs::write(root.join("schemas").join(name), text).unwrap();
    }
    dotnet(
        &toolchain,
        root,
        &["restore", "harness/Harness.csproj", "--locked-mode"],
    );
    dotnet(
        &toolchain,
        root,
        &[
            "build",
            "harness/Harness.csproj",
            "--no-restore",
            "--nologo",
            "-nodeReuse:false",
            "-p:UseSharedCompilation=false",
            "-o",
            "bin",
        ],
    );
    Built {
        toolchain,
        work,
        namespace,
    }
}

impl Built {
    /// Each row's answer: `valid`, and `json` when `rebuild` is set.
    fn read(
        &self,
        rows: &[(String, String, String)],
        rebuild: &dyn Fn(&str) -> bool,
    ) -> Vec<Value> {
        let input: Vec<_> = rows
            .iter()
            .map(|(id, class, text)| {
                json!({"id": id, "type": class, "json": text, "rebuild": rebuild(id)})
            })
            .collect();
        let root = self.work.path();
        fs::write(root.join("rows.json"), serde_json::to_vec(&input).unwrap()).unwrap();
        let assembly = format!("bin/{}.dll", self.namespace);
        dotnet(
            &self.toolchain,
            root,
            &[
                "bin/Harness.dll",
                &self.namespace,
                &assembly,
                "schemas",
                "rows.json",
                "answers.json",
            ],
        );
        let answers: Vec<Value> =
            serde_json::from_slice(&fs::read(root.join("answers.json")).unwrap()).unwrap();
        assert_eq!(answers.len(), rows.len());
        answers
    }

    /// Asserts that every row is rebuilt canonically equal to its text.
    fn round_trips(&self, rows: &[(String, String, String)]) -> Vec<Value> {
        let answers = self.read(rows, &|_| true);
        let failed = differences(&json!({ "answers": answers }), rows);
        assert!(failed.is_empty(), "{} rows: {failed:#?}", failed.len());
        answers
    }
}

/// Generates the C# package and, for the harness, the JSON Schema bundle of one
/// IR document, and builds them. Also returns the C# manifest.
fn export(ir: &Value) -> (Built, Value) {
    let scratch = tempfile::tempdir().unwrap();
    let out = scratch.path().join("csharp");
    let (success, manifest, _) = generate("csharp", ir, &out);
    assert!(success, "{}", manifest["diagnostics"]);
    let ir = agent_ix_semantic_ir::json::parse(&ir.to_string()).unwrap();
    let mut schemas: Vec<_> = project_shapes(&ir)
        .files
        .into_iter()
        .map(|file| (file.path, file.text))
        .collect();
    assert!(!schemas.is_empty());
    let extension =
        agent_ix_semantic_ir::json::to_document_string(&csharp::extension_schema().unwrap());
    schemas.push(("Extension.json".to_owned(), extension));
    (build(&out, &schemas), manifest)
}

#[trace("TC-2667", "TC-2679", "FR-195-AC-3", "FR-195-AC-8")]
#[test]
fn every_verdict_row_is_decided_as_the_json_schema_column_and_accepted_rows_round_trip() {
    let fixture: Value = serde_json::from_str(VERDICTS).unwrap();
    let (built, manifest) = export(&fixture["ir"]);
    let cases = fixture["cases"].as_array().unwrap();
    let rows: Rows = cases
        .iter()
        .map(|case| {
            (
                case["id"].as_str().unwrap().to_owned(),
                case["type"].as_str().unwrap().to_owned(),
                case["value"].to_string(),
            )
        })
        .collect();
    let accepted: BTreeSet<String> = accept_rows(&fixture).into_iter().map(|row| row.0).collect();
    let answers = built.read(&rows, &|id| accepted.contains(id));
    let advisories: Vec<&str> = manifest["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["code"] == "agent-ix.compiler.CONSTRUCT_MEMBER_UNENFORCED")
        .filter_map(|entry| entry["message"].as_str())
        .collect();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut wrong = Vec::new();
    for (case, answer) in cases.iter().zip(&answers) {
        let declared = case["exercises"].as_str().is_some_and(|member| {
            let carried = format!("carries {member} as data and enforces none");
            advisories.iter().any(|message| message.contains(&carried))
        });
        // The extension envelope is no document of the JSON Schema bundle, so
        // no `json-schema` verdict exists for it; its rows only round-trip.
        let actual = if answer["missing"] == true || case["type"] == "Extension" {
            "not-decided"
        } else if answer["valid"] != true {
            "reject"
        } else if declared {
            "not-decided"
        } else {
            "accept"
        };
        let expected = case["verdicts"]["csharp"].as_str().unwrap();
        assert_eq!(
            expected,
            case["verdicts"]["json-schema"].as_str().unwrap(),
            "{}",
            case["id"]
        );
        *counts.entry(expected).or_default() += 1;
        if actual != expected {
            wrong.push(format!(
                "{}: expected {expected}, got {actual} {}",
                case["id"], answer["error"]
            ));
        }
    }
    assert!(wrong.is_empty(), "{} rows: {wrong:#?}", wrong.len());
    assert!(counts["accept"] > 0 && counts["reject"] > 0, "{counts:?}");

    let round_trip: Rows = rows
        .iter()
        .filter(|row| accepted.contains(&row.0))
        .cloned()
        .collect();
    let mut answers: Vec<Value> = answers
        .into_iter()
        .filter(|answer| accepted.contains(answer["id"].as_str().unwrap()))
        .collect();
    let failed = differences(&json!({ "answers": answers }), &round_trip);
    assert!(failed.is_empty(), "{} rows: {failed:#?}", failed.len());

    // The comparison can fail: a rebuilt value with a member removed differs.
    let (index, mut value) = answers
        .iter()
        .enumerate()
        .find_map(|(index, answer)| {
            let value: Value = serde_json::from_str(answer["json"].as_str()?).ok()?;
            (!value.as_object()?.is_empty()).then_some((index, value))
        })
        .unwrap();
    let members = value.as_object_mut().unwrap();
    let first = members.keys().next().unwrap().clone();
    members.remove(&first);
    answers[index]["json"] = json!(value.to_string());
    let failed = differences(&json!({ "answers": answers }), &round_trip);
    assert_eq!(failed.len(), 1, "{failed:#?}");
}

#[trace("TC-2667", "FR-195-AC-3")]
#[test]
fn the_accepted_rows_of_rust_and_typescript_round_trip() {
    let fixture: Value = serde_json::from_str(SHARED_ROWS).unwrap();
    let rows = accept_rows(&fixture);
    assert!(!rows.is_empty());
    export(&fixture["ir"]).0.round_trips(&rows);
}

#[trace("TC-2667", "FR-195-AC-3")]
#[test]
fn every_accepted_instance_case_round_trips() {
    for (_, ir, rows) in instance_sets() {
        export(&ir).0.round_trips(&rows);
    }
}

/// Writes the package of a plan into `root`.
fn write_package(plan: &Plan, root: &Path) {
    for source in csharp::write(plan, "1.0.0", &toolchain(), Limits::default()).unwrap() {
        fs::write(root.join(&source.path), source.text).unwrap();
    }
}

/// Builds the package of hand-written documents, walking the same documents.
fn build_documents(documents: &[(String, String, agent_ix_semantic_ir::json::Json)]) -> Built {
    let scratch = tempfile::tempdir().unwrap();
    write_package(
        &csharp::plan("acme/probe", documents).unwrap(),
        scratch.path(),
    );
    let schemas: Vec<_> = documents
        .iter()
        .map(|(name, _, schema)| {
            (
                format!("{name}.json"),
                agent_ix_semantic_ir::json::to_document_string(schema),
            )
        })
        .collect();
    build(scratch.path(), &schemas)
}

#[trace("TC-2665", "FR-195-AC-1", "FR-195-AC-2", "FR-195-AC-3")]
#[test]
fn each_construct_round_trips() {
    let built = build_documents(&probe_documents());
    let rows = probe_rows();
    for answer in built.round_trips(&rows) {
        assert_eq!(answer["valid"], true, "{answer}");
    }

    let refused: Rows = [
        ("fraction", "Node", r#"{"integer":1.5}"#),
        ("number-as-text", "Node", r#"{"decimal":1}"#),
        ("unknown-member", "Node", r#"{"nope":1}"#),
        ("tag", "Choice", r#"{"kind":"other"}"#),
        ("payload", "Choice", r#"{"kind":"none","value":"a"}"#),
        ("enum", "Colour", r#""blue""#),
        ("zoneless", "Node", r#"{"at":"2024-01-01T00:00:00"}"#),
        ("null", "Node", r#"{"class":null}"#),
    ]
    .iter()
    .map(|(id, class, text)| ((*id).to_owned(), (*class).to_owned(), (*text).to_owned()))
    .collect();
    for answer in built.read(&refused, &|_| false) {
        assert_eq!(answer["valid"], false, "{answer} was accepted");
    }
}

#[trace("TC-2663", "FR-195-AC-5")]
#[test]
fn hostile_text_stays_inside_its_comment_or_literal() {
    let hostile = "*/ \\u002a } class X {} /* </summary> \" \n\r\u{2028}\u{2029}\u{85}#error x";
    let documents = vec![
        document(
            "Kind",
            json!({"type": "string", "enum": [hostile], "title": hostile,
                "description": hostile}),
        ),
        document(
            "Holder",
            json!({"type": "object", "additionalProperties": false, "title": hostile,
                "description": hostile,
                "properties": {hostile: {"type": "string", "description": hostile}}}),
        ),
    ];
    let built = build_documents(&documents);
    let rows = vec![
        (
            "literal".to_owned(),
            "Kind".to_owned(),
            json!(hostile).to_string(),
        ),
        (
            "member".to_owned(),
            "Holder".to_owned(),
            json!({ hostile: "v" }).to_string(),
        ),
    ];
    for answer in built.round_trips(&rows) {
        assert_eq!(answer["valid"], true, "{answer}");
    }
}

/// Every reserved name, as an enumeration or a record whose members are named
/// like members of the generated types.
#[trace("TC-2663", "FR-195-AC-1", "FR-195-AC-5")]
#[test]
fn a_type_and_member_of_any_name_compile() {
    let mut members = serde_json::Map::new();
    for name in [
        "kind",
        "match",
        "equals",
        "toString",
        "mutable",
        "builder",
        "source",
        "name",
        "class",
        "evaluateSchema",
        "valueKind",
        "writeTo",
        "clone",
        "from",
        "settings",
    ] {
        members.insert(name.to_owned(), json!({"type": "string"}));
    }
    let record = json!({"type": "object", "additionalProperties": false, "properties": members});
    let mut documents = vec![document("Settings", record.clone())];
    for (index, name) in csharp::RESERVED.iter().enumerate() {
        // Names that differ only in case cannot both be documents.
        if documents
            .iter()
            .any(|held| held.0.eq_ignore_ascii_case(name))
        {
            continue;
        }
        let schema = if index % 2 == 0 {
            json!({"type": "string", "enum": ["a"]})
        } else {
            record.clone()
        };
        documents.push(document(name, schema));
    }
    let built = build_documents(&documents);
    let rows: Rows = documents
        .iter()
        .map(|(name, _, schema)| {
            let text = if schema.has("enum") {
                r#""a""#
            } else {
                r#"{"kind":"a","settings":"b","toString":"c"}"#
            };
            (name.clone(), name.clone(), text.to_owned())
        })
        .collect();
    for answer in built.round_trips(&rows) {
        assert_eq!(answer["valid"], true, "{answer}");
    }
}

#[trace("TC-2663", "FR-195-AC-5")]
#[test]
fn a_name_no_type_can_take_is_refused() {
    for name in ["a b", "../x", "\u{dc}nit", "1a", ""] {
        let refused = csharp::plan("acme/probe", &[document(name, json!({"type": "string"}))]);
        assert!(refused.is_err(), "{name:?}");
    }
    let twins = [
        document("Name", json!({"type": "string"})),
        document("NAME", json!({"type": "string"})),
    ];
    assert!(csharp::plan("acme/probe", &twins).is_err());

    let mut ir: Value = serde_json::from_str(
        &fs::read_to_string(format!("{INSTANCES}/ir/presence.ir.json")).unwrap(),
    )
    .unwrap();
    ir["types"][0]["displayName"] = "a b".into();
    let scratch = tempfile::tempdir().unwrap();
    let out = scratch.path().join("csharp");
    let (success, manifest, _) = generate("csharp", &ir, &out);
    assert!(!success);
    assert_eq!(manifest["files"], json!([]));
    assert!(!out.exists());
}

#[trace("TC-2661", "NFR-045-AC-2", "FR-195-AC-6")]
#[test]
fn two_generations_are_byte_identical_and_match_the_golden_manifest() {
    let ir: Value = serde_json::from_str(
        &fs::read_to_string(format!("{INSTANCES}/ir/presence.ir.json")).unwrap(),
    )
    .unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let outputs: Vec<_> = ["first", "second"]
        .iter()
        .map(|name| {
            let out = scratch.path().join(name);
            let (success, _, manifest) = generate("csharp", &ir, &out);
            assert!(success, "{manifest}");
            let files: BTreeMap<_, _> = fs::read_dir(&out)
                .unwrap()
                .map(|entry| {
                    let path = entry.unwrap().path();
                    (
                        path.file_name().unwrap().to_owned(),
                        fs::read(path).unwrap(),
                    )
                })
                .collect();
            (manifest, files)
        })
        .collect();
    assert_eq!(outputs[0], outputs[1]);
    assert_eq!(outputs[0].0, GOLDEN_MANIFEST);
}

fn generate_schema(schema: &Value, port: u16) -> (Result<(), String>, usize) {
    let scratch = tempfile::tempdir().unwrap();
    let (input, out) = (scratch.path().join("in"), scratch.path().join("out"));
    fs::create_dir_all(&input).unwrap();
    fs::create_dir_all(&out).unwrap();
    fs::write(input.join("Holder.json"), schema.to_string()).unwrap();
    let id = "https://agent-ix.dev/schema/acme/probe/Holder.json";
    let specification = input.join("generation.config");
    fs::write(
        &specification,
        json!({"rootNamespace": "Ix.Probe", "outputPath": "../out",
            "typesToGenerate": [{"schemaFile": id, "outputRootTypeName": "Holder"}],
            "additionalFiles": [{"canonicalUri": id, "contentPath": "./Holder.json"}]})
        .to_string(),
    )
    .unwrap();
    let result = runner::corvusjson(&toolchain(), &specification, &out, port, Limits::default());
    (result, fs::read_dir(&out).unwrap().count())
}

#[trace("TC-2675", "NFR-045-AC-1")]
#[test]
fn an_outside_reference_is_refused_and_never_fetched() {
    let outside = json!({"type": "object",
        "properties": {"a": {"$ref": "https://agent-ix.dev/schema/x/Other.json"}}});
    let refused = csharp::plan("acme/probe", &[document("Holder", outside.clone())]);
    assert!(refused.unwrap_err().contains("names no document"));

    // Handed straight to the generator, its request reaches only the proxy.
    let (port, count) = trap();
    let (result, written) = generate_schema(&outside, port);
    assert!(result.is_err());
    assert_eq!(written, 0);
    assert!(count.load(Ordering::SeqCst) > 0, "the proxy was bypassed");

    let (port, count) = trap();
    let inside = json!({"type": "object", "properties": {"a": {"type": "string"}}});
    let (result, written) = generate_schema(&inside, port);
    result.unwrap();
    assert!(written > 0);
    assert_eq!(count.load(Ordering::SeqCst), 0);
}

#[trace("TC-2676", "FR-195-AC-7")]
#[test]
fn each_tool_reports_the_locked_version() {
    let toolchain = toolchain();
    let lock = Lock::parse(LOCK).unwrap();
    let locked = |name: &str| {
        lock.artifacts
            .iter()
            .find(|artifact| artifact.name == name)
            .unwrap()
            .version
            .clone()
    };
    let home = tempfile::tempdir().unwrap();
    let says = |args: &[&std::ffi::OsStr]| {
        let out = Command::new(&toolchain.dotnet)
            .args(args)
            .env_clear()
            .env("HOME", home.path())
            .envs(dotnet_environment(&toolchain, home.path(), CLOSED_PORT))
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    assert_eq!(says(&["--version".as_ref()]).trim(), locked("dotnet-sdk"));
    let generator = says(&[toolchain.generator.as_os_str(), "version".as_ref()]);
    assert!(
        generator.starts_with(&format!("Version: {} ", locked("corvus.json.cli"))),
        "{generator}"
    );
    let packages: Vec<_> = toolchain
        .runtime
        .iter()
        .map(|file| file.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    for name in ["corvus.text.json", "corvus.regex.ecma262", "nodatime"] {
        let file = format!("{name}.{}.nupkg", locked(name));
        assert!(packages.contains(&file), "{packages:?}");
    }
}
