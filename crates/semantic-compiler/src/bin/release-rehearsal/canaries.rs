//! Native canaries installed into consumers with the generator tree hidden.

use std::fs;
use std::path::{Path, PathBuf};

use agent_ix_semantic_compiler::targets::GENERATED_SOURCE_LICENSE;
use ix_trace_rs::implements;
use serde::Serialize;
use serde_json::{json, Value};

use crate::artifacts::{extract, invalid, json_file, logged, text, Result, Runner, Subject};
use crate::compiler::Compiler;

const RUST_PACKAGE: &str = "agent-ix-shared-scalars-1.0.0.crate";
const NPM_NAME: &str = "@agent-ix/semantic-agent-ix__shared-scalars";
const WHEEL: &str = "semantic_release_canary-1.0.0-py3-none-any.whl";

/// Pydantic and its dependencies. `pip` refuses a consumer that needs another.
const PYDANTIC_PACKAGES: [&str; 5] = [
    "annotated-types",
    "pydantic",
    "pydantic-core",
    "typing-extensions",
    "typing-inspection",
];

const RUST_PROBE: &str = r##"
fn main() {
    use agent_ix_shared_scalars::Note;
    let sample: Note = serde_json::from_str(r#"{"id":"note"}"#).unwrap();
    assert_eq!(sample.id.get(), "note");
    let invalid = serde_json::from_str::<Note>(r#"{"id":""}"#).unwrap_err();
    assert!(invalid.to_string().contains("Text-minLength"), "{invalid}");
    println!("Rust admitted Note and refused an empty id");
}
"##;

const TYPESCRIPT_PROBE: &str = r#"
import assert from "node:assert/strict";
import { validateNote } from "./compiled/index.js";
assert.equal(validateNote({ id: "note" }).value.id, "note");
const invalid = validateNote({ id: "" });
assert.equal(invalid.ok, false);
assert.ok(invalid.errors.some((error) =>
    error.code === "agent-ix.shared-scalars.TEXT_MINLENGTH" &&
    error.pointer === "/id"
), JSON.stringify(invalid));
console.log("TypeScript admitted Note and refused an empty id");
"#;

const PYTHON_PROBE: &str = r#"
from pydantic import ValidationError
from semantic_release_canary import Note

assert Note.model_validate({"id": "note"}).id.root == "note"
try:
    Note.model_validate({"id": ""})
except ValidationError as error:
    assert any(row["type"] == "string_too_short" and row["loc"] == ("id",)
               for row in error.errors()), error
else:
    raise AssertionError("an empty id was admitted")
print("Python admitted Note and refused an empty id")
"#;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Language {
    Rust,
    Npm,
    Python,
}

impl Language {
    fn directory(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Npm => "npm",
            Self::Python => "python",
        }
    }

    fn target(self) -> &'static str {
        match self {
            Self::Rust => "rust",
            Self::Npm => "typescript",
            Self::Python => "python-pydantic-v2",
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Canary {
    pub(super) language: Language,
    pub(super) subject: Subject,
    pub(super) backend: String,
    pub(super) target: &'static str,
    pub(super) installed_dependencies: Option<PathBuf>,
    pub(super) compiler_archive_sha256: String,
    pub(super) compiler_sha256: String,
    pub(super) packaging_inputs: Value,
}

pub(super) struct Canaries<'a> {
    pub(super) runner: &'a Runner,
    pub(super) compiler: &'a Compiler,
    pub(super) epoch: &'a str,
}

impl Canaries<'_> {
    #[implements("FR-158-AC-3", "NFR-040-AC-3")]
    pub(super) fn package(&self, ir: &Path) -> Result<Vec<Canary>> {
        let mut results = Vec::new();
        for language in [Language::Rust, Language::Npm, Language::Python] {
            let stage = self.stage(language);
            let generated = stage.join("generated");
            fs::create_dir_all(&stage)?;
            let manifest = stage.join("manifest.json");
            logged(
                self.runner
                    .command(&self.compiler.source, &self.compiler.binary.path, &[])?
                    .args(["generate", "--ir"])
                    .arg(ir)
                    .args(["--target", language.target(), "--out-root"])
                    .arg(&generated)
                    .arg("--manifest")
                    .arg(&manifest),
                &stage.join("generation.log"),
            )?;
            let manifest_document: Value = serde_json::from_slice(&fs::read(&manifest)?)?;
            let backend = manifest_document["backend"]
                .as_str()
                .ok_or_else(|| invalid("generated package has no backend identity"))?;
            if manifest_document["state"] != "success" {
                return Err(
                    invalid(format!("{} generation did not succeed", language.target())).into(),
                );
            }
            let archive = match language {
                Language::Rust => self.package_rust(&stage, &generated)?,
                Language::Npm => self.package_npm(&stage, &generated)?,
                Language::Python => self.package_python(&stage, &generated)?,
            };
            let subject = Subject::new(archive)?;
            let packaging_inputs = self.packaging_inputs(language, &stage, &generated, &subject)?;
            results.push(Canary {
                language,
                subject,
                backend: backend.to_owned(),
                target: language.target(),
                installed_dependencies: None,
                compiler_archive_sha256: self.compiler.archive.sha256.clone(),
                compiler_sha256: self.compiler.binary.sha256.clone(),
                packaging_inputs,
            });
        }
        Ok(results)
    }

    #[implements("FR-158-AC-3", "FR-158-AC-5", "FR-158-AC-9", "NFR-040-AC-6")]
    pub(super) fn install(&self, canary: &Canary, input: &Path) -> Result<PathBuf> {
        canary.subject.verify(input)?;
        let stage = self.stage(canary.language);
        let generated = stage.join("generated");
        let consumer = stage.join("consumer");
        fs::create_dir(&consumer)?;
        match canary.language {
            Language::Rust => self.install_rust(&canary.subject, input, &generated, &consumer),
            Language::Npm => self.install_npm(input, &generated, &consumer),
            Language::Python => self.install_python(input, &generated, &consumer),
        }
    }

    fn stage(&self, language: Language) -> PathBuf {
        self.compiler.root.join(language.directory())
    }

    #[implements("NFR-040-AC-3")]
    fn packaging_inputs(
        &self,
        language: Language,
        stage: &Path,
        generated: &Path,
        archive: &Subject,
    ) -> Result<Value> {
        match language {
            Language::Rust => {
                let version = self
                    .runner
                    .cargo(generated, &[], &self.compiler.rust_channel)?
                    .arg("--version")
                    .output()?;
                archive.verify(&archive.path)?;
                let lock = self
                    .runner
                    .command(stage, "tar", &[])?
                    .arg("-xOf")
                    .arg(&archive.path)
                    .arg("agent-ix-shared-scalars-1.0.0/Cargo.lock")
                    .output()?;
                Ok(json!({"packager": text(version, "Cargo package version")?,
                    "rustChannel": self.compiler.rust_channel,
                    "resolvedLock": text(lock, "packaged crate lockfile")?}))
            }
            Language::Npm => {
                let version = self
                    .runner
                    .command(generated, "npm", &[])?
                    .arg("--version")
                    .output()?;
                let manifest: Value =
                    serde_json::from_slice(&fs::read(generated.join("package.json"))?)?;
                Ok(json!({"packager": text(version, "npm pack version")?, "package": manifest}))
            }
            Language::Python => {
                let version = self
                    .runner
                    .command(&stage.join("wheel-source"), "poetry", &[])?
                    .arg("--version")
                    .output()?;
                let dependencies: Value =
                    serde_json::from_slice(&fs::read(stage.join("generator-dependencies.json"))?)?;
                Ok(
                    json!({"packager": text(version, "Poetry wheel packager version")?,
                    "resolvedProducerDependencies": dependencies, "sourceDateEpoch": self.epoch}),
                )
            }
        }
    }

    fn package_rust(&self, stage: &Path, generated: &Path) -> Result<PathBuf> {
        let package = stage.join("crate-target");
        logged(
            self.runner
                .cargo(generated, &[], &self.compiler.rust_channel)?
                .args(["package", "--offline", "--no-verify", "--target-dir"])
                .arg(&package),
            &stage.join("pack.log"),
        )?;
        let archive = stage.join(RUST_PACKAGE);
        fs::rename(package.join("package").join(RUST_PACKAGE), &archive)?;
        Ok(archive)
    }

    fn package_npm(&self, stage: &Path, generated: &Path) -> Result<PathBuf> {
        let output = stage.join("pack.json");
        logged(
            self.runner
                .command(generated, "npm", &[])?
                .args(["pack", "--ignore-scripts", "--json", "--pack-destination"])
                .arg(stage),
            &output,
        )?;
        let metadata: Value = serde_json::from_slice(&fs::read(output)?)?;
        let name = metadata
            .get(0)
            .and_then(|row| row["filename"].as_str())
            .filter(|name| {
                Path::new(name)
                    .file_name()
                    .is_some_and(|file| file == *name)
            })
            .ok_or_else(|| invalid("npm pack did not return an archive name"))?;
        Ok(stage.join(name))
    }

    fn package_python(&self, stage: &Path, generated: &Path) -> Result<PathBuf> {
        let dependencies = self.python_dependencies()?;
        let pydantic = package_version(&dependencies, "pydantic")
            .ok_or_else(|| invalid("the qualified Python environment has no Pydantic"))?;
        let package = stage.join("wheel-source");
        fs::create_dir(&package)?;
        fs::rename(generated, package.join("semantic_release_canary"))?;
        fs::write(
            package.join("pyproject.toml"),
            format!(
                "[project]\nname = \"semantic-release-canary\"\nversion = \"1.0.0\"\nrequires-python = \">=3.13,<3.14\"\nlicense = \"{GENERATED_SOURCE_LICENSE}\"\ndependencies = [\"pydantic=={pydantic}\"]\n\n[build-system]\nrequires = [\"poetry-core\"]\nbuild-backend = \"poetry.core.masonry.api\"\n"
            ),
        )?;
        logged(
            self.runner
                .command(&package, "poetry", &[])?
                .args(["build", "--format", "wheel", "--output"])
                .arg(stage)
                .env("VIRTUAL_ENV", self.compiler.source.join(".venv"))
                .env("SOURCE_DATE_EPOCH", self.epoch),
            &stage.join("pack.log"),
        )?;
        json_file(&stage.join("generator-dependencies.json"), &dependencies)?;
        Ok(stage.join(WHEEL))
    }

    #[implements("FR-024-AC-9")]
    fn install_rust(
        &self,
        subject: &Subject,
        input: &Path,
        generated: &Path,
        consumer: &Path,
    ) -> Result<PathBuf> {
        let installed = consumer.join("installed");
        extract(self.runner, subject, input, &installed)?;
        let package = installed.join("agent-ix-shared-scalars-1.0.0");
        verify_license_text(&package, &self.compiler.source)?;
        let manifest = fs::read_to_string(package.join("Cargo.toml"))?;
        if !manifest
            .lines()
            .any(|line| line.trim() == format!("license = \"{GENERATED_SOURCE_LICENSE}\""))
            || !fs::read_to_string(package.join("README.md"))?.contains(GENERATED_SOURCE_LICENSE)
        {
            return Err(invalid(
                "installed Rust package source license disagrees with the target contract",
            )
            .into());
        }
        fs::create_dir(consumer.join("src"))?;
        fs::copy(
            self.compiler.source.join("rust-toolchain.toml"),
            consumer.join("rust-toolchain.toml"),
        )?;
        fs::write(
            consumer.join("Cargo.toml"),
            "[package]\nname = \"release-canary\"\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n[workspace]\n[dependencies]\nagent-ix-shared-scalars = { path = \"installed/agent-ix-shared-scalars-1.0.0\" }\nserde_json = \"=1.0.157\"\n",
        )?;
        fs::write(consumer.join("src/main.rs"), RUST_PROBE)?;
        logged(
            self.runner
                .cargo(consumer, &[generated], &self.compiler.rust_channel)?
                .args(["generate-lockfile", "--offline"]),
            &consumer.join("resolve.log"),
        )?;
        let dependencies = consumer.join("cargo-metadata.json");
        logged(
            self.runner
                .cargo(consumer, &[generated], &self.compiler.rust_channel)?
                .args(["metadata", "--offline", "--locked", "--format-version", "1"]),
            &dependencies,
        )?;
        logged(
            self.runner
                .cargo(consumer, &[generated], &self.compiler.rust_channel)?
                .args(["run", "--offline", "--locked", "-j", "4"]),
            &consumer.join("run.log"),
        )?;
        Ok(dependencies)
    }

    #[implements("FR-024-AC-9")]
    fn install_npm(&self, input: &Path, generated: &Path, consumer: &Path) -> Result<PathBuf> {
        fs::write(
            consumer.join("package.json"),
            r#"{"private":true,"type":"module"}"#,
        )?;
        logged(
            self.runner
                .command(consumer, "npm", &[generated])?
                .args([
                    "install",
                    "--offline",
                    "--ignore-scripts",
                    "--no-audit",
                    "--no-fund",
                ])
                .arg(input),
            &consumer.join("install.log"),
        )?;
        let resolution = text(
            self.runner
                .command(consumer, "node", &[generated])?
                .args([
                    "--input-type=module",
                    "--eval",
                    "import { fileURLToPath } from 'node:url'; console.log(fileURLToPath(import.meta.resolve('@agent-ix/semantic-agent-ix__shared-scalars')));",
                ])
                .output()?,
            "installed npm entry point",
        )?;
        let installed = consumer.join("node_modules").join(NPM_NAME);
        verify_license_text(&installed, &self.compiler.source)?;
        let manifest: Value = serde_json::from_slice(&fs::read(installed.join("package.json"))?)?;
        if manifest["license"] != GENERATED_SOURCE_LICENSE {
            return Err(invalid(
                "installed npm package source license disagrees with the target contract",
            )
            .into());
        }
        if Path::new(&resolution) != installed.join("index.ts") {
            return Err(invalid(format!(
                "unexpected installed npm entry point: {resolution}"
            ))
            .into());
        }
        let mut modules = fs::read_dir(&installed)?
            .collect::<std::result::Result<Vec<_>, _>>()?
            .into_iter()
            .map(|module| module.path())
            .filter(|path| path.extension() == Some(std::ffi::OsStr::new("ts")))
            .collect::<Vec<_>>();
        modules.sort();
        let header = format!("/**\n * SPDX-License-Identifier: {GENERATED_SOURCE_LICENSE}\n");
        for path in &modules {
            let source = fs::read_to_string(path)?;
            if !source.starts_with(&header) {
                return Err(invalid(format!("wrong SPDX header in {}", path.display())).into());
            }
        }
        logged(
            self.runner
                .command(consumer, "node", &[generated])?
                .arg(self.compiler.source.join("node_modules/typescript/bin/tsc"))
                .args([
                    "--strict",
                    "--target",
                    "ES2022",
                    "--module",
                    "NodeNext",
                    "--moduleResolution",
                    "NodeNext",
                    "--outDir",
                    "compiled",
                ])
                .args(modules),
            &consumer.join("compile.log"),
        )?;
        fs::write(consumer.join("probe.mjs"), TYPESCRIPT_PROBE)?;
        logged(
            self.runner
                .command(consumer, "node", &[generated])?
                .arg("probe.mjs"),
            &consumer.join("run.log"),
        )?;
        let dependencies = consumer.join("npm-dependencies.json");
        logged(
            self.runner
                .command(consumer, "npm", &[generated])?
                .args(["ls", "--all", "--json"]),
            &dependencies,
        )?;
        Ok(dependencies)
    }

    fn python_dependencies(&self) -> Result<Value> {
        let output = self
            .runner
            .command(&self.compiler.source, "poetry", &[])?
            .args(["run", "python", "-m", "pip", "list", "--format", "json"])
            .output()?;
        Ok(serde_json::from_str(&text(
            output,
            "resolved qualified Python producer",
        )?)?)
    }

    #[implements("FR-024-AC-9")]
    fn install_python(&self, input: &Path, generated: &Path, consumer: &Path) -> Result<PathBuf> {
        let wheel_source = generated.with_file_name("wheel-source");
        let generator_environment = self.compiler.source.join(".venv");
        let hidden = &[wheel_source.as_path(), generator_environment.as_path()];
        logged(
            self.runner.command(consumer, "python3.13", hidden)?.args([
                "-m",
                "venv",
                "environment",
            ]),
            &consumer.join("environment.log"),
        )?;
        let python = consumer.join("environment/bin/python");
        let lock = fs::read_to_string(self.compiler.source.join("poetry.lock"))?;
        fs::write(
            consumer.join("requirements.txt"),
            hashed_requirements(&lock, &PYDANTIC_PACKAGES)?,
        )?;
        logged(
            self.runner.command(consumer, &python, hidden)?.args([
                "-m",
                "pip",
                "install",
                "--disable-pip-version-check",
                "--no-input",
                "--only-binary=:all:",
                "--require-hashes",
                "--requirement",
                "requirements.txt",
            ]),
            &consumer.join("dependencies.log"),
        )?;
        logged(
            self.runner
                .command(consumer, &python, hidden)?
                .args([
                    "-m",
                    "pip",
                    "install",
                    "--disable-pip-version-check",
                    "--no-input",
                    "--no-index",
                    "--no-deps",
                ])
                .arg(input),
            &consumer.join("install.log"),
        )?;
        logged(
            self.runner
                .command(consumer, &python, hidden)?
                .args(["-m", "pip", "check"]),
            &consumer.join("check.log"),
        )?;
        let metadata = fs::read_to_string(consumer.join(
            "environment/lib/python3.13/site-packages/semantic_release_canary-1.0.0.dist-info/METADATA",
        ))?;
        verify_wheel_license(&metadata)?;
        fs::write(consumer.join("probe.py"), PYTHON_PROBE)?;
        logged(
            self.runner
                .command(consumer, &python, hidden)?
                .args(["-I", "probe.py"]),
            &consumer.join("run.log"),
        )?;
        let dependencies = consumer.join("pip-dependencies.json");
        let result = self
            .runner
            .command(consumer, &python, hidden)?
            .args(["-m", "pip", "list", "--format", "json"])
            .output()?;
        let list: Value = serde_json::from_str(&text(result, "installed Python dependencies")?)?;
        if package_version(&list, "semantic-release-canary") != Some("1.0.0") {
            return Err(
                invalid("the Python consumer did not install the staged distribution").into(),
            );
        }
        json_file(&dependencies, &json!(list))?;
        Ok(dependencies)
    }
}

