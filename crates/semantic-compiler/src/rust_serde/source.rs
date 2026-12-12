//! Rendering Rust declarations from native Rust Serde model facts.

mod checks;
mod enumeration;
mod newtype;
mod record;

pub use checks::Constraint;
pub use enumeration::{render_enum, Enumeration, Variant};
pub use newtype::{render_newtype, Newtype};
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
