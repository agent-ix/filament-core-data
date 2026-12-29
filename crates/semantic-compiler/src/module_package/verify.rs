//! Verification of a bundle against the npm archive it was built from.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use ix_trace_rs::implements;
use serde::Deserialize;

use super::compiler::{cargo, sha256, Installation, Python};
use super::consumer::{self, Installed};
use super::pack::{pinned_codec, Names};
use super::{
    inventory, members, only_entry, read, record, refuse, run, scratch, source, unpack, wheel,
    Check, Language, NativeRelease, Origin, Provenance, Refusal, Release, Result, PROVENANCE,
    RELEASE,
};
use crate::targets::GENERATED_SOURCE_LICENSE;

/// Inspect a staged publication bundle without unpacking or running its packages.
#[implements("FR-191-AC-11")]
pub fn inspect_publication(
    bundle: &Path,
    manifest_sha256: &str,
    module: &str,
    release_version: &str,
    module_commit: &str,
    compiler_commit: &str,
) -> Result<NativeRelease> {
    if manifest_sha256.len() != 64
        || !manifest_sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(Refusal::new(
            Check::Input,
            "the reviewed native-release digest must be a lowercase SHA-256",
        ));
    }
    if crate::package_version::release_part(release_version).as_deref() != Some(release_version)
        || !valid_commit(module_commit)
        || !valid_commit(compiler_commit)
    {
        return Err(Refusal::new(
            Check::Input,
            "publication identity requires a release version and full Git commit SHAs",
        ));
    }

    let manifest_path = bundle.join(RELEASE);
    let bytes = read(&manifest_path)?;
    if sha256(&bytes) != manifest_sha256 {
        return Err(Refusal::new(
            Check::Checksum,
            format!("{RELEASE} does not match the reviewed SHA-256"),
        ));
    }
    let recorded: NativeRelease = record::load(&manifest_path)?;
    if release_version == "0.0.0"
        || recorded.provenance.module.package != module
        || recorded.provenance.module.release_version != release_version
        || recorded.provenance.module.commit != module_commit
        || recorded.provenance.compiler.commit != compiler_commit
        || recorded.provenance.module.modified
        || recorded.provenance.compiler.modified
        || !matches!(
            &recorded.provenance.archive.origin,
            Origin::Published(url) if url.starts_with("https://registry.npmjs.org/")
        )
    {
        return Err(Refusal::new(
            Check::Provenance,
            "native-release.json does not record the expected clean published module and compiler",
        ));
    }

    let names = Names::of(module)?;
    if recorded.packages.len() != Language::ALL.len()
        || Language::ALL.into_iter().any(|language| {
            recorded
                .packages
                .get(&language)
                .is_none_or(|package| package.name != names.installed(language))
        })
    {
        return Err(Refusal::new(
            Check::Identity,
            "native-release.json does not inventory the three expected language packages",
        ));
    }
    archives(&recorded, bundle)?;
    recorded.codec.verify(bundle).map_err(|error| {
        let check = if error.kind() == io::ErrorKind::NotFound {
            Check::Codec
        } else {
            Check::Checksum
        };
        Refusal::new(
            check,
            format!("{}: {error}", recorded.codec.path().display()),
        )
    })?;
    publication_inventory(&recorded, bundle)?;
    Ok(recorded)
}

