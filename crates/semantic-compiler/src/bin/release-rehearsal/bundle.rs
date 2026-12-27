//! Assembly of the command line bundle for Linux x86-64.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use agent_ix_semantic_compiler::release_support::HOSTS;
use agent_ix_semantic_compiler::support::{biome_package, SETUP, SITE_PACKAGES};
use ix_trace_rs::implements;
use serde::Serialize;
use serde_json::{json, Value};

use crate::artifacts::{
    extract, invalid, json_file, logged, substitution_refusal, text, Result, Runner, Subject,
    BUILD_ROOT,
};
use crate::guide::{Guide, LOWEST_GLIBC};
use crate::notices::{self, Component};

pub(super) const HOST: &str = HOSTS[0];
pub(super) const CHECKSUMS: &str = "SHA256SUMS";
const COMMANDS: [&str; 2] = ["semantic-compiler", "module-declarations"];

/// Dependencies of the TypeSpec packages that only their own command lines use.
const UNUSED_NODE_PACKAGES: [&str; 5] = [
    "@inquirer/prompts",
    "env-paths",
    "tar",
    "vscode-languageserver-textdocument",
    "yargs",
];

/// The FR-190 list of carried Python packages, by the names of their records.
const PYTHON_DISTRIBUTIONS: [&str; 12] = [
    "annotated_types",
    "datamodel_code_generator",
    "inflect",
    "jinja2",
    "markupsafe",
    "more_itertools",
    "pydantic",
    "pydantic_core",
    "pyyaml",
    "typeguard",
    "typing_extensions",
    "typing_inspection",
];

/// The files of the Python backend that the producer reads.
const PYTHON_BACKEND: [&str; 8] = [
    "__init__.py",
    "adapter",
    "advisories.json",
    "limits.json",
    "profiles.json",
    "qualification/report.json",
    "refusals.json",
    "runner",
];

/// A staged bundle: its archive, and the copy that is unpacked and set up.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Bundle {
    pub(super) host: &'static str,
    pub(super) archive: Subject,
    pub(super) root: PathBuf,
    pub(super) components: Vec<Component>,
}

impl Bundle {
    /// The name of the bundle's directory, which the archive's name starts with.
    pub(super) fn name(version: &str) -> String {
        format!("semantic-compiler-{version}-{HOST}")
    }
}

/// The inputs of one bundle, all from one extracted source archive.
pub(super) struct Staging<'a> {
    pub(super) runner: &'a Runner,
    pub(super) source_archive: &'a Subject,
    pub(super) source: &'a Path,
    /// The directory of this stage, which receives the build and the release.
    pub(super) root: &'a Path,
    pub(super) version: &'a str,
    pub(super) channel: &'a str,
    pub(super) epoch: &'a str,
    pub(super) metadata: &'a Value,
}