/// The locked version and hashes of each package, as `pip` requirements.
#[implements("FR-158-AC-3")]
fn hashed_requirements(lock: &str, names: &[&str]) -> Result<String> {
    let mut requirements = String::new();
    for name in names {
        let heading = format!("name = \"{name}\"");
        let entry = lock
            .split("\n[[package]]\n")
            .skip(1)
            .find(|entry| entry.lines().next() == Some(heading.as_str()))
            .ok_or_else(|| invalid(format!("poetry.lock has no {name}")))?;
        let version = entry
            .lines()
            .find_map(|line| line.strip_prefix("version = \"")?.strip_suffix('"'))
            .ok_or_else(|| invalid(format!("poetry.lock has no version of {name}")))?;
        let files = entry
            .split_once("\nfiles = [\n")
            .and_then(|(_, tail)| tail.split_once("\n]"))
            .map_or("", |(files, _)| files);
        let hashes = files
            .split("hash = \"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .map(|hash| format!(" --hash={hash}"))
            .collect::<String>();
        if hashes.is_empty() {
            return Err(invalid(format!("poetry.lock has no hash of {name}")).into());
        }
        requirements.push_str(&format!("{name}=={version}{hashes}\n"));
    }
    Ok(requirements)
}

#[implements("FR-024-AC-9")]
fn verify_wheel_license(metadata: &str) -> Result<()> {
    let mut declaration = None;
    let mut previous_is_license = false;
    for line in metadata.lines().take_while(|line| !line.is_empty()) {
        if line.starts_with([' ', '\t']) {
            if previous_is_license {
                return Err(invalid("installed wheel has a folded license declaration").into());
            }
            continue;
        }
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| invalid("invalid installed wheel metadata header"))?;
        previous_is_license =
            name.eq_ignore_ascii_case("License-Expression") || name.eq_ignore_ascii_case("License");
        if previous_is_license && declaration.replace(value.trim()).is_some() {
            return Err(invalid("installed wheel has repeated license declarations").into());
        }
    }
    if declaration != Some(GENERATED_SOURCE_LICENSE) {
        return Err(
            invalid("installed wheel header license disagrees with the target contract").into(),
        );
    }
    Ok(())
}

