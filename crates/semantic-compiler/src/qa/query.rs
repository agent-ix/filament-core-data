// SPDX-License-Identifier: AGPL-3.0-or-later
//! Qualification queries for measurement reporting and scoped evidence.

use super::dataset::{day, selected_rows, Format, Partition, Snapshot};
use super::source::path_in;
use super::{digest, invalid, Request, Result, SourceKind};
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use std::{fs, path::Path};

/// One auditable measurement query.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MeasurementQuery {
    /// Inclusive UTC day, in YYYY-MM-DD form.
    pub from: Option<String>,
    /// Exclusive UTC day, in YYYY-MM-DD form.
    pub until: Option<String>,
    /// Exact native tool identity.
    pub tool: Option<String>,
    /// Exact native metric.
    pub metric: Option<String>,
}

impl MeasurementQuery {
    fn check(&self) -> Result<()> {
        if self
            .from
            .iter()
            .chain(&self.until)
            .any(|date| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_err())
            || matches!((&self.from, &self.until), (Some(from), Some(until)) if from >= until)
        {
            return Err(invalid("invalid query day range"));
        }
        Ok(())
    }

    fn timed(&self) -> bool {
        self.from.is_some() || self.until.is_some()
    }

    fn candidate(&self, shard: &Partition) -> bool {
        if shard.kind != SourceKind::Measurement {
            return false;
        }
        if !self.timed() {
            return true;
        }
        if shard.date == "unknown" {
            return false;
        }
        let prefix = |date: &str| date.get(..shard.date.len()).unwrap_or(date).to_owned();
        self.from
            .as_deref()
            .is_none_or(|from| prefix(from) <= shard.date)
            && self.until.as_deref().is_none_or(|until| {
                let until_partition = prefix(until);
                shard.date < until_partition
                    || shard.date == until_partition
                        && shard.partition_spec == 2
                        && !until.ends_with("-01")
            })
    }

    fn measurement(&self, record: &Value) -> bool {
        if self
            .tool
            .as_deref()
            .is_some_and(|tool| record["toolIdentity"] != tool)
        {
            return false;
        }
        !self.timed()
            || day(record.get("timestamp")).is_some_and(|day| {
                self.from.as_ref().is_none_or(|date| day >= *date)
                    && self.until.as_ref().is_none_or(|date| day < *date)
            })
    }
}

#[derive(Serialize)]
struct Observation {
    repository: String,
    collection: String,
    ordinal: usize,
    source_digest: String,
    source_revision: Value,
    config: Value,
    metric: Value,
    plan: Value,
    definition: Value,
    state: Value,
    unit: Value,
    value: Option<f64>,
    population: Option<Value>,
    dimensions: Option<Value>,
}

/// Canonical query counters and digest of the ordered result.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueryResult {
    /// Physical files opened by the query.
    pub files_opened: usize,
    /// Matching source collections.
    pub collections: usize,
    /// Matching observations.
    pub observations: usize,
    /// Observations carrying a measurement.
    pub measured: usize,
    /// Observations whose native state is not_computed.
    pub not_computed: usize,
    /// Digest over ordered scoped observation facts and references.
    pub result_digest: String,
}

