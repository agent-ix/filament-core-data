//! The IT-001 author workflow, run on a staged bundle with the guide's commands.

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;

use agent_ix_semantic_compiler::release_support::AuthorWorkflow;
use agent_ix_semantic_compiler::support::{biome_package, SITE_PACKAGES};
use agent_ix_semantic_schema::{COMMON, OUTPUT_MANIFEST};
use ix_trace_rs::implements;
use serde_json::Value;

use crate::artifacts::{invalid, json_file, logged, read_files, text, Result, Runner};
use crate::bundle::{bundled_biome_path, copy, Bundle, CHECKSUMS};
use crate::compiler::Compiler;
use crate::guide::{Guide, SEMANTIC_CORE_LOCATION};

#[path = "../../embedded_schema.rs"]
mod embedded_schema;

/// Every file or directory that the guide's compile, declaration and generation
/// commands write.
const PRODUCED: [&str; 5] = [
    "readings.ir.json",
    "station.ir.json",
    "sensors-schemas.json",
    "sensors-typespec.json",
    "out",
];
const PACKAGES: [&str; 4] = ["readings", "station", "sensors", "semantic-core"];
const SHELL_FILES: [&str; 2] = ["cat", "mkdir"];
const LANGUAGES: [&str; 4] = ["rust", "typescript", "python", "json-schema"];

/// Run the author workflow and record its outcome for the archive it ran on.
#[implements("FR-158-AC-7", "FR-190-AC-11", "FR-190-AC-17")]
pub(super) fn workflow(
    runner: &Runner,
    checkout: &Path,
    output: &Path,
    compiler: &Compiler,
    bundle: &Bundle,
) -> AuthorWorkflow {
    let outcome =
        Author::new(runner, checkout, output, compiler, bundle).and_then(|author| author.run());
    AuthorWorkflow {
        bundle_sha256: bundle.archive.sha256.clone(),
        failure: outcome.err().map(|error| error.to_string()),
    }
}

/// The programs, network and variables that one guide command gets.
#[derive(Clone, Copy)]
struct Session<'a> {
    tools: &'a Path,
    network: bool,
    variables: &'a [(&'a str, OsString)],
}

impl<'a> Session<'a> {
    fn offline(tools: &'a Path) -> Self {
        Self {
            tools,
            network: false,
            variables: &[],
        }
    }
}

struct Author<'a> {
    runner: &'a Runner,
    compiler: &'a Compiler,
    archive: &'a Path,
    guide: Guide,
    /// The name of the bundle's directory.
    name: String,
    /// The author's writable directory.
    work: PathBuf,
    programs: PathBuf,
    /// Where the npm package of semantic-core is built and served from.
    semantic_core: PathBuf,
    /// The author's home, the compiler checkout and the rehearsal output.
    hidden: [PathBuf; 3],
    log: PathBuf,
}

