//! Deterministic version selection from validated package manifests.

use std::collections::{BTreeMap, BTreeSet};

use ix_trace_rs::implements;
use serde_json::Value;

use crate::package_document::PackageDocument;
use crate::package_version::{select_version, VersionConstraint};

/// A version requirement and its authored source pointer.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RequirementSite {
    /// The package making the import.
    pub package: String,
    /// The package named by the import.
    pub target: String,
    /// The authored constraint spelling.
    pub constraint: String,
    /// Pointer to the constraint in the package manifest.
    pub pointer: String,
}

/// One located import in a directed package cycle.
#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct CycleEdge {
    /// The package that declared the import.
    pub package: String,
    /// The package named by the import.
    pub target: String,
    /// Pointer to the import in its manifest.
    pub pointer: String,
}

/// A refusal raised before validating the selected graph's exports and profiles.
#[derive(Debug, Eq, PartialEq)]
pub enum SelectionError {
    /// A document that was not admitted as a package manifest reached selection.
    InvalidManifest,
    /// An import requests a constraint other than an exact or caret version.
    Unsupported(RequirementSite),
    /// No discovered version of the package exists.
    Missing(RequirementSite),
    /// Discovered versions exist, but none satisfies this individual constraint.
    Unsatisfied(RequirementSite),
    /// Requirements with individual matches cannot all use one version.
    Conflict(Vec<RequirementSite>),
    /// Each cycle starts at its least package identity and follows its imports.
    Cycles(Vec<Vec<CycleEdge>>),
    /// Manifest versions did not settle to a single reproducible selection.
    Unstable,
    /// The selected graph exceeds the package budget.
    LimitMaxNodes,
}

impl SelectionError {
    /// The compiler diagnostic identifier for this refusal.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidManifest => "agent-ix.compiler.INVALID_MANIFEST",
            Self::Unsupported(_) => "agent-ix.compiler.UNSUPPORTED_VERSION_CONSTRAINT",
            Self::Missing(_) => "agent-ix.compiler.IMPORT_NOT_FOUND",
            Self::Unsatisfied(_) => "agent-ix.compiler.IMPORT_VERSION_UNSATISFIED",
            Self::Conflict(_) | Self::Unstable => "agent-ix.compiler.IMPORT_VERSION_CONFLICT",
            Self::Cycles(_) => "agent-ix.compiler.PACKAGE_CYCLE",
            Self::LimitMaxNodes => "agent-ix.compiler.LIMIT_MAX_NODES",
        }
    }
}

struct Manifest<'a> {
    identity: &'a str,
    version: &'a str,
    imports: &'a [Value],
}

impl<'a> Manifest<'a> {
    fn from_document(document: &'a PackageDocument<'_>) -> Result<Self, SelectionError> {
        let value = &document.value;
        let identity = value["package"]["identity"]
            .as_str()
            .ok_or(SelectionError::InvalidManifest)?;
        let version = value["package"]["version"]
            .as_str()
            .ok_or(SelectionError::InvalidManifest)?;
        let imports = value["imports"]
            .as_array()
            .ok_or(SelectionError::InvalidManifest)?;
        Ok(Self {
            identity,
            version,
            imports,
        })
    }
}

/// One selected package with its exact version and the source candidate index.
#[derive(Debug, Eq, PartialEq)]
pub struct SelectedPackage<'a> {
    /// The manifest's package identity.
    pub identity: &'a str,
    /// The manifest's exact version spelling.
    pub version: &'a str,
    /// The zero-based candidate index, absent for the root package.
    pub candidate: Option<usize>,
}

