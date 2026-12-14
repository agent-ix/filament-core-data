//! The bounded ECMA-262 matcher program emitted in a Rust crate.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

use ix_trace_rs::implements;
use serde::Deserialize;

const PROVED: &str = include_str!("../../data/rust-serde/proved-validators.json");
const MAX_INSTRUCTIONS: usize = 200_000;
const SPLIT: &str = "a surrogate code unit, or a character outside the Basic Multilingual Plane in a character class or before a quantifier, which Rust and TypeScript count per UTF-16 code unit and the other targets per code point";
const WIDE: &str = "a `.`, negated character class or negated class escape that is not repeated without an upper bound, or whose repeats need more than one character between two mandatory atoms, which counts a character outside the Basic Multilingual Plane as two UTF-16 code units in Rust and TypeScript and as one code point in the other targets";
const DIGIT: &[(u16, u16)] = &[(0x30, 0x39)];
const WORD: &[(u16, u16)] = &[(0x30, 0x39), (0x41, 0x5a), (0x5f, 0x5f), (0x61, 0x7a)];
const SPACE: &[(u16, u16)] = &[
    (0x0009, 0x000d),
    (0x0020, 0x0020),
    (0x00a0, 0x00a0),
    (0x1680, 0x1680),
    (0x2000, 0x200a),
    (0x2028, 0x2029),
    (0x202f, 0x202f),
    (0x205f, 0x205f),
    (0x3000, 0x3000),
    (0xfeff, 0xfeff),
];

/// One operation understood by the generated support matcher.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Instruction {
    /// Matches one exact UTF-16 unit.
    Char(u16),
    /// Matches one UTF-16 unit except a line terminator.
    Any,
    /// Matches a code unit inside or outside the stated inclusive ranges.
    Class {
        /// Whether to invert the ranges.
        negated: bool,
        /// Ordered, disjoint inclusive ranges.
        ranges: Vec<(u16, u16)>,
    },
    /// Asserts the start of the subject.
    Bol,
    /// Asserts the end of the subject.
    Eol,
    /// Tries the first branch before the second branch.
    Split(usize, usize),
    /// Continues at the given program counter.
    Jump(usize),
    /// Accepts the subject at the current position.
    Match,
}

/// How the generated crate checks one authored pattern.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Pattern {
    /// A program lowered from the supported subset.
    Program(Vec<Instruction>),
    /// The exact registered hand-written validator from the proved table.
    Proved(String),
}

/// A construct the backend cannot lower and its UTF-16 offset.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PatternRefusal {
    /// The unsupported construction or exceeded bound.
    pub construct: String,
    /// Offset in UTF-16 units.
    pub offset: usize,
}

impl fmt::Display for PatternRefusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "unsupported construct {} at offset {}",
            self.construct, self.offset
        )
    }
}

impl std::error::Error for PatternRefusal {}

#[derive(Deserialize)]
struct ProvedRegistry {
    entries: BTreeMap<String, ProvedEntry>,
}

#[derive(Deserialize)]
struct ProvedEntry {
    validator: String,
}

/// Lowers the supported ECMA-262 subset or looks up an exact proved validator.
///
/// The generated program retains left-to-right branch priority. The compiler
/// checks size before expanding any bounded repeat.
#[implements("FR-057-AC-3", "FR-057-AC-11", "FR-057-AC-13")]
pub fn lower(source: &str) -> Result<Pattern, PatternRefusal> {
    let (root, nodes, _) = match Parser::new(source).parse() {
        Ok(tree) => tree,
        Err(refusal) => {
            static REGISTRY: OnceLock<Result<ProvedRegistry, serde_json::Error>> = OnceLock::new();
            let registry = REGISTRY
                .get_or_init(|| serde_json::from_str(PROVED))
                .as_ref()
                .map_err(|error| PatternRefusal {
                    construct: format!(
                        "a proved-validator registry that could not be read: {error}"
                    ),
                    offset: 0,
                })?;
            return registry
                .entries
                .get(source)
                .map(|entry| Pattern::Proved(entry.validator.clone()))
                .ok_or(refusal);
        }
    };
    if nodes[root].size > MAX_INSTRUCTIONS {
        return Err(PatternRefusal {
            construct: format!(
                "a lowering longer than the declared {MAX_INSTRUCTIONS}-instruction bound"
            ),
            offset: 0,
        });
    }
    let mut program = emit(root, &nodes);
    program.push(Instruction::Match);
    Ok(Pattern::Program(program))
}

