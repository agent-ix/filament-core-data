//! The published Business release and fixed Business and Process commits of
//! main, packed and verified with the sources of their local Git repositories.
use super::{
    read,
    release::{codec, commit, only_file, release_command},
    successful, write, Value,
};
use ix_trace_rs::trace;
use serde_json::json;
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

/// Schema providers inside the compiler checkout.
const KERNEL: &str = "packages/semantic-core/generated/json-schema";
const RELATIONS: &str = "packages/semantic-core/relation-carrier/generated/json-schema";

/// The commits of main that the module tests pack.
const BUSINESS: &str = "962fadae694c96f86cae8cfeb65415f544772a86";
const PROCESS: &str = "311ee822e5d871f0fd2d1fd089d884c4b67406cf";
/// Commits of main of the other modules that the Schedule extraction reads.
const ISO: &str = "0542b718e8cd0ac3de40c31ed56c7bfc06547f82";
const ENTERPRISE: &str = "3764dec914bad8815ac8d5ad367b14be53362126";
/// Commit whose tree holds the semantic-core 0.4.4 schemas that Process refers to.
const CORE_044: &str = "0c557b802b2eac3448c275d1c6f6fd903f6da75f";

/// Records that a module does not supply, relative to its repository.
const RECORDS: &str = "native/records.json";

fn input(name: &str) -> PathBuf {
    PathBuf::from(env::var_os(name).unwrap_or_else(|| panic!("missing {name}")))
}

/// Write the semantic-core 0.4.4 schemas of this repository's history.
fn core_044_schemas(destination: &Path) {
    let git = || {
        let mut command = Command::new("git");
        command.arg("-C").arg(compiler_root());
        command
    };
    let directory = format!("{CORE_044}:packages/semantic-core/generated/json-schema");
    let listing = successful(git().args(["ls-tree", "--name-only", &directory]));
    fs::create_dir_all(destination).unwrap();
    for name in String::from_utf8(listing).unwrap().lines() {
        if name.ends_with(".json") {
            let blob = successful(git().arg("show").arg(format!("{directory}/{name}")));
            fs::write(destination.join(name), blob).unwrap();
        }
    }
}

fn compiler_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Write the tree of one commit of `repository` into `destination`.
fn export(repository: &Path, source: &str, destination: &Path) {
    let sources = tempfile::NamedTempFile::new().unwrap();
    successful(
        Command::new("git")
            .arg("-C")
            .arg(repository)
            .args(["archive", "--output"])
            .arg(sources.path())
            .arg(source),
    );
    successful(
        Command::new("tar")
            .arg("-xf")
            .arg(sources.path())
            .arg("-C")
            .arg(destination),
    );
}

/// One module at a fixed commit, its npm archive and the unpacked package.
struct Module {
    root: tempfile::TempDir,
    archive: PathBuf,
}

impl Module {
    /// Take the sources from `repository`, and the npm archive from
    /// `published` or else from a pack of those sources.
    fn stage(repository: &Path, source: &str, published: Option<PathBuf>) -> Self {
        let root = tempfile::tempdir().unwrap();
        let path = root.path();
        for directory in ["repository", "npm", "unpacked"] {
            fs::create_dir(path.join(directory)).unwrap();
        }
        export(repository, source, &path.join("repository"));
        let archive = published.unwrap_or_else(|| {
            // The module's own staging script reads a release tag from the
            // variable, and this pack is not a release.
            successful(
                Command::new("npm")
                    .args(["pack", "--pack-destination"])
                    .arg(path.join("npm"))
                    .current_dir(path.join("repository"))
                    .env_remove("GITHUB_REF_NAME"),
            );
            only_file(&path.join("npm"))
        });
        successful(
            Command::new("tar")
                .arg("-xzf")
                .arg(&archive)
                .arg("-C")
                .arg(path.join("unpacked")),
        );
        Self { root, archive }
    }

    fn repository(&self) -> PathBuf {
        self.root.path().join("repository")
    }

    fn package(&self) -> PathBuf {
        self.root.path().join("unpacked/package")
    }