impl<'a> Author<'a> {
    fn new(
        runner: &'a Runner,
        checkout: &Path,
        output: &Path,
        compiler: &'a Compiler,
        bundle: &'a Bundle,
    ) -> Result<Self> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| invalid("the host has no home directory to hide"))?
            .canonicalize()?;
        let root = output.join("author");
        let author = Self {
            runner,
            compiler,
            archive: &bundle.archive.path,
            guide: Guide::read(&compiler.source)?,
            name: Bundle::name(&compiler.compiler_version),
            work: root.join("work"),
            programs: root.join("programs"),
            semantic_core: output.join("semantic-core"),
            hidden: [home, checkout.to_owned(), output.to_owned()],
            log: output.join("author-workflow.log"),
        };
        fs::create_dir_all(author.work.join("home"))?;
        fs::create_dir(&author.programs)?;
        Ok(author)
    }

    #[implements("FR-190-AC-17")]
    fn run(&self) -> Result<()> {
        let full = self.tools("full", &["node", "python3.13"])?;
        let session = Session::offline(&full);
        let first = self.work.join("first");
        self.obtain(&first)?;
        self.check_biome(&first, &session)?;
        self.guided(&first, &session, "$PWD", "setup")?;
        self.write_packages(&first, &session)?;
        let expected = self.produce(&first, &session, "$PWD")?;
        self.check_documents(&first, &session)?;
        self.consume(&first)?;

        let moved = self.work.join("moved");
        fs::create_dir(&moved)?;
        fs::rename(first.join(&self.name), moved.join(&self.name))?;
        let place = moved.display().to_string();
        if self.produce(&first, &session, &place)? != expected {
            return Err(invalid("the moved bundle gave other outputs").into());
        }
        self.run_hostile(&first, &session, &expected)?;
        self.refuse_invalid_input(&first, &session, &place)?;
        self.require_compile_commands(&first, &session, &place)?;
        self.name_prerequisites(&first, &session)
    }

    /// Assert and run the bundled Biome executable with the source tree hidden.
    #[implements("FR-190-AC-17")]
    fn check_biome(&self, directory: &Path, session: &Session) -> Result<()> {
        let package =
            biome_package().ok_or_else(|| invalid("Biome has no package for this host"))?;
        let executable = bundled_biome_path(
            &directory.join(&self.name).join("support/node_modules"),
            package,
        );
        if !fs::symlink_metadata(&executable)?.file_type().is_file() {
            return Err(invalid(format!(
                "{} is not a regular bundled Biome executable",
                executable.display()
            ))
            .into());
        }
        let command = format!(
            "./{}/support/node_modules/@biomejs/{package}/biome --version",
            self.name
        );
        text(
            self.shell(directory, session, &command)?,
            "standalone bundled Biome executable",
        )?;
        Ok(())
    }

    /// A directory with only the named programs and the basic file commands.
    fn tools(&self, name: &str, programs: &[&str]) -> Result<PathBuf> {
        let directory = self.programs.join(name);
        fs::create_dir(&directory)?;
        for program in SHELL_FILES.iter().chain(programs) {
            symlink(find(program)?, directory.join(program))?;
        }
        Ok(directory)
    }

    /// A guide command without the author's files, network or variables.
    #[implements("FR-190-AC-3")]
    fn shell(&self, directory: &Path, session: &Session, script: &str) -> Result<Output> {
        let mut command = Command::new("bwrap");
        command.args([
            "--ro-bind",
            "/",
            "/",
            "--dev",
            "/dev",
            "--proc",
            "/proc",
            "--tmpfs",
            "/tmp",
        ]);
        for hidden in &self.hidden {
            command.arg("--tmpfs").arg(hidden);
        }
        for entry in fs::read_dir(session.tools)? {
            // A program installed in the hidden home needs its own installation.
            let program = entry?.path().canonicalize()?;
            if program.starts_with(&self.hidden[0]) && !program.starts_with(&self.programs) {
                let installation = program
                    .ancestors()
                    .nth(2)
                    .ok_or_else(|| invalid("a prerequisite has no installation directory"))?;
                command.arg("--ro-bind").arg(installation).arg(installation);
            }
        }
        command.arg("--bind").arg(&self.work).arg(&self.work);
        command
            .arg("--ro-bind")
            .arg(session.tools)
            .arg(session.tools);
        if !session.network {
            command.arg("--unshare-net");
        }
        command
            .arg("--clearenv")
            .args(["--setenv", "HOME"])
            .arg(self.work.join("home"))
            .args(["--setenv", "PATH"])
            .arg(session.tools);
        for (name, value) in session.variables {
            command.args(["--setenv", *name]).arg(value);
        }
        command.arg("--chdir").arg(directory);
        command.args(["--", "/bin/sh", "-eu", "-c", script]);
        let output = command.output()?;
        self.record(script, &output)?;
        Ok(output)
    }

    fn record(&self, script: &str, output: &Output) -> Result<()> {
        let mut log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log)?;
        writeln!(
            log,
            "$ {script}\n{}{}{}\n",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
            output.status
        )?;
        Ok(())
    }

    /// A script with the guide's `PATH` line for a bundle in `place`.
    fn with_bundle(&self, place: &str, script: &str) -> Result<String> {
        let environment = self.guide.block("environment")?;
        if !environment.contains("$PWD") {
            return Err(invalid("the guide's PATH command does not use $PWD").into());
        }
        Ok(format!("{}\n{script}", environment.replace("$PWD", place)))
    }

    /// Run one block of the guide with the bundle in `place`.
    fn guided(
        &self,
        directory: &Path,
        session: &Session,
        place: &str,
        block: &str,
    ) -> Result<String> {
        let script = self.with_bundle(place, &self.guide.block(block)?)?;
        text(
            self.shell(directory, session, &script)?,
            &format!("guide command {block}"),
        )
    }

    /// Download the release and semantic-core, then verify and unpack the bundle.
    #[implements("FR-190-AC-2")]
    fn obtain(&self, directory: &Path) -> Result<()> {
        let release = self
            .archive
            .parent()
            .ok_or_else(|| invalid("the bundle archive has no release directory"))?;
        let download = self.tools("download", &["curl", "sha256sum", "tar", "gzip"])?;
        obtain(
            &self.guide,
            &self.compiler.compiler_version,
            release,
            directory,
            &|directory, script, network| {
                let session = Session {
                    network,
                    ..Session::offline(&download)
                };
                self.shell(directory, &session, script)
            },
        )?;
        self.build_semantic_core()?;
        let base = serve(self.semantic_core.clone())?;
        let session = Session {
            network: true,
            ..Session::offline(&download)
        };
        let script = self
            .guide
            .block("semantic-core")?
            .replace(SEMANTIC_CORE_LOCATION, &base);
        text(
            self.shell(directory, &session, &script)?,
            "guide command semantic-core",
        )?;
        Ok(())
    }

    /// Build the npm package of the candidate's own semantic-core, under the
    /// version the guide states and the file name the npm registry gives it.
    #[implements("FR-190-AC-6")]
    fn build_semantic_core(&self) -> Result<()> {
        let version = self.guide.semantic_core()?;
        fs::create_dir(&self.semantic_core)?;
        logged(
            self.runner
                .cargo(&self.compiler.source, &[], &self.compiler.rust_channel)?
                .args([
                    "run",
                    "--offline",
                    "--locked",
                    "-j",
                    "4",
                    "-p",
                    "agent-ix-semantic-schema",
                    "--features",
                    "release-tools",
                    "--bin",
                    "semantic-core-release",
                    "--",
                    version.as_str(),
                ])
                .arg(&self.semantic_core),
            &self.log.with_file_name("semantic-core.log"),
        )?;
        let packed = format!("agent-ix-semantic-core-{version}.tgz");
        let published = format!("semantic-core-{version}.tgz");
        fs::rename(
            self.semantic_core.join(packed),
            self.semantic_core.join(published),
        )?;
        Ok(())
    }

    /// Unpack the downloaded archive in a second directory, with semantic-core.
    fn unpack_again(&self, first: &Path, directory: &Path) -> Result<()> {
        fs::create_dir(directory)?;
        let archive = format!("{}.tar.gz", self.name);
        for file in [archive.as_str(), CHECKSUMS] {
            fs::copy(first.join(file), directory.join(file))?;
        }
        copy(
            &first.join("semantic-core"),
            &directory.join("semantic-core"),
            &|_| true,
        )?;
        let tools = self.programs.join("download");
        text(
            self.shell(
                directory,
                &Session::offline(&tools),
                &self.guide.block("verify")?,
            )?,
            "guide command verify",
        )?;
        Ok(())
    }

    fn write_packages(&self, directory: &Path, session: &Session) -> Result<()> {
        for block in ["typespec-package", "module", "spec-bundle"] {
            self.guided(directory, session, "$PWD", block)?;
        }
        Ok(())
    }

    /// Run the guide's compile, inspect, declaration and generation commands and
    /// return every file they write, with the inspection text.
    #[implements("FR-190-AC-3", "FR-190-AC-5", "FR-190-AC-6", "FR-190-AC-7")]
    fn produce(
        &self,
        directory: &Path,
        session: &Session,
        place: &str,
    ) -> Result<BTreeMap<PathBuf, Vec<u8>>> {
        for path in PRODUCED.map(|name| directory.join(name)) {
            if path.is_dir() {
                fs::remove_dir_all(path)?;
            } else if path.exists() {
                fs::remove_file(path)?;
            }
        }
        self.guided(directory, session, place, "compile")?;
        let inspection = self.guided(directory, session, place, "inspect")?;
        let admitted = inspection
            .lines()
            .filter(|line| line.split_whitespace().eq(["contract", "2.0.0"]))
            .count();
        if admitted != 2 {
            return Err(invalid("inspect did not admit two IR 2.0.0 documents").into());
        }
        self.guided(directory, session, place, "declarations")?;
        self.guided(directory, session, place, "generate")?;
        let mut files = BTreeMap::from([(PathBuf::from("inspection"), inspection.into_bytes())]);
        for name in PRODUCED {
            read_files(directory, Path::new(name), &mut files)?;
        }
        Ok(files)
    }

    /// Require the author's type and field in each IR, and the declared type of
    /// the module in both declaration documents.
    #[implements("FR-190-AC-5", "FR-190-AC-6")]
    fn check_documents(&self, directory: &Path, session: &Session) -> Result<()> {
        for name in ["readings.ir.json", "station.ir.json"] {
            let ir: Value = serde_json::from_slice(&fs::read(directory.join(name))?)?;
            let declared = named_type(&ir, "Reading").is_some_and(|reading| {
                reading["fields"].as_array().is_some_and(|fields| {
                    fields
                        .iter()
                        .any(|field| field["name"] == "sensor" && field["presence"] == "required")
                })
            });
            if ir["contractVersion"] != "2.0.0" || !declared {
                return Err(invalid(format!("{name} lacks the author's declarations")).into());
            }
        }
        for name in ["sensors-schemas.json", "sensors-typespec.json"] {
            let result: Value = serde_json::from_slice(&fs::read(directory.join(name))?)?;
            let mapped = result["bindings"]["object_types"]["reading"]
                .as_str()
                .is_some_and(|target| named_type(&result["ir"], target).is_some());
            if !mapped {
                return Err(invalid(format!("{name} does not map the author's type")).into());
            }
            json_file(&directory.join("declarations.ir.json"), &result["ir"])?;
            let inspect = "semantic-compiler inspect --ir declarations.ir.json";
            text(
                self.shell(directory, session, &self.with_bundle("$PWD", inspect)?)?,
                &format!("inspect the IR of {name}"),
            )?;
        }
        Ok(())
    }

    /// Accept a valid value and refuse an invalid one in eight consumers. They run
    /// in the source stage's environment, which has their locked dependencies.
    #[implements("FR-190-AC-7")]
    fn consume(&self, directory: &Path) -> Result<()> {
        let source = &self.compiler.source;
        symlink(source.join("node_modules"), directory.join("node_modules"))?;
        let cargo = text(
            self.runner
                .command(source, "rustup", &[])?
                .args([
                    "which",
                    "cargo",
                    "--toolchain",
                    self.compiler.rust_channel.as_str(),
                ])
                .output()?,
            "consumer Rust toolchain",
        )?;
        let toolchain = Path::new(&cargo)
            .parent()
            .ok_or_else(|| invalid("the consumer Rust toolchain has no directory"))?;
        let path = env::join_paths(
            [
                toolchain.to_owned(),
                source.join("node_modules/.bin"),
                source.join(".venv/bin"),
            ]
            .into_iter()
            .chain(env::split_paths(&env::var_os("PATH").unwrap_or_default())),
        )?;
        let run = |script: &str| -> Result<Output> {
            let output = self
                .runner
                .command(directory, "sh", &[])?
                .args(["-eu", "-c", script])
                .env("PATH", &path)
                .env("CARGO_NET_OFFLINE", "true")
                .output()?;
            self.record(script, &output)?;
            Ok(output)
        };
        text(run(&self.guide.block("values")?)?, "guide command values")?;
        for language in LANGUAGES {
            let consumer = format!("{language}-consumer");
            text(run(&self.guide.block(&consumer)?)?, &consumer)?;
            let command = self.guide.block(&format!("{language}-run"))?;
            for model in ["readings", "station"] {
                for (value, status, word) in [
                    ("valid.json", 0, "accepted"),
                    ("invalid.json", 1, "refused"),
                ] {
                    let output = run(&format!("model={model}\nvalue={value}\n{command}"))?;
                    if output.status.code() != Some(status) || !said(&output, word) {
                        return Err(invalid(format!(
                            "the {language} consumer of {model} did not answer {word} for {value}"
                        ))
                        .into());
                    }
                }
            }
        }
        Ok(())
    }

    /// Repeat the workflow in an environment that breaks an unprotected run.
    #[implements("FR-190-AC-4")]
    fn run_hostile(
        &self,
        first: &Path,
        session: &Session,
        expected: &BTreeMap<PathBuf, Vec<u8>>,
    ) -> Result<()> {
        let directory = self.work.join("hostile");
        self.unpack_again(first, &directory)?;
        text(
            self.shell(
                &directory,
                session,
                "python3.13 -I -m venv --without-pip unrelated",
            )?,
            "unrelated Python environment",
        )?;
        let modules = directory.join("modules");
        fs::create_dir(&modules)?;
        for name in ["json.py", "pydantic.py", "datamodel_code_generator.py"] {
            fs::write(modules.join(name), "raise SystemExit('unrelated module')\n")?;
        }
        let unrelated = directory.join("unrelated");
        let variables = [
            (
                "PATH",
                env::join_paths([unrelated.join("bin"), session.tools.to_owned()])?,
            ),
            ("VIRTUAL_ENV", unrelated.into_os_string()),
            ("PYTHONPATH", modules.clone().into_os_string()),
            ("PYTHONHOME", OsString::from("/nonexistent")),
            ("NODE_PATH", modules.into_os_string()),
            ("NODE_OPTIONS", OsString::from("--require=/nonexistent.js")),
            ("BIOME_BINARY", OsString::from("/nonexistent/biome")),
        ];
        let hostile = Session {
            variables: &variables,
            ..*session
        };
        for unprotected in ["node --eval 0", "python3.13 -c 'import json'"] {
            if self
                .shell(&directory, &hostile, unprotected)?
                .status
                .success()
            {
                return Err(invalid(format!(
                    "the hostile environment does not break {unprotected}"
                ))
                .into());
            }
        }
        self.guided(&directory, &hostile, "$PWD", "setup")?;
        self.write_packages(&directory, &hostile)?;
        if self.produce(&directory, &hostile, "$PWD")? != *expected {
            return Err(invalid("the hostile environment changed the outputs").into());
        }
        Ok(())
    }

    /// Copy the author's packages into a new directory.
    fn case(&self, first: &Path, name: &str) -> Result<PathBuf> {
        let directory = self.work.join(name);
        fs::create_dir(&directory)?;
        for package in PACKAGES {
            copy(&first.join(package), &directory.join(package), &|_| true)?;
        }
        Ok(directory)
    }

    #[implements("FR-190-AC-8")]
    fn refuse_invalid_input(&self, first: &Path, session: &Session, place: &str) -> Result<()> {
        for (index, case) in INVALID_INPUTS.iter().enumerate() {
            let directory = self.case(first, &format!("invalid-{index}"))?;
            let file = directory.join(case.file);
            let source = fs::read_to_string(&file)?;
            let edited = (case.edit)(&source);
            if edited == source {
                return Err(invalid(format!("the guide has no text for {}", case.name)).into());
            }
            fs::write(file, edited)?;
            let output = directory.join(case.output);
            fs::write(&output, "existing output")?;
            let command = self.guide.line("compile", case.output)?;
            let result = self.shell(&directory, session, &self.with_bundle(place, &command)?)?;
            if result.status.code() != Some(case.status)
                || !case.diagnostics.iter().all(|text| said(&result, text))
                || fs::read(&output)? != b"existing output"
            {
                return Err(invalid(format!("{} had another result", case.name)).into());
            }
        }
        Ok(())
    }

    /// Require the workflow to depend on each of the guide's compile commands.
    #[implements("FR-190-AC-11")]
    fn require_compile_commands(&self, first: &Path, session: &Session, place: &str) -> Result<()> {
        let compile = self.guide.block("compile")?;
        let inspect = self.guide.block("inspect")?;
        for (index, removed) in compile.lines().enumerate() {
            let directory = self.case(first, &format!("removed-{index}"))?;
            let shorter = compile.replace(removed, "");
            let script = self.with_bundle(place, &format!("{shorter}\n{inspect}"))?;
            if self.shell(&directory, session, &script)?.status.success() {
                return Err(invalid(format!("the workflow passed without {removed}")).into());
            }
        }
        Ok(())
    }

    /// Run each command of the FR-190-AC-9 table without its prerequisite.
    #[implements("FR-190-AC-9")]
    fn name_prerequisites(&self, first: &Path, session: &Session) -> Result<()> {
        let bare = self.work.join("bare");
        self.unpack_again(first, &bare)?;
        let place = bare.display().to_string();
        let python = self.tools("python", &["python3.13"])?;
        let node = self.tools("node", &["node"])?;
        let neither = self.tools("neither", &[])?;
        let other_node = self.tools("other-node", &["python3.13"])?;
        let stand_in = other_node.join("node");
        fs::write(&stand_in, "#!/bin/sh\necho v22.22.1\n")?;
        fs::set_permissions(&stand_in, fs::Permissions::from_mode(0o755))?;

        let typespec = self.guide.line("compile", "readings.ir.json")?;
        let declarations = self.guide.line("declarations", "--typespec")?;
        let generate = |target: &str| -> Result<String> {
            let command = self.guide.line("generate", &format!("--target {target}"))?;
            Ok(format!("model=readings\n{command}"))
        };
        let setup = self.guide.block("setup")?;
        let python_target = generate("python-pydantic-v2")?;
        let needs_setup = ["CPython 3.13", "python3.13 -I -m venv --without-pip"];
        let interpreter = Path::new("python/bin/python3.13");
        let generator = Path::new("python")
            .join(SITE_PACKAGES)
            .join("datamodel_code_generator");
        let biome = Path::new("support/node_modules/@biomejs")
            .join(biome_package().unwrap_or_default())
            .join("biome");
        let typescript = generate("typescript")?;
        let check = |name: &str,
                     tools: &Path,
                     missing: Option<&Path>,
                     command: &str,
                     status: i32,
                     named: &[&str]| {
            self.missing_prerequisite(
                first,
                &bare,
                &Session::offline(tools),
                &Case {
                    name,
                    missing,
                    command,
                    status,
                    named,
                },
            )
        };

        check(
            "setup-not-run",
            session.tools,
            None,
            &python_target,
            1,
            &needs_setup,
        )?;
        check(
            "setup-without-python",
            &node,
            None,
            &setup,
            127,
            &["python3.13"],
        )?;
        self.guided(&bare, session, "$PWD", "setup")?;
        check(
            "other-python",
            session.tools,
            Some(interpreter),
            &python_target,
            1,
            &needs_setup,
        )?;
        check(
            "python-removed",
            &node,
            None,
            &python_target,
            1,
            &needs_setup,
        )?;
        check(
            "generator-missing",
            session.tools,
            Some(&generator),
            &python_target,
            1,
            &["datamodel-code-generator"],
        )?;
        check(
            "package-missing",
            session.tools,
            Some(&Path::new("python").join(SITE_PACKAGES).join("pydantic")),
            &python_target,
            1,
            &["No module named 'pydantic'"],
        )?;
        check("no-node", &python, None, &typespec, 1, &["Node.js 26"])?;
        check(
            "no-node-declarations",
            &python,
            None,
            &declarations,
            1,
            &["Node.js 26"],
        )?;
        check(
            "other-node",
            &other_node,
            None,
            &typespec,
            1,
            &["Node.js 26", "v22.22.1"],
        )?;
        check(
            "typespec-missing",
            session.tools,
            Some(Path::new("support/node_modules/@typespec/compiler")),
            &typespec,
            1,
            &["@typespec/compiler"],
        )?;
        check(
            "biome-missing",
            session.tools,
            Some(&biome),
            &typescript,
            1,
            &["Biome"],
        )?;

        self.refuse_other_semantic_core(first, session, &place, &declarations)?;

        let directory = self.case(first, "neither")?;
        let script = [
            self.guide.line("compile", "station.ir.json")?,
            self.guide.line("inspect", "station.ir.json")?,
            generate("rust")?.replace("readings", "station"),
            generate("json-schema")?.replace("readings", "station"),
        ]
        .join("\n");
        text(
            self.shell(
                &directory,
                &Session::offline(&neither),
                &self.with_bundle(&place, &script)?,
            )?,
            "spec bundle commands without Node.js and Python",
        )?;
        Ok(())
    }

    /// Give the declaration command a semantic-core for another TypeSpec version.
    #[implements("FR-190-AC-9")]
    fn refuse_other_semantic_core(
        &self,
        first: &Path,
        session: &Session,
        place: &str,
        declarations: &str,
    ) -> Result<()> {
        const OTHER: &str = "0.0.1";
        let directory = self.case(first, "other-semantic-core")?;
        let path = directory.join("semantic-core/package.json");
        let mut package: Value = serde_json::from_slice(&fs::read(&path)?)?;
        let version = self.guide.semantic_core()?;
        let needed = &mut package["peerDependencies"]["@typespec/compiler"];
        let carried = needed
            .as_str()
            .ok_or_else(|| invalid("semantic-core names no TypeSpec version"))?
            .to_owned();
        *needed = OTHER.into();
        json_file(&path, &package)?;
        let command = declarations.split(" > ").next().unwrap_or_default();
        let result = self.shell(&directory, session, &self.with_bundle(place, command)?)?;
        if result.status.code() != Some(1)
            || !result.stdout.is_empty()
            || ![version.as_str(), OTHER, carried.as_str()]
                .iter()
                .all(|text| said(&result, text))
        {
            return Err(invalid(format!(
                "a semantic-core for another TypeSpec version had another result: {}",
                result.status
            ))
            .into());
        }
        Ok(())
    }

    /// Run one command with something missing. It must fail with the status and
    /// message, and leave no new file.
    #[implements("FR-190-AC-9")]
    fn missing_prerequisite(
        &self,
        first: &Path,
        bare: &Path,
        session: &Session,
        case: &Case,
    ) -> Result<()> {
        let directory = self.case(first, case.name)?;
        fs::copy(
            first.join("readings.ir.json"),
            directory.join("input.ir.json"),
        )?;
        // The compile command writes the name that the generate command reads.
        let command = if case.command.contains(" generate ") {
            case.command.replace("$model.ir.json", "input.ir.json")
        } else {
            case.command.to_owned()
        };
        // A shell redirection would create its file before the command starts.
        let command = command.split(" > ").next().unwrap_or_default();
        let mut before = BTreeMap::new();
        read_files(&directory, Path::new(""), &mut before)?;
        let hidden = self.work.join("missing");
        let absent = case.missing.map(|path| bare.join(&self.name).join(path));
        if let Some(path) = &absent {
            fs::rename(path, &hidden)?;
        }
        let place = bare.display().to_string();
        let result = self
            .with_bundle(&place, command)
            .and_then(|script| self.shell(&directory, session, &script));
        if let Some(path) = &absent {
            fs::rename(&hidden, path)?;
        }
        let result = result?;
        let mut files = BTreeMap::new();
        read_files(&directory, Path::new(""), &mut files)?;
        // Generation may report the refusal in its requested diagnostic manifest.
        if let Some(path) = command
            .split_once(" --manifest \"")
            .and_then(|(_, value)| value.split_once('"'))
            .map(|(path, _)| PathBuf::from(path.replace("$model", "readings")))
        {
            if let Some(bytes) = files.remove(&path) {
                let manifest: Value = serde_json::from_slice(&bytes)?;
                let validator =
                    embedded_schema::validator(OUTPUT_MANIFEST, &[COMMON]).map_err(invalid)?;
                validator
                    .validate(&manifest)
                    .map_err(|error| invalid(format!("{}: {error}", path.display())))?;
                if manifest["state"] != "invalid"
                    || !manifest["diagnostics"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .any(|diagnostic| diagnostic["blocking"] == true)
                {
                    return Err(invalid(format!(
                        "prerequisite case {} wrote an unexpected manifest",
                        case.name
                    ))
                    .into());
                }
            }
        }
        if result.status.code() != Some(case.status)
            || !case.named.iter().all(|text| said(&result, text))
            || !result.stdout.is_empty()
            || files != before
        {
            return Err(invalid(format!(
                "prerequisite case {} had another result: {}",
                case.name, result.status
            ))
            .into());
        }
        Ok(())
    }
}