#[implements("FR-191-AC-11")]
fn valid_commit(value: &str) -> bool {
    value.len() == 40
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[implements("FR-191-AC-11")]
fn publication_inventory(recorded: &NativeRelease, bundle: &Path) -> Result<()> {
    let mut expected = BTreeSet::from([PathBuf::from(RELEASE)]);
    for artifact in recorded
        .packages
        .values()
        .map(|package| &package.archive)
        .chain(std::iter::once(&recorded.codec))
    {
        if artifact.path().components().count() != 1 || !expected.insert(artifact.path().to_owned())
        {
            return Err(Refusal::new(
                Check::Input,
                "publication assets must have unique, flat paths",
            ));
        }
    }

    let mut found = BTreeSet::new();
    for entry in std::fs::read_dir(bundle).map_err(refuse(Check::Input, bundle.display()))? {
        let entry = entry.map_err(refuse(Check::Input, bundle.display()))?;
        if !entry
            .file_type()
            .map_err(refuse(Check::Input, entry.path().display()))?
            .is_file()
        {
            return Err(Refusal::new(
                Check::Contents,
                format!(
                    "{} is not a regular publication asset",
                    entry.path().display()
                ),
            ));
        }
        found.insert(PathBuf::from(entry.file_name()));
    }
    if found != expected {
        return Err(Refusal::new(
            Check::Contents,
            "the staged directory does not contain exactly the recorded package and codec assets",
        ));
    }
    Ok(())
}

/// Check a bundle and use its packages in a new consumer. The expected names,
/// versions and declarations come from the npm archive, not from the bundle.
#[implements("FR-191-AC-4", "FR-191-AC-5", "FR-191-AC-6", "FR-191-CON-2")]
pub fn verify(release: &Release<'_>, bundle: &Path) -> Result<NativeRelease> {
    let compiler = Installation::locate()?;
    let recorded: NativeRelease = record::load(&bundle.join(RELEASE))?;
    let archives = archives(&recorded, bundle)?;

    let work = scratch()?;
    let opened = source::open(release, &compiler, work.path())?;
    let cases = inventory::cases(&opened.module, release.repository, &opened.inputs.samples)?;
    let expected = &opened.provenance;
    // The generator may have been built again since, so its digest is evidence
    // and not a condition. Its commit must be the same.
    let same_source = recorded.provenance.module == expected.module
        && recorded.provenance.archive == expected.archive
        && recorded.provenance.compiler.commit == expected.compiler.commit
        && recorded.provenance.compiler.modified == expected.compiler.modified;
    if !same_source {
        return Err(Refusal::new(
            Check::Provenance,
            format!("{RELEASE} records another module release, npm archive or compiler"),
        ));
    }
    let codec = pinned_codec(
        release.codec,
        opened.inputs.codec.as_ref(),
        &expected.archive.origin,
    )?;
    if codec != recorded.codec {
        return Err(Refusal::new(
            Check::Codec,
            "the bundle was built for another codec wheel",
        ));
    }

    let python = compiler.python()?;
    compiler.toolchain(work.path())?;
    let names = Names::of(opened.module.package())?;
    let mut roots = BTreeMap::new();
    for (language, archive) in &archives {
        let unpacked = work.path().join(format!("unpacked-{language}"));
        extract(*language, &python, archive, &unpacked)?;
        let root = match language {
            Language::Rust | Language::TypeScript => only_entry(&unpacked, Check::Contents)?,
            Language::Python => unpacked.clone(),
        };
        identity(*language, &root, &names, opened.module.release())?;
        contents(
            &recorded.packages[language].members,
            &members(&unpacked)?,
            *language,
        )?;
        provenance(*language, &root, &names, &recorded.provenance)?;
        inventory::exports(*language, &root, &names.import, &cases)?;
        roots.insert(*language, root);
    }
    consumer::round_trip(
        &Installed {
            compiler: &compiler,
            python: &python,
            names: &names,
            version: opened.module.release(),
            crate_root: &roots[&Language::Rust],
            npm: &archives[&Language::TypeScript],
            wheel: &archives[&Language::Python],
            codec: release.codec,
        },
        work.path(),
        &cases,
    )?;
    Ok(recorded)
}

/// Locate every archive and compare its bytes before anything is unpacked.
#[implements("FR-191-AC-6")]
fn archives(recorded: &NativeRelease, bundle: &Path) -> Result<BTreeMap<Language, PathBuf>> {
    let mut archives = BTreeMap::new();
    for language in Language::ALL {
        let package = recorded.packages.get(&language).ok_or_else(|| {
            Refusal::new(
                Check::MissingArchive,
                format!("{RELEASE} records no {language} package"),
            )
        })?;
        let path = package.archive.verify(bundle).map_err(|error| {
            let check = if error.kind() == io::ErrorKind::NotFound {
                Check::MissingArchive
            } else {
                Check::Checksum
            };
            Refusal::new(
                check,
                format!("{}: {error}", package.archive.path().display()),
            )
        })?;
        archives.insert(language, path);
    }
    Ok(archives)
}

pub(super) fn extract(
    language: Language,
    python: &Python,
    archive: &Path,
    into: &Path,
) -> Result<()> {
    match language {
        Language::Rust | Language::TypeScript => unpack(archive, into),
        Language::Python => wheel::unpack(&python.interpreter, archive, into),
    }
}

/// The members of `cargo metadata` and `package.json` that identify a package.
#[derive(Deserialize)]
struct Identity {
    name: String,
    version: String,
    license: Option<String>,
}

/// The members this tool uses from `cargo metadata`.
#[derive(Deserialize)]
struct CargoMetadata {
    packages: Vec<Identity>,
}

#[implements("FR-191-AC-3", "FR-191-AC-6")]
fn identity(language: Language, root: &Path, names: &Names, version: &str) -> Result<()> {
    let found = match language {
        Language::Rust => {
            let metadata = run(
                cargo()
                    .args([
                        "metadata",
                        "--no-deps",
                        "--offline",
                        "--format-version",
                        "1",
                    ])
                    .current_dir(root),
                Check::Identity,
                "read the packed crate",
            )?;
            let metadata: CargoMetadata = serde_json::from_str(&metadata)
                .map_err(refuse(Check::Identity, "read the packed crate"))?;
            metadata.packages.into_iter().next()
        }
        Language::TypeScript => {
            let manifest = serde_json::from_slice(&read(&root.join("package.json"))?)
                .map_err(refuse(Check::Identity, "package.json"))?;
            Some(manifest)
        }
        Language::Python => python_identity(root)?,
    };
    let expected = names.installed(language);
    let Some(found) = found else {
        return Err(Refusal::new(
            Check::Identity,
            format!("the {language} archive names no package"),
        ));
    };
    if found.name != expected
        || found.version != version
        || found.license.as_deref() != Some(GENERATED_SOURCE_LICENSE)
    {
        return Err(Refusal::new(
            Check::Identity,
            format!(
                "the {language} archive holds {} {} under {}, expected {expected} {version} under {GENERATED_SOURCE_LICENSE}",
                found.name,
                found.version,
                found.license.as_deref().unwrap_or("no license")
            ),
        ));
    }
    Ok(())
}

/// Read the core metadata of the one distribution in an unpacked wheel.
fn python_identity(root: &Path) -> Result<Option<Identity>> {
    let Some(file) = members(root)?
        .into_iter()
        .find(|file| file.ends_with(".dist-info/METADATA"))
    else {
        return Ok(None);
    };
    let text = String::from_utf8(read(&root.join(&file))?)
        .map_err(refuse(Check::Identity, file.as_str()))?;
    let field = |name: &str| {
        text.lines()
            .take_while(|line| !line.is_empty())
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(": "))
            .map(str::to_owned)
    };
    Ok(field("Name")
        .zip(field("Version"))
        .map(|(name, version)| Identity {
            name,
            version,
            license: field("License-Expression"),
        }))
}

