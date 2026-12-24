//! A JSON reader and a canonical writer, carried by this crate rather than
//! taken from a dependency.
//!
//! The reader retains three things a `serde_json::Value` discards, each of
//! which this crate needs:
//!
//! * the source lexeme of every number, so that a document can be re-emitted
//!   without a formatter having already decided how it looks;
//! * object member order, so that a diagnostic can address the member the
//!   document actually carries;
//! * repeated member names, so that a duplicate is a fact of the input rather
//!   than something the reader silently resolved. Lookups resolve a duplicate
//!   the way `JSON.parse` does — the last occurrence wins.
//!
//! The writer emits the normalized `rfc8785-v1` form, which
//! `conformance/README.md` defines as object keys ordered by RFC 8785 UTF-16
//! code unit, with no insignificant whitespace and array order preserved.

use crate::number::ecma_number_to_string;
use core::fmt::Write as _;

pub mod positions;

/// The default number of input bytes the reader accepts.
///
/// A byte limit bounds a document's size, not its shape: the reader reads a
/// document of any nesting depth over an explicit heap stack, so nesting costs
/// bytes and is never a limit of its own. The caller sets both limits through
/// [`ReadLimits`].
pub const MAX_INPUT_BYTES: usize = 64 * 1024 * 1024;

/// The limits one read runs under, each used as the caller gives it.
///
/// `max_bytes` bounds the input's length. `max_depth` is `None` by default and
/// bounds the arrays and objects enclosing any one value only when the caller
/// asks for it; no depth is compiled in.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReadLimits {
    /// The most input bytes the reader accepts.
    pub max_bytes: usize,
    /// The most arrays and objects that may enclose any one value, or `None`
    /// for no depth limit.
    pub max_depth: Option<usize>,
}

impl Default for ReadLimits {
    fn default() -> Self {
        Self {
            max_bytes: MAX_INPUT_BYTES,
            max_depth: None,
        }
    }
}

/// A JSON value that retains number lexemes, member order, and duplicates.
///
/// Dropping, cloning, comparing and formatting a value walk it over an
/// explicit heap stack, so a document of any depth is handled on any thread.
pub enum Json {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number, kept as the lexeme the document carried.
    Number(String),
    /// A string, with every escape already resolved.
    Str(String),
    /// An array, in document order.
    Array(Vec<Json>),
    /// An object, in document order, duplicates retained.
    Object(Vec<(String, Json)>),
}

/// Why a read stopped.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum JsonErrorKind {
    /// The input is not a JSON document.
    Malformed,
    /// The input is longer than the configured byte limit.
    InputBytes {
        /// The configured limit.
        limit: usize,
    },
    /// A value is enclosed by more arrays and objects than the configured
    /// depth limit.
    Depth {
        /// The configured limit.
        limit: usize,
    },
}

/// A positioned reader error.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct JsonError {
    /// What went wrong.
    pub message: String,
    /// The byte offset the reader stopped at.
    pub offset: usize,
    /// Whether the input was malformed or reached a configured limit.
    pub kind: JsonErrorKind,
}

impl core::fmt::Display for JsonError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{} at byte {}", self.message, self.offset)
    }
}

/// The member names that `serde_json`, built with `arbitrary_precision` or
/// `raw_value`, reads as something other than a member.
const RESERVED_MEMBERS: [&str; 2] = [
    "$serde_json::private::Number",
    "$serde_json::private::RawValue",
];

/// The JSON pointer and name of a member whose name `serde_json` reserves, the
/// first in document order within the outermost object that has one.
///
/// Returns `None` where the text is not JSON within 256 levels of nesting,
/// which `serde_json` refuses as well, so the caller's own read reports it.
/// Implements: FR-063-AC-24.
pub fn reserved_member(text: &str) -> Option<(String, &'static str)> {
    let limits = ReadLimits {
        max_bytes: usize::MAX,
        max_depth: Some(256),
    };
    let document = parse_with(text, limits).ok()?;
    let child = |pointer: &str, segment: &str| {
        format!(
            "{pointer}/{}",
            segment.replace('~', "~0").replace('/', "~1")
        )
    };
    let mut stack = vec![(String::new(), &document)];
    while let Some((pointer, node)) = stack.pop() {
        match node {
            Json::Array(items) => {
                for (index, item) in items.iter().enumerate().rev() {
                    stack.push((child(&pointer, &index.to_string()), item));
                }
            }
            Json::Object(members) => {
                for (name, _) in members {
                    if let Some(reserved) = RESERVED_MEMBERS.iter().find(|entry| *entry == name) {
                        return Some((child(&pointer, name), reserved));
                    }
                }
                for (name, value) in members.iter().rev() {
                    stack.push((child(&pointer, name), value));
                }
            }
            Json::Null | Json::Bool(_) | Json::Number(_) | Json::Str(_) => {}
        }
    }
    None
}

/// Moves the children of `node` onto `stack`, leaving it a childless node.
fn take_children(node: &mut Json, stack: &mut Vec<Json>) {
    match node {
        Json::Array(items) => stack.append(items),
        Json::Object(members) => stack.extend(members.drain(..).map(|(_, value)| value)),
        Json::Null | Json::Bool(_) | Json::Number(_) | Json::Str(_) => {}
    }
}

impl Drop for Json {
    fn drop(&mut self) {
        let mut stack = Vec::new();
        take_children(self, &mut stack);
        while let Some(mut node) = stack.pop() {
            take_children(&mut node, &mut stack);
        }
    }
}

