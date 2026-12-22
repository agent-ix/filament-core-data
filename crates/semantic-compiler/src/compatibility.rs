//! The compiler's full FR-051 compatibility report.

mod evidence;
mod numbers;
mod semantic;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

use agent_ix_semantic_ir::json::{parse, try_to_canonical_string, Json};
use agent_ix_semantic_ir::normalize;
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const FAMILY_MAP: &str = include_str!("../data/compatibility-family-map.json");
const UNKNOWN_SOURCE: &str = "ix://agent-ix/unknown/source";

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Family {
    ProfileAuthority,
    MappingLoss,
    Vocabulary,
    GeneratedApi,
    ProtobufReservation,
    DeployedConsumers,
}

impl Family {
    pub(crate) const ALL: [Self; 6] = [
        Self::ProfileAuthority,
        Self::MappingLoss,
        Self::Vocabulary,
        Self::GeneratedApi,
        Self::ProtobufReservation,
        Self::DeployedConsumers,
    ];

    fn required_gate(self) -> &'static str {
        match self {
            Self::ProfileAuthority => "profile and authority families need profile documents",
            Self::MappingLoss => "mapping and loss families need mapping documents",
            Self::Vocabulary => "the constraint-vocabulary and kernel-scalar families need a declared constraint vocabulary",
            Self::GeneratedApi => "the generated-api family needs per-target dispositions",
            Self::ProtobufReservation => "the protobuf-reservation family needs a Protobuf reservation registry",
            Self::DeployedConsumers => "the deployed-consumer family needs reviewed consumer dispositions",
        }
    }
}

/// Compatibility dispositions in ascending order of restrictiveness.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Disposition {
    /// No observed compatibility impact.
    Patch,
    /// An addition an admitted consumer can accept.
    Additive,
    /// Compatibility depends on consumer or target behavior.
    Conditional,
    /// Consumer evidence is unavailable.
    Unknown,
    /// Existing consumers can break.
    Breaking,
    /// The proposed change violates a compatibility requirement.
    Invalid,
}

/// Freshness of the caller's consumer evidence.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConsumerEvidence {
    /// Consumer evidence is current.
    #[default]
    Current,
    /// Consumer evidence is stale.
    Stale,
    /// Consumer evidence is unavailable.
    Unknown,
}

/// One backend's disposition for a change.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetResult {
    /// The qualified backend target.
    pub target: String,
    /// The backend's observed disposition.
    pub disposition: Disposition,
}

/// One observed semantic or evidence change.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    /// Stable identity of the changed declaration or evidence subject.
    pub identity: String,
    /// Published compatibility family.
    pub family: String,
    /// Published surface on which the change was observed.
    pub surface: String,
    /// The most restrictive applicable disposition for this observation.
    pub disposition: Disposition,
    /// Why the observation was classified this way.
    pub rationale: String,
    /// Consumers whose policies the caller provided, in caller order.
    pub affected_consumers: Vec<String>,
    /// Target results selected by identity, or the caller's wildcard.
    pub target_results: Vec<TargetResult>,
}

/// A complete compatibility report in the published 1.0.0 shape.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompatibilityReport {
    /// The compatibility report format version.
    pub contract_version: &'static str,
    /// Freshness of the supplied consumer evidence.
    pub consumer_evidence_status: ConsumerEvidence,
    /// Observations in identity and rationale order.
    pub changes: Vec<Change>,
    /// The most restrictive disposition of the changes.
    pub aggregate_disposition: Disposition,
    /// Missing evidence required to classify additional families.
    pub required_gates: Vec<String>,
    /// Legacy bridges the caller declares are retained.
    pub retained_bridges: Vec<String>,
}

/// Why a compatibility report could not be produced.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DiffError {
    /// A document declares an unsupported Semantic IR contract version.
    UnsupportedContract {
        /// Which document was refused.
        side: &'static str,
        /// Its declared version, or `undefined` if absent.
        version: String,
    },
    /// The request, schema or report data cannot be represented by the contract.
    Invalid(String),
}

impl fmt::Display for DiffError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedContract { side, version } => write!(
                formatter,
                "the {side} document declares contract version {version}; this compiler supports 2.0.0"
            ),
            Self::Invalid(message) => formatter.write_str(message),
        }
    }
}

impl std::error::Error for DiffError {}

#[derive(Deserialize)]
struct FamilyMap {
    families: BTreeMap<String, FamilyMapping>,
}

#[derive(Deserialize)]
struct FamilyMapping {
    family: String,
    surface: String,
}

