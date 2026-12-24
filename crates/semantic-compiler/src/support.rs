//! Locate and start the TypeSpec, Biome and Python support of the commands.
//!
//! A bundle holds `bin`, `support` and `python` side by side. A development
//! build uses the source tree it was compiled from, whose root has the same
//! layout as `support`.

use std::ffi::OsStr;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use ix_trace_rs::implements;
use serde_json::Value;

const NODE_MAJOR: &str = "26";
const COMPILER_MANIFEST: &str = "node_modules/@typespec/compiler/package.json";
const PRODUCER: [&str; 2] = ["-m", "python_backend.runner.seam"];

/// Where Python looks for the installed packages below a bundle's `python`.
pub const SITE_PACKAGES: &str = "lib/python3.13/site-packages";

#[cfg(feature = "source-tree")]
const SOURCE_TREE: Option<&str> = Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
#[cfg(not(feature = "source-tree"))]
const SOURCE_TREE: Option<&str> = None;

/// A prerequisite or support file that a command needs and does not have.
#[derive(Debug)]
pub enum SupportError {
    /// The running executable's own location is unknown or outside a bundle.
    Location(String),
    /// A support package is absent from the bundle or source tree.
    Missing {
        /// The package or program an author can recognize.
        name: &'static str,
        /// The path that should hold it.
        path: PathBuf,
    },
    /// Node.js is absent or has another major version, which is given.
    Node(Option<String>),
    /// The semantic-core package is for another TypeSpec version.
    SemanticCore {
        /// The version of the semantic-core package.
        version: String,
        /// The TypeSpec version that the package needs.
        needed: String,
        /// The TypeSpec version that the commands use.
        carried: String,
    },
    /// Setup did not bind the Python directory to a present CPython 3.13.
    Python(PathBuf),
}

impl fmt::Display for SupportError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Location(reason) => write!(out, "cannot locate the support files: {reason}"),
            Self::Missing { name, path } => {
                write!(out, "{name} is missing: there is no {}", path.display())
            }
            Self::Node(None) => write!(
                out,
                "TypeSpec needs Node.js {NODE_MAJOR}, and PATH has no Node.js"
            ),
            Self::Node(Some(found)) => {
                write!(
                    out,
                    "TypeSpec needs Node.js {NODE_MAJOR}, and PATH has {found}"
                )
            }
            Self::SemanticCore {
                version,
                needed,
                carried,
            } => write!(
                out,
                "semantic-core {version} is for TypeSpec {needed}, and this compiler has \
                 TypeSpec {carried}. Use the semantic-core version that the author guide states"
            ),
            Self::Python(directory) => write!(
                out,
                "Python generation needs CPython 3.13. Run the setup command: {} {}",
                SETUP.join(" "),
                directory.display()
            ),
        }
    }
}

impl std::error::Error for SupportError {}

/// The setup command, without its last argument, the bundle's `python` directory.
pub const SETUP: [&str; 5] = ["python3.13", "-I", "-m", "venv", "--without-pip"];

fn bundle(executable: &Path) -> Option<&Path> {
    let bin = executable.parent()?;
    (bin.file_name() == Some(OsStr::new("bin")))
        .then(|| bin.parent())
        .flatten()
}

fn running_bundle() -> Result<PathBuf, SupportError> {
    let failure = |error: io::Error| SupportError::Location(error.to_string());
    let executable = std::env::current_exe()
        .and_then(|path| path.canonicalize())
        .map_err(failure)?;
    bundle(&executable).map(Path::to_owned).ok_or_else(|| {
        SupportError::Location(format!("{} is not in a bundle", executable.display()))
    })
}

fn root() -> Result<PathBuf, SupportError> {
    match SOURCE_TREE {
        Some(tree) => Ok(tree.into()),
        None => running_bundle().map(|bundle| bundle.join("support")),
    }
}

fn required(name: &'static str, path: PathBuf) -> Result<PathBuf, SupportError> {
    if path.exists() {
        Ok(path)
    } else {
        Err(SupportError::Missing { name, path })
    }
}

/// Start a child without the author's environment, except `PATH`.
fn isolated(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    command
        .env_clear()
        .envs(std::env::var_os("PATH").map(|path| ("PATH", path)));
    command
}

/// Admit Node.js of the required major version, or of any one.
fn admit_node(version: Option<&str>, any_major: bool) -> Result<(), SupportError> {
    match version {
        Some(_) if any_major => Ok(()),
        Some(version)
            if version
                .strip_prefix('v')
                .and_then(|version| version.split('.').next())
                == Some(NODE_MAJOR) =>
        {
            Ok(())
        }
        found => Err(SupportError::Node(found.map(str::to_owned))),
    }
}

