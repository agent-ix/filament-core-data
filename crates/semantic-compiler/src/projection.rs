//! Local representation qualification. Only validated sets reach the destination.
use crate::{embedded_schema, read_ir, ImportedExports};
use agent_ix_semantic_schema::{COMMON, MAPPING, PROFILE};
use ix_trace_rs::implements;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

mod archive;
mod mapped;
mod official;
mod sdk;

type Result<T> = std::result::Result<T, Failure>;

#[derive(Debug)]
enum Failure {
    Invalid(String),
    Unsupported(String),
    Unavailable(String),
}
impl Failure {
    fn response(self) -> Value {
        let (state, reason) = match self {
            Self::Invalid(s) => ("invalid", s),
            Self::Unsupported(s) => ("unsupported", s),
            Self::Unavailable(s) => ("unavailable", s),
        };
        json!({"state":state,"files":[],"diagnostics":[{"blocking":true,"message":reason}]})
    }
}
impl From<std::io::Error> for Failure {
    fn from(e: std::io::Error) -> Self {
        Self::Invalid(e.to_string())
    }
}
impl From<serde_json::Error> for Failure {
    fn from(e: serde_json::Error) -> Self {
        Self::Invalid(e.to_string())
    }
}
fn invalid(reason: impl Into<String>) -> Failure {
    Failure::Invalid(reason.into())
}
fn text<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| invalid(format!("missing or invalid {key}")))
}
fn list<'a>(v: &'a Value, key: &str) -> Result<&'a [Value]> {
    v[key]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| invalid(format!("expected array {key}")))
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

struct Output {
    files: BTreeMap<&'static str, Vec<u8>>,
    tools: Value,
    evidence: Value,
    losses: Vec<Value>,
}
impl Output {
    fn new(path: &'static str, bytes: Vec<u8>, tools: Value) -> Self {
        Self {
            files: BTreeMap::from([(path, bytes)]),
            tools,
            evidence: json!({}),
            losses: vec![],
        }
    }
}
struct Request<'a> {
    raw: &'a Value,
    format: &'a str,
    export: &'a str,
    mapping: &'a Value,
    fixture: &'a Value,
    fields: BTreeMap<&'a str, &'a str>,
}

impl<'a> Request<'a> {
    #[implements("FR-151-AC-1")]
    fn admit(raw: &'a Value) -> Result<Self> {
        let format = text(raw, "format")?;
        text(raw, "targetVersion")?;
        text(raw, "boundary")?;
        let export = text(raw, "export")?;
        let fixture = &raw["fixture"];
        if fixture.as_object().is_none_or(|m| m.is_empty()) {
            return Err(invalid("compatibility fixture required"));
        }
        let mapping = &raw["mapping"];
        let profile = &raw["profile"];
        for (name, schema, input) in [("profile", PROFILE, profile), ("mapping", MAPPING, mapping)]
        {
            let validator = embedded_schema::validator(schema, &[COMMON]).map_err(invalid)?;
            validator
                .validate(input)
                .map_err(|e| invalid(format!("{name} {}: {e}", e.instance_path())))?;
        }
        let transformation = &mapping["transformation"];
        // None of these forward adapters implements an inverse transformation.
        match (format, text(profile, "roundTrip")?) {
            (_, "one-way") | ("markdown" | "arrow" | "avro", "declared-lossy") => {}
            _ => return Err(invalid("unsupported round-trip claim for this projection")),
        }
        if !matches!(
            profile["authority"].as_str(),
            Some("derived-projection" | "compatibility-bridge")
        ) && !(format == "markdown" && profile["authority"] == "authored-representation")
        {
            return Err(invalid("projection cannot take source authority"));
        }
        if mapping["representation"] != format
            || mapping["sourceType"] != export
            || transformation["kind"] != "projection"
            || transformation["purity"] != "pure"
            || transformation["deterministic"] != true
            || transformation["selectedIdentities"] != json!([export])
            || transformation["preservation"] != profile["roundTrip"]
        {
            return Err(invalid(
                "mapping must select this export, representation and round trip",
            ));
        }
        let mut fields = BTreeMap::new();
        let mut targets = BTreeSet::new();
        for pair in list(mapping, "correspondences")? {
            let id = text(pair, "sourceIdentity")?;
            let locus = text(pair, "targetLocus")?;
            if fields.insert(id, locus).is_some() || !targets.insert(locus) {
                return Err(invalid("duplicate mapping identity or target locus"));
            }
        }
        Ok(Self {
            raw,
            format,
            export,
            mapping,
            fixture,
            fields,
        })
    }

