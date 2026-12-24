//! Filesystem and admission stages for native package resolution.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use agent_ix_semantic_ir::diag::is_semantic_identity;
use agent_ix_semantic_ir::json::positions::Position;
use agent_ix_semantic_ir::json::{to_canonical_string, Json, ReadLimits};
use ix_trace_rs::implements;
use serde_json::Value;

use crate::package_document::{
    admit_document, DocumentKind, PackageDocument, PackageDocumentError,
};
use crate::package_files::{PackageFileError, PackageFiles};
use crate::package_graph::{collect_selection, SelectionError};

mod profile;
pub use profile::{select_profile, SelectedProfile};

const MANIFEST: &str = "package-manifest.json";

/// A native package resolution failure and its context.
#[derive(Debug)]
pub enum ResolveError {
    /// A declared file or directory was refused by the bounded filesystem layer.
    File(PackageFileError),
    /// A package, profile or mapping document did not validate.
    Document {
        /// The authored package-relative path.
        path: String,
        /// The wire identity of the document providing the location.
        source_identity: String,
        /// The document-specific diagnostic code.
        code: &'static str,
        /// Schema or parsing details.
        error: PackageDocumentError,
    },
    /// The requested package versions could not form one graph.
    Selection(SelectionError),
    /// The selected packages do not satisfy the import and export rules.
    Graph {
        /// Version selection and cycle failures.
        selection: Vec<SelectionError>,
        /// Invalid imports and duplicate exports in reachable manifests.
        findings: Vec<PackageGraphFinding>,
    },
}

impl fmt::Display for ResolveError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(error) => write!(out, "cannot read package inputs: {error:?}"),
            Self::Document { path, error, .. } => match error {
                PackageDocumentError::Invalid(findings) => {
                    for (index, finding) in findings.iter().enumerate() {
                        if index > 0 {
                            out.write_str("\n")?;
                        }
                        write!(
                            out,
                            "{} {path}:{}:{} {}",
                            finding.code,
                            finding.position.line,
                            finding.position.column,
                            finding.message
                        )?;
                    }
                    Ok(())
                }
                _ => write!(out, "{path}: {error:?}"),
            },
            Self::Selection(error) => write!(out, "{} {error:?}", error.code()),
            Self::Graph {
                selection,
                findings,
            } => {
                for error in selection {
                    writeln!(out, "{} {error:?}", error.code())?;
                }
                for finding in findings {
                    writeln!(
                        out,
                        "{} ix://{}/source/{} {}:{}:{} {}",
                        finding.code,
                        finding.package,
                        finding.source,
                        finding.path,
                        finding.position.line,
                        finding.position.column,
                        finding.message
                    )?;
                }
                Ok(())
            }
        }
    }
}

fn document_error(
    path: &str,
    kind: DocumentKind,
    package: &str,
    error: PackageDocumentError,
) -> ResolveError {
    ResolveError::Document {
        path: path.to_owned(),
        source_identity: format!("ix://{package}/source/{}", kind.source_name()),
        code: kind.diagnostic_code(),
        error,
    }
}

/// One located defect in a selected package manifest.
#[derive(Debug)]
pub struct PackageGraphFinding {
    /// Stable compiler diagnostic code.
    pub code: &'static str,
    /// Owning package identity.
    pub package: String,
    /// The package-relative path.
    pub path: String,
    /// The source identity suffix.
    pub source: &'static str,
    /// RFC 6901 pointer in the authored document.
    pub pointer: String,
    /// Source coordinates of that pointer.
    pub position: Position,
    /// The invalid requirement or conflicting declaration.
    pub message: String,
}

fn finding(
    document: &PackageDocument<'_>,
    package: &str,
    pointer: String,
    code: &'static str,
    message: String,
) -> PackageGraphFinding {
    PackageGraphFinding {
        position: document.locate(&pointer),
        code,
        package: package.to_owned(),
        path: MANIFEST.to_owned(),
        source: "manifest",
        pointer,
        message,
    }
}

/// A selected manifest and the checked package root from which it was read.
#[derive(Debug)]
pub struct ResolvedPackage {
    /// Package identity.
    pub identity: String,
    /// Exact manifest version.
    pub version: String,
    /// The bounded package source directory.
    pub files: PackageFiles,
    /// Schema-checked package manifest.
    pub manifest: Value,
}