/// A Node.js command that runs one script of the TypeSpec frontend.
///
/// # Errors
///
/// Names Node.js when it is absent or, in a bundle, has another major version,
/// and the TypeSpec compiler when its package is absent.
#[implements("FR-190-AC-3", "FR-190-AC-4", "FR-190-AC-9")]
pub fn typespec(script: &str) -> Result<Command, SupportError> {
    let reported = isolated("node").arg("--version").output();
    let version = reported
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned());
    admit_node(version.as_deref(), SOURCE_TREE.is_some())?;
    let root = root()?;
    required(
        "the package @typespec/compiler",
        root.join(COMPILER_MANIFEST),
    )?;
    let mut command = isolated("node");
    command.arg(root.join("crates/semantic-compiler/typespec").join(script));
    Ok(command)
}

/// Require a semantic-core package made for the TypeSpec version of the commands.
///
/// `entrypoint` is the package's `main.tsp`.
///
/// # Errors
///
/// Names the version of the package and both TypeSpec versions when they differ,
/// and the package's or the TypeSpec compiler's manifest when it is absent.
#[implements("FR-190-AC-9")]
pub fn check_semantic_core(entrypoint: &Path) -> Result<(), SupportError> {
    compare_semantic_core(entrypoint, &root()?)
}

fn compare_semantic_core(entrypoint: &Path, root: &Path) -> Result<(), SupportError> {
    let core = manifest(
        "the package.json of semantic-core",
        entrypoint.with_file_name("package.json"),
    )?;
    let compiler = manifest(
        "the package @typespec/compiler",
        root.join(COMPILER_MANIFEST),
    )?;
    let stated = |version: &Value| version.as_str().unwrap_or("(not stated)").to_owned();
    let needed = &core["peerDependencies"]["@typespec/compiler"];
    let carried = &compiler["version"];
    if needed.is_string() && needed == carried {
        return Ok(());
    }
    Err(SupportError::SemanticCore {
        version: stated(&core["version"]),
        needed: stated(needed),
        carried: stated(carried),
    })
}

fn manifest(name: &'static str, path: PathBuf) -> Result<Value, SupportError> {
    let path = required(name, path)?;
    std::fs::read(&path)
        .map_err(|error| error.to_string())
        .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|error| error.to_string()))
        .map_err(|error| SupportError::Location(format!("{}: {error}", path.display())))
}

/// Biome's name for the package that carries its executable for this host.
///
/// `None` on a host for which the project pins no Biome executable.
#[must_use]
pub fn biome_package() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("cli-linux-x64"),
        ("linux", "aarch64") => Some("cli-linux-arm64"),
        ("macos", "x86_64") => Some("cli-darwin-x64"),
        ("macos", "aarch64") => Some("cli-darwin-arm64"),
        _ => None,
    }
}

fn biome_executable(root: &Path) -> Result<PathBuf, SupportError> {
    let scope = root.join("node_modules/@biomejs");
    let package = biome_package().ok_or_else(|| {
        SupportError::Location("Biome has no pinned executable for this host".into())
    })?;
    // pnpm installs the executable beside the real directory of its launcher.
    let installed = scope
        .join("biome")
        .canonicalize()
        .ok()
        .and_then(|launcher| launcher.parent().map(Path::to_owned))
        .unwrap_or(scope);
    required("Biome", installed.join(package).join("biome"))
}

/// The locked Biome executable, started where it reads the project's configuration.
///
/// # Errors
///
/// Names Biome when its executable is absent.
#[implements("FR-190-AC-3", "FR-190-AC-4", "FR-190-AC-9")]
pub fn biome() -> Result<Command, SupportError> {
    let root = root()?;
    let mut command = isolated(biome_executable(&root)?);
    command.current_dir(root);
    Ok(command)
}

fn bundled_producer(python: &Path) -> Result<Command, SupportError> {
    let interpreter = python.join("bin/python3.13");
    // Setup by another Python version leaves no such link, and removing the
    // host's Python leaves a dangling one.
    if !interpreter.exists() {
        return Err(SupportError::Python(python.to_owned()));
    }
    required(
        "the package datamodel-code-generator",
        python.join(SITE_PACKAGES).join("datamodel_code_generator"),
    )?;
    let mut command = isolated(interpreter);
    command.arg("-I").args(PRODUCER);
    Ok(command)
}