    #[implements("FR-151-AC-1", "FR-151-AC-2")]
    fn render(&self) -> Result<Output> {
        let source = &self.raw["source"];
        let package = &source["package"];
        for (key, version) in [
            ("mappingVersions", &self.mapping["version"]),
            ("profileVersions", &self.raw["profile"]["version"]),
        ] {
            if !list(package, key)?.contains(version) {
                return Err(invalid(format!("unbound {key}")));
            }
        }
        if matches!(self.format, "json" | "protobuf") {
            return official::emit(self);
        }
        let ir = read_ir(&serde_json::to_vec(source)?, ImportedExports::Unknown)
            .map_err(|e| invalid(e.to_string()))?;
        if let Some(diag) = ir.diagnostics().iter().find(|d| d.blocking) {
            return Err(invalid(format!(
                "source {}: {}",
                diag.pointer, diag.message
            )));
        }
        let definitions = list(source, "types")?;
        let selected = definitions
            .iter()
            .find(|d| d["identity"] == self.export)
            .ok_or_else(|| invalid("unknown source export"))?;
        let mut omitted = vec![];
        let mut matched = 0;
        for field in list(selected, "fields")? {
            let identity = text(field, "identity")?;
            if self.fields.contains_key(identity) {
                matched += 1;
            } else {
                omitted.push(json!({"identity":identity,"source":field["origin"]["source"]}));
            }
        }
        if matched != self.fields.len() {
            return Err(invalid("unresolved source field in mapping"));
        }
        let mut output = match self.format {
            "markdown" => mapped::markdown(self)?,
            "arrow" | "csv" | "tsv" | "parquet" => mapped::tabular(self, definitions, selected)?,
            "avro" => mapped::avro(self, selected, definitions, ir.document())?,
            "kpar" if omitted.is_empty() => archive::package(self, ir.document(), selected)?,
            "kpar" => return Err(invalid("SysML project mapping cannot omit package members")),
            _ => {
                return Err(Failure::Unsupported(format!(
                    "unsupported representation {}",
                    self.format
                )))
            }
        };
        output.losses.extend(omitted);
        Ok(output)
    }

    #[implements("FR-151-AC-1", "FR-151-AC-2")]
    fn qualify(&self, root: &Path) -> Result<Value> {
        let output = self.render()?;
        let profile = &self.raw["profile"];
        let allowed = list(profile, "allowedOmissions")?;
        let declared = self.mapping["transformation"]["omittedIdentities"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let lost = &output.losses;
        if declared.len() != lost.len()
            || lost
                .iter()
                .any(|l| !allowed.contains(&l["identity"]) || !declared.contains(&l["identity"]))
        {
            return Err(invalid(
                "loss differs from declared and permitted omissions",
            ));
        }
        if !lost.is_empty()
            && (!matches!(text(profile, "roundTrip")?, "one-way" | "declared-lossy")
                || !matches!(
                    text(profile, "authority")?,
                    "derived-projection" | "compatibility-bridge"
                ))
        {
            return Err(invalid(
                "lossy results cannot claim canonical authority or a lossless round trip",
            ));
        }
        let files: Vec<Value> = output.files.iter().map(|(path, bytes)| {
            json!({"path":path, "sha256":digest(bytes), "raw":path.starts_with("raw-")})
        }).collect();
        let manifest = json!({
            "state": if lost.is_empty() { "success" } else { "lossy" },
            "format": self.format,
            "targetVersion": self.raw["targetVersion"],
            "boundary": self.raw["boundary"],
            "sourceFingerprint": digest(&serde_json::to_vec(&self.raw["source"])?),
            "sourcePackage": self.raw["source"]["package"],
            "export": self.export,
            "mapping": self.mapping,
            "profile": profile,
            "authority": profile["authority"],
            "roundTrip": profile["roundTrip"],
            "allowedOmissions": allowed,
            "losses": lost,
            "provenance": self.mapping["correspondences"],
            "tools": output.tools,
            "evidence": output.evidence,
            "files": files,
        });
        replace(root, &output.files, &manifest)?;
        Ok(manifest)
    }
}

#[implements("FR-151-AC-10")]
fn check_existing(root: &Path) -> Result<()> {
    if !root.symlink_metadata()?.is_dir() {
        return Err(invalid("destination must be a directory"));
    }
    let mut paths = BTreeSet::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            return Err(invalid("unexpected non-file at destination"));
        }
        paths.insert(entry.file_name());
    }
    if paths.is_empty() {
        return Ok(());
    }
    let manifest = root.join("projection.json");
    if !paths.remove(std::ffi::OsStr::new("projection.json")) {
        return Err(invalid("destination has unrelated files"));
    }
    let old: Value = serde_json::from_slice(&fs::read(manifest)?)?;
    for row in list(&old, "files")? {
        let path = text(row, "path")?;
        if !paths.remove(std::ffi::OsStr::new(path))
            || row["sha256"] != digest(&fs::read(root.join(path))?)
        {
            return Err(invalid("previous output set changed"));
        }
    }
    if !paths.is_empty() {
        return Err(invalid("destination has unrelated files"));
    }
    Ok(())
}

#[implements("FR-151-AC-10")]
fn replace(root: &Path, files: &BTreeMap<&str, Vec<u8>>, manifest: &Value) -> Result<()> {
    let parent = root
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let work = tempfile::tempdir_in(parent)?;
    let next = work.path().join("next");
    fs::create_dir(&next)?;
    for (path, bytes) in files {
        fs::write(next.join(path), bytes)?;
    }
    fs::write(
        next.join("projection.json"),
        serde_json::to_vec_pretty(manifest)?,
    )?;
    let prior = work.path().join("previous");
    if root.try_exists()? {
        check_existing(root)?;
        fs::rename(root, &prior)?;
    }
    if let Err(error) = fs::rename(next, root) {
        if prior.exists() && fs::rename(&prior, root).is_err() {
            let preserved = work.keep();
            return Err(invalid(format!(
                "failed to install {error}, prior output kept in {}",
                preserved.display()
            )));
        }
        return Err(error.into());
    }
    Ok(())
}

/// Projects one selected export, returning the manifest or a blocking refusal.
#[implements("FR-151-AC-1", "FR-151-AC-10")]
pub fn project(request: &Value, root: &Path) -> Value {
    Request::admit(request)
        .and_then(|r| r.qualify(root))
        .unwrap_or_else(Failure::response)
}
