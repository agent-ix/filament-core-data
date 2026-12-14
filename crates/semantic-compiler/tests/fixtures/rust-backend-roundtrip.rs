// Wire probes for a generated crate. `VALID` and `BROKEN` are prepended by the
// test that builds the crate: a payload the document's seed intends to be
// accepted and the same payload with one constraint broken.

use agent_ix_conformance::Node;

#[test]
fn valid_payload_round_trips_to_the_same_json() {
    let wire: serde_json::Value = serde_json::from_str(VALID).unwrap();
    let node: Node = serde_json::from_str(VALID).expect("the valid payload deserializes");
    assert_eq!(serde_json::to_value(&node).unwrap(), wire);
}

#[test]
fn broken_payload_is_refused() {
    let refused = serde_json::from_str::<Node>(BROKEN);
    assert!(refused.is_err(), "accepted: {refused:?}");
}
