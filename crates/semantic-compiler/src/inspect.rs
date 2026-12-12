//! Text and canonical JSON inspections of the original Semantic IR.

use crate::{ReadIr, NULL};
use agent_ix_semantic_ir::json::{to_canonical_string, Json};
use ix_trace_rs::implements;
use std::collections::BTreeMap;
use std::fmt::Write;

const NODE_COUNTS: [&str; 5] = [
    "fields",
    "constraints",
    "relationships",
    "operations",
    "clauses",
];

/// The common summary used by both inspection formats.
pub struct Inspection<'a> {
    ir: &'a ReadIr,
    types: Vec<&'a Json>,
    kinds: BTreeMap<&'a str, usize>,
}

/// Builds the deterministic inspection record.
#[implements("FR-052-AC-7", "FR-052-AC-8")]
pub fn inspect_ir(ir: &ReadIr) -> Inspection<'_> {
    let mut types: Vec<_> = array(ir.document(), "types").iter().collect();
    types.sort_by(|left, right| string(left, "identity").cmp(string(right, "identity")));
    let mut kinds = BTreeMap::new();
    for definition in &types {
        *kinds.entry(string(definition, "kind")).or_default() += 1;
    }
    Inspection { ir, types, kinds }
}

impl Inspection<'_> {
    /// Writes the human-readable summary.
    #[implements("FR-052-AC-7", "FR-052-AC-17")]
    pub fn text(&self) -> String {
        let document = self.ir.document();
        let package = member(document, "package");
        let source = member(document, "source");
        let mut text = format!(
            "contract        {}\npackage         {} {}\nsource          {} ({})\ntypes           {}\n",
            label(document, "contractVersion"),
            label(package, "identity"),
            label(package, "version"),
            label(source, "identity"),
            label(source, "dialect"),
            self.types.len(),
        );
        for (kind, total) in &self.kinds {
            let _ = writeln!(text, "  {kind:<12}  {total}");
        }
        text.push_str("\nidentity  kind  fields constraints relationships operations clauses\n");
        for entry in &self.types {
            let _ = write!(
                text,
                "{}  {} ",
                string(entry, "identity"),
                string(entry, "kind")
            );
            for key in NODE_COUNTS {
                let _ = write!(text, " {}", array(entry, key).len());
            }
            text.push('\n');
        }
        if !self.ir.suppressions().is_empty() {
            text.push_str("\nsuppressed (no package resolution supplied):\n");
            for entry in self.ir.suppressions() {
                let _ = writeln!(text, "  {}  {}", entry.rule, entry.identity);
            }
        }
        if !self.ir.diagnostics().is_empty() {
            text.push_str("\ndiagnostics:\n");
            for entry in self.ir.diagnostics() {
                let _ = write!(text, "  {}  {}", entry.code, entry.pointer);
                if let Some(locus) = &entry.locus {
                    let _ = write!(
                        text,
                        " ({}:{}:{})",
                        string(locus, "path"),
                        to_canonical_string(member(locus, "startLine")),
                        to_canonical_string(member(locus, "startColumn")),
                    );
                }
                let _ = writeln!(text, "  {}", entry.message);
            }
        }
        text
    }

    /// Writes the canonical JSON summary and final newline.
    #[implements("FR-052-AC-8", "FR-052-AC-17")]
    pub fn json(&self) -> String {
        let document = self.ir.document();
        let diagnostics = self.ir.diagnostics().iter().map(|entry| {
            let mut diagnostic = vec![
                ("code".to_owned(), Json::Str(entry.code.to_owned())),
                ("message".to_owned(), Json::Str(entry.message.clone())),
                ("pointer".to_owned(), Json::Str(entry.pointer.clone())),
            ];
            if let Some(locus) = &entry.locus {
                diagnostic.push(("locus".to_owned(), locus.clone()));
            }
            Json::Object(diagnostic)
        });
        let suppressions = self.ir.suppressions().iter().map(|entry| {
            object([
                ("rule", Json::Str(entry.rule.to_owned())),
                ("identity", Json::Str(entry.identity.clone())),
            ])
        });
        let types = self.types.iter().map(|entry| {
            object(
                [
                    ("identity", Json::Str(string(entry, "identity").to_owned())),
                    ("kind", Json::Str(string(entry, "kind").to_owned())),
                ]
                .into_iter()
                .chain(NODE_COUNTS.map(|key| (key, number(array(entry, key).len())))),
            )
        });
        let summary = object([
            (
                "contractVersion",
                member(document, "contractVersion").clone(),
            ),
            (
                "package",
                select(member(document, "package"), ["identity", "version"]),
            ),
            (
                "source",
                select(member(document, "source"), ["identity", "dialect"]),
            ),
            ("typeCount", number(self.types.len())),
            (
                "kinds",
                object(
                    self.kinds
                        .iter()
                        .map(|(&kind, &total)| (kind, number(total))),
                ),
            ),
            ("types", Json::Array(types.collect())),
            ("diagnostics", Json::Array(diagnostics.collect())),
            ("suppressed", Json::Array(suppressions.collect())),
        ]);
        format!("{}\n", to_canonical_string(&summary))
    }
}

fn array<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    member(node, key).as_array().unwrap_or_default()
}

fn member<'a>(node: &'a Json, key: &str) -> &'a Json {
    node.get(key).unwrap_or(&NULL)
}

fn label<'a>(node: &'a Json, key: &str) -> &'a str {
    member(node, key).as_str().unwrap_or("null")
}

fn string<'a>(node: &'a Json, key: &str) -> &'a str {
    match node.get(key) {
        Some(Json::Object(_)) => "[object Object]",
        Some(Json::Str(value)) => value,
        _ => "undefined",
    }
}

fn number(count: usize) -> Json {
    Json::Number(count.to_string())
}

fn select<'a>(node: &Json, keys: impl IntoIterator<Item = &'a str>) -> Json {
    object(keys.into_iter().map(|key| (key, member(node, key).clone())))
}

fn object<'a>(entries: impl IntoIterator<Item = (&'a str, Json)>) -> Json {
    Json::Object(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}
