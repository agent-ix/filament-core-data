//! Lowered constraints as the check tables of the C runtime.

use super::json::literal;
use super::types::Package;
use crate::enforcement::{DURATION, UUID};
use crate::rust_serde::constraints::{Bound, Check};
use crate::rust_serde::patterns::{lower, Instruction, Pattern};
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

/// The longest string literal a C99 compiler has to take.
const LITERAL: usize = 4000;

fn bound(kind: Bound) -> &'static str {
    match kind {
        Bound::Min => "MIN",
        Bound::Max => "MAX",
        Bound::ExclusiveMin => "EXCLUSIVE_MIN",
        Bound::ExclusiveMax => "EXCLUSIVE_MAX",
    }
}

/// An enumerated value in the form the runtime compares.
fn value(node: &Json) -> String {
    if let Some(text) = node.as_str() {
        return text.to_owned();
    }
    match node.as_bool() {
        Some(value) => value.to_string(),
        None => format!("{:?}", node.as_f64().unwrap_or_default()),
    }
}

pub(super) fn bounded(kind: Bound, text: &str) -> String {
    format!(
        "{{.kind = AGX_CHECK_{}, .text = {}}}",
        bound(kind),
        literal(text)
    )
}

impl Package<'_> {
    /// A constant text: a literal, or an array where the literal would be too long.
    pub(super) fn constant(&mut self, text: &str) -> String {
        if text.len() <= LITERAL {
            return literal(text);
        }
        let name = self.claim(&format!("{}_text", self.prefix));
        let bytes: Vec<_> = text.bytes().map(|byte| format!("(char){byte}")).collect();
        self.data.push(format!(
            "static const char {name}[] = {{{}, 0}};",
            bytes.join(", ")
        ));
        name
    }

    fn values(&mut self, values: &[String]) -> (String, usize) {
        if values.is_empty() {
            return ("NULL".to_owned(), 0);
        }
        let texts: Vec<_> = values.iter().map(|text| self.constant(text)).collect();
        let name = self.claim(&format!("{}_values", self.prefix));
        self.data.push(format!(
            "static const char *const {name}[] = {{{}}};",
            texts.join(", ")
        ));
        (name, values.len())
    }

    /// The matcher check of a pattern, its program emitted once a source.
    #[implements("FR-198-AC-3")]
    pub(super) fn program(&mut self, source: &str, program: &[Instruction]) -> String {
        let name = if let Some(name) = self.programs.get(source) {
            name.clone()
        } else {
            let name = self.claim(&format!("{}_program", self.prefix));
            let mut steps = Vec::new();
            for step in program {
                steps.push(match step {
                    Instruction::Char(unit) => format!("{{AGX_CHAR, {unit}, 0, NULL}}"),
                    Instruction::Any => "{AGX_ANY_UNIT, 0, 0, NULL}".to_owned(),
                    Instruction::Class { negated, ranges } => {
                        let table = self.ranges(ranges);
                        format!(
                            "{{AGX_CLASS, {}, {}, {table}}}",
                            ranges.len(),
                            u8::from(*negated)
                        )
                    }
                    Instruction::Bol => "{AGX_BOL, 0, 0, NULL}".to_owned(),
                    Instruction::Eol => "{AGX_EOL, 0, 0, NULL}".to_owned(),
                    Instruction::Split(left, right) => {
                        format!("{{AGX_SPLIT, {left}, {right}, NULL}}")
                    }
                    Instruction::Jump(to) => format!("{{AGX_JUMP, {to}, 0, NULL}}"),
                    Instruction::Match => "{AGX_MATCH, 0, 0, NULL}".to_owned(),
                });
            }
            self.data.push(format!(
                "static const agx_instruction {name}[] = {{\n  {}\n}};",
                steps.join(",\n  ")
            ));
            self.program_max = self.program_max.max(program.len());
            self.programs.insert(source.to_owned(), name.clone());
            name
        };
        format!(
            "{{.kind = AGX_CHECK_PATTERN, .program = {name}, .length = {}}}",
            program.len()
        )
    }

    fn ranges(&mut self, ranges: &[(u16, u16)]) -> String {
        if ranges.is_empty() {
            return "NULL".to_owned();
        }
        let body: Vec<_> = ranges
            .iter()
            .map(|(low, high)| format!("{{{low}, {high}}}"))
            .collect();
        let body = body.join(", ");
        if let Some(name) = self.ranges.get(&body) {
            return name.clone();
        }
        let name = self.claim(&format!("{}_ranges", self.prefix));
        self.data
            .push(format!("static const agx_range {name}[] = {{{body}}};"));
        self.ranges.insert(body, name.clone());
        name
    }

    /// The check of one constraint, or none where the text form states it.
    pub(super) fn check(
        &mut self,
        identity: &str,
        check: &Check<'_>,
        form: &mut &'static str,
    ) -> Vec<String> {
        vec![match check {
            Check::Integer(kind, text)
            | Check::Decimal(kind, text)
            | Check::Instant(kind, text, _) => bounded(*kind, text),
            Check::Number(kind, limit) => bounded(*kind, &format!("{limit:?}")),
            Check::Length(minimum, length) => format!(
                "{{.kind = AGX_CHECK_{}_LENGTH, .length = {length}u}}",
                if *minimum { "MIN" } else { "MAX" }
            ),
            Check::EnumValues(values) => {
                let values: Vec<_> = values.iter().map(value).collect();
                let (name, count) = self.values(&values);
                format!("{{.kind = AGX_CHECK_ENUM, .values = {name}, .length = {count}}}")
            }
            Check::NotEnumValues(values) => {
                let values: Vec<_> = values.iter().map(value).collect();
                let (name, count) = self.values(&values);
                format!("{{.kind = AGX_CHECK_NOT_ENUM, .values = {name}, .length = {count}}}")
            }
            Check::Nonempty => "{.kind = AGX_CHECK_NONEMPTY}".to_owned(),
            Check::Unique => "{.kind = AGX_CHECK_UNIQUE}".to_owned(),
            Check::Pattern(source, Pattern::Program(program)) => self.program(source, program),
            Check::Pattern(source, Pattern::Proved(validator)) => match validator.as_str() {
                "Uuid" => self.matcher(UUID),
                "Duration" => self.matcher(DURATION),
                "Date" | "DateTime" => {
                    let wanted = if validator == "Date" {
                        "AGX_TEXT_DATE"
                    } else {
                        "AGX_TEXT_DATE_TIME"
                    };
                    if *form == "AGX_TEXT_PLAIN" || *form == wanted {
                        *form = wanted;
                        return Vec::new();
                    }
                    // No text is a date and a date-time at once.
                    "{.kind = AGX_CHECK_ENUM}".to_owned()
                }
                "SourceLocusPath" => {
                    "{.kind = AGX_CHECK_PROVED, .proved = agx_proved_source_locus_path}".to_owned()
                }
                _ => {
                    self.bounds.report(
                        "agent-ix.c99.UNSUPPORTED_VALIDATOR",
                        identity,
                        format!("{identity} has the pattern {source}, whose validator {validator} has no C port"),
                    );
                    return Vec::new();
                }
            },
        }]
    }

    pub(super) fn matcher(&mut self, source: &str) -> String {
        match lower(source) {
            Ok(Pattern::Program(program)) => self.program(source, &program),
            _ => unreachable!("a pattern of the backend lowers to a program"),
        }
    }
}