impl ResolvedPackage {
    /// Package-root-relative paths from the admitted manifest's source roots.
    pub fn source_files(&self) -> Result<Vec<PathBuf>, PackageFileError> {
        self.files.source_files(
            rows(&self.manifest, "sourceRoots")
                .iter()
                .filter_map(Value::as_str)
                .map(Path::new),
        )
    }
}

/// The selected native graph, before profile and mapping selection.
#[derive(Debug)]
pub struct ResolvedPackages {
    /// Package entries in identity order.
    pub packages: Vec<ResolvedPackage>,
    /// Index of the declared root in `packages`.
    pub root: usize,
    root_text: String,
}

impl ResolvedPackages {
    /// Type identities exported by resolved imported manifests. The root
    /// package's own exports are not among them: a target equal to one is
    /// provided by no import.
    #[implements("FR-050-AC-19")]
    pub fn imported_exports(&self) -> HashSet<String> {
        self.packages
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != self.root)
            .flat_map(|(_, package)| package.manifest["exports"].as_array().into_iter().flatten())
            .filter_map(|export| export["typeIdentity"].as_str().map(str::to_owned))
            .collect()
    }

    /// Canonical direct evidence of the resolved package graph.
    #[implements("FR-048-AC-3", "FR-048-AC-4", "FR-048-AC-7")]
    pub fn canonical_graph(&self, contract_version: &str, profile: Option<&str>) -> String {
        let packages = self
            .packages
            .iter()
            .map(|package| {
                Json::Object(vec![
                    ("identity".to_owned(), Json::Str(package.identity.clone())),
                    ("version".to_owned(), Json::Str(package.version.clone())),
                    (
                        "imports".to_owned(),
                        collect_identities(rows(&package.manifest, "imports"), "packageIdentity"),
                    ),
                    (
                        "exports".to_owned(),
                        collect_identities(rows(&package.manifest, "exports"), "typeIdentity"),
                    ),
                ])
            })
            .collect();
        to_canonical_string(&Json::Object(vec![
            (
                "rootPackage".to_owned(),
                Json::Str(self.packages[self.root].identity.clone()),
            ),
            (
                "contractVersion".to_owned(),
                Json::Str(contract_version.to_owned()),
            ),
            (
                "profile".to_owned(),
                profile.map_or(Json::Null, |name| Json::Str(name.to_owned())),
            ),
            ("packages".to_owned(), Json::Array(packages)),
        ]))
    }
}

fn collect_identities(rows: &[Value], key: &str) -> Json {
    let unique = rows
        .iter()
        .filter_map(|row| row[key].as_str())
        .collect::<BTreeSet<_>>();
    Json::Array(
        unique
            .into_iter()
            .map(|identity| Json::Str(identity.to_owned()))
            .collect(),
    )
}

