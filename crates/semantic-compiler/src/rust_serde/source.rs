//! Rendering Rust declarations from native Rust Serde model facts.

mod checks;
mod enumeration;
mod newtype;
mod record;

pub use checks::Constraint;
pub use enumeration::{render_enum, Enumeration, Variant};
pub use newtype::{render_newtype, Newtype};
pub(crate) use record::{render_construct_record, ConstructRecord, FrameCheck, StateMutation};

pub(super) fn inert_header(
    display_name: &str,
    identity: &str,
    kind: &str,
    policy: &str,
) -> Vec<String> {
    use super::envelope::escape_doc;

    vec![
        format!("//! {}", escape_doc(display_name)),
        "//!".to_owned(),
        format!("//! Semantic identity: {}.", escape_doc(identity)),
        "//!".to_owned(),
        format!(
            "//! Unknown policy: \x60{}\x60, which is inert for a",
            escape_doc(policy)
        ),
        format!("//! \x60{kind}\x60 — the kind has no unknown member for a policy to govern. The"),
        "//! declared value is carried verbatim in this type's metadata constant.".to_owned(),
        String::new(),
    ]
}
pub use record::{render_record, Record, RecordField};

fn unknown_member_diagnostic(indent: &str) -> impl Iterator<Item = String> + '_ {
    [
        "\"agent-ix.rust-backend.UNKNOWN_MEMBER_SURFACED\",",
        "\"warning\",",
        "\"ix://agent-ix/filament-core-data/rust-backend\",",
        "false,",
    ]
    .into_iter()
    .map(move |line| format!("{indent}{line}"))
}
