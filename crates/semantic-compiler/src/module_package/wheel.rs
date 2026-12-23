//! Python wheels with fixed file times and modes, so equal input gives equal
//! bytes. The locked interpreter writes and reads the archive.

use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use ix_trace_rs::implements;
use sha2::{Digest, Sha256};

use super::{create, members, read, refuse, run, write, Check, Result};
use crate::targets::GENERATED_SOURCE_LICENSE;

/// 2000-01-01T00:00:00Z. The zip format cannot store times before 1980.
const FILE_TIME: Duration = Duration::from_secs(946_684_800);

/// The Pydantic releases that the generated models and the codec accept.
pub(super) const PYDANTIC: &str = "pydantic>=2.12.5,<3";

pub(super) struct Wheel<'a> {
    pub(super) name: &'a str,
    pub(super) version: &'a str,
    pub(super) summary: &'a str,
    pub(super) requires_python: &'a str,
    /// Extra name and its requirement.
    pub(super) extra: Option<(&'a str, &'a str)>,
    /// Python, ABI and platform tags. A pure wheel has the platform `any`.
    pub(super) tag: &'a str,
}

/// The import name and wheel file prefix of a Python distribution.
pub(super) fn normalized(name: &str) -> String {
    name.replace('-', "_").to_ascii_lowercase()
}

impl Wheel<'_> {
    #[implements("FR-191-AC-3")]
    fn metadata(&self) -> String {
        let mut text = format!(
            "Metadata-Version: 2.4\nName: {}\nVersion: {}\nSummary: {}\n\
             License-Expression: {GENERATED_SOURCE_LICENSE}\nLicense-File: LICENSE\n\
             Requires-Python: {}\nRequires-Dist: {PYDANTIC}\n",
            self.name, self.version, self.summary, self.requires_python
        );
        if let Some((extra, requirement)) = self.extra {
            text.push_str(&format!(
                "Provides-Extra: {extra}\nRequires-Dist: {requirement}; extra == \"{extra}\"\n"
            ));
        }
        text
    }

    /// Add the wheel's own metadata to `stage` and pack it into `out`.
    #[implements("FR-191-AC-3", "FR-191-AC-8", "FR-191-AC-9")]
    pub(super) fn pack(
        &self,
        python: &Path,
        stage: &Path,
        license: &Path,
        out: &Path,
    ) -> Result<PathBuf> {
        let stem = format!("{}-{}", normalized(self.name), self.version);
        let info = format!("{stem}.dist-info");
        create(&stage.join(&info).join("licenses"))?;
        write(&stage.join(&info).join("licenses/LICENSE"), read(license)?)?;
        write(&stage.join(&info).join("METADATA"), self.metadata())?;
        write(
            &stage.join(&info).join("WHEEL"),
            format!(
                "Wheel-Version: 1.0\nGenerator: module-package\nRoot-Is-Purelib: {}\nTag: {}\n",
                self.tag.ends_with("-any"),
                self.tag
            ),
        )?;
        let mut record = String::new();
        for name in members(stage)? {
            let bytes = read(&stage.join(&name))?;
            let digest = URL_SAFE_NO_PAD.encode(Sha256::digest(&bytes));
            record.push_str(&format!("{name},sha256={digest},{}\n", bytes.len()));
        }
        record.push_str(&format!("{info}/RECORD,,\n"));
        write(&stage.join(&info).join("RECORD"), record)?;
        settle(stage)?;
        let archive = out.join(format!("{stem}-{}.whl", self.tag));
        run(
            Command::new(python)
                .args(["-I", "-m", "zipfile", "-c"])
                .arg(&archive)
                .arg(".")
                .env("TZ", "UTC")
                .current_dir(stage),
            Check::Tool,
            &format!("pack {}", archive.display()),
        )?;
        Ok(archive)
    }
}

/// Give a directory and everything below it fixed modes and times.
fn settle(path: &Path) -> Result<()> {
    let at = |error: std::io::Error| refuse(Check::Input, path.display())(error);
    let directory = path.is_dir();
    if directory {
        for entry in fs::read_dir(path).map_err(at)? {
            settle(&entry.map_err(at)?.path())?;
        }
    }
    let mode = if directory { 0o755 } else { 0o644 };
    fs::set_permissions(path, Permissions::from_mode(mode)).map_err(at)?;
    File::open(path)
        .and_then(|file| file.set_modified(UNIX_EPOCH + FILE_TIME))
        .map_err(at)
}

pub(super) fn unpack(python: &Path, archive: &Path, into: &Path) -> Result<()> {
    create(into)?;
    run(
        Command::new(python)
            .args(["-I", "-m", "zipfile", "-e"])
            .arg(archive)
            .arg(into),
        Check::Contents,
        &format!("unpack {}", archive.display()),
    )
    .map(drop)
}
