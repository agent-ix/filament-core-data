//! Verification of a bundle against the npm archive it was built from.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use ix_trace_rs::implements;
use serde::Deserialize;

use super::compiler::{cargo, Installation, Python};
use super::consumer::{self, Installed};
use super::pack::{pinned_codec, Names};
use super::{
    inventory, members, only_entry, read, record, refuse, run, scratch, source, unpack, wheel,
    Check, Language, NativeRelease, Provenance, Refusal, Release, Result, PROVENANCE, RELEASE,
};
use crate::targets::GENERATED_SOURCE_LICENSE;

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
