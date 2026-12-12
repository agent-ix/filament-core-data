//! A runtime probe for an independently generated constrained scalar.

use agent_ix_conformance::Text;

// Trace: FR-062-AC-6, FR-062-AC-10.
#[test]
fn constrained_text_checks_wire_values_before_roundtrip() {
    assert!(
        serde_json::from_str::<Text>(r#""""#).is_err(),
        "constrained Text admitted an empty value"
    );
    let text: Text = serde_json::from_str(r#""node""#).unwrap();
    assert_eq!(serde_json::to_string(&text).unwrap(), r#""node""#);
}
