// Probes for a generated crate whose collection field has a hostile wire name.
// `VALID` and `BROKEN` are prepended by the test that builds the crate.

use agent_ix_conformance::Node;

#[test]
fn a_payload_under_the_hostile_wire_name_round_trips() {
    let wire: serde_json::Value = serde_json::from_str(VALID).unwrap();
    let node: Node = serde_json::from_str(VALID).expect("the valid payload deserializes");
    assert_eq!(serde_json::to_value(&node).unwrap(), wire);
}

#[test]
fn an_element_outside_the_subsetted_collection_is_refused_under_that_path() {
    let refused = serde_json::from_str::<Node>(BROKEN).expect_err("the broken payload is refused");
    let message = refused.to_string();
    assert!(
        message.contains("rejected na\u{ef}ve size.0:") && message.contains("operand held"),
        "{message}"
    );
}