/// Compares two Semantic IR 2.0.0 documents and the optional FR-051 evidence.
///
/// The evidence object accepts the published diff request's consumer policies,
/// per-target results, profiles, mappings, reservations, vocabulary, generated
/// names, observed loss and retained bridges. The result validates against the
/// embedded compatibility report schema.
#[implements(
    "FR-051-AC-1",
    "FR-051-AC-2",
    "FR-051-AC-5",
    "FR-051-AC-6",
    "FR-051-AC-11"
)]
pub fn diff(old: &Value, new: &Value, evidence: &Value) -> Result<CompatibilityReport, DiffError> {
    compare_with_missing_families(old, new, evidence).map(|(report, _)| report)
}

pub(crate) fn compare_with_missing_families(
    old: &Value,
    new: &Value,
    evidence: &Value,
) -> Result<(CompatibilityReport, Vec<Family>), DiffError> {
    // Every read below sees the integer text `-0` as `0`: serde_json keeps it
    // apart, where an unsigned read fails and value equality differs.
    let (old, new, evidence) = (
        &without_negative_zero(old),
        &without_negative_zero(new),
        &without_negative_zero(evidence),
    );
    for (side, document) in [("old", old), ("new", new)] {
        if document["contractVersion"].as_str() != Some("2.0.0") {
            return Err(DiffError::UnsupportedContract {
                side,
                version: diagnostic_fragment(&show(document.get("contractVersion"))),
            });
        }
    }
    let old_bytes = normalized_bytes(old)?;
    let new_bytes = normalized_bytes(new)?;
    let mut observations = Recorder::default();
    let evidence = evidence::Evidence::new(evidence)?;
    let artifact = new["source"]["identity"].as_str().unwrap_or(UNKNOWN_SOURCE);
    if old_bytes != new_bytes {
        semantic::diff(old, new, &evidence, &mut observations)?;
    }
    let missing = evidence::diff(&evidence, &mut observations);
    let mut required_gates = missing
        .iter()
        .map(|family| family.required_gate().to_owned())
        .collect::<Vec<_>>();
    if observations.entries.is_empty() {
        observations.record(
            artifact,
            "documentation",
            Disposition::Patch,
            "the two contracts have no classified surface changes",
        );
    }
    let changes = observations.finish(&evidence, artifact)?;
    required_gates.sort_by(|left, right| compare_text(left, right));
    let mut retained_bridges = evidence.retained_bridges()?;
    retained_bridges.sort_by(|left, right| compare_text(left, right));
    let report = CompatibilityReport {
        contract_version: "1.0.0",
        consumer_evidence_status: evidence.status(),
        aggregate_disposition: changes
            .iter()
            .map(|change| change.disposition)
            .max()
            .unwrap_or(Disposition::Patch),
        changes,
        required_gates,
        retained_bridges,
    };
    validate_report(&report)?;
    Ok((report, missing))
}

/// A copy of `value` with every integer `-0` written as `0`.
fn without_negative_zero(value: &Value) -> Value {
    let mut copy = value.clone();
    let mut pending = vec![&mut copy];
    while let Some(node) = pending.pop() {
        match node {
            Value::Number(number) if number.as_str() == "-0" => *number = 0.into(),
            Value::Array(items) => pending.extend(items),
            Value::Object(members) => pending.extend(members.values_mut()),
            _ => {}
        }
    }
    copy
}

fn validate_report(report: &CompatibilityReport) -> Result<(), DiffError> {
    use agent_ix_semantic_schema::{COMMON, COMPATIBILITY_REPORT};
    static VALIDATOR: OnceLock<Result<jsonschema::Validator, String>> = OnceLock::new();
    let validator = VALIDATOR
        .get_or_init(|| crate::embedded_schema::validator(COMPATIBILITY_REPORT, &[COMMON]))
        .as_ref()
        .map_err(|error| DiffError::Invalid(error.clone()))?;
    let value =
        serde_json::to_value(report).map_err(|error| DiffError::Invalid(error.to_string()))?;
    validator
        .validate(&value)
        .map_err(|error| DiffError::Invalid(format!("invalid compatibility report: {error}")))
}

#[derive(Default)]
struct Recorder {
    entries: Vec<Observation>,
}

struct Observation {
    identity: String,
    family: &'static str,
    disposition: Disposition,
    rationale: String,
}

impl Recorder {
    fn record(
        &mut self,
        identity: impl Into<String>,
        family: &'static str,
        disposition: Disposition,
        rationale: impl Into<String>,
    ) {
        self.entries.push(Observation {
            identity: identity.into(),
            family,
            disposition,
            rationale: rationale.into(),
        });
    }