    /// The names in one manifest registry, read without the compiler.
    fn registry(&self, name: &str) -> BTreeSet<String> {
        let manifest = fs::read_to_string(self.package().join("manifest.yaml")).unwrap();
        let manifest: Value = yaml_serde::from_str(&manifest).unwrap();
        let entries = manifest[name].as_array().map(Vec::as_slice);
        let names: Vec<_> = entries
            .unwrap_or_default()
            .iter()
            .map(|entry| entry["name"].as_str().unwrap().to_owned())
            .collect();
        let unique: BTreeSet<_> = names.iter().cloned().collect();
        assert_eq!(names.len(), unique.len(), "{name}");
        unique
    }

    fn lower(&self, version: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_module-declarations"));
        command
            .arg(self.package())
            .args(["--release-version", version]);
        command
    }

    /// Write the declaration inputs, then build and verify the bundle.
    fn qualify(&self, records: &Value, inputs: &Value) {
        let native = self.repository().join("native");
        fs::create_dir_all(&native).unwrap();
        write(&self.repository().join(RECORDS), records);
        write(&native.join("declarations.json"), inputs);
        commit(&self.repository());
        let bundle = self.root.path().join("bundle");
        for (step, flag) in [("build", "--out"), ("verify", "--bundle")] {
            successful(
                release_command(step, &self.repository(), &self.archive, codec())
                    .arg(flag)
                    .arg(&bundle),
            );
        }
    }
}

/// Require exactly the manifest's entries in the lowered declarations.
fn assert_registered(module: &Module, declarations: &Value) {
    let bindings = declarations["bindings"].as_object().unwrap();
    for registry in ["artifact_types", "object_types"] {
        let mapped: BTreeSet<_> = bindings
            .get(registry)
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|entries| entries.keys().cloned())
            .collect();
        assert_eq!(mapped, module.registry(registry), "{registry}");
    }
    assert!(bindings
        .keys()
        .all(|name| ["artifact_types", "object_types"].contains(&name.as_str())));
}

#[trace(
    "TC-1962",
    "TC-1963",
    "FR-155-AC-1",
    "FR-155-AC-4",
    "FR-155-AC-5",
    "FR-155-AC-6",
    "FR-191-AC-4",
    "FR-191-AC-5"
)]
#[test]
fn business_release_qualifies() {
    let module = Module::stage(
        &input("PLAT2235_BUSINESS"),
        "ecfd4b5d19a1cd770af9c54de0d0208452fed60d",
        Some(input("PLAT2235_BUSINESS_ARCHIVE")),
    );
    let package = read(&module.package().join("package.json"));
    assert_eq!(package["version"], "0.15.0");
    // The TypeSpec source of this release does not compile with TypeSpec 1.19.0,
    // so only the test of main compares the two frontends.
    qualify_business(&module, "0.15.0");
}

#[trace(
    "TC-1962",
    "TC-1963",
    "FR-155-AC-1",
    "FR-155-AC-2",
    "FR-155-AC-4",
    "FR-155-AC-5",
    "FR-155-AC-6",
    "FR-191-AC-4",
    "FR-191-AC-5"
)]
#[test]
fn business_main_qualifies() {
    let module = Module::stage(&input("PLAT2235_BUSINESS"), BUSINESS, None);
    // No release has this version.
    let package = qualify_business(&module, "0.16.0");
    compare_frontends(&module, "0.16.0", &package);
}

/// Qualify one Business module and return its lowered declarations.
fn qualify_business(module: &Module, release: &str) -> Vec<u8> {
    let released_core = released_core();
    let package = read(&module.package().join("package.json"));
    assert_eq!(package["name"], "@agent-ix/spec-objects-business");
    let objects = module.registry("object_types");
    assert_eq!(objects.len(), 14);
    assert!(module.registry("artifact_types").is_empty());

    let compiler = compiler_root();
    let providers = [
        compiler.join(RELATIONS),
        released_core.join("generated/json-schema"),
    ];
    let package = successful(module.lower(release).args(&providers));
    let declarations: Value = serde_json::from_slice(&package).unwrap();
    assert_registered(module, &declarations);
    assert_eq!(declarations["ir"]["package"]["version"], release);
    assert_eq!(declarations["ir"]["source"]["version"], "0.12.0");
    assert_eq!(
        declarations["providers"]["Core0V4V5FieldDecl"],
        "https://schemas.agent-ix.org/semantic-core/0.4.5/FieldDecl.json"
    );

    let provider = "native/semantic-core";
    fs::create_dir_all(module.repository().join("native")).unwrap();
    successful(
        Command::new("cp")
            .arg("-R")
            .arg(&providers[1])
            .arg(module.repository().join(provider)),
    );
    let samples: serde_json::Map<_, _> = objects
        .iter()
        .map(|name| (name.clone(), json!({"record":format!("{RECORDS}#/{name}")})))
        .collect();
    let mut records: Value = serde_json::from_str(include_str!("business.json")).unwrap();
    records["schedule"] = extracted_schedule(module);
    module.qualify(
        &records,
        &json!({
            "providers":{"module":[provider],"compiler":[RELATIONS]},
            "samples":{"object_types":samples}
        }),
    );
    package
}