impl Clone for Json {
    fn clone(&self) -> Self {
        enum Frame<'a> {
            Enter(&'a Json),
            Array(usize),
            Object(&'a [(String, Json)]),
        }
        let mut work = vec![Frame::Enter(self)];
        let mut done: Vec<Json> = Vec::new();
        while let Some(frame) = work.pop() {
            match frame {
                Frame::Enter(node) => match node {
                    Json::Null => done.push(Json::Null),
                    Json::Bool(value) => done.push(Json::Bool(*value)),
                    Json::Number(lexeme) => done.push(Json::Number(lexeme.clone())),
                    Json::Str(text) => done.push(Json::Str(text.clone())),
                    Json::Array(items) => {
                        work.push(Frame::Array(items.len()));
                        work.extend(items.iter().rev().map(Frame::Enter));
                    }
                    Json::Object(members) => {
                        work.push(Frame::Object(members));
                        work.extend(members.iter().rev().map(|(_, value)| Frame::Enter(value)));
                    }
                },
                Frame::Array(length) => {
                    let items = done.split_off(done.len() - length);
                    done.push(Json::Array(items));
                }
                Frame::Object(members) => {
                    let values = done.split_off(done.len() - members.len());
                    done.push(Json::Object(
                        members
                            .iter()
                            .zip(values)
                            .map(|((name, _), value)| (name.clone(), value))
                            .collect(),
                    ));
                }
            }
        }
        done.pop().unwrap_or(Json::Null)
    }
}

impl PartialEq for Json {
    fn eq(&self, other: &Self) -> bool {
        let mut pairs = vec![(self, other)];
        while let Some((left, right)) = pairs.pop() {
            match (left, right) {
                (Json::Null, Json::Null) => {}
                (Json::Bool(left), Json::Bool(right)) if left == right => {}
                (Json::Number(left), Json::Number(right)) if left == right => {}
                (Json::Str(left), Json::Str(right)) if left == right => {}
                (Json::Array(left), Json::Array(right)) if left.len() == right.len() => {
                    pairs.extend(left.iter().zip(right));
                }
                (Json::Object(left), Json::Object(right)) if left.len() == right.len() => {
                    for ((left_name, left_value), (right_name, right_value)) in
                        left.iter().zip(right)
                    {
                        if left_name != right_name {
                            return false;
                        }
                        pairs.push((left_value, right_value));
                    }
                }
                _ => return false,
            }
        }
        true
    }
}

impl Eq for Json {}

/// One piece of work in the iterative `Debug` writer.
enum Op<'a> {
    Node(&'a Json, usize),
    Text(&'static str),
    Quoted(&'a str),
    Indent(usize),
}

impl core::fmt::Debug for Json {
    /// Formats exactly as a derived `Debug` would, in both the compact and the
    /// `{:#?}` form, over an explicit stack.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let pretty = f.alternate();
        let mut stack = vec![Op::Node(self, 0)];
        while let Some(op) = stack.pop() {
            match op {
                Op::Text(text) => f.write_str(text)?,
                Op::Quoted(text) => write!(f, "{text:?}")?,
                Op::Indent(level) => {
                    for _ in 0..level {
                        f.write_str("    ")?;
                    }
                }
                Op::Node(node, level) => {
                    // The pieces of `node`'s text, in order; pushed reversed.
                    let mut parts: Vec<Op<'_>> = Vec::new();
                    let (open, close) = if pretty { ("(\n", ")") } else { ("(", ")") };
                    match node {
                        Json::Null => parts.push(Op::Text("Null")),
                        Json::Bool(true) => bool_parts(&mut parts, pretty, level, "true"),
                        Json::Bool(false) => bool_parts(&mut parts, pretty, level, "false"),
                        Json::Number(lexeme) => quoted(&mut parts, pretty, level, "Number", lexeme),
                        Json::Str(text) => quoted(&mut parts, pretty, level, "Str", text),
                        Json::Array(items) => {
                            parts.push(Op::Text("Array"));
                            parts.push(Op::Text(open));
                            if pretty {
                                parts.push(Op::Indent(level + 1));
                                if items.is_empty() {
                                    parts.push(Op::Text("[],\n"));
                                } else {
                                    parts.push(Op::Text("[\n"));
                                    for item in items {
                                        parts.push(Op::Indent(level + 2));
                                        parts.push(Op::Node(item, level + 2));
                                        parts.push(Op::Text(",\n"));
                                    }
                                    parts.push(Op::Indent(level + 1));
                                    parts.push(Op::Text("],\n"));
                                }
                                parts.push(Op::Indent(level));
                            } else {
                                parts.push(Op::Text("["));
                                for (position, item) in items.iter().enumerate() {
                                    if position > 0 {
                                        parts.push(Op::Text(", "));
                                    }
                                    parts.push(Op::Node(item, level));
                                }
                                parts.push(Op::Text("]"));
                            }
                            parts.push(Op::Text(close));
                        }
                        Json::Object(members) => {
                            parts.push(Op::Text("Object"));
                            parts.push(Op::Text(open));
                            if pretty {
                                parts.push(Op::Indent(level + 1));
                                if members.is_empty() {
                                    parts.push(Op::Text("[],\n"));
                                } else {
                                    parts.push(Op::Text("[\n"));
                                    for (name, value) in members {
                                        parts.push(Op::Indent(level + 2));
                                        parts.push(Op::Text("(\n"));
                                        parts.push(Op::Indent(level + 3));
                                        parts.push(Op::Quoted(name));
                                        parts.push(Op::Text(",\n"));
                                        parts.push(Op::Indent(level + 3));
                                        parts.push(Op::Node(value, level + 3));
                                        parts.push(Op::Text(",\n"));
                                        parts.push(Op::Indent(level + 2));
                                        parts.push(Op::Text("),\n"));
                                    }
                                    parts.push(Op::Indent(level + 1));
                                    parts.push(Op::Text("],\n"));
                                }
                                parts.push(Op::Indent(level));
                            } else {
                                parts.push(Op::Text("["));
                                for (position, (name, value)) in members.iter().enumerate() {
                                    if position > 0 {
                                        parts.push(Op::Text(", "));
                                    }
                                    parts.push(Op::Text("("));
                                    parts.push(Op::Quoted(name));
                                    parts.push(Op::Text(", "));
                                    parts.push(Op::Node(value, level));
                                    parts.push(Op::Text(")"));
                                }
                                parts.push(Op::Text("]"));
                            }
                            parts.push(Op::Text(close));
                        }
                    }
                    stack.extend(parts.into_iter().rev());
                }
            }
        }
        Ok(())
    }
}

fn bool_parts<'a>(parts: &mut Vec<Op<'a>>, pretty: bool, level: usize, text: &'static str) {
    parts.push(Op::Text("Bool"));
    if pretty {
        parts.push(Op::Text("(\n"));
        parts.push(Op::Indent(level + 1));
        parts.push(Op::Text(text));
        parts.push(Op::Text(",\n"));
        parts.push(Op::Indent(level));
        parts.push(Op::Text(")"));
    } else {
        parts.push(Op::Text("("));
        parts.push(Op::Text(text));
        parts.push(Op::Text(")"));
    }
}

fn quoted<'a>(
    parts: &mut Vec<Op<'a>>,
    pretty: bool,
    level: usize,
    name: &'static str,
    text: &'a str,
) {
    parts.push(Op::Text(name));
    if pretty {
        parts.push(Op::Text("(\n"));
        parts.push(Op::Indent(level + 1));
        parts.push(Op::Quoted(text));
        parts.push(Op::Text(",\n"));
        parts.push(Op::Indent(level));
        parts.push(Op::Text(")"));
    } else {
        parts.push(Op::Text("("));
        parts.push(Op::Quoted(text));
        parts.push(Op::Text(")"));
    }
}

