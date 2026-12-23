//! Publication review over the shared release qualification decision.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;

use agent_ix_semantic_compiler::release_support::{qualify, Authority, EvidenceOptions};
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::artifacts::{invalid, json_file, Result};

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PublicationReview {
    candidate_revision: String,
    route: String,
    needed_operations: Vec<String>,
    effective_permissions: Vec<String>,
    required_trust_scope: TrustScope,
    effective_trust_scope: TrustScope,
    approved: bool,
    review_record: String,
}

#[derive(Clone, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TrustScope {
    issuer: String,
    source_repository: String,
    source_ref: String,
    workflow: String,
    artifact_registry: String,
    artifact: String,
}

impl TrustScope {
    fn names_one_compiler_route(&self) -> bool {
        self.source_repository == "agent-ix/filament-core-data"
            && self.artifact == "agent-ix-semantic-compiler"
            && ["refs/tags/", "refs/heads/"].iter().any(|prefix| {
                self.source_ref
                    .strip_prefix(prefix)
                    .is_some_and(|name| !name.is_empty())
            })
            && self
                .workflow
                .strip_prefix(".github/workflows/")
                .is_some_and(|file| {
                    !file.contains('/') && (file.ends_with(".yml") || file.ends_with(".yaml"))
                })
            && [
                &self.issuer,
                &self.source_ref,
                &self.workflow,
                &self.artifact_registry,
            ]
            .iter()
            .all(|value| {
                !value.is_empty()
                    && value.bytes().all(|byte| byte.is_ascii_graphic())
                    && !value.contains(['*', '?', '[', ']', '{', '}'])
            })
    }
}

#[implements("FR-158-AC-8")]
fn publication_pass(review: &PublicationReview, revision: &str) -> bool {
    let needed: BTreeSet<_> = review.needed_operations.iter().collect();
    let effective: BTreeSet<_> = review.effective_permissions.iter().collect();
    review.candidate_revision == revision
        && review.approved
        && !review.route.trim().is_empty()
        && !review.review_record.trim().is_empty()
        && review.required_trust_scope.names_one_compiler_route()
        && review.effective_trust_scope == review.required_trust_scope
        && !needed.is_empty()
        && needed
            .iter()
            .all(|operation| !operation.trim().is_empty() && !operation.contains('*'))
        && effective == needed
}

#[implements("FR-158-AC-7", "FR-158-AC-8", "FR-190-AC-2", "NFR-040-AC-7")]
pub(super) fn report(
    authority: &io::Result<Authority>,
    retained_run: &Path,
    output: &Path,
    options: &EvidenceOptions,
) -> Result<bool> {
    let qualification = qualify(authority, retained_run, options);
    qualification.write(output)?;
    let mut holds = qualification.program_holds().to_vec();
    if !qualification.technical_passed() {
        holds.push("Local technical or rollback checks are incomplete".into());
    }
    let review = match options.publication_review.as_deref() {
        Some(path) => match fs::read(path).ok().and_then(|bytes| {
            qualification
                .publication_review_matches(&bytes)
                .then(|| serde_json::from_slice::<PublicationReview>(&bytes).ok())
                .flatten()
        }) {
            Some(review) if publication_pass(&review, qualification.candidate_revision()) => {
                Some(review)
            }
            _ => {
                holds.push("Compiler publication permission and trust review did not match the approved route and exact candidate".into());
                None
            }
        },
        None => {
            holds.push(
                "The compiler publication route and its least-privilege review are pending".into(),
            );
            None
        }
    };
    json_file(
        &output.join("assessment.json"),
        &json!({
            "recommendation": if holds.is_empty() && qualification.program_passed() { "go" } else { "hold" },
            "holds": holds,
            "supportedIrContract": "2.0.0",
            "qualification": qualification,
            "publicationReview": review,
            // The guide's commands run against the public location only after publication.
            "publicDownload": "pending the publication decision",
            "localCanaries": ["Rust crate", "npm tarball", "Pydantic wheel"],
            "localRollback": "Withdraw candidate, verify baseline archive, reselect the retained compiler, rerun the baseline canary",
            "firstSupportedCompilerVersion": "pending owner decision",
            "productionDownstreamCanaries": "pending owner decision",
        }),
    )?;
    Ok(qualification.technical_passed())
}

pub(super) fn write_technical_failure(output: &Path, failures: &[String]) -> Result<()> {
    if failures.is_empty() {
        return Err(invalid("a technical hold must name at least one failed check").into());
    }
    json_file(
        &output.join("assessment.json"),
        &json!({
            "recommendation": "hold",
            "holds": failures,
            "supportedIrContract": "2.0.0",
            "firstSupportedCompilerVersion": "pending owner decision",
            "productionDownstreamCanaries": "pending owner decision",
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-158-AC-7", "FR-158-AC-8", "TC-2441", "TC-2498")]
    fn publication_checks_exact_scope_and_least_privilege() -> Result<()> {
        let mut publication = PublicationReview {
            candidate_revision: "candidate".into(),
            route: "compiler publisher".into(),
            needed_operations: vec!["publish".into()],
            effective_permissions: vec!["publish".into()],
            required_trust_scope: TrustScope {
                issuer: "https://token.actions.githubusercontent.com".into(),
                source_repository: "agent-ix/filament-core-data".into(),
                source_ref: "refs/tags/semantic-compiler-v0.1.0".into(),
                workflow: ".github/workflows/release-compiler.yml".into(),
                artifact_registry: "compiler-releases".into(),
                artifact: "agent-ix-semantic-compiler".into(),
            },
            effective_trust_scope: TrustScope {
                issuer: "https://token.actions.githubusercontent.com".into(),
                source_repository: "agent-ix/filament-core-data".into(),
                source_ref: "refs/tags/semantic-compiler-v0.1.0".into(),
                workflow: ".github/workflows/release-compiler.yml".into(),
                artifact_registry: "compiler-releases".into(),
                artifact: "agent-ix-semantic-compiler".into(),
            },
            approved: true,
            review_record: "release decision".into(),
        };
        assert!(publication_pass(&publication, "candidate"));
        publication.effective_trust_scope.source_ref = "refs/heads/*".into();
        assert!(!publication_pass(&publication, "candidate"));
        publication.required_trust_scope = publication.effective_trust_scope.clone();
        assert!(!publication_pass(&publication, "candidate"));
        publication.required_trust_scope.source_ref = "refs/tags/semantic-compiler-v0.1.0".into();
        publication.effective_trust_scope = publication.required_trust_scope.clone();
        publication
            .effective_permissions
            .push("manage-users".into());
        assert!(!publication_pass(&publication, "candidate"));
        Ok(())
    }
}
