//! Release archives of a module's generated declaration types.
//!
//! One bundle holds a Rust crate, an npm package and a Python wheel generated
//! from the declarations in one npm archive of the module. Verification starts
//! again from that npm archive, so it does not trust the bundle it reads.

use std::fmt::{self, Display};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ix_trace_rs::implements;

mod case;
mod compiler;
mod consumer;
mod inventory;
mod pack;
mod record;
mod source;
mod verify;
mod wheel;

pub use pack::{build, codec};
pub use record::{
    ArchiveSource, Compiler, DeclarationInputs, Language, ModuleSource, NativeRelease, Origin,
    Package, Provenance, Providers, Sample,
};
pub use verify::{inspect_publication, verify};

/// The module's declaration inputs, relative to its repository.
pub const INPUTS: &str = "native/declarations.json";

/// The record of one bundle, relative to the bundle.
pub const RELEASE: &str = "native-release.json";

/// The provenance inside each package, relative to the package's own files.
pub const PROVENANCE: &str = "native-provenance.json";

/// The check that refused a module, an archive or a bundle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// A file could not be read or written, or has an unknown form.
    Input,
    /// The npm archive, its registry record or a checkout.
    Source,
    /// The compiler refused the declarations or could not generate a target.
    Generation,
    /// A declaration, its sample or its generated type is absent or repeated.
    Inventory,
    /// A record contradicts the schema of its declaration.
    Sample,
    /// The presence codec wheel is not the pinned one.
    Codec,
    /// An external packing tool failed.
    Tool,
    /// A recorded archive is absent.
    MissingArchive,
    /// An archive's bytes differ from the recorded digest.
    Checksum,
    /// An archive carries another package's name, version or license.
    Identity,
    /// An archive's files differ from the recorded list.
    Contents,
    /// Provenance in the bundle or in a package differs from its source.
    Provenance,
    /// An installed type changed a record or accepted a refused one.
    RoundTrip,
}

impl Display for Check {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Input => "input",
            Self::Source => "source",
            Self::Generation => "generation",
            Self::Inventory => "inventory",
            Self::Sample => "sample",
            Self::Codec => "codec",
            Self::Tool => "tool",
            Self::MissingArchive => "missing-archive",
            Self::Checksum => "checksum",
            Self::Identity => "identity",
            Self::Contents => "contents",
            Self::Provenance => "provenance",
            Self::RoundTrip => "round-trip",
        })
    }
}

/// A refusal with the check that failed and what it found.
#[derive(Debug)]
pub struct Refusal {
    /// The failed check.
    pub check: Check,
    /// The affected file, declaration or value.
    pub detail: String,
}

impl Refusal {
    fn new(check: Check, detail: impl Into<String>) -> Self {
        Self {
            check,
            detail: detail.into(),
        }
    }
}

impl Display for Refusal {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(output, "{}: {}", self.check, self.detail)
    }
}

impl std::error::Error for Refusal {}

/// The result of a packing or verification step.
pub type Result<T> = std::result::Result<T, Refusal>;

/// One module release: the input of a build and of its verification.
#[derive(Clone, Copy, Debug)]
pub struct Release<'a> {
    /// The module repository, which holds the declaration inputs and samples.
    pub repository: &'a Path,
    /// The module's npm archive.
    pub archive: &'a Path,
    /// The npm registry record of a published archive.
    pub registry: Option<&'a Path>,
    /// The presence codec wheel.
    pub codec: &'a Path,
}

/// Lower a module directory, check its samples and generate its Rust target.
/// Returns the number of declarations.
#[implements("FR-191-AC-1", "FR-191-CON-1")]
pub fn check(repository: &Path, module: &Path) -> Result<usize> {
    let inputs = source::inputs(repository)?;
    let compiler = compiler::Installation::locate()?;
    let module = source::Declared::open(module, "0.0.0", repository, &compiler.root, &inputs)?;
    let cases = inventory::cases(&module, repository, &inputs.samples)?;
    let work = scratch()?;
    let generated = work.path().join("rust");
    compiler.generate(&module, work.path(), "rust", &generated)?;
    inventory::exports(Language::Rust, &generated, "", &cases)?;
    Ok(cases.len())
}

fn scratch() -> Result<tempfile::TempDir> {
    tempfile::tempdir().map_err(refuse(Check::Input, "temporary directory"))
}

/// Attach a check and a subject to a library error.
fn refuse<E: Display>(check: Check, subject: impl Display) -> impl FnOnce(E) -> Refusal {
    move |error| Refusal::new(check, format!("{subject}: {error}"))
}

fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(refuse(Check::Input, path.display()))
}

fn write(path: &Path, bytes: impl AsRef<[u8]>) -> Result<()> {
    fs::write(path, bytes).map_err(refuse(Check::Input, path.display()))
}

fn create(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(refuse(Check::Input, path.display()))
}

/// Run one external program and return its standard output.
fn run(command: &mut Command, check: Check, step: &str) -> Result<String> {
    let output = command.output().map_err(refuse(
        check,
        format!("{step}: {}", command.get_program().to_string_lossy()),
    ))?;
    if output.status.success() {
        return String::from_utf8(output.stdout).map_err(refuse(check, step));
    }
    let mut report = String::from_utf8_lossy(&output.stdout).into_owned();
    report.push_str(&String::from_utf8_lossy(&output.stderr));
    let lines: Vec<&str> = report.lines().filter(|line| !line.is_empty()).collect();
    let tail = lines[lines.len().saturating_sub(20)..].join("\n");
    Err(Refusal::new(
        check,
        format!("{step}: {}\n{tail}", output.status),
    ))
}

/// Unpack a gzip-compressed tar archive into a new directory.
fn unpack(archive: &Path, into: &Path) -> Result<()> {
    create(into)?;
    run(
        Command::new("tar")
            .arg("-xzf")
            .arg(archive)
            .arg("-C")
            .arg(into),
        Check::Contents,
        &format!("unpack {}", archive.display()),
    )
    .map(drop)
}

/// List the regular files below a directory with `/` separators, in order.
fn members(root: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    let mut pending = vec![(root.to_owned(), String::new())];
    while let Some((directory, prefix)) = pending.pop() {
        for entry in fs::read_dir(&directory).map_err(refuse(Check::Input, directory.display()))? {
            let entry = entry.map_err(refuse(Check::Input, directory.display()))?;
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            let kind = entry
                .file_type()
                .map_err(refuse(Check::Input, entry.path().display()))?;
            if kind.is_dir() {
                pending.push((entry.path(), format!("{name}/")));
            } else if kind.is_file() {
                found.push(name);
            } else {
                return Err(Refusal::new(
                    Check::Contents,
                    format!("{name} is not a regular file"),
                ));
            }
        }
    }
    found.sort_unstable();
    Ok(found)
}

/// The only entry of a directory.
fn only_entry(directory: &Path, check: Check) -> Result<PathBuf> {
    let mut entries = fs::read_dir(directory).map_err(refuse(check, directory.display()))?;
    match (entries.next(), entries.next()) {
        (Some(Ok(entry)), None) => Ok(entry.path()),
        _ => Err(Refusal::new(
            check,
            format!("{} does not hold exactly one entry", directory.display()),
        )),
    }
}
