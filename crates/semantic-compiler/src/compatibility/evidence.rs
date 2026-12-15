use std::collections::{BTreeMap, BTreeSet};

use ix_trace_rs::implements;
use serde_json::Value;

use super::{
    array, by_identity, same, show, text_or, ConsumerEvidence, DiffError, Disposition, Recorder,
    TargetResult,
};

pub(super) struct Evidence<'a> {
    data: &'a Value,
    status: ConsumerEvidence,
    consumers: Vec<String>,
    rejects_extensions: bool,
    preserves_extensions: bool,
    targets: BTreeMap<String, Vec<TargetResult>>,
}

impl<'a> Evidence<'a> {
    pub(super) fn new(data: &'a Value) -> Result<Self, DiffError> {
        let status = match data.get("consumerEvidenceStatus") {
            None => ConsumerEvidence::default(),
            Some(value) => serde_json::from_value(value.clone()).map_err(|error| {
                DiffError::Invalid(format!("invalid consumer evidence status: {error}"))
            })?,
        };
        let targets = match data.get("targetResults") {
            None | Some(Value::Null) => BTreeMap::new(),
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|error| DiffError::Invalid(format!("invalid target results: {error}")))?,
        };
        let policies = array(&data["consumerPolicies"]);
        let mut consumers = Vec::with_capacity(policies.len());
        for policy in policies {
            let consumer = policy["consumer"].as_str().ok_or_else(|| {
                DiffError::Invalid("a consumer policy has no consumer identity".into())
            })?;
            consumers.push(consumer.to_owned());
        }
        let rejects_extensions = policies
            .iter()
            .any(|policy| policy["unknownExtensions"] == "reject");
        let preserves_extensions = !policies.is_empty()
            && policies.iter().all(|policy| {
                matches!(
                    policy["unknownExtensions"].as_str(),
                    Some("preserve" | "surface")
                )
            });
        Ok(Self {
            data,
            status,
            consumers,
            rejects_extensions,
            preserves_extensions,
            targets,
        })
    }

    pub(super) fn status(&self) -> ConsumerEvidence {
        self.status
    }

    pub(super) fn consumers(&self) -> &[String] {
        &self.consumers
    }

    #[implements("FR-051-AC-3")]
    pub(super) fn target_results(&self, identity: &str) -> &[TargetResult] {
        self.targets
            .get(identity)
            .or_else(|| self.targets.get("*"))
            .map_or(&[], Vec::as_slice)
    }

    pub(super) fn retained_bridges(&self) -> Result<Vec<String>, DiffError> {
        match self.data.get("retainedBridges") {
            None => Ok(Vec::new()),
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|error| DiffError::Invalid(format!("invalid retained bridges: {error}"))),
        }
    }

    /// Classifies a member added inside an existing type's instances: an
    /// optional field, an enum member or a union variant.
    ///
    /// Only `unknownExtensions` decides whether a policy admits a new member.
    /// With current evidence and no policy, the kind of member sets the default.
    #[implements("FR-051-AC-20", "FR-051-AC-21", "FR-051-AC-22", "FR-051-AC-23")]
    pub(super) fn member_addition(&self, without_policy: Disposition) -> Disposition {
        if self.status == ConsumerEvidence::Unknown {
            Disposition::Unknown
        } else if self.rejects_extensions {
            Disposition::Breaking
        } else if self.status == ConsumerEvidence::Stale {
            Disposition::Conditional
        } else if self.preserves_extensions {
            Disposition::Additive
        } else {
            without_policy
        }
    }

    fn pair(&self, key: &str) -> Option<(&Value, &Value)> {
        let pair = self.data.get(key)?;
        let before = pair.get("old")?;
        let after = pair.get("new")?;
        (!before.is_null() && !after.is_null()).then_some((before, after))
    }
}

#[implements("FR-051-AC-1", "FR-051-AC-4")]
pub(super) fn diff(evidence: &Evidence<'_>, recorder: &mut Recorder) -> Vec<String> {
    let mut gates = Vec::new();
    if let Some((before, after)) = evidence.pair("profiles") {
        profiles(before, after, recorder);
    } else {
        gates.push("profile and authority families need profile documents".to_owned());
    }
    if let Some((before, after)) = evidence.pair("mappings") {
        mappings(before, after, &evidence.data["observedLoss"], recorder);
    } else {
        gates.push("mapping and loss families need mapping documents".to_owned());
    }
    if let Some((before, after)) = evidence.pair("reservations") {
        for entry in array(&after["used"]) {
            if array(&before["reserved"])
                .iter()
                .any(|old| same(entry, old))
            {
                recorder.record(
                    show(after.get("identity")),
                    "protobuf-reservation",
                    Disposition::Invalid,
                    format!(
                        "the reserved Protobuf entry {} was reused",
                        show(Some(entry))
                    ),
                );
            }
        }
    } else {
        gates.push(
            "the protobuf-reservation family needs a Protobuf reservation registry".to_owned(),
        );
    }
    if let Some((before, after)) = evidence.pair("vocabulary") {
        vocabulary(before, after, &evidence.data["vocabulary"], recorder);
    } else {
        gates.push("the constraint-vocabulary and kernel-scalar families need a declared constraint vocabulary".to_owned());
    }
    if let Some((before, after)) = evidence.pair("generatedNames") {
        if let Some(names) = after.as_object() {
            for (identity, name) in names {
                if before.get(identity) != Some(name) {
                    recorder.record(
                        identity,
                        "generated-api",
                        Disposition::Patch,
                        "a generated name changed with no semantic identity change",
                    );
                }
            }
        }
    } else if evidence.targets.is_empty() {
        gates.push("the generated-api family needs per-target dispositions".to_owned());
    }
    gates
}

