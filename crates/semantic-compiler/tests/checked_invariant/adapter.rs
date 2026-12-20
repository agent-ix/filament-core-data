//! One opt-in Rust binding. The driver compiles a reviewed FSL unit into
//! a fresh private directory. Only that handoff is used for native checks.
use agent_ix_requirement::Requirement;
use ix_trace_rs::implements;
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

pub const OWNER: &str = "ix://agent-ix/requirement/Requirement";
pub const CLAUSE: &str = "ix://agent-ix/requirement/clause/Requirement-HasTest";
const REVISION: &str = "1.0.0";
const PACKAGE: &str = "requirement-v1";
const MODEL: &str = include_str!("../model.fsl");
const PROGRAM: &str = include_str!("../program.fsl");

#[derive(Debug, PartialEq)]
pub enum Failure {
    EvidenceUnavailable,
    InvalidBinding,
    Unsupported,
    Unavailable,
    Refused,
    Indeterminate,
    Incomplete,
    InvalidResponse,
    Evaluation,
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Holds,
    Violated,
}

#[derive(Debug, PartialEq)]
pub struct Decision {
    pub identity: String,
    pub source_span: Value,
    pub verdict: Verdict,
}

#[implements("FR-159-AC-1", "FR-159-AC-3")]
fn requirement(verified: bool, tests: Option<&[&str]>) -> Result<Requirement, Failure> {
    let tests = tests.ok_or(Failure::EvidenceUnavailable)?;
    if tests.iter().any(|name| name.trim().is_empty()) {
        return Err(Failure::EvidenceUnavailable);
    }
    let count = i64::try_from(tests.len()).map_err(|_| Failure::EvidenceUnavailable)?;
    Requirement::try_new(count, verified).map_err(|_| Failure::EvidenceUnavailable)
}

#[implements("FR-159-AC-4")]
pub fn invoke(driver: &Path, verb: &str, request: &Value) -> Result<(i32, Value), Failure> {
    let request_path = format!("{verb}-request.json");
    fs::write(&request_path, request.to_string()).map_err(|_| Failure::Evaluation)?;
    let result = Command::new(driver)
        .args([verb, &request_path, "--format", "json"])
        .output()
        .map_err(|_| Failure::Unavailable)?;
    let code = result.status.code().ok_or(Failure::Evaluation)?;
    let report = serde_json::from_slice(&result.stdout).map_err(|_| Failure::InvalidResponse)?;
    Ok((code, report))
}

#[implements("FR-159-AC-2", "FR-159-AC-4")]
pub fn classify(code: i32, report: &Value) -> Result<Verdict, Failure> {
    use Failure::*;
    if report["format"] != "filament-outcome/1" || report["operation"] != "monitor" {
        return Err(InvalidResponse);
    }
    match (code, report["category"].as_str()) {
        (11, Some("indeterminate")) => return Err(Indeterminate),
        (20, Some("refusal")) => return Err(Refused),
        (21, Some("unsupported")) => return Err(Unsupported),
        (22, _) => return Err(Incomplete),
        (30, _) => return Err(Evaluation),
        (0, Some("success")) | (10, Some("violation")) => {}
        _ => return Err(InvalidResponse),
    }
    let [item] = report["items"]
        .as_array()
        .ok_or(InvalidResponse)?
        .as_slice()
    else {
        return Err(InvalidResponse);
    };
    let axes = &item["axes"];
    if report["last_stage"] != "S6a"
        || report["diagnostics"] != json!([])
        || item["clause"] != "HasTest"
        || item["request_index"] != 0
        || item["category"] != report["category"]
        || axes["activation"] != "active"
        || axes["execution"] != "completed"
        || item.get("cause") != Some(&Value::Null)
    {
        return Err(InvalidResponse);
    }
    match (
        code,
        item["result"].as_str(),
        axes["truth"].as_str(),
        axes["settlement"].as_str(),
    ) {
        (0, Some("tested"), Some("true"), Some("closed-scope" | "decisive-witness")) => {
            Ok(Verdict::Holds)
        }
        (10, Some("refuted"), Some("false"), Some("decisive-counterexample")) => {
            Ok(Verdict::Violated)
        }
        _ => Err(InvalidResponse),
    }
}

pub fn inputs() -> Value {
    json!({"models":[{"format":"native-model-unit/1","source":{
        "file":"model.fsl","authority":"agent-ix","identity":"ix://agent-ix/requirement",
        "document":"Requirement","formal_revision":1}}],
        "program":{"source":{"file":"program.fsl","authority":"agent-ix","identity":CLAUSE,
        "document":"Requirement","formal_revision":1}}})
}

#[implements("FR-159-AC-2", "FR-159-AC-3")]
pub fn compile(driver: &Path, revision: u64) -> Result<(), Failure> {
    let mut request = inputs();
    request["program"]["source"]["formal_revision"] = json!(revision);
    request["handoff"] = json!({"directory":"handoff","package_name":PACKAGE,
        "native_join":{"work_units":1_000_000,"storage":16_777_216}});
    let (code, report) = invoke(
        driver,
        "compile",
        &json!({"format":"native-compile/1","request":request}),
    )?;
    if code != 0 || report["category"] != "success" || report["result"]["kind"] != "packaged" {
        return Err(Failure::InvalidBinding);
    }
    Ok(())
}