/// How a pattern is spelled for the engines that read a character outside the
/// Basic Multilingual Plane as one character (the schema validator and the
/// Python models), so that they decide it as Rust and TypeScript do per UTF-16
/// code unit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CodePointReading {
    /// Both readings decide every value alike as the pattern is written.
    Alike,
    /// Each `.`, negated class and negated class escape stands where a single
    /// character can be consumed, so it must leave out the characters outside
    /// the Basic Multilingual Plane, which a code unit never matches whole.
    BmpOnly,
    /// No spelling decides every value alike; the construct is named.
    Refused(&'static str),
}

/// Reads a pattern for the two ways a character outside the Basic
/// Multilingual Plane is counted.
///
/// A `.`, negated class or negated class escape matches either half of a
/// surrogate pair. A run of them between two mandatory atoms that can consume
/// one character at most, held in place by an anchor or a mandatory atom on
/// each side, can never consume a whole pair, so it is spelled without the
/// characters outside the plane. A run of them that nothing mandatory follows
/// or precedes on one side, or that is repeated without an upper bound and
/// needs at most one character, consumes a pair as one character in either
/// reading and is spelled as written. Any other run, a
/// surrogate in a class and a quantifier after a character outside the plane
/// have no spelling that decides alike.
#[implements(
    "FR-100-AC-59",
    "FR-100-AC-60",
    "FR-100-AC-61",
    "FR-100-AC-62",
    "FR-100-AC-63"
)]
pub(crate) fn code_point_reading(source: &str) -> CodePointReading {
    let Ok((root, nodes, split)) = Parser::new(source).parse() else {
        return CodePointReading::Alike;
    };
    if let Some(construct) = split {
        return CodePointReading::Refused(construct);
    }
    let mut wide = vec![false; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        wide[index] = match &node.syntax {
            Syntax::Leaf(leaf) => spans_surrogates(leaf),
            Syntax::Sequence(children) | Syntax::Alternatives(children) => {
                children.iter().any(|&child| wide[child])
            }
            Syntax::Repeat { body, .. } => wide[*body],
        };
    }
    let mut anchored = vec![false; nodes.len()];
    for (index, node) in nodes.iter().enumerate() {
        anchored[index] = match &node.syntax {
            Syntax::Leaf(leaf) => matches!(leaf, Instruction::Bol | Instruction::Eol),
            Syntax::Sequence(children) | Syntax::Alternatives(children) => {
                children.iter().any(|&child| anchored[child])
            }
            Syntax::Repeat { body, .. } => anchored[*body],
        };
    }
    let branches = match &nodes[root].syntax {
        Syntax::Alternatives(branches) => branches.clone(),
        _ => vec![root],
    };
    let (mut single, mut unbounded) = (false, false);
    for branch in branches {
        let Some((one, many)) = run_kinds(branch, &nodes, &wide, &anchored) else {
            return CodePointReading::Refused(WIDE);
        };
        single |= one;
        unbounded |= many;
    }
    match (single, unbounded) {
        (true, true) => CodePointReading::Refused(WIDE),
        (true, false) => CodePointReading::BmpOnly,
        _ => CodePointReading::Alike,
    }
}

fn spans_surrogates(instruction: &Instruction) -> bool {
    match instruction {
        Instruction::Any => true,
        Instruction::Class { negated, ranges } => {
            // A class that takes in the whole block lets no surrogate through when
            // negated and every one through when not.
            let covers = ranges
                .iter()
                .any(|&(lower, upper)| lower < 0xd800 && upper > 0xdfff);
            if *negated {
                !covers
            } else {
                covers
                    || ranges
                        .iter()
                        .any(|&(lower, upper)| lower <= 0xdfff && upper >= 0xd800)
            }
        }
        _ => false,
    }
}

/// The wide atoms between two mandatory atoms of a branch.
#[derive(Default)]
struct Run {
    count: usize,
    capacity: usize,
    minimum: usize,
    bounded: bool,
    left: bool,
    right: bool,
    bordered: bool,
}

impl Run {
    /// Whether the run consumes at most one character and is held in place on
    /// both sides (`.0`), or reads alike as written (`.1`): one that is open on a
    /// side, where nothing mandatory follows the character, or an unbounded one;
    /// `None` when it is neither.
    fn kind(&self) -> Option<(bool, bool)> {
        if self.count == 0 {
            return Some((false, false));
        }
        if self.capacity <= 1 {
            if self.bordered {
                return None;
            }
            return Some(if self.left && self.right {
                (true, false)
            } else {
                (false, true)
            });
        }
        (!self.bounded && self.minimum <= 1).then_some((false, true))
    }
}