/// One row of the FR-190-AC-9 table.
struct Case<'a> {
    name: &'a str,
    /// A bundle path to take away for this run.
    missing: Option<&'a Path>,
    command: &'a str,
    status: i32,
    named: &'a [&'a str],
}

/// One row of the FR-190-AC-8 table.
struct Invalid {
    name: &'static str,
    file: &'static str,
    edit: fn(&str) -> String,
    output: &'static str,
    status: i32,
    diagnostics: &'static [&'static str],
}

const INVALID_INPUTS: [Invalid; 4] = [
    Invalid {
        name: "an undeclared TypeSpec field type",
        file: "readings/types/main.tsp",
        edit: |text| text.replace("sensor: SensorCode;", "sensor: Missing;"),
        output: "readings.ir.json",
        status: 1,
        diagnostics: &["agent-ix.compiler.TYPESPEC_COMPILE_ERROR types/main.tsp:10:"],
    },
    Invalid {
        name: "an undeclared document field type",
        file: "station/spec/functional/FR-001-reading.md",
        edit: |text| text.replace("| sensor | String |", "| sensor | Missing |"),
        output: "station.ir.json",
        status: 1,
        diagnostics: &["agent-ix.extraction-frontend.UNRESOLVED_TYPE_TOKEN"],
    },
    Invalid {
        name: "a module without a semantic block",
        file: "sensors/manifest.yaml",
        edit: without_semantic_block,
        output: "station.ir.json",
        status: 2,
        diagnostics: &[
            "agent-ix.extraction-frontend.MODULE_WITHOUT_SEMANTIC_BLOCK",
            "module sensors",
        ],
    },
    Invalid {
        name: "a refused semantic block",
        file: "sensors/manifest.yaml",
        edit: |text| text.replace("contract_version: 1.0.0", "contract_version: 9.0.0"),
        output: "station.ir.json",
        status: 2,
        diagnostics: &[
            "agent-ix.extraction-frontend.MODULE_REFUSED",
            "sensors/manifest.yaml:1:1",
        ],
    },
];

