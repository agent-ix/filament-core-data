//! Staged archive subjects and commands restricted to the release workspace.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use ix_trace_rs::implements;
use serde::Serialize;
use sha2::{Digest, Sha256};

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

impl Subject {
    pub(super) fn new(path: PathBuf) -> Result<Self> {
        let sha256 = sha256(&path)?;
        Ok(Self { path, sha256 })
    }

    #[implements("FR-158-AC-5", "NFR-040-AC-1")]
    pub(super) fn verify(&self, input: &Path) -> Result<()> {
        let actual = sha256(input)?;
        if self.sha256 != actual {
            return Err(invalid(format!(
                "SHA-256 mismatch for {}: expected {}, got {actual}",
                input.display(),
                self.sha256
            ))
            .into());
        }
        Ok(())
    }

    #[implements("FR-158-AC-5")]
    pub(super) fn verify_substitution(&self, substitute: &Path) -> Result<()> {
        if self.verify(&self.path).is_err() || !substitute.is_file() {
            return Err(invalid(
                "the substitution control requires the original and the substitute",
            )
            .into());
        }
        if self.verify(substitute).is_ok() {
            return Err(invalid(format!(
                "substituted bytes passed the subject check for {}",
                self.path.display()
            ))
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
        let mut hidden = hidden.to_vec();
        hidden.push(&self.source_checkout);
        let mut command = isolation_command(program.as_ref(), &hidden)?;
        command
            .current_dir(directory)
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
        Ok(command)
    }

    pub(super) fn cargo(&self, directory: &Path, hidden: &[&Path]) -> Result<Command> {
        let mut command = self.command(directory, "rustup", hidden)?;
        let toolchain = fs::read_to_string(directory.join("rust-toolchain.toml"))
            .ok()
            .and_then(|content| channel(&content).map(str::to_owned));
        if let Some(toolchain) = toolchain {
            command.args(["run", toolchain.as_str()]);
        } else {
            let pinned = std::env::var("RUSTUP_TOOLCHAIN")
                .map_err(|_| invalid("consumer Cargo requires the selected RUSTUP_TOOLCHAIN"))?;
            command.args(["run", pinned.as_str()]);
        }
        command.arg("cargo");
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

fn isolation_command(program: &OsStr, hidden: &[&Path]) -> Result<Command> {
    if cfg!(target_os = "macos") {
        let mut profile = String::from("(version 1)(allow default)");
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
    fn each_archive_rejects_substitution() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let substitute = dir.path().join("substitute");
        fs::write(&substitute, b"not the staged archive")?;
        let mut subjects = Vec::new();
        for artifact in ["baseline", "candidate", "rust", "npm", "python"] {
            let archive = dir.path().join(artifact);
            fs::write(&archive, artifact)?;
            let subject = Subject::new(archive)?;
            subject.verify_substitution(&substitute)?;
            subjects.push(subject);
        }
        for subject in &subjects {
            for other in &subjects {
                assert_eq!(
                    subject.verify(&other.path).is_ok(),
                    subject.path == other.path
                );
            }
        }
        Ok(())
    }
}