/// Selects and orders one version per package reachable from the root.
///
/// Candidates are listed in search-directory order. If a selected version
/// changes, the next pass recomputes requirements from reachable manifests,
/// dropping requirements from the displaced version. Exports and profile
/// compatibility are validated by later graph phases.
#[implements("FR-047-AC-1", "FR-047-AC-2", "FR-047-AC-11", "FR-047-AC-16")]
pub fn select_packages<'a>(
    root: &'a PackageDocument<'_>,
    candidates: &'a [PackageDocument<'_>],
    max_nodes: usize,
) -> Result<Vec<SelectedPackage<'a>>, SelectionError> {
    let (packages, refused) = collect_selection(root, candidates, max_nodes)?;
    match refused.into_iter().next() {
        Some(error) => Err(error),
        None => Ok(packages),
    }
}

pub(crate) fn collect_selection<'a>(
    root: &'a PackageDocument<'_>,
    candidates: &'a [PackageDocument<'_>],
    max_nodes: usize,
) -> Result<(Vec<SelectedPackage<'a>>, Vec<SelectionError>), SelectionError> {
    let root = Manifest::from_document(root)?;
    let candidates = candidates
        .iter()
        .map(Manifest::from_document)
        .collect::<Result<Vec<_>, _>>()?;
    let mut offered = BTreeMap::<&str, Vec<usize>>::new();
    for (index, manifest) in candidates.iter().enumerate() {
        offered.entry(manifest.identity).or_default().push(index);
    }
    let initial = BTreeMap::from([(root.identity, None)]);
    let mut selected = initial.clone();
    let mut prior = BTreeSet::new();
    for _ in 0..=candidates.len().saturating_add(1) {
        if selected.len() > max_nodes {
            return Err(SelectionError::LimitMaxNodes);
        }
        if !prior.insert(selected.clone()) {
            return Err(SelectionError::Unstable);
        }
        let requirements = reachable_requirements(&root, &candidates, &selected)?;
        let mut next = initial.clone();
        let mut errors = Vec::new();
        for (target, mut sites) in requirements {
            sites.sort();
            let indexes = offered.get(target).map(Vec::as_slice).unwrap_or_default();
            let selection = choose_target(target, indexes, &candidates, &root, sites);
            match selection {
                Ok(candidate) => {
                    next.insert(target, candidate);
                }
                Err(error) => {
                    errors.push(error);
                    if let Some(candidate) = selected.get(target) {
                        next.insert(target, *candidate);
                    }
                }
            }
        }
        if next == selected {
            if let Err(error) = reject_cycles(&root, &candidates, &selected) {
                errors.push(error);
            }
            let packages = selected
                .into_iter()
                .map(|(identity, candidate)| SelectedPackage {
                    identity,
                    version: candidate.map_or(root.version, |index| candidates[index].version),
                    candidate,
                })
                .collect();
            return Ok((packages, errors));
        }
        selected = next;
    }
    Err(SelectionError::Unstable)
}

#[implements("FR-047-AC-4", "FR-047-AC-5")]
fn reject_cycles(
    root: &Manifest<'_>,
    candidates: &[Manifest<'_>],
    selected: &BTreeMap<&str, Option<usize>>,
) -> Result<(), SelectionError> {
    let mut adjacency = BTreeMap::new();
    for (&identity, &candidate) in selected {
        let manifest = candidate.map_or(root, |index| &candidates[index]);
        let mut edges = manifest
            .imports
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                let target = item["packageIdentity"].as_str()?;
                selected.contains_key(target).then_some((target, index))
            })
            .collect::<Vec<_>>();
        edges.sort_unstable();
        edges.dedup_by_key(|edge| edge.0);
        adjacency.insert(identity, edges);
    }

    let mut done = BTreeSet::new();
    let mut cycles = BTreeSet::new();
    for &start in adjacency.keys() {
        if done.contains(start) {
            continue;
        }
        let mut stack = vec![(start, adjacency[start].iter(), None)];
        let mut active = BTreeMap::from([(start, 0)]);
        while let Some((identity, edges, _)) = stack.last_mut() {
            let from = *identity;
            let Some(&(target, import)) = edges.next() else {
                done.insert(from);
                active.remove(from);
                stack.pop();
                continue;
            };
            if let Some(&cycle_start) = active.get(target) {
                let cycle = cycle_from(&stack[cycle_start..], (from, target, import));
                cycles.insert(cycle);
            } else if !done.contains(target) {
                active.insert(target, stack.len());
                stack.push((target, adjacency[target].iter(), Some((from, import))));
            }
        }
    }
    if cycles.is_empty() {
        Ok(())
    } else {
        Err(SelectionError::Cycles(cycles.into_iter().collect()))
    }
}

