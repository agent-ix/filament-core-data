//! The npm archive, its registry record, and the declarations inside it.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use agent_ix_semantic_ir::diag::is_relative_wire_path;
use base64::{engine::general_purpose::STANDARD, Engine};
use ix_trace_rs::implements;
use jsonschema::{Draft, Registry, Validator};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha512};

use super::compiler::{checkout, sha256, Installation};
use super::{
    read, record, refuse, unpack, ArchiveSource, Check, DeclarationInputs, ModuleSource, Origin,
    Provenance, Refusal, Release, Result, INPUTS,
};
use crate::frontend::module::{schema_documents, Declarations, Module};
use crate::package_version::release_part;

/// Read the module's declaration inputs.
pub(super) fn inputs(repository: &Path) -> Result<DeclarationInputs> {
    record::load(&repository.join(INPUTS))
}

/// Read one referenced JSON value of the module repository.
pub(super) fn sample(repository: &Path, reference: &str) -> Result<Value> {
    let (file, pointer) = reference.split_once('#').unwrap_or((reference, ""));
    if !is_relative_wire_path(file) {
        return Err(Refusal::new(
            Check::Sample,
            format!("{reference} is not a file in the module repository"),
        ));
    }
    let document: Value = serde_json::from_slice(&read(&repository.join(file))?)
        .map_err(refuse(Check::Sample, reference))?;
    document
        .pointer(pointer)
        .cloned()
        .ok_or_else(|| Refusal::new(Check::Sample, format!("{reference} selects no value")))
}

/// The declarations of one module under one release version.
pub(super) struct Declared {
    pub(super) declarations: Declarations,
    schemas: BTreeMap<String, BTreeMap<String, Value>>,
    registry: Registry<'static>,
}

impl Declared {
    /// Lower the manifest and schemas of an installed module directory.
    #[implements("FR-191-AC-1")]
    pub(super) fn open(
        root: &Path,
        release: &str,
        repository: &Path,
        compiler: &Path,
        inputs: &DeclarationInputs,
    ) -> Result<Self> {
        let path = root.join("manifest.yaml");
        let manifest = fs::read_to_string(&path).map_err(refuse(Check::Input, path.display()))?;
        let schemas = |directory: &Path| {
            schema_documents(directory).map_err(refuse(Check::Input, "module schemas"))
        };
        let documents = schemas(&root.join("schemas"))?;
        let mut imports = Vec::new();
        for (base, directories) in [
            (repository, &inputs.providers.module),
            (compiler, &inputs.providers.compiler),
        ] {
            for directory in directories {
                imports.extend(schemas(&base.join(directory))?.into_values());
            }
        }
        let module = Module {
            manifest: &manifest,
            release,
            documents: &documents,
            imports: &imports,
        };
        let declarations = module
            .lower()
            .map_err(|error| Refusal::new(Check::Generation, error))?;
        let schemas = module
            .record_schemas()
            .map_err(|error| Refusal::new(Check::Generation, error))?;
        let mut registry = Registry::new();
        for document in documents.into_values().chain(imports) {
            let Some(id) = document["$id"].as_str().map(str::to_owned) else {
                continue;
            };
            registry = registry
                .add(id.clone(), Draft::Draft202012.create_resource(document))
                .map_err(refuse(Check::Input, id))?;
        }
        let registry = registry
            .prepare()
            .map_err(refuse(Check::Input, "module schemas"))?;
        Ok(Self {
            declarations,
            schemas,
            registry,
        })
    }

    pub(super) fn package(&self) -> &str {
        self.text("/package/identity")
    }

    pub(super) fn release(&self) -> &str {
        self.text("/package/version")
    }

    /// Lowering always writes these members as strings.
    fn text(&self, pointer: &str) -> &str {
        self.declarations
            .ir
            .pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
    }

    /// The record schema of a declaration and its validator.
    pub(super) fn schema(&self, registry: &str, entry: &str) -> Result<(&Value, Validator)> {
        let subject = format!("{registry} {entry}");
        let schema = self
            .schemas
            .get(registry)
            .and_then(|entries| entries.get(entry))
            .ok_or_else(|| Refusal::new(Check::Inventory, format!("{subject} has no schema")))?;
        let validator = jsonschema::draft202012::options()
            .with_registry(&self.registry)
            .build(schema)
            .map_err(refuse(Check::Input, subject))?;
        Ok((schema, validator))
    }
}

/// The members this tool uses from `npm view <package>@<version> --json`. The
/// registry owns that document, so other members are ignored.
#[derive(Deserialize)]
struct RegistryRecord {
    name: String,
    version: String,
    #[serde(rename = "gitHead")]
    commit: Option<String>,
    dist: Distribution,
}

