//! Compiler staging, installation, version admission, and corpus binding.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ix_trace_rs::implements;
use serde::Serialize;
use serde_json::{json, Value};

use crate::artifacts::{
    channel, extract, invalid, json_file, logged, stage_archive, substitution_refusal, text,
    Result, Runner, Subject,
};
use crate::bundle::{Bundle, Staging};

const FIXTURE: &str = "test/fixtures/compiler/shared/typespec/scalars-and-records";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Compiler {
    pub(super) revision: String,
    pub(super) archive: Subject,
    pub(super) binary: Subject,
    pub(super) source: PathBuf,
    pub(super) root: PathBuf,
    pub(super) compiler_version: String,
    pub(super) workspace_dependencies: PathBuf,
    pub(super) rust_channel: String,
    pub(super) schema_subjects: Vec<Subject>,
    pub(super) build_inputs: Vec<Subject>,
    pub(super) tools: Value,
    /// The bundle that carries `binary`. A baseline runs from its source tree.
    pub(super) bundle: Option<Bundle>,
}

/// How a staged compiler reaches the checks that run it.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Delivery {
    /// The bundle an author receives.
    Bundle,
    /// The archive's own source installation, which every revision supports.
    Source,
}

impl Compiler {
    #[implements("FR-158-AC-1", "FR-158-AC-5", "FR-158-AC-9")]
    pub(super) fn install(
        runner: &Runner,
        checkout: &Path,
        revision: &str,
        root: PathBuf,
        substitute: &Path,
        delivery: Delivery,
    ) -> Result<Self> {
        fs::create_dir(&root)?;
        let archive = stage_archive(checkout, revision, root.join("compiler-source.tar"))?;
        let substituted = root.join("substituted-unpacked");
        let message = substitution_refusal(extract(runner, &archive, substitute, &substituted))?;
        json_file(
            &root.join("source-substitution.json"),
            &json!({"subject": archive, "refusal": message}),
        )?;
        let unpacked = root.join("unpacked");
        extract(runner, &archive, &archive.path, &unpacked)?;
        let source = unpacked.join("source");
        runner.check_isolation(&source)?;
        json_file(
            &root.join("source-isolation.json"),
            &json!({
                "checkoutReadDenied": true, "extractedManifestReadable": true, "archiveSha256": archive.sha256,
            }),
        )?;
        let config = fs::read_to_string(source.join("rust-toolchain.toml"))?;
        let rust_channel = channel(&config)
            .ok_or_else(|| invalid("unresolved source Rust toolchain"))?
            .to_owned();
        let tools = tool_versions(runner, &source, &rust_channel)?;
        let build_inputs = [
            "Cargo.lock",
            "pnpm-lock.yaml",
            "poetry.lock",
            "rust-toolchain.toml",
            "python_backend/profiles.json",
        ]
        .into_iter()
        .map(|path| Subject::new(source.join(path)))
        .collect::<Result<Vec<_>>>()?;
        let schema_root = source.join("schema/semantic");
        let mut schema_dirs = vec![schema_root.join("v1")];
        let current = schema_root.join("v2");
        if current.try_exists()? {
            schema_dirs.push(current);
        }
        let mut schema_subjects = Vec::new();
        for directory in schema_dirs {
            for entry in fs::read_dir(directory)? {
                let path = entry?.path();
                if path.extension().is_some_and(|suffix| suffix == "json") {
                    schema_subjects.push(Subject::new(path)?);
                }
            }
        }
        schema_subjects.sort_by(|left, right| left.path.cmp(&right.path));
        let metadata = root.join("cargo-metadata.json");
        logged(
            runner.cargo(&source, &[], &rust_channel)?.args([
                "metadata",
                "--offline",
                "--locked",
                "--format-version",
                "1",
            ]),
            &metadata,
        )?;
        let workspace: Value = serde_json::from_slice(&fs::read(&metadata)?)?;
        let compiler_version = compiler_version(&workspace)?;
        prepare_frontend(runner, &source, &root)?;
        let (installed, bundle) = match delivery {
            Delivery::Source => (source_install(runner, &source, &root, &rust_channel)?, None),
            Delivery::Bundle => {
                prepare_generators(runner, &source, &root)?;
                let bundle = Staging {
                    runner,
                    source_archive: &archive,
                    source: &source,
                    root: &root,
                    version: &compiler_version,
                    channel: &rust_channel,
                    epoch: &repository_epoch(checkout, revision)?,
                    metadata: &workspace,
                }
                .stage(substitute)?;
                (bundle.root.clone(), Some(bundle))
            }
        };
        let binary = Subject::new(installed.join("bin/semantic-compiler"))?;
        Ok(Self {
            revision: revision.to_owned(),
            archive,
            binary,
            source,
            root,
            compiler_version,
            workspace_dependencies: metadata,
            rust_channel,
            schema_subjects,
            build_inputs,
            tools,
            bundle,
        })
    }

