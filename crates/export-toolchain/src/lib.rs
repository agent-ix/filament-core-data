//! The pinned toolchain of the typed exports.
//!
//! `export-toolchain.lock` names every third-party file the Java and C# exports
//! run, with its sha256. Each file lives in a cache directory named by that
//! digest, so worktrees share one copy and a changed pin cannot reuse an old
//! one. A file that is missing or does not match its digest is an error.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    process::Command,
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// The committed lock, as built into this crate.
pub const LOCK: &str = include_str!("../export-toolchain.lock");

/// The platform of an artifact every supported host uses.
const ANY: &str = "any";

/// The pinned artifacts.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lock {
    /// Every artifact of every platform.
    pub artifacts: Vec<Artifact>,
}

/// One pinned file.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Artifact {
    /// The tool or package name.
    pub name: String,
    /// Its version.
    pub version: String,
    /// `darwin-arm64`, `linux-x64` or `any`.
    pub platform: String,
    /// Whether the file is unpacked after verification.
    pub kind: Kind,
    /// Where the file is published.
    pub url: String,
    /// The lower-case hex sha256 of the file.
    pub sha256: String,
    /// What a typed export uses the file for.
    #[serde(default)]
    pub role: Option<Role>,
}

/// The use a typed export makes of an artifact.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Role {
    /// The Java development kit.
    Jdk,
    /// A jar of the Java generator's class path.
    JavaGenerator,
    /// A jar the generated Java types run with.
    JavaRuntime,
    /// The .NET SDK.
    DotnetSdk,
    /// The package of the C# generator.
    CsharpGenerator,
    /// A package the generated C# types run with.
    CsharpRuntime,
}

/// How an artifact is held in the cache.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// The file as published.
    File,
    /// A gzip tar archive, held as published and unpacked beside it.
    TarGz,
    /// A zip archive, held as published and unpacked beside it.
    Zip,
}

/// A verified artifact in the cache.
#[derive(Clone, Debug)]
pub struct Installed {
    /// The artifact as the lock pins it.
    pub artifact: Artifact,
    /// The published file.
    pub file: PathBuf,
    /// The unpacked tree of a [`Kind::TarGz`] artifact.
    pub unpacked: Option<PathBuf>,
}

/// Why the toolchain cannot be used.
#[derive(Debug)]
pub enum Error {
    /// The lock does not parse or holds an unusable entry.
    Lock(String),
    /// No artifact is pinned for this operating system and architecture.
    Platform(String),
    /// The artifact is not in the cache.
    Missing(String),
    /// The file does not have the pinned digest.
    Digest {
        /// The artifact name.
        name: String,
        /// The pinned digest.
        expected: String,
        /// The digest of the file found.
        actual: String,
    },
    /// `curl`, `tar` or `unzip` failed.
    Command(String),
    /// A filesystem operation failed.
    Io(PathBuf, io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lock(reason) => write!(f, "export toolchain lock: {reason}"),
            Self::Platform(host) => write!(f, "no export toolchain is pinned for {host}"),
            Self::Missing(name) => write!(
                f,
                "export toolchain: {name} is missing; run `make export-toolchain`"
            ),
            Self::Digest {
                name,
                expected,
                actual,
            } => write!(
                f,
                "export toolchain: {name} has sha256 {actual}, the lock pins {expected}"
            ),
            Self::Command(reason) => write!(f, "export toolchain: {reason}"),
            Self::Io(path, error) => write!(f, "export toolchain: {}: {error}", path.display()),
        }
    }
}

impl std::error::Error for Error {}

impl Lock {
    /// Reads a lock and refuses an entry whose digest or URL cannot be used.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let lock: Self = serde_json::from_str(text).map_err(|e| Error::Lock(e.to_string()))?;
        for artifact in &lock.artifacts {
            let digest = &artifact.sha256;
            let hex = digest.len() == 64
                && digest
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
            if !hex {
                return Err(Error::Lock(format!("{} has no sha256", artifact.name)));
            }
            if file_name(&artifact.url).is_none() {
                return Err(Error::Lock(format!("{} has no file name", artifact.name)));
            }
        }
        Ok(lock)
    }

    /// The artifacts this platform uses.
    pub fn for_platform<'a>(&'a self, platform: &'a str) -> impl Iterator<Item = &'a Artifact> {
        self.artifacts
            .iter()
            .filter(move |a| a.platform == ANY || a.platform == platform)
    }
}