fn profiles(before: &Value, after: &Value, recorder: &mut Recorder) {
    for identity in array(&after["allowedOmissions"]) {
        if !array(&before["allowedOmissions"]).contains(identity) {
            recorder.record(
                show(Some(identity)),
                "profile",
                Disposition::Breaking,
                "the profile gained an allowed omission",
            );
        }
    }
    if before.get("editDirection") != after.get("editDirection") {
        recorder.record(
            show(after.get("identity")),
            "mapping",
            Disposition::Conditional,
            format!(
                "edit direction changed from {} to {}",
                show(before.get("editDirection")),
                show(after.get("editDirection"))
            ),
        );
    }
    if before.get("authority") != after.get("authority") {
        recorder.record(
            show(after.get("identity")),
            "authority",
            Disposition::Breaking,
            format!(
                "authority changed from {} to {}",
                show(before.get("authority")),
                show(after.get("authority"))
            ),
        );
    }
}

fn mappings(before: &Value, after: &Value, loss: &Value, recorder: &mut Recorder) {
    let previous = by_identity(before);
    for (identity, next) in by_identity(after) {
        let Some(old) = previous.get(identity) else {
            continue;
        };
        let old = &old["transformation"];
        let new = &next["transformation"];
        if old.get("kind") != new.get("kind") || old.get("purity") != new.get("purity") {
            recorder.record(
                identity,
                "mapping",
                Disposition::Conditional,
                format!(
                    "the transformation changed from {}/{} to {}/{}",
                    show(old.get("kind")),
                    show(old.get("purity")),
                    show(new.get("kind")),
                    show(new.get("purity"))
                ),
            );
        }
        if old["preservation"] != new["preservation"] {
            recorder.record(
                identity,
                "mapping",
                Disposition::Conditional,
                format!(
                    "preservation changed from {} to {}",
                    text_or(&old["preservation"], "none"),
                    text_or(&new["preservation"], "none")
                ),
            );
        }
        let declared = array(&new["omittedIdentities"]);
        let undeclared: Vec<_> = array(&loss[identity])
            .iter()
            .filter(|item| !declared.contains(item))
            .map(|item| show(Some(item)))
            .collect();
        if !undeclared.is_empty() {
            recorder.record(
                identity,
                "loss",
                Disposition::Breaking,
                format!(
                    "loss is present and undeclared for {}",
                    undeclared.join(", ")
                ),
            );
        }
    }
}

fn vocabulary(before: &Value, after: &Value, vocabulary: &Value, recorder: &mut Recorder) {
    // Preserve the report identity that existing callers use for target
    // evidence. FR-051's source-identity default differs from this behavior.
    let identity = text_or(
        &vocabulary["identity"],
        "ix://agent-ix/filament-core-data/vocabulary",
    );
    let keywords = |value: &Value| -> BTreeSet<String> {
        array(&value["constraintKeywords"])
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect()
    };
    let old_keywords = keywords(before);
    let new_keywords = keywords(after);
    for keyword in old_keywords.difference(&new_keywords) {
        recorder.record(
            identity,
            "constraint-vocabulary",
            Disposition::Breaking,
            format!("the keyword {keyword} was removed"),
        );
    }
    for keyword in new_keywords.difference(&old_keywords) {
        recorder.record(
            identity,
            "constraint-vocabulary",
            Disposition::Additive,
            format!("the keyword {keyword} was added"),
        );
    }
    if let Some(operands) = after["operands"].as_object() {
        for (keyword, operand) in operands {
            if before["operands"]
                .get(keyword)
                .is_some_and(|old| !same(old, operand))
            {
                recorder.record(
                    identity,
                    "constraint-vocabulary",
                    Disposition::Breaking,
                    format!("the operands of {keyword} were retyped"),
                );
            }
        }
    }
    if let Some(scalars) = before["kernelScalars"].as_object() {
        for scalar in scalars
            .keys()
            .filter(|name| after["kernelScalars"].get(*name).is_none())
        {
            recorder.record(
                identity,
                "kernel-scalar",
                Disposition::Breaking,
                format!("the kernel scalar {scalar} was removed"),
            );
        }
    }
    if let Some(scalars) = after["kernelScalars"].as_object() {
        for (scalar, representation) in scalars {
            match before["kernelScalars"].get(scalar) {
                None => recorder.record(
                    identity,
                    "kernel-scalar",
                    Disposition::Additive,
                    format!("the kernel scalar {scalar} was added"),
                ),
                Some(original) if !same(original, representation) => {
                    recorder.record(
                        identity,
                        "kernel-scalar",
                        Disposition::Breaking,
                        format!("the kernel scalar {scalar} was re-represented"),
                    );
                }
                _ => {}
            }
        }
    }
}
