//! Renders the shared runtime support module for generated crates.

use ix_trace_rs::implements;
use serde::Deserialize;

use super::literals::{const_item, rust_string, Literal};
use super::patterns::{lower, Instruction, Pattern};

const PRELUDE: &str = include_str!("../../data/rust-serde/support-template.rs");
const PATTERNS: &str = include_str!("../../data/rust-serde/published-patterns.json");

#[derive(Deserialize)]
struct PublishedPatterns {
    patterns: PatternTable,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PatternTable {
    semantic_identity: IdentityPattern,
}

#[derive(Deserialize)]
struct IdentityPattern {
    regex: String,
    constraint: String,
}

/// The published pattern of a semantic identity.
pub(crate) fn semantic_identity() -> String {
    let published: PublishedPatterns =
        serde_json::from_str(PATTERNS).expect("valid published patterns");
    published.patterns.semantic_identity.regex
}

/// Renders one complete generated support.rs file from its native template.
///
/// The public wire pattern is taken from the pinned table and lowered to the
/// existing support matcher. The result does not consult the host filesystem.
#[implements("FR-057-AC-6", "FR-057-AC-13", "FR-054-AC-33", "FR-054-AC-34")]
pub fn render() -> Result<String, String> {
    let published: PublishedPatterns =
        serde_json::from_str(PATTERNS).map_err(|error| error.to_string())?;
    let identity = published.patterns.semantic_identity;
    let Pattern::Program(program) = lower(&identity.regex).map_err(|error| error.to_string())?
    else {
        return Err("the published semantic identity requires a matcher program".to_owned());
    };
    let mut lines = vec![PRELUDE.trim_end_matches('\n').to_owned(), String::new()];
    doc(
        &mut lines,
        "The semantic identity of the published \u{60}semanticIdentity\u{60} pattern.",
    );
    add_string(
        &mut lines,
        "SEMANTIC_IDENTITY_CONSTRAINT",
        &identity.constraint,
    );
    lines.push(String::new());
    doc(
        &mut lines,
        "The published \u{60}semanticIdentity\u{60} pattern, as text, for a rejection message.",
    );
    add_string(&mut lines, "SEMANTIC_IDENTITY_SOURCE", &identity.regex);
    lines.push(String::new());
    doc(
        &mut lines,
        "The published \u{60}semanticIdentity\u{60} pattern, lowered to a matcher program.",
    );
    let entries = program
        .into_iter()
        .map(|instruction| instruction_literal("MatcherInst", instruction))
        .collect();
    lines.extend(const_item(
        "pub ",
        "SEMANTIC_IDENTITY_PATTERN",
        "&[MatcherInst]",
        &Literal::Slice(entries),
    ));
    lines.push(String::new());
    doc(
        &mut lines,
        "The code a rejected required extension is reported under.",
    );
    lines.push("///".to_owned());
    doc(
        &mut lines,
        "It carries the published reader spelling rather than a generator one,",
    );
    doc(
        &mut lines,
        "because \u{60}conformance/diagnostic-codes.json\u{60} already names this defect and",
    );
    doc(
        &mut lines,
        "a second spelling for one defect is two registries that have to agree.",
    );
    add_string(
        &mut lines,
        "UNKNOWN_REQUIRED_EXTENSION_CODE",
        "agent-ix.semantic-ir.UNKNOWN_REQUIRED_EXTENSION",
    );
    lines.push(String::new());
    doc(
        &mut lines,
        "The severity the registry declares for that code.",
    );
    add_string(&mut lines, "UNKNOWN_REQUIRED_EXTENSION_SEVERITY", "error");
    lines.push(String::new());
    doc(&mut lines, "The owner the registry declares for that code.");
    add_string(
        &mut lines,
        "UNKNOWN_REQUIRED_EXTENSION_OWNER",
        "ix://agent-ix/filament-core-data/semantic-ir",
    );
    lines.push(String::new());
    Ok(lines.join("\n"))
}

fn doc(lines: &mut Vec<String>, text: &str) {
    lines.push(format!("/// {text}"));
}

fn add_string(lines: &mut Vec<String>, name: &str, value: &str) {
    lines.extend(const_item(
        "pub ",
        name,
        "&str",
        &Literal::atom(rust_string(value)),
    ));
}

pub(super) fn instruction_literal(path: &str, instruction: Instruction) -> Literal {
    match instruction {
        Instruction::Char(byte) => Literal::atom(format!("{path}::Char({byte})")),
        Instruction::Any => Literal::atom(format!("{path}::Any")),
        Instruction::Bol => Literal::atom(format!("{path}::Bol")),
        Instruction::Eol => Literal::atom(format!("{path}::Eol")),
        Instruction::Split(first, second) => {
            Literal::atom(format!("{path}::Split({first}, {second})"))
        }
        Instruction::Jump(target) => Literal::atom(format!("{path}::Jump({target})")),
        Instruction::Match => Literal::atom(format!("{path}::Match")),
        Instruction::Class { negated, ranges } => Literal::Struct(
            format!("{path}::Class"),
            vec![
                ("negated", Literal::atom(negated.to_string())),
                (
                    "ranges",
                    Literal::Slice(
                        ranges
                            .into_iter()
                            .map(|(lower, upper)| Literal::atom(format!("({lower}, {upper})")))
                            .collect(),
                    ),
                ),
            ],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{render, PublishedPatterns, PATTERNS};
    use ix_trace_rs::trace;
    use serde_json::Value;

    #[trace("FR-057-AC-6", "FR-057-AC-13")]
    #[test]
    fn support_matches_the_three_existing_generated_crates_byte_for_byte() {
        let rendered = render().unwrap();
        for golden in [
            include_str!("../../../../test/fixtures/rust-serde/goldens/minimal-2-0/src/support.rs"),
            include_str!("../../../../test/fixtures/rust-serde/goldens/core-2-0/src/support.rs"),
            include_str!("../../../../test/fixtures/rust-serde/goldens/package-2-0/src/support.rs"),
        ] {
            if rendered != golden {
                let mismatch = rendered
                    .lines()
                    .zip(golden.lines())
                    .position(|(left, right)| left != right)
                    .unwrap_or_default();
                panic!(
                    "support diverges at line {}: {:?} vs {:?}",
                    mismatch + 1,
                    rendered.lines().nth(mismatch),
                    golden.lines().nth(mismatch)
                );
            }
        }
        let table: PublishedPatterns = serde_json::from_str(PATTERNS).unwrap();
        let common: Value = serde_json::from_str(agent_ix_semantic_schema::COMMON).unwrap();
        assert_eq!(
            common["$defs"]["semanticIdentity"]["pattern"],
            table.patterns.semantic_identity.regex
        );
    }
}