impl Staging<'_> {
    /// Build, check, archive and unpack the bundle, then run the setup command.
    #[implements(
        "FR-158-AC-1",
        "FR-158-AC-5",
        "FR-190-AC-1",
        "FR-190-AC-17",
        "NFR-040-AC-3"
    )]
    pub(super) fn stage(&self, substitute: &Path) -> Result<Bundle> {
        if (env::consts::OS, env::consts::ARCH) != ("linux", "x86_64") {
            return Err(invalid(format!("a bundle for {HOST} is staged on that host only")).into());
        }
        Guide::read(self.source)?.check_hosts(&[HOST])?;
        let sysroot = self.sysroot()?;
        let built = self.build(&sysroot)?;
        let name = Bundle::name(self.version);
        let assembled = self.root.join("bundle").join(&name);
        self.assemble(&assembled, &built)?;
        let components = self.components(&assembled, &sysroot)?;
        notices::write(&assembled, &components)?;
        notices::check(&assembled, &components)?;
        for file in native_files(&assembled)? {
            check_glibc(&file, &version_references(&file)?, LOWEST_GLIBC)?;
        }
        let archive = self.release(&assembled, &name)?;

        let refusal = substitution_refusal(extract(
            self.runner,
            &archive,
            substitute,
            &self.root.join("substituted-bundle"),
        ))?;
        json_file(
            &self.root.join("bundle-substitution.json"),
            &json!({"subject": archive, "refusal": refusal}),
        )?;
        let installed = self.root.join("installed");
        extract(self.runner, &archive, &archive.path, &installed)?;
        let root = installed.join(&name);
        logged(
            self.runner
                .command(&installed, SETUP[0], &[])?
                .args(&SETUP[1..])
                .arg(root.join("python")),
            &self.root.join("bundle-setup.log"),
        )?;
        Ok(Bundle {
            host: HOST,
            archive,
            root,
            components,
        })
    }

    fn sysroot(&self) -> Result<PathBuf> {
        let output = self
            .runner
            .command(self.source, "rustup", &[])?
            .args(["run", self.channel, "rustc", "--print", "sysroot"])
            .output()?;
        Ok(text(output, "Rust sysroot")?.into())
    }

    /// Build both commands and return the directory that holds them.
    #[implements("FR-190-AC-14")]
    fn build(&self, sysroot: &Path) -> Result<PathBuf> {
        let cargo_home = env::var_os("CARGO_HOME")
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(env::var_os("HOME")?).join(".cargo")))
            .ok_or_else(|| invalid("unresolved Cargo home"))?;
        let target = self.root.join("compiler-target");
        fs::create_dir(&target)?;
        let flags = [
            (Path::new(BUILD_ROOT), "/build"),
            (cargo_home.as_path(), "/cargo"),
            (sysroot, "/rust"),
        ]
        .map(|(from, to)| format!("--remap-path-prefix={}={to}", from.display()));
        logged(
            self.runner
                .bundle_cargo(self.source, &target, self.channel)?
                .args([
                    "build",
                    "--release",
                    "--offline",
                    "--locked",
                    "-j",
                    "4",
                    "-p",
                    "agent-ix-semantic-compiler",
                    "--no-default-features",
                ])
                .args(COMMANDS.iter().flat_map(|command| ["--bin", *command]))
                .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
                .env("CARGO_PROFILE_RELEASE_STRIP", "symbols"),
            &self.root.join("install.log"),
        )?;
        let built = target.join("release");
        let user = text(Command::new("id").arg("-un").output()?, "building user")?;
        let directories = [
            self.source,
            target.as_path(),
            Path::new(BUILD_ROOT),
            cargo_home.as_path(),
        ];
        for command in COMMANDS {
            if let Some(trace) = build_trace(&fs::read(built.join(command))?, &directories, &user) {
                return Err(invalid(format!("{command} contains the build path {trace}")).into());
            }
        }
        Ok(built)
    }

    #[implements("FR-190-AC-1", "FR-190-AC-17")]
    fn assemble(&self, bundle: &Path, built: &Path) -> Result<()> {
        let everything = |_: &Path| true;
        for command in COMMANDS {
            copy(
                &built.join(command),
                &bundle.join("bin").join(command),
                &everything,
            )?;
        }
        let support = bundle.join("support");
        for path in [
            "crates/semantic-compiler/typespec",
            "biome.json",
            "package.json",
        ] {
            copy(&self.source.join(path), &support.join(path), &everything)?;
        }
        copy(
            &self.source.join("LICENSE"),
            &bundle.join("LICENSE"),
            &everything,
        )?;
        let modules = support.join("node_modules");
        node_packages(&self.source.join("node_modules"), &modules)?;
        let biome = biome_package().ok_or_else(|| invalid("Biome has no package for this host"))?;
        let executable = bundled_biome_executable(self.source, biome)?;
        copy_biome(&executable, &modules, biome)?;
        let site = bundle.join("python").join(SITE_PACKAGES);
        python_distributions(&self.source.join(".venv").join(SITE_PACKAGES), &site)?;
        check_python_packages(&site)?;
        for path in PYTHON_BACKEND {
            copy(
                &self.source.join("python_backend").join(path),
                &site.join("python_backend").join(path),
                &|path| path.file_name().is_none_or(|name| name != "__pycache__"),
            )?;
        }
        Ok(())
    }

    fn biome_launcher(&self) -> Result<PathBuf> {
        Ok(self
            .source
            .join("node_modules/@biomejs/biome")
            .canonicalize()?)
    }

    /// Every component from outside this repository, read from the assembled files.
    #[implements("FR-158-AC-9", "FR-190-AC-10")]
    fn components(&self, bundle: &Path, sysroot: &Path) -> Result<Vec<Component>> {
        let tree = self
            .runner
            .cargo(self.source, &[], self.channel)?
            .args([
                "tree",
                "--offline",
                "--locked",
                "-p",
                "agent-ix-semantic-compiler",
                "--no-default-features",
                "--edges",
                "normal",
                "--target",
                "x86_64-unknown-linux-gnu",
                "--prefix",
                "none",
                "--format",
                "{p}",
            ])
            .output()?;
        let mut components = notices::cargo(&text(tree, "linked Cargo packages")?, self.metadata)?;
        components.push(notices::rust(sysroot, self.channel)?);
        components.extend(notices::npm(
            &bundle.join("support/node_modules"),
            &self.biome_launcher()?,
        )?);
        components.extend(notices::python(&bundle.join("python").join(SITE_PACKAGES))?);
        components.sort_by_key(|component| (component.ecosystem as u8, component.name.clone()));
        Ok(components)
    }

    /// Write the release directory and return the bundle archive in it.
    #[implements("FR-190-AC-1", "NFR-040-AC-3")]
    fn release(&self, assembled: &Path, name: &str) -> Result<Subject> {
        let release = self.root.join("release");
        fs::create_dir(&release)?;
        let bundle_name = format!("{name}.tar.gz");
        let bundle = release.join(&bundle_name);
        let parent = assembled
            .parent()
            .ok_or_else(|| invalid("the assembled bundle has no parent"))?;
        text(
            self.runner
                .command(parent, "tar", &[])?
                .args([
                    "--create",
                    "--format=gnu",
                    "--sort=name",
                    "--owner=0",
                    "--group=0",
                    "--numeric-owner",
                    "--mode=u=rwX,go=rX",
                    "--use-compress-program=gzip -n",
                ])
                .arg(format!("--mtime=@{}", self.epoch))
                .arg("--file")
                .arg(&bundle)
                .arg(name)
                .env_remove("GZIP")
                .output()?,
            "bundle archive",
        )?;
        let bundle = Subject::new(bundle)?;
        let source_name = format!("semantic-compiler-{}-source.tar", self.version);
        let source = release.join(&source_name);
        fs::copy(&self.source_archive.path, &source)?;
        self.source_archive.verify(&source)?;
        fs::write(
            release.join(CHECKSUMS),
            format!(
                "{}  {source_name}\n{}  {bundle_name}\n",
                self.source_archive.sha256, bundle.sha256
            ),
        )?;
        Ok(bundle)
    }
}

