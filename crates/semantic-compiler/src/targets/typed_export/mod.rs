//! The typed exports: the JSON Schema bundle of a document, prepared in Rust
//! and handed to a pinned third-party generator.

use agent_ix_semantic_ir::json::{parse, Json};

use crate::json_schema::JsonSchemaFile;

pub mod csharp;
pub mod java;
pub(super) mod prepare;
pub mod runner;

/// One file of a generated package.
pub struct Source {
    /// Package-relative path.
    pub path: String,
    /// The identity of the type the file declares.
    pub identity: Option<String>,
    /// Its text.
    pub text: String,
}

/// The documents of a JSON Schema projection, without its index, as
/// `(name, identity, schema)`.
pub(crate) fn documents(files: &[JsonSchemaFile]) -> Result<Vec<(String, String, Json)>, String> {
    files
        .iter()
        .filter(|file| file.path != "index.json")
        .map(|file| {
            let schema = parse(&file.text).map_err(|error| error.to_string())?;
            let name = file.path.strip_suffix(".json").unwrap_or(&file.path);
            let identity = file
                .semantic_identities
                .first()
                .cloned()
                .unwrap_or_default();
            Ok((name.to_owned(), identity, schema))
        })
        .collect()
}

/// The ASCII words of `name`, joined in camel case.
fn camel(name: &str, upper_first: bool) -> String {
    let mut out = String::new();
    for word in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut chars = word.chars();
        let Some(first) = chars.next() else {
            continue;
        };
        out.push(if out.is_empty() && !upper_first {
            first.to_ascii_lowercase()
        } else {
            first.to_ascii_uppercase()
        });
        out.extend(chars);
    }
    out
}
