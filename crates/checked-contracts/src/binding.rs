//! Preflight identity checks and staging for a reviewed FSL handoff.

use crate::{driver, CheckRef, Failure, FailureCode, Phase, Verdict};
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    path::{Component, Path},
    process::Command,
    sync::OnceLock,
};
use tempfile::TempDir;

/// One file in a reviewed checked handoff.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovedFile {
    /// Relative path within the handoff directory.
    pub path: String,
    /// Lowercase hexadecimal SHA-256 of the exact file bytes.
    pub sha256: String,
}

/// The FSL source identity for an imported model.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSource {
    /// Relative path to the model within the staged handoff.
    pub file: String,
    /// Native state-model input format.
    pub format: String,
    /// Source authority.
    pub authority: String,
    /// Full source identity.
    pub identity: String,
    /// Source document name.
    pub document: String,
    /// FSL source revision.
    pub formal_revision: u64,
}

/// Reviewed mapping from a native clause occurrence to a checked FSL claim.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovedClaim {
    /// Declaring native type.
    pub owner: String,
    /// Full native clause identity.
    pub clause: String,
    /// Full native operation identity if applicable.
    pub operation: Option<String>,
    /// Driver phase spelling: invariant, precondition or postcondition.
    pub phase: String,
    /// Qualified checked claim name.
    pub claim: Vec<String>,
}

/// Reviewer's independent approval of native contract content and FSL files.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovedPackage {
    /// Core Data package identity.
    pub native_package: String,
    /// Core Data package version.
    pub native_version: String,
    /// Generated content ID captured when the binding was reviewed.
    pub native_content_id: String,
    /// Package name compiled by FSL.
    pub package: String,
    /// FSL program document name.
    pub document: String,
    /// FSL program's formal revision.
    pub formal_revision: u64,
    /// Authority for the FSL program source.
    pub authority: String,
    /// Identity for the FSL program source.
    pub source: String,
    /// Reviewed imported models.
    pub models: Vec<ModelSource>,
    /// Exact file content identities including program, models and checked graph.
    pub files: Vec<ApprovedFile>,
    /// Approved claims.
    pub claims: Vec<ApprovedClaim>,
}

/// A driver and a locally reviewed checked handoff.
pub struct Runtime<'a> {
    driver: &'a Path,
    directory: &'a Path,
    approval: &'a ApprovedPackage,
    version: OnceLock<Result<(), Failure>>,
}

fn phase(phase: Phase) -> &'static str {
    match phase {
        Phase::Invariant => "invariant",
        Phase::Before => "precondition",
        Phase::After => "postcondition",
    }
}

fn exactly_one<T>(mut matches: impl Iterator<Item = T>) -> Result<T, Failure> {
    let first = matches.next().ok_or(FailureCode::Binding)?;
    if matches.next().is_some() {
        return Err(FailureCode::Binding.into());
    }
    Ok(first)
}

impl<'a> Runtime<'a> {
    /// Creates a runtime using an absolute driver path and a reviewed handoff.
    pub fn new(driver: &'a Path, directory: &'a Path, approval: &'a ApprovedPackage) -> Self {
        Self {
            driver,
            directory,
            approval,
            version: OnceLock::new(),
        }
    }

    #[implements("FR-161-AC-1", "FR-161-AC-2", "FR-161-AC-3")]
    pub(crate) fn evaluate(
        &self,
        check: &CheckRef<'_>,
        input: driver::Input<'_>,
    ) -> Result<Verdict, Failure> {
        let approval = self.approval;
        if !check.supported {
            return Err(FailureCode::Unsupported.into());
        }
        if check.package != approval.native_package
            || check.version != approval.native_version
            || check.content_id != approval.native_content_id
        {
            return Err(FailureCode::Stale.into());
        }
        let claim = exactly_one(approval.claims.iter().filter(|entry| {
            entry.owner == check.owner
                && entry.clause == check.clause
                && entry.operation.as_deref() == check.callable.map(|operation| operation.identity)
                && entry.phase == phase(check.phase)
        }))?;
        let scratch = self.stage()?;
        let directory = scratch.path().join("handoff");
        let checked = read_document(&directory.join("checked-package.json"))?;
        let inventory = read_document(&directory.join("inventory.json"))?;
        if inventory["source"]["document"] != approval.document
            || inventory["source"]["revision"] != approval.formal_revision
        {
            return Err(FailureCode::Stale.into());
        }
        let selector = verify_claim(check, approval, claim, &checked)?;
        self.version
            .get_or_init(|| verify_runtime(self.driver))
            .clone()?;
        driver::run(
            self.driver,
            scratch.path(),
            approval,
            check,
            selector,
            input,
        )
    }