#[implements("FR-191-AC-6")]
fn contents(recorded: &[String], found: &[String], language: Language) -> Result<()> {
    let recorded: BTreeSet<&String> = recorded.iter().collect();
    let found: BTreeSet<&String> = found.iter().collect();
    if let Some(file) = recorded.symmetric_difference(&found).next() {
        return Err(Refusal::new(
            Check::Contents,
            format!(
                "{file} is {} the {language} archive",
                if found.contains(file) {
                    "not recorded for"
                } else {
                    "recorded and absent from"
                }
            ),
        ));
    }
    Ok(())
}

#[implements("FR-191-AC-6", "FR-191-AC-7")]
fn provenance(language: Language, root: &Path, names: &Names, recorded: &Provenance) -> Result<()> {
    let path = match language {
        Language::Rust | Language::TypeScript => root.join(PROVENANCE),
        Language::Python => root.join(&names.import).join(PROVENANCE),
    };
    let packed: Provenance =
        record::load(&path).map_err(|refusal| Refusal::new(Check::Provenance, refusal.detail))?;
    if packed != *recorded {
        return Err(Refusal::new(
            Check::Provenance,
            format!("the {language} package records another source than {RELEASE}"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod publication_tests {
    use super::super::pack::Names;
    use super::super::{
        record, ArchiveSource, Check, Compiler, Language, ModuleSource, NativeRelease, Origin,
        Package, Provenance, Result, RELEASE,
    };
    use super::inspect_publication;
    use crate::release_support::Artifact;
    use ix_trace_rs::trace;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;
    use tempfile::TempDir;

    const MODULE: &str = "agent-ix/spec-objects-business";
    const VERSION: &str = "0.16.2";
    const MODULE_COMMIT: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const COMPILER_COMMIT: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn artifact(root: &Path, name: &str, bytes: &[u8]) -> Artifact {
        let path = root.join(name);
        fs::write(&path, bytes).unwrap();
        Artifact::record(root, &path).unwrap()
    }

    fn staged() -> (TempDir, NativeRelease, String) {
        let root = tempfile::tempdir().unwrap();
        let names = Names::of(MODULE).unwrap();
        let mut packages = BTreeMap::new();
        for (language, name, archive) in [
            (
                Language::Rust,
                names.installed(Language::Rust),
                "agent-ix-spec-objects-business-0.16.2.crate",
            ),
            (
                Language::TypeScript,
                names.installed(Language::TypeScript),
                "agent-ix-semantic-agent-ix__spec-objects-business-0.16.2.tgz",
            ),
            (
                Language::Python,
                names.installed(Language::Python),
                "agent_ix_spec_objects_business-0.16.2-py3-none-any.whl",
            ),
        ] {
            packages.insert(
                language,
                Package {
                    name: name.to_owned(),
                    archive: artifact(
                        root.path(),
                        archive,
                        b"not unpacked by publication inspection",
                    ),
                    members: Vec::new(),
                },
            );
        }
        let recorded = NativeRelease {
            provenance: Provenance {
                module: ModuleSource {
                    package: MODULE.to_owned(),
                    release_version: VERSION.to_owned(),
                    contract_version: "0.12.0".to_owned(),
                    commit: MODULE_COMMIT.to_owned(),
                    modified: false,
                },
                archive: ArchiveSource {
                    sha256: "c".repeat(64),
                    integrity: "sha512-example".to_owned(),
                    origin: Origin::Published(
                        "https://registry.npmjs.org/@agent-ix/spec-objects-business/-/spec-objects-business-0.16.2.tgz".to_owned(),
                    ),
                },
                compiler: Compiler {
                    commit: COMPILER_COMMIT.to_owned(),
                    modified: false,
                    sha256: "d".repeat(64),
                },
            },
            tools: BTreeMap::new(),
            codec: artifact(
                root.path(),
                "agent_ix_module_dataclass-0.1.0-cp313-cp313-macosx_11_0_arm64.whl",
                b"matching platform codec bytes",
            ),
            packages,
        };
        record::store(&root.path().join(RELEASE), &recorded).unwrap();
        let manifest = fs::read(root.path().join(RELEASE)).unwrap();
        let digest = super::super::compiler::sha256(&manifest);
        (root, recorded, digest)
    }

    fn inspect(
        root: &Path,
        digest: &str,
        version: &str,
        module_commit: &str,
    ) -> Result<NativeRelease> {
        inspect_publication(
            root,
            digest,
            MODULE,
            version,
            module_commit,
            COMPILER_COMMIT,
        )
    }

    #[trace("FR-191-AC-11")]
    #[test]
    fn publication_inspection_binds_typed_assets_without_unpacking_them() {
        let (root, recorded, digest) = staged();
        let inspected = inspect(root.path(), &digest, VERSION, MODULE_COMMIT).unwrap();
        assert_eq!(inspected, recorded);
    }

    #[trace("FR-191-AC-11")]
    #[test]
    fn publication_inspection_refuses_wrong_digest_identity_version_or_source() {
        let (root, _, digest) = staged();
        assert_eq!(
            inspect(root.path(), &"0".repeat(64), VERSION, MODULE_COMMIT)
                .unwrap_err()
                .check,
            Check::Checksum
        );
        assert_eq!(
            inspect(root.path(), &digest, "0.16.1", MODULE_COMMIT)
                .unwrap_err()
                .check,
            Check::Provenance
        );
        assert_eq!(
            inspect(root.path(), &digest, VERSION, &"e".repeat(40))
                .unwrap_err()
                .check,
            Check::Provenance
        );
        assert_eq!(
            inspect_publication(
                root.path(),
                &digest,
                MODULE,
                VERSION,
                MODULE_COMMIT,
                &"f".repeat(40),
            )
            .unwrap_err()
            .check,
            Check::Provenance
        );
        assert_eq!(
            inspect_publication(
                root.path(),
                &digest,
                "agent-ix/spec-objects-quoin",
                VERSION,
                MODULE_COMMIT,
                COMPILER_COMMIT,
            )
            .unwrap_err()
            .check,
            Check::Provenance
        );
    }

    #[trace("FR-191-AC-11")]
    #[test]
    fn publication_inspection_refuses_local_demo_and_changed_asset_bytes() {
        let (root, mut recorded, _) = staged();
        recorded.provenance.module.release_version = "0.0.0".to_owned();
        recorded.provenance.archive.origin = Origin::Local;
        record::store(&root.path().join(RELEASE), &recorded).unwrap();
        let manifest = fs::read(root.path().join(RELEASE)).unwrap();
        let digest = super::super::compiler::sha256(&manifest);
        assert_eq!(
            inspect(root.path(), &digest, "0.0.0", MODULE_COMMIT)
                .unwrap_err()
                .check,
            Check::Provenance
        );

        let (root, _, digest) = staged();
        fs::write(
            root.path()
                .join("agent-ix-spec-objects-business-0.16.2.crate"),
            b"changed package bytes",
        )
        .unwrap();
        assert_eq!(
            inspect(root.path(), &digest, VERSION, MODULE_COMMIT)
                .unwrap_err()
                .check,
            Check::Checksum
        );

        let (root, _, digest) = staged();
        fs::write(
            root.path()
                .join("agent_ix_module_dataclass-0.1.0-cp313-cp313-macosx_11_0_arm64.whl"),
            b"changed codec bytes",
        )
        .unwrap();
        assert_eq!(
            inspect(root.path(), &digest, VERSION, MODULE_COMMIT)
                .unwrap_err()
                .check,
            Check::Checksum
        );

        let (root, _, digest) = staged();
        fs::write(
            root.path().join("unexpected.txt"),
            b"unlisted release asset",
        )
        .unwrap();
        assert_eq!(
            inspect(root.path(), &digest, VERSION, MODULE_COMMIT)
                .unwrap_err()
                .check,
            Check::Contents
        );
    }

    #[trace("FR-191-AC-11")]
    #[test]
    fn publication_inspection_refuses_modified_provenance_wrong_package_and_missing_codec() {
        let (root, mut recorded, _) = staged();
        recorded.provenance.compiler.modified = true;
        record::store(&root.path().join(RELEASE), &recorded).unwrap();
        let manifest = fs::read(root.path().join(RELEASE)).unwrap();
        let digest = super::super::compiler::sha256(&manifest);
        assert_eq!(
            inspect(root.path(), &digest, VERSION, MODULE_COMMIT)
                .unwrap_err()
                .check,
            Check::Provenance
        );

        let (root, mut recorded, _) = staged();
        recorded
            .packages
            .get_mut(&Language::TypeScript)
            .unwrap()
            .name = "wrong-name".to_owned();
        record::store(&root.path().join(RELEASE), &recorded).unwrap();
        let manifest = fs::read(root.path().join(RELEASE)).unwrap();
        let digest = super::super::compiler::sha256(&manifest);
        assert_eq!(
            inspect(root.path(), &digest, VERSION, MODULE_COMMIT)
                .unwrap_err()
                .check,
            Check::Identity
        );

        let (root, recorded, digest) = staged();
        fs::remove_file(root.path().join(recorded.codec.path())).unwrap();
        assert_eq!(
            inspect(root.path(), &digest, VERSION, MODULE_COMMIT)
                .unwrap_err()
                .check,
            Check::Codec
        );
    }
}
