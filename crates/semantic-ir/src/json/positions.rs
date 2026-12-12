//! Source positions indexed during an ordinary JSON parse.

use super::{parse_document, Json, JsonError, ReadLimits};
use std::collections::HashMap;

/// The one-based line and UTF-16 column of a JSON token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    /// Source line, counting LF as a line separator.
    pub line: usize,
    /// Source column, counting one UTF-16 code unit per column.
    pub column: usize,
}

/// Which token at a pointer a caller wants to locate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Token {
    /// The opening quote of a property name. Array members use the value token.
    Key,
    /// The start of the JSON value at that pointer.
    Value,
}

#[derive(Debug)]
struct Offsets {
    key: usize,
    value: usize,
}

/// Source positions for the RFC 6901 pointers present in a parsed document.
///
/// The first source occurrence of a repeated pointer keeps its position.
#[derive(Debug)]
pub struct Positions<'a> {
    source: &'a str,
    lines: Vec<usize>,
    offsets: HashMap<String, Offsets>,
}

impl Positions<'_> {
    pub(super) fn record(&mut self, pointer: String, key: usize, value: usize) {
        self.offsets
            .entry(pointer)
            .or_insert(Offsets { key, value });
    }

    /// Finds the token at a pointer, falling back to the nearest present ancestor.
    ///
    /// Implements: FR-047-AC-7.
    pub fn locate(&self, mut pointer: &str, token: Token) -> Position {
        loop {
            if let Some(offsets) = self.offsets.get(pointer) {
                let offset = match token {
                    Token::Key => offsets.key,
                    Token::Value => offsets.value,
                };
                let line = self.lines.partition_point(|start| *start <= offset);
                let column = self.source[self.lines[line - 1]..offset]
                    .encode_utf16()
                    .count()
                    + 1;
                return Position { line, column };
            }
            let Some((parent, _)) = pointer.rsplit_once('/') else {
                return Position { line: 1, column: 1 };
            };
            pointer = parent;
        }
    }
}

/// Parses one bounded JSON document and indexes the source tokens during the same scan.
///
/// Implements: FR-047-AC-7.
pub fn parse_with_positions(
    input: &str,
    limits: ReadLimits,
) -> Result<(Json, Positions<'_>), JsonError> {
    let mut positions = Positions {
        source: input,
        lines: Vec::new(),
        offsets: HashMap::new(),
    };
    let document = parse_document(input, limits, false, Some(&mut positions))?;
    positions.lines.push(0);
    positions.lines.extend(
        input
            .bytes()
            .enumerate()
            .filter_map(|(index, byte)| (byte == b'\n').then_some(index + 1)),
    );
    Ok((document, positions))
}