/// Resolve one host's platform executable from this archive's locked pnpm store.
#[implements("FR-190-AC-17")]
fn bundled_biome_executable(source: &Path, package: &str) -> Result<PathBuf> {
    let source = source.canonicalize()?;
    let store = source.join("node_modules/.pnpm").canonicalize()?;
    if !store.starts_with(&source) {
        return Err(invalid(format!(
            "{} resolves outside the source archive",
            source.join("node_modules/.pnpm").display()
        ))
        .into());
    }
    let launcher = source.join("node_modules/@biomejs/biome").canonicalize()?;
    let link = launcher
        .parent()
        .ok_or_else(|| invalid("the locked Biome launcher has no package directory"))?
        .join(package);
    let package_root = link
        .canonicalize()
        .map_err(|error| invalid(format!("{}: {error}", link.display())))?;
    if !package_root.starts_with(&store) {
        return Err(invalid(format!(
            "{} resolves outside the locked pnpm store",
            link.display()
        ))
        .into());
    }

    let launcher_manifest: Value =
        serde_json::from_slice(&fs::read(launcher.join("package.json"))?)?;
    let package_manifest: Value =
        serde_json::from_slice(&fs::read(package_root.join("package.json"))?)?;
    let expected_name = format!("@biomejs/{package}");
    let launcher_version = launcher_manifest["version"]
        .as_str()
        .ok_or_else(|| invalid("the locked Biome launcher has no version"))?;
    let package_version = package_manifest["version"]
        .as_str()
        .ok_or_else(|| invalid(format!("{} has no version", link.display())))?;
    if package_manifest["name"].as_str() != Some(&expected_name)
        || package_version != launcher_version
    {
        return Err(invalid(format!(
            "{} is not the locked {expected_name} package",
            link.display()
        ))
        .into());
    }

    let executable = package_root.join("biome");
    if !fs::symlink_metadata(&executable)?.file_type().is_file() {
        return Err(invalid(format!(
            "{} is not a regular Biome executable",
            executable.display()
        ))
        .into());
    }
    Ok(executable)
}

