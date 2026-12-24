use super::mapping::{sha256, Source};
use super::native::{Consumers, Kind, Profile};
use super::{read_json, revisions, InstalledModule, ISO_PACKAGE, PROVIDER};
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path, process::Output};

pub struct Case<'a> {
    label: &'static str,
    kind: Kind,
    source: Option<&'a Source<'a>>,
    record: Value,
}

impl<'a> Case<'a> {
    pub fn authored(label: &'static str, source: &'a Source<'a>, record: Value) -> Self {
        Self {
            label,
            kind: Kind::Fr,
            source: Some(source),
            record,
        }
    }

    pub fn control(label: &'static str, kind: Kind, record: Value) -> Self {
        Self {
            label,
            kind,
            source: None,
            record,
        }
    }
}

pub fn artifact_key<'a>(source: &'a Source<'_>, id: &'a str) -> (&'a str, &'a str) {
    (source.scope, id)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourceBinding {
    scope: String,
    artifact: String,
    path: String,
    digest: String,
    revision: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    identity: String,
    package: String,
    version: String,
    iso_revision: String,
    provider: String,
    provider_revision: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Producer {
    profile: Profile,
    case: String,
    source: Option<SourceBinding>,
    declaration: Declaration,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    producer: Producer,
    payload_digest: String,
    payload: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
enum Refusal {
    Envelope,
    Selector,
    Declaration,
    Source,
    PayloadDigest,
    PayloadIdentity,
}

#[derive(Debug, PartialEq, Eq)]
struct ScopedIdentities {
    artifact: (String, String),
    criteria: Vec<(String, String, String)>,
    edges: Vec<(String, String, String, String)>,
}

fn declaration(kind: Kind, fr: &str, master: &str, version: &str) -> Declaration {
    if kind == Kind::Exact {
        return Declaration {
            identity: "ix://agent-ix/verdicts/ExactValues".into(),
            package: "agent-ix/verdicts".into(),
            version: "1.0.0".into(),
            iso_revision: String::new(),
            provider: String::new(),
            provider_revision: String::new(),
        };
    }
    Declaration {
        identity: if kind == Kind::Fr { fr } else { master }.into(),
        package: ISO_PACKAGE.into(),
        version: version.into(),
        iso_revision: revisions().iso.clone(),
        provider: PROVIDER.into(),
        provider_revision: revisions().core.clone(),
    }
}

fn source_binding(source: &Source<'_>) -> SourceBinding {
    let artifact = super::artifact_id(source.text);
    let (scope, id) = artifact_key(source, &artifact);
    SourceBinding {
        scope: scope.into(),
        artifact: id.into(),
        path: source.path.into(),
        digest: sha256(source.text.as_bytes()),
        revision: revisions().quoin.clone(),
    }
}

#[implements("FR-182-AC-1", "FR-184-AC-1")]
fn decoded_identities(
    record: &Value,
    source: &SourceBinding,
    catalog: &BTreeMap<String, String>,
) -> Result<ScopedIdentities, Refusal> {
    let artifact = record["id"].as_str().ok_or(Refusal::PayloadIdentity)?;
    if artifact != source.artifact
        || record["type"] != "FR"
        || record["provenance"]["path"] != source.path
        || record["provenance"]["digest"] != source.digest
    {
        return Err(Refusal::PayloadIdentity);
    }
    let criteria = record["acceptanceCriteria"]
        .as_array()
        .ok_or(Refusal::PayloadIdentity)?
        .iter()
        .map(|criterion| {
            let id = criterion["id"].as_str().ok_or(Refusal::PayloadIdentity)?;
            if !id.starts_with(&format!("{artifact}-AC-")) {
                return Err(Refusal::PayloadIdentity);
            }
            Ok((source.scope.clone(), artifact.to_owned(), id.to_owned()))
        })
        .collect::<Result<_, _>>()?;
    let edges = record["relationships"]
        .as_array()
        .ok_or(Refusal::PayloadIdentity)?
        .iter()
        .map(|relationship| {
            let target = relationship["target"]
                .as_str()
                .ok_or(Refusal::PayloadIdentity)?;
            let verb = relationship["type"]
                .as_str()
                .ok_or(Refusal::PayloadIdentity)?;
            if !catalog.contains_key(target) {
                return Err(Refusal::PayloadIdentity);
            }
            Ok((
                source.scope.clone(),
                artifact.to_owned(),
                verb.to_owned(),
                target.to_owned(),
            ))
        })
        .collect::<Result<_, _>>()?;
    Ok(ScopedIdentities {
        artifact: (source.scope.clone(), artifact.to_owned()),
        criteria,
        edges,
    })
}

#[implements("FR-184-AC-1", "FR-184-AC-2")]
fn admit(
    exchanged: &[u8],
    expected_profile: Profile,
    case: &Case<'_>,
    declaration: &Declaration,
    catalog: &BTreeMap<String, String>,
) -> Result<Envelope, Refusal> {
    let envelope: Envelope = serde_json::from_slice(exchanged).map_err(|_| Refusal::Envelope)?;
    if envelope.producer.case != case.label || envelope.producer.profile != expected_profile {
        return Err(Refusal::Selector);
    }
    if &envelope.producer.declaration != declaration {
        return Err(Refusal::Declaration);
    }
    if envelope.producer.source != case.source.map(source_binding) {
        return Err(Refusal::Source);
    }
    if envelope.payload_digest != sha256(&envelope.payload) {
        return Err(Refusal::PayloadDigest);
    }
    let value = serde_json::from_slice(&envelope.payload).map_err(|_| Refusal::Envelope)?;
    compare(case, &value, envelope.producer.source.as_ref(), catalog)?;
    Ok(envelope)
}

fn compare(
    case: &Case<'_>,
    actual: &Value,
    source: Option<&SourceBinding>,
    catalog: &BTreeMap<String, String>,
) -> Result<(), Refusal> {
    if let Some(source) = source {
        if decoded_identities(actual, source, catalog)?
            != decoded_identities(&case.record, source, catalog)?
        {
            return Err(Refusal::PayloadIdentity);
        }
    }
    if *actual != case.record {
        return Err(Refusal::PayloadIdentity);
    }
    Ok(())
}

fn good(profile: Profile, route: &str, label: &str, output: Output) -> Vec<u8> {
    assert!(
        output.status.success(),
        "{profile:?} {route} {label}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        !output.stdout.is_empty(),
        "{profile:?} {route} {label}: absent output"
    );
    output.stdout
}

fn bad(profile: Profile, label: &str, error: Option<&str>, output: Output) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(2),
        "{profile:?} {label}: {stderr}"
    );
    assert!(
        output.stdout.is_empty() && stderr.starts_with("REFUSED "),
        "{profile:?} {label}: {stderr}"
    );
    if let Some(code) = error {
        assert!(stderr.contains(code), "{profile:?} {label}: {stderr}");
    }
}

#[implements("FR-183-AC-1", "FR-183-AC-2", "FR-184-AC-1", "FR-184-AC-2")]
pub fn qualify(
    workspace: &Path,
    scratch: &Path,
    module: &InstalledModule,
    catalog: &BTreeMap<String, String>,
    cases: [Case<'_>; 6],
) {
    let fr = module.binding("FR");
    let master = module.binding("master-requirements");
    let version = module.manifest["version"].as_str().expect("an ISO version");
    let bindings = |kind| declaration(kind, &fr.identity, &master.identity, version);
    let consumers = Consumers::build(
        workspace,
        scratch,
        &module.declarations["ir"],
        &fr,
        &master,
        std::array::from_fn(|index| {
            let case = &cases[index];
            (case.label, case.kind, &case.record)
        }),
    );
    let mut directed = 0;
    let mut authored = Vec::new();
    for case in &cases {
        let input = serde_json::to_vec(&case.record).unwrap();
        let declaration = bindings(case.kind);
        for writer in Profile::ALL {
            let payload = good(
                writer,
                "construct",
                case.label,
                consumers.call(writer, "construct", case.kind, case.label, &input),
            );
            let origin = case.source.map(source_binding);
            let sent = Envelope {
                producer: Producer {
                    profile: writer,
                    case: case.label.into(),
                    source: origin,
                    declaration: declaration.clone(),
                },
                payload_digest: sha256(&payload),
                payload,
            };
            let wire = serde_json::to_vec(&sent).unwrap();
            if writer == Profile::Rust && case.source.is_some() {
                authored.push(sent);
            }
            for reader in Profile::ALL {
                if writer == reader {
                    continue;
                }
                let envelope =
                    admit(&wire, writer, case, &declaration, catalog).unwrap_or_else(|error| {
                        panic!(
                            "{writer:?} {case_label}: {error:?}",
                            case_label = case.label
                        )
                    });
                let result = good(
                    reader,
                    "decode",
                    case.label,
                    consumers.call(reader, "decode", case.kind, case.label, &envelope.payload),
                );
                assert_eq!(
                    compare(
                        case,
                        &read_json(&result),
                        envelope.producer.source.as_ref(),
                        catalog
                    ),
                    Ok(()),
                    "{writer:?} -> {reader:?}, {}",
                    case.label
                );
                directed += 1;
            }
        }
    }
    assert_eq!(directed, 12 * cases.len());
    let [lean, quoin, _, _, _, exact] = &cases;
    refusal_controls(&consumers, lean, quoin, exact);
    swap_controls(&authored, lean, quoin, &bindings(Kind::Fr), catalog);
    println!("qualified four generated profiles and {directed} reads across 12 directed pairs");
}

fn refusal_controls(consumers: &Consumers, lean: &Case<'_>, quoin: &Case<'_>, exact: &Case<'_>) {
    let mut missing = lean.record.clone();
    missing.as_object_mut().unwrap().remove("title");
    let mut criticality = lean.record.clone();
    criticality["criticality"] = json!("unrecognized");
    let mut null = lean.record.clone();
    null["criticality"] = Value::Null;
    let mut wide = exact.record.clone();
    wide["wide"] = json!(9_007_199_254_740_993_u64);
    let mut decimal = exact.record.clone();
    decimal["amount"] = json!(1.25);
    for profile in Profile::ALL {
        for (label, kind, record) in [
            ("required title", Kind::Fr, &missing),
            ("unknown criticality", Kind::Fr, &criticality),
            ("null criticality", Kind::Fr, &null),
            ("numeric wide integer", Kind::Exact, &wide),
            ("numeric decimal", Kind::Exact, &decimal),
        ] {
            let error = (label == "null criticality"
                && matches!(profile, Profile::Pydantic | Profile::Dataclass))
            .then_some("null_not_permitted");
            bad(
                profile,
                label,
                error,
                consumers.call(
                    profile,
                    "decode",
                    kind,
                    label,
                    &serde_json::to_vec(record).unwrap(),
                ),
            );
        }
    }
    for route in ["construct", "bare"] {
        bad(
            Profile::Dataclass,
            "null criticality",
            Some("null_not_permitted"),
            consumers.call(
                Profile::Dataclass,
                route,
                Kind::Fr,
                "invalid",
                &serde_json::to_vec(&null).unwrap(),
            ),
        );
    }
    let mut positional = quoin.record.clone();
    positional["constraints"] = json!([{
        "id":"FR-071-CON-1", "constraint":"One row per clause", "type":"Structural",
        "validation":{"method":"Test","testRefs":[]}, "line":95
    }]);
    positional["criticality"] = json!("high");
    let positional_result = |record: &Value| {
        consumers.call(
            Profile::Dataclass,
            "positional",
            Kind::Fr,
            "criticality",
            &serde_json::to_vec(record).unwrap(),
        )
    };
    let built = good(
        Profile::Dataclass,
        "positional",
        "high criticality",
        positional_result(&positional),
    );
    assert_eq!(read_json(&built)["criticality"], "high");
    positional["criticality"] = Value::Null;
    bad(
        Profile::Dataclass,
        "positional null criticality",
        Some("null_not_permitted"),
        positional_result(&positional),
    );
    let edited = good(
        Profile::Dataclass,
        "construct",
        "edit",
        consumers.call(
            Profile::Dataclass,
            "construct",
            Kind::Fr,
            "edit",
            &serde_json::to_vec(&lean.record).unwrap(),
        ),
    );
    let mut expected = lean.record.clone();
    expected["acceptanceCriteria"][0]["verification"]["annotation"] = json!("authored edit");
    assert_eq!(read_json(&edited), expected);
}

fn swap_controls(
    authored: &[Envelope],
    lean: &Case<'_>,
    quoin: &Case<'_>,
    declaration: &Declaration,
    catalog: &BTreeMap<String, String>,
) {
    let [lean_envelope, quoin_envelope] = authored else {
        panic!("expected two original envelopes");
    };
    let check = |envelope: &Envelope, case: &Case<'_>, reason| {
        let bytes = serde_json::to_vec(envelope).unwrap();
        assert_eq!(
            admit(&bytes, Profile::Rust, case, declaration, catalog).err(),
            Some(reason)
        );
    };
    for (case, original, other) in [
        (lean, lean_envelope, quoin_envelope),
        (quoin, quoin_envelope, lean_envelope),
    ] {
        let mut changed = original.clone();
        changed.payload.clone_from(&other.payload);
        check(&changed, case, Refusal::PayloadDigest);
        changed.payload_digest = sha256(&changed.payload);
        check(&changed, case, Refusal::PayloadIdentity);
        changed = original.clone();
        changed.producer.source.clone_from(&other.producer.source);
        check(&changed, case, Refusal::Source);
        check(other, case, Refusal::Selector);
        changed = original.clone();
        changed.producer.source.as_mut().unwrap().revision = revisions().core.clone();
        check(&changed, case, Refusal::Source);
        changed = original.clone();
        changed.producer.declaration.iso_revision = revisions().quoin.clone();
        check(&changed, case, Refusal::Declaration);
        changed = original.clone();
        changed.producer.declaration.provider_revision = revisions().quoin.clone();
        check(&changed, case, Refusal::Declaration);
    }
}