/// The lock's name for this host.
pub fn host_platform() -> Result<&'static str, Error> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => Ok("darwin-arm64"),
        ("linux", "x86_64") => Ok("linux-x64"),
        (os, arch) => Err(Error::Platform(format!("{os}-{arch}"))),
    }
}

/// `${XDG_CACHE_HOME:-$HOME/.cache}/filament-core-data/export-toolchain`.
pub fn cache_root() -> Result<PathBuf, Error> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".cache")))
        .ok_or_else(|| Error::Command("neither XDG_CACHE_HOME nor HOME is set".to_owned()))?;
    Ok(base.join("filament-core-data").join("export-toolchain"))
}

fn file_name(url: &str) -> Option<&str> {
    url.rsplit('/')
        .next()
        .filter(|name| !name.is_empty() && !name.starts_with('.'))
}

fn digest_of(path: &Path) -> Result<String, Error> {
    let io_error = |e| Error::Io(path.to_owned(), e);
    let mut file = fs::File::open(path).map_err(io_error)?;
    let mut hasher = Sha256::new();
    io::copy(&mut file, &mut hasher).map_err(io_error)?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn check_digest(artifact: &Artifact, path: &Path) -> Result<(), Error> {
    let actual = digest_of(path)?;
    if actual == artifact.sha256 {
        return Ok(());
    }
    Err(Error::Digest {
        name: artifact.name.clone(),
        expected: artifact.sha256.clone(),
        actual,
    })
}

fn installed(artifact: &Artifact, root: &Path) -> Installed {
    let directory = root.join(&artifact.sha256);
    let file = directory.join(file_name(&artifact.url).unwrap_or_default());
    let unpacked = (artifact.kind != Kind::File).then(|| directory.join("unpacked"));
    Installed {
        artifact: artifact.clone(),
        file,
        unpacked,
    }
}

/// Checks one artifact in the cache without fetching it.
pub fn verify(artifact: &Artifact, root: &Path) -> Result<Installed, Error> {
    let found = installed(artifact, root);
    if !found.file.is_file() || found.unpacked.as_ref().is_some_and(|dir| !dir.is_dir()) {
        return Err(Error::Missing(artifact.name.clone()));
    }
    check_digest(artifact, &found.file)?;
    Ok(found)
}

fn run(command: &mut Command) -> Result<(), Error> {
    let program = command.get_program().to_string_lossy().into_owned();
    let status = command
        .status()
        .map_err(|e| Error::Command(format!("{program}: {e}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Command(format!("{program}: {status}")))
    }
}

/// Puts one artifact into the cache. It is downloaded and unpacked in a staging
/// directory and renamed into place only once its digest matched, so a cache
/// entry is never partial.
pub fn fetch(artifact: &Artifact, root: &Path) -> Result<Installed, Error> {
    if let Ok(found) = verify(artifact, root) {
        return Ok(found);
    }
    let io_error = |path: &Path, e| Error::Io(path.to_owned(), e);
    let staging = root.join(format!(
        ".staging-{}-{}",
        std::process::id(),
        artifact.sha256
    ));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| io_error(&staging, e))?;
    let filled = fill(artifact, &staging);
    if let Err(error) = filled {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    let entry = root.join(&artifact.sha256);
    // A directory already there failed verification above.
    let _ = fs::remove_dir_all(&entry);
    if let Err(error) = fs::rename(&staging, &entry) {
        let _ = fs::remove_dir_all(&staging);
        // Another process may have installed the same entry first.
        return verify(artifact, root).map_err(|_| io_error(&entry, error));
    }
    verify(artifact, root)
}

fn fill(artifact: &Artifact, staging: &Path) -> Result<(), Error> {
    let file = staging.join(file_name(&artifact.url).unwrap_or_default());
    run(Command::new("curl")
        .args(["--fail", "--silent", "--show-error", "--location"])
        .args(["--proto", "=https,file", "--output"])
        .arg(&file)
        .arg(&artifact.url))?;
    check_digest(artifact, &file)?;
    if artifact.kind != Kind::File {
        let unpacked = staging.join("unpacked");
        fs::create_dir(&unpacked).map_err(|e| Error::Io(unpacked.clone(), e))?;
        if artifact.kind == Kind::Zip {
            run(Command::new("unzip")
                .arg("-q")
                .arg(&file)
                .arg("-d")
                .arg(&unpacked))?;
        } else {
            run(Command::new("tar")
                .arg("-xzf")
                .arg(&file)
                .arg("-C")
                .arg(&unpacked))?;
        }
    }
    Ok(())
}