/// Whether the wide atoms of one branch read alike, as `(single, unbounded)`
/// kinds of run present, or `None` when a run is neither.
fn run_kinds(
    branch: usize,
    nodes: &[Node],
    wide: &[bool],
    anchored: &[bool],
) -> Option<(bool, bool)> {
    let mut pending = vec![branch];
    let mut items = Vec::new();
    while let Some(id) = pending.pop() {
        match &nodes[id].syntax {
            Syntax::Sequence(children) => pending.extend(children.iter().rev()),
            _ => items.push(id),
        }
    }
    let (mut single, mut unbounded) = (false, false);
    let mut run = Run::default();
    let mut settle = |run: &Run| -> Option<()> {
        let (one, many) = run.kind()?;
        single |= one;
        unbounded |= many;
        Some(())
    };
    for id in items {
        match &nodes[id].syntax {
            Syntax::Leaf(Instruction::Bol) if run.count == 0 => run.left = true,
            Syntax::Leaf(Instruction::Eol) if run.count > 0 => run.right = true,
            _ if !wide[id] => {
                if nodes[id].nullable
                    && anchored[id]
                    && !matches!(nodes[id].syntax, Syntax::Leaf(_))
                {
                    run.bordered = true;
                }
                if !nodes[id].nullable {
                    run.right = true;
                    settle(&run)?;
                    run = Run {
                        left: true,
                        ..Run::default()
                    };
                }
            }
            syntax => {
                let (body, minimum, maximum) = match syntax {
                    Syntax::Leaf(_) => (id, 1, Some(1)),
                    Syntax::Repeat { body, min, max, .. } => (*body, *min, *max),
                    _ => return None,
                };
                let mut body = body;
                while let Syntax::Sequence(children) = &nodes[body].syntax {
                    let [only] = children.as_slice() else { break };
                    body = *only;
                }
                let Syntax::Leaf(leaf) = &nodes[body].syntax else {
                    return None;
                };
                if !spans_surrogates(leaf) {
                    return None;
                }
                run.count += 1;
                run.minimum = run.minimum.saturating_add(minimum);
                run.capacity = run.capacity.saturating_add(maximum.unwrap_or(usize::MAX));
                run.bounded |= maximum.is_some();
                run.right = false;
            }
        }
    }
    settle(&run)?;
    Some((single, unbounded))
}

struct Node {
    syntax: Syntax,
    nullable: bool,
    size: usize,
}

enum Syntax {
    Leaf(Instruction),
    Sequence(Vec<usize>),
    Alternatives(Vec<usize>),
    Repeat {
        body: usize,
        min: usize,
        max: Option<usize>,
        lazy: bool,
    },
}

impl Node {
    fn leaf(instruction: Instruction) -> Self {
        let nullable = matches!(instruction, Instruction::Bol | Instruction::Eol);
        Self {
            syntax: Syntax::Leaf(instruction),
            nullable,
            size: 1,
        }
    }

    fn choice(nodes: Vec<usize>, arena: &[Self]) -> Self {
        let nullable = nodes.iter().any(|&node| arena[node].nullable);
        let size = sum_size(&nodes, arena).saturating_add(2 * nodes.len().saturating_sub(1));
        Self {
            syntax: Syntax::Alternatives(nodes),
            nullable,
            size,
        }
    }

    fn sequence(nodes: Vec<usize>, arena: &[Self]) -> Self {
        let nullable = nodes.iter().all(|&node| arena[node].nullable);
        let size = sum_size(&nodes, arena);
        Self {
            syntax: Syntax::Sequence(nodes),
            nullable,
            size,
        }
    }

    fn repeat(&self, body: usize, min: usize, max: Option<usize>, lazy: bool) -> Self {
        let size = max.map_or_else(
            || {
                self.size
                    .saturating_mul(min.max(1))
                    .saturating_add(if min == 0 { 2 } else { 1 })
            },
            |max| self.size.saturating_mul(max).saturating_add(max - min),
        );
        Self {
            nullable: min == 0 || self.nullable,
            size,
            syntax: Syntax::Repeat {
                body,
                min,
                max,
                lazy,
            },
        }
    }
}

fn sum_size(nodes: &[usize], arena: &[Node]) -> usize {
    nodes
        .iter()
        .fold(0, |sum, &node| sum.saturating_add(arena[node].size))
}

#[derive(Default)]
struct Group {
    branches: Vec<usize>,
    sequence: Vec<usize>,
}

struct Parser {
    units: Vec<u16>,
    at: usize,
    nodes: Vec<Node>,
    split: Option<&'static str>,
}

impl Parser {
    fn new(source: &str) -> Self {
        Self {
            units: source.encode_utf16().collect(),
            at: 0,
            nodes: Vec::new(),
            split: None,
        }
    }

