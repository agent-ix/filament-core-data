//! Consumer compiled against the ordinary model and its generated companion.
#![cfg(test)]

pub mod generated {
    include!("generated/contracts/checked.rs");
}

pub mod changed_clause {
    include!("changed_clause.rs");
}

pub mod changed_signature {
    include!("changed_signature.rs");
}

use checked_contracts::{
    ApprovedPackage, Completion, Decision, FailureCode, Operation, Receiver, ReceiverModel,
    Runtime, ValueKind, Verdict,
};
use contract_model::{support::Nullable, Other, Workflow};
use generated::workflow::{self, nullable, optional, probe, set};
use ix_trace_rs::trace;
use std::{
    env,
    path::{Path, PathBuf},
};

const POPULATION: &str = "ix://agent-ix/checked-contract-demo/workflows";
const OWNER: &str = "ix://agent-ix/checked-contract-demo/Workflow";
const EXACT: i64 = 9_007_199_254_740_992;

fn approval() -> ApprovedPackage {
    serde_json::from_str(include_str!("approval.json")).unwrap()
}

fn driver() -> PathBuf {
    PathBuf::from(env::var_os("FSL").unwrap())
}

fn runtime<'a>(driver: &'a Path, approved: &'a ApprovedPackage) -> Runtime<'a> {
    Runtime::new(driver, Path::new("handoff"), approved)
}

fn outcome(decisions: Vec<Decision>) -> Result<Verdict, FailureCode> {
    assert_eq!(decisions.len(), 1);
    decisions
        .into_iter()
        .next()
        .unwrap()
        .outcome
        .map_err(|failure| {
            eprintln!("FSL check returned {failure:?}");
            failure.code
        })
}

#[test]
#[trace(
    "TC-2447",
    "TC-2452",
    "TC-2453",
    "FR-160-AC-2",
    "FR-162-AC-1",
    "FR-162-AC-2"
)]
fn invariant_and_before_use_real_fsl() {
    let approval = approval();
    let driver = driver();
    let runtime = runtime(&driver, &approval);
    let ready = Workflow::try_new(1, true).unwrap();
    let pending = Workflow::try_new(1, false).unwrap();
    assert_eq!(
        outcome(workflow::invariants(&runtime, POPULATION, &ready)),
        Ok(Verdict::Holds)
    );
    let negative = workflow::invariants(&runtime, POPULATION, &pending);
    assert_eq!(negative[0].check.owner, OWNER);
    assert_eq!(negative[0].check.span.unwrap().path, "types/main.tsp");
    assert_eq!(outcome(negative), Ok(Verdict::Violated));
    let other = Other::try_new(false).unwrap();
    let foreign = generated::other::invariants(&runtime, POPULATION, &other);
    assert_ne!(foreign[0].check.clause, workflow::INVARIANTS[0].clause);
    assert_eq!(outcome(foreign), Err(FailureCode::Binding));

    for (n, expected) in [(EXACT, Verdict::Holds), (-1, Verdict::Violated)] {
        let capture = probe::prepare(POPULATION, &ready, &probe::Arguments { n }).unwrap();
        assert_eq!(outcome(capture.before(&runtime)), Ok(expected));
    }
}

#[test]
#[trace(
    "TC-2455",
    "TC-2456",
    "TC-2457",
    "FR-163-AC-1",
    "FR-163-AC-2",
    "FR-163-AC-3"
)]
fn post_uses_captured_state_and_exact_return() {
    let approval = approval();
    let driver = driver();
    let runtime = runtime(&driver, &approval);
    let prior = Workflow::try_new(1, false).unwrap();
    let capture = probe::prepare(POPULATION, &prior, &probe::Arguments { n: EXACT }).unwrap();
    for (result, expected) in [(EXACT, Verdict::Holds), (EXACT + 1, Verdict::Violated)] {
        assert_eq!(
            outcome(capture.after(
                &runtime,
                Some((POPULATION, &prior)),
                Completion::Returned(&result)
            )),
            Ok(expected)
        );
    }

    let mut application_value = Workflow::try_new(1, false).unwrap();
    let capture = set::prepare(
        POPULATION,
        &application_value,
        &set::Arguments { flag: true },
    )
    .unwrap();
    application_value.ready = true;
    assert_eq!(
        outcome(capture.after(
            &runtime,
            Some((POPULATION, &application_value)),
            Completion::Returned(&())
        )),
        Ok(Verdict::Holds)
    );
    assert_eq!(
        outcome(capture.after(
            &runtime,
            Some((POPULATION, &prior)),
            Completion::Returned(&())
        )),
        Ok(Verdict::Violated)
    );
    let other = Workflow::try_new(2, true).unwrap();
    assert_eq!(
        outcome(capture.after(
            &runtime,
            Some((POPULATION, &other)),
            Completion::Returned(&())
        )),
        Err(FailureCode::InvalidInput)
    );
    assert_eq!(
        outcome(capture.after(
            &runtime,
            Some(("different", &application_value)),
            Completion::Returned(&())
        )),
        Err(FailureCode::InvalidInput)
    );
    assert_eq!(
        outcome(capture.after(
            &runtime,
            Some(("", &application_value)),
            Completion::Returned(&())
        )),
        Err(FailureCode::MissingInput)
    );
    assert_eq!(
        outcome(capture.after(&runtime, None, Completion::Skipped)),
        Err(FailureCode::Skipped)
    );
    assert_eq!(
        outcome(capture.after(&runtime, None, Completion::Failed)),
        Err(FailureCode::OperationFailed)
    );
}

