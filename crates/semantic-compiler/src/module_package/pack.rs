//! Generation and packing of one bundle, and the shared presence codec wheel.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ix_trace_rs::implements;
use serde_json::Value;

use super::compiler::{cargo, Installation, Python};
use super::wheel::{normalized, Wheel};
use super::{
    create, inventory, members, only_entry, read, record, refuse, run, scratch, source, verify,
    write, Check, Language, NativeRelease, Origin, Package, Refusal, Release, Result, PROVENANCE,
    RELEASE,
};
use crate::release_support::Artifact;
use crate::rust_serde::names::crate_name;
use crate::typescript::npm_name;

/// The presence codec distribution.
const CODEC: &str = "agent-ix-module-dataclass";

/// The names under which one module's packages are installed.
pub(super) struct Names {
    pub(super) rust: String,
    pub(super) typescript: String,
    /// The Python package that holds both profiles.
    pub(super) import: String,
}

impl Names {
    #[implements("FR-191-AC-3")]
    pub(super) fn of(package: &str) -> Result<Self> {
        let rust = crate_name(package).map_err(refuse(Check::Identity, package))?;
        let (owner, name) = package.split_once('/').ok_or_else(|| {
            Refusal::new(
                Check::Identity,
                format!("{package} is not an owner/name pair"),
            )
        })?;
        Ok(Self {
            typescript: npm_name(owner, name).map_err(refuse(Check::Identity, package))?,
            import: normalized(&rust),
            rust,
        })
    }

    /// The name a consumer installs. The wheel takes the crate's name.
    pub(super) fn installed(&self, language: Language) -> &str {
        match language {
            Language::Rust | Language::Python => &self.rust,
            Language::TypeScript => &self.typescript,
        }
    }
}

/// Build the presence codec wheel for this platform.
#[implements("FR-191-AC-9")]
pub fn codec(out: &Path) -> Result<PathBuf> {
    let compiler = Installation::locate()?;
    let python = compiler.python()?;
    let manifest = compiler.root.join("crates/module-dataclass/Cargo.toml");
    let metadata = run(
        cargo()
            .args(["metadata", "--no-deps", "--format-version", "1"])
            .arg("--manifest-path")
            .arg(&manifest)
            .current_dir(&compiler.root),
        Check::Tool,
        "read the codec crate",
    )?;
    let metadata: Value =
        serde_json::from_str(&metadata).map_err(refuse(Check::Tool, "read the codec crate"))?;
    let version = metadata["packages"][0]["version"]
        .as_str()
        .ok_or_else(|| Refusal::new(Check::Tool, "the codec crate has no version"))?;
    let events = run(
        cargo()
            .args(["build", "--release", "--locked", "-j", "4"])
            .args(["--message-format=json", "--manifest-path"])
            .arg(&manifest)
            .env("PYO3_PYTHON", &python.interpreter)
            .current_dir(&compiler.root),
        Check::Tool,
        "build the codec",
    )?;
    let library = events
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|event| event["target"]["name"] == "module_dataclass")
        .flat_map(|event| event["filenames"].as_array().cloned().unwrap_or_default())
        .filter_map(|file| file.as_str().map(PathBuf::from))
        .find(|file| file.to_string_lossy().ends_with(env::consts::DLL_SUFFIX))
        .ok_or_else(|| Refusal::new(Check::Tool, "Cargo built no codec library"))?;
    let work = scratch()?;
    let stage = work.path().join("wheel");
    create(&stage)?;
    write(&stage.join("module_dataclass.so"), read(&library)?)?;
    create(out)?;
    Wheel {
        name: CODEC,
        version,
        summary: "Presence codec for generated module dataclasses.",
        requires_python: "==3.13.*",
        extra: None,
        tag: &format!("cp313-cp313-{}", platform()?),
    }
    .pack(
        &python.interpreter,
        &stage,
        &compiler.root.join("LICENSE"),
        out,
    )
}

fn platform() -> Result<String> {
    match (env::consts::OS, env::consts::ARCH) {
        ("linux", architecture) => Ok(format!("linux_{architecture}")),
        ("macos", "aarch64") => Ok("macosx_11_0_arm64".into()),
        ("macos", "x86_64") => Ok("macosx_10_12_x86_64".into()),
        (system, architecture) => Err(Refusal::new(
            Check::Tool,
            format!("the codec has no wheel for {system} {architecture}"),
        )),
    }
}