    fn parse(mut self) -> Result<(usize, Vec<Node>, Option<&'static str>), PatternRefusal> {
        let mut group = Group::default();
        let mut parents = Vec::new();
        while self.peek().is_some() {
            if self.eat(b'|') {
                self.finish_branch(&mut group);
            } else if self.byte() == Some(b'(') {
                self.open_group()?;
                parents.push(std::mem::take(&mut group));
            } else if self.eat(b')') {
                let Some(parent) = parents.pop() else {
                    return self.refuse("unexpected closing parenthesis", self.at - 1);
                };
                let finished = self.finish_group(group);
                group = parent;
                group.sequence.push(self.quantified(finished)?);
            } else {
                group.sequence.push(self.term()?);
            }
        }
        if !parents.is_empty() {
            return self.refuse("an unterminated group", self.at);
        }
        let root = self.finish_group(group);
        Ok((root, self.nodes, self.split))
    }

    fn store(&mut self, node: Node) -> usize {
        let id = self.nodes.len();
        self.nodes.push(node);
        id
    }

    fn finish_branch(&mut self, group: &mut Group) {
        let branch = Node::sequence(std::mem::take(&mut group.sequence), &self.nodes);
        group.branches.push(self.store(branch));
    }

    fn finish_group(&mut self, mut group: Group) -> usize {
        self.finish_branch(&mut group);
        if let [only] = group.branches.as_slice() {
            *only
        } else {
            self.store(Node::choice(group.branches, &self.nodes))
        }
    }

    fn peek(&self) -> Option<u16> {
        self.units.get(self.at).copied()
    }

    fn byte(&self) -> Option<u8> {
        self.peek().and_then(|unit| u8::try_from(unit).ok())
    }

    fn next_byte(&self) -> Option<u8> {
        self.units
            .get(self.at + 1)
            .and_then(|unit| u8::try_from(*unit).ok())
    }

    fn eat(&mut self, marker: u8) -> bool {
        if self.byte() == Some(marker) {
            self.at += 1;
            return true;
        }
        false
    }

    fn refuse<T>(&self, construct: impl Into<String>, offset: usize) -> Result<T, PatternRefusal> {
        Err(PatternRefusal {
            construct: construct.into(),
            offset,
        })
    }

    #[implements("FR-100-AC-58")]
    fn term(&mut self) -> Result<usize, PatternRefusal> {
        let start = self.at;
        if self.eat(b'^') {
            return Ok(self.store(Node::leaf(Instruction::Bol)));
        }
        if self.eat(b'$') {
            return Ok(self.store(Node::leaf(Instruction::Eol)));
        }
        let mut literal = None;
        let atom = match self.byte() {
            Some(b'.') => {
                self.at += 1;
                Node::leaf(Instruction::Any)
            }
            Some(b'[') => self.class()?,
            Some(b'\\') => {
                let instruction = self.atom_escape()?;
                if matches!(instruction, Instruction::Char(0xd800..=0xdfff)) {
                    self.split = Some(SPLIT);
                }
                Node::leaf(instruction)
            }
            Some(b'*' | b'+' | b'?') => return self.refuse("a quantifier with no atom", start),
            Some(b'{') => {
                if self.braces()?.is_some() {
                    return self.refuse("a quantifier with no atom", start);
                }
                self.at = start + 1;
                Node::leaf(Instruction::Char(u16::from(b'{')))
            }
            _ => {
                let Some(unit) = self.peek() else {
                    return self.refuse("an empty atom", start);
                };
                self.at += 1;
                literal = (0xd800..=0xdfff).contains(&unit).then_some(unit);
                Node::leaf(Instruction::Char(unit))
            }
        };
        let id = self.store(atom);
        let result = self.quantified(id)?;
        if let Some(unit) = literal {
            let paired = if unit < 0xdc00 {
                (0xdc00..=0xdfff).contains(&self.units.get(start + 1).copied().unwrap_or(0))
            } else {
                start > 0 && (0xd800..0xdc00).contains(&self.units[start - 1])
            };
            if !paired || result != id {
                self.split = Some(SPLIT);
            }
        }
        Ok(result)
    }

    fn split_in_class(&mut self, unit: u16) {
        if (0xd800..=0xdfff).contains(&unit) {
            self.split = Some(SPLIT);
        }
    }