/// Resolves the root manifest and its reachable candidates in search-path order.
pub fn resolve_packages(
    root: &Path,
    search_paths: &[PathBuf],
    limits: ReadLimits,
    max_nodes: usize,
) -> Result<ResolvedPackages, ResolveError> {
    let root_files = PackageFiles::new(root, limits.max_bytes).map_err(ResolveError::File)?;
    let root_text = root_files
        .read_text(Path::new(MANIFEST))
        .map_err(ResolveError::File)?;
    let root_manifest =
        admit_document(DocumentKind::Manifest, &root_text, limits).map_err(|error| {
            let raw = agent_ix_extraction_frontend::json_input::from_str::<Value>(&root_text).ok();
            let package = raw
                .as_ref()
                .and_then(|value| value["package"]["identity"].as_str())
                .filter(|name| {
                    name.split_once('/')
                        .is_some_and(|(_, tail)| !tail.contains('/'))
                        && is_semantic_identity(&format!("ix://{name}"))
                })
                .unwrap_or("agent-ix/unresolved");
            document_error(MANIFEST, DocumentKind::Manifest, package, error)
        })?;

    let candidates = discover_manifests(search_paths, limits.max_bytes)?;
    let mut documents: Vec<PackageDocument<'_>> = Vec::new();
    let mut indexes = Vec::new();
    for (index, (_, text)) in candidates.iter().enumerate() {
        if let Ok(document) = admit_document(DocumentKind::Manifest, text, limits) {
            indexes.push(index);
            documents.push(document);
        }
    }
    let (selected, selection) = collect_selection(&root_manifest, &documents, max_nodes)
        .map_err(ResolveError::Selection)?;
    let manifests = selected
        .iter()
        .map(|selection| {
            let document = selection
                .candidate
                .map_or(&root_manifest, |index| &documents[index]);
            (selection.identity, document)
        })
        .collect();
    let findings = validate_edges(&manifests);
    if !selection.is_empty() || !findings.is_empty() {
        return Err(ResolveError::Graph {
            selection,
            findings,
        });
    }
    let mut result = ResolvedPackages {
        packages: Vec::with_capacity(selected.len()),
        root: 0,
        root_text: String::new(),
    };
    for selection in selected {
        let (directory, manifest) = match selection.candidate {
            Some(index) => (candidates[indexes[index]].0.root(), &documents[index].value),
            None => {
                result.root = result.packages.len();
                (root_files.root(), &root_manifest.value)
            }
        };
        result.packages.push(ResolvedPackage {
            identity: selection.identity.to_owned(),
            version: selection.version.to_owned(),
            files: PackageFiles::new(directory, limits.max_bytes).map_err(ResolveError::File)?,
            manifest: manifest.clone(),
        });
    }
    result.root_text = root_text;
    Ok(result)
}

fn rows<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

#[implements("FR-047-AC-8", "FR-047-AC-10")]
fn validate_edges(manifests: &BTreeMap<&str, &PackageDocument<'_>>) -> Vec<PackageGraphFinding> {
    let mut findings = Vec::new();
    let mut by_identity = BTreeMap::new();
    for (&package, document) in manifests {
        let mut names = HashSet::new();
        for (index, export) in rows(&document.value, "exports").iter().enumerate() {
            let name = export["name"].as_str().unwrap_or_default();
            let identity = export["typeIdentity"].as_str().unwrap_or_default();
            if !names.insert(name) {
                findings.push(finding(
                    document,
                    package,
                    format!("/exports/{index}/name"),
                    "agent-ix.compiler.DUPLICATE_EXPORT",
                    format!("export name {name} is declared twice"),
                ));
            }
            match by_identity.entry(identity) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(package);
                }
                std::collections::btree_map::Entry::Occupied(entry) => {
                    findings.push(finding(
                        document,
                        package,
                        format!("/exports/{index}/typeIdentity"),
                        "agent-ix.compiler.DUPLICATE_EXPORT",
                        format!("type {identity} was already declared by {}", entry.get()),
                    ));
                }
            }
        }
    }
    for (&package, document) in manifests {
        for (index, import) in rows(&document.value, "imports").iter().enumerate() {
            let target = import["packageIdentity"].as_str().unwrap_or_default();
            let Some(target_document) = manifests.get(target) else {
                continue;
            };
            check_import(
                document,
                package,
                index,
                import,
                target,
                target_document,
                &mut findings,
            );
        }
    }
    findings
}

fn check_import(
    document: &PackageDocument<'_>,
    package: &str,
    index: usize,
    import: &Value,
    target: &str,
    target_document: &PackageDocument<'_>,
    findings: &mut Vec<PackageGraphFinding>,
) {
    for (position, name) in rows(import, "exports")
        .iter()
        .filter_map(Value::as_str)
        .enumerate()
    {
        let export = rows(&target_document.value, "exports")
            .iter()
            .find(|export| export["name"].as_str() == Some(name));
        let (code, message) = match export {
            None => (
                "agent-ix.compiler.IMPORT_EXPORT_MISSING",
                format!("{target} declares no export named {name}"),
            ),
            Some(export) if export["visibility"].as_str() == Some("private") => (
                "agent-ix.compiler.IMPORT_EXPORT_PRIVATE",
                format!("{target} declares {name} private"),
            ),
            Some(_) => continue,
        };
        findings.push(finding(
            document,
            package,
            format!("/imports/{index}/exports/{position}"),
            code,
            message,
        ));
    }
    let offered: HashSet<_> = rows(&target_document.value, "profiles")
        .iter()
        .flat_map(|profile| rows(&profile["options"], "capabilities"))
        .filter_map(Value::as_str)
        .collect();
    for (position, capability) in rows(import, "capabilities")
        .iter()
        .filter_map(Value::as_str)
        .enumerate()
    {
        if !offered.contains(capability) {
            findings.push(finding(
                document,
                package,
                format!("/imports/{index}/capabilities/{position}"),
                "agent-ix.compiler.IMPORT_CAPABILITY_MISSING",
                format!("no profile of {target} declares capability {capability}"),
            ));
        }
    }
}