/// The semantic-core 0.4.5 schemas that the installed Business schemas name.
fn released_core() -> PathBuf {
    let core = input("PLAT2235_CORE");
    assert_eq!(read(&core.join("package.json"))["version"], "0.4.5");
    core
}

/// Require the TypeSpec frontend to lower Business to the same declarations as
/// its JSON Schemas, given as `package`.
fn compare_frontends(module: &Module, release: &str, package: &[u8]) {
    // The installed schemas of Business refer to semantic-core 0.4.5. Its peer
    // is an older TypeSpec, so the TypeSpec frontend takes a build of this tree.
    let released_core = released_core();
    let core = input("PLAT2235_CORE_SOURCE");
    assert_eq!(read(&core.join("package.json"))["version"], "0.4.6");
    let compiler = compiler_root();
    let typespec = |namespace: &str| {
        let mut command = module.lower(release);
        command
            .current_dir(module.root.path())
            .arg("--typespec")
            .arg(module.repository().join("typespec/main.tsp"))
            .arg(core.join("main.tsp"))
            .arg(namespace)
            .arg(compiler.join(KERNEL))
            .arg(compiler.join(RELATIONS))
            .arg(core.join("generated/json-schema"));
        command
    };
    let source = successful(&mut typespec("AgentIx.SpecObjects.Business"));
    let source = String::from_utf8(source).unwrap();
    assert!(source.contains("semantic-core/0.4.6/FieldDecl.json"));
    let source = source
        .replace("semantic-core/0.4.6/", "semantic-core/0.4.5/")
        .replace("Core0V4V6", "Core0V4V5");
    assert!(
        merged_types(source.as_bytes()) == merged_types(package),
        "Business frontends differ in more than the semantic-core version"
    );
    // The published package names an older TypeSpec, and the frontend says so.
    let mut released = module.lower(release);
    released
        .arg("--typespec")
        .arg(module.repository().join("typespec/main.tsp"))
        .arg(released_core.join("main.tsp"))
        .arg("AgentIx.SpecObjects.Business");
    for (mut command, reason) in [
        (typespec("AgentIx.Other"), "missing module namespace"),
        (released, "semantic-core 0.4.5 is for TypeSpec 1.15.0"),
    ] {
        let output = command.output().unwrap();
        let report = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success() && output.stdout.is_empty());
        assert!(report.contains(reason), "{report}");
    }
}

/// Declarations with identical types merged and the types in identity order.
///
/// The TypeSpec frontend reads TypeSpec declarations at semantic-core 0.4.6 and
/// the other module schemas at 0.4.5, so a type both name is declared once per
/// version until the version is rewritten.
fn merged_types(declarations: &[u8]) -> Value {
    let mut declarations: Value = serde_json::from_slice(declarations).unwrap();
    let types = declarations["ir"]["types"].as_array_mut().unwrap();
    types.sort_by(|left, right| left["identity"].as_str().cmp(&right["identity"].as_str()));
    types.dedup();
    declarations
}