    fn quantified(&mut self, id: usize) -> Result<usize, PatternRefusal> {
        let quantifier = if self.eat(b'*') {
            Some((0, None))
        } else if self.eat(b'+') {
            Some((1, None))
        } else if self.eat(b'?') {
            Some((0, Some(1)))
        } else if self.byte() == Some(b'{') {
            self.braces()?
        } else {
            None
        };
        let Some((min, max)) = quantifier else {
            return Ok(id);
        };
        let lazy = self.eat(b'?');
        let atom = &self.nodes[id];
        if matches!(
            atom.syntax,
            Syntax::Leaf(Instruction::Bol | Instruction::Eol)
        ) {
            return self.refuse("a quantified assertion", self.at);
        }
        if max.is_none() && atom.nullable {
            return self.refuse(
                "an unbounded quantifier over an atom that can match the empty string",
                self.at,
            );
        }
        Ok(self.store(atom.repeat(id, min, max, lazy)))
    }

    fn digits(&mut self) -> Option<usize> {
        let mut count: Option<usize> = None;
        while let Some(digit @ b'0'..=b'9') = self.byte() {
            self.at += 1;
            count = Some(
                count
                    .unwrap_or(0)
                    .saturating_mul(10)
                    .saturating_add(usize::from(digit - b'0')),
            );
        }
        count
    }

    fn braces(&mut self) -> Result<Option<(usize, Option<usize>)>, PatternRefusal> {
        let start = self.at;
        self.at += 1;
        if let Some(min) = self.digits() {
            if self.eat(b'}') {
                return Ok(Some((min, Some(min))));
            }
            if self.eat(b',') {
                if self.eat(b'}') {
                    return Ok(Some((min, None)));
                }
                if let Some(max) = self.digits().filter(|_| self.eat(b'}')) {
                    if max < min {
                        return self.refuse("an inverted {m,n} bound", start);
                    }
                    return Ok(Some((min, Some(max))));
                }
            }
        }
        self.at = start;
        Ok(None)
    }

    fn open_group(&mut self) -> Result<(), PatternRefusal> {
        let start = self.at;
        self.at += 1;
        if self.eat(b'?') && !self.eat(b':') {
            let construct = match (self.byte(), self.next_byte()) {
                (Some(b'='), _) => "a lookahead",
                (Some(b'!'), _) => "a negative lookahead",
                (Some(b'<'), Some(b'=')) => "a lookbehind",
                (Some(b'<'), Some(b'!')) => "a negative lookbehind",
                (Some(b'<'), _) => "a named group",
                _ => "an unsupported group modifier",
            };
            return self.refuse(construct, start);
        }
        Ok(())
    }

    fn atom_escape(&mut self) -> Result<Instruction, PatternRefusal> {
        let start = self.at;
        self.at += 1;
        match self.byte() {
            Some(b'b') => self.refuse("the word boundary", start),
            Some(b'B') => self.refuse("the non-word boundary", start),
            Some(b'p' | b'P') => self.refuse("a Unicode property escape", start),
            Some(b'k') => self.refuse("a named backreference", start),
            Some(b'1'..=b'9') => self.refuse("a backreference", start),
            byte => {
                if let Some((negated, ranges)) = class_escape(byte) {
                    self.at += 1;
                    return Ok(Instruction::Class {
                        negated,
                        ranges: ranges.to_vec(),
                    });
                }
                self.char_escape().map(Instruction::Char)
            }
        }
    }

    fn char_escape(&mut self) -> Result<u16, PatternRefusal> {
        let start = self.at;
        let Some(unit) = self.peek() else {
            return self.refuse("a trailing backslash", start.saturating_sub(1));
        };
        self.at += 1;
        Ok(match u8::try_from(unit).ok() {
            Some(b'n') => 0x0a,
            Some(b'r') => 0x0d,
            Some(b't') => 0x09,
            Some(b'f') => 0x0c,
            Some(b'v') => 0x0b,
            Some(b'0') if self.byte().is_some_and(|byte| byte.is_ascii_digit()) => {
                return self.refuse("a legacy octal escape", start)
            }
            Some(b'0') => 0,
            Some(b'x') => return self.hex(2, "a malformed hexadecimal escape", start),
            Some(b'u') if self.byte() == Some(b'{') => {
                return self.refuse("a code-point escape", start)
            }
            Some(b'u') => return self.hex(4, "a malformed Unicode unit escape", start),
            Some(b'c') => {
                let Some(letter) = self.byte().filter(u8::is_ascii_alphabetic) else {
                    return self.refuse("a malformed control escape", start);
                };
                self.at += 1;
                u16::from(letter.to_ascii_uppercase() % 32)
            }
            Some(b'1'..=b'9') => return self.refuse("a legacy octal escape", start),
            Some(letter) if letter.is_ascii_alphabetic() => {
                return self.refuse("an identity escape of a letter", start)
            }
            _ => unit,
        })
    }

