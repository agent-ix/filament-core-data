//! Package manifest and the static generated type export surface.

use super::literals::{const_item, rust_string, Literal};
use super::names::{crate_name, NameRefusal};
use crate::targets::GENERATED_SOURCE_LICENSE;
use ix_trace_rs::implements;
use std::collections::BTreeSet;
use std::fmt::Write;

const CARGO: &str = include_str!("templates/Cargo.toml.txt");
const README: &str = include_str!("templates/README.md");
const LICENSE: &str = include_str!("../../../../LICENSE");

/// The information the crate-wide export surface needs about a rendered type.
pub struct Export<'a> {
    /// Semantic identity recorded in the generated enum.
    pub identity: &'a str,
    /// Module that owns this declaration.
    pub module_name: &'a str,
    /// Name re-exported at the crate root.
    pub type_name: &'a str,
    /// Derived documentation parts for the enum variant.
    pub docs: &'a [String],
    /// Extensions declared by this type.
    pub extensions: &'a [&'a str],
}

fn render_template(template: &str, identity: &str, name: &str, version: &str) -> String {
    template
        .replace("@LICENSE@", GENERATED_SOURCE_LICENSE)
        .replace("@NAME@", name)
        .replace("@VERSION@", version)
        .replace("@IDENTITY@", identity)
}