impl Json {
    /// The member named `key`, resolving a duplicate the way `JSON.parse` does.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Object(members) => members
                .iter()
                .rev()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value),
            _ => None,
        }
    }

    /// The member at `index` of an array.
    pub fn at(&self, index: usize) -> Option<&Json> {
        match self {
            Json::Array(items) => items.get(index),
            _ => None,
        }
    }

    /// The string this value carries, if it is a string.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(text) => Some(text),
            _ => None,
        }
    }

    /// The boolean this value carries, if it is a boolean.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The array this value carries, if it is an array.
    pub fn as_array(&self) -> Option<&[Json]> {
        match self {
            Json::Array(items) => Some(items),
            _ => None,
        }
    }

    /// The object members this value carries, if it is an object.
    pub fn as_object(&self) -> Option<&[(String, Json)]> {
        match self {
            Json::Object(members) => Some(members),
            _ => None,
        }
    }

    /// The number this value carries, parsed to an `f64`.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Json::Number(lexeme) => lexeme.parse::<f64>().ok(),
            _ => None,
        }
    }

    /// The number this value carries when it is an exact integer.
    pub fn as_i64(&self) -> Option<i64> {
        let value = self.as_f64()?;
        if value.is_finite() && value.fract() == 0.0 && value.abs() < 9.007_199_254_740_992e15 {
            Some(value as i64)
        } else {
            None
        }
    }

    /// Whether this value is an object carrying `key`.
    pub fn has(&self, key: &str) -> bool {
        self.get(key).is_some()
    }
}

/// Reads one JSON document under the default [`ReadLimits`], rejecting
/// trailing content.
pub fn parse(input: &str) -> Result<Json, JsonError> {
    parse_with(input, ReadLimits::default())
}

/// Reads one JSON document under `limits`, rejecting trailing content.
///
/// The reader keeps its open arrays and objects on a heap stack, so a document
/// of any nesting depth reads on any thread; a depth limit applies only when
/// `limits` carries one.
pub fn parse_with(input: &str, limits: ReadLimits) -> Result<Json, JsonError> {
    parse_with_mode(input, limits, false)
}

/// Reads one JSON document under the default [`ReadLimits`], refusing repeated
/// object member names.
///
/// A duplicate refusal uses [`JsonErrorKind::Malformed`] and points to the
/// opening quote of the later member name. The returned [`Json`] retains
/// source order and number lexemes. Unlike [`parse`], this function never
/// returns a value containing duplicate members.
pub fn parse_rejecting_duplicates(input: &str) -> Result<Json, JsonError> {
    parse_rejecting_duplicates_with(input, ReadLimits::default())
}

/// Reads one JSON document under `limits`, refusing repeated object member
/// names.
///
/// Malformed syntax, non-finite numbers, byte limits, and depth limits retain
/// the same kinds and offsets as [`parse_with`]. A duplicate uses
/// [`JsonErrorKind::Malformed`] and points to the opening quote of the later
/// member name. Member order and number lexemes are retained exactly.
pub fn parse_rejecting_duplicates_with(input: &str, limits: ReadLimits) -> Result<Json, JsonError> {
    parse_with_mode(input, limits, true)
}

fn parse_with_mode(
    input: &str,
    limits: ReadLimits,
    reject_duplicate_members: bool,
) -> Result<Json, JsonError> {
    parse_document(input, limits, reject_duplicate_members, None)
}

fn parse_document<'a>(
    input: &'a str,
    limits: ReadLimits,
    reject_duplicate_members: bool,
    positions: Option<&mut positions::Positions<'a>>,
) -> Result<Json, JsonError> {
    if input.len() > limits.max_bytes {
        return Err(JsonError {
            message: "the document is larger than the configured input limit".to_string(),
            offset: 0,
            kind: JsonErrorKind::InputBytes {
                limit: limits.max_bytes,
            },
        });
    }
    let bytes = input.as_bytes();
    let mut reader = Reader {
        bytes,
        pos: 0,
        reject_duplicate_members,
        positions,
    };
    let value = reader.document(limits.max_depth)?;
    reader.skip_whitespace();
    if reader.pos != bytes.len() {
        return reader.err("trailing content after the document");
    }
    Ok(value)
}

