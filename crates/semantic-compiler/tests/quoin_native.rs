//! Offline Quoin Markdown and generated native model qualification.
#[path = "quoin_native/exchange.rs"]
mod exchange;
#[path = "quoin_native/mapping.rs"]
mod mapping;
#[path = "quoin_native/native.rs"]
mod native;

use ix_trace_rs::{implements, trace};
use jsonschema::{Draft, Registry, Validator};
use mapping::{Loss, Mapping, Source};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

const QUOIN: &str = "5fde4dcf5e7050f5df9fca116c2cd67cac68a597";
const ISO: &str = "093ec4b065c571b9992708eeaebe1c766451b456";
const CORE: &str = "6e2c98fca5d0d63a1226b75fc088cacee2259a87";
const INCOMPATIBLE_CORE: &str = "0ad0da1c3cf7cb09b5bffc59a2a51e10ec038c82";
const ISO_PACKAGE: &str = "agent-ix/spec-artifacts-iso";
const ISO_VERSION: &str = "0.3.0";
const ISO_RELEASE: &str = "0.30.0";
const PROVIDER: &str = "https://schemas.agent-ix.org/semantic-core/0.3.3/ClauseRef.json";
const QUOIN_SCOPE: &str = "agent-ix/quoin";
const LEAN_SCOPE: &str = "agent-ix/quoin#docs/examples/lean-proofs";
const LEAN_ROOT: &str = "docs/examples/lean-proofs";
const LEAN_FR: &str = "spec/FR-001-reverse-empty-list.md";
const QUOIN_FR: &str = "spec/functional/FR-135-requirements-mapping-matrix-view.md";
const CLI_FR: &str = "spec/functional/FR-001-parse-command-line.md";
const ISO_ROOT: &str = "spec_artifacts_iso";
const CORE_SCHEMAS: &str = "packages/semantic-core/generated/json-schema";

fn configured(name: &str) -> PathBuf {
    env::var_os(name)
        .unwrap_or_else(|| panic!("set {name} as described in docs/module-declarations.md"))
        .into()
}

