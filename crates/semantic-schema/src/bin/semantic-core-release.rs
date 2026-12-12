//! Stage and validate the npm release of the current semantic-core TypeSpec source.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use ix_trace_rs::implements;
use serde_json::Value;

const PACKAGE: &str = "@agent-ix/semantic-core";
const SCHEMA_BASE: &str = "https://schemas.agent-ix.org/semantic-core/";

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn run(command: &mut Command) -> Result<()> {
    let status = command.status()?;
    if !status.success() {
        return Err(invalid(format!("{command:?} exited with {status}")).into());
    }
    Ok(())
}

fn json(path: &Path) -> Result<Value> {
    serde_json::from_slice(&fs::read(path)?)
        .map_err(|error| invalid(format!("{}: {error}", path.display())).into())
}

fn schema_version(version: &str) -> Result<&str> {
    let parts: Vec<_> = version.split('.').collect();
    if parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty()
                || (part.len() > 1 && part.starts_with('0'))
                || !part.bytes().all(|byte| byte.is_ascii_digit())
        })
    {
        return Err(invalid(format!(
            "expected an exact major.minor.patch version: {version}"
        ))
        .into());
    }
    Ok(version)
}

fn release_source(source: &str, current: &str, release: &str) -> Result<String> {
    let old = format!("@jsonSchema(\"{SCHEMA_BASE}{current}/\")");
    if source.matches(&old).count() != 1 {
        return Err(invalid(format!("expected one package namespace annotation {old}")).into());
    }
    let new = format!("@jsonSchema(\"{SCHEMA_BASE}{release}/\")");
    Ok(source.replacen(&old, &new, 1))
}

