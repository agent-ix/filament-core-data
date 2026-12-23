//! FR-150. Stage a stable npm version with the independently pinned record contract.
use std::env;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::Command;

use agent_ix_semantic_schema::{
    CORE_RECORD, CORE_RECORD_V1_0, ENTERPRISE_PROFILE, ENTERPRISE_PROFILE_V2,
};
use ix_trace_rs::implements;
use serde_json::Value;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const SCHEMA: &str = "generated/json-schema/CoreRecord.json";
const SCHEMA_V1_0: &str = "CoreRecord-1.0.0.json";
const PROFILE: &str = "profiles/enterprise.json";
const PROFILE_V2: &str = "profiles/enterprise-2.0.0.json";

fn output(command: &mut Command) -> Result<Vec<u8>> {
    let result = command.output()?;
    if !result.status.success() {
        return Err(format!(
            "{command:?} exited with {}\n{}{}",
            result.status,
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        )
        .into());
    }
    Ok(result.stdout)
}

#[implements("FR-150-AC-4")]
fn check_projection(root: &Path, package: &Path, scratch: &Path, expected: &str) -> Result<()> {
    output(
        Command::new(root.join("node_modules/.bin/tsp"))
            .current_dir(root)
            .arg("compile")
            .arg(package)
            .arg("--option")
            .arg(format!(
                "@typespec/json-schema.emitter-output-dir={}",
                scratch.display()
            )),
    )?;
    let generated = scratch.join("CoreRecord.json");
    if fs::read_dir(scratch)?.count() != 1 {
        return Err("expected only CoreRecord.json from the TypeSpec emitter".into());
    }
    let formatted = output(
        Command::new(root.join("node_modules/.bin/biome"))
            .current_dir(root)
            .args(["format", "--stdin-file-path=CoreRecord.json"])
            .stdin(File::open(generated)?),
    )?;
    if formatted != expected.as_bytes() {
        return Err("regenerated CoreRecord.json differs from the Rust embedding".into());
    }
    Ok(())
}

#[implements("FR-150-AC-4", "FR-150-AC-5")]
fn check_release_version(manifest: &Value, version: &str) -> Result<()> {
    if manifest["version"] != "0.1.0" {
        return Err("expected the committed npm baseline 0.1.0".into());
    }
    let mut parts = version.split('.');
    let mut numbers = [0_u64; 3];
    for number in &mut numbers {
        let part = parts.next().ok_or("expected major.minor.patch")?;
        *number = part
            .parse()
            .map_err(|_| "expected stable major.minor.patch")?;
        if part != number.to_string() {
            return Err("expected canonical major.minor.patch".into());
        }
    }
    if parts.next().is_some() || numbers < [0, 1, 0] {
        return Err("expected a stable npm version at or above 0.1.0".into());
    }
    Ok(())
}

#[implements("FR-150-AC-5")]
fn package_to_pack(package: &Path, scratch: &Path, version: &str) -> Result<PathBuf> {
    let manifest: Value = serde_json::from_slice(&fs::read(package.join("package.json"))?)?;
    check_release_version(&manifest, version)?;
    let staged = scratch.join("package");
    fs::create_dir_all(staged.join("generated/json-schema"))?;
    fs::create_dir(staged.join("profiles"))?;
    for path in [
        "package.json",
        "main.tsp",
        "README.md",
        SCHEMA,
        SCHEMA_V1_0,
        PROFILE,
        PROFILE_V2,
    ] {
        fs::copy(package.join(path), staged.join(path))?;
    }
    output(Command::new("npm").current_dir(&staged).args([
        "version",
        "--no-git-tag-version",
        "--allow-same-version",
        "--ignore-scripts",
        version,
    ]))?;
    Ok(staged)
}

#[implements("FR-150-AC-4")]
fn check_contract(text: &str, version: &str) -> Result<()> {
    let schema: Value = serde_json::from_str(text)?;
    if schema["$id"]
        != format!("https://schemas.agent-ix.org/quire-record/{version}/CoreRecord.json")
    {
        return Err(format!("expected the CoreRecord {version} schema identifier").into());
    }
    jsonschema::draft202012::options()
        .should_validate_formats(true)
        .build(&schema)?;
    Ok(())
}

#[implements("FR-150-AC-4")]
fn check_archive(archive: &Path, version: &str) -> Result<()> {
    let read = |name: &str| {
        output(
            Command::new("tar")
                .arg("-xOzf")
                .arg(archive)
                .arg(format!("package/{name}")),
        )
    };
    let manifest: Value = serde_json::from_slice(&read("package.json")?)?;
    if manifest["name"] != "@agent-ix/quire-record"
        || manifest["version"] != version
        || manifest["tspMain"] != "main.tsp"
        || manifest["exports"]["."]["typespec"] != "./main.tsp"
        || manifest["exports"]["./CoreRecord.json"] != format!("./{SCHEMA}")
        || manifest["exports"]["./CoreRecord-1.0.0.json"] != format!("./{SCHEMA_V1_0}")
        || manifest["exports"]["./profiles/enterprise.json"] != format!("./{PROFILE}")
        || manifest["exports"]["./profiles/enterprise-2.0.0.json"] != format!("./{PROFILE_V2}")
    {
        return Err("expected the requested quire-record version and public exports".into());
    }
    if read(SCHEMA)? != CORE_RECORD.as_bytes()
        || read(SCHEMA_V1_0)? != CORE_RECORD_V1_0.as_bytes()
        || read(PROFILE)? != ENTERPRISE_PROFILE.as_bytes()
        || read(PROFILE_V2)? != ENTERPRISE_PROFILE_V2.as_bytes()
        || read("main.tsp")? != include_bytes!("../../../../packages/quire-record/main.tsp")
    {
        return Err("packed Quire record files differ from their sources".into());
    }
    check_contract(CORE_RECORD, "1.1.0")?;
    check_contract(CORE_RECORD_V1_0, "1.0.0")
}