/// Drop the `semantic` block, and the object types whose schemas need it.
fn without_semantic_block(manifest: &str) -> String {
    let mut kept = String::new();
    let mut dropping = false;
    for line in manifest.lines() {
        if !line.starts_with([' ', '-']) {
            dropping = ["semantic:", "object_types:"].contains(&line);
        }
        if !dropping {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept + "object_types: []\n"
}

/// Runs a script in a directory, with or without a network.
type Shell<'a> = &'a dyn Fn(&Path, &str, bool) -> Result<Output>;

/// Follow the guide's download and verification for the release directory, and
/// require both to refuse a missing and an altered bundle.
#[implements("FR-190-AC-2")]
fn obtain(
    guide: &Guide,
    version: &str,
    release: &Path,
    directory: &Path,
    shell: Shell,
) -> Result<()> {
    let name = Bundle::name(version);
    let archive = format!("{name}.tar.gz");
    let download = guide.block("download")?;
    let location = format!(
        "https://github.com/agent-ix/filament-core-data/releases/download/semantic-compiler-v{version}"
    );
    if !download.contains(&format!("{location}/{archive}")) {
        return Err(invalid("the guide does not download the bundle from its release").into());
    }

    let sibling = |suffix: &str| directory.with_extension(suffix);
    let incomplete = sibling("incomplete");
    let refused = sibling("refused");
    let altered = sibling("altered");
    for path in [directory, incomplete.as_path(), &refused, &altered] {
        fs::create_dir(path)?;
    }
    fs::copy(release.join(CHECKSUMS), incomplete.join(CHECKSUMS))?;
    let base = serve(incomplete)?;
    let missing = shell(&refused, &download.replace(&location, &base), true)?;
    if missing.status.success() || refused.join(&archive).exists() {
        return Err(invalid("the guide's download passed without the bundle").into());
    }

    let base = serve(release.to_owned())?;
    text(
        shell(directory, &download.replace(&location, &base), true)?,
        "guide command download",
    )?;
    for file in [archive.as_str(), CHECKSUMS] {
        if fs::read(directory.join(file))? != fs::read(release.join(file))? {
            return Err(invalid(format!("the download changed {file}")).into());
        }
    }

    let verify = guide.block("verify")?;
    fs::copy(directory.join(CHECKSUMS), altered.join(CHECKSUMS))?;
    let mut bytes = fs::read(directory.join(&archive))?;
    let middle = bytes.len() / 2;
    if let Some(byte) = bytes.get_mut(middle) {
        *byte ^= 1;
    }
    fs::write(altered.join(&archive), bytes)?;
    let stopped = shell(&altered, &verify, false)?;
    if stopped.status.success() || fs::read_dir(&altered)?.count() != 2 {
        return Err(invalid("the guide's verification accepted an altered bundle").into());
    }
    text(shell(directory, &verify, false)?, "guide command verify")?;
    if !directory.join(name).is_dir() {
        return Err(invalid("the guide's verification extracted no bundle").into());
    }
    Ok(())
}

/// Serve the files of one directory on a local address until the process ends.
/// A request that carries credentials is refused.
fn serve(directory: PathBuf) -> Result<String> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let address = listener.local_addr()?;
    thread::spawn(move || {
        for connection in listener.incoming().flatten() {
            if let Err(error) = answer(&directory, connection) {
                eprintln!("local release server: {error}");
            }
        }
    });
    Ok(format!("http://{address}"))
}

fn answer(directory: &Path, mut connection: TcpStream) -> std::io::Result<()> {
    let mut lines = BufReader::new(connection.try_clone()?).lines();
    let request = lines.next().transpose()?.unwrap_or_default();
    let mut credentials = false;
    for line in lines {
        let line = line?.to_ascii_lowercase();
        if line.is_empty() {
            break;
        }
        credentials |= ["authorization:", "cookie:"]
            .iter()
            .any(|header| line.starts_with(header));
    }
    let name = request
        .strip_prefix("GET /")
        .and_then(|rest| rest.split(' ').next())
        .filter(|name| !name.contains('/'));
    let body = name.and_then(|name| fs::read(directory.join(name)).ok());
    let (status, body) = match body {
        _ if credentials => ("403 Forbidden", Vec::new()),
        Some(body) => ("200 OK", body),
        None => ("404 Not Found", Vec::new()),
    };
    write!(
        connection,
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    connection.write_all(&body)
}

/// The path of a program on the host. A link that keeps the program's name is
/// resolved, because its own directory can be hidden from the author.
fn find(program: &str) -> Result<PathBuf> {
    let found = env::split_paths(&env::var_os("PATH").unwrap_or_default())
        .map(|directory| directory.join(program))
        .find(|path| path.is_file())
        .ok_or_else(|| invalid(format!("the author workflow needs {program} on PATH")))?;
    let resolved = found.canonicalize()?;
    Ok(if resolved.file_name() == found.file_name() {
        resolved
    } else {
        found
    })
}

fn named_type<'a>(ir: &'a Value, name: &str) -> Option<&'a Value> {
    ir["types"]
        .as_array()?
        .iter()
        .find(|item| item["displayName"] == name)
}

