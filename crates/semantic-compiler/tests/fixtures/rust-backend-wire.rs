//! Runtime probes for a freshly generated Rust crate.

use agent_ix_conformance::{
    support::{Nullable, SourceLocusPath},
    Node,
};

// Trace: FR-054-AC-4.
#[test]
fn absent_and_present_null_stay_distinct() {
    let absent: Node = serde_json::from_str(r#"{"id":"node","elapsed":0}"#).unwrap();
    let explicit: Node = serde_json::from_str(r#"{"id":"node","elapsed":0,"label":null}"#).unwrap();
    assert_eq!(absent.label, None);
    assert_eq!(explicit.label, Some(Nullable::Null));
    assert!(serde_json::to_value(absent).unwrap().get("label").is_none());
    assert_eq!(
        serde_json::to_value(explicit).unwrap()["label"],
        serde_json::Value::Null
    );
}

// Trace: FR-057-AC-12.
#[test]
fn source_path_refuses_carriage_return() {
    assert!(
        SourceLocusPath::try_new("dir/a\rb".to_owned()).is_err(),
        "path carrying U+000D: dir/a\\rb"
    );
}

// Trace: FR-057-AC-12.
#[test]
fn source_path_refuses_u2028() {
    assert!(
        SourceLocusPath::try_new("dir/a\u{2028}b".to_owned()).is_err(),
        "path carrying U+2028: dir/a\\u{{2028}}b"
    );
}

// Trace: FR-057-AC-12.
#[test]
fn source_path_refuses_c_drive() {
    assert!(
        SourceLocusPath::try_new("C:relative".to_owned()).is_err(),
        "path carrying drive prefix: C:relative"
    );
}