type TraversalFrame<'graph, 'manifest> = (
    &'manifest str,
    std::slice::Iter<'graph, (&'manifest str, usize)>,
    Option<(&'manifest str, usize)>,
);

fn cycle_from(frames: &[TraversalFrame<'_, '_>], closing: (&str, &str, usize)) -> Vec<CycleEdge> {
    let edges = frames
        .iter()
        .skip(1)
        .filter_map(|(target, _, previous)| previous.map(|(from, import)| (from, *target, import)));
    let mut cycle = edges
        .chain([closing])
        .map(|(package, target, import)| CycleEdge {
            package: package.to_owned(),
            target: target.to_owned(),
            pointer: format!("/imports/{import}"),
        })
        .collect::<Vec<_>>();
    if let Some((offset, _)) = cycle
        .iter()
        .enumerate()
        .min_by(|(_, left), (_, right)| left.package.cmp(&right.package))
    {
        cycle.rotate_left(offset);
    }
    cycle
}

fn reachable_requirements<'a>(
    root: &Manifest<'a>,
    candidates: &[Manifest<'a>],
    selected: &BTreeMap<&'a str, Option<usize>>,
) -> Result<BTreeMap<&'a str, Vec<RequirementSite>>, SelectionError> {
    let mut pending = vec![root];
    let mut visited = BTreeSet::from([root.identity]);
    let mut requirements = BTreeMap::<&str, Vec<RequirementSite>>::new();
    while let Some(manifest) = pending.pop() {
        for (index, import) in manifest.imports.iter().enumerate() {
            let target = import["packageIdentity"]
                .as_str()
                .ok_or(SelectionError::InvalidManifest)?;
            let constraint = import["versionConstraint"]
                .as_str()
                .ok_or(SelectionError::InvalidManifest)?;
            requirements
                .entry(target)
                .or_default()
                .push(RequirementSite {
                    package: manifest.identity.to_owned(),
                    target: target.to_owned(),
                    constraint: constraint.to_owned(),
                    pointer: format!("/imports/{index}/versionConstraint"),
                });
            if let Some(Some(candidate)) = selected.get(target) {
                if visited.insert(target) {
                    pending.push(&candidates[*candidate]);
                }
            }
        }
    }
    Ok(requirements)
}