    fn hex(&mut self, digits: usize, construct: &str, start: usize) -> Result<u16, PatternRefusal> {
        let mut value = 0;
        for _ in 0..digits {
            let Some(digit) = self.byte().and_then(|byte| char::from(byte).to_digit(16)) else {
                return self.refuse(construct, start);
            };
            value = value * 16 + digit as u16;
            self.at += 1;
        }
        Ok(value)
    }

    fn class(&mut self) -> Result<Node, PatternRefusal> {
        let start = self.at;
        self.at += 1;
        let negated = self.eat(b'^');
        let mut ranges = Vec::new();
        loop {
            if self.eat(b']') {
                break;
            }
            if self.peek().is_none() {
                return self.refuse("an unterminated class", start);
            }
            match self.class_atom()? {
                ClassAtom::Set(mut members) => ranges.append(&mut members),
                ClassAtom::Unit(lower) => {
                    self.split_in_class(lower);
                    let range = self.byte() == Some(b'-')
                        && self
                            .units
                            .get(self.at + 1)
                            .is_some_and(|next| *next != u16::from(b']'));
                    if range {
                        self.at += 1;
                        let ClassAtom::Unit(upper) = self.class_atom()? else {
                            return self.refuse("a class escape as a range bound", self.at);
                        };
                        self.split_in_class(upper);
                        if upper < lower {
                            return self.refuse("an inverted class range", self.at);
                        }
                        ranges.push((lower, upper));
                    } else {
                        ranges.push((lower, lower));
                    }
                }
            }
        }
        Ok(Node::leaf(Instruction::Class {
            negated,
            ranges: merged(ranges),
        }))
    }

    fn class_atom(&mut self) -> Result<ClassAtom, PatternRefusal> {
        let start = self.at;
        if !self.eat(b'\\') {
            let Some(unit) = self.peek() else {
                return self.refuse("an unterminated class", start);
            };
            self.at += 1;
            return Ok(ClassAtom::Unit(unit));
        }
        match self.byte() {
            Some(b'b') => {
                self.at += 1;
                Ok(ClassAtom::Unit(8))
            }
            Some(b'B') => self.refuse("a non-word boundary inside a class", start),
            Some(b'p' | b'P') => self.refuse("a Unicode property escape", start),
            Some(b'k') => self.refuse("a named backreference", start),
            byte => {
                if let Some((negated, ranges)) = class_escape(byte) {
                    self.at += 1;
                    return Ok(ClassAtom::Set(if negated {
                        complement(ranges)
                    } else {
                        ranges.to_vec()
                    }));
                }
                self.char_escape().map(ClassAtom::Unit)
            }
        }
    }
}

enum ClassAtom {
    Unit(u16),
    Set(Vec<(u16, u16)>),
}

fn class_escape(byte: Option<u8>) -> Option<(bool, &'static [(u16, u16)])> {
    let byte = byte?;
    let ranges = match byte.to_ascii_lowercase() {
        b'd' => DIGIT,
        b'w' => WORD,
        b's' => SPACE,
        _ => return None,
    };
    Some((byte.is_ascii_uppercase(), ranges))
}

fn merged(mut input: Vec<(u16, u16)>) -> Vec<(u16, u16)> {
    input.sort_unstable();
    let mut result: Vec<(u16, u16)> = Vec::new();
    for (lower, upper) in input {
        if let Some((_, end)) = result
            .last_mut()
            .filter(|(_, end)| lower <= end.saturating_add(1))
        {
            *end = (*end).max(upper);
        } else {
            result.push((lower, upper));
        }
    }
    result
}

fn complement(ranges: &[(u16, u16)]) -> Vec<(u16, u16)> {
    let mut inverse = Vec::new();
    let mut start = 0_u32;
    for &(lower, upper) in ranges {
        if u32::from(lower) > start {
            inverse.push((start as u16, lower - 1));
        }
        start = u32::from(upper) + 1;
    }
    if let Ok(start) = u16::try_from(start) {
        inverse.push((start, u16::MAX));
    }
    inverse
}

enum Emit {
    Node(usize),
    Branch(Instruction),
}