#[implements("FR-150-AC-4")]
fn stage(version: &str, destination: &Path) -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let package = root.join("packages/quire-record");
    fs::create_dir_all(destination)?;
    let scratch = tempfile::tempdir_in(destination.canonicalize()?)?;
    check_projection(&root, &package, scratch.path(), CORE_RECORD)?;
    let package = package_to_pack(&package, scratch.path(), version)?;
    let pack = output(
        Command::new("npm")
            .current_dir(&package)
            .args(["pack", "--ignore-scripts", "--json", "--pack-destination"])
            .arg(scratch.path()),
    )?;
    let packed: Value = serde_json::from_slice(&pack)?;
    let filename = packed[0]["filename"]
        .as_str()
        .ok_or("npm pack returned no filename")?;
    let archive = scratch.path().join(filename);
    check_archive(&archive, version)?;
    fs::rename(archive, destination.join("quire-record.tgz"))?;
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [version, destination] = args.as_slice() else {
        return Err("usage: quire-record-release <version> <output-directory>".into());
    };
    stage(version, Path::new(destination))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("TC-1925", "FR-150-AC-4")]
    fn tc_1925_packs_the_checked_record_and_rejects_version_drift() {
        let destination = tempfile::tempdir().unwrap();
        let manifest: Value = serde_json::from_str(include_str!(
            "../../../../packages/quire-record/package.json"
        ))
        .unwrap();
        stage(manifest["version"].as_str().unwrap(), destination.path()).unwrap();
        let archive = destination.path().join("quire-record.tgz");
        let error = check_archive(&archive, "0.0.0").unwrap_err();
        assert!(
            error.to_string().contains("requested quire-record version"),
            "{error}"
        );
    }

    #[test]
    #[trace("TC-1926", "FR-150-AC-4", "FR-150-AC-5")]
    fn tc_1926_stages_stable_packages_without_changing_the_contract() {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/quire-record");
        let original = fs::read(source.join("package.json")).unwrap();
        for version in ["0.1.0", "0.1.1"] {
            let destination = tempfile::tempdir().unwrap();
            stage(version, destination.path()).expect("stage a stable npm version");
            let archive = destination.path().join("quire-record.tgz");
            let read = |name: &str| {
                output(
                    Command::new("tar")
                        .arg("-xOzf")
                        .arg(&archive)
                        .arg(format!("package/{name}")),
                )
                .unwrap()
            };
            let mut expected: Value = serde_json::from_slice(&original).unwrap();
            assert_eq!(expected["version"], "0.1.0");
            expected["version"] = Value::from(version);
            assert_eq!(
                serde_json::from_slice::<Value>(&read("package.json")).unwrap(),
                expected
            );
            for name in [
                SCHEMA,
                SCHEMA_V1_0,
                PROFILE,
                PROFILE_V2,
                "main.tsp",
                "README.md",
            ] {
                assert_eq!(read(name), fs::read(source.join(name)).unwrap(), "{name}");
            }
            for (name, contract) in [(SCHEMA, "1.1.0"), (SCHEMA_V1_0, "1.0.0")] {
                let schema = String::from_utf8(read(name)).unwrap();
                check_contract(&schema, contract).expect(name);
            }
            let profile: Value = serde_json::from_slice(&read(PROFILE)).unwrap();
            assert_eq!(profile["version"], "1.0.0");
            let profile: Value = serde_json::from_slice(&read(PROFILE_V2)).unwrap();
            assert_eq!(profile["version"], "2.0.0");
        }
        assert_eq!(fs::read(source.join("package.json")).unwrap(), original);
    }

    #[test]
    #[trace("TC-1926", "FR-150-AC-4", "FR-150-AC-5")]
    fn tc_1926_rejects_drift_and_inexact_or_earlier_versions() {
        let source = serde_json::json!({"version":"0.1.0"});
        for invalid in [
            "0.0.9",
            "0.1",
            "0.1.0.0",
            "0.1.0-beta",
            "0.1.0+build",
            "01.2.3",
            "latest",
            "patch",
            "--help",
            "../0.1.0",
        ] {
            assert!(
                check_release_version(&source, invalid).is_err(),
                "{invalid}"
            );
        }
        for valid in ["0.1.2", "0.2.0", "1.0.0"] {
            check_release_version(&source, valid).unwrap();
        }
        let drift = serde_json::json!({"version":"1.0.0"});
        assert!(check_release_version(&drift, "1.0.0").is_err());
        for (schema, other) in [(CORE_RECORD, "1.0.0"), (CORE_RECORD_V1_0, "1.1.0")] {
            let error = check_contract(schema, other).unwrap_err();
            assert!(error.to_string().contains("schema identifier"), "{error}");
        }
    }

    #[test]
    #[trace("TC-1925", "FR-150-AC-4")]
    fn tc_1925_rejects_a_stale_projection() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let stale = format!("{CORE_RECORD} ");
        let error = check_projection(
            &root,
            &root.join("packages/quire-record"),
            scratch.path(),
            &stale,
        )
        .unwrap_err();
        assert!(
            error
                .to_string()
                .contains("regenerated CoreRecord.json differs"),
            "{error}"
        );
    }
}
