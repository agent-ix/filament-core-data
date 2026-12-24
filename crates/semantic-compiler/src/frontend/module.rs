//! Compile the declaration records of one installed module. A declaration
//! describes an authored document, independently of the instances it models.
use crate::package_version::release_part;
use agent_ix_semantic_ir::diag::is_relative_wire_path;
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::{fs, path::Path};

mod shape;

/// The two keys below a module identity are registry and entry name.
/// Keeping them separate preserves e.g. Standard and standard.
#[derive(Debug, Serialize)]
pub struct Declarations {
    /// Admitted input for the regular generate command.
    pub ir: Value,
    /// Registry to declaration to IR display name.
    pub bindings: BTreeMap<String, BTreeMap<String, String>>,
    /// IR display names are the TypeScript and Python exports. Rust
    /// normalizes acronyms, so publish its export names independently.
    pub rust_names: BTreeMap<String, String>,
    /// Exact provider identifiers for the reachable schema-backed helpers.
    pub providers: BTreeMap<String, String>,
}

/// A staged manifest, its release version and its local schema inventory. All paths are relative
/// to the module root. Imports are resolved by exact document identifier.
pub struct Module<'a> {
    /// Raw module manifest.
    pub manifest: &'a str,
    /// Version that consumers of this module release install. The manifest
    /// carries the contract version, which other modules import.
    pub release: &'a str,
    /// Module-local schema paths and parsed documents.
    pub documents: &'a BTreeMap<String, Value>,
    /// Additional offline providers, e.g. a pinned semantic-core release.
    pub imports: &'a [Value],
}

#[derive(Deserialize)]
struct Manifest {
    version: String,
    semantic: Semantic,
    #[serde(default)]
    artifact_types: Vec<Entry>,
    #[serde(default)]
    object_types: Vec<Entry>,
}

#[derive(Deserialize)]
struct Semantic {
    package: String,
}

#[derive(Deserialize)]
struct Entry {
    name: String,
    data_schema: Option<Value>,
    body_extraction: Option<Value>,
}

#[implements("FR-155-AC-1", "FR-155-AC-3")]
fn record_from_locators(entry: &Entry) -> Result<Value, String> {
    let fields = entry
        .body_extraction
        .as_ref()
        .and_then(|value| value.pointer("/yield_pattern/match"))
        .and_then(Value::as_object)
        .filter(|fields| !fields.is_empty())
        .ok_or("missing data schema and extraction contract")?;
    let mut properties = BTreeMap::new();
    let mut required = Vec::new();
    for (key, locator) in fields {
        if !matches!(
            locator["from"].as_str(),
            Some("section_body" | "frontmatter_field")
        ) {
            return Err(format!("unsupported extraction locator {key}"));
        }
        if locator["required"] == true {
            required.push(key);
        }
        properties.insert(key, json!({"type":"string"}));
    }
    Ok(json!({"type":"object","properties":properties,"required":required}))
}

#[implements("FR-155-AC-3")]
fn record(entry: &Entry, documents: &BTreeMap<String, Value>) -> Result<(String, Value), String> {
    match &entry.data_schema {
        Some(value) if value.get("schema").is_some() => {
            let path = value["schema"]
                .as_str()
                .filter(|p| {
                    is_relative_wire_path(p)
                        && p.ends_with(".json")
                        && !p.split('/').any(|part| part.is_empty() || part == ".")
                        && value.as_object().is_some_and(|v| v.len() == 1)
                })
                .ok_or("invalid module-relative schema path")?;
            let doc = documents
                .get(path)
                .ok_or_else(|| format!("missing schema {path}"))?;
            Ok((path.to_owned(), doc.clone()))
        }
        Some(value) => Ok(("manifest.yaml".into(), value.clone())),
        None => Ok(("manifest.yaml".into(), record_from_locators(entry)?)),
    }
}

#[implements("FR-155-AC-1", "FR-155-AC-3")]
fn public_name(registry: &str, name: &str) -> Result<String, String> {
    if !name.bytes().any(|b| b.is_ascii_alphanumeric())
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(format!("invalid declaration name {name:?}"));
    }
    let mut output = String::from(registry);
    for word in name.split(['-', '_']).filter(|w| !w.is_empty()) {
        output.push_str(&word[..1].to_ascii_uppercase());
        output.push_str(&word[1..]);
    }
    Ok(output)
}

/// Read the JSON documents directly inside one schema directory. Links are
/// refused because they can leave the directory.
#[implements("FR-155-AC-3")]
pub fn schema_documents(root: &Path) -> Result<BTreeMap<String, Value>, String> {
    if root.is_symlink() {
        return Err(format!("schema directory link {}", root.display()));
    }
    let mut documents = BTreeMap::new();
    for entry in fs::read_dir(root).map_err(|e| format!("{}: {e}", root.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_none_or(|extension| extension != "json") {
            continue;
        }
        if path.is_symlink() {
            return Err(format!("schema link {}", path.display()));
        }
        let file = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("invalid file name {}", path.display()))?;
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let document = serde_json::from_slice(&bytes).map_err(|e| format!("{file}: {e}"))?;
        documents.insert(format!("schemas/{file}"), document);
    }
    Ok(documents)
}