fn verify_license_text(package: &Path, source: &Path) -> Result<()> {
    if fs::read(package.join("LICENSE"))? != fs::read(source.join("LICENSE"))? {
        return Err(invalid(format!("license text changed in {}", package.display())).into());
    }
    Ok(())
}

fn package_version<'a>(packages: &'a Value, name: &str) -> Option<&'a str> {
    packages.as_array()?.iter().find_map(|item| {
        (item["name"].as_str() == Some(name))
            .then(|| item["version"].as_str())
            .flatten()
    })
}

#[cfg(test)]
mod python_tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-158-AC-3", "TC-1425")]
    fn consumer_requirements_carry_the_locked_hashes() -> Result<()> {
        let lock =
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../poetry.lock"))?;
        let tracked = hashed_requirements(&lock, &PYDANTIC_PACKAGES)?;
        assert_eq!(tracked.lines().count(), PYDANTIC_PACKAGES.len());
        assert!(tracked.lines().all(|line| line.contains("==")
            && line.contains(" --hash=")
            && line
                .split(" --hash=")
                .skip(1)
                .all(|hash| hash.starts_with("sha256:"))));

        let lock = "# lock\n\n[[package]]\nname = \"a\"\nversion = \"1.0\"\nfiles = [\n    {file = \"a.whl\", hash = \"sha256:01\"},\n    {file = \"a.tar.gz\", hash = \"sha256:02\"},\n]\n\n[metadata]\ncontent-hash = \"lock metadata\"\n";
        assert_eq!(
            hashed_requirements(lock, &["a"])?,
            "a==1.0 --hash=sha256:01 --hash=sha256:02\n"
        );
        assert!(hashed_requirements(
            "\n[[package]]\nname = \"b\"\nversion = \"2.0\"\nfiles = []\n",
            &["b"]
        )
        .is_err());
        assert!(hashed_requirements(lock, &["c"]).is_err());
        Ok(())
    }

    #[test]
    #[trace("FR-024-AC-9", "TC-2493")]
    fn wheel_requires_one_correct_header_declaration() {
        let good =
            format!("Metadata-Version: 2.4\r\nLicense-Expression: {GENERATED_SOURCE_LICENSE}\r\n");
        verify_wheel_license(&format!("{good}\r\nDescription\n")).unwrap();
        assert!(verify_wheel_license(&format!("License: AGPL-3.0-only\n\n{good}")).is_err());
        assert!(verify_wheel_license(&format!("Metadata-Version: 2.4\n\n{good}")).is_err());
        assert!(
            verify_wheel_license(&format!("{good}license: {GENERATED_SOURCE_LICENSE}\n\n"))
                .is_err()
        );
        assert!(verify_wheel_license(&format!("{good} OR MIT\r\n\r\n")).is_err());
    }
}