/// Compare the codec wheel with the module's pin and return its record.
#[implements("FR-191-AC-9")]
pub(super) fn pinned_codec(
    wheel: &Path,
    pin: Option<&Artifact>,
    origin: &Origin,
) -> Result<Artifact> {
    let directory = wheel.parent().unwrap_or(Path::new(""));
    let actual =
        Artifact::record(directory, wheel).map_err(refuse(Check::Codec, wheel.display()))?;
    match (pin, origin) {
        (Some(pin), _) if *pin != actual => Err(Refusal::new(
            Check::Codec,
            format!("{} is not the wheel the module pins", wheel.display()),
        )),
        (None, Origin::Published(_)) => Err(Refusal::new(
            Check::Codec,
            "a published module release must pin the codec wheel",
        )),
        _ => Ok(actual),
    }
}

/// Generate and pack the native packages of one module release. `out` must
/// not exist, and a refused build leaves nothing there.
#[implements("FR-191-AC-3", "FR-191-AC-7", "FR-191-AC-8")]
pub fn build(release: &Release<'_>, out: &Path) -> Result<NativeRelease> {
    if out.exists() {
        return Err(Refusal::new(
            Check::Input,
            format!("{} already exists", out.display()),
        ));
    }
    let compiler = Installation::locate()?;
    let work = scratch()?;
    let opened = source::open(release, &compiler, work.path())?;
    inventory::cases(&opened.module, release.repository, &opened.inputs.samples)?;
    let codec = pinned_codec(
        release.codec,
        opened.inputs.codec.as_ref(),
        &opened.provenance.archive.origin,
    )?;
    let python = compiler.python()?;
    let packing = Packing {
        compiler: &compiler,
        python: &python,
        opened: &opened,
        names: Names::of(opened.module.package())?,
        work: work.path(),
    };
    compiler.toolchain(work.path())?;
    let packed = work.path().join("packed");
    create(&packed)?;
    let mut packages = BTreeMap::new();
    for language in Language::ALL {
        let archive = match language {
            Language::Rust => packing.rust(&packed)?,
            Language::TypeScript => packing.typescript(&packed)?,
            Language::Python => packing.wheel(&packed, &codec)?,
        };
        let unpacked = work.path().join(format!("unpacked-{language}"));
        verify::extract(language, &python, &archive, &unpacked)?;
        packages.insert(
            language,
            Package {
                name: packing.names.installed(language).to_owned(),
                archive: Artifact::record(&packed, &archive)
                    .map_err(refuse(Check::Input, archive.display()))?,
                members: members(&unpacked)?,
            },
        );
    }
    let bundle = NativeRelease {
        provenance: opened.provenance.clone(),
        tools: packing.tools()?,
        codec,
        packages,
    };
    create(out)?;
    for package in bundle.packages.values() {
        write(
            &out.join(package.archive.path()),
            read(&packed.join(package.archive.path()))?,
        )?;
    }
    record::store(&out.join(RELEASE), &bundle)?;
    Ok(bundle)
}

struct Packing<'a> {
    compiler: &'a Installation,
    python: &'a Python,
    opened: &'a source::Opened,
    names: Names,
    work: &'a Path,
}

