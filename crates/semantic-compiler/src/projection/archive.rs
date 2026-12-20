use super::{digest, invalid, text, Failure, Output, Request, Result};
use crate::sysml;
use crate::targets::GENERATED_SOURCE_LICENSE;
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

const SYSAND: &str = "0.2.1";
const LICENSE: &[u8] = include_bytes!("../../../../LICENSE");

fn license_member() -> String {
    format!("LICENSES/{GENERATED_SOURCE_LICENSE}.txt")
}

#[implements("FR-151-AC-9", "FR-151-AC-10")]
fn invoke(directory: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let result = Command::new("sysand")
        .current_dir(directory)
        .arg("--no-config")
        .args(args)
        .output()
        .map_err(|e| Failure::Unavailable(format!("sysand {SYSAND}: {e}")))?;
    if !result.status.success() {
        return Err(invalid(format!(
            "sysand {}: {}",
            args[0],
            String::from_utf8_lossy(&result.stderr)
        )));
    }
    Ok(result.stdout)
}

#[implements("FR-151-AC-9", "FR-151-AC-11")]
fn verify(directory: &Path, project: &Value, index: &Value, expected: &[u8]) -> Result<Value> {
    let read = |file: &str| -> Result<Value> {
        Ok(serde_json::from_slice(&fs::read(directory.join(file))?)?)
    };
    let details = read(".project.json")?;
    let metadata = read(".meta.json")?;
    let mut files = fs::read_dir(directory)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    files.sort_unstable();
    if &details != project
        || &metadata["index"] != index
        || metadata["checksum"]
            != json!({"model.sysml":{"algorithm":"SHA256","value":digest(expected)}})
        || fs::read(directory.join("model.sysml"))? != expected
        || files != [".meta.json", ".project.json", "LICENSES", "model.sysml"]
        || fs::read_dir(directory.join("LICENSES"))?.count() != 1
        || fs::read(directory.join(license_member()))? != LICENSE
    {
        return Err(invalid(
            "Sysand read-back disagrees with selected package, members or checksums",
        ));
    }
    Ok(json!({"project":details,"metadata":metadata}))
}

#[implements("FR-151-AC-9", "FR-151-AC-11")]
pub(super) fn package(req: &Request<'_>, ir: &Json, selected: &Value) -> Result<Output> {
    if req.fixture["project"]["license"] != GENERATED_SOURCE_LICENSE {
        return Err(invalid(format!(
            "fixture.project.license must be {GENERATED_SOURCE_LICENSE}"
        )));
    }
    let source = &req.raw["source"];
    let package = &source["package"];
    let identity = text(package, "identity")?;
    let (publisher, name) = identity
        .split_once('/')
        .ok_or_else(|| invalid("package requires publisher/name"))?;
    let version = text(package, "version")?;
    let project = json!({"publisher":publisher,"name":name,"version":version,"license":GENERATED_SOURCE_LICENSE});
    let index = json!({(sysml::short_name(identity)):"model.sysml"});
    for field in super::list(selected, "fields")? {
        if req.fields.get(text(field, "identity")?).copied() != Some(text(field, "name")?) {
            return Err(invalid("SysML packaging requires unchanged field names"));
        }
    }
    if req.raw["profile"]["roundTrip"] != "one-way"
        || req.raw["profile"]["authority"] != "derived-projection"
        || req.fixture["project"] != project
        || req.fixture["index"] != index
    {
        return Err(invalid(
            "SysML requires matching project, index and one-way derived authority",
        ));
    }
    let rendered = sysml::project(ir);
    let file = rendered
        .file
        .ok_or_else(|| invalid("SysML projection refused"))?;
    if file.semantic_identities != [req.export] || rendered.diagnostics.iter().any(|d| d.blocking) {
        return Err(invalid(
            "SysML output set must contain only the selected export",
        ));
    }
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let staging = root.join("staged");
    let actual = invoke(root, &["--version"])?;
    if String::from_utf8_lossy(&actual).trim() != format!("sysand {SYSAND}") {
        return Err(Failure::Unavailable(format!("expected sysand {SYSAND}")));
    }
    invoke(
        root,
        &[
            "init",
            "--name",
            name,
            "--publisher",
            publisher,
            "--version",
            version,
            "--license",
            GENERATED_SOURCE_LICENSE,
            "staged",
        ],
    )?;
    fs::create_dir(staging.join("LICENSES"))?;
    fs::write(staging.join(license_member()), LICENSE)?;
    fs::write(staging.join(file.path), &file.text)?;
    invoke(&staging, &["include", file.path])?;
    invoke(&staging, &["build", "../model.kpar"])?;
    invoke(
        root,
        &[
            "clone",
            "--no-index",
            "--no-deps",
            "--path",
            "model.kpar",
            "--target",
            "checked",
        ],
    )?;
    let evidence = verify(
        &root.join("checked"),
        &project,
        &index,
        file.text.as_bytes(),
    )?;
    let mut out = Output::new(
        "model.kpar",
        fs::read(root.join("model.kpar"))?,
        json!({"sysand":SYSAND,"sysml":sysml::VERSION}),
    );
    out.evidence = evidence;
    for diagnostic in rendered.diagnostics {
        let field = source
            .pointer(&diagnostic.pointer)
            .ok_or_else(|| invalid("unresolved source loss"))?;
        out.losses.push(json!({"identity":text(field,"identity")?,"source":field["origin"]["source"],"reason":diagnostic.message}));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;
    #[trace("FR-151-AC-9", "FR-151-AC-11", "TC-2496")]
    #[test]
    fn projection_stale_metadata_fails_readback() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path();
        let project = json!({"publisher":"sample","name":"example","version":"1.0.0","license":GENERATED_SOURCE_LICENSE});
        let index = json!({"Example":"model.sysml"});
        fs::write(path.join(".project.json"), project.to_string()).unwrap();
        fs::write(path.join("model.sysml"), b"text").unwrap();
        fs::create_dir(path.join("LICENSES")).unwrap();
        let member = path.join(license_member());
        fs::write(&member, LICENSE).unwrap();
        let metadata = json!({"index":index,"checksum":{"model.sysml":{"algorithm":"SHA256","value":digest(b"text")}}});
        let check = || verify(path, &project, &index, b"text");
        assert!(check().is_err());
        fs::write(path.join(".meta.json"), metadata.to_string()).unwrap();
        check().unwrap();
        let mut stale_project = project.clone();
        stale_project["license"] = json!("AGPL-3.0-only");
        fs::write(path.join(".project.json"), stale_project.to_string()).unwrap();
        assert!(check().is_err());
        fs::write(path.join(".project.json"), project.to_string()).unwrap();
        fs::write(&member, b"wrong license bytes").unwrap();
        assert!(check().is_err());
        fs::write(&member, LICENSE).unwrap();
        let retired_member = path.join("LICENSES/AGPL-3.0-only.txt");
        fs::rename(&member, &retired_member).unwrap();
        assert!(check().is_err());
        fs::rename(retired_member, &member).unwrap();
        for key in ["index", "checksum"] {
            let mut stale = metadata.clone();
            stale[key] = json!({});
            fs::write(path.join(".meta.json"), stale.to_string()).unwrap();
            assert!(check().is_err());
        }
        fs::write(path.join(".meta.json"), metadata.to_string()).unwrap();
        fs::write(path.join("unexpected.sysml"), b"other").unwrap();
        assert!(check().is_err());
    }
}