/// Renders the files independent of the list of types.
#[implements(
    "FR-024-AC-9",
    "FR-056-AC-2",
    "FR-056-AC-11",
    "FR-056-AC-15",
    "FR-056-AC-17"
)]
pub fn package_files(
    identity: &str,
    version: &str,
) -> Result<[(&'static str, String); 3], NameRefusal> {
    let name = crate_name(identity)?;
    Ok([
        (
            "Cargo.toml",
            render_template(CARGO, identity, &name, version),
        ),
        ("LICENSE", LICENSE.to_owned()),
        (
            "README.md",
            render_template(README, identity, &name, version),
        ),
    ])
}

/// Renders the generated module declarations in code-point order.
pub fn modules(types: &[Export<'_>]) -> String {
    let mut modules: Vec<_> = types.iter().map(|ty| ty.module_name).collect();
    modules.sort_unstable();
    let mut output = String::from("//! One module per generated type.\n\n");
    for module in modules {
        let _ = writeln!(output, "pub mod {module};");
    }
    output
}

const LIB_BEGIN: &str = r#"#![forbid(unsafe_code)]
#![deny(missing_docs)]
//! Generated Rust/Serde declarations for {package}.
//!
//! Every declaration here is derived from the semantic contract by one
//! published mapping. Nothing in this crate is hand-written and nothing in
//! it should be hand-edited.

pub mod identity;
pub mod support;
pub mod types;

pub use crate::identity::{FieldMeta, TypeMeta, TYPES};
"#;
const ENUM_BEGIN: &str = r#"
/// One variant per generated type.
///
/// A consumer that matches exhaustively over this enum stops compiling when
/// the contract gains a type, which is the point: a contract addition is a
/// compile error in the consumer rather than a silent omission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SemanticType {
"#;
const IDENTITY_BEGIN: &str = r#"}

impl SemanticType {
    /// The semantic identity of the type the variant names.
    pub fn identity(&self) -> &'static str {
        match self {
"#;
const IDENTITY_END: &str = r#"        }
    }
}

/// Every extension identity the contract this crate was generated from
/// declares, ordered by code point.
"#;
const CAPABILITIES: &str = r#"
/// The capabilities this crate admits.
///
/// Empty, and empty is a stated decision rather than an omission.
/// `consumer-policy.schema.json` is sealed and carries no capability
/// member, and the published `rust` target contract declares no capability
/// list, so there is no published input a non-empty set could be read from.
/// That is GAP-007 in `conformance/contract-gaps.json`, owned by issue #9.
/// A crate that claimed to admit a capability nobody published would be
/// inventing the rule the gap records as missing.
pub const ADMITTED_CAPABILITIES: &[&str] = &[];

/// Decides one extension against this crate's declared set.
///
/// An empty result is acceptance; a blocking diagnostic is rejection. A
/// `required: false` extension is always preserved, whatever its identity.
pub fn decide_extension(extension: &support::Extension) -> Vec<support::Diagnostic> {
    extension.decide(DECLARED_EXTENSION_IDENTITIES, ADMITTED_CAPABILITIES)
}
"#;

/// Derives public documentation from admitted authored facts.
#[implements("FR-056-AC-13")]
pub fn docs(
    identity: &str,
    fallback_name: &str,
    display_name: Option<&str>,
    roles: &[&str],
    unit: Option<&str>,
) -> Vec<String> {
    let mut parts = vec![
        display_name
            .filter(|name| !name.is_empty())
            .unwrap_or(fallback_name)
            .to_owned(),
        format!("Semantic identity: {identity}."),
    ];
    if !roles.is_empty() {
        parts.push(format!("Roles: {}.", roles.join(", ")));
    }
    if let Some(unit) = unit.filter(|unit| !unit.is_empty()) {
        parts.push(format!("Unit: {unit}."));
    }
    parts
}

pub(super) fn escape_doc(value: &str) -> String {
    let overflow = value.chars().nth(200).is_some();
    let mut output = String::new();
    let take = if overflow { 199 } else { 200 };
    for character in value.chars().take(take) {
        match character {
            '\n' | '\r' | '\u{2028}' | '\u{2029}' => output.push(' '),
            character if super::names::is_hidden(character) => {
                let _ = write!(output, "\\u{{{:x}}}", u32::from(character));
            }
            '\x60' | '\\' => {
                output.push('\\');
                output.push(character);
            }
            _ => output.push(character),
        }
    }
    if overflow {
        output.push('…');
    }
    output
}

pub(super) fn doc_comments(output: &mut String, parts: &[String], indent: &str) {
    for (index, part) in parts.iter().enumerate() {
        if index != 0 {
            let _ = writeln!(output, "{indent}///");
        }
        let escaped = escape_doc(part);
        if escaped.trim_end().is_empty() {
            let _ = writeln!(output, "{indent}///");
        } else {
            let _ = writeln!(output, "{indent}/// {}", escaped.trim_end());
        }
    }
}

/// Renders the crate entrypoint with every generated type re-exported.
#[implements("FR-056-AC-4")]
pub fn lib(identity: &str, types: &[Export<'_>], package_extensions: &[&str]) -> String {
    let mut output = LIB_BEGIN.replace("{package}", &format!("\x60{identity}\x60"));
    // rustfmt orders `use` items by path segment, so `g1` precedes `g10` and
    // `code` precedes `code2`, which a comparison of the whole line does not give.
    let mut reexports: Vec<_> = types
        .iter()
        .map(|ty| (ty.module_name, ty.type_name))
        .collect();
    reexports.sort_unstable();
    for (module, name) in reexports {
        let _ = writeln!(output, "pub use crate::types::{module}::{name};");
    }

    output.push_str(ENUM_BEGIN);
    for ty in types {
        doc_comments(&mut output, ty.docs, "    ");
        let _ = writeln!(output, "    {},", ty.type_name);
    }
    output.push_str(IDENTITY_BEGIN);
    for ty in types {
        let label = format!("            SemanticType::{}", ty.type_name);
        let literal = rust_string(ty.identity);
        let arm = format!("{label} => {literal},");
        if arm.encode_utf16().count() > 100 && literal.encode_utf16().count() <= 84 {
            let _ = writeln!(
                output,
                "{label} => {{\n                {literal}\n            }}"
            );
        } else {
            let _ = writeln!(output, "{arm}");
        }
    }
    output.push_str(IDENTITY_END);

    let extensions: BTreeSet<_> = package_extensions
        .iter()
        .copied()
        .chain(types.iter().flat_map(|ty| ty.extensions.iter().copied()))
        .collect();
    let extensions = Literal::Slice(
        extensions
            .into_iter()
            .map(|identity| Literal::atom(rust_string(identity)))
            .collect(),
    );
    let lines = const_item(
        "pub ",
        "DECLARED_EXTENSION_IDENTITIES",
        "&[&str]",
        &extensions,
    );
    for line in lines {
        let _ = writeln!(output, "{line}");
    }
    output.push_str(CAPABILITIES);
    output
}

#[cfg(test)]
mod tests {
    use super::{docs, escape_doc, lib, modules, package_files, Export};
    use crate::rust_serde::names::{derive, NameCase};
    use ix_trace_rs::trace;
    use serde_json::Value;
    use std::path::Path;

    #[trace("FR-055-AC-19")]
    #[test]
    fn a_hidden_character_in_documentation_is_written_as_its_visible_escape() {
        assert_eq!(
            escape_doc("a\u{202e}b\u{200b}c\u{61c}d\u{2028}e"),
            "a\\u{202e}b\\u{200b}c\\u{61c}d e"
        );
    }

    fn extensions(node: &Value) -> Vec<&str> {
        node["extensions"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|extension| extension["identity"].as_str().unwrap())
            .collect()
    }

    #[trace(
        "FR-056-AC-2",
        "FR-056-AC-4",
        "FR-056-AC-11",
        "FR-056-AC-13",
        "FR-056-AC-15"
    )]
    #[test]
    fn package_envelope_matches_the_three_existing_generated_crates() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for base in ["minimal-2-0", "core-2-0", "package-2-0"] {
            let source =
                std::fs::read(root.join(format!("conformance/bases/{base}.json"))).unwrap();
            let source: Value = serde_json::from_slice(&source).unwrap();
            let ir = &source["ir"];
            let package = ir["package"]["identity"].as_str().unwrap();
            let version = ir["package"]["version"].as_str().unwrap();
            let directory = root.join(format!("test/fixtures/rust-serde/goldens/{base}"));
            let expected = |file| std::fs::read_to_string(directory.join(file)).unwrap();

            for (file, actual) in package_files(package, version).unwrap() {
                assert_eq!(actual, expected(file), "{base}/{file}");
            }
            let types = ir["types"].as_array().unwrap();
            let data: Vec<_> = types
                .iter()
                .map(|ty| {
                    let identity = ty["identity"].as_str().unwrap();
                    let name = ty["displayName"].as_str();
                    let fallback = identity.rsplit('/').next().unwrap();
                    let roles: Vec<_> = ty["roles"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|value| value.as_str().unwrap())
                        .collect();
                    (
                        identity,
                        derive(name.unwrap_or(fallback), identity, NameCase::Snake).unwrap(),
                        derive(name.unwrap_or(fallback), identity, NameCase::Pascal).unwrap(),
                        docs(identity, fallback, name, &roles, None),
                        extensions(ty),
                    )
                })
                .collect();
            let exports: Vec<_> = data
                .iter()
                .map(|(identity, module, ty, docs, extensions)| Export {
                    identity,
                    module_name: module,
                    type_name: ty,
                    docs,
                    extensions,
                })
                .collect();
            assert_eq!(
                modules(&exports),
                expected("src/types.rs"),
                "{base}/src/types.rs"
            );
            let actual = lib(package, &exports, &extensions(ir));
            let expected = expected("src/lib.rs");
            assert!(
                actual == expected,
                "{base}/src/lib.rs differs at {:?}",
                actual.lines().zip(expected.lines()).find(|(a, b)| a != b)
            );
        }
    }
}