/// Return the executable path shared by bundle assembly and the author check.
pub(super) fn bundled_biome_path(modules: &Path, package: &str) -> PathBuf {
    modules.join("@biomejs").join(package).join("biome")
}

fn copy_biome(executable: &Path, modules: &Path, package: &str) -> Result<PathBuf> {
    let destination = bundled_biome_path(modules, package);
    let source_package = executable
        .parent()
        .ok_or_else(|| invalid("the locked Biome executable has no package directory"))?;
    let package_directory = destination
        .parent()
        .ok_or_else(|| invalid("the bundled Biome executable has no package directory"))?;
    copy(source_package, package_directory, &|_| true)?;
    Ok(destination)
}

/// Copy a file, or the kept entries of a directory. A link is refused.
pub(super) fn copy(from: &Path, to: &Path, keep: &dyn Fn(&Path) -> bool) -> Result<()> {
    let kind = fs::symlink_metadata(from)
        .map_err(|error| invalid(format!("{}: {error}", from.display())))?
        .file_type();
    if kind.is_dir() {
        fs::create_dir_all(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            if keep(&entry.path()) {
                copy(&entry.path(), &to.join(entry.file_name()), keep)?;
            }
        }
        return Ok(());
    }
    if !kind.is_file() {
        return Err(invalid(format!("{} is not a file or directory", from.display())).into());
    }
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(from, to)?;
    Ok(())
}

/// Copy the TypeSpec compiler and emitter, with the dependencies they load,
/// from the linked pnpm installation into one flat directory.
fn node_packages(installed: &Path, modules: &Path) -> Result<()> {
    let run_time = |path: &Path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        name != "node_modules"
            && ![".map", ".d.ts", ".d.mts", ".d.cts"]
                .iter()
                .any(|suffix| name.ends_with(suffix))
    };
    let mut pending = vec![
        installed.join("@typespec/compiler"),
        installed.join("@typespec/json-schema"),
    ];
    let mut versions = BTreeMap::new();
    while let Some(link) = pending.pop() {
        let package = link
            .canonicalize()
            .map_err(|error| invalid(format!("{}: {error}", link.display())))?;
        let manifest: Value = serde_json::from_slice(&fs::read(package.join("package.json"))?)?;
        let (Some(name), Some(version)) = (manifest["name"].as_str(), manifest["version"].as_str())
        else {
            return Err(invalid(format!("{} has no identity", package.display())).into());
        };
        if let Some(previous) = versions.insert(name.to_owned(), version.to_owned()) {
            if previous != version {
                return Err(invalid(format!(
                    "the bundle needs {name} at both {previous} and {version}"
                ))
                .into());
            }
            continue;
        }
        copy(&package, &modules.join(name), &run_time)?;
        let siblings = package
            .ancestors()
            .nth(name.split('/').count())
            .ok_or_else(|| invalid(format!("{name} is outside a package directory")))?;
        pending.extend(
            manifest["dependencies"]
                .as_object()
                .into_iter()
                .flat_map(|dependencies| dependencies.keys())
                .filter(|dependency| !UNUSED_NODE_PACKAGES.contains(&dependency.as_str()))
                .map(|dependency| siblings.join(dependency)),
        );
    }
    Ok(())
}