impl Packing<'_> {
    fn generate(&self, target: &str, out: &Path) -> Result<()> {
        self.compiler
            .generate(&self.opened.module, self.work, target, out)
    }

    fn provenance(&self, directory: &Path) -> Result<()> {
        record::store(&directory.join(PROVENANCE), &self.opened.provenance)
    }

    fn rust(&self, packed: &Path) -> Result<PathBuf> {
        let package = self.work.join("rust");
        self.generate("rust", &package)?;
        self.provenance(&package)?;
        let target = self.work.join("crate-target");
        run(
            cargo()
                .args(["package", "--offline", "--no-verify", "--exclude-lockfile"])
                .arg("--target-dir")
                .arg(&target)
                .current_dir(&package),
            Check::Tool,
            "pack the crate",
        )?;
        let file = format!("{}-{}.crate", self.names.rust, self.opened.module.release());
        let archive = packed.join(&file);
        write(&archive, read(&target.join("package").join(&file))?)?;
        Ok(archive)
    }

    /// Consumers must not compile generated sources from `node_modules`, so
    /// the package carries modules and declarations instead of `.ts` files.
    #[implements("FR-191-AC-3")]
    fn typescript(&self, packed: &Path) -> Result<PathBuf> {
        let sources = self.work.join("typescript");
        self.generate("typescript", &sources)?;
        let package = self.work.join("npm");
        create(&package)?;
        let files = members(&sources)?;
        let (modules, others): (Vec<_>, Vec<_>) =
            files.iter().partition(|file| file.ends_with(".ts"));
        run(
            self.compiler
                .tsc()
                .args(["--strict", "--declaration", "--target", "ES2022"])
                .args(["--module", "NodeNext", "--moduleResolution", "NodeNext"])
                .args(["--rootDir", ".", "--outDir"])
                .arg(&package)
                .args(modules)
                .current_dir(&sources),
            Check::Tool,
            "compile the TypeScript package",
        )?;
        for file in others {
            write(&package.join(file), read(&sources.join(file))?)?;
        }
        self.provenance(&package)?;
        let path = package.join("package.json");
        let mut manifest: Value = record::load(&path)?;
        let exports = manifest["exports"]
            .as_object_mut()
            .ok_or_else(|| Refusal::new(Check::Generation, "package.json has no exports"))?;
        for (name, entry) in exports {
            let module = entry["default"]
                .as_str()
                .and_then(|file| file.strip_suffix(".ts"))
                .ok_or_else(|| {
                    Refusal::new(
                        Check::Generation,
                        format!("export {name} is not a .ts file"),
                    )
                })?
                .to_owned();
            entry["types"] = format!("{module}.d.ts").into();
            entry["default"] = format!("{module}.js").into();
        }
        record::store(&path, &manifest)?;
        let destination = self.work.join("npm-archive");
        create(&destination)?;
        run(
            Command::new("npm")
                .args(["pack", "--ignore-scripts", "--pack-destination"])
                .arg(&destination)
                .current_dir(&package),
            Check::Tool,
            "pack the npm package",
        )?;
        let archive = only_entry(&destination, Check::Tool)?;
        let name = archive
            .file_name()
            .ok_or_else(|| Refusal::new(Check::Tool, "npm wrote no archive"))?;
        let target = packed.join(name);
        fs::copy(&archive, &target).map_err(refuse(Check::Input, target.display()))?;
        Ok(target)
    }

    fn wheel(&self, packed: &Path, codec: &Artifact) -> Result<PathBuf> {
        let stage = self.work.join("wheel");
        let package = stage.join(&self.names.import);
        for (target, profile) in [
            ("python-pydantic-v2", "pydantic"),
            ("python-dataclass", "dataclass"),
        ] {
            self.generate(target, &package.join(profile))?;
        }
        self.provenance(&package)?;
        let file = codec.path().to_string_lossy();
        let version = file
            .strip_prefix(&format!("{}-", normalized(CODEC)))
            .and_then(|rest| rest.split('-').next())
            .ok_or_else(|| {
                Refusal::new(Check::Codec, format!("{file} is not a wheel of {CODEC}"))
            })?;
        let module = self.opened.module.package();
        Wheel {
            name: &self.names.rust,
            version: self.opened.module.release(),
            summary: &format!("Generated declaration types of {module}."),
            requires_python: ">=3.13",
            extra: Some(("dataclass", &format!("{CODEC}~={version}"))),
            tag: "py3-none-any",
        }
        .pack(
            &self.python.interpreter,
            &stage,
            &self.compiler.root.join("LICENSE"),
            packed,
        )
    }

    fn tools(&self) -> Result<BTreeMap<String, String>> {
        let mut tools = BTreeMap::new();
        for (name, mut command) in [
            ("cargo", cargo()),
            ("node", Command::new("node")),
            ("npm", Command::new("npm")),
            ("python", Command::new(&self.python.interpreter)),
            ("tsc", self.compiler.tsc()),
        ] {
            let version = run(
                command.arg("--version").current_dir(self.work),
                Check::Tool,
                "read a tool version",
            )?;
            tools.insert(name.to_owned(), version.trim().to_owned());
        }
        Ok(tools)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("TC-2617", "FR-191-AC-9")]
    fn the_codec_wheel_must_be_the_pinned_one() {
        let work = scratch().unwrap();
        let wheel = work.path().join("codec.whl");
        write(&wheel, "codec").unwrap();
        let pin = Artifact::record(work.path(), &wheel).unwrap();
        let published = Origin::Published("https://example.invalid/a.tgz".into());
        for origin in [&Origin::Local, &published] {
            assert_eq!(pinned_codec(&wheel, Some(&pin), origin).unwrap(), pin);
        }
        assert_eq!(pinned_codec(&wheel, None, &Origin::Local).unwrap(), pin);
        let unpinned = pinned_codec(&wheel, None, &published).unwrap_err();
        assert_eq!(unpinned.check, Check::Codec);
        assert!(unpinned.detail.contains("must pin"), "{unpinned}");
        write(&wheel, "another codec").unwrap();
        let other = pinned_codec(&wheel, Some(&pin), &Origin::Local).unwrap_err();
        assert_eq!(other.check, Check::Codec);
        assert!(other.detail.contains("not the wheel"), "{other}");
    }
}
