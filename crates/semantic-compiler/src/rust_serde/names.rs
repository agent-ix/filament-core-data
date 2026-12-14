//! Stable Rust identifier derivation from declared semantic names.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

use ix_trace_rs::implements;
use serde::Deserialize;
use unicode_ident::{is_xid_continue, is_xid_start};

const WORDS: &str = include_str!("../../data/rust-serde/reserved-words.json");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReservedWords {
    reserved: Vec<String>,
    reserved_future: Vec<String>,
    no_raw_form: Vec<String>,
}

/// The case used for one Rust namespace.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameCase {
    /// Type and variant names.
    Pascal,
    /// Module and member names.
    Snake,
    /// Metadata constants.
    Constant,
}

/// An unrepresentable name or invalid embedded keyword vocabulary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NameRefusal {
    /// The declaration or package for which the name was derived.
    pub identity: String,
    /// What prevented the name from being rendered.
    pub reason: String,
}

impl fmt::Display for NameRefusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "{} ({})", self.reason, self.identity)
    }
}

impl std::error::Error for NameRefusal {}

fn separator(character: char) -> bool {
    (character.is_whitespace() && character != '\u{0085}')
        || matches!(
            character,
            '.' | '_' | '-' | '/' | ':' | '+' | '~' | '@' | '\u{FEFF}'
        )
}

fn is_upper(character: char) -> bool {
    character.to_uppercase().eq([character]) && !character.to_lowercase().eq([character])
}

fn is_lower(character: char) -> bool {
    character.to_lowercase().eq([character]) && !character.to_uppercase().eq([character])
}

fn words(source: &str) -> Result<Vec<&str>, char> {
    let mut words = Vec::new();
    let mut start = None;
    let mut previous = None;
    let mut chars = source.char_indices().peekable();
    while let Some((at, character)) = chars.next() {
        if separator(character) {
            if let Some(start) = start.take() {
                words.push(&source[start..at]);
            }
            previous = None;
            continue;
        }
        if !is_xid_continue(character) {
            return Err(character);
        }
        let boundary = is_upper(character)
            && previous.is_some_and(|before: char| {
                !is_upper(before) || chars.peek().is_some_and(|(_, next)| is_lower(*next))
            });
        if boundary {
            if let Some(start) = start.replace(at) {
                words.push(&source[start..at]);
            }
        } else if start.is_none() {
            start = Some(at);
        }
        previous = Some(character);
    }
    if let Some(start) = start {
        words.push(&source[start..]);
    }
    Ok(words)
}

/// Whether `character` is invisible or reorders the text around it: a line or
/// paragraph separator, a zero-width character, a direction mark or
/// bidirectional control, or a byte order mark.
pub(super) fn is_hidden(character: char) -> bool {
    matches!(
        character,
        '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
            | '\u{061c}'
            | '\u{feff}'
    )
}

/// A character as a diagnostic quotes it: a control or hidden character is
/// written as its escape so a name cannot move a terminal cursor or hide inside
/// a message.
#[implements("FR-055-AC-19")]
fn shown(character: char) -> String {
    if character.is_control() || is_hidden(character) {
        character.escape_default().to_string()
    } else {
        character.to_string()
    }
}

/// Converts one declaration's authored name using Rust's Unicode XID rules.
///
/// A refusal identifies the original declaration. Keywords with raw forms
/// keep their wire name and acquire an `r#` prefix only in the Rust source.
#[implements(
    "FR-055-AC-1",
    "FR-055-AC-2",
    "FR-055-AC-3",
    "FR-055-AC-4",
    "FR-055-AC-11",
    "FR-055-AC-13",
    "FR-055-AC-19"
)]
pub fn derive(source: &str, identity: &str, case: NameCase) -> Result<String, NameRefusal> {
    let refusal = |reason| NameRefusal {
        identity: identity.to_owned(),
        reason,
    };
    let segments = words(source).map_err(|character| refusal(format!(
        "carries the character `{}`, which is not a Rust identifier character; the backend refuses rather than dropping it",
        shown(character)
    )))?;
    let mut rendered = String::new();
    for segment in segments {
        match case {
            NameCase::Pascal => {
                if let Some(first) = segment.chars().next() {
                    rendered.extend(first.to_uppercase());
                    rendered.push_str(&segment[first.len_utf8()..].to_lowercase());
                }
            }
            NameCase::Snake | NameCase::Constant => {
                if !rendered.is_empty() {
                    rendered.push('_');
                }
                if case == NameCase::Snake {
                    rendered.push_str(&segment.to_lowercase());
                } else {
                    rendered.push_str(&segment.to_uppercase());
                }
            }
        }
    }
    let Some(first) = rendered.chars().next() else {
        return Err(refusal("renders to the empty identifier".to_owned()));
    };
    if !is_xid_start(first) {
        rendered.insert(0, '_');
    }
    static RESERVED: OnceLock<Result<ReservedWords, serde_json::Error>> = OnceLock::new();
    let reserved = RESERVED
        .get_or_init(|| serde_json::from_str(WORDS))
        .as_ref()
        .map_err(|error| {
            refusal(format!(
                "could not read the Rust reserved-word table: {error}"
            ))
        })?;
    if reserved.no_raw_form.contains(&rendered) {
        return Err(refusal(format!(
            "renders to the reserved word `{rendered}`, which has no raw-identifier form"
        )));
    }
    if reserved.reserved.contains(&rendered) || reserved.reserved_future.contains(&rendered) {
        rendered.insert_str(0, "r#");
    }
    Ok(rendered)
}