    #[implements("FR-158-AC-1", "FR-158-AC-6")]
    pub(super) fn compile_probe(&self, runner: &Runner, name: &str) -> Result<PathBuf> {
        self.binary.verify(&self.binary.path)?;
        let ir = self.root.join(format!("{name}.json"));
        logged(
            runner
                .command(&self.source, &self.binary.path, &[])?
                .args(["compile", "--package"])
                .arg(self.source.join(FIXTURE))
                .args(["--entrypoint", "types/main.tsp", "--out"])
                .arg(&ir),
            &self.root.join(format!("{name}.log")),
        )?;
        let document: Value = serde_json::from_slice(&fs::read(&ir)?)?;
        if document["contractVersion"] != "2.0.0" {
            return Err(invalid("the installed compiler did not produce IR 2.0.0").into());
        }
        Ok(ir)
    }

    #[implements("FR-158-AC-2")]
    pub(super) fn retired_versions(&self, runner: &Runner, admitted: &Path) -> Result<()> {
        let mut document: Value = serde_json::from_slice(&fs::read(admitted)?)?;
        for version in ["2.0.0", "1.0.0", "1.1.0"] {
            document["contractVersion"] = json!(version);
            let ir = self.root.join(format!("ir-{version}.json"));
            json_file(&ir, &document)?;
            let output = runner
                .command(&self.source, &self.binary.path, &[])?
                .args(["inspect", "--json", "--ir"])
                .arg(&ir)
                .output()?;
            fs::write(
                self.root.join(format!("inspection-{version}.json")),
                &output.stdout,
            )?;
            fs::write(
                self.root.join(format!("inspection-{version}.stderr")),
                &output.stderr,
            )?;
            let report: Value = serde_json::from_slice(&output.stdout)?;
            let diagnostics = report["diagnostics"]
                .as_array()
                .ok_or_else(|| invalid("the installed reader returned no diagnostics array"))?;
            let retired_refusal = diagnostics.iter().any(|row| {
                row["code"] == "agent-ix.semantic-ir.SCHEMA_VIOLATION"
                    && row["pointer"] == "/ir/contractVersion"
            });
            if (version == "2.0.0" && !output.status.success())
                || (version != "2.0.0" && (output.status.code() != Some(1) || !retired_refusal))
            {
                return Err(invalid(format!(
                    "unexpected installed-reader result for IR {version}"
                ))
                .into());
            }
        }
        Ok(())
    }

