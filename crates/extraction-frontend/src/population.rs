//! Document-level populations from the engine's typed Members extraction.

use std::collections::{BTreeMap, BTreeSet};

use ix_trace_rs::implements;
use quire_rs::semantic::{PopulationDecl, PopulationExtent, SourceLocus};
use serde::Serialize;

use crate::bundle::{Bundle, Construct, ConstructKind};
use crate::constructs::refusal;
use crate::diagnostics::{Diagnostic, Locus};
use crate::identity::PackageIdentity;
use crate::lower::Origin;
use crate::resolve::{classify, ArtifactRef, Outcomes, Resolution};

/// A named extent in `semantic-ir.schema.json#/$defs/population`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Population {
    /// IR identity minted from the artifact declaring the population.
    pub identity: String,
    /// Name of the population for presentation.
    pub display_name: String,
    /// Module-qualified construct kind declaring the population shape.
    pub kind: ConstructKind,
    /// Sorted IR identities of emitted types that belong to the population.
    pub members: Vec<String>,
    /// Authored kind of extent carried into the IR.
    pub extent: PopulationExtent,
    /// Source locus of the extent declaration.
    pub origin: Origin,
}

/// A typed declaration whose members are checked after type lowering.
pub(crate) struct PopulationSource<'a> {
    pub artifact: ArtifactRef,
    pub construct: &'a Construct,
    pub declaration: &'a PopulationDecl,
}

impl PopulationSource<'_> {
    #[implements("FR-143-AC-14")]
    pub(crate) fn lower(
        &self,
        bundle: &Bundle,
        package: &PackageIdentity,
        outcomes: &Outcomes,
        emitted_types: &BTreeSet<&str>,
    ) -> Result<Population, Box<Diagnostic>> {
        let artifact = &self.artifact;
        let source_identity = package.source();
        let locus = |span: &SourceLocus| {
            Locus::new(
                &source_identity,
                &artifact.path,
                span.start_line,
                span.start_column,
            )
        };
        let refuse = |rule: &str, at: Locus| {
            refusal(
                &artifact.id,
                &artifact.path,
                &self.construct.kind.name,
                rule,
                at,
            )
        };
        let origin = locus(&self.declaration.extent_span);
        let identity = package
            .type_identity(&artifact.id)
            .map_err(|error| Box::new(error.diagnostic(origin.clone())))?;
        let mut members = BTreeMap::new();
        for member in &self.declaration.members {
            let target = member.type_ref.target.as_str();
            let at = locus(&member.source_span);
            let resolved = classify(target, None, bundle, outcomes);
            let member_identity = match resolved {
                Resolution::Object(_) | Resolution::Enumeration(_) => resolved.type_ref(package),
                Resolution::KernelScalar(_) | Resolution::Unresolved(_) => None,
            };
            let Some(member_identity) =
                member_identity.filter(|identity| emitted_types.contains(identity.as_str()))
            else {
                return Err(Box::new(refuse(
                    &format!("its population member `{target}` names no emitted type"),
                    at,
                )));
            };
            if let Some(earlier) = members.insert(member_identity.clone(), at.clone()) {
                return Err(Box::new(
                    refuse(
                        &format!(
                            "its population resolves more than one member to `{member_identity}`"
                        ),
                        at,
                    )
                    .with_related(earlier),
                ));
            }
        }
        Ok(Population {
            identity,
            display_name: artifact.display_name.clone(),
            kind: self.construct.kind.clone(),
            members: members.into_keys().collect(),
            extent: self.declaration.extent,
            origin: Origin::Source(origin),
        })
    }
}