    fn stage(&self) -> Result<TempDir, Failure> {
        let scratch = tempfile::tempdir().map_err(|_| FailureCode::Evaluation)?;
        let directory = scratch.path().join("handoff");
        let mut seen = BTreeSet::new();
        for file in &self.approval.files {
            let relative = Path::new(&file.path);
            if !safe_relative(relative) || !seen.insert(relative) {
                return Err(FailureCode::Binding.into());
            }
            let contents =
                fs::read(self.directory.join(relative)).map_err(|_| FailureCode::Binding)?;
            if format!("{:x}", Sha256::digest(&contents)) != file.sha256 {
                return Err(FailureCode::Stale.into());
            }
            let target = directory.join(relative);
            let parent = target.parent().ok_or(FailureCode::Binding)?;
            fs::create_dir_all(parent).map_err(|_| FailureCode::Evaluation)?;
            fs::write(target, contents).map_err(|_| FailureCode::Evaluation)?;
        }
        let package = read_document(&directory.join("selection.json"))?;
        let unit = package["package"]["unit"]
            .as_str()
            .ok_or(FailureCode::Binding)?;
        if !seen.contains(Path::new(unit))
            || self.approval.models.is_empty()
            || !self
                .approval
                .models
                .iter()
                .all(|model| seen.contains(Path::new(&model.file)))
        {
            return Err(FailureCode::Binding.into());
        }
        Ok(scratch)
    }
}

#[implements("FR-186-AC-2")]
fn verify_runtime(driver: &Path) -> Result<(), Failure> {
    if !driver.is_absolute() {
        return Err(FailureCode::Unavailable.into());
    }
    let output = Command::new(driver)
        .arg("--version")
        .output()
        .map_err(|_| FailureCode::Unavailable)?;
    let expected = [
        "0.3.1",
        "FSL revision: b6d0ca0266dc885088d79e7fe696602ca6391b8c",
    ];
    if output.status.success()
        && std::str::from_utf8(&output.stdout).is_ok_and(|text| text.lines().eq(expected))
    {
        Ok(())
    } else {
        Err(FailureCode::IncompatibleRuntime.into())
    }
}