/// An array or object the reader has opened and not yet closed.
enum Open {
    Array {
        items: Vec<Json>,
        position: Option<usize>,
    },
    /// An object whose members are read in their authored order.
    Object {
        members: Vec<(String, Json)>,
        name: String,
        key: usize,
        duplicate_offsets: Option<Vec<usize>>,
        position: Option<usize>,
    },
}

struct Reader<'a, 'p> {
    bytes: &'a [u8],
    pos: usize,
    reject_duplicate_members: bool,
    positions: Option<&'p mut positions::Positions<'a>>,
}

impl Reader<'_, '_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn err<T>(&self, message: &str) -> Result<T, JsonError> {
        Err(JsonError {
            message: message.to_string(),
            offset: self.pos,
            kind: JsonErrorKind::Malformed,
        })
    }

    fn skip_whitespace(&mut self) {
        while let Some(byte) = self.peek() {
            match byte {
                b' ' | b'\t' | b'\n' | b'\r' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn literal(&mut self, word: &str, value: Json) -> Result<Json, JsonError> {
        let end = self.pos + word.len();
        if self.bytes.len() >= end && &self.bytes[self.pos..end] == word.as_bytes() {
            self.pos = end;
            Ok(value)
        } else {
            self.err("an unrecognised literal")
        }
    }

    /// Reads one object member's name and its `:`, leaving the position at
    /// the member's value.
    fn member_name(&mut self) -> Result<(String, usize), JsonError> {
        self.skip_whitespace();
        if self.peek() != Some(b'"') {
            return self.err("an object member name is not a string");
        }
        let offset = self.pos;
        let name = self.string()?;
        self.skip_whitespace();
        if self.peek() != Some(b':') {
            return self.err("an object member name is not followed by :");
        }
        self.pos += 1;
        Ok((name, offset))
    }

    fn record_position(&mut self, parent: Option<&Open>) -> Option<usize> {
        let positions = self.positions.as_mut()?;
        match parent {
            Some(Open::Object {
                name,
                key,
                position,
                ..
            }) => positions.record_child((*position)?, name.clone(), *key, self.pos),
            Some(Open::Array { items, position }) => {
                positions.record_child((*position)?, items.len().to_string(), self.pos, self.pos)
            }
            None => Some(positions.record_root(self.pos)),
        }
    }

    /// Reads one document, keeping each array and object it opens on `open`.
    fn document(&mut self, max_depth: Option<usize>) -> Result<Json, JsonError> {
        let mut open: Vec<Open> = Vec::new();
        'value: loop {
            self.skip_whitespace();
            if let Some(limit) = max_depth {
                if open.len() > limit {
                    return Err(JsonError {
                        message: "the document nests deeper than the configured limit".to_string(),
                        offset: self.pos,
                        kind: JsonErrorKind::Depth { limit },
                    });
                }
            }
            let position = self.record_position(open.last());
            let mut value = match self.peek() {
                None => return self.err("an empty document"),
                Some(b'n') => self.literal("null", Json::Null)?,
                Some(b't') => self.literal("true", Json::Bool(true))?,
                Some(b'f') => self.literal("false", Json::Bool(false))?,
                Some(b'"') => Json::Str(self.string()?),
                Some(b'[') => {
                    self.pos += 1;
                    self.skip_whitespace();
                    if self.peek() == Some(b']') {
                        self.pos += 1;
                        Json::Array(Vec::new())
                    } else {
                        open.push(Open::Array {
                            items: Vec::new(),
                            position,
                        });
                        continue 'value;
                    }
                }
                Some(b'{') => {
                    self.pos += 1;
                    self.skip_whitespace();
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                        Json::Object(Vec::new())
                    } else {
                        let (name, offset) = self.member_name()?;
                        let duplicate_offsets = self.reject_duplicate_members.then(|| vec![offset]);
                        open.push(Open::Object {
                            members: Vec::new(),
                            name,
                            key: offset,
                            duplicate_offsets,
                            position,
                        });
                        continue 'value;
                    }
                }
                Some(byte) if byte == b'-' || byte.is_ascii_digit() => self.number()?,
                Some(_) => return self.err("a value the JSON grammar does not admit"),
            };
            // `value` is complete: attach it to the innermost open container,
            // closing every container it finishes.
            loop {
                match open.last_mut() {
                    None => return Ok(value),
                    Some(Open::Array { items, .. }) => {
                        items.push(value);
                        self.skip_whitespace();
                        match self.peek() {
                            Some(b',') => {
                                self.pos += 1;
                                continue 'value;
                            }
                            Some(b']') => {
                                self.pos += 1;
                                value = match open.pop() {
                                    Some(Open::Array { items, .. }) => Json::Array(items),
                                    _ => return self.err("an array closed out of order"),
                                };
                            }
                            _ => return self.err("an array member is followed by neither , nor ]"),
                        }
                    }
                    Some(Open::Object { members, name, .. }) => {
                        members.push((std::mem::take(name), value));
                        self.skip_whitespace();
                        match self.peek() {
                            Some(b',') => {
                                self.pos += 1;
                                let (next, offset) = self.member_name()?;
                                if let Some(Open::Object {
                                    name,
                                    key,
                                    duplicate_offsets,
                                    ..
                                }) = open.last_mut()
                                {
                                    if let Some(offsets) = duplicate_offsets {
                                        offsets.push(offset);
                                    }
                                    *name = next;
                                    *key = offset;
                                }
                                continue 'value;
                            }
                            Some(b'}') => {
                                self.pos += 1;
                                value = match open.pop() {
                                    Some(Open::Object {
                                        members,
                                        duplicate_offsets: Some(offsets),
                                        ..
                                    }) => {
                                        if let Some(offset) =
                                            duplicate_member_offset(&members, &offsets)
                                        {
                                            return Err(JsonError {
                                                message: "a duplicate object member name"
                                                    .to_string(),
                                                offset,
                                                kind: JsonErrorKind::Malformed,
                                            });
                                        }
                                        Json::Object(members)
                                    }
                                    Some(Open::Object { members, .. }) => Json::Object(members),
                                    _ => return self.err("an object closed out of order"),
                                };
                            }
                            _ => {
                                return self.err("an object member is followed by neither , nor }")
                            }
                        }
                    }
                }
            }
        }
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => self.pos += 1,
            Some(byte) if byte.is_ascii_digit() => {
                while matches!(self.peek(), Some(b) if b.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
            _ => return self.err("a number carries no integer part"),
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b) if b.is_ascii_digit()) {
                return self.err("a number carries a point with no fraction");
            }
            while matches!(self.peek(), Some(b) if b.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e') | Some(b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+') | Some(b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b) if b.is_ascii_digit()) {
                return self.err("a number carries an exponent with no digits");
            }
            while matches!(self.peek(), Some(b) if b.is_ascii_digit()) {
                self.pos += 1;
            }
        }
        match core::str::from_utf8(&self.bytes[start..self.pos]) {
            Ok(lexeme) if matches!(lexeme.parse::<f64>(), Ok(number) if number.is_finite()) => {
                Ok(Json::Number(lexeme.to_string()))
            }
            Ok(_) => self.err("a number is outside the finite binary64 domain"),
            Err(_) => self.err("a number lexeme is not UTF-8"),
        }
    }

    fn string(&mut self) -> Result<String, JsonError> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            let byte = match self.peek() {
                Some(byte) => byte,
                None => return self.err("a string is not closed"),
            };
            match byte {
                b'"' => {
                    self.pos += 1;
                    return Ok(out);
                }
                b'\\' => {
                    self.pos += 1;
                    let escape = match self.peek() {
                        Some(escape) => escape,
                        None => return self.err("a string ends inside an escape"),
                    };
                    self.pos += 1;
                    match escape {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let first = self.hex4()?;
                            if (0xD800..0xDC00).contains(&first) {
                                if self.peek() == Some(b'\\')
                                    && self.bytes.get(self.pos + 1) == Some(&b'u')
                                {
                                    self.pos += 2;
                                    let second = self.hex4()?;
                                    if (0xDC00..0xE000).contains(&second) {
                                        let combined =
                                            0x1_0000 + ((first - 0xD800) << 10) + (second - 0xDC00);
                                        match char::from_u32(combined) {
                                            Some(ch) => out.push(ch),
                                            None => {
                                                return self.err("an unpaired UTF-16 surrogate")
                                            }
                                        }
                                        continue;
                                    }
                                }
                                return self.err("an unpaired UTF-16 surrogate");
                            } else if (0xDC00..0xE000).contains(&first) {
                                return self.err("an unpaired UTF-16 surrogate");
                            } else {
                                match char::from_u32(first) {
                                    Some(ch) => out.push(ch),
                                    None => return self.err("an invalid Unicode escape"),
                                }
                            }
                        }
                        _ => return self.err("an escape the JSON grammar does not admit"),
                    }
                }
                0x00..=0x1F => return self.err("an unescaped control character in a string"),
                _ => {
                    let start = self.pos;
                    while let Some(byte) = self.peek() {
                        if byte == b'"' || byte == b'\\' || byte <= 0x1F {
                            break;
                        }
                        self.pos += 1;
                    }
                    match core::str::from_utf8(&self.bytes[start..self.pos]) {
                        Ok(chunk) => out.push_str(chunk),
                        Err(_) => return self.err("a string run is not UTF-8"),
                    }
                }
            }
        }
    }

    fn hex4(&mut self) -> Result<u32, JsonError> {
        let end = self.pos + 4;
        if end > self.bytes.len() {
            return self.err("a \\u escape carries fewer than four hex digits");
        }
        let mut value: u32 = 0;
        for index in self.pos..end {
            let byte = self.bytes[index];
            let digit = match byte {
                b'0'..=b'9' => u32::from(byte - b'0'),
                b'a'..=b'f' => u32::from(byte - b'a') + 10,
                b'A'..=b'F' => u32::from(byte - b'A') + 10,
                _ => return self.err("a \\u escape carries a non-hex digit"),
            };
            value = value * 16 + digit;
        }
        self.pos = end;
        Ok(value)
    }
}

