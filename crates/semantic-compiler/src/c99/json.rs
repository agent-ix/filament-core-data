//! Reads of the admitted document, and text made safe for C sources.

use crate::rust_serde::names::{derive, NameCase};
use agent_ix_semantic_ir::json::Json;
use std::collections::BTreeMap;
use std::fmt::Write as _;

static NULL: Json = Json::Null;

/// Names C, C++ or their common predefined macros take.
const RESERVED: &str =
    " alignas alignof and and_eq asm auto bitand bitor bool break case catch char \
    char8_t char16_t char32_t class compl concept const const_cast consteval constexpr constinit \
    continue co_await co_return co_yield decltype default delete do double dynamic_cast else enum \
    explicit export extern false final float for friend goto if inline int linux long mutable \
    namespace new noexcept not not_eq nullptr operator or or_eq override private protected public \
    register reinterpret_cast requires restrict return short signed sizeof static static_assert \
    static_cast struct switch template this thread_local throw true try typedef typeid typename \
    union unix unsigned using virtual void volatile wchar_t while xor xor_eq errno offsetof stdin \
    stdout stderr i386 far near small ";

pub(super) fn get<'a>(node: &'a Json, key: &str) -> &'a Json {
    node.get(key).unwrap_or(&NULL)
}

pub(super) fn text<'a>(node: &'a Json, key: &str) -> &'a str {
    get(node, key).as_str().unwrap_or_default()
}

pub(super) fn list<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    get(node, key).as_array().unwrap_or_default()
}

pub(super) fn identifier_pointer(pointers: &BTreeMap<String, String>, identity: &str) -> String {
    pointers
        .get(identity)
        .cloned()
        .unwrap_or_else(|| "/ir".to_owned())
}

/// The name of a type or member in one case. The Rust projection already
/// refused every name that has none.
pub(super) fn identifier(source: &str, identity: &str, case: NameCase) -> String {
    derive(source, identity, case)
        .unwrap_or_default()
        .trim_start_matches("r#")
        .to_owned()
}

pub(super) fn member(source: &str, identity: &str) -> String {
    let name = identifier(source, identity, NameCase::Snake);
    if RESERVED.contains(&format!(" {name} ")) {
        format!("{name}_")
    } else {
        name
    }
}

/// Text inside a block comment, on one line.
pub(super) fn comment(text: &str) -> String {
    let mut output = String::new();
    for point in text.chars() {
        let hidden = matches!(point, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}');
        let point = if point.is_control() || hidden {
            ' '
        } else {
            point
        };
        if matches!(
            (output.chars().last(), point),
            (Some('*'), '/') | (Some('/'), '*') | (Some('?'), '?')
        ) {
            output.push(' ');
        }
        output.push(point);
    }
    output
}

/// A C string literal of the bytes of the text.
pub(super) fn literal(text: &str) -> String {
    let mut output = String::from("\"");
    for byte in text.bytes() {
        match byte {
            b'"' | b'\\' => {
                output.push('\\');
                output.push(char::from(byte));
            }
            b'?' | 0..=0x1f | 0x7f.. => {
                let _ = write!(output, "\\{byte:03o}");
            }
            _ => output.push(char::from(byte)),
        }
    }
    output.push('"');
    output
}