fn safe_relative(path: &Path) -> bool {
    path.components().next().is_some()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

fn read_document(path: &Path) -> Result<Value, Failure> {
    let data = fs::read(path).map_err(|_| FailureCode::Binding)?;
    from_input(&data).ok_or_else(|| FailureCode::Binding.into())
}

/// Reads JSON input, refusing a member named as `serde_json` names its own
/// number and raw forms, which it would otherwise read as something else.
#[implements("FR-063-AC-24")]
pub(crate) fn from_input<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Option<T> {
    let text = std::str::from_utf8(bytes).ok()?;
    if agent_ix_semantic_ir::json::reserved_member(text).is_some() {
        return None;
    }
    serde_json::from_str(text).ok()
}

#[implements("FR-161-AC-1")]
fn verify_claim<'a>(
    check: &CheckRef<'_>,
    approval: &ApprovedPackage,
    binding: &'a ApprovedClaim,
    checked: &Value,
) -> Result<&'a str, Failure> {
    if checked["contract_version"] != "filament.checked-package/v2"
        || checked["name"] != approval.package
    {
        return Err(FailureCode::Binding.into());
    }
    let [selector] = binding.claim.as_slice() else {
        // The qualified driver path has been verified for top-level names.
        return Err(FailureCode::Unsupported.into());
    };
    let claims = checked["claim_names"]
        .as_array()
        .ok_or(FailureCode::Binding)?;
    let claim = exactly_one(claims.iter().filter(|claim| claim["name"] == *selector))?;
    if claim["qualified_name"]
        != serde_json::to_value(&binding.claim).map_err(|_| FailureCode::Binding)?
        || claim["declaration"]["package"] != approval.package
        || claim["declaration_region"]["source"]["identity"] != approval.source
        || claim["declaration_region"]["source"]["authority"] != approval.authority
    {
        return Err(FailureCode::Binding.into());
    }
    let graph = &checked["semantic_graph"];
    let nodes = graph["nodes"].as_array().ok_or(FailureCode::Binding)?;
    let rows = graph["operand_rows"]
        .as_array()
        .filter(|rows| rows.len() == nodes.len())
        .ok_or(FailureCode::Binding)?;
    // Claim paths use node indexes. Graph paths use operand slots; match the
    // referenced anchor/expression after consulting the operand table.
    let path = claim["declaration"]["path"]
        .as_array()
        .ok_or(FailureCode::Binding)?;
    let [state, clause, kind, anchor, expression] = path.as_slice() else {
        return Err(FailureCode::Binding.into());
    };
    if *state != "state" || *clause != "state_clause" || *kind != phase(check.phase) {
        return Err(FailureCode::Binding.into());
    }
    let anchor_index = index(anchor, "node").ok_or(FailureCode::Binding)?;
    let expression_index = index(expression, "node").ok_or(FailureCode::Binding)?;
    let anchor = nodes.get(anchor_index).ok_or(FailureCode::Binding)?;
    let _ = exactly_one(nodes.iter().zip(rows).filter(|(node, row)| {
        let declaration = &node["node_id"];
        let Some([state, clause, kind, anchor, expression]) =
            declaration["path"].as_array().map(Vec::as_slice)
        else {
            return false;
        };
        let operand = |element: &Value| {
            row.get(index(element, "operand")?)?
                .as_u64()
                .and_then(|number| usize::try_from(number).ok())
        };
        node["semantic_form"] == "state_clause"
            && declaration["package"] == approval.package
            && *state == "state"
            && *clause == "state_clause"
            && *kind == phase(check.phase)
            && node["body"]["operation"]["member"]["clause"] == phase(check.phase)
            && operand(anchor) == Some(anchor_index)
            && operand(expression) == Some(expression_index)
    }))?;
    let context = match check.callable {
        Some(operation) => {
            if anchor["semantic_form"] != "operation_anchor" {
                return Err(FailureCode::Binding.into());
            }
            let members = anchor["body"]["members"]
                .as_array()
                .ok_or(FailureCode::Binding)?;
            let operation_name = exactly_one(
                members
                    .iter()
                    .filter(|member| member["name"] == "operation"),
            )?;
            if operation_name["value"]["value"] != operation.name {
                return Err(FailureCode::Binding.into());
            }
            let context = exactly_one(members.iter().filter(|member| member["name"] == "context"))?;
            &context["value"]["target"]
        }
        None => &anchor["node_id"],
    };
    if context["package"] != check.package || context["path"][2] != check.owner {
        return Err(FailureCode::Binding.into());
    }
    Ok(selector)
}

fn index(element: &Value, key: &str) -> Option<usize> {
    usize::try_from(element.get(key)?.as_u64()?).ok()
}

#[cfg(test)]
mod input_tests {
    use super::from_input;
    use ix_trace_rs::trace;
    use serde_json::Value;

    #[trace("TC-2657", "FR-063-AC-24")]
    #[test]
    fn a_reserved_member_name_is_no_input() {
        assert!(from_input::<Value>(br#"{"a":{"$serde_json::private::Number":"1"}}"#).is_none());
        assert!(from_input::<Value>(br#"{"a":"$serde_json::private::Number"}"#).is_some());
    }
}