/// Finds the duplicate member with the lexically earliest name and returns
/// that name's later byte offset.
fn duplicate_member_offset(members: &[(String, Json)], offsets: &[usize]) -> Option<usize> {
    if members.len() < 2 {
        return None;
    }
    let mut positions = (0..members.len()).collect::<Vec<_>>();
    positions.sort_unstable_by(|left, right| {
        members[*left]
            .0
            .cmp(&members[*right].0)
            .then_with(|| offsets[*left].cmp(&offsets[*right]))
    });
    positions.windows(2).find_map(|pair| {
        let [left, right] = pair else {
            return None;
        };
        (members[*left].0 == members[*right].0).then_some(offsets[*right])
    })
}

/// Escapes `text` exactly as `JSON.stringify` escapes a string, quotes included.
pub fn write_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", ch as u32);
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}

/// Why an in-memory JSON value cannot be written in RFC 8785 form.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CanonicalError {
    /// The reason serialization refused the value.
    pub message: &'static str,
}

impl core::fmt::Display for CanonicalError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message)
    }
}

/// Tries to write `value` in the normalized `rfc8785-v1` form.
///
/// Parsed documents already satisfy the finite-number invariant. This
/// checked path also refuses a caller-built `Json::Number` outside it.
pub fn try_to_canonical_string(value: &Json) -> Result<String, CanonicalError> {
    let mut out = String::new();
    write_canonical(&mut out, value)?;
    Ok(out)
}