fn emit(root: usize, arena: &[Node]) -> Vec<Instruction> {
    let mut out = Vec::with_capacity(arena[root].size + 1);
    let mut pending = vec![Emit::Node(root)];
    while let Some(action) = pending.pop() {
        let node = match action {
            Emit::Node(node) => &arena[node],
            Emit::Branch(branch) => {
                out.push(branch);
                continue;
            }
        };
        let start = out.len();
        let end = start + node.size;
        match &node.syntax {
            Syntax::Leaf(leaf) => out.push(leaf.clone()),
            Syntax::Sequence(nodes) => {
                pending.extend(nodes.iter().rev().map(|&id| Emit::Node(id)));
            }
            Syntax::Alternatives(nodes) => {
                if let Some((&last, head)) = nodes.split_last() {
                    pending.push(Emit::Node(last));
                    let mut offset = end - arena[last].size;
                    for &branch in head.iter().rev() {
                        let next = offset;
                        offset -= arena[branch].size + 2;
                        pending.push(Emit::Branch(Instruction::Jump(end)));
                        pending.push(Emit::Node(branch));
                        pending.push(Emit::Branch(Instruction::Split(offset + 1, next)));
                    }
                }
            }
            Syntax::Repeat {
                body,
                min,
                max,
                lazy,
            } => {
                let width = arena[*body].size;
                if let Some(max) = max {
                    // Each optional copy jumps past all later optional copies.
                    for index in (*min..*max).rev() {
                        let offset = start + width * index + (index - min);
                        pending.push(Emit::Node(*body));
                        pending.push(Emit::Branch(choice(offset + 1, end, *lazy)));
                    }
                    if width != 0 {
                        pending.extend((0..*min).map(|_| Emit::Node(*body)));
                    }
                } else if *min == 0 {
                    out.push(choice(start + 1, end, *lazy));
                    pending.push(Emit::Branch(Instruction::Jump(start)));
                    pending.push(Emit::Node(*body));
                } else {
                    let repeat = start + width * (min - 1);
                    pending.push(Emit::Branch(choice(repeat, end, *lazy)));
                    pending.extend((0..*min).map(|_| Emit::Node(*body)));
                }
            }
        }
    }
    out
}

fn choice(enter: usize, skip: usize, lazy: bool) -> Instruction {
    let (first, second) = if lazy { (skip, enter) } else { (enter, skip) };
    Instruction::Split(first, second)
}

#[cfg(test)]
mod tests {
    use super::{lower, Instruction::*, Pattern};
    use ix_trace_rs::trace;

    #[trace("FR-057-AC-3", "FR-057-AC-13")]
    #[test]
    fn ascii_classes_alternation_repetition_and_astral_literals_keep_exact_program_order() {
        assert_eq!(
            lower("^(A|b){1,2}?$").unwrap(),
            Pattern::Program(vec![
                Bol,
                Split(2, 4),
                Char(65),
                Jump(5),
                Char(98),
                Split(10, 6),
                Split(7, 9),
                Char(65),
                Jump(10),
                Char(98),
                Eol,
                Match,
            ])
        );
        assert_eq!(
            lower("🙂").unwrap(),
            Pattern::Program(vec![Char(0xd83d), Char(0xde42), Match])
        );
        assert_eq!(
            lower("[a-cb-d]").unwrap(),
            Pattern::Program(vec![
                Class {
                    negated: false,
                    ranges: vec![(97, 100)]
                },
                Match,
            ])
        );
    }

    #[trace("FR-057-AC-3")]
    #[test]
    fn deeply_nested_supported_groups_do_not_consume_the_host_call_stack() {
        let source = format!("{}a{}", "(?:".repeat(4096), ")".repeat(4096));
        assert_eq!(
            lower(&source).unwrap(),
            Pattern::Program(vec![Char(97), Match])
        );
    }

    #[trace("FR-057-AC-3", "FR-057-AC-11")]
    #[test]
    fn unsupported_constructs_and_size_excess_refuse_with_an_exact_proved_exception() {
        for (input, reason) in [
            ("(?=a)", "lookahead"),
            ("(?<!a)", "lookbehind"),
            (r"(a)\1", "backreference"),
            (r"\bword", "word boundary"),
            (r"\u{1f642}", "code-point escape"),
            ("(?:a?)*", "empty string"),
            ("(?:ab){900000}", "instruction bound"),
        ] {
            let refusal = lower(input).expect_err(input);
            assert!(refusal.construct.contains(reason), "{input}: {refusal}");
        }
        let data: serde_json::Value = serde_json::from_str(super::PROVED).unwrap();
        for (pattern, entry) in data["entries"].as_object().unwrap() {
            assert_eq!(
                lower(pattern).unwrap(),
                Pattern::Proved(entry["validator"].as_str().unwrap().into())
            );
        }
    }

    #[trace("FR-100-AC-58")]
    #[test]
    fn a_braced_quantifier_with_no_atom_is_refused_and_the_lazy_forms_are_not() {
        for input in [
            "a{1,2}{3}",
            "a{2}{3}",
            "a+{2}",
            "a?{2}",
            "a{2}*",
            "a**",
            "^{3}",
            "(?:{3})",
            "a|{3}",
            "(?:ab){2}{3}",
            "a*{2,}",
        ] {
            let refusal = lower(input).expect_err(input);
            assert!(
                refusal.construct.contains("a quantifier with no atom"),
                "{input}: {refusal}"
            );
        }
        for input in [
            "a+?",
            "a*?",
            "a{2}?",
            "a{,3}",
            "a{",
            "a{x}",
            "{x}",
            "a{1,2}?b{3}",
        ] {
            lower(input).expect(input);
        }
    }