impl Module<'_> {
    /// The record schema of each declaration, by registry and name.
    #[implements("FR-155-AC-3")]
    pub fn record_schemas(&self) -> Result<BTreeMap<String, BTreeMap<String, Value>>, String> {
        let manifest: Manifest =
            yaml_serde::from_str(self.manifest).map_err(|e| format!("manifest.yaml: {e}"))?;
        [
            ("artifact_types", manifest.artifact_types),
            ("object_types", manifest.object_types),
        ]
        .into_iter()
        .map(|(registry, entries)| {
            let schemas = entries
                .into_iter()
                .map(|entry| {
                    let (_, schema) = record(&entry, self.documents)
                        .map_err(|e| format!("manifest.yaml/{registry} ({}): {e}", entry.name))?;
                    Ok((entry.name, schema))
                })
                .collect::<Result<_, String>>()?;
            Ok((registry.to_owned(), schemas))
        })
        .collect()
    }

    /// Resolve both registries and lower their transitive schema graph.
    /// No filesystem or network resolution occurs during this operation.
    #[implements(
        "FR-155-AC-1",
        "FR-155-AC-2",
        "FR-155-AC-3",
        "FR-155-AC-4",
        "FR-155-AC-9",
        "FR-155-AC-10"
    )]
    pub fn lower(&self) -> Result<Declarations, String> {
        if release_part(self.release).as_deref() != Some(self.release) {
            return Err(format!(
                "release version {:?} is not three dot-separated numbers",
                self.release
            ));
        }
        let manifest: Manifest =
            yaml_serde::from_str(self.manifest).map_err(|e| format!("manifest.yaml: {e}"))?;
        let package = manifest.semantic.package;
        let source = format!("ix://{package}");
        let mut graph = shape::Graph::new(&source, self.documents, self.imports)?;
        let mut bindings = BTreeMap::new();
        let mut names = BTreeSet::new();
        let mut rust_names = BTreeMap::new();
        for (registry, prefix, entries) in [
            ("artifact_types", "Artifact", manifest.artifact_types),
            ("object_types", "Object", manifest.object_types),
        ] {
            let mut index = BTreeMap::new();
            for (at, entry) in entries.into_iter().enumerate() {
                let locus = format!("manifest.yaml/{registry}/{at} ({})", entry.name);
                let name = public_name(prefix, &entry.name).map_err(|e| format!("{locus}: {e}"))?;
                let rust_name = crate::rust_serde::names::derive(
                    &name,
                    &format!("{source}/{name}"),
                    crate::rust_serde::names::NameCase::Pascal,
                )
                .map_err(|e| format!("{locus}: {e:?}"))?;
                rust_names.insert(name.clone(), rust_name.clone());
                if !names.insert(rust_name) {
                    return Err(format!("{locus}: duplicate native name {name}"));
                }
                let (path, doc) =
                    record(&entry, self.documents).map_err(|e| format!("{locus}: {e}"))?;
                // Resolve typed fields first so malformed or missing references
                // retain their property path. Also check validation-only links
                // before admitting the binding.
                graph
                    .record(&name, &path, &doc)
                    .map_err(|e| format!("{locus}: {e}"))?;
                graph
                    .check_links(&doc)
                    .map_err(|e| format!("{locus}: {path}: {e}"))?;
                index.insert(entry.name, name);
            }
            bindings.insert(registry.to_owned(), index);
        }
        if names.is_empty() {
            return Err("manifest.yaml: empty declaration registries".into());
        }
        let (types, providers) = graph.finish();
        let ir = json!({
            "contractVersion":"2.0.0","canonicalization":{"algorithm":"rfc8785-v1"},
            "source":{"identity":source,"version":manifest.version,"dialect":"spec-bundle"},
            "package":{"identity":package,"version":self.release,"mappingVersions":[],"profileVersions":[]},
            "occurrences":[],"extensions":[],"constructs":[],"types":types
        });
        let checked = crate::read_ir(ir.to_string().as_bytes(), crate::ImportedExports::Unknown)
            .map_err(|e| e.to_string())?;
        if let Some(finding) = checked.diagnostics().iter().find(|f| f.blocking) {
            return Err(format!(
                "{} {}: {}",
                finding.code, finding.pointer, finding.message
            ));
        }
        Ok(Declarations {
            ir,
            bindings,
            rust_names,
            providers,
        })
    }
}
