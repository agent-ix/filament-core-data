//! The records that one installed declaration type must accept or refuse. The
//! packing tool writes these cases, and the generated consumer includes this
//! file to read them.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The cases of one declaration.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    /// The type's name in TypeScript and Python.
    pub name: String,
    /// The type's name in Rust.
    pub rust: String,
    /// Records that every type returns unchanged. The first is the sample.
    pub accepted: Vec<Value>,
    /// Records that every type refuses.
    pub refused: Vec<Value>,
    /// Members that turn an accepted record back into the sample.
    pub restored: Vec<Restored>,
}

/// One member that is absent or null in an accepted record.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Restored {
    /// Position of the changed record among the accepted ones.
    pub record: usize,
    /// JSON pointer of the object that holds the member.
    pub object: String,
    /// The member's name.
    pub member: String,
}