/// The record that Quire extracts from the `schedule.md` fixture of the staged
/// Business sources.
fn extracted_schedule(business: &Module) -> Value {
    let stage = tempfile::tempdir().unwrap();
    let staged = |variable: &str, source: &str, directory: &str| {
        let destination = stage.path().join(directory);
        fs::create_dir(&destination).unwrap();
        export(&input(variable), source, &destination);
        destination
    };
    let iso = staged("PLAT2235_ISO", ISO, "iso");
    let process = staged("PLAT2235_PROCESS", PROCESS, "process");
    let enterprise = staged("PLAT2235_ENTERPRISE", ENTERPRISE, "enterprise");
    let fixtures = business.repository().join("tests/fixtures/valid");
    let corpus = |repository: &str, directory: &str| {
        format!(
            "agent-ix/{repository}={}",
            fixtures.join(directory).display()
        )
    };
    let output = successful(
        Command::new(input("PLAT2235_QUIRE"))
            .args(["--diagnostics-format", "json", "extract"])
            .arg(fixtures.join("business/spec/schedule.md"))
            .arg("--semantic")
            .arg("--module")
            .arg(iso.join("spec_artifacts_iso"))
            .arg("--module")
            .arg(process.join("spec_artifacts_process"))
            .arg("--module")
            .arg(enterprise.join("spec_objects_enterprise"))
            .arg("--module")
            .arg(business.repository().join("spec_objects_business"))
            .arg("--repo")
            .arg(corpus("spec-objects-business", "business"))
            .arg("--repo")
            .arg(corpus("spec-artifacts-process", "process")),
    );
    let extraction: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(extraction["engine"]["cli"], "0.58.0");
    assert_eq!(extraction["engine"]["engine"], "0.72.0");
    let records = extraction["extraction"]["records"].as_array().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["id"], "schedule_001");
    assert_eq!(records[0]["type"], "schedule");
    let semantic = &extraction["semantic"];
    assert_eq!(semantic["package"], "agent-ix/spec-objects-business");
    assert_eq!(semantic["diagnostics"], json!([]));
    assert!(semantic["recordSources"]
        .as_array()
        .unwrap()
        .iter()
        .any(|source| source["key"] == "time_basis"
            && source["sourceSpan"]["path"] == "spec/schedule.md"
            && source["sourceSpan"]["sourceIdentity"]
                == "ix://agent-ix/spec-objects-business/spec"));
    assert_eq!(semantic["record"]["time_basis"], "local-recurrence");
    semantic["record"].clone()
}

#[trace(
    "TC-1962",
    "TC-1963",
    "FR-155-AC-1",
    "FR-155-AC-4",
    "FR-155-AC-5",
    "FR-155-AC-6",
    "FR-055-AC-2",
    "FR-191-AC-4",
    "FR-191-AC-5"
)]
#[test]
fn process_module_qualifies() {
    let module = Module::stage(&input("PLAT2235_PROCESS"), PROCESS, None);
    let artifacts = module.registry("artifact_types");
    assert_eq!(artifacts.len(), 19);
    assert_eq!(
        module.registry("object_types"),
        BTreeSet::from(["standard".to_owned()])
    );
    let core = "native/semantic-core-044";
    core_044_schemas(&module.repository().join(core));
    let package = successful(module.lower("0.45.0").arg(module.repository().join(core)));
    let declarations: Value = serde_json::from_slice(&package).unwrap();
    assert_registered(&module, &declarations);
    assert_eq!(
        declarations["bindings"]["artifact_types"]["Standard"],
        "ArtifactStandard"
    );
    assert_eq!(
        declarations["bindings"]["object_types"]["standard"],
        "ObjectStandard"
    );
    assert_eq!(declarations["rust_names"]["ArtifactADR"], "ArtifactAdr");

    let examples = "spec_artifacts_process/examples";
    let mut comparator = read(
        &module
            .repository()
            .join(examples)
            .join("RoleSpec.record.json"),
    );
    comparator["evaluations"][0]["comparator"] = json!("??");
    let mut records: Value = serde_json::from_str(include_str!("process.json")).unwrap();
    records["unknownComparator"] = comparator;
    let samples: serde_json::Map<_, _> = artifacts
        .iter()
        .map(|name| {
            let sample = match name.as_str() {
                "SignedArtifactManifest" => json!({"record":format!("{RECORDS}#/{name}")}),
                "RoleSpec" => json!({
                    "record":format!("{examples}/{name}.record.json"),
                    "refused":[format!("{RECORDS}#/unknownComparator")]
                }),
                _ => json!({"record":format!("{examples}/{name}.record.json")}),
            };
            (name.clone(), sample)
        })
        .collect();
    module.qualify(
        &records,
        &json!({
            "providers":{"module":[core]},
            "samples":{
                "artifact_types":samples,
                "object_types":{"standard":{"record":format!("{RECORDS}#/standard")}}
            }
        }),
    );
}