    #[implements("FR-158-AC-4", "FR-158-CON-3", "FR-171-CON-2", "NFR-040-AC-2")]
    pub(super) fn corpus(&self, runner: &Runner) -> Result<PathBuf> {
        let target = self.root.join("compiler-target");
        logged(
            runner
                .cargo(&self.source, &[], &self.rust_channel)?
                .args([
                    "build",
                    "--offline",
                    "--locked",
                    "-j",
                    "4",
                    "-p",
                    "agent-ix-conformance-adapter",
                ])
                .env("CARGO_TARGET_DIR", &target),
            &self.root.join("build-reader.log"),
        )?;
        let adapter_path = self.root.join("rust-reader");
        fs::copy(
            target.join("debug/agent-ix-conformance-adapter"),
            &adapter_path,
        )?;
        let reader = Subject::new(adapter_path)?;
        // Run with an installed-artifact registry in a disposable extraction. The
        // staged source keeps its tracked registry and provides the locked Node dependencies.
        let replay = tempfile::tempdir_in(&self.source)?;
        let unpacked = replay.path().join("unpacked");
        extract(runner, &self.archive, &self.archive.path, &unpacked)?;
        let replay_source = unpacked.join("source");
        let registry_path = replay_source.join("conformance/adapters/registry.json");
        let mut registry: Value = serde_json::from_slice(&fs::read(&registry_path)?)?;
        let adapters = registry["adapters"]
            .as_array_mut()
            .ok_or_else(|| invalid("the conformance registry has no adapters"))?;
        for adapter in adapters.iter_mut() {
            let (subject, args) = match adapter["id"].as_str() {
                Some("compiler-frontend") => (&self.binary, vec!["conformance"]),
                Some("typescript-backend") => (&self.binary, vec!["conformance-typescript"]),
                Some("rust-backend") => (&reader, Vec::new()),
                _ => {
                    return Err(invalid("unresolved conformance adapter in the release run").into())
                }
            };
            if adapter["status"] != "available" || !adapter["command"].is_array() {
                return Err(invalid(format!(
                    "required corpus adapter {} is unavailable",
                    adapter["id"]
                ))
                .into());
            }
            let mut command = vec![json!(subject.path)];
            command.extend(args.into_iter().map(|argument| json!(argument)));
            adapter["command"] = Value::Array(command);
        }
        json_file(&registry_path, &registry)?;
        let evidence = self.root.join("corpus-bindings.json");
        let registered: Value = serde_json::from_slice(&fs::read(&registry_path)?)?;
        let adapters = registered["adapters"]
            .as_array()
            .ok_or_else(|| invalid("the installed corpus registry lost its adapters"))?;
        let mut bindings = Vec::new();
        for adapter in adapters {
            let id = adapter["id"]
                .as_str()
                .ok_or_else(|| invalid("corpus adapter has no identity"))?;
            let command = adapter["command"]
                .as_array()
                .ok_or_else(|| invalid("corpus adapter has no command"))?;
            let expected = if id == "rust-backend" {
                &reader
            } else {
                &self.binary
            };
            validate_binding(expected, command)?;
            bindings.push(json!({
                "adapter": id, "command": command,
                "executableSha256": expected.sha256,
                "compilerArchiveSha256": self.archive.sha256,
            }));
        }
        json_file(&evidence, &bindings)?;

        let report = self.root.join("differential.json");
        logged(
            runner
                .command(&replay_source, "node", &[])?
                .arg("conformance/runner/differential.mjs"),
            &report,
        )?;
        let summary: Value = serde_json::from_slice(&fs::read(&report)?)?;
        let corpus_manifest: Value =
            serde_json::from_slice(&fs::read(self.source.join("conformance/corpus.json"))?)?;
        complete_corpus(&summary, &corpus_manifest, adapters)?;
        logged(
            runner
                .command(&replay_source, "node", &[])?
                .arg("conformance/runner/schema-sites.mjs"),
            &self.root.join("schema-sites.json"),
        )?;
        Ok(report)
    }
}

fn source_install(
    runner: &Runner,
    source: &Path,
    root: &Path,
    rust_channel: &str,
) -> Result<PathBuf> {
    let install = root.join("installed");
    logged(
        runner
            .cargo(source, &[], rust_channel)?
            .args([
                "install",
                "--offline",
                "--locked",
                "--debug",
                "-j",
                "4",
                "--bin",
                "semantic-compiler",
                "--path",
                "crates/semantic-compiler",
                "--root",
            ])
            .arg(&install)
            .env("CARGO_TARGET_DIR", root.join("compiler-target")),
        &root.join("install.log"),
    )?;
    Ok(install)
}

#[implements("FR-158-AC-1", "FR-158-AC-9")]
fn prepare_frontend(runner: &Runner, source: &Path, root: &Path) -> Result<()> {
    logged(
        runner.command(source, "pnpm", &[])?.args([
            "install",
            "--frozen-lockfile",
            "--ignore-scripts",
            "--registry",
            "https://registry.npmjs.org",
        ]),
        &root.join("pnpm-install.log"),
    )?;
    logged(
        runner
            .command(source, "pnpm", &[])?
            .args(["list", "--depth", "0", "--json"]),
        &root.join("generator-npm-dependencies.json"),
    )
}

#[implements("FR-158-AC-3", "FR-158-AC-9", "NFR-040-AC-3")]
fn prepare_generators(runner: &Runner, source: &Path, root: &Path) -> Result<()> {
    logged(
        runner
            .command(source, "poetry", &[])?
            .args(["env", "use", "python3.13"]),
        &root.join("python-environment.log"),
    )?;
    logged(
        runner.command(source, "poetry", &[])?.args([
            "install",
            "--only",
            "python-backend",
            "--no-root",
            "--no-interaction",
        ]),
        &root.join("python-install.log"),
    )
}