fn choose_target(
    target: &str,
    indexes: &[usize],
    candidates: &[Manifest<'_>],
    root: &Manifest<'_>,
    sites: Vec<RequirementSite>,
) -> Result<Option<usize>, SelectionError> {
    let constraints = sites
        .iter()
        .map(|site| {
            VersionConstraint::parse(&site.constraint)
                .ok_or_else(|| SelectionError::Unsupported(site.clone()))
        })
        .collect::<Result<Vec<_>, _>>()?;
    if target == root.identity {
        return select_version([root.version], &constraints)
            .map(|_| None)
            .ok_or(SelectionError::Conflict(sites));
    }
    let versions = || indexes.iter().map(|index| candidates[*index].version);
    if let Some(version) = select_version(versions(), &constraints) {
        return Ok(indexes
            .iter()
            .copied()
            .find(|index| candidates[*index].version == version));
    }
    if indexes.is_empty() {
        return Err(SelectionError::Missing(sites[0].clone()));
    }
    let unmatched = sites
        .iter()
        .zip(&constraints)
        .filter(|(_, constraint)| select_version(versions(), &[**constraint]).is_none())
        .map(|(site, _)| site)
        .collect::<Vec<_>>();
    if unmatched.len() == sites.len() {
        return Err(SelectionError::Unsatisfied(unmatched[0].clone()));
    }
    Err(SelectionError::Conflict(sites))
}

#[cfg(test)]
mod tests {
    use super::{select_packages, SelectionError};
    use crate::package_document::{admit_document, DocumentKind, PackageDocument};
    use agent_ix_semantic_ir::json::ReadLimits;
    use ix_trace_rs::trace;

    fn manifest(text: &str) -> PackageDocument<'_> {
        admit_document(
            DocumentKind::Manifest,
            text,
            ReadLimits {
                max_bytes: 65536,
                max_depth: Some(32),
            },
        )
        .unwrap()
    }

    #[test]
    #[trace("FR-047-AC-1", "FR-047-AC-16")]
    fn resolves_transitive_manifests_in_identity_order_under_candidate_permutations() {
        let root = include_str!("../../../test/fixtures/compiler/cases/order-independent/root/root/package-manifest.json");
        let core = include_str!("../../../test/fixtures/compiler/cases/order-independent/registry-a/core/package-manifest.json");
        let library = include_str!("../../../test/fixtures/compiler/cases/order-independent/registry-b/assurance-lib/package-manifest.json");
        for sources in [[core, library], [library, core]] {
            let root = manifest(root);
            let candidates = sources.map(manifest);
            let found = select_packages(&root, &candidates, 3).unwrap();
            let identities = found.iter().map(|item| item.identity).collect::<Vec<_>>();
            assert_eq!(
                identities,
                ["agent-ix/assurance-lib", "agent-ix/core", "agent-ix/root"]
            );
            assert_eq!(
                select_packages(&root, &candidates, 2),
                Err(SelectionError::LimitMaxNodes)
            );
        }
    }

    #[test]
    #[trace("FR-047-AC-2")]
    fn reports_both_transitive_conflict_sites_in_package_order() {
        let root = include_str!("../../../test/fixtures/compiler/cases/version-conflict/root/root/package-manifest.json");
        let core = include_str!("../../../test/fixtures/compiler/cases/version-conflict/registry/core/package-manifest.json");
        let middle = include_str!("../../../test/fixtures/compiler/cases/version-conflict/registry/mid/package-manifest.json");
        let root = manifest(root);
        let candidates = [manifest(core), manifest(middle)];
        let Err(SelectionError::Conflict(sites)) = select_packages(&root, &candidates, 10) else {
            panic!("the two imports require incompatible core versions");
        };
        let requirements = sites
            .iter()
            .map(|site| {
                (
                    site.package.as_str(),
                    site.constraint.as_str(),
                    site.pointer.as_str(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            requirements,
            [
                ("agent-ix/mid", "2.0.0", "/imports/0/versionConstraint"),
                ("agent-ix/root", "1.0.0", "/imports/0/versionConstraint"),
            ]
        );
    }

    #[test]
    #[trace("FR-047-AC-4")]
    fn reports_the_same_located_cycle_when_entering_at_either_package() {
        let a = include_str!(
            "../../../test/fixtures/compiler/cases/package-cycle/registry/a/package-manifest.json"
        );
        let b = include_str!(
            "../../../test/fixtures/compiler/cases/package-cycle/registry/b/package-manifest.json"
        );
        let mut previous = None;
        for (root, child) in [(a, b), (b, a)] {
            let root = manifest(root);
            let child = [manifest(child)];
            let Err(SelectionError::Cycles(cycles)) = select_packages(&root, &child, 10) else {
                panic!("the fixtures contain a directed cycle");
            };
            assert_eq!(cycles.len(), 1);
            let cycle = &cycles[0];
            assert_eq!(cycle.len(), 2);
            assert_eq!(cycle[0].package, "agent-ix/a");
            assert_eq!(cycle[0].target, "agent-ix/b");
            assert_eq!(cycle[1].target, "agent-ix/a");
            assert!(cycle.iter().all(|edge| edge.pointer == "/imports/0"));
            if let Some(previous) = previous.as_ref() {
                assert_eq!(&cycles, previous);
            }
            previous = Some(cycles);
        }
    }
}
