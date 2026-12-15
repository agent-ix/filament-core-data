//! Release assessment against the exact published comparison boundary.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::artifacts::{invalid, json_file, sha256, text, Result, Runner, Subject};
use crate::compiler::Compiler;

const PUBLISHED_KERNEL: &str = "packages/semantic-kernel/semantic-ir.json";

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
    trust_scope: String,
    approved: bool,
    review_record: String,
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
        && !review.trust_scope.trim().is_empty()
        && !needed.is_empty()
        && needed
            .iter()
            .all(|operation| !operation.trim().is_empty() && !operation.contains('*'))
        && effective == needed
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
        .arg(format!("{published_predecessor}:{PUBLISHED_KERNEL}"))
        .stdout(Stdio::from(fs::File::create(&published)?))
        .output()?;
    text(child, "published predecessor artifact")?;
    let new_ir = candidate.source.join(PUBLISHED_KERNEL);
    let boundary = Boundary {
        candidate_revision: candidate.revision.clone(),
        candidate_ir_sha256: sha256(&new_ir)?,
        published_predecessor: published_predecessor.to_owned(),
        predecessor_ir_sha256: sha256(&published)?,
    };

    let strict = runner
        .command(&candidate.source, &candidate.binary.path, &[])?
        .args(["diff", "--require-compatible", "--old"])
        .arg(&published)
        .arg("--new")
        .arg(&new_ir)
        .arg("--out")
        .arg(output.join("strict-comparison.json"))
        .output()?;
    fs::write(output.join("strict-comparison.stdout"), &strict.stdout)?;
    fs::write(output.join("strict-comparison.stderr"), &strict.stderr)?;

    let mut holds = technical_failures.to_vec();
    let (program_subject, program_review) = match program {
        Some(file) => {
            let subject = Subject::new(file.to_owned())?;
            subject.verify(file)?;
            let review: ProgramEvidence = serde_json::from_slice(&fs::read(file)?)?;
            if !program_pass(&review, &boundary) {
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
    if !strict.status.success() {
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
            "strictComparisonExit": strict.status.code(),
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

        let mut publication: PublicationReview = serde_json::from_value(json!({
            "candidateRevision":"candidate", "route":"compiler publisher",
            "trustedIssuer":"unused"
        }))
        .unwrap_or_else(|_| PublicationReview {
            candidate_revision: "candidate".into(),
            route: "compiler publisher".into(),
            needed_operations: vec!["publish".into()],
            effective_permissions: vec!["publish".into()],
            trust_scope: "release branch and artifact repository".into(),
            approved: true,
            review_record: "release decision".into(),
        });
        assert!(publication_pass(&publication, "candidate"));
        publication
            .effective_permissions
            .push("manage-users".into());
        assert!(!publication_pass(&publication, "candidate"));
        Ok(())
    }
}