#[implements("FR-169-AC-1")]
pub(super) fn report(
    request: &Request,
    query: &MeasurementQuery,
    files: usize,
    records: impl IntoIterator<Item = (String, Value)>,
) -> Result<QueryResult> {
    let mut rows = Vec::new();
    let mut collections = 0;
    for (source_digest, record) in records {
        if !query.measurement(&record) {
            continue;
        }
        let id = record["collectionId"]
            .as_str()
            .ok_or_else(|| invalid("missing collection identity"))?;
        let observations = record["observations"]
            .as_array()
            .ok_or_else(|| invalid("missing observations"))?;
        let before = rows.len();
        for (ordinal, item) in observations.iter().enumerate() {
            if query
                .metric
                .as_deref()
                .is_some_and(|metric| item["metric"] != metric)
            {
                continue;
            }
            rows.push(Observation {
                repository: request.repository.clone(),
                collection: id.to_owned(),
                ordinal,
                source_digest: source_digest.clone(),
                source_revision: record["sourceRevision"].clone(),
                config: record["configDigest"].clone(),
                metric: item["metric"].clone(),
                plan: item["planId"].clone(),
                definition: item["definitionVersion"].clone(),
                state: item["state"].clone(),
                unit: item["unit"].clone(),
                value: item["value"].as_f64(),
                population: item.get("population").map(normalize_population),
                dimensions: item.get("dimensions").cloned(),
            });
        }
        collections += usize::from(rows.len() != before);
    }
    rows.sort_by(|a, b| (&a.collection, a.ordinal).cmp(&(&b.collection, b.ordinal)));
    Ok(QueryResult {
        files_opened: files,
        collections,
        observations: rows.len(),
        measured: rows.iter().filter(|row| row.state == "measured").count(),
        not_computed: rows
            .iter()
            .filter(|row| row.state == "not_computed")
            .count(),
        result_digest: digest(&serde_json::to_vec(&rows)?),
    })
}

fn normalize_population(value: &Value) -> Value {
    let Some(mut object) = value.as_object().cloned() else {
        return value.clone();
    };
    for name in ["matched", "examined"] {
        if let Some(value) = object.get_mut(name) {
            if let Some(number) = value.as_f64() {
                *value = Value::from(number);
            }
        }
    }
    Value::Object(object)
}

/// Query the retained JSON directly for independent comparison.
pub fn query_json(request: &Request, root: &Path, query: &MeasurementQuery) -> Result<QueryResult> {
    request.check()?;
    query.check()?;
    let root = root.canonicalize()?;
    let mut sources = Vec::new();
    for input in request
        .inputs
        .iter()
        .filter(|input| input.kind == SourceKind::Measurement)
    {
        let bytes = fs::read(path_in(&root, &input.path)?)?;
        if digest(&bytes) != input.digest {
            return Err(invalid("source digest differs"));
        }
        sources.push((input.digest.clone(), serde_json::from_slice(&bytes)?));
    }
    report(request, query, sources.len(), sources)
}

/// Query a verified generation, pruning manifest shards by UTC range and kind.
pub fn query_snapshot(
    snapshot: &Snapshot,
    format: Format,
    query: &MeasurementQuery,
) -> Result<QueryResult> {
    query.check()?;
    let (files, records) = selected_rows(snapshot, format, |artifact| {
        query.candidate(&artifact.partition)
    })?;
    let rows = records.into_iter().map(|(_, mut row)| {
        let digest = row["provenance"]["sourceDigest"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        (digest, row["record"].take())
    });
    report(&snapshot.manifest().request, query, files, rows)
}

/// Finding scan summary of a scoped suite at a full commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScanStatus {
    /// No scan record was retained.
    Absent,
    /// Scan found nothing and evaluated rules.
    NoFindings,
    /// Scan evaluated no rules.
    Vacuous,
    /// No rule count was reported and the scan found nothing.
    UnknownCoverage,
    /// The scan retained native findings.
    Findings,
}

/// Summarize a finding envelope before expanding findings.
#[implements("FR-165-AC-2")]
pub fn scan_status(rows: &[Value], repository: &str, suite: &str, commit: &str) -> ScanStatus {
    let scan = rows.iter().find(|row| {
        row["provenance"]["repository"] == repository
            && row["record"]["suite"] == suite
            && row["record"]["commit"] == commit
            && row["record"]["findings"].is_array()
    });
    let Some(scan) = scan else {
        return ScanStatus::Absent;
    };
    let source = &scan["record"];
    if source["rulesEvaluated"].as_u64() == Some(0) {
        return ScanStatus::Vacuous;
    }
    if source["findings"]
        .as_array()
        .is_some_and(|findings| !findings.is_empty())
    {
        return ScanStatus::Findings;
    }
    if source["rulesEvaluated"].as_u64().is_some() {
        ScanStatus::NoFindings
    } else {
        ScanStatus::UnknownCoverage
    }
}

/// A separately traced test binding at an exact source revision.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Binding {
    repository: String,
    revision: String,
    criterion: String,
    suite: String,
    symbol: String,
}