fn said(output: &Output, text: &str) -> bool {
    [&output.stdout, &output.stderr]
        .iter()
        .any(|bytes| String::from_utf8_lossy(bytes).contains(text))
}

#[cfg(test)]
mod tests {
    use ix_trace_rs::trace;

    use super::*;
    use crate::artifacts::sha256;
    use crate::guide::tests::tracked;

    const VERSION: &str = env!("CARGO_PKG_VERSION");

    fn plain_shell(directory: &Path, script: &str, _network: bool) -> Result<Output> {
        Ok(Command::new("/bin/sh")
            .args(["-eu", "-c", script])
            .current_dir(directory)
            .env("HOME", directory)
            .output()?)
    }

    fn release(root: &Path) -> Result<PathBuf> {
        let name = Bundle::name(VERSION);
        let release = root.join("release");
        fs::create_dir_all(root.join(&name))?;
        fs::create_dir(&release)?;
        fs::write(root.join(&name).join("LICENSE"), "terms".repeat(1000))?;
        let archive = release.join(format!("{name}.tar.gz"));
        text(
            Command::new("tar")
                .current_dir(root)
                .arg("-czf")
                .arg(&archive)
                .arg(&name)
                .output()?,
            "fixture bundle",
        )?;
        fs::write(
            release.join(CHECKSUMS),
            format!(
                "{}  semantic-compiler-{VERSION}-source.tar\n{}  {name}.tar.gz\n",
                "0".repeat(64),
                sha256(&archive)?
            ),
        )?;
        Ok(release)
    }