    #[implements("FR-051-AC-3", "FR-051-AC-42")]
    fn finish(
        self,
        evidence: &evidence::Evidence<'_>,
        artifact: &str,
    ) -> Result<Vec<Change>, DiffError> {
        static MAP: OnceLock<Result<FamilyMap, serde_json::Error>> = OnceLock::new();
        let map = MAP
            .get_or_init(|| serde_json::from_str(FAMILY_MAP))
            .as_ref()
            .map_err(|error| DiffError::Invalid(error.to_string()))?;
        let mut changes = Vec::with_capacity(self.entries.len());
        for observation in self.entries {
            let mapped = map.families.get(observation.family).ok_or_else(|| {
                DiffError::Invalid(format!("unmapped observed family: {}", observation.family))
            })?;
            let targets = evidence.target_results(&observation.identity);
            let mut disposition = observation.disposition;
            if evidence.status() == ConsumerEvidence::Unknown {
                disposition = disposition.max(Disposition::Unknown);
            }
            for target in targets {
                disposition = disposition.max(target.disposition);
            }
            changes.push(Change {
                identity: observation.identity,
                family: mapped.family.clone(),
                surface: mapped.surface.clone(),
                disposition,
                rationale: observation.rationale,
                affected_consumers: evidence.consumers().to_vec(),
                target_results: targets.to_vec(),
            });
        }
        let targets = evidence.artifact_target_results();
        if let Some(disposition) = targets.iter().map(|result| result.disposition).max() {
            changes.push(Change {
                identity: artifact.to_owned(),
                family: "generated-api".to_owned(),
                surface: "target".to_owned(),
                disposition,
                rationale: "target results apply to the artifact as a whole".to_owned(),
                affected_consumers: evidence.consumers().to_vec(),
                target_results: targets.to_vec(),
            });
        }
        changes.sort_by(|left, right| {
            compare_text(&left.identity, &right.identity)
                .then_with(|| compare_text(&left.rationale, &right.rationale))
        });
        Ok(changes)
    }
}

fn compare_text(left: &str, right: &str) -> std::cmp::Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

fn diagnostic_fragment(value: &str) -> String {
    let text = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.encode_utf16().count() <= 120 {
        return text;
    }
    let mut units = 0;
    let mut result: String = text
        .chars()
        .take_while(|character| {
            units += character.len_utf16();
            units < 120
        })
        .collect();
    result.push('…');
    result
}

fn array(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn by_identity(value: &Value) -> BTreeMap<&str, &Value> {
    array(value)
        .iter()
        .filter_map(|entry| Some((entry["identity"].as_str()?, entry)))
        .collect()
}

fn show(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(value) => value.to_string(),
        None => "undefined".to_owned(),
    }
}

fn text_or<'a>(value: &'a Value, fallback: &'a str) -> &'a str {
    value.as_str().unwrap_or(fallback)
}

fn same(left: &Value, right: &Value) -> bool {
    let mut pairs = vec![(left, right)];
    while let Some((left, right)) = pairs.pop() {
        match (left, right) {
            (Value::Array(left), Value::Array(right)) if left.len() == right.len() => {
                pairs.extend(left.iter().zip(right));
            }
            (Value::Object(left), Value::Object(right)) if left.len() == right.len() => {
                for (key, value) in left {
                    let Some(other) = right.get(key) else {
                        return false;
                    };
                    pairs.push((value, other));
                }
            }
            (Value::Number(left), Value::Number(right)) if left.as_f64() == right.as_f64() => {}
            (Value::Null, Value::Null) => {}
            (Value::String(left), Value::String(right)) if left == right => {}
            (Value::Bool(left), Value::Bool(right)) if left == right => {}
            _ => return false,
        }
    }
    true
}

fn canonical(value: &Value) -> Result<String, DiffError> {
    let parsed =
        parse(&value.to_string()).map_err(|error| DiffError::Invalid(error.to_string()))?;
    try_to_canonical_string(&parsed).map_err(|error| DiffError::Invalid(error.to_string()))
}

fn normalized_bytes(document: &Value) -> Result<String, DiffError> {
    let json =
        parse(&document.to_string()).map_err(|error| DiffError::Invalid(error.to_string()))?;
    let encoded = normalize::normalized(&Json::Object(vec![("ir".into(), json)]));
    if encoded.is_empty() {
        return Err(DiffError::Invalid(
            "compatibility input did not normalize to finite JSON".into(),
        ));
    }
    Ok(encoded)
}