fn check_refs(node: &Value, ids: &BTreeSet<&str>, filename: &str) -> Result<()> {
    match node {
        Value::Object(entries) => {
            for (key, child) in entries {
                if key == "$ref" {
                    let reference = child
                        .as_str()
                        .ok_or_else(|| invalid(format!("{filename}: a $ref must be a string")))?;
                    let id = reference.split('#').next().unwrap_or("");
                    if !id.is_empty() && !ids.contains(id) {
                        return Err(
                            invalid(format!("{filename}: unresolved $ref {reference}")).into()
                        );
                    }
                } else {
                    check_refs(child, ids, filename)?;
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                check_refs(item, ids, filename)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[implements("FR-033-AC-5")]
fn validate_package(root: &Path, version: &str) -> Result<()> {
    let manifest = json(&root.join("package.json"))?;
    if manifest["name"].as_str() != Some(PACKAGE) || manifest["version"].as_str() != Some(version) {
        return Err(invalid(format!("expected package {PACKAGE}@{version}")).into());
    }
    if root.join("relation-carrier").exists() {
        return Err(
            invalid("the default package includes the independent relationship carrier").into(),
        );
    }
    let source = fs::read_to_string(root.join("main.tsp"))?;
    release_source(&source, version, version)?;
    let inventory = json(&root.join("inventory.json"))?;
    let mut expected = BTreeSet::new();
    for group in ["models", "unions", "wireUnions", "enums", "scalars"] {
        let names = inventory[group]
            .as_array()
            .ok_or_else(|| invalid(format!("invalid declaration inventory group {group}")))?;
        for name in names {
            let name = name
                .as_str()
                .ok_or_else(|| invalid(format!("non-string declaration in {group}")))?;
            expected.insert(format!("{name}.json"));
        }
    }
    let mut schemas = BTreeMap::new();
    for entry in fs::read_dir(root.join("generated/json-schema"))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let schema = json(&entry.path())?;
        let id = format!("{SCHEMA_BASE}{version}/{name}");
        if schema["$id"].as_str() != Some(id.as_str()) {
            return Err(invalid(format!("{name}: expected $id {id}")).into());
        }
        schemas.insert(name, schema);
    }
    if schemas.keys().ne(expected.iter()) {
        return Err(
            invalid("packed schema filenames differ from the declaration inventory").into(),
        );
    }
    let selected_ids = schemas
        .values()
        .filter_map(|schema| schema["$id"].as_str())
        .collect();
    for (name, schema) in &schemas {
        check_refs(schema, &selected_ids, name)?;
    }
    Ok(())
}

#[implements("FR-033-AC-5")]
fn stage(root: &Path, version: &str, destination: &Path) -> Result<PathBuf> {
    let version = schema_version(version)?;
    fs::create_dir_all(destination)?;
    let destination = destination.canonicalize()?;
    let scratch = tempfile::tempdir_in(&destination)?;
    let packages = scratch.path().join("packages");
    fs::create_dir(&packages)?;
    run(Command::new("cp")
        .arg("-R")
        .arg(root.join("packages/semantic-core"))
        .arg(&packages))?;
    std::os::unix::fs::symlink(
        root.join("node_modules"),
        scratch.path().join("node_modules"),
    )?;

    let package = packages.join("semantic-core");
    let manifest = json(&package.join("package.json"))?;
    let current = manifest["version"]
        .as_str()
        .ok_or_else(|| invalid("package.json declares no current package version"))?;
    let source = package.join("main.tsp");
    fs::write(
        &source,
        release_source(&fs::read_to_string(&source)?, current, version)?,
    )?;
    run(Command::new("npm").current_dir(&package).args([
        "version",
        "--no-git-tag-version",
        "--allow-same-version",
        version,
    ]))?;
    run(Command::new("node")
        .arg(package.join("scripts/generate.mjs"))
        .current_dir(scratch.path()))?;
    run(Command::new("npm")
        .current_dir(&package)
        .args(["pack", "--ignore-scripts", "--pack-destination"])
        .arg(scratch.path()))?;

    let archive_name = format!("agent-ix-semantic-core-{version}.tgz");
    let archive = scratch.path().join(&archive_name);
    let unpacked = scratch.path().join("unpacked");
    fs::create_dir(&unpacked)?;
    run(Command::new("tar")
        .arg("-xzf")
        .arg(&archive)
        .arg("-C")
        .arg(&unpacked))?;
    validate_package(&unpacked.join("package"), version)?;
    let output = destination.join(archive_name);
    fs::rename(archive, &output)?;
    Ok(output)
}

fn execute() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [version, destination] = args.as_slice() else {
        return Err(invalid("usage: semantic-core-release <version> <output-directory>").into());
    };
    let version = version
        .to_str()
        .ok_or_else(|| invalid("version is not UTF-8"))?;
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let artifact = stage(&root, version, Path::new(destination))?;
    println!("Validated {PACKAGE}@{version}: {}", artifact.display());
    Ok(())
}

fn main() -> ExitCode {
    match execute() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("semantic-core-release: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;
    use serde_json::json;

    #[test]
    #[trace("TC-1914", "FR-033-AC-5")]
    fn tc_1914_stages_only_the_package_namespace_at_a_new_version() {
        let annotation = format!("@jsonSchema(\"{SCHEMA_BASE}0.4.4/\")");
        let source = format!("{annotation}\nnamespace Core;\n");
        let staged = release_source(&source, "0.4.4", "0.4.5").unwrap();
        assert_eq!(
            staged,
            format!("@jsonSchema(\"{SCHEMA_BASE}0.4.5/\")\nnamespace Core;\n")
        );
        assert!(release_source(&source, "0.4.3", "0.4.5").is_err());
        assert!(schema_version("../0.4.5").is_err());
    }

    #[test]
    #[trace("TC-1914", "FR-033-AC-5")]
    fn tc_1914_requires_packed_schemas_to_match_the_manifest_version_and_references() {
        let root = tempfile::tempdir().unwrap();
        let generated = root.path().join("generated/json-schema");
        fs::create_dir_all(&generated).unwrap();
        let write_json = |path, value: Value| {
            fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
        };
        write_json(
            root.path().join("package.json"),
            json!({"name": PACKAGE, "version": "0.4.5"}),
        );
        write_json(
            root.path().join("inventory.json"),
            json!({"models": ["Field", "Type"], "unions": [], "wireUnions": [], "enums": [], "scalars": []}),
        );
        fs::write(
            root.path().join("main.tsp"),
            format!("@jsonSchema(\"{SCHEMA_BASE}0.4.5/\")"),
        )
        .unwrap();
        let expected_type = format!("{SCHEMA_BASE}0.4.5/Type.json");
        let field = generated.join("Field.json");
        let write_field = |reference: &str| {
            write_json(
                field.clone(),
                json!({"$id": format!("{SCHEMA_BASE}0.4.5/Field.json"),"properties":{"kind":{"$ref":reference}}}),
            );
        };
        write_json(
            generated.join("Type.json"),
            json!({"$id": expected_type,"type":"string"}),
        );
        write_field(&expected_type);
        validate_package(root.path(), "0.4.5").unwrap();

        write_field(&format!("{SCHEMA_BASE}0.4.4/Type.json"));
        let error = validate_package(root.path(), "0.4.5").unwrap_err();
        assert!(error.to_string().contains("Field.json: unresolved $ref"));
        write_field(&expected_type);
        write_json(
            generated.join("Type.json"),
            json!({"$id": format!("{SCHEMA_BASE}0.4.4/Type.json")}),
        );
        let error = validate_package(root.path(), "0.4.5").unwrap_err();
        assert!(error.to_string().contains("Type.json: expected $id"));
    }
}
