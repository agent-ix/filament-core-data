//! Staged archive subjects and commands restricted to the release workspace.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use ix_trace_rs::implements;
use serde::Serialize;
use sha2::{Digest, Sha256};

/// Where every bundle build sees its source and target directories, so that no
/// stage's own directory changes the executables.
pub(super) const BUILD_ROOT: &str = "/srv";

pub(super) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(super) fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

pub(super) fn text(result: Output, context: &str) -> Result<String> {
    if !result.status.success() {
        return Err(invalid(format!(
            "{context}: {}: {}",
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        ))
        .into());
    }
    Ok(String::from_utf8(result.stdout)?.trim().to_owned())
}

pub(super) fn json_file(path: &Path, value: &impl Serialize) -> Result<()> {
    let mut bytes = serde_json::to_vec_pretty(value)?;
    bytes.push(b'\n');
    fs::write(path, bytes)?;
    Ok(())
}

/// Read a file, or every file below a directory, by its path from `root`.
pub(super) fn read_files(
    root: &Path,
    path: &Path,
    files: &mut BTreeMap<PathBuf, Vec<u8>>,
) -> Result<()> {
    let full = root.join(path);
    if full.is_dir() {
        for entry in fs::read_dir(full)? {
            read_files(root, &path.join(entry?.file_name()), files)?;
        }
    } else {
        files.insert(path.to_owned(), fs::read(full)?);
    }
    Ok(())
}

pub(super) fn sha256(path: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    let mut file = File::open(path)?;
    let mut buffer = [0_u8; 8192];
    loop {
        let length = file.read(&mut buffer)?;
        if length == 0 {
            return Ok(format!("{:x}", hash.finalize()));
        }
        hash.update(&buffer[..length]);
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Subject {
    pub(super) path: PathBuf,
    pub(super) sha256: String,
}

#[derive(Debug)]
pub(super) struct DigestMismatch {
    input: PathBuf,
    expected: String,
    actual: String,
}

impl std::fmt::Display for DigestMismatch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "SHA-256 mismatch for {}: expected {}, got {}",
            self.input.display(),
            self.expected,
            self.actual
        )
    }
}

impl std::error::Error for DigestMismatch {}

pub(super) fn substitution_refusal<T>(result: Result<T>) -> Result<String> {
    match result {
        Err(error) if error.is::<DigestMismatch>() => Ok(error.to_string()),
        Err(error) => Err(error),
        Ok(_) => Err(invalid("substituted archive passed a use boundary").into()),
    }
}

impl Subject {
    pub(super) fn new(path: PathBuf) -> Result<Self> {
        let sha256 = sha256(&path)?;
        Ok(Self { path, sha256 })
    }

    #[implements("FR-158-AC-5", "NFR-040-AC-1")]
    pub(super) fn verify(&self, input: &Path) -> Result<()> {
        let actual = sha256(input)?;
        if self.sha256 != actual {
            return Err(DigestMismatch {
                input: input.to_owned(),
                expected: self.sha256.clone(),
                actual,
            }
            .into());
        }
        Ok(())
    }
}

#[derive(Clone)]
pub(super) struct Runner {
    source_checkout: PathBuf,
    state: PathBuf,
    target: PathBuf,
}

impl Runner {
    pub(super) fn new(source_checkout: PathBuf, state: PathBuf) -> Result<Self> {
        fs::create_dir(&state)?;
        let target = state.join("cargo-target");
        Ok(Self {
            source_checkout,
            state,
            target,
        })
    }

    pub(super) fn command(
        &self,
        directory: &Path,
        program: impl AsRef<OsStr>,
        hidden: &[&Path],
    ) -> Result<Command> {
        self.restricted_command(directory, program.as_ref(), hidden, false)
    }

    fn restricted_command(
        &self,
        directory: &Path,
        program: &OsStr,
        hidden: &[&Path],
        offline: bool,
    ) -> Result<Command> {
        let mut hidden = hidden.to_vec();
        hidden.push(&self.source_checkout);
        let mut command = isolation_command(program, &hidden, offline, &[])?;
        command.current_dir(directory);
        self.set_environment(&mut command);
        Ok(command)
    }