/// Copy each distribution's recorded files, without its scripts, its caches and
/// the installer's own records.
fn python_distributions(installed: &Path, site: &Path) -> Result<()> {
    let records = fs::read_dir(installed)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>>>()?;
    for name in PYTHON_DISTRIBUTIONS {
        let prefix = format!("{name}-");
        let information = records
            .iter()
            .find(|entry| entry.starts_with(&prefix) && entry.ends_with(".dist-info"))
            .ok_or_else(|| invalid(format!("the Python package {name} is not installed")))?;
        let record = fs::read_to_string(installed.join(information).join("RECORD"))?;
        for line in record.lines() {
            let path = line.split(',').next().unwrap_or("").trim_matches('"');
            let file = path.rsplit('/').next().unwrap_or("");
            let installer = path.starts_with(information.as_str())
                && ["RECORD", "INSTALLER", "REQUESTED", "direct_url.json"].contains(&file);
            if path.is_empty()
                || path.starts_with("../")
                || path.contains("__pycache__/")
                || installer
            {
                continue;
            }
            copy(&installed.join(path), &site.join(path), &|_| true)?;
        }
    }
    Ok(())
}

/// Require the installed packages of a directory to be exactly the listed ones.
#[implements("FR-190-AC-15")]
fn check_python_packages(site: &Path) -> Result<()> {
    let mut absent = BTreeSet::from(PYTHON_DISTRIBUTIONS.map(str::to_owned));
    for entry in fs::read_dir(site)? {
        let entry = entry?.file_name().to_string_lossy().into_owned();
        let Some((name, _)) = entry
            .strip_suffix(".dist-info")
            .and_then(|identity| identity.split_once('-'))
        else {
            continue;
        };
        if !absent.remove(name) {
            return Err(invalid(format!("the Python package {name} is not listed")).into());
        }
    }
    match absent.first() {
        Some(name) => Err(invalid(format!("the bundle has no Python package {name}")).into()),
        None => Ok(()),
    }
}

fn native_files(directory: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.is_dir() {
            files.extend(native_files(&path)?);
        } else if fs::read(&path)?.starts_with(b"\x7fELF") {
            files.push(path);
        }
    }
    Ok(files)
}

fn version_references(file: &Path) -> Result<String> {
    text(
        Command::new("readelf")
            .env("LC_ALL", "C")
            .args(["--version-info", "--wide"])
            .arg(file)
            .output()?,
        "native version references",
    )
}

/// Refuse a strong glibc reference above the limit in a `readelf` version report.
#[implements("FR-190-AC-12")]
fn check_glibc(file: &Path, report: &str, limit: (u32, u32)) -> Result<()> {
    let late = report
        .lines()
        .filter(|line| !line.contains("WEAK"))
        .filter_map(|line| line.split_once("Name: GLIBC_"))
        .filter_map(|(_, version)| version.split_whitespace().next())
        .find(|version| {
            let mut numbers = version.split('.').map(str::parse::<u32>);
            match (numbers.next(), numbers.next()) {
                (Some(Ok(major)), Some(Ok(minor))) => (major, minor) > limit,
                // A named reference such as GLIBC_ABI_DT_RELR has no older provider.
                _ => true,
            }
        });
    match late {
        Some(version) => Err(invalid(format!(
            "{} needs GLIBC_{version}, above {}.{}",
            file.display(),
            limit.0,
            limit.1
        ))
        .into()),
        None => Ok(()),
    }
}

