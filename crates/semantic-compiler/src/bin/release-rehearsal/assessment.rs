//! Release assessment against the exact published comparison boundary.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::artifacts::{invalid, json_file, revision, sha256, text, Result, Runner, Subject};
use crate::compiler::Compiler;

const PUBLISHED_KERNEL: &str = "packages/semantic-kernel/semantic-ir.json";
// The reviewed publication coordinates in compatibility-gate.md (PLAT-293).
const PUBLISHED_TAG: &str = "refs/tags/semantic-kernel-v0.3.1";
const PUBLISHED_REVISION: &str = "aa03bc4cfb19773e037df979a43161fd8fa5491d";
const PUBLISHED_SHA256: &str = "84796a9081440b74226c2282c609719bd27cde2afccbfacffb8e9dacbd24cd0e";

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Boundary {
    candidate_revision: String,
    candidate_ir_sha256: String,
    published_predecessor: String,
    predecessor_ir_sha256: String,
}

#[derive(Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Disposition {
    Pass,
    Hold,
    Conditional,
    Unknown,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProgramEvidence {
    candidate_revision: String,
    candidate_ir_sha256: String,
    published_predecessor: String,
    predecessor_ir_sha256: String,
    disposition: Disposition,
    open_findings: Vec<String>,
    review_record: String,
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

#[implements("FR-158-AC-7")]
fn program_pass(evidence: &ProgramEvidence, boundary: &Boundary) -> bool {
    evidence.candidate_revision == boundary.candidate_revision
        && evidence.candidate_ir_sha256 == boundary.candidate_ir_sha256
        && evidence.published_predecessor == boundary.published_predecessor
        && evidence.predecessor_ir_sha256 == boundary.predecessor_ir_sha256
        && evidence.disposition == Disposition::Pass
        && evidence.open_findings.is_empty()
        && !evidence.review_record.trim().is_empty()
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

#[implements("FR-158-AC-7")]
fn checked_predecessor(requested: &str, tag_revision: &str, digest: &str) -> Result<()> {
    if requested != PUBLISHED_REVISION {
        return Err(invalid(format!("requested predecessor does not identify reviewed publication {PUBLISHED_TAG} at {PUBLISHED_REVISION}")).into());
    }
    if tag_revision != PUBLISHED_REVISION || digest != PUBLISHED_SHA256 {
        return Err(invalid(
            "the published predecessor tag or IR does not match the reviewed publication",
        )
        .into());
    }
    Ok(())
}

pub(super) struct AssessmentInputs<'a> {
    pub(super) runner: &'a Runner,
    pub(super) checkout: &'a Path,
    pub(super) output: &'a Path,
    pub(super) candidate: &'a Compiler,
    pub(super) published_predecessor: &'a str,
    pub(super) program: Option<&'a Path>,
    pub(super) publication: Option<&'a Path>,
    pub(super) technical_failures: &'a [String],
}

#[implements("FR-158-AC-7", "FR-158-AC-8", "NFR-040-AC-7")]
pub(super) fn report(inputs: AssessmentInputs<'_>) -> Result<()> {
    let AssessmentInputs {
        runner,
        checkout,
        output,
        candidate,
        published_predecessor,
        program,
        publication,
        technical_failures,
    } = inputs;
    let published = output.join("published-predecessor.json");
    let child = Command::new("git")
        .current_dir(checkout)
        .arg("show")
        .arg(format!("{PUBLISHED_REVISION}:{PUBLISHED_KERNEL}"))
        .stdout(Stdio::from(fs::File::create(&published)?))
        .output()?;
    text(child, "published predecessor artifact")?;
    let tag_revision = revision(checkout, PUBLISHED_TAG.as_ref())?;
    let predecessor_ir_sha256 = sha256(&published)?;
    let mut holds = technical_failures.to_vec();
    let predecessor_matches =
        match checked_predecessor(published_predecessor, &tag_revision, &predecessor_ir_sha256) {
            Ok(()) => true,
            Err(error) => {
                holds.push(error.to_string());
                false
            }
        };
    let new_ir = candidate.source.join(PUBLISHED_KERNEL);
    let boundary = Boundary {
        candidate_revision: candidate.revision.clone(),
        candidate_ir_sha256: sha256(&new_ir)?,
        published_predecessor: PUBLISHED_REVISION.to_owned(),
        predecessor_ir_sha256,
    };

    let strict = if predecessor_matches {
        Some(
            runner
                .command(&candidate.source, &candidate.binary.path, &[])?
                .args(["diff", "--require-compatible", "--old"])
                .arg(&published)
                .arg("--new")
                .arg(&new_ir)
                .arg("--out")
                .arg(output.join("strict-comparison.json"))
                .output()?,
        )
    } else {
        None
    };
    if let Some(strict) = &strict {
        fs::write(output.join("strict-comparison.stdout"), &strict.stdout)?;
        fs::write(output.join("strict-comparison.stderr"), &strict.stderr)?;
    }

    let (program_subject, program_review) = match program {
        Some(file) => {
            let subject = Subject::new(file.to_owned())?;
            subject.verify(file)?;
            let review: ProgramEvidence = serde_json::from_slice(&fs::read(file)?)?;
            if !predecessor_matches || !program_pass(&review, &boundary) {
                holds.push(
                    "PLAT-293 disposition is unresolved or does not match this boundary".into(),
                );
            }
            (Some(subject), Some(review))
        }
        None => {
            holds.push("No reviewed PLAT-293 program disposition covers this exact candidate and predecessor".into());
            (None, None)
        }
    };
    if strict
        .as_ref()
        .is_some_and(|strict| !strict.status.success())
    {
        holds.push("The installed candidate did not pass strict predecessor comparison".into());
    }
    let publication_review = match publication {
        Some(file) => {
            let review: PublicationReview = serde_json::from_slice(&fs::read(file)?)?;
            if !publication_pass(&review, &candidate.revision) {
                holds.push(
                    "Compiler publication permission and trust-scope review has not passed".into(),
                );
            }
            Some(review)
        }
        None => {
            holds.push(
                "The compiler publication route and its least-privilege review are pending".into(),
            );
            None
        }
    };
    let compiler_manifest =
        fs::read_to_string(candidate.source.join("crates/semantic-compiler/Cargo.toml"))?;
    let workflows = candidate.source.join(".github/workflows");
    let mut existing_publication_workflows = fs::read_dir(workflows)?
        .filter_map(|entry| {
            entry
                .ok()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
        })
        .filter(|name| name.contains("release"))
        .collect::<Vec<_>>();
    existing_publication_workflows.sort();
    json_file(
        &output.join("assessment.json"),
        &json!({
            "recommendation": if holds.is_empty() { "go" } else { "hold" },
            "holds": holds,
            "supportedIrContract": "2.0.0",
            "comparisonBoundary": boundary,
            "requestedPredecessor": published_predecessor,
            "reviewedPredecessorTag": PUBLISHED_TAG,
            "strictComparisonExit": strict.and_then(|strict| strict.status.code()),
            "strictComparisonProducedReport": output.join("strict-comparison.json").is_file(),
            "programEvidence": program_review,
            "programEvidenceSubject": program_subject,
            "publicationReview": publication_review,
            "existingControls": {
                "compilerManifestPublishFalse": compiler_manifest.lines().any(|line| line.trim() == "publish = false"),
                "repositoryReleaseWorkflows": existing_publication_workflows,
            },
            "localCanaries": ["Rust crate", "npm tarball", "Pydantic wheel"],
            "localRollback": "Withdraw candidate, verify baseline archive, reselect the retained compiler, rerun the baseline canary",
            "firstSupportedCompilerVersion": "pending owner decision",
            "productionDownstreamCanaries": "pending owner decision",
        }),
    )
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
    #[trace("FR-158-AC-7", "FR-158-AC-8", "TC-2441")]
    fn publication_checks_exact_comparison_and_least_privilege() -> Result<()> {
        let record = json!({
            "candidateRevision":"candidate", "candidateIrSha256":"new",
            "publishedPredecessor":"predecessor", "predecessorIrSha256":"old",
            "disposition":"pass", "openFindings":[], "reviewRecord":"PLAT-293"
        });
        let mut boundary = Boundary {
            candidate_revision: "candidate".into(),
            candidate_ir_sha256: "new".into(),
            published_predecessor: "predecessor".into(),
            predecessor_ir_sha256: "old".into(),
        };
        let mut program: ProgramEvidence = serde_json::from_value(record)?;
        assert!(program_pass(&program, &boundary));
        boundary.candidate_revision = "older-candidate".into();
        assert!(!program_pass(&program, &boundary));
        boundary.candidate_revision = "candidate".into();
        boundary.predecessor_ir_sha256 = "different-predecessor-contents".into();
        assert!(!program_pass(&program, &boundary));
        boundary.predecessor_ir_sha256 = "old".into();
        for outcome in [
            Disposition::Hold,
            Disposition::Conditional,
            Disposition::Unknown,
        ] {
            program.disposition = outcome;
            assert!(!program_pass(&program, &boundary));
        }
        program.disposition = Disposition::Pass;
        program.open_findings.push("open consumer evidence".into());
        assert!(!program_pass(&program, &boundary));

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

    #[test]
    #[trace("FR-158-AC-7", "TC-2441")]
    fn only_the_reviewed_tag_commit_and_digest_establish_publication_boundary() -> Result<()> {
        checked_predecessor(PUBLISHED_REVISION, PUBLISHED_REVISION, PUBLISHED_SHA256)?;
        for claim in [
            ("candidate", PUBLISHED_REVISION, PUBLISHED_SHA256),
            (PUBLISHED_REVISION, "retargeted-tag", PUBLISHED_SHA256),
            (PUBLISHED_REVISION, PUBLISHED_REVISION, "replacement-bytes"),
        ] {
            assert!(checked_predecessor(claim.0, claim.1, claim.2).is_err());
        }
        Ok(())
    }
}