#[test]
#[trace("TC-2454", "TC-2458", "FR-162-AC-3", "FR-164-AC-1")]
fn unsupported_presence_and_invalid_input_have_no_verdict() {
    let approved = approval();
    let driver = driver();
    let runtime = runtime(&driver, &approved);
    let prior = Workflow::try_new(1, false).unwrap();

    let omitted = optional::Arguments { n: None };
    let value = optional::Arguments { n: Some(3) };
    assert_eq!(
        serde_json::to_value(&omitted).unwrap(),
        serde_json::json!({})
    );
    assert_eq!(
        serde_json::to_value(&value).unwrap(),
        serde_json::json!({"n": 3})
    );
    assert_eq!(
        optional::prepare(POPULATION, &prior, &omitted)
            .unwrap_err()
            .code,
        FailureCode::Unsupported
    );
    let null = Nullable::Null;
    assert_eq!(
        serde_json::to_value::<&Nullable<i64>>(&null).unwrap(),
        serde_json::Value::Null
    );
    let nullable = nullable::prepare(POPULATION, &prior, &nullable::Arguments { n: 1 }).unwrap();
    assert_eq!(
        outcome(nullable.after(
            &runtime,
            Some((POPULATION, &prior)),
            Completion::Returned(&null)
        )),
        Err(FailureCode::Unsupported)
    );

    let capture = probe::prepare(POPULATION, &prior, &probe::Arguments { n: 1 }).unwrap();
    assert_eq!(
        outcome(capture.after(&runtime, Some((POPULATION, &prior)), Completion::Missing)),
        Err(FailureCode::MissingInput)
    );
    assert_eq!(
        outcome(capture.after(&runtime, None, Completion::Returned(&1))),
        Err(FailureCode::MissingInput)
    );

    // Exercise admission of a malformed invocation through the same checked
    // selector. The generated probe API itself accepts only an integer.
    static WRONG_KIND: Operation = Operation {
        receiver: ReceiverModel {
            owner: OWNER,
            key: Some("id"),
            fields: Some(&[("id", ValueKind::Integer), ("ready", ValueKind::Boolean)]),
        },
        callable: checked_contracts::Callable {
            identity: "ix://agent-ix/checked-contract-demo/Workflow/probe",
            name: "probe",
        },
        parameters: Some(&[("n", ValueKind::Integer)]),
        result: Some(Some(ValueKind::Boolean)),
    };
    let capture = WRONG_KIND
        .prepare(
            Receiver {
                population: POPULATION,
                value: &prior,
            },
            &probe::Arguments { n: 1 },
        )
        .unwrap();
    let report = capture.after(
        &runtime,
        &probe::AFTER[0],
        Some(Receiver {
            population: POPULATION,
            value: &prior,
        }),
        Completion::Returned(true),
    );
    let failure = report.outcome.unwrap_err();
    assert_eq!(failure.code, FailureCode::InvalidInput);
    assert_eq!(
        failure.cause,
        Some((
            "invalid_runtime_input".to_owned(),
            "wrong-value-kind".to_owned()
        ))
    );
}

#[test]
#[trace(
    "TC-2449",
    "TC-2450",
    "TC-2451",
    "FR-161-AC-1",
    "FR-161-AC-2",
    "FR-161-AC-3"
)]
fn reviewed_binding_precedes_launch() {
    let absent = Path::new("/missing/plat-2353-fsl");
    let approved = approval();
    let runtime = runtime(absent, &approved);
    let prior = Workflow::try_new(1, true).unwrap();
    assert_eq!(generated::CONTENT_ID, approved.native_content_id);
    assert_eq!(
        outcome(workflow::invariants(&runtime, POPULATION, &prior)),
        Err(FailureCode::Unavailable)
    );
    assert_eq!(
        outcome(changed_clause::workflow::invariants(
            &runtime, POPULATION, &prior
        )),
        Err(FailureCode::Stale)
    );
    assert_eq!(
        outcome(changed_signature::workflow::invariants(
            &runtime, POPULATION, &prior
        )),
        Err(FailureCode::Stale)
    );

    let mut changed = approval();
    changed.formal_revision += 1;
    assert_eq!(
        outcome(workflow::invariants(
            &self::runtime(absent, &changed),
            POPULATION,
            &prior
        )),
        Err(FailureCode::Stale)
    );
    changed = approval();
    changed.native_version = "2.0.0".to_owned();
    assert_eq!(
        outcome(workflow::invariants(
            &self::runtime(absent, &changed),
            POPULATION,
            &prior
        )),
        Err(FailureCode::Stale)
    );
    changed = approval();
    changed.files[0].sha256.clear();
    assert_eq!(
        outcome(workflow::invariants(
            &self::runtime(absent, &changed),
            POPULATION,
            &prior
        )),
        Err(FailureCode::Stale)
    );

    let capture = probe::prepare(POPULATION, &prior, &probe::Arguments { n: 1 }).unwrap();
    changed = approval();
    changed.claims[1].claim = vec!["After".to_owned()];
    assert_eq!(
        outcome(capture.before(&self::runtime(absent, &changed))),
        Err(FailureCode::Binding)
    );
    changed = approval();
    changed.claims[2].claim = vec!["Changed".to_owned()];
    assert_eq!(
        outcome(capture.after(
            &self::runtime(absent, &changed),
            Some((POPULATION, &prior)),
            Completion::Returned(&1),
        )),
        Err(FailureCode::Binding)
    );
    changed = approval();
    changed.claims[0].owner = generated::other::INVARIANTS[0].owner.to_owned();
    changed.claims[0].clause = generated::other::INVARIANTS[0].clause.to_owned();
    let other = Other::try_new(true).unwrap();
    assert_eq!(
        outcome(generated::other::invariants(
            &self::runtime(absent, &changed),
            POPULATION,
            &other
        )),
        Err(FailureCode::Binding)
    );
}
