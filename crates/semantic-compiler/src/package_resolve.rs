//! Filesystem and admission stages for native package resolution.

use std::collections::HashSet;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use agent_ix_semantic_ir::json::ReadLimits;
use serde_json::Value;

use crate::package_document::{
    admit_document, DocumentKind, PackageDocument, PackageDocumentError,
};
use crate::package_files::{PackageFileError, PackageFiles};
use crate::package_graph::{select_packages, SelectionError};

const MANIFEST: &str = "package-manifest.json";

/// A native package resolution failure and its context.
#[derive(Debug)]
pub enum ResolveError {
    /// A declared file or directory was refused by the bounded filesystem layer.
    File(PackageFileError),
    /// The root package document did not validate.
    Manifest {
        /// The manifest path.
        path: PathBuf,
        /// Schema or parsing details.
        error: PackageDocumentError,
    },
    /// The requested package versions could not form one graph.
    Selection(SelectionError),
}

impl fmt::Display for ResolveError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(error) => write!(out, "cannot read package inputs: {error:?}"),
            Self::Manifest { path, error } => match error {
                PackageDocumentError::Invalid(findings) => {
                    for (index, finding) in findings.iter().enumerate() {
                        if index > 0 {
                            out.write_str("\n")?;
                        }
                        write!(
                            out,
                            "{} {}:{}:{} {}",
                            finding.code,
                            path.display(),
                            finding.position.line,
                            finding.position.column,
                            finding.message
                        )?;
                    }
                    Ok(())
                }
                _ => write!(out, "{}: {error:?}", path.display()),
            },
            Self::Selection(error) => write!(out, "cannot select package imports: {error:?}"),
        }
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

/// The selected native graph, before profile and export requirement validation.
#[derive(Debug)]
pub struct ResolvedPackages {
    /// Package entries in identity order.
    pub packages: Vec<ResolvedPackage>,
    /// Index of the declared root in `packages`.
    pub root: usize,
}

impl ResolvedPackages {
    /// Type identities exported by resolved imported manifests.
    pub fn imported_exports(&self) -> HashSet<String> {
        self.packages
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != self.root)
            .flat_map(|(_, package)| package.manifest["exports"].as_array().into_iter().flatten())
            .filter_map(|export| export["typeIdentity"].as_str().map(str::to_owned))
            .collect()
    }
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
            ResolveError::Manifest {
                path: root_files.root().join(MANIFEST),
                error,
            }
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
    let selected =
        select_packages(&root_manifest, &documents, max_nodes).map_err(ResolveError::Selection)?;
    let mut result = ResolvedPackages {
        packages: Vec::with_capacity(selected.len()),
        root: 0,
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
    Ok(result)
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
