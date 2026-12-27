//! Publication review over the shared release qualification decision.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Component, Path};

use agent_ix_semantic_compiler::release_support::{qualify, Authority, EvidenceOptions};
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::artifacts::{invalid, json_file, Result};

const COMPILER_RELEASE_MANIFEST: &str = include_str!(
    "../../../../../docs/semantic-data-system/evidence/plat-254-293-1dcb/compiler-release-v0.1.0.manifest.json"
);
const RELEASE_DECISIONS: &str = include_str!(
    "../../../../../docs/semantic-data-system/evidence/plat-254-293-1dcb/release-decisions.json"
);
const DECISION_RECORDS: [&str; 2] = [
    "https://linear.app/agent-ix/issue/PLAT-254/fcd26-gate-establish-semantic-compiler-releases-and-cross-version#comment-5be3b835",
    "https://linear.app/agent-ix/issue/PLAT-293/fcd7-gate-prove-cross-language-compatibility-and-schema-diffing#comment-31c9e906",
];
const PUBLICATION_ROUTES: [&str; 2] = [
    "GitHub Release draft promotion",
    "schema-release.yml npm Trusted Publishing",
];
const PRODUCTION_CANARIES: [&str; 4] = [
    "filament-contract-codegen",
    "quire-rs",
    "quoin",
    "spec-objects-business",
];

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReleaseDecision {
    candidate_revision: String,
    first_supported_compiler_version: String,
    release_tag: String,
    semantic_ir_contract: String,
    platform: ReleasePlatform,
    semantic_core: SemanticCoreDecision,
    publication_routes: Vec<String>,
    production_downstream_canaries: Vec<ProductionCanary>,
    decision_records: Vec<String>,
    decision_actor: String,
    standing_owner_authorization: String,
    canary_execution: String,
    publication_execution: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ReleasePlatform {
    os: String,
    architecture: String,
    minimum_glibc: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct SemanticCoreDecision {
    package: String,
    version: String,
    candidate_revision: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProductionCanary {
    target: String,
    role: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CompilerReleaseManifest {
    release_tag: String,
    candidate_revision: String,
    compiler_version: String,
    semantic_ir_contract: String,
    assets: Vec<CompilerReleaseAsset>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CompilerReleaseAsset {
    name: String,
    sha256: String,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GitHubReleaseMetadata {
    tag_name: String,
    #[serde(rename = "targetCommitish")]
    _target_commitish: Option<String>,
    is_draft: bool,
    assets: Vec<String>,
}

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
        self.issuer == "GitHub Actions GITHUB_TOKEN"
            && self.source_repository == "agent-ix/filament-core-data"
            && self.source_ref == "refs/heads/main"
            && self.workflow == ".github/workflows/compiler-release.yml"
            && self.artifact_registry == "GitHub Releases"
            && self.artifact == "semantic-compiler-v0.1.0"
    }
}

fn release_decision() -> Result<ReleaseDecision> {
    let decision: ReleaseDecision = serde_json::from_str(RELEASE_DECISIONS)?;
    let publication_routes: Vec<_> = decision
        .publication_routes
        .iter()
        .map(String::as_str)
        .collect();
    let decision_records: Vec<_> = decision
        .decision_records
        .iter()
        .map(String::as_str)
        .collect();
    let canaries: BTreeSet<_> = decision
        .production_downstream_canaries
        .iter()
        .map(|canary| canary.target.as_str())
        .collect();
    let expected_canaries: BTreeSet<_> = PRODUCTION_CANARIES.into_iter().collect();
    if decision.candidate_revision != "1dcb5e827020a8525c0f5265e1ec0477f170d0e1"
        || decision.first_supported_compiler_version != "0.1.0"
        || decision.release_tag != "semantic-compiler-v0.1.0"
        || decision.semantic_ir_contract != "2.0.0"
        || decision.platform.os != "linux"
        || decision.platform.architecture != "x86_64"
        || decision.platform.minimum_glibc != "2.35"
        || decision.semantic_core.package != "@agent-ix/semantic-core"
        || decision.semantic_core.version != "0.4.6"
        || decision.semantic_core.candidate_revision != decision.candidate_revision
        || publication_routes.as_slice() != PUBLICATION_ROUTES.as_slice()
        || canaries != expected_canaries
        || decision.production_downstream_canaries.len() != PRODUCTION_CANARIES.len()
        || decision
            .production_downstream_canaries
            .iter()
            .any(|canary| canary.role.trim().is_empty())
        || decision_records.as_slice() != DECISION_RECORDS.as_slice()
        || decision.decision_actor
            != "draco:quoin:hard25 under direct session delegation from titan:quoin:arch"
        || decision.standing_owner_authorization != "2026-12-26"
        || decision.canary_execution != "pending"
        || decision.publication_execution != "pending"
    {
        return Err(invalid(
            "compiler release decisions do not match the reviewed initial release",
        )
        .into());
    }
    Ok(decision)
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[implements("FR-158-AC-7", "FR-158-AC-8")]
fn verify_release_draft(
    manifest: &CompilerReleaseManifest,
    metadata: &GitHubReleaseMetadata,
    resolved_tag_commit: &str,
    asset_directory: &Path,
) -> std::io::Result<()> {
    let asset_root = asset_directory.canonicalize()?;
    let names: BTreeSet<_> = manifest
        .assets
        .iter()
        .map(|asset| asset.name.as_str())
        .collect();
    let metadata_names: BTreeSet<_> = metadata.assets.iter().map(String::as_str).collect();
    if metadata.tag_name != manifest.release_tag
        || resolved_tag_commit.trim() != manifest.candidate_revision
        || !metadata.is_draft
        || names.len() != manifest.assets.len()
        || metadata_names.len() != metadata.assets.len()
        || metadata_names != names
        || manifest.assets.iter().any(|asset| {
            asset.sha256.len() != 64
                || !asset.sha256.bytes().all(|byte| byte.is_ascii_hexdigit())
                || Path::new(&asset.name).components().count() != 1
                || Path::new(&asset.name)
                    .components()
                    .any(|component| !matches!(component, Component::Normal(_)))
        })
    {
        return Err(invalid(
            "draft release metadata does not match the reviewed candidate manifest",
        ));
    }

    for asset in &manifest.assets {
        let path = asset_root.join(&asset.name).canonicalize()?;
        if !path.starts_with(&asset_root) || digest(&std::fs::read(path)?) != asset.sha256 {
            return Err(invalid(format!(
                "draft release asset does not match the reviewed digest: {}",
                asset.name
            )));
        }
    }

    let expected_sums = manifest
        .assets
        .iter()
        .filter(|asset| asset.name != "SHA256SUMS")
        .map(|asset| format!("{}  {}\n", asset.sha256, asset.name))
        .collect::<String>();
    if std::fs::read(asset_root.join("SHA256SUMS"))? != expected_sums.as_bytes() {
        return Err(invalid(
            "draft release SHA256SUMS does not match the reviewed assets",
        ));
    }
    Ok(())
}

#[implements("FR-158-AC-7", "FR-158-AC-8")]
pub(super) fn verify_publication_draft(
    metadata_path: &Path,
    resolved_tag_commit_path: &Path,
    asset_directory: &Path,
) -> Result<()> {
    let manifest: CompilerReleaseManifest = serde_json::from_str(COMPILER_RELEASE_MANIFEST)?;
    let decision = release_decision()?;
    if manifest.candidate_revision != decision.candidate_revision
        || manifest.compiler_version != decision.first_supported_compiler_version
        || manifest.release_tag != decision.release_tag
        || manifest.semantic_ir_contract != decision.semantic_ir_contract
    {
        return Err(invalid("compiler release manifest and release decisions disagree").into());
    }
    let metadata: GitHubReleaseMetadata = serde_json::from_slice(&std::fs::read(metadata_path)?)?;
    let resolved_tag_commit = std::fs::read_to_string(resolved_tag_commit_path)?;
    verify_release_draft(&manifest, &metadata, &resolved_tag_commit, asset_directory)?;
    Ok(())
}

#[implements("FR-158-AC-8")]
fn publication_pass(review: &PublicationReview, revision: &str) -> bool {
    let needed: BTreeSet<&str> = review
        .needed_operations
        .iter()
        .map(String::as_str)
        .collect();
    let effective: BTreeSet<&str> = review
        .effective_permissions
        .iter()
        .map(String::as_str)
        .collect();
    let required_operations: BTreeSet<&str> = BTreeSet::from(["contents:write"]);
    review.candidate_revision == revision
        && review.approved
        && review.route == "GitHub Releases draft promotion"
        && !review.review_record.trim().is_empty()
        && review.required_trust_scope.names_one_compiler_route()
        && review.effective_trust_scope == review.required_trust_scope
        && needed == required_operations
        && needed.len() == review.needed_operations.len()
        && effective.len() == review.effective_permissions.len()
        && effective == needed
}

#[implements("FR-158-AC-7", "FR-158-AC-8", "FR-190-AC-2", "NFR-040-AC-7")]
pub(super) fn report(
    authority: &io::Result<Authority>,
    retained_run: &Path,
    output: &Path,
    options: &EvidenceOptions,
) -> Result<bool> {
    let decisions = release_decision()?;
    let qualification = qualify(authority, retained_run, options);
    qualification.write(output)?;
    let mut holds = qualification.program_holds().to_vec();
    if decisions.candidate_revision != qualification.candidate_revision() {
        holds.push("Release decisions do not name the retained candidate revision".into());
    }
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
            "releaseDecision": decisions,
            "firstSupportedCompilerVersion": decisions.first_supported_compiler_version,
            "productionDownstreamCanaries": decisions.production_downstream_canaries,
            "productionDownstreamCanaryStatus": decisions.canary_execution,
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
            "releaseDecision": release_decision()?,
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
        let decisions = release_decision()?;
        assert_eq!(decisions.first_supported_compiler_version, "0.1.0");
        assert_eq!(decisions.production_downstream_canaries.len(), 4);

        let mut publication = PublicationReview {
            candidate_revision: "candidate".into(),
            route: "GitHub Releases draft promotion".into(),
            needed_operations: vec!["contents:write".into()],
            effective_permissions: vec!["contents:write".into()],
            required_trust_scope: TrustScope {
                issuer: "GitHub Actions GITHUB_TOKEN".into(),
                source_repository: "agent-ix/filament-core-data".into(),
                source_ref: "refs/heads/main".into(),
                workflow: ".github/workflows/compiler-release.yml".into(),
                artifact_registry: "GitHub Releases".into(),
                artifact: "semantic-compiler-v0.1.0".into(),
            },
            effective_trust_scope: TrustScope {
                issuer: "GitHub Actions GITHUB_TOKEN".into(),
                source_repository: "agent-ix/filament-core-data".into(),
                source_ref: "refs/heads/main".into(),
                workflow: ".github/workflows/compiler-release.yml".into(),
                artifact_registry: "GitHub Releases".into(),
                artifact: "semantic-compiler-v0.1.0".into(),
            },
            approved: true,
            review_record: "release decision".into(),
        };
        assert!(publication_pass(&publication, "candidate"));
        publication.effective_trust_scope.source_ref = "refs/heads/release".into();
        assert!(!publication_pass(&publication, "candidate"));
        publication.required_trust_scope = publication.effective_trust_scope.clone();
        assert!(!publication_pass(&publication, "candidate"));
        publication.required_trust_scope.source_ref = "refs/heads/main".into();
        publication.effective_trust_scope = publication.required_trust_scope.clone();
        publication
            .effective_permissions
            .push("manage-users".into());
        assert!(!publication_pass(&publication, "candidate"));
        Ok(())
    }

    #[test]
    #[trace("FR-158-AC-7", "FR-158-AC-8")]
    fn publication_draft_requires_exact_candidate_metadata_and_asset_bytes() -> Result<()> {
        use std::fs;

        let directory = tempfile::tempdir()?;
        let source_name = "semantic-compiler-test-source.tar";
        let bundle_name = "semantic-compiler-test-linux.tar.gz";
        let source = b"candidate source";
        let bundle = b"candidate bundle";
        fs::write(directory.path().join(source_name), source)?;
        fs::write(directory.path().join(bundle_name), bundle)?;
        let source_sha = digest(source);
        let bundle_sha = digest(bundle);
        let sums = format!("{source_sha}  {source_name}\n{bundle_sha}  {bundle_name}\n");
        fs::write(directory.path().join("SHA256SUMS"), &sums)?;
        let manifest = CompilerReleaseManifest {
            release_tag: "semantic-compiler-test-v0.1.0".into(),
            candidate_revision: "candidate-revision".into(),
            compiler_version: "0.1.0".into(),
            semantic_ir_contract: "2.0.0".into(),
            assets: vec![
                CompilerReleaseAsset {
                    name: "SHA256SUMS".into(),
                    sha256: digest(sums.as_bytes()),
                },
                CompilerReleaseAsset {
                    name: source_name.into(),
                    sha256: source_sha,
                },
                CompilerReleaseAsset {
                    name: bundle_name.into(),
                    sha256: bundle_sha,
                },
            ],
        };
        let metadata = GitHubReleaseMetadata {
            tag_name: manifest.release_tag.clone(),
            _target_commitish: Some("main".into()),
            is_draft: true,
            assets: manifest
                .assets
                .iter()
                .map(|asset| asset.name.clone())
                .collect(),
        };
        assert!(verify_release_draft(
            &manifest,
            &metadata,
            &manifest.candidate_revision,
            directory.path()
        )
        .is_ok());

        let mut wrong_target = metadata.clone();
        wrong_target._target_commitish = Some("another-candidate".into());
        assert!(verify_release_draft(
            &manifest,
            &wrong_target,
            &manifest.candidate_revision,
            directory.path()
        )
        .is_ok());

        assert!(verify_release_draft(
            &manifest,
            &metadata,
            "another-candidate",
            directory.path()
        )
        .is_err());

        let mut unexpected_asset = metadata.clone();
        unexpected_asset.assets.push("unreviewed-file.tar".into());
        assert!(verify_release_draft(
            &manifest,
            &unexpected_asset,
            &manifest.candidate_revision,
            directory.path()
        )
        .is_err());

        fs::write(directory.path().join(bundle_name), b"substituted bundle")?;
        assert!(verify_release_draft(
            &manifest,
            &metadata,
            &manifest.candidate_revision,
            directory.path()
        )
        .is_err());
        Ok(())
    }
}