    fn set_environment(&self, command: &mut Command) {
        command
            .env("CARGO_TARGET_DIR", &self.target)
            .env("CARGO_BUILD_JOBS", "4")
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("RUST_TEST_THREADS", "4")
            .env("POETRY_CACHE_DIR", self.state.join("poetry-cache"))
            .env("POETRY_CONFIG_DIR", self.state.join("poetry-config"))
            .env("POETRY_VIRTUALENVS_IN_PROJECT", "true")
            .env("npm_config_userconfig", "/dev/null")
            .env("npm_config_cache", self.state.join("npm-cache"))
            .env("PIP_CACHE_DIR", self.state.join("pip-cache"))
            .env("PYTHONNOUSERSITE", "1")
            .env_remove("PYTHONPATH")
            .env_remove("VIRTUAL_ENV")
            .env_remove("NODE_PATH")
            .env_remove("RUSTC_WRAPPER")
            .env_remove("RUSTC_WORKSPACE_WRAPPER")
            .env_remove("RUSTFLAGS")
            .env_remove("CARGO_ENCODED_RUSTFLAGS");
    }

    /// Cargo in a source and target directory mounted under [`BUILD_ROOT`].
    #[implements("FR-190-AC-14", "NFR-040-AC-3")]
    pub(super) fn bundle_cargo(
        &self,
        source: &Path,
        target: &Path,
        channel: &str,
    ) -> Result<Command> {
        let mut command = isolation_command(
            OsStr::new("rustup"),
            &[&self.source_checkout],
            true,
            &[(source, "source"), (target, "target")],
        )?;
        self.set_environment(&mut command);
        command
            .env("CARGO_TARGET_DIR", format!("{BUILD_ROOT}/target"))
            .args(["run", channel, "cargo"]);
        Ok(command)
    }

    pub(super) fn offline_checks(&self, source: &Path) -> Result<Command> {
        let mut command = self.restricted_command(source, OsStr::new("make"), &[], true)?;
        command
            .env_remove("MAKEFLAGS")
            .env_remove("MFLAGS")
            .env_remove("GNUMAKEFLAGS")
            .env_remove("MAKEOVERRIDES")
            .env_remove("MAKEFILES")
            .env("CARGO_NET_OFFLINE", "true")
            .arg("compatibility-checks");
        Ok(command)
    }

    pub(super) fn offline_node(&self, source: &Path) -> Result<Command> {
        self.restricted_command(source, OsStr::new("node"), &[], true)
    }

    pub(super) fn cargo(
        &self,
        directory: &Path,
        hidden: &[&Path],
        channel: &str,
    ) -> Result<Command> {
        let mut command = self.command(directory, "rustup", hidden)?;
        command.args(["run", channel, "cargo"]);
        Ok(command)
    }

    pub(super) fn check_isolation(&self, directory: &Path) -> Result<()> {
        let probe = self.source_checkout.join("Cargo.toml");
        if !probe.is_file() {
            return Err(invalid("source checkout isolation probe is missing").into());
        }
        if self
            .command(directory, "/bin/cat", &[])?
            .arg(probe)
            .output()?
            .status
            .success()
        {
            return Err(
                invalid("source checkout remains readable inside the archive process").into(),
            );
        }
        text(
            self.command(directory, "/bin/cat", &[])?
                .arg(directory.join("Cargo.toml"))
                .output()?,
            "extracted workspace isolation control",
        )?;
        Ok(())
    }
}

pub(super) fn channel(config: &str) -> Option<&str> {
    config.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "channel")
            .then(|| value.trim().strip_prefix('"')?.strip_suffix('"'))
            .flatten()
    })
}