    #[trace(
        "FR-100-AC-59",
        "FR-100-AC-60",
        "FR-100-AC-61",
        "FR-100-AC-62",
        "FR-100-AC-63"
    )]
    #[test]
    fn a_pattern_agrees_across_code_units_and_code_points_only_in_the_admitted_shapes() {
        use super::{code_point_reading, CodePointReading::*, SPLIT, WIDE};
        for alike in [
            "^.*$",
            r#"^[^"]+$"#,
            "^a.*b$",
            "^[^@]+@[^@]+$",
            "^.+@.*$",
            "^.*.+$",
            "^[\\x20-\\uffff]*$",
            "^[^\\x20-\\uffff]*$",
            "^[^\\u0000-\\uffff]*$",
            "^[^\\0-\\uffff]+$",
            "^[\\x20-\\uffff]",
            "[\\x20-\\uffff]$",
            "^.",
            "^a.",
            ".$",
            "^.?",
            "^(?:ab)+.*$",
            "^[a-z]*$",
            r"^\d+$",
            "^😀$",
            "^a😀b$",
            "^.*😀$",
            "😀",
            "ab",
            "^(?:a|b)*.*$|^c.+$",
            "a.*",
            ".+",
        ] {
            assert_eq!(code_point_reading(alike), Alike, "{alike}");
        }
        for single in [
            "^.$",
            "^a.b$",
            "^a.?b$",
            r"^\D$",
            r"^\W$",
            "^[^x]$",
            "^[^]$",
            r"^[\s\S]$",
            r"^[\w\W]$",
            "^[^\\u0000]$",
            "^x[^y]z$|^.$",
            "^.a.$",
            "a.b",
            "^[\\u0000-\\uffff]$",
            "^(?:.)$",
            "^.(?:$)",
            "(?:^).$",
            "^.😀$",
        ] {
            assert_eq!(code_point_reading(single), BmpOnly, "{single}");
        }
        for (differing, construct) in [
            ("^.{2}$", WIDE),
            ("^[^x]{1,3}$", WIDE),
            ("^.+.+$", WIDE),
            ("^.+a?.+$", WIDE),
            (r"^[\s\S]{3}$", WIDE),
            ("^(?:a|.)*$", WIDE),
            ("^(?:.*a)+$", WIDE),
            ("^.{1,}.{1,}$", WIDE),
            ("^.?.?$", WIDE),
            ("^.(?:,|$)", WIDE),
            ("(?:^|a).$", WIDE),
            ("(?:^|,)[^,](?:,|$)", WIDE),
            (r"(?:^|\s)\S(?:\s|$)", WIDE),
            ("^.*a.$", WIDE),
            ("^.$|^.*$", WIDE),
            ("^😀+$", SPLIT),
            ("^[😀]$", SPLIT),
            ("^[a-😀]$", SPLIT),
            (r"^\ud83d$", SPLIT),
            (r"^[\ud83d]$", SPLIT),
            (r"^\ude00\ud83d$", SPLIT),
            ("^a{2}😀{2}$", SPLIT),
        ] {
            assert_eq!(
                code_point_reading(differing),
                Refused(construct),
                "{differing}"
            );
        }
    }

    #[trace("FR-100-AC-65")]
    #[test]
    fn an_identity_escape_of_a_letter_or_digit_is_refused_and_the_defined_escapes_are_not() {
        for input in [r"\A", r"a\Z", r"\e", r"\i", r"\y", r"[\i]", r"[\Q]"] {
            let refusal = lower(input).expect_err(input);
            assert!(
                refusal.construct.contains("an identity escape of a letter"),
                "{input}: {refusal}"
            );
        }
        let input = r"[\1]";
        let refusal = lower(input).expect_err(input);
        assert!(
            refusal.construct.contains("octal") || refusal.construct.contains("backreference"),
            "{input}: {refusal}"
        );
        for input in [
            r"\.",
            r"\-",
            r"\/",
            r"\\",
            r"\n",
            r"\r",
            r"\t",
            r"\f",
            r"\v",
            r"\0",
            r"\x41",
            r"A",
            r"\cJ",
            r"\d\D\w\W\s\S",
            r"[\-\]\\]",
        ] {
            lower(input).expect(input);
        }
    }
}