fn successful(command: &mut Command) -> Vec<u8> {
    let output = invoke(command);
    assert!(
        output.status.success(),
        "{command:?}\n{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    output.stdout
}

fn invoke(command: &mut Command) -> Output {
    command
        .output()
        .unwrap_or_else(|error| panic!("{command:?}: {error}"))
}

fn read_json(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap()
}

fn write(path: &Path, bytes: impl AsRef<[u8]>) {
    fs::write(path, bytes).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
}

struct Tree {
    repo: PathBuf,
    revision: &'static str,
}

#[implements("FR-180-AC-1")]
impl Tree {
    fn new(repo: PathBuf, revision: &'static str) -> Self {
        let tree = Self { repo, revision };
        let verified = successful(tree.git().args([
            "rev-parse",
            "--verify",
            &format!("{revision}^{{commit}}"),
        ]));
        assert_eq!(std::str::from_utf8(&verified).unwrap().trim(), revision);
        tree
    }

    fn git(&self) -> Command {
        let mut command = Command::new("git");
        command
            .arg("--no-replace-objects")
            .arg("--no-lazy-fetch")
            .arg("-C")
            .arg(&self.repo);
        command
    }

    fn blob(&self, path: &str) -> Vec<u8> {
        successful(
            self.git()
                .args(["show", &format!("{}:{path}", self.revision)]),
        )
    }

    fn text(&self, path: &str) -> String {
        String::from_utf8(self.blob(path)).unwrap()
    }

    fn schemas(&self, path: &str, destination: &Path) -> Vec<Value> {
        let listing = successful(self.git().args([
            "ls-tree",
            "--name-only",
            "-z",
            &format!("{}:{path}", self.revision),
        ]));
        fs::create_dir_all(destination).unwrap();
        let docs: Vec<_> = listing
            .split(|byte| *byte == 0)
            .filter_map(|entry| {
                let name = std::str::from_utf8(entry).unwrap();
                if !name.ends_with(".json") {
                    return None;
                }
                let bytes = self.blob(&format!("{path}/{name}"));
                write(&destination.join(name), &bytes);
                Some(read_json(&bytes))
            })
            .collect();
        assert!(!docs.is_empty(), "no schemas at {}:{path}", self.revision);
        docs
    }
}

struct InstalledModule {
    iso: Tree,
    root: PathBuf,
    manifest: Value,
    mapping: Value,
    declarations: Value,
    schemas: Registry<'static>,
}

#[implements("FR-180-AC-1")]
impl InstalledModule {
    fn stage(workspace: &Path, scratch: &Path) -> Self {
        let iso = Tree::new(configured("PLAT2354_ISO"), ISO);
        let core = Tree::new(workspace.to_owned(), CORE);
        let root = scratch.join("iso-input");
        let providers = scratch.join("core-input");
        let mut documents = iso.schemas(&format!("{ISO_ROOT}/schemas"), &root.join("schemas"));
        let provider_docs = core.schemas(CORE_SCHEMAS, &providers);
        let manifest_bytes = iso.blob(&format!("{ISO_ROOT}/manifest.yaml"));
        write(&root.join("manifest.yaml"), &manifest_bytes);
        let manifest = yaml_serde::from_slice(&manifest_bytes).unwrap();
        let mapping =
            yaml_serde::from_slice(&iso.blob(&format!("{ISO_ROOT}/mappings.yaml"))).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_module-declarations"));
        command.arg(&root).args(["--release-version", ISO_RELEASE]);
        let missing = invoke(&mut command);
        assert!(!missing.status.success() && missing.stdout.is_empty());
        assert!(
            String::from_utf8_lossy(&missing.stderr).contains(PROVIDER)
                || String::from_utf8_lossy(&missing.stderr).contains("/semantic-core/0.3.3/")
        );
        let mixed = invoke(command.arg(&providers).arg(&providers));
        assert!(!mixed.status.success() && mixed.stdout.is_empty());
        assert!(String::from_utf8_lossy(&mixed.stderr).contains("duplicate schema"));
        let incompatible = scratch.join("incompatible-core-input");
        let incompatible_docs =
            Tree::new(workspace.to_owned(), INCOMPATIBLE_CORE).schemas(CORE_SCHEMAS, &incompatible);
        assert!(incompatible_docs.iter().any(|document| {
            document["$id"] == "https://schemas.agent-ix.org/semantic-core/0.4.4/ClauseRef.json"
        }));
        let wrong_provider = invoke(
            Command::new(env!("CARGO_BIN_EXE_module-declarations"))
                .arg(&root)
                .args(["--release-version", ISO_RELEASE])
                .arg(&incompatible),
        );
        let diagnostic = String::from_utf8_lossy(&wrong_provider.stderr);
        assert!(!wrong_provider.status.success() && wrong_provider.stdout.is_empty());
        assert!(
            diagnostic.contains("manifest.yaml/artifact_types/0 (FR)")
                && diagnostic.contains("schemas/FR.json/properties/invariants")
                && diagnostic.contains(&format!("unresolved schema {PROVIDER}")),
            "{diagnostic}"
        );
        let declarations = read_json(&successful(
            Command::new(env!("CARGO_BIN_EXE_module-declarations"))
                .arg(&root)
                .args(["--release-version", ISO_RELEASE])
                .arg(&providers),
        ));
        assert_eq!(declarations["ir"]["package"]["identity"], ISO_PACKAGE);
        assert_eq!(declarations["ir"]["package"]["version"], ISO_RELEASE);
        assert_eq!(declarations["ir"]["source"]["version"], ISO_VERSION);
        assert!(declarations["providers"]
            .as_object()
            .unwrap()
            .values()
            .any(|id| id == PROVIDER));
        documents.extend(provider_docs);
        let mut registry = Registry::new();
        for document in documents {
            if let Some(id) = document["$id"].as_str() {
                registry = registry
                    .add(id, Draft::Draft202012.create_resource(document.clone()))
                    .unwrap();
            }
        }
        let schemas = registry.prepare().unwrap();
        Self {
            iso,
            root,
            manifest,
            mapping,
            declarations,
            schemas,
        }
    }

    fn schema(&self, file: &str) -> Value {
        read_json(&fs::read(self.root.join("schemas").join(file)).unwrap())
    }

    fn validator(&self, schema: &Value) -> Validator {
        jsonschema::draft202012::options()
            .with_registry(&self.schemas)
            .build(schema)
            .unwrap()
    }

    fn binding(&self, registry_name: &str) -> native::Binding {
        let export = self.declarations["bindings"]["artifact_types"][registry_name]
            .as_str()
            .unwrap();
        let identity = format!("ix://{ISO_PACKAGE}/{export}");
        assert_eq!(
            self.declarations["ir"]["types"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|node| {
                    node["kind"] == "record"
                        && node["displayName"] == export
                        && node["identity"] == identity
                })
                .count(),
            1,
            "{registry_name}: ambiguous declaration"
        );
        native::Binding {
            display: export.to_owned(),
            rust: self.declarations["rust_names"][export]
                .as_str()
                .unwrap()
                .into(),
            identity,
        }
    }
}

fn artifact_id(markdown: &str) -> String {
    let header = quire_rs::parser::parse_header(markdown).unwrap();
    assert_eq!(header.type_.as_deref(), Some("FR"));
    header.id
}

fn scoped_catalog(quoin: &Tree) -> BTreeMap<String, String> {
    [
        ("FR-046", "spec/functional/FR-046-clause-discharge.md"),
        (
            "FR-133",
            "spec/functional/FR-133-discharge-facts-in-the-evidence-store.md",
        ),
        ("FR-001", CLI_FR),
    ]
    .into_iter()
    .map(|(expected, path)| {
        let id = artifact_id(&quoin.text(path));
        assert_eq!(id, expected);
        (format!("ix://{QUOIN_SCOPE}/{id}"), id)
    })
    .collect()
}

#[implements("FR-181-AC-1", "FR-181-AC-2", "FR-182-AC-1", "FR-182-AC-2")]
fn check_mappings(
    mapper: &Mapping<'_>,
    lean: &Source<'_>,
    quoin: &Source<'_>,
    validator: &Validator,
) -> [Value; 3] {
    let lean_projection = mapper.project(lean, None).unwrap();
    let fr_projection = mapper.project(quoin, None).unwrap();
    assert_eq!(lean_projection.source.as_bytes(), lean.text.as_bytes());
    assert_eq!(fr_projection.source.as_bytes(), quoin.text.as_bytes());
    assert!(lean_projection.losses.is_empty());
    assert_eq!(
        fr_projection.losses,
        [
            Loss {
                locus: "Rationale".into(),
                line: 30,
                reason: "unmapped Markdown section"
            },
            Loss {
                locus: "Constraints".into(),
                line: 94,
                reason: "constraints outside qualified typed-table mapping"
            },
        ]
    );

    let lean_record = lean_projection.record;
    let fr_record = fr_projection.record;
    assert_eq!(
        lean_record,
        json!({
            "acceptanceCriteria": [{"id":"FR-001-AC-1","criteria":"Reversing an empty list returns an empty list.",
            "line":17,"verification":{"method":"Analysis","testRefs":[]}}],
            "description":{"startLine":9,"endLine":12,"text":"\nWhen the system reverses an empty list, the system SHALL return an empty list.\n\n"},
            "dependencies":{"startLine":19,"endLine":21,"text":"\nThe proof uses Lean's standard list definition.\n"},
            "id":"FR-001","title":"Reverse an empty list","type":"FR","relationships":[],
            "provenance":{"path":LEAN_FR,"digest":"sha256:585fd294cf7e90677910ae7221978e41fa0667e956bfe3aeca2ef751fb063b92"},
        })
    );
    assert_eq!(fr_record["id"], "FR-135");
    assert_eq!(
        fr_record["title"],
        "Requirements mapping matrix view over the discharge report"
    );
    assert_eq!(
        fr_record["provenance"],
        json!({
            "path":QUOIN_FR,"digest":"sha256:01599afcf52c701327d4e9b43157b85a68dc539eb28d9017358c98177c8dabd2",
        })
    );
    for (key, start, end) in [
        ("description", 14, 29),
        ("behavior", 37, 93),
        ("dependencies", 112, 116),
    ] {
        let expected = quoin
            .text
            .split_inclusive('\n')
            .skip(start)
            .take(end - start)
            .collect::<String>();
        assert_eq!(
            fr_record[key],
            json!({"startLine":start,"endLine":end,"text":expected}),
            "{key}"
        );
    }
    let rows = fr_record["acceptanceCriteria"].as_array().unwrap();
    assert_eq!(rows.len(), 8);
    let authored: Vec<_> = quoin.text.lines().skip(102).take(8).collect();
    for (index, (row, raw)) in rows.iter().zip(authored).enumerate() {
        let id = format!("FR-135-AC-{}", index + 1);
        let expected = raw
            .strip_prefix(&format!("| {id} | "))
            .and_then(|text| text.strip_suffix(" | Test |"))
            .expect("pinned FR-135 row syntax");
        assert_eq!(row["id"], id);
        assert_eq!(row["line"], 103 + index);
        assert_eq!(row["verification"], json!({"method":"Test","testRefs":[]}));
        assert_eq!(row["criteria"], expected, "{id} complete criterion text");
    }
    assert_eq!(
        fr_record["relationships"],
        json!([
            {"type":"extends","target":"ix://agent-ix/quoin/FR-046"},
            {"type":"extends","target":"ix://agent-ix/quoin/FR-133"},
        ])
    );
    assert!(fr_record.get("softwareSafetyClass").is_none());
    assert!(fr_record.get("constraints").is_none());

    let changed = quoin
        .text
        .replacen(
            "type: FR\n",
            "type: FR\nsoftware_safety_class: class-1\n",
            1,
        )
        .replacen(
            "    type: \"extends\"\n",
            "    type: \"extends\"\n    cardinality: \"1:N\"\n",
            1,
        )
        .replacen(" | Test |", " | Test (TC-42, TC-7) |", 1);
    fn control(text: &str) -> Source<'_> {
        Source {
            scope: QUOIN_SCOPE,
            path: "control/FR-135.md",
            text,
        }
    }
    let projected = mapper.project(&control(&changed), None).unwrap().record;
    assert_eq!(projected["softwareSafetyClass"], "class-1");
    assert!(projected.get("software_safety_class").is_none());
    assert_eq!(projected["relationships"][0]["cardinality"], "1:N");
    assert!(projected["relationships"][1].get("cardinality").is_none());
    assert_eq!(
        projected["acceptanceCriteria"][0]["verification"],
        json!({
            "method":"Test","annotation":"TC-42, TC-7","testRefs":["TC-42","TC-7"]
        })
    );
    for (cell, expected) in [
        (
            "Analysis (legacy",
            json!({"method":"Analysis (legacy","testRefs":[]}),
        ),
        (
            "Test ( TC-42 (legacy TC-7) ) trailing TC-19",
            json!({"method":"Test","annotation":" TC-42 (legacy TC-7) ","testRefs":["TC-42","TC-7"]}),
        ),
    ] {
        let text = quoin.text.replacen(" | Test |", &format!(" | {cell} |"), 1);
        let record = mapper.project(&control(&text), None).unwrap().record;
        validator.validate(&record).unwrap();
        assert_eq!(
            record["acceptanceCriteria"][0]["verification"], expected,
            "{cell}"
        );
    }
    for (text, expected) in [
        (
            changed.replacen("type: FR\n", "type: FR\nsoftwareSafetyClass: class-1\n", 1),
            "alias collision",
        ),
        (
            changed.replacen("| --- | --- | --- |", "| --- |", 1),
            "malformed acceptance separator",
        ),
        (
            changed.replacen(
                "| ID | Criteria | Verification |",
                "| ID | Criteria | Verification | Extra |",
                1,
            ),
            "malformed acceptance table",
        ),
        (
            changed.replacen(
                " | Test (TC-42, TC-7) |",
                " | Test (TC-42, TC-7) | extra |",
                1,
            ),
            "malformed acceptance row",
        ),
        (
            changed.replacen("FR-135-AC-2", "FR-135-AC-1", 1),
            "invalid or repeated criterion",
        ),
        (
            changed.replacen("ix://agent-ix/quoin/FR-046", "ix://other/quoin/FR-046", 1),
            "unresolved scoped relationship",
        ),
        (
            changed.replacen(
                "ix://agent-ix/quoin/FR-046",
                "ix://agent-ix/quoin/FR-999",
                1,
            ),
            "unresolved scoped relationship",
        ),
        (
            changed.replacen(
                "relationships:\n",
                "relationships: null\nformer_relationships:\n",
                1,
            ),
            "relationships must be an array",
        ),
    ] {
        assert!(
            mapper
                .project(&control(&text), None)
                .unwrap_err()
                .contains(expected),
            "{expected}"
        );
    }
    for record in [&lean_record, &fr_record, &projected] {
        validator.validate(record).unwrap();
    }
    let mut schema_only = lean_record.clone();
    schema_only["provenance"]["digest"] = json!("sha256:short");
    assert!(!validator.is_valid(&schema_only));
    [lean_record, fr_record, projected]
}

