//! The compiler checkout this tool was built from, and its locked tools.

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

use super::source::Declared;
use super::{read, refuse, run, write, Check, Compiler, Result};

pub(super) struct Installation {
    /// The checkout, which holds the formatter, `tsc` and the Python producer.
    pub(super) root: PathBuf,
    pub(super) binary: PathBuf,
}

/// The Python environment that the checkout's lock describes.
pub(super) struct Python {
    pub(super) interpreter: PathBuf,
    pub(super) packages: PathBuf,
}

impl Installation {
    /// Find the generator beside this program and the checkout that built both.
    pub(super) fn locate() -> Result<Self> {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let root = source
            .canonicalize()
            .map_err(refuse(Check::Input, source.display()))?;
        let binary = env::current_exe()
            .map_err(refuse(Check::Input, "current program"))?
            .with_file_name(format!("semantic-compiler{}", env::consts::EXE_SUFFIX));
        Ok(Self { root, binary })
    }

    pub(super) fn source(&self) -> Result<Compiler> {
        let (commit, modified) = checkout(&self.root)?;
        Ok(Compiler {
            commit,
            modified,
            sha256: sha256(&read(&self.binary)?),
        })
    }

    /// Generate one target of a lowered module into a new directory.
    pub(super) fn generate(
        &self,
        module: &Declared,
        work: &Path,
        target: &str,
        out: &Path,
    ) -> Result<()> {
        let ir = work.join("ir.json");
        write(&ir, module.declarations.ir.to_string())?;
        run(
            Command::new(&self.binary)
                .args(["generate", "--ir"])
                .arg(&ir)
                .args(["--target", target, "--out-root"])
                .arg(out),
            Check::Generation,
            &format!("generate {target}"),
        )
        .map(drop)
    }

    /// Select the checkout's Rust toolchain for every package below `work`.
    pub(super) fn toolchain(&self, work: &Path) -> Result<()> {
        let file = "rust-toolchain.toml";
        write(&work.join(file), read(&self.root.join(file))?)
    }

    /// The compiler, told to ignore a `tsconfig.json` above its directory.
    pub(super) fn tsc(&self) -> Command {
        let mut command = Command::new("node");
        command
            .arg(self.root.join("node_modules/typescript/bin/tsc"))
            .arg("--ignoreConfig");
        command
    }

    pub(super) fn python(&self) -> Result<Python> {
        let prefix = run(
            Command::new("poetry")
                .args(["env", "info", "--path"])
                .current_dir(&self.root),
            Check::Tool,
            "find the compiler's Python environment",
        )?;
        let prefix = Path::new(prefix.trim());
        Ok(Python {
            interpreter: prefix.join("bin/python"),
            packages: prefix.join("lib/python3.13/site-packages"),
        })
    }
}

/// The Cargo that runs this process, or the one on the path.
pub(super) fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo")))
}

/// The commit of a Git checkout and whether it has changes.
pub(super) fn checkout(root: &Path) -> Result<(String, bool)> {
    let git = |arguments: &[&str]| {
        run(
            Command::new("git").arg("-C").arg(root).args(arguments),
            Check::Source,
            &format!("read the checkout {}", root.display()),
        )
    };
    let commit = git(&["rev-parse", "--verify", "HEAD"])?.trim().to_owned();
    let modified = !git(&["status", "--porcelain"])?.trim().is_empty();
    Ok((commit, modified))
}

pub(super) fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
