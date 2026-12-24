//! Runs a pinned generator offline, in a scratch directory, within limits.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use agent_ix_export_toolchain::{cache_root, host_platform, verify, Lock, Role, LOCK};
use ix_trace_rs::implements;

/// A closed local port: the generators are pointed at it as their proxy.
pub const CLOSED_PORT: u16 = 9;
/// Lines of a generator's error output carried into a diagnostic.
const REPORTED_LINES: usize = 20;

/// What one generator run may use.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Wall-clock time.
    pub timeout: Duration,
    /// Total size of the files written.
    pub max_output_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(300),
            max_output_bytes: 256 * 1024 * 1024,
        }
    }
}

/// The verified files of the Java export.
#[derive(Clone, Debug)]
pub struct JavaToolchain {
    /// The `java` launcher of the pinned JDK.
    pub java: PathBuf,
    /// The `javac` of the pinned JDK.
    pub javac: PathBuf,
    /// The generator's class path.
    pub generator: Vec<PathBuf>,
    /// The jars a consumer of the generated types runs with.
    pub runtime: Vec<PathBuf>,
}

/// Checks every Java artifact of this host against the lock.
#[implements("FR-194-AC-7")]
pub fn java_toolchain() -> Result<JavaToolchain, String> {
    let lock = Lock::parse(LOCK).map_err(|error| error.to_string())?;
    let platform = host_platform().map_err(|error| error.to_string())?;
    let root = cache_root().map_err(|error| error.to_string())?;
    let mut home = None;
    let mut generator = Vec::new();
    let mut runtime = Vec::new();
    for artifact in lock.for_platform(platform) {
        let Some(role @ (Role::Jdk | Role::JavaGenerator | Role::JavaRuntime)) = artifact.role
        else {
            continue;
        };
        let found = verify(artifact, &root).map_err(|error| error.to_string())?;
        match role {
            Role::Jdk => {
                let unpacked = found.unpacked.ok_or("the JDK is not an archive")?;
                let directory = unpacked.join(format!("jdk-{}", artifact.version));
                home = Some(if platform.starts_with("darwin") {
                    directory.join("Contents/Home")
                } else {
                    directory
                });
            }
            Role::JavaGenerator => generator.push(found.file),
            _ => runtime.push(found.file),
        }
    }
    let home = home.ok_or("the lock pins no JDK for this host")?;
    Ok(JavaToolchain {
        java: home.join("bin/java"),
        javac: home.join("bin/javac"),
        generator,
        runtime,
    })
}

/// The verified files of the C# export.
#[derive(Clone, Debug)]
pub struct CsharpToolchain {
    /// The directory of the pinned .NET SDK.
    pub root: PathBuf,
    /// The `dotnet` host of the pinned SDK.
    pub dotnet: PathBuf,
    /// The assembly of the generator's command line.
    pub generator: PathBuf,
    /// The packages a consumer of the generated types restores.
    pub runtime: Vec<PathBuf>,
}

/// Checks every C# artifact of this host against the lock.
#[implements("FR-195-AC-7")]
pub fn csharp_toolchain() -> Result<CsharpToolchain, String> {
    let lock = Lock::parse(LOCK).map_err(|error| error.to_string())?;
    let platform = host_platform().map_err(|error| error.to_string())?;
    let root = cache_root().map_err(|error| error.to_string())?;
    let mut sdk = None;
    let mut generator = None;
    let mut runtime = Vec::new();
    for artifact in lock.for_platform(platform) {
        let Some(role @ (Role::DotnetSdk | Role::CsharpGenerator | Role::CsharpRuntime)) =
            artifact.role
        else {
            continue;
        };
        let found = verify(artifact, &root).map_err(|error| error.to_string())?;
        match role {
            Role::DotnetSdk => sdk = found.unpacked,
            Role::CsharpGenerator => {
                generator = found
                    .unpacked
                    .map(|tree| tree.join("tools/net10.0/any/Corvus.Json.Cli.dll"));
            }
            _ => runtime.push(found.file),
        }
    }
    let root = sdk.ok_or("the lock pins no .NET SDK for this host")?;
    Ok(CsharpToolchain {
        dotnet: root.join("dotnet"),
        root,
        generator: generator.ok_or("the lock pins no C# generator")?,
        runtime,
    })
}

/// The environment of a `dotnet` process whose HTTP and HTTPS requests go to
/// `proxy_port`, keeping its state under `home`.
#[implements("NFR-045-AC-1")]
pub fn dotnet_environment(
    toolchain: &CsharpToolchain,
    home: &Path,
    proxy_port: u16,
) -> Vec<(&'static str, std::ffi::OsString)> {
    let proxy = format!("http://127.0.0.1:{proxy_port}");
    vec![
        ("DOTNET_ROOT", toolchain.root.clone().into_os_string()),
        ("DOTNET_CLI_HOME", home.as_os_str().to_owned()),
        ("NUGET_PACKAGES", home.join("packages").into_os_string()),
        ("DOTNET_CLI_TELEMETRY_OPTOUT", "1".into()),
        ("DOTNET_NOLOGO", "1".into()),
        ("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1".into()),
        ("DOTNET_CLI_UI_LANGUAGE", "en".into()),
        ("DOTNET_SYSTEM_GLOBALIZATION_INVARIANT", "1".into()),
        ("HTTP_PROXY", proxy.clone().into()),
        ("HTTPS_PROXY", proxy.clone().into()),
        ("http_proxy", proxy.clone().into()),
        ("https_proxy", proxy.into()),
    ]
}