fn discover_manifests(
    search_paths: &[PathBuf],
    max_bytes: usize,
) -> Result<Vec<(PackageFiles, String)>, ResolveError> {
    let mut manifests = Vec::new();
    for search in search_paths {
        let search = match PackageFiles::new(search, max_bytes) {
            Ok(search) => search,
            Err(PackageFileError::Io { error, .. })
                if error.kind() == io::ErrorKind::NotFound
                    || error.kind() == io::ErrorKind::NotADirectory =>
            {
                continue
            }
            Err(error) => return Err(ResolveError::File(error)),
        };
        for entry in search.list(Path::new("")).map_err(ResolveError::File)? {
            let Some(candidate) = search.open_directory(&entry).map_err(ResolveError::File)? else {
                continue;
            };
            match candidate.read_text(Path::new(MANIFEST)) {
                Ok(text) => manifests.push((candidate, text)),
                Err(PackageFileError::Io { error, .. })
                    if error.kind() == io::ErrorKind::NotFound =>
                {
                    continue
                }
                Err(error) => return Err(ResolveError::File(error)),
            }
        }
    }
    Ok(manifests)
}

#[cfg(test)]
mod tests {
    use super::{resolve_packages, select_profile, ResolveError};
    use agent_ix_semantic_ir::json::ReadLimits;
    use ix_trace_rs::trace;
    use std::path::Path;

    const LIMITS: ReadLimits = ReadLimits {
        max_bytes: 65536,
        max_depth: Some(32),
    };

    fn fixture(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test/fixtures/compiler/cases")
            .join(name)
    }

    #[test]
    #[trace("FR-048-AC-3", "FR-048-AC-4", "FR-048-AC-6", "FR-048-AC-7")]
    fn emits_the_canonical_package_graph_without_a_secondary_lock() {
        let case = fixture("order-independent");
        let root = case.join("root/root");
        let mut paths = [case.join("registry-a"), case.join("registry-b")];
        let before = resolve_packages(&root, &paths, LIMITS, 10).unwrap();
        let canonical = before.canonical_graph("2.0.0", Some("default"));
        paths.reverse();
        let after = resolve_packages(&root, &paths, LIMITS, 10).unwrap();
        assert_eq!(canonical, after.canonical_graph("2.0.0", Some("default")));
        assert_ne!(canonical, after.canonical_graph("2.0.0", None));
        assert_ne!(canonical, after.canonical_graph("2.1.0", Some("default")));
        let graph: serde_json::Value = serde_json::from_str(&canonical).unwrap();
        assert_eq!(graph["rootPackage"], "agent-ix/root");
        assert_eq!(
            graph["packages"][after.root]["imports"],
            serde_json::json!(["agent-ix/assurance-lib", "agent-ix/core"])
        );
        assert_eq!(graph["packages"][after.root]["version"], "1.0.0");
        assert!(!root.join("package-lock.json").exists());
    }