    #[test]
    #[trace("FR-190-AC-2", "TC-2591")]
    fn the_guide_downloads_and_verifies_the_release_directory() -> Result<()> {
        let root = tempfile::tempdir()?;
        let release = release(root.path())?;
        let guide = tracked();
        obtain(
            &guide,
            VERSION,
            &release,
            &root.path().join("ws"),
            &plain_shell,
        )?;

        fs::write(release.join(CHECKSUMS), "")?;
        let refusal = obtain(
            &guide,
            VERSION,
            &release,
            &root.path().join("no"),
            &plain_shell,
        )
        .unwrap_err()
        .to_string();
        assert!(refusal.contains("guide command verify"), "{refusal}");
        Ok(())
    }

    #[test]
    #[trace("FR-190-AC-2", "TC-2591")]
    fn the_release_server_refuses_credentials() -> Result<()> {
        let root = tempfile::tempdir()?;
        fs::write(root.path().join("file"), "content")?;
        let base = serve(root.path().to_owned())?;
        let request = |arguments: &[&str]| {
            Command::new("curl")
                .args(["--fail", "--silent", "--noproxy", "*"])
                .args(arguments)
                .arg(format!("{base}/file"))
                .output()
        };
        assert_eq!(request(&[])?.stdout, b"content");
        assert!(!request(&["--user", "name:word"])?.status.success());
        Ok(())
    }