/// Runs `corvusjson config` on `specification`, which names its documents
/// relative to its own directory and writes into `out`.
#[implements("NFR-045-AC-1", "NFR-045-AC-3")]
pub fn corvusjson(
    toolchain: &CsharpToolchain,
    specification: &Path,
    out: &Path,
    proxy_port: u16,
    limits: Limits,
) -> Result<(), String> {
    let scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let mut command = Command::new(&toolchain.dotnet);
    command
        .arg(&toolchain.generator)
        .arg("config")
        .arg(specification)
        .current_dir(specification.parent().unwrap_or(scratch.path()));
    let environment = dotnet_environment(toolchain, scratch.path(), proxy_port);
    bounded(command, scratch.path(), out, limits, &environment)
}

/// Runs jsonschema2pojo over the schema files of `schemas`, writing into `out`.
/// `proxy_port` is where its HTTP and HTTPS requests are sent.
#[implements("NFR-045-AC-1", "NFR-045-AC-3")]
pub fn jsonschema2pojo(
    toolchain: &JavaToolchain,
    schemas: &Path,
    out: &Path,
    package: &str,
    proxy_port: u16,
    limits: Limits,
) -> Result<(), String> {
    let scratch = tempfile::tempdir().map_err(|error| error.to_string())?;
    let class_path =
        std::env::join_paths(&toolchain.generator).map_err(|error| error.to_string())?;
    let mut command = Command::new(&toolchain.java);
    for scheme in ["http", "https"] {
        command.arg(format!("-D{scheme}.proxyHost=127.0.0.1"));
        command.arg(format!("-D{scheme}.proxyPort={proxy_port}"));
    }
    command
        .arg("-Dfile.encoding=UTF-8")
        .arg(format!("-Djava.io.tmpdir={}", scratch.path().display()))
        .arg(format!("-Duser.home={}", scratch.path().display()))
        .arg("-cp")
        .arg(class_path)
        .arg("org.jsonschema2pojo.cli.Jsonschema2PojoCLI")
        .arg("-s")
        .arg(schemas)
        .arg("-t")
        .arg(out)
        .args(["-p", package])
        .args(["-a", "JACKSON2", "-bi", "-i", "-N", "-D", "-tv", "17"])
        .current_dir(scratch.path());
    bounded(command, scratch.path(), out, limits, &[])
}

/// Runs `command` with an environment of only `environment` and a scratch home until it ends, and kills it when
/// it runs past the time limit or writes more than the size limit into `out`.
#[implements("NFR-045-AC-4")]
pub fn bounded(
    mut command: Command,
    scratch: &Path,
    out: &Path,
    limits: Limits,
    environment: &[(&str, std::ffi::OsString)],
) -> Result<(), String> {
    let log = scratch.join("generator.log");
    let output = fs::File::create(&log).map_err(|error| error.to_string())?;
    let errors = output.try_clone().map_err(|error| error.to_string())?;
    let mut child = command
        .env_clear()
        .env("HOME", scratch)
        .env("TMPDIR", scratch)
        .env("LANG", "C.UTF-8")
        .envs(environment.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(output)
        .stderr(errors)
        .spawn()
        .map_err(|error| error.to_string())?;
    let started = Instant::now();
    loop {
        let status = child.try_wait().map_err(|error| error.to_string())?;
        let written = size(out) + size(&log);
        let refusal = if written > limits.max_output_bytes {
            Some(format!(
                "the generator wrote more than {} bytes",
                limits.max_output_bytes
            ))
        } else if status.is_none() && started.elapsed() > limits.timeout {
            Some(format!(
                "the generator ran longer than {:?}",
                limits.timeout
            ))
        } else {
            None
        };
        if let Some(refusal) = refusal {
            let _ = child.kill();
            let _ = child.wait();
            return Err(refusal);
        }
        match status {
            Some(status) if status.success() => return Ok(()),
            Some(status) => {
                let text = fs::read(&log).unwrap_or_default();
                let lines: Vec<_> = String::from_utf8_lossy(&text)
                    .lines()
                    .take(REPORTED_LINES)
                    .map(str::to_owned)
                    .collect();
                return Err(format!("{status}: {}", lines.join("\n")));
            }
            None => thread::sleep(Duration::from_millis(20)),
        }
    }
}

fn size(path: &Path) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !metadata.is_dir() {
        return metadata.len();
    }
    fs::read_dir(path)
        .map(|entries| entries.flatten().map(|entry| size(&entry.path())).sum())
        .unwrap_or_default()
}

/// Every file under `root`, by its `/`-separated path.
pub(super) fn files(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let mut found = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).map_err(|error| error.to_string())? {
            let path = entry.map_err(|error| error.to_string())?.path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            let relative = path
                .strip_prefix(root)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            let text = fs::read_to_string(&path).map_err(|error| error.to_string())?;
            found.insert(relative, text);
        }
    }
    Ok(found)
}