/// Derives the Cargo package name from the IR package identity.
#[implements("FR-055-AC-14")]
pub fn crate_name(package: &str) -> Result<String, NameRefusal> {
    let rendered = package.replace('/', "-");
    let mut characters = rendered.bytes();
    if characters
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && characters
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, b'-' | b'_'))
    {
        return Ok(rendered);
    }
    Err(NameRefusal {
        identity: package.to_owned(),
        reason: "does not render a legal Cargo package name".to_owned(),
    })
}

/// Derives the declared package qualifier for a reserved crate-level name.
pub fn package_qualifier(identity: &str) -> Result<String, NameRefusal> {
    let path = identity
        .split_once("://")
        .map_or(identity, |(_, path)| path);
    let mut parts = path.split('/').filter(|part| !part.is_empty());
    let first = parts.next().unwrap_or_default();
    derive(parts.next().unwrap_or(first), identity, NameCase::Pascal)
}

/// Returns the wire name only when Serde needs an explicit rename.
#[implements("FR-055-AC-6")]
pub fn serde_rename<'a>(identifier: &str, wire: &'a str) -> Option<&'a str> {
    (identifier.strip_prefix("r#").unwrap_or(identifier) != wire).then_some(wire)
}

/// An identifier collision in one generated Rust scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Collision<'a> {
    /// The shared generated identifier.
    pub identifier: &'a str,
    /// The first declaration claiming the identifier.
    pub first: &'a str,
    /// The later declaration claiming the same identifier.
    pub second: &'a str,
}

/// Checks one Rust namespace without inventing suffixes to hide conflicts.
#[implements("FR-055-AC-5", "FR-055-AC-8")]
pub fn collisions<'a>(entries: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Collision<'a>> {
    let mut seen = BTreeMap::new();
    let mut collisions = Vec::new();
    for (identifier, identity) in entries {
        match seen.entry(identifier) {
            std::collections::btree_map::Entry::Vacant(slot) => {
                slot.insert(identity);
            }
            std::collections::btree_map::Entry::Occupied(slot) => {
                collisions.push(Collision {
                    identifier,
                    first: slot.get(),
                    second: identity,
                });
            }
        }
    }
    collisions
}

#[cfg(test)]
mod tests {
    use super::{collisions, crate_name, derive, package_qualifier, serde_rename, NameCase};
    use ix_trace_rs::trace;

    const ID: &str = "ix://agent-ix/assurance/FR-006";

    #[trace(
        "FR-055-AC-1",
        "FR-055-AC-3",
        "FR-055-AC-4",
        "FR-055-AC-11",
        "FR-055-AC-13"
    )]
    #[test]
    fn authored_name_segments_preserve_acronyms_and_unicode() {
        for input in [
            "HTTPStatusCode",
            "http_status_code",
            "httpStatusCode",
            "HTTP-status-code",
        ] {
            assert_eq!(
                derive(input, ID, NameCase::Pascal).unwrap(),
                "HttpStatusCode"
            );
            assert_eq!(
                derive(input, ID, NameCase::Snake).unwrap(),
                "http_status_code"
            );
        }
        for (authored, rendered) in [
            ("ConfigVersion", "ConfigVersion"),
            ("Größe", "Größe"),
            ("naïve size", "NaïveSize"),
            ("Ärger", "Ärger"),
            ("名前", "名前"),
            ("42 answers", "_42Answers"),
        ] {
            assert_eq!(derive(authored, ID, NameCase::Pascal).unwrap(), rendered);
        }
        assert!(derive(" -- ", ID, NameCase::Snake).is_err());
        assert!(derive("Note🙂", ID, NameCase::Pascal).is_err());
    }

    #[trace("FR-055-AC-2", "FR-055-AC-5", "FR-055-AC-6", "FR-055-AC-14")]
    #[test]
    fn raw_identifiers_namespace_claims_and_wire_names_are_independent() {
        assert_eq!(derive("type", ID, NameCase::Snake).unwrap(), "r#type");
        for keyword in ["crate", "self", "super", "Self"] {
            assert!(derive(keyword, ID, NameCase::Snake).is_err());
        }
        assert_eq!(serde_rename("r#type", "type"), None);
        assert_eq!(
            serde_rename("config_version", "configVersion"),
            Some("configVersion")
        );
        let names = collisions([("Same", "first"), ("Same", "second"), ("Same", "third")]);
        assert_eq!(names[0].first, "first");
        assert_eq!(names[1].second, "third");
        assert_eq!(
            crate_name("agent-ix/assurance").unwrap(),
            "agent-ix-assurance"
        );
        assert_eq!(
            package_qualifier("ix://agent-ix/semantic-core/Type").unwrap(),
            "SemanticCore"
        );
    }
}