    #[test]
    #[trace("FR-190-AC-8", "FR-190-AC-9", "TC-2597", "TC-2598")]
    fn the_guide_has_every_command_and_text_that_a_case_uses() -> Result<()> {
        let guide = tracked();
        let packages = ["typespec-package", "module", "spec-bundle"]
            .iter()
            .map(|block| guide.block(block))
            .collect::<Result<String>>()?;
        for case in &INVALID_INPUTS {
            assert!(packages.contains(case.file), "{}", case.file);
            assert_ne!((case.edit)(&packages), packages, "{}", case.name);
            guide.line("compile", case.output)?;
        }
        for target in ["rust", "typescript", "python-pydantic-v2", "json-schema"] {
            guide.line("generate", &format!("--target {target}"))?;
        }
        guide.line("declarations", "--typespec")?;
        guide.line("inspect", "station.ir.json")?;
        let version = guide.semantic_core()?;
        let package = format!("{SEMANTIC_CORE_LOCATION}/semantic-core-{version}.tgz");
        assert!(guide.block("semantic-core")?.contains(&package));
        guide.block("values")?;
        for language in LANGUAGES {
            guide.block(&format!("{language}-consumer"))?;
            guide.block(&format!("{language}-run"))?;
        }
        assert_eq!(guide.block("compile")?.lines().count(), 2);
        Ok(())
    }

    #[test]
    #[trace("FR-190-AC-8", "TC-2597")]
    fn the_semantic_block_and_its_object_types_are_dropped() {
        let manifest = "name: a\nsemantic:\n  package: b\ngrammars: []\nobject_types:\n- name: c\n  roles: []\n";
        assert_eq!(
            without_semantic_block(manifest),
            "name: a\ngrammars: []\nobject_types: []\n"
        );
    }
}