fn compiler_version(workspace: &Value) -> Result<String> {
    let packages = workspace["packages"]
        .as_array()
        .ok_or_else(|| invalid("Cargo metadata omitted the compiler dependency workspace"))?;
    let compiler = packages
        .iter()
        .find(|item| item["name"] == "agent-ix-semantic-compiler")
        .ok_or_else(|| invalid("Cargo metadata omitted the semantic compiler package"))?;
    Ok(compiler["version"]
        .as_str()
        .ok_or_else(|| invalid("the compiler package has no version"))?
        .to_owned())
}

fn tool_versions(runner: &Runner, source: &Path, channel: &str) -> Result<Value> {
    let mut tools = serde_json::Map::new();
    for (name, program, arguments) in [
        ("rustc", "rustup", vec!["run", channel, "rustc", "-vV"]),
        (
            "cargo",
            "rustup",
            vec!["run", channel, "cargo", "--version"],
        ),
        ("git", "git", vec!["--version"]),
        ("gzip", "gzip", vec!["--version"]),
        ("node", "node", vec!["--version"]),
        ("npm", "npm", vec!["--version"]),
        ("pnpm", "pnpm", vec!["--version"]),
        ("poetry", "poetry", vec!["--version"]),
        ("python", "python3.13", vec!["--version"]),
        ("tar", "tar", vec!["--version"]),
    ] {
        let result = runner
            .command(source, program, &[])?
            .args(&arguments)
            .output()?;
        tools.insert(name.into(), json!(text(result, name)?));
    }
    Ok(Value::Object(tools))
}

#[implements("FR-158-AC-4")]
fn validate_binding(expected: &Subject, command: &[Value]) -> Result<()> {
    let operand = command
        .first()
        .and_then(Value::as_str)
        .map(Path::new)
        .ok_or_else(|| invalid("adapter executable is absent"))?;
    if operand != expected.path || operand.canonicalize()? != expected.path {
        return Err(invalid("adapter executable is not the installed candidate route").into());
    }
    expected.verify(operand)
}

#[implements("FR-158-AC-4")]
fn complete_corpus(report: &Value, manifest: &Value, registered: &[Value]) -> Result<()> {
    let cases = manifest["cases"]
        .as_array()
        .ok_or_else(|| invalid("missing corpus cases"))?
        .len();
    let rows = report["adapters"]
        .as_array()
        .ok_or_else(|| invalid("missing corpus adapter results"))?;
    let names = |items: &[Value], key: &str| {
        items
            .iter()
            .map(|row| row[key].as_str().unwrap_or("").to_owned())
            .collect::<std::collections::BTreeSet<_>>()
    };
    if cases == 0
        || report["corpusVersion"] != manifest["corpusVersion"]
        || report["cases"] != cases
        || rows.len() != registered.len()
        || names(rows, "adapter") != names(registered, "id")
        || rows
            .iter()
            .any(|row| row["failed"] != 0 || row["unmet"] != 0 || row["matched"] != cases)
        || report["exitCode"] != 0
    {
        return Err(
            invalid("the registered differential corpus result is incomplete or failed").into(),
        );
    }
    Ok(())
}

pub(super) fn repository_epoch(checkout: &Path, revision: &str) -> Result<String> {
    text(
        Command::new("git")
            .current_dir(checkout)
            .args(["show", "-s", "--format=%ct", revision])
            .output()?,
        "source timestamp",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-158-AC-4", "NFR-040-AC-2", "TC-1423")]
    fn corpus_refuses_a_stand_in_and_an_incomplete_required_adapter() -> Result<()> {
        let scratch = tempfile::tempdir()?;
        let root = scratch.path().canonicalize()?;
        let binary = root.join("compiler");
        let stand_in = root.join("from-checkout");
        for path in [&binary, &stand_in] {
            fs::write(path, b"identical executable contents")?;
        }
        let installed = Subject::new(binary)?;
        validate_binding(&installed, &[json!(installed.path)])?;
        assert!(validate_binding(&installed, &[json!(stand_in)]).is_err());

        let roster = vec![json!({"id": "compiler-frontend"})];
        let manifest = json!({"corpusVersion":"6.0.0","cases":[{}]});
        let mut report = json!({
            "corpusVersion":"6.0.0", "cases":1, "exitCode":0,
            "adapters":[{"adapter":"compiler-frontend","matched":1,"unmet":0,"failed":0}]
        });
        complete_corpus(&report, &manifest, &roster)?;
        report["adapters"][0]["unmet"] = json!(1);
        assert!(complete_corpus(&report, &manifest, &roster).is_err());
        Ok(())
    }
}
