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
    children: HashMap<String, usize>,
}

/// Source positions for the RFC 6901 pointers present in a parsed document.
///
/// The first source occurrence of a repeated pointer keeps its position.
#[derive(Debug)]
pub struct Positions<'a> {
    source: &'a str,
    lines: Vec<usize>,
    offsets: Vec<Offsets>,
}

impl Positions<'_> {
    pub(super) fn record_root(&mut self, at: usize) -> usize {
        self.push(at, at)
    }

    pub(super) fn record_child(
        &mut self,
        parent: usize,
        name: String,
        key: usize,
        value: usize,
    ) -> Option<usize> {
        if let Some(&position) = self.offsets.get(parent)?.children.get(&name) {
            return Some(position);
        }
        let position = self.push(key, value);
        self.offsets
            .get_mut(parent)?
            .children
            .insert(name, position);
        Some(position)
    }

    fn push(&mut self, key: usize, value: usize) -> usize {
        let index = self.offsets.len();
        self.offsets.push(Offsets {
            key,
            value,
            children: HashMap::new(),
        });
        index
    }

    /// Finds the token at a pointer, falling back to the nearest present ancestor.
    ///
    /// Implements: FR-047-AC-7.
    pub fn locate(&self, pointer: &str, token: Token) -> Position {
        let Some(mut offsets) = self.offsets.first() else {
            return Position { line: 1, column: 1 };
        };
        if let Some(path) = pointer.strip_prefix('/') {
            for segment in path.split('/') {
                let name = segment.replace("~1", "/").replace("~0", "~");
                let Some(child) = offsets
                    .children
                    .get(&name)
                    .and_then(|index| self.offsets.get(*index))
                else {
                    break;
                };
                offsets = child;
            }
        }
        let offset = match token {
            Token::Key => offsets.key,
            Token::Value => offsets.value,
        };
        let line = self.lines.partition_point(|start| *start <= offset);
        let column = self.source[self.lines[line - 1]..offset]
            .encode_utf16()
            .count()
            + 1;
        Position { line, column }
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
        offsets: Vec::new(),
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
