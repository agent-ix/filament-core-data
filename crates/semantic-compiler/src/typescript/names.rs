use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;

use ix_trace_rs::implements;

const RESERVED: &[&str] = &[
    "any",
    "as",
    "asserts",
    "await",
    "bigint",
    "boolean",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "declare",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "infer",
    "instanceof",
    "interface",
    "is",
    "keyof",
    "let",
    "module",
    "namespace",
    "never",
    "new",
    "null",
    "number",
    "object",
    "package",
    "private",
    "protected",
    "public",
    "readonly",
    "return",
    "static",
    "string",
    "super",
    "switch",
    "symbol",
    "this",
    "throw",
    "true",
    "try",
    "type",
    "typeof",
    "undefined",
    "unique",
    "unknown",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "__proto__",
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "prototype",
    "toLocaleString",
    "toString",
    "valueOf",
    "UNION_DISCRIMINANT",
    "UNKNOWN_POLICY_MARKER",
    "ValidationError",
    "ValidationResult",
    "VALIDATION_CODES",
    "SEMANTIC_METADATA",
    "TYPE_IDENTITIES",
    "FIELD_IDENTITIES",
    "TYPE_ROLES",
    "TYPE_UNKNOWN_POLICIES",
    "TYPE_EXTENSIONS",
    "FIELD_EXTENSIONS",
    "FIELD_UNITS",
    "RELATIONSHIPS",
    "OCCURRENCES",
    "DOCUMENT_EXTENSIONS",
    // The generated validators name this global type unqualified.
    "Record",
];

#[implements("FR-064-AC-13", "FR-064-AC-22", "FR-064-AC-30")]
pub(super) fn identifier_for(identity: &str, display_name: &str) -> String {
    let identifier_part =
        |character: char| character.is_ascii_alphanumeric() || matches!(character, '_' | '$');
    let mut name = String::new();
    let source = if display_name.is_empty() {
        name.push_str("Type");
        identity.rsplit('/').next().unwrap_or_default()
    } else {
        if display_name.starts_with(|character: char| character.is_ascii_digit()) {
            name.push('_');
        }
        display_name
    };
    for character in source.chars() {
        if identifier_part(character) {
            name.push(character);
        } else {
            write!(name, "_u{:04x}", u32::from(character)).expect("write into String");
        }
    }
    if RESERVED.contains(&name.as_str()) {
        name.push('_');
    }
    name
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Collision<'a> {
    pub(super) identifier: String,
    pub(super) owners: Vec<&'a str>,
}

#[implements("FR-064-AC-14")]
pub(super) fn reserve<'a>(
    definitions: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<HashMap<&'a str, String>, Vec<Collision<'a>>> {
    let mut owners: BTreeMap<String, Vec<&'a str>> = BTreeMap::new();
    let mut identifiers = HashMap::new();
    for (identity, display_name) in definitions {
        let name = identifier_for(identity, display_name);
        owners.entry(name.clone()).or_default().push(identity);
        identifiers.insert(identity, name);
    }
    let collisions: Vec<_> = owners
        .into_iter()
        .filter(|(_, owners)| owners.len() > 1)
        .map(|(identifier, mut owners)| {
            owners.sort_unstable();
            Collision { identifier, owners }
        })
        .collect();
    if collisions.is_empty() {
        Ok(identifiers)
    } else {
        Err(collisions)
    }
}

#[cfg(test)]
mod tests {
    use super::{identifier_for, reserve, Collision};
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-064-AC-13", "FR-064-AC-22", "FR-064-AC-30")]
    fn names_follow_the_display_name_with_stable_escapes_and_reservations() {
        let identity = "ix://agent-ix/conformance/FR-006";
        for (name, expected) in [
            ("Document", "Document"),
            ("interface", "interface_"),
            ("TYPE_IDENTITIES", "TYPE_IDENTITIES_"),
            ("Record", "Record_"),
            ("__proto__", "__proto___"),
            ("9İ🦀$", "_9_u0130_u1f980$"),
            ("", "TypeFR_u002d006"),
        ] {
            assert_eq!(identifier_for(identity, name), expected);
        }
    }

    #[test]
    #[trace("FR-064-AC-14")]
    fn reserves_identifiers_before_rendering_and_orders_every_collision_owner() {
        let definitions = [
            ("ix://agent-ix/types/Z", "a-b"),
            ("ix://agent-ix/types/A", "a_u002db"),
            ("ix://agent-ix/types/C", "Distinct"),
        ];
        let expected = [Collision {
            identifier: "a_u002db".to_owned(),
            owners: vec!["ix://agent-ix/types/A", "ix://agent-ix/types/Z"],
        }];
        assert_eq!(reserve(definitions).unwrap_err(), expected);
        assert_eq!(
            reserve(definitions.into_iter().rev()).unwrap_err(),
            expected
        );
    }
}
