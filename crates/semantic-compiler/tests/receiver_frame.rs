//! FR-054: the receiver an interface method takes follows the operation's frame.

use std::fs;
use std::process::Command;

use ix_trace_rs::trace;
use serde_json::{json, Value};

const CONSTRUCTS: &str =
    include_str!("../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json");
const FIND: &str = "ix://agent-ix/orders/RP-001/findById";
const FIELD: &str = "ix://agent-ix/orders/RP-001/known_id";

/// The generated repository trait for the fixture where `findById` declares `frame`.
fn repository(frame: Value) -> String {
    let mut ir: Value = serde_json::from_str(CONSTRUCTS).expect("constructs fixture");
    ir["types"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .filter_map(|ty| ty.get_mut("operations")?.as_array_mut())
        .flatten()
        .find(|operation| operation["identity"] == FIND)
        .expect("fixture operation")["frame"] = frame;
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("ir.json");
    fs::write(&input, serde_json::to_vec(&ir).unwrap()).unwrap();
    let out = scratch.path().join("crate");
    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", "rust", "--ir"])
        .arg(&input)
        .arg("--out-root")
        .arg(&out)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    fs::read_to_string(out.join("src/types/order_repository.rs")).unwrap()
}

fn frame(extra: Value) -> Value {
    let mut frame = json!({"modifies": [], "creates": [], "deletes": []});
    for (key, value) in extra.as_object().unwrap() {
        frame[key] = value.clone();
    }
    frame
}

#[trace("TC-2021", "FR-054-AC-23")]
#[test]
fn a_frame_that_changes_only_the_receiver_takes_a_mutable_receiver() {
    for (name, extra) in [
        ("modifies_receiver", json!({"modifies_receiver": [FIELD]})),
        ("deletes_receiver", json!({"deletes_receiver": true})),
        ("deletes_parameters", json!({"deletes_parameters": ["id"]})),
    ] {
        let source = repository(frame(extra));
        assert!(
            source.contains("fn find_by_id(&mut self,"),
            "{name}:\n{source}"
        );
    }
}

#[trace("TC-2021", "FR-054-AC-23")]
#[test]
fn an_empty_frame_takes_a_shared_receiver() {
    for extra in [
        json!({}),
        json!({"modifies_receiver": [], "deletes_receiver": false, "deletes_parameters": []}),
    ] {
        let source = repository(frame(extra));
        assert!(source.contains("fn find_by_id(&self,"), "{source}");
    }
}