    #[test]
    #[trace("FR-047-AC-8", "FR-047-AC-14")]
    fn reports_selection_and_export_defects_together_at_the_declaring_manifest() {
        let directory = fixture("import-defects");
        let error = resolve_packages(
            &directory.join("root/root"),
            &[directory.join("registry")],
            LIMITS,
            10,
        )
        .unwrap_err();
        let ResolveError::Graph {
            selection,
            findings,
        } = error
        else {
            panic!("expected import diagnostics, got {error:?}");
        };
        let selection_codes = selection
            .iter()
            .map(|error| error.code())
            .collect::<Vec<_>>();
        assert_eq!(
            selection_codes,
            [
                "agent-ix.compiler.IMPORT_NOT_FOUND",
                "agent-ix.compiler.IMPORT_VERSION_UNSATISFIED"
            ]
        );
        let declarations = findings
            .iter()
            .map(|finding| (finding.code, finding.pointer.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            declarations,
            [
                (
                    "agent-ix.compiler.IMPORT_EXPORT_MISSING",
                    "/imports/2/exports/0"
                ),
                (
                    "agent-ix.compiler.IMPORT_EXPORT_PRIVATE",
                    "/imports/3/exports/0"
                ),
                (
                    "agent-ix.compiler.IMPORT_CAPABILITY_MISSING",
                    "/imports/4/capabilities/0"
                ),
            ]
        );
        assert!(findings
            .iter()
            .all(|finding| finding.package == "agent-ix/root" && finding.position.line > 1));
    }

    #[test]
    #[trace("FR-050-AC-19")]
    fn imported_exports_leave_out_the_root_package() {
        let directory = fixture("root-exports");
        let graph = resolve_packages(
            &directory.join("root/root"),
            &[directory.join("registry")],
            LIMITS,
            10,
        )
        .unwrap();
        assert_eq!(
            graph.imported_exports(),
            std::collections::HashSet::from(["ix://agent-ix/lib/type/Actor".to_owned()])
        );
    }

    #[test]
    #[trace("FR-047-AC-8")]
    fn refuses_an_import_naming_an_export_its_package_lacks() {
        let root = fixture("missing-export").join("root/root");
        let registry = fixture("root-exports").join("registry");
        let Err(ResolveError::Graph {
            selection,
            findings,
        }) = resolve_packages(&root, &[registry], LIMITS, 10)
        else {
            panic!("an import naming an export its package lacks is refused");
        };
        assert!(selection.is_empty());
        let found = findings
            .iter()
            .map(|finding| (finding.code, finding.pointer.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            found,
            [(
                "agent-ix.compiler.IMPORT_EXPORT_MISSING",
                "/imports/0/exports/0"
            )]
        );
    }

    #[test]
    #[trace("FR-047-AC-10")]
    fn refuses_duplicate_exports_in_the_selected_filesystem_graph() {
        let directory = fixture("duplicate-export");
        let error = resolve_packages(
            &directory.join("root/root"),
            &[directory.join("registry")],
            LIMITS,
            10,
        )
        .unwrap_err();
        let ResolveError::Graph { findings, .. } = error else {
            panic!("expected export diagnostics, got {error:?}");
        };
        assert!(findings
            .iter()
            .any(|finding| finding.code == "agent-ix.compiler.DUPLICATE_EXPORT"));
    }

    #[test]
    #[trace("FR-047-AC-9", "FR-047-AC-14")]
    fn locates_invalid_profile_references_and_strict_mapping_loss() {
        let root = fixture("profile-defects").join("root/root");
        let graph = resolve_packages(&root, &[], LIMITS, 10).unwrap();
        let Err(ResolveError::Graph { findings, .. }) = select_profile(&graph, None, LIMITS) else {
            panic!("the fixture selects an unknown mapping and target");
        };
        assert_eq!(
            findings
                .iter()
                .map(|finding| (finding.code, finding.pointer.as_str()))
                .collect::<Vec<_>>(),
            [
                ("agent-ix.compiler.UNKNOWN_TARGET", "/profiles/0/targets/0"),
                (
                    "agent-ix.compiler.UNKNOWN_MAPPING",
                    "/profiles/0/mappings/0"
                ),
            ]
        );
        let Err(ResolveError::Graph { findings, .. }) =
            select_profile(&graph, Some("unknown"), LIMITS)
        else {
            panic!("the nominated profile does not exist");
        };
        assert_eq!(findings[0].code, "agent-ix.compiler.UNKNOWN_PROFILE");

        let root = fixture("strict-loss").join("root/root");
        let graph = resolve_packages(&root, &[], LIMITS, 10).unwrap();
        let Err(ResolveError::Graph { findings, .. }) = select_profile(&graph, None, LIMITS) else {
            panic!("the selected mapping declares data loss under a strict profile");
        };
        assert_eq!(findings[0].code, "agent-ix.compiler.UNDECLARED_LOSS");
        assert_eq!(findings[0].path, "mappings/markdown.json");
        assert_eq!(findings[0].pointer, "/transformation/preservation");
        assert_eq!(findings[0].position.line, 22);
    }
}