#[derive(Deserialize)]
struct Distribution {
    integrity: String,
    tarball: String,
}

/// The members this tool uses from the archive's `package.json`.
#[derive(Deserialize)]
struct NpmManifest {
    name: String,
    version: String,
}

/// One module release opened from its npm archive.
pub(super) struct Opened {
    pub(super) module: Declared,
    pub(super) inputs: DeclarationInputs,
    pub(super) provenance: Provenance,
}

/// Check where the npm archive came from, then lower its declarations.
#[implements("FR-191-AC-2", "FR-191-AC-7")]
pub(super) fn open(release: &Release<'_>, compiler: &Installation, work: &Path) -> Result<Opened> {
    let refusal = |detail: String| Err(Refusal::new(Check::Source, detail));
    let bytes = read(release.archive)?;
    let integrity = format!("sha512-{}", STANDARD.encode(Sha512::digest(&bytes)));
    let record = release
        .registry
        .map(|path| {
            serde_json::from_slice::<RegistryRecord>(&read(path)?)
                .map_err(refuse(Check::Source, path.display()))
        })
        .transpose()?;
    if let Some(record) = &record {
        if !record
            .dist
            .integrity
            .split_whitespace()
            .any(|value| value == integrity)
        {
            return refusal(format!(
                "{} does not match the integrity value of {}@{}",
                release.archive.display(),
                record.name,
                record.version
            ));
        }
    }
    let unpacked = work.join("module");
    unpack(release.archive, &unpacked)?;
    let root = unpacked.join("package");
    let manifest: NpmManifest = serde_json::from_slice(&read(&root.join("package.json"))?)
        .map_err(refuse(Check::Source, "package.json"))?;
    let (commit, modified) = checkout(release.repository)?;
    let compiler_root = &compiler.root;
    let compiler = compiler.source()?;
    let (version, origin) = match record {
        Some(record) => {
            if (&record.name, &record.version) != (&manifest.name, &manifest.version) {
                return refusal(format!(
                    "the registry record names {}@{} and the archive holds {}@{}",
                    record.name, record.version, manifest.name, manifest.version
                ));
            }
            if record.commit.as_ref() != Some(&commit) {
                return refusal(format!(
                    "the module checkout is at {commit} and the registry records {}",
                    record.commit.as_deref().unwrap_or("no commit")
                ));
            }
            for (name, modified) in [("module", modified), ("compiler", compiler.modified)] {
                if modified {
                    return refusal(format!("the {name} checkout has changes"));
                }
            }
            (manifest.version, Origin::Published(record.dist.tarball))
        }
        None => {
            let version = release_part(&manifest.version).ok_or_else(|| {
                Refusal::new(
                    Check::Source,
                    format!("{:?} is not a version", manifest.version),
                )
            })?;
            (version, Origin::Local)
        }
    };
    let inputs = inputs(release.repository)?;
    let module = Declared::open(&root, &version, release.repository, compiler_root, &inputs)?;
    if manifest.name.strip_prefix('@') != Some(module.package()) {
        return refusal(format!(
            "the archive {} declares the module {}",
            manifest.name,
            module.package()
        ));
    }
    let provenance = Provenance {
        module: ModuleSource {
            package: module.package().to_owned(),
            release_version: version,
            contract_version: module.text("/source/version").to_owned(),
            commit,
            modified,
        },
        archive: ArchiveSource {
            sha256: sha256(&bytes),
            integrity,
            origin,
        },
        compiler,
    };
    Ok(Opened {
        module,
        inputs,
        provenance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::module_package::{create, run, scratch, write};
    use ix_trace_rs::trace;
    use serde_json::json;
    use std::path::PathBuf;
    use std::process::Command;

    /// Temporary module and compiler checkouts, and the module's npm archive.
    struct Fixture {
        root: tempfile::TempDir,
        commit: String,
        integrity: String,
    }

    impl Fixture {
        fn new(version: &str) -> Self {
            let root = scratch().unwrap();
            let path = root.path();
            let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/native_module");
            let work = |command: &mut Command| run(command, Check::Tool, "stage").unwrap();
            work(
                Command::new("cp")
                    .arg("-R")
                    .arg(&source)
                    .arg(path.join("module")),
            );
            let manifest = json!({"name":"@agent-ix/widget-module","version":version});
            write(&path.join("module/package.json"), manifest.to_string()).unwrap();
            create(&path.join("compiler")).unwrap();
            write(&path.join("compiler/generator"), "generator").unwrap();
            for checkout in ["module", "compiler"] {
                for arguments in [
                    vec!["init", "--quiet"],
                    vec!["add", "--all"],
                    vec![
                        "-c",
                        "user.name=Test",
                        "-c",
                        "user.email=test@example.invalid",
                        "-c",
                        "commit.gpgsign=false",
                        "commit",
                        "--quiet",
                        "--message=fixture",
                    ],
                ] {
                    work(
                        Command::new("git")
                            .args(arguments)
                            .current_dir(path.join(checkout)),
                    );
                }
            }
            work(
                Command::new("cp")
                    .arg("-R")
                    .arg(path.join("module"))
                    .arg(path.join("package")),
            );
            work(
                Command::new("tar")
                    .args(["-czf", "module.tgz", "--exclude=.git", "package"])
                    .current_dir(path),
            );
            let (commit, modified) = checkout(&path.join("module")).unwrap();
            assert!(!modified);
            let bytes = read(&path.join("module.tgz")).unwrap();
            let integrity = format!("sha512-{}", STANDARD.encode(Sha512::digest(bytes)));
            Self {
                root,
                commit,
                integrity,
            }
        }

        fn path(&self, name: &str) -> PathBuf {
            self.root.path().join(name)
        }

        fn record(&self) -> Value {
            json!({
                "name":"@agent-ix/widget-module",
                "version":"1.2.3",
                "gitHead":self.commit,
                "dist":{"integrity":self.integrity,"tarball":"https://example.invalid/a.tgz"},
                "maintainers":[]
            })
        }

        fn open(&self, record: Option<Value>) -> Result<Opened> {
            let work = scratch()?;
            let registry = work.path().join("registry.json");
            if let Some(record) = &record {
                write(&registry, record.to_string())?;
            }
            open(
                &Release {
                    repository: &self.path("module"),
                    archive: &self.path("module.tgz"),
                    registry: record.is_some().then_some(registry.as_path()),
                    codec: Path::new("unused"),
                },
                &Installation {
                    root: self.path("compiler"),
                    binary: self.path("compiler/generator"),
                },
                work.path(),
            )
        }

        fn refusal(&self, record: Value) -> String {
            let refusal = self.open(Some(record)).err().expect("a refusal");
            assert_eq!(refusal.check, Check::Source, "{refusal}");
            refusal.detail
        }
    }

    #[test]
    #[trace("TC-2612", "FR-191-AC-2", "FR-191-AC-7")]
    fn a_published_archive_matches_its_registry_record_and_checkout() {
        let fixture = Fixture::new("1.2.3");
        let provenance = fixture.open(Some(fixture.record())).unwrap().provenance;
        assert_eq!(
            provenance.archive.origin,
            Origin::Published("https://example.invalid/a.tgz".into())
        );
        assert_eq!(provenance.archive.integrity, fixture.integrity);
        let module = provenance.module;
        assert_eq!(module.package, "agent-ix/widget-module");
        assert_eq!(module.release_version, "1.2.3");
        assert_eq!(module.contract_version, "0.3.0");
        assert_eq!(module.commit, fixture.commit);
        assert!(!module.modified);

        for (pointer, value, reason) in [
            ("/dist/integrity", "sha512-AAAA", "integrity value"),
            ("/name", "@agent-ix/other-module", "registry record names"),
            ("/version", "1.2.4", "registry record names"),
            ("/gitHead", "0000", "module checkout is at"),
        ] {
            let mut record = fixture.record();
            *record.pointer_mut(pointer).unwrap() = value.into();
            let detail = fixture.refusal(record);
            assert!(detail.contains(reason), "{pointer}: {detail}");
        }
        for checkout in ["compiler", "module"] {
            let added = fixture.path(checkout).join("changed");
            write(&added, "changed").unwrap();
            let detail = fixture.refusal(fixture.record());
            assert_eq!(detail, format!("the {checkout} checkout has changes"));
            fs::remove_file(added).unwrap();
        }
        let mut archive = read(&fixture.path("module.tgz")).unwrap();
        archive.push(0);
        write(&fixture.path("module.tgz"), archive).unwrap();
        let detail = fixture.refusal(fixture.record());
        assert!(detail.contains("integrity value"), "{detail}");
    }

    #[test]
    #[trace("TC-2612", "FR-191-AC-2")]
    fn an_archive_without_a_registry_record_is_local() {
        let fixture = Fixture::new("0.0.0-managed");
        write(&fixture.path("module/changed"), "changed").unwrap();
        let provenance = fixture.open(None).unwrap().provenance;
        assert_eq!(provenance.archive.origin, Origin::Local);
        assert_eq!(provenance.module.release_version, "0.0.0");
        assert!(provenance.module.modified);
    }
}