/// The first build directory, or path component naming the user, in the bytes.
#[implements("FR-190-AC-14")]
fn build_trace(bytes: &[u8], directories: &[&Path], user: &str) -> Option<String> {
    let in_name = |byte: &u8| byte.is_ascii_alphanumeric() || b"._-".contains(byte);
    let contains = |needle: &str, whole_name: bool| {
        bytes
            .windows(needle.len())
            .enumerate()
            .any(|(start, window)| {
                window == needle.as_bytes()
                    && !(whole_name && bytes.get(start + needle.len()).is_some_and(in_name))
            })
    };
    directories
        .iter()
        .map(|directory| directory.display().to_string())
        .find(|directory| contains(directory, false))
        .or_else(|| {
            let component = format!("/{user}");
            contains(&component, true).then_some(component)
        })
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use ix_trace_rs::trace;

    use super::*;

    #[test]
    #[trace("FR-190-AC-12", "TC-2601")]
    fn a_strong_reference_above_the_limit_is_refused() {
        let file = Path::new("bin/example");
        let report = |version: &str, flags: &str| {
            format!("  0x0010:   Name: GLIBC_2.2.5  Flags: none  Version: 3\n  0x0020:   Name: GLIBC_{version}  Flags: {flags}  Version: 4\n")
        };
        for accepted in [report("2.35", "none"), report("2.39", "WEAK")] {
            check_glibc(file, &accepted, LOWEST_GLIBC).unwrap();
        }
        for version in ["2.36", "3.0", "ABI_DT_RELR"] {
            let refusal = check_glibc(file, &report(version, "none"), LOWEST_GLIBC)
                .unwrap_err()
                .to_string();
            assert!(
                refusal.contains("bin/example") && refusal.contains(version),
                "{refusal}"
            );
        }
    }

    #[test]
    #[trace("FR-190-AC-14", "TC-2603")]
    fn a_build_path_or_user_component_is_found() {
        let directories = [Path::new("/work/stage"), Path::new("/home/ann/.cargo")];
        let trace = |text: &str| build_trace(text.as_bytes(), &directories, "ann");
        assert_eq!(trace("/build/src/lib.rs /cargo/registry /annex"), None);
        for found in [
            "at /work/stage/src/lib.rs",
            "/home/ann/.cargo/registry",
            "/users/ann/x",
            "/users/ann",
        ] {
            assert!(trace(found).is_some(), "{found}");
        }
    }

    #[test]
    #[trace("FR-190-AC-15", "TC-2604")]
    fn only_listed_python_packages_are_carried() {
        let root = tempfile::tempdir().unwrap();
        let installed = root.path().join("installed");
        for name in PYTHON_DISTRIBUTIONS
            .into_iter()
            .chain(["black", "pathspec"])
        {
            let information = format!("{name}-1.0.dist-info");
            for directory in [name, information.as_str()] {
                fs::create_dir_all(installed.join(directory)).unwrap();
            }
            fs::write(installed.join(name).join("__init__.py"), "").unwrap();
            fs::write(installed.join(&information).join("METADATA"), "").unwrap();
            let record = format!(
                "{name}/__init__.py,,\n{information}/METADATA,,\n{information}/RECORD,,\n../bin/{name},,\n"
            );
            fs::write(installed.join(&information).join("RECORD"), record).unwrap();
        }
        let site = root.path().join("site");
        python_distributions(&installed, &site).unwrap();
        check_python_packages(&site).unwrap();
        assert!(site.join("pydantic/__init__.py").is_file());
        assert!(!site.join("black").exists());

        let refusal = check_python_packages(&installed).unwrap_err().to_string();
        assert!(
            refusal.contains("black") || refusal.contains("pathspec"),
            "{refusal}"
        );
        fs::remove_dir_all(site.join("inflect-1.0.dist-info")).unwrap();
        let refusal = check_python_packages(&site).unwrap_err().to_string();
        assert!(refusal.contains("inflect"), "{refusal}");
    }

    #[test]
    #[trace("FR-190-AC-1", "TC-2590")]
    fn only_loaded_node_packages_are_copied_once() {
        let root = tempfile::tempdir().unwrap();
        let store = root.path().join("store/node_modules");
        let package = |name: &str, version: &str, dependencies: Value| {
            let directory = store.join(name);
            fs::create_dir_all(directory.join("node_modules")).unwrap();
            fs::write(
                directory.join("package.json"),
                json!({"name": name, "version": version, "dependencies": dependencies}).to_string(),
            )
            .unwrap();
            fs::write(directory.join("index.d.ts"), "types").unwrap();
        };
        package(
            "@typespec/compiler",
            "1.0.0",
            json!({"shared": "1", "yargs": "1"}),
        );
        package("@typespec/json-schema", "1.0.0", json!({"shared": "1"}));
        package("shared", "2.0.0", json!({}));
        let modules = root.path().join("modules");
        node_packages(&store, &modules).unwrap();
        assert!(modules.join("shared/package.json").is_file());
        assert!(!modules.join("shared/index.d.ts").exists());
        assert!(!modules.join("shared/node_modules").exists());
        fs::remove_dir_all(store.join("shared")).unwrap();
        let refusal = node_packages(&store, &root.path().join("again")).unwrap_err();
        assert!(refusal.to_string().contains("shared"), "{refusal}");
    }

    #[test]
    #[trace("FR-190-AC-17", "TC-2606")]
    fn pnpm_biome_link_is_copied_from_the_locked_store_and_other_links_are_refused() {
        fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf) {
            let root = tempfile::tempdir().unwrap();
            let source = root.path().join("source");
            let launcher =
                source.join("node_modules/.pnpm/@biomejs+biome@2.6.11/node_modules/@biomejs/biome");
            let store_package = source.join(
                "node_modules/.pnpm/@biomejs+cli-linux-x64@2.6.11/node_modules/@biomejs/cli-linux-x64",
            );
            fs::create_dir_all(&launcher).unwrap();
            fs::create_dir_all(source.join("node_modules/@biomejs")).unwrap();
            symlink(&launcher, source.join("node_modules/@biomejs/biome")).unwrap();
            fs::create_dir_all(&store_package).unwrap();
            fs::write(
                launcher.join("package.json"),
                r#"{"name":"@biomejs/biome","version":"2.6.11"}"#,
            )
            .unwrap();
            fs::write(launcher.join("LICENSE"), "Biome license").unwrap();
            fs::write(launcher.join("ROME-LICENSE-MIT"), "Rome MIT license").unwrap();
            fs::write(
                store_package.join("CHANGELOG.md"),
                "locked package changelog",
            )
            .unwrap();
            fs::write(
                store_package.join("package.json"),
                r#"{"name":"@biomejs/cli-linux-x64","version":"2.6.11","license":"Apache-2.0"}"#,
            )
            .unwrap();
            fs::write(store_package.join("biome"), "pinned executable bytes").unwrap();
            symlink(
                &store_package,
                launcher.parent().unwrap().join("cli-linux-x64"),
            )
            .unwrap();
            (root, source, store_package)
        }

        if let Some(source) = std::env::var_os("FCD_REHEARSAL_BIOME_SOURCE") {
            let source = PathBuf::from(source);
            let executable = bundled_biome_executable(&source, "cli-linux-x64").unwrap();
            let manifest: Value = serde_json::from_slice(
                &fs::read(executable.with_file_name("package.json")).unwrap(),
            )
            .unwrap();
            let version = manifest["version"].as_str().expect("package version");
            assert_eq!(version, "2.6.11");
            let retained_bundle = tempfile::tempdir().unwrap();
            let modules = retained_bundle.path().join("support/node_modules");
            let destination = copy_biome(&executable, &modules, "cli-linux-x64").unwrap();
            let expected_package = modules.join("@biomejs/cli-linux-x64");
            assert_eq!(destination, expected_package.join("biome"));
            let smoke = Command::new(&destination)
                .arg("--version")
                .output()
                .unwrap();
            assert!(smoke.status.success(), "copied Biome --version failed");
            let reported_version = format!(
                "{}{}",
                String::from_utf8_lossy(&smoke.stdout),
                String::from_utf8_lossy(&smoke.stderr)
            );
            assert!(
                reported_version.contains(version),
                "copied Biome reported {reported_version:?}, expected {version}"
            );
            eprintln!(
                "retained pnpm Biome source={} executable={} staged={} package_version={version} smoke_version={}",
                source.display(),
                executable.display(),
                destination.display(),
                reported_version.trim()
            );
            assert!(
                expected_package.is_dir(),
                "the copied platform package directory must exist"
            );
            assert!(
                fs::symlink_metadata(&destination)
                    .unwrap()
                    .file_type()
                    .is_file(),
                "the copied platform executable must be a regular file"
            );
            let launcher = source
                .join("node_modules/@biomejs/biome")
                .canonicalize()
                .unwrap();
            let components = crate::notices::npm(&modules, &launcher).unwrap();
            assert_eq!(components.len(), 1);
            assert_eq!(components[0].name, "@biomejs/cli-linux-x64");
            assert_eq!(components[0].version, version);
            assert_eq!(components[0].license, "MIT OR Apache-2.0");
            let mut package_files = fs::read_dir(&expected_package)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .collect::<Vec<_>>();
            package_files.sort();
            assert!(package_files.contains(&"CHANGELOG.md".to_owned()));
            assert!(package_files.contains(&"package.json".to_owned()));
            assert!(package_files.contains(&"biome".to_owned()));
            eprintln!(
                "retained pnpm Biome notice_component={}@{} license={} package_files={package_files:?}",
                components[0].name, components[0].version, components[0].license
            );
        }

        let (root, source, _store_package) = fixture();

        let executable = bundled_biome_executable(&source, "cli-linux-x64").unwrap();
        let destination = copy_biome(
            &executable,
            &root.path().join("bundle/support/node_modules"),
            "cli-linux-x64",
        )
        .unwrap();
        let expected_package = root
            .path()
            .join("bundle/support/node_modules/@biomejs/cli-linux-x64");
        assert_eq!(destination, expected_package.join("biome"));
        assert!(expected_package.is_dir());
        assert!(fs::symlink_metadata(&destination)
            .unwrap()
            .file_type()
            .is_file());
        assert_eq!(fs::read(&destination).unwrap(), b"pinned executable bytes");
        let launcher = source
            .join("node_modules/@biomejs/biome")
            .canonicalize()
            .unwrap();
        let components =
            crate::notices::npm(&root.path().join("bundle/support/node_modules"), &launcher)
                .unwrap();
        assert_eq!(components.len(), 1);
        assert_eq!(components[0].name, "@biomejs/cli-linux-x64");
        assert_eq!(components[0].version, "2.6.11");
        assert_eq!(components[0].license, "Apache-2.0");
        assert!(destination.parent().unwrap().join("CHANGELOG.md").is_file());

        let outside = root.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("biome"), "outside executable").unwrap();
        fs::write(
            outside.join("package.json"),
            r#"{"name":"@biomejs/cli-linux-x64","version":"2.6.11"}"#,
        )
        .unwrap();
        let link = source
            .join("node_modules/.pnpm/@biomejs+biome@2.6.11/node_modules/@biomejs/cli-linux-x64");
        fs::remove_file(&link).unwrap();
        symlink(&outside, &link).unwrap();
        let refusal = bundled_biome_executable(&source, "cli-linux-x64")
            .unwrap_err()
            .to_string();
        assert!(
            refusal.contains("outside the locked pnpm store"),
            "{refusal}"
        );
        fs::remove_dir_all(&source).unwrap();
        assert_eq!(fs::read(&destination).unwrap(), b"pinned executable bytes");

        let (root, source, _store_package) = fixture();
        let outside = root.path().join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("biome"), "outside executable").unwrap();
        fs::write(
            outside.join("package.json"),
            r#"{"name":"@biomejs/cli-linux-x64","version":"2.6.11"}"#,
        )
        .unwrap();
        let outside_store = outside.join(".pnpm");
        let outside_package =
            outside_store.join("@biomejs+cli-linux-x64@2.6.11/node_modules/@biomejs/cli-linux-x64");
        fs::create_dir_all(&outside_package).unwrap();
        fs::write(
            outside_package.join("package.json"),
            r#"{"name":"@biomejs/cli-linux-x64","version":"2.6.11"}"#,
        )
        .unwrap();
        fs::write(outside_package.join("biome"), "outside locked store").unwrap();
        fs::remove_dir_all(source.join("node_modules/.pnpm")).unwrap();
        symlink(&outside_store, source.join("node_modules/.pnpm")).unwrap();
        let refusal = bundled_biome_executable(&source, "cli-linux-x64")
            .unwrap_err()
            .to_string();
        assert!(refusal.contains("outside the source archive"), "{refusal}");

        let unrelated_link = root.path().join("unrelated-link");
        symlink(&outside.join("biome"), &unrelated_link).unwrap();
        let refusal = copy(&unrelated_link, &root.path().join("refused"), &|_| true)
            .unwrap_err()
            .to_string();
        assert!(refusal.contains("not a file or directory"), "{refusal}");
    }
}