pub fn read(path: &str) -> Result<Value, Failure> {
    let bytes = fs::read(path).map_err(|_| Failure::InvalidBinding)?;
    serde_json::from_slice(&bytes).map_err(|_| Failure::InvalidBinding)
}

#[implements("FR-159-AC-2", "FR-159-AC-3")]
pub fn bind<'a>(
    ir: &'a Value,
    owner: &str,
    package: &Value,
    inventory: &Value,
) -> Result<&'a Value, Failure> {
    use Failure::InvalidBinding;
    let types = ir["types"].as_array().ok_or(InvalidBinding)?;
    let mut matches = types.iter().filter(|ty| ty["identity"] == owner);
    let ty = matches.next().ok_or(InvalidBinding)?;
    if owner != OWNER
        || matches.next().is_some()
        || ir["package"]["identity"] != "agent-ix/requirement"
        || ir["package"]["version"] != REVISION
        || ir["source"]["version"] != REVISION
    {
        return Err(InvalidBinding);
    }
    let [clause] = ty["clauses"].as_array().ok_or(InvalidBinding)?.as_slice() else {
        return Err(InvalidBinding);
    };
    if clause["language"] != "filament" {
        return Err(Failure::Unsupported);
    }
    let [claim] = package["claim_names"]
        .as_array()
        .ok_or(InvalidBinding)?
        .as_slice()
    else {
        return Err(InvalidBinding);
    };
    let header = "invariant HasTest using P on M::Requirement at current {";
    let (_, body) = PROGRAM.split_once(header).ok_or(InvalidBinding)?;
    let expression = body.trim().strip_suffix('}').ok_or(InvalidBinding)?.trim();
    if clause["identity"] != CLAUSE
        || clause["clauseId"] != "HasTest"
        || clause["text"] != expression
        || !clause["sourceSpan"].is_object()
        || package["contract_version"] != "filament.checked-package/v2"
        || package["name"] != PACKAGE
        || claim["name"] != clause["clauseId"]
        || claim["declaration"]["package"] != PACKAGE
        || claim["declaration"]["path"][2] != "invariant"
        || claim["declaration_region"]["source"]
            != json!({"authority":"agent-ix","identity":CLAUSE})
        || inventory["source"] != json!({"document":"Requirement","revision":1})
        || fs::read_to_string("handoff/models/0.json").as_deref().ok() != Some(MODEL)
        || fs::read_to_string("handoff/sources/source/program.fsl")
            .as_deref()
            .ok()
            != Some(PROGRAM)
    {
        return Err(InvalidBinding);
    }
    Ok(clause)
}

#[implements("FR-159-AC-2")]
pub fn observation(value: &Requirement) -> Result<Value, Failure> {
    let anchor = json!({"kind":"handler","name":"validate"});
    let population = "ix://agent-ix/requirement/requirements";
    let snapshot = json!({"format":"filament.state.snapshot/v1","observation":"current",
    "identity":{"authority":"agent-ix","identity":"test:current"},"anchor":anchor,
    "model":{"identity":"agent-ix/requirement"},
    "populations":[{"population":population,"complete":true,"objects":[
        {"key":"FR-001","type":OWNER,"fields":{"verified":{"boolean":value.verified},
         "testCount":{"integer":value.test_count.to_string()}}}
    ]}]});
    fs::write("current.json", snapshot.to_string()).map_err(|_| Failure::Evaluation)?;
    Ok(
        json!({"selection":{"clause":{"name":"HasTest","observation":"current",
        "self":{"population":population,"key":"FR-001"},"anchor":anchor}},
        "observations":{"current":"current.json"}}),
    )
}

#[implements("FR-159-AC-2", "FR-159-AC-3", "FR-159-AC-4")]
pub fn check(
    driver: &Path,
    ir: &Value,
    verified: bool,
    tests: Option<&[&str]>,
) -> Result<Decision, Failure> {
    // A standalone generated value has no evidence of a completed lookup.
    // Construct the receiver here so a caller cannot pass a claimed count.
    let value = requirement(verified, tests)?;
    let clause = bind(
        ir,
        OWNER,
        &read("handoff/checked-package.json")?,
        &read("handoff/inventory.json")?,
    )?;
    let request = json!({"format":"native-run/1","request":{"models":inputs()["models"],
        "package":{"directory":"handoff"},"clause":observation(&value)?}});
    let (code, report) = invoke(driver, "run", &request)?;
    Ok(Decision {
        identity: clause["identity"]
            .as_str()
            .ok_or(Failure::InvalidBinding)?
            .to_owned(),
        source_span: clause["sourceSpan"].clone(),
        verdict: classify(code, &report)?,
    })
}
