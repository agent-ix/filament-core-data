use std::io;
use std::path::Path;

use agent_ix_semantic_ir::json::ReadLimits;
use ix_trace_rs::implements;
use serde_json::Value;

use crate::package_document::{admit_document, DocumentKind};
use crate::package_files::PackageFileError;

use super::{
    finding, rows, PackageGraphFinding, ResolveError, ResolvedPackage, ResolvedPackages, MANIFEST,
};

/// One selected build profile and its schema-checked optional documents.
#[derive(Debug)]
pub struct SelectedProfile {
    /// The profile declaration from the root package manifest.
    pub declaration: Value,
    /// The representation profile, when one was authored.
    pub document: Option<Value>,
    /// Mapping documents in the order declared by the profile.
    pub mappings: Vec<Value>,
}

/// Selects the requested profile, or the only profile when none was named.
///
/// A package with no profiles and no explicit selection resolves without one.
#[implements("FR-047-AC-9")]
pub fn select_profile(
    graph: &ResolvedPackages,
    requested: Option<&str>,
    limits: ReadLimits,
) -> Result<Option<SelectedProfile>, ResolveError> {
    let root = &graph.packages[graph.root];
    let manifest =
        admit_document(DocumentKind::Manifest, &graph.root_text, limits).map_err(|error| {
            ResolveError::Document {
                path: root.files.root().join(MANIFEST),
                error,
            }
        })?;
    let declared = rows(&manifest.value, "profiles");
    let (index, declaration) = match requested {
        None if declared.is_empty() => return Ok(None),
        None if declared.len() == 1 => (0, &declared[0]),
        name => {
            let matched = name.and_then(|requested| {
                declared
                    .iter()
                    .enumerate()
                    .find(|(_, profile)| profile["name"].as_str() == Some(requested))
            });
            let Some(matched) = matched else {
                let names = declared
                    .iter()
                    .filter_map(|profile| profile["name"].as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let (code, message) = match name {
                    Some(requested) => (
                        "agent-ix.compiler.UNKNOWN_PROFILE",
                        format!("profile {requested} is not declared; available profiles: {names}"),
                    ),
                    None => (
                        "agent-ix.compiler.AMBIGUOUS_PROFILE",
                        format!("select one of the declared profiles: {names}"),
                    ),
                };
                return Err(ResolveError::Graph {
                    selection: Vec::new(),
                    findings: vec![finding(
                        &manifest,
                        &root.identity,
                        "/profiles".to_owned(),
                        code,
                        message,
                    )],
                });
            };
            matched
        }
    };

    let name = declaration["name"].as_str().unwrap_or_default();
    let relative = format!("profiles/{name}.json");
    let document = read_optional(root, &relative)?
        .map(|text| {
            admit_document(DocumentKind::Profile, &text, limits).map(|document| document.value)
        })
        .transpose()
        .map_err(|error| ResolveError::Document {
            path: root.files.root().join(&relative),
            error,
        })?;
    let mut profile = SelectedProfile {
        declaration: declaration.clone(),
        document,
        mappings: Vec::new(),
    };
    let mut findings = Vec::new();
    for (position, target) in rows(declaration, "targets").iter().enumerate() {
        if !rows(&manifest.value, "targets").contains(target) {
            findings.push(finding(
                &manifest,
                &root.identity,
                format!("/profiles/{index}/targets/{position}"),
                "agent-ix.compiler.UNKNOWN_TARGET",
                format!("profile {name} names undeclared target {target}"),
            ));
        }
    }
    for (position, mapping) in rows(declaration, "mappings").iter().enumerate() {
        let identity = mapping.as_str().unwrap_or_default();
        let tail = identity.rsplit('/').next().unwrap_or_default();
        let relative = format!("mappings/{tail}.json");
        let text = if rows(&manifest.value, "mappings").contains(mapping) {
            read_optional(root, &relative)?
        } else {
            None
        };
        let Some(text) = text else {
            findings.push(finding(
                &manifest,
                &root.identity,
                format!("/profiles/{index}/mappings/{position}"),
                "agent-ix.compiler.UNKNOWN_MAPPING",
                format!("profile {name} mapping {identity} is undeclared or absent at {relative}"),
            ));
            continue;
        };
        let document = admit_document(DocumentKind::Mapping, &text, limits).map_err(|error| {
            ResolveError::Document {
                path: root.files.root().join(&relative),
                error,
            }
        })?;
        if declaration["compatibilityPosture"] == "strict"
            && document.value["transformation"]["preservation"] == "declared-lossy"
        {
            let pointer = "/transformation/preservation";
            findings.push(PackageGraphFinding {
                code: "agent-ix.compiler.UNDECLARED_LOSS",
                package: root.identity.clone(),
                source: "mapping",
                path: relative,
                position: document.locate(pointer),
                pointer: pointer.to_owned(),
                message: format!("strict profile {name} selects lossy mapping {identity}"),
            });
        }
        profile.mappings.push(document.value);
    }
    if findings.is_empty() {
        Ok(Some(profile))
    } else {
        Err(ResolveError::Graph {
            selection: Vec::new(),
            findings,
        })
    }
}

fn read_optional(root: &ResolvedPackage, relative: &str) -> Result<Option<String>, ResolveError> {
    match root.files.read_text(Path::new(relative)) {
        Ok(text) => Ok(Some(text)),
        Err(PackageFileError::Io { error, .. }) if error.kind() == io::ErrorKind::NotFound => {
            Ok(None)
        }
        Err(error) => Err(ResolveError::File(error)),
    }
}