/// Start a program with some paths hidden. Each mount shows a directory under
/// [`BUILD_ROOT`] by the given name, and the first one is the working directory.
fn isolation_command(
    program: &OsStr,
    hidden: &[&Path],
    offline: bool,
    mounts: &[(&Path, &str)],
) -> Result<Command> {
    if cfg!(target_os = "macos") && mounts.is_empty() {
        let mut profile = String::from("(version 1)(allow default)");
        if offline {
            profile.push_str("(deny network*)");
        }
        for path in hidden {
            let name = path
                .to_str()
                .ok_or_else(|| invalid("non-UTF-8 sandbox path"))?;
            profile.push_str(&format!(
                "(deny file-read* (subpath {}) (literal {}))",
                serde_json::to_string(name)?,
                serde_json::to_string(name)?
            ));
        }
        let mut command = Command::new("/usr/bin/sandbox-exec");
        command.args(["-p", &profile]).arg(program);
        return Ok(command);
    }
    if cfg!(target_os = "linux") {
        let mut command = Command::new("bwrap");
        if offline {
            command.arg("--unshare-net");
        }
        command.args([
            "--bind",
            "/",
            "/",
            "--dev-bind",
            "/dev",
            "/dev",
            "--proc",
            "/proc",
        ]);
        for path in hidden {
            command.arg("--tmpfs").arg(path);
        }
        if let Some((_, first)) = mounts.first() {
            command.args(["--tmpfs", BUILD_ROOT]);
            for (directory, name) in mounts {
                command
                    .arg("--bind")
                    .arg(directory)
                    .arg(format!("{BUILD_ROOT}/{name}"));
            }
            command.arg("--chdir").arg(format!("{BUILD_ROOT}/{first}"));
        }
        command.arg("--").arg(program);
        return Ok(command);
    }
    Err(invalid("archive isolation requires sandbox-exec or bubblewrap").into())
}

pub(super) fn logged(command: &mut Command, log: &Path) -> Result<()> {
    let stderr = log.with_extension("stderr");
    let mut child = command
        .stdout(Stdio::from(File::create(log)?))
        .stderr(Stdio::from(File::create(&stderr)?))
        .spawn()
        .map_err(|error| invalid(format!("start {command:?}: {error}")))?;
    let status = child.wait()?;
    if !status.success() {
        let lines = fs::read_to_string(&stderr).unwrap_or_default();
        let last = lines
            .lines()
            .rev()
            .find(|line| !line.is_empty())
            .unwrap_or("");
        return Err(invalid(format!(
            "{command:?}: {status}: {last} (see {})",
            stderr.display()
        ))
        .into());
    }
    Ok(())
}

pub(super) fn git_checkout() -> Result<PathBuf> {
    Ok(PathBuf::from(text(
        Command::new("git")
            .args(["rev-parse", "--show-toplevel"])
            .output()?,
        "repository root",
    )?)
    .canonicalize()?)
}

pub(super) fn revision(checkout: &Path, value: &OsStr) -> Result<String> {
    let mut reference = OsString::from(value);
    reference.push("^{commit}");
    text(
        Command::new("git")
            .current_dir(checkout)
            .args(["rev-parse", "--verify", "--end-of-options"])
            .arg(reference)
            .output()?,
        "release revision",
    )
}

#[implements("FR-158-AC-1", "NFR-040-AC-3")]
pub(super) fn stage_archive(checkout: &Path, revision: &str, archive: PathBuf) -> Result<Subject> {
    let status = Command::new("git")
        .current_dir(checkout)
        .args(["archive", "--format=tar", "--prefix=source/", revision])
        .stdout(Stdio::from(File::create(&archive)?))
        .status()?;
    if !status.success() {
        return Err(invalid(format!("git archive {revision}: {status}")).into());
    }
    Subject::new(archive)
}

#[implements("FR-158-AC-5")]
pub(super) fn extract(
    runner: &Runner,
    archive: &Subject,
    input: &Path,
    destination: &Path,
) -> Result<()> {
    archive.verify(input)?;
    fs::create_dir(destination)?;
    text(
        runner
            .command(destination, "tar", &[])?
            .arg("-xf")
            .arg(input)
            .output()?,
        "verified archive extraction",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-158-AC-5", "NFR-040-AC-1", "TC-1422")]
    fn compiler_extraction_refuses_substitution_before_creating_a_destination() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let baseline = dir.path().join("baseline.tar");
        let candidate = dir.path().join("candidate.tar");
        fs::write(&baseline, "baseline")?;
        fs::write(&candidate, "candidate")?;
        let baseline = Subject::new(baseline)?;
        let candidate = Subject::new(candidate)?;
        let runner = Runner::new(dir.path().join("checkout"), dir.path().join("state"))?;
        let destination = dir.path().join("unpacked");
        substitution_refusal(extract(&runner, &baseline, &candidate.path, &destination))?;
        substitution_refusal(extract(&runner, &candidate, &baseline.path, &destination))?;
        assert!(!destination.exists());
        Ok(())
    }
}