/// The qualified Python producer, which reads a request and writes a file map.
///
/// # Errors
///
/// Names CPython 3.13 and the setup command when setup has not bound the bundle
/// to a present interpreter, and the generator when its package is absent.
#[implements("FR-190-AC-3", "FR-190-AC-4", "FR-190-AC-9")]
pub fn python_producer() -> Result<Command, SupportError> {
    match SOURCE_TREE {
        Some(tree) => {
            let mut command = Command::new("poetry");
            command
                .args(["run", "python"])
                .args(PRODUCER)
                .current_dir(tree);
            Ok(command)
        }
        None => bundled_producer(&running_bundle()?.join("python")),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ix_trace_rs::trace;

    use super::*;

    #[test]
    #[trace("FR-190-AC-3", "TC-2592")]
    fn the_bundle_is_found_from_the_executable() {
        assert_eq!(
            bundle(Path::new("/any/where/bin/semantic-compiler")),
            Some(Path::new("/any/where"))
        );
        assert_eq!(bundle(Path::new("/any/where/semantic-compiler")), None);
    }

    #[test]
    #[trace("FR-190-AC-9", "TC-2598")]
    fn a_bundle_admits_only_node_26_and_a_source_tree_any_version() {
        admit_node(Some("v26.13.1"), false).unwrap();
        for found in ["v22.22.1", "v24.0.0", "v260.0.0", "26.1.0", ""] {
            let message = admit_node(Some(found), false).unwrap_err().to_string();
            assert!(message.contains("Node.js 26"), "{message}");
            assert!(message.ends_with(found), "{message}");
        }
        admit_node(Some("v22.22.1"), true).unwrap();
        for any_major in [false, true] {
            let message = admit_node(None, any_major).unwrap_err().to_string();
            assert!(message.contains("Node.js 26"), "{message}");
        }
    }

    #[test]
    #[trace("FR-190-AC-9", "TC-2598")]
    fn semantic_core_for_another_typespec_version_is_named() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("support");
        let core = directory.path().join("semantic-core");
        let write = |path: PathBuf, text: &str| {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        write(root.join(COMPILER_MANIFEST), r#"{"version":"3.2.1"}"#);
        let entrypoint = core.join("main.tsp");
        let refusal = || {
            compare_semantic_core(&entrypoint, &root)
                .unwrap_err()
                .to_string()
        };
        write(entrypoint.clone(), "");
        assert!(refusal().contains("the package.json of semantic-core is missing"));

        let package = |needed: &str| {
            format!(
                r#"{{"version":"0.9.8","peerDependencies":{{"@typespec/compiler":"{needed}"}}}}"#
            )
        };
        write(core.join("package.json"), &package("3.2.0"));
        let message = refusal();
        for named in ["semantic-core 0.9.8", "TypeSpec 3.2.0", "TypeSpec 3.2.1"] {
            assert!(message.contains(named), "{message}");
        }
        write(core.join("package.json"), r#"{"version":"0.9.8"}"#);
        assert!(refusal().contains("(not stated)"));
        write(core.join("package.json"), &package("3.2.1"));
        compare_semantic_core(&entrypoint, &root).unwrap();
    }

    #[test]
    #[trace("FR-190-AC-9", "TC-2598")]
    fn python_without_a_present_3_13_names_the_setup_command() {
        let directory = tempfile::tempdir().unwrap();
        let python = directory.path().join("python");
        let bin = python.join("bin");
        let setup = format!(
            "CPython 3.13. Run the setup command: python3.13 -I -m venv --without-pip {}",
            python.display()
        );
        let refusal = || bundled_producer(&python).unwrap_err().to_string();
        assert!(refusal().ends_with(&setup), "setup not run");

        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("python3.12"), "").unwrap();
        assert!(refusal().ends_with(&setup), "setup with another version");

        let link = bin.join("python3.13");
        std::os::unix::fs::symlink(directory.path().join("removed"), &link).unwrap();
        assert!(refusal().ends_with(&setup), "host Python removed");

        fs::write(directory.path().join("removed"), "").unwrap();
        assert!(refusal().contains("datamodel-code-generator"));

        fs::create_dir_all(python.join(SITE_PACKAGES).join("datamodel_code_generator")).unwrap();
        let command = bundled_producer(&python).unwrap();
        assert_eq!(command.get_program(), link);
        assert_eq!(command.get_args().next(), Some(OsStr::new("-I")));
    }

    #[test]
    #[trace("FR-190-AC-9", "TC-2598")]
    fn an_absent_biome_is_named() {
        let directory = tempfile::tempdir().unwrap();
        let message = biome_executable(directory.path()).unwrap_err().to_string();
        assert!(message.starts_with("Biome is missing"), "{message}");
    }
}