#[trace(
    "TC-2510",
    "TC-2511",
    "TC-2512",
    "TC-2513",
    "TC-2514",
    "TC-2515",
    "TC-2516",
    "TC-2517",
    "FR-180-AC-1",
    "FR-181-AC-1",
    "FR-181-AC-2",
    "FR-182-AC-1",
    "FR-182-AC-2",
    "FR-183-AC-1",
    "FR-183-AC-2",
    "FR-066-AC-39",
    "FR-184-AC-1",
    "FR-184-AC-2"
)]
#[test]
fn pinned_quoin_markdown_crosses_all_native_profiles() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let scratch = tempfile::tempdir().unwrap();
    let module = InstalledModule::stage(&workspace, scratch.path());
    let fr_schema = module.schema("FR.json");
    let validator = module.validator(&fr_schema);
    let quoin = Tree::new(configured("PLAT2354_QUOIN"), QUOIN);
    let missing = invoke(quoin.git().args(["show", &format!("{QUOIN}:missing.md")]));
    assert!(!missing.status.success() && missing.stdout.is_empty());
    let catalog = scoped_catalog(&quoin);
    let lean_doc = quoin.text(&format!("{LEAN_ROOT}/{LEAN_FR}"));
    let fr_doc = quoin.text(QUOIN_FR);
    let lean = Source {
        scope: LEAN_SCOPE,
        path: LEAN_FR,
        text: &lean_doc,
    };
    let fr = Source {
        scope: QUOIN_SCOPE,
        path: QUOIN_FR,
        text: &fr_doc,
    };
    assert_eq!(
        artifact_id(lean.text),
        catalog["ix://agent-ix/quoin/FR-001"]
    );
    assert_ne!(
        exchange::artifact_key(&lean, "FR-001"),
        (QUOIN_SCOPE, "FR-001")
    );

    let mapper = Mapping::new(&module.mapping, &module.manifest, &fr_schema, &catalog).unwrap();
    let [lean_record, fr_record, populated] = check_mappings(&mapper, &lean, &fr, &validator);
    let mut master = read_json(&module.iso.blob(&format!(
        "{ISO_ROOT}/examples/master-requirements.record.json"
    )));
    let mut explicit = master.clone();
    master
        .as_object_mut()
        .unwrap()
        .remove("implementationLanguage");
    explicit["implementationLanguage"] = Value::Null;
    let master_schema = module.schema("MasterRequirements.json");
    let master_validator = module.validator(&master_schema);
    master_validator.validate(&master).unwrap();
    master_validator.validate(&explicit).unwrap();

    exchange::qualify(
        &workspace,
        scratch.path(),
        &module,
        &catalog,
        [
            exchange::Case::authored("lean", &lean, lean_record),
            exchange::Case::authored("fr135", &fr, fr_record),
            exchange::Case::control("populated", native::Kind::Fr, populated),
            exchange::Case::control("omitted", native::Kind::Master, master),
            exchange::Case::control("explicit", native::Kind::Master, explicit),
            exchange::Case::control(
                "exact",
                native::Kind::Exact,
                json!({
                    "wide":"9007199254740993","amount":"1.000000000000000000000000001"
                }),
            ),
        ],
    );
}