/// A scoped diagnostic with native fields and independent evidence lineage.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostic {
    rule: String,
    severity: Option<String>,
    ordinal: usize,
    finding: Value,
    evidence: Value,
}

/// Return findings grouped by native rule and raw severity for one source revision.
#[implements("FR-165-AC-2")]
pub fn diagnostics(rows: &[Value], repository: &str, commit: &str) -> Vec<Diagnostic> {
    let mut findings = Vec::new();
    for row in rows {
        if row["provenance"]["repository"] != repository || row["record"]["commit"] != commit {
            continue;
        }
        if let Some(entries) = row["record"]["findings"].as_array() {
            for (ordinal, finding) in entries.iter().enumerate() {
                if let Some(rule) = finding["ruleId"].as_str() {
                    findings.push(Diagnostic {
                        rule: rule.to_owned(),
                        severity: finding["severity"].as_str().map(str::to_owned),
                        ordinal,
                        finding: finding.clone(),
                        evidence: row["provenance"].clone(),
                    });
                }
            }
        }
    }
    findings.sort_by(|a, b| {
        (
            &a.rule,
            &a.severity,
            a.evidence["recordId"].as_str(),
            a.ordinal,
        )
            .cmp(&(
                &b.rule,
                &b.severity,
                b.evidence["recordId"].as_str(),
                b.ordinal,
            ))
    });
    findings
}

/// A scoped coverage result that counts bindings separately from executions.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Coverage {
    /// Count of the selected criterion in the admitted obligation input.
    pub criteria: usize,
    /// Count of distinct scoped test bindings.
    pub bound: usize,
    /// Count of those bindings with retained results.
    pub executed: usize,
    /// Distinct executed test bindings by native outcome.
    pub outcomes: Map<String, Value>,
}

/// Count one admitted criterion and the retained results for its traced tests.
#[implements("FR-165-AC-2")]
pub fn coverage(
    repository: &str,
    revision: &str,
    criterion: &str,
    artifact: &Value,
    bindings: &[Binding],
    runs: &[Value],
) -> Result<Coverage> {
    let criteria = artifact["acceptanceCriteria"]
        .as_array()
        .ok_or_else(|| invalid("admitted ISO ArtifactFR must provide acceptance criteria"))?;
    let criteria = criteria
        .iter()
        .filter(|entry| entry["id"] == criterion)
        .count();
    if criteria > 1
        || !super::hex(revision, 40)
        || !artifact["provenance"]["path"]
            .as_str()
            .is_some_and(|path| super::relative(Path::new(path)))
        || !artifact["provenance"]["digest"]
            .as_str()
            .and_then(|digest| digest.strip_prefix("sha256:"))
            .is_some_and(|value| super::hex(value, 64))
    {
        return Err(invalid(
            "ISO criterion identity or source lineage is invalid",
        ));
    }
    let bound = bindings
        .iter()
        .filter(|b| {
            criteria == 1
                && b.repository == repository
                && b.revision == revision
                && b.criterion == criterion
        })
        .map(|b| (b.suite.as_str(), b.symbol.as_str()))
        .collect::<BTreeSet<_>>();
    let mut executed = BTreeSet::new();
    let mut outcomes = Map::new();
    for run in runs {
        let record = &run["record"];
        if run["provenance"]["repository"] != repository || record["commit"] != revision {
            continue;
        }
        let (Some(suite), Some(entries)) = (record["suite"].as_str(), record["entries"].as_array())
        else {
            continue;
        };
        for entry in entries {
            let (Some(symbol), Some(outcome)) =
                (entry["symbol"].as_str(), entry["outcome"].as_str())
            else {
                continue;
            };
            if bound.contains(&(suite, symbol)) && executed.insert((suite, symbol)) {
                let count = outcomes.get(outcome).and_then(Value::as_u64).unwrap_or(0);
                outcomes.insert(outcome.to_owned(), Value::from(count + 1));
            }
        }
    }
    Ok(Coverage {
        criteria,
        bound: bound.len(),
        executed: executed.len(),
        outcomes,
    })
}