/// Writes `value` in the normalized `rfc8785-v1` form.
///
/// Object members are ordered by the UTF-16 code units of their names, array
/// order is preserved, no insignificant whitespace is written, a duplicate member is
/// resolved the way `JSON.parse` resolves it, and every number is rendered by
/// the ECMAScript `Number::toString` algorithm from its parsed `f64` — which is
/// what a `JSON.parse` followed by a `JSON.stringify` does to it.
///
/// This compatibility surface has no error channel. An invalid caller-built
/// number yields empty bytes, which are not a JSON document; callers that may
/// hold one use [`try_to_canonical_string`] for a typed refusal.
pub fn to_canonical_string(value: &Json) -> String {
    try_to_canonical_string(value).unwrap_or_default()
}

/// Writes `value` keeping every object's member order, so a node copied out of
/// a document reaches the wire in the order the document carried it.
///
/// A diagnostic's `locus` is "taken verbatim from the addressed node's
/// `origin.source`", and verbatim includes the order the members were written
/// in, which a comparison that is not itself canonical would otherwise see as a
/// difference.
pub fn to_document_string(value: &Json) -> String {
    let mut out = String::new();
    match write_document(&mut out, value) {
        Ok(()) => out,
        Err(_) => String::new(),
    }
}

/// One piece of work in the iterative writers.
enum Emit<'a> {
    Node(&'a Json),
    Text(&'static str),
    Name(&'a str),
}

/// The members of an object with each duplicate name resolved to its last
/// occurrence, at the position of its first.
fn resolved_members(members: &[(String, Json)]) -> Vec<(&str, &Json)> {
    let mut resolved: Vec<(&str, &Json)> = Vec::with_capacity(members.len());
    for (name, member) in members {
        match resolved.iter_mut().find(|(seen, _)| *seen == name.as_str()) {
            Some(slot) => slot.1 = member,
            None => resolved.push((name.as_str(), member)),
        }
    }
    resolved
}

fn write_document(out: &mut String, value: &Json) -> Result<(), CanonicalError> {
    write_iteratively(out, value, false)
}

fn write_canonical(out: &mut String, value: &Json) -> Result<(), CanonicalError> {
    write_iteratively(out, value, true)
}

fn compare_utf16(left: &str, right: &str) -> core::cmp::Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

/// Writes `value` over an explicit stack, sorting object members by name when
/// `sorted`, so a document of any depth is written on any thread.
fn write_iteratively(out: &mut String, value: &Json, sorted: bool) -> Result<(), CanonicalError> {
    let mut stack = vec![Emit::Node(value)];
    while let Some(emit) = stack.pop() {
        match emit {
            Emit::Text(text) => out.push_str(text),
            Emit::Name(name) => {
                write_string(out, name);
                out.push(':');
            }
            Emit::Node(node) => match node {
                Json::Null => out.push_str("null"),
                Json::Bool(true) => out.push_str("true"),
                Json::Bool(false) => out.push_str("false"),
                Json::Number(lexeme) => match lexeme.parse::<f64>() {
                    Ok(number) if number.is_finite() => {
                        out.push_str(&ecma_number_to_string(number));
                    }
                    // Parsed documents refuse this case. A caller constructing
                    // `Json::Number` directly receives a typed refusal.
                    _ => {
                        return Err(CanonicalError {
                            message: "Json::Number is not a finite binary64 value",
                        });
                    }
                },
                Json::Str(text) => write_string(out, text),
                Json::Array(items) => {
                    out.push('[');
                    stack.push(Emit::Text("]"));
                    for (position, item) in items.iter().enumerate().rev() {
                        stack.push(Emit::Node(item));
                        if position > 0 {
                            stack.push(Emit::Text(","));
                        }
                    }
                }
                Json::Object(members) => {
                    let mut resolved = resolved_members(members);
                    if sorted {
                        resolved.sort_by(|left, right| compare_utf16(left.0, right.0));
                    }
                    out.push('{');
                    stack.push(Emit::Text("}"));
                    for (position, (name, member)) in resolved.into_iter().enumerate().rev() {
                        stack.push(Emit::Node(member));
                        stack.push(Emit::Name(name));
                        if position > 0 {
                            stack.push(Emit::Text(","));
                        }
                    }
                }
            },
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tc_700_retains_lexemes_order_and_duplicates() {
        let value = parse(r#"{"b":1.50,"a":[2,3],"b":4}"#).expect("a well-formed document");
        let members = value.as_object().expect("an object");
        assert_eq!(members.len(), 3);
        assert_eq!(members[0].0, "b");
        assert_eq!(members[0].1, Json::Number("1.50".to_string()));
        assert_eq!(value.get("b"), Some(&Json::Number("4".to_string())));
    }

    /// Trace: FR-059-AC-18. Provenance: PLAT-2130.
    #[test]
    fn rejecting_parser_reports_the_later_duplicate_name_byte_offset() {
        let input = r#"{"é":0,"a":1,"a":2}"#;
        let expected_offset = input.find(r#""a":2"#).expect("later duplicate key");
        let refusal = parse_rejecting_duplicates(input).expect_err("duplicate member names refuse");

        assert_eq!(refusal.kind, JsonErrorKind::Malformed);
        assert_eq!(refusal.offset, expected_offset);
        assert!(refusal.message.contains("duplicate object member name"));

        let escaped = r#"{"outer":{"a":1,"\u0061":2}}"#;
        let expected_offset = escaped.find(r#""\u0061""#).expect("escaped duplicate key");
        let refusal = parse_rejecting_duplicates(escaped)
            .expect_err("equivalent escaped member names refuse");
        assert_eq!(refusal.kind, JsonErrorKind::Malformed);
        assert_eq!(refusal.offset, expected_offset);

        let distinct_scopes = r#"{"left":{"a":1},"right":{"a":2}}"#;
        assert!(parse_rejecting_duplicates(distinct_scopes).is_ok());

        let repeated_names = r#"{"z":0,"a":1,"z":2,"a":3}"#;
        let expected_offset = repeated_names
            .find(r#""a":3"#)
            .expect("later occurrence of lexically earlier duplicate");
        let refusal = parse_rejecting_duplicates(repeated_names)
            .expect_err("the object contains two repeated names");
        assert_eq!(refusal.offset, expected_offset);
    }

    /// Provenance: PLAT-2130.
    #[test]
    fn rejecting_parser_preserves_order_and_number_lexemes() {
        let input = r#"{"z":1.50,"a":[-0,5e-324],"c":1e+21}"#;
        let parsed = parse_rejecting_duplicates(input).expect("unique object members parse");
        let ordinary = parse(input).expect("the existing parser accepts the same input");

        assert_eq!(parsed, ordinary);
        let members = parsed.as_object().expect("the root is an object");
        assert_eq!(
            members
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            ["z", "a", "c"]
        );
        assert_eq!(members[0].1, Json::Number("1.50".to_string()));
        assert_eq!(
            members[1].1.as_array().expect("array value"),
            &[
                Json::Number("-0".to_string()),
                Json::Number("5e-324".to_string()),
            ]
        );
        assert_eq!(members[2].1, Json::Number("1e+21".to_string()));
    }

    /// Trace: FR-059-AC-18. Provenance: PLAT-2130.
    #[test]
    fn rejecting_parser_preserves_existing_syntax_and_limit_refusals() {
        for input in ["", "{", "[1,", "01", r#"{"a":}"#, r#"{"a":1e400}"#] {
            let existing = parse(input).expect_err("invalid input refuses");
            let strict = parse_rejecting_duplicates(input).expect_err("invalid input refuses");
            assert_eq!(strict.kind, existing.kind, "{input:?}");
            assert_eq!(strict.offset, existing.offset, "{input:?}");
            assert_eq!(strict.message, existing.message, "{input:?}");
        }

        let input = "[[0]]";
        let limits = ReadLimits {
            max_bytes: input.len(),
            max_depth: Some(1),
        };
        let existing = parse_with(input, limits).expect_err("configured depth limit refuses");
        let strict = parse_rejecting_duplicates_with(input, limits)
            .expect_err("configured depth limit refuses");
        assert_eq!(strict.kind, existing.kind);
        assert_eq!(strict.offset, existing.offset);

        let limits = ReadLimits {
            max_bytes: 1,
            max_depth: None,
        };
        let existing = parse_with("[]", limits).expect_err("configured byte limit refuses");
        let strict = parse_rejecting_duplicates_with("[]", limits)
            .expect_err("configured byte limit refuses");
        assert_eq!(strict.kind, existing.kind);
        assert_eq!(strict.offset, existing.offset);
    }

    #[test]
    fn tc_700_canonical_form_sorts_members_and_renders_numbers() {
        let value = parse(r#"{"b":1.50,"a":[2,3.0],"b":4}"#).expect("a well-formed document");
        assert_eq!(to_canonical_string(&value), r#"{"a":[2,3],"b":4}"#);
    }

    #[test]
    fn tc_700_escapes_as_json_stringify_does() {
        let mut out = String::new();
        write_string(&mut out, "a\"b\\c\nd\u{1}e\u{e9}");
        assert_eq!(out, "\"a\\\"b\\\\c\\nd\\u0001e\u{e9}\"");
    }

    #[test]
    fn tc_708_rejects_malformed_input_without_panicking() {
        for input in [
            "", "{", "[1,", "\"", "tru", "01", "1.", "1e", "{\"a\"}", "[1]]", "\u{1}",
        ] {
            assert!(parse(input).is_err(), "{input:?} is not a JSON document");
        }
    }

    /// Trace: FR-145-CON-3. TC-1834.
    #[test]
    fn tc_1834_refuses_unpaired_surrogates_before_normalizing_a_semantic_document() {
        let base = include_str!("../../../conformance/bases/core-2-0.json");
        let source = r#""displayName": "Text""#;
        assert!(base.contains(source));
        for escaped in [r"\uD800", r"\uDC00", r"\uD800\u0041"] {
            let mutated = base.replacen(source, &format!(r#""displayName": "{escaped}""#), 1);
            let refusal = parse(&mutated).expect_err("a lone surrogate must not become U+FFFD");
            assert_eq!(refusal.kind, JsonErrorKind::Malformed);
            assert!(refusal.message.contains("unpaired UTF-16 surrogate"));
        }
        let paired = parse(r#"{"displayName":"\uD83D\uDE00"}"#).expect("paired surrogate");
        assert_eq!(to_canonical_string(&paired), "{\"displayName\":\"😀\"}");
    }

    /// Trace: FR-145-CON-3. TC-1835.
    #[test]
    fn tc_1835_refuses_non_finite_numbers_instead_of_writing_null() {
        let refusal = parse(r#"{"value":1e400}"#).expect_err("infinite binary64 value");
        assert_eq!(refusal.kind, JsonErrorKind::Malformed);
        assert!(refusal.message.contains("finite binary64"));
        assert_eq!(
            to_canonical_string(&parse(r#"{"value":1e-7}"#).expect("finite number")),
            r#"{"value":1e-7}"#
        );
        let constructed = Json::Number("1e400".to_owned());
        let refusal = try_to_canonical_string(&constructed).expect_err("non-finite number");
        assert!(refusal.message.contains("finite binary64"));
        assert_eq!(to_canonical_string(&constructed), "");
        assert_eq!(to_document_string(&constructed), "");
    }

    /// Runs `check` on a 256 KiB thread, a stack a recursion that grows with
    /// depth would overflow long before 1,000,000 levels.
    fn on_a_small_stack(check: impl FnOnce() + Send + 'static) {
        std::thread::Builder::new()
            .stack_size(256 * 1024)
            .spawn(check)
            .expect("spawn a 256 KiB thread")
            .join()
            .expect("the reader must not overflow a 256 KiB stack");
    }

    const DEEP: usize = 1_000_000;

    fn nested(open: &str, close: &str) -> String {
        format!("{}0{}", open.repeat(DEEP), close.repeat(DEEP))
    }

    /// Tracing: TC-1820
    /// ACs: FR-059-AC-17
    #[test]
    fn tc_1820_reads_clones_compares_writes_and_drops_a_million_levels() {
        on_a_small_stack(|| {
            let arrays = nested("[", "]");
            let objects = nested("{\"a\":", "}");
            for text in [&arrays, &objects] {
                let value = parse(text).expect("a million levels read under the default limits");
                let copy = value.clone();
                assert!(value == copy, "a clone equals its original");
                assert_eq!(to_canonical_string(&value), *text);
                assert_eq!(to_document_string(&value), *text);
                let debug = format!("{value:?}");
                assert!(debug.starts_with("Array([") || debug.starts_with("Object([(\"a\", "));
                drop(copy);
                drop(value);
            }
            // Two values that differ only at the innermost level differ.
            let left = parse(&nested("[", "]")).unwrap();
            let right = parse(&format!("{}1{}", "[".repeat(DEEP), "]".repeat(DEEP))).unwrap();
            assert!(left != right);
        });
    }

    /// Tracing: TC-1820
    /// ACs: FR-059-AC-17
    #[test]
    fn tc_1820_debug_matches_a_derived_debug_in_both_forms() {
        #[derive(Debug)]
        #[allow(dead_code)]
        enum Reference {
            Null,
            Bool(bool),
            Number(String),
            Str(String),
            Array(Vec<Reference>),
            Object(Vec<(String, Reference)>),
        }
        fn mirror(value: &Json) -> Reference {
            match value {
                Json::Null => Reference::Null,
                Json::Bool(value) => Reference::Bool(*value),
                Json::Number(lexeme) => Reference::Number(lexeme.clone()),
                Json::Str(text) => Reference::Str(text.clone()),
                Json::Array(items) => Reference::Array(items.iter().map(mirror).collect()),
                Json::Object(members) => Reference::Object(
                    members
                        .iter()
                        .map(|(name, value)| (name.clone(), mirror(value)))
                        .collect(),
                ),
            }
        }
        for text in [
            "null",
            "true",
            "false",
            "1.50",
            "\"a\\\"b\\n\"",
            "[]",
            "{}",
            "[1,[2,[]],{\"k\":[true,null]}]",
            "{\"b\":{\"c\":[1,2,{}]},\"a\":\"x\",\"b\":[]}",
        ] {
            let value = parse(text).expect("a document");
            let reference = mirror(&value);
            assert_eq!(format!("{value:?}"), format!("{reference:?}"), "{text}");
            assert_eq!(format!("{value:#?}"), format!("{reference:#?}"), "{text}");
        }
    }

    /// Tracing: TC-1820
    /// ACs: FR-059-AC-18
    #[test]
    fn tc_1820_a_configured_depth_limit_refuses_with_a_typed_error() {
        let limits = |max_depth| ReadLimits {
            max_depth: Some(max_depth),
            ..ReadLimits::default()
        };
        // Three arrays around a scalar read at depth 3 and refuse at 2.
        assert!(parse_with("[[[0]]]", limits(3)).is_ok());
        let refused = parse_with("[[[0]]]", limits(2)).unwrap_err();
        assert_eq!(refused.kind, JsonErrorKind::Depth { limit: 2 });
        assert_eq!(refused.offset, 3);
        // Without a limit the same text reads, and so does a deep one.
        assert!(parse("[[[0]]]").is_ok());
        on_a_small_stack(move || {
            let refused = parse_with(&nested("[", "]"), limits(10)).unwrap_err();
            assert_eq!(refused.kind, JsonErrorKind::Depth { limit: 10 });
        });
    }

    /// Tracing: TC-1820
    /// ACs: FR-059-AC-18
    #[test]
    fn tc_1820_a_configured_byte_limit_refuses_with_a_typed_error() {
        let limits = |max_bytes| ReadLimits {
            max_bytes,
            ..ReadLimits::default()
        };
        assert!(parse_with("[1,2]", limits(5)).is_ok());
        let refused = parse_with("[1,2]", limits(4)).unwrap_err();
        assert_eq!(refused.kind, JsonErrorKind::InputBytes { limit: 4 });
        assert_eq!(parse("[").unwrap_err().kind, JsonErrorKind::Malformed);
    }

    /// Malformed input a million levels deep refuses with its position and
    /// does not overflow the stack while the partial value drops.
    ///
    /// Tracing: TC-1820
    /// ACs: FR-059-AC-17
    #[test]
    fn tc_1820_a_malformed_deep_document_refuses_on_a_small_stack() {
        on_a_small_stack(|| {
            let truncated = "[".repeat(DEEP);
            let refused = parse(&truncated).unwrap_err();
            assert_eq!(refused.kind, JsonErrorKind::Malformed);
            let trailing = format!("{}]", nested("[", "]"));
            assert_eq!(parse(&trailing).unwrap_err().kind, JsonErrorKind::Malformed);
        });
    }
}
