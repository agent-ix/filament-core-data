//! Admission and lowering of the kernel's enumerated JSON Schema projection.

use agent_ix_semantic_ir::{
    diag::{child, index},
    json::Json,
};
use ix_trace_rs::implements;
#[cfg(test)]
use ix_trace_rs::trace;
use std::collections::BTreeSet;

mod artifact;
mod lower;
pub use artifact::artifact_json;
pub(super) use lower::adjacent_branch;
pub use lower::lower_bundle;

const INVENTORY_MISMATCH: &str = "agent-ix.compiler.KERNEL_INVENTORY_MISMATCH";
const UNSUPPORTED_KEYWORD: &str = "agent-ix.compiler.UNSUPPORTED_SCHEMA_KEYWORD";
const UNSUPPORTED_SHAPE: &str = "agent-ix.compiler.UNSUPPORTED_SCHEMA_SHAPE";
const LOSS_ROWS: &[serde_json::Value] = &[];
const COMPILER_DIAGNOSTICS: &str = include_str!("../../data/diagnostics.json");
const INVENTORY_BUCKETS: [&str; 5] = ["models", "unions", "wireUnions", "enums", "scalars"];
const KEYWORDS: &[&str] = &[
    "$id",
    "$ref",
    "$schema",
    "anyOf",
    "const",
    "description",
    "enum",
    "items",
    "maximum",
    "minItems",
    "minLength",
    "minimum",
    "not",
    "oneOf",
    "pattern",
    "properties",
    "required",
    "type",
    "unevaluatedProperties",
    "x-agent-ix-semantic-id",
];

/// A blocking refusal in an authored kernel declaration or projection.
#[derive(Debug, Eq, PartialEq)]
pub struct Diagnostic {
    /// Registered compiler diagnostic code.
    pub code: &'static str,
    /// The fact that caused refusal.
    pub message: String,
    /// Input filename and JSON Pointer, or just a pointer for the declaration.
    pub locus: String,
}

/// Render the checked loss register for the kernel bundle.
#[implements("FR-084-AC-9")]
pub fn loss_artifact() -> Result<String, String> {
    let diagnostics: serde_json::Value =
        serde_json::from_str(COMPILER_DIAGNOSTICS).map_err(|error| error.to_string())?;
    let entries = diagnostics["entries"]
        .as_array()
        .ok_or("compiler diagnostic register has no entries array")?;
    check_loss_bijection(entries, LOSS_ROWS)?;
    artifact_json(&serde_json::json!({ "losses": LOSS_ROWS })).map_err(|error| error.to_string())
}

fn check_loss_bijection(
    entries: &[serde_json::Value],
    rows: &[serde_json::Value],
) -> Result<(), String> {
    let registered: BTreeSet<_> = entries
        .iter()
        .filter_map(|entry| entry["code"].as_str())
        .filter(|code| {
            *code != INVENTORY_MISMATCH
                && code
                    .strip_prefix("agent-ix.compiler.")
                    .is_some_and(|name| name.starts_with("KERNEL_"))
        })
        .collect();
    let declared: BTreeSet<_> = rows
        .iter()
        .map(|row| row["code"].as_str().ok_or("kernel loss row has no code"))
        .collect::<Result<_, _>>()?;
    if registered == declared && rows.len() == declared.len() {
        return Ok(());
    }
    let missing: Vec<_> = registered.difference(&declared).collect();
    let unregistered: Vec<_> = declared.difference(&registered).collect();
    Err(format!(
        "kernel loss register must have exactly one row per registered code; codes without rows: {missing:?}; unregistered rows: {unregistered:?}"
    ))
}

#[cfg(test)]
#[trace("FR-084-AC-9")]
#[test]
fn kernel_loss_artifact_matches_the_empty_bijective_register() {
    assert_eq!(
        loss_artifact().unwrap(),
        include_str!("../../../../packages/semantic-kernel/losses.json")
    );
    let code = format!("{}.KERNEL_TEST_LOSS", "agent-ix.compiler");
    let unpaired = serde_json::json!({ "code": code });
    let error = check_loss_bijection(&[unpaired], LOSS_ROWS).unwrap_err();
    assert!(error.contains(&format!("codes without rows: [{code:?}]")));
}

fn names<'a>(document: &'a Json, member: &str) -> impl Iterator<Item = &'a str> {
    document
        .get(member)
        .and_then(Json::as_array)
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
}

fn sample(names: &[&str]) -> String {
    let mut text = names.iter().take(3).copied().collect::<Vec<_>>().join(", ");
    if names.len() > 3 {
        text.push_str(", …");
    }
    text
}

/// Compare the bundle's declared files with the upstream inventory.
#[implements("FR-081-AC-3")]
pub fn check_inventory(declaration: &Json, inventory: &Json) -> Result<(), Diagnostic> {
    let declared: BTreeSet<_> = names(declaration, "documents").collect();
    let derived_names: BTreeSet<_> = INVENTORY_BUCKETS
        .into_iter()
        .flat_map(|key| names(inventory, key))
        .map(|name| format!("{name}.json"))
        .collect();
    let derived: BTreeSet<_> = derived_names.iter().map(String::as_str).collect();
    if declared == derived {
        return Ok(());
    }
    let missing: Vec<_> = derived.difference(&declared).copied().collect();
    let extra: Vec<_> = declared.difference(&derived).copied().collect();
    Err(Diagnostic {
        code: INVENTORY_MISMATCH,
        locus: "/documents".to_owned(),
        message: format!(
            "the bundle declares {} document(s) and the inventory derives {}: {} derived but undeclared ({}), {} declared but not derived ({})",
            declared.len(),
            derived.len(),
            missing.len(),
            sample(&missing),
            extra.len(),
            sample(&extra),
        ),
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Position {
    Top,
    Property,
    Item,
    Other,
}

struct SchemaCheck<'a> {
    file: &'a str,
    keywords: Vec<Diagnostic>,
    shapes: Vec<Diagnostic>,
}

impl SchemaCheck<'_> {
    fn visit(&mut self, value: &Json, path: &str, position: Position) {
        if let Some(items) = value.as_array() {
            for (offset, item) in items.iter().enumerate() {
                self.visit(item, &index(path, offset), Position::Other);
            }
        }
        let Some(members) = value.as_object() else {
            return;
        };
        for (key, member) in members {
            let pointer = child(path, key);
            if !KEYWORDS.contains(&key.as_str()) {
                let locus = format!("{}{pointer}", self.file);
                self.keywords.push(Diagnostic {
                    code: UNSUPPORTED_KEYWORD,
                    message: format!("unrecognised keyword `{key}` at {locus}"),
                    locus,
                });
                continue;
            }
            if key == "oneOf" && position == Position::Other {
                let locus = format!("{}{pointer}", self.file);
                self.shapes.push(Diagnostic {
                    code: UNSUPPORTED_SHAPE,
                    message: format!("oneOf at {locus} is outside an adjacent union position"),
                    locus,
                });
            }
            if key == "properties" {
                let placement = if position == Position::Top {
                    Position::Property
                } else {
                    Position::Other
                };
                for (name, schema) in member.as_object().unwrap_or_default() {
                    self.visit(schema, &child(&pointer, name), placement);
                }
                continue;
            }
            let placement = if key == "items"
                && position == Position::Property
                && value.get("type").and_then(Json::as_str) == Some("array")
            {
                Position::Item
            } else {
                Position::Other
            };
            self.visit(member, &pointer, placement);
        }
    }
}

/// Check the recognised keywords and permitted adjacent-union positions.
#[implements("FR-082-AC-3", "FR-082-AC-4")]
pub fn check_schema(file: &str, document: &Json) -> Vec<Diagnostic> {
    let mut check = SchemaCheck {
        file,
        keywords: Vec::new(),
        shapes: Vec::new(),
    };
    check.visit(document, "", Position::Top);
    check.keywords.append(&mut check.shapes);
    check.keywords
}

#[cfg(test)]
mod tests {
    use super::*;
    use agent_ix_semantic_ir::json::parse;
    use ix_trace_rs::trace;

    #[trace("FR-081-AC-3")]
    #[test]
    fn inventory_rejects_equal_size_substitution() {
        let inventory = parse(r#"{"models":["Record"],"wireUnions":["Wire"]}"#).unwrap();
        let declaration = parse(r#"{"documents":["Record.json","Wire.json"]}"#).unwrap();
        assert_eq!(check_inventory(&declaration, &inventory), Ok(()));
        let substituted = parse(r#"{"documents":["Record.json","Stray.json"]}"#).unwrap();
        let finding = check_inventory(&substituted, &inventory).unwrap_err();
        assert_eq!(finding.code, INVENTORY_MISMATCH);
        assert_eq!(finding.locus, "/documents");
        assert!(finding
            .message
            .contains("1 derived but undeclared (Wire.json)"));
        assert!(finding
            .message
            .contains("1 declared but not derived (Stray.json)"));
    }

    #[trace("FR-082-AC-3")]
    #[test]
    fn unsupported_shape_and_keywords_locate_the_authored_member() {
        let schema = parse(
            r#"{"$defs":{"Definition":{"type":"string"}},"properties":{"~field/name":{"type":"array",
                "items":{"oneOf":[{"type":"string"}]},"maxLength":3},
                "other":{"not":{"oneOf":[]}}},"allOf":[]}"#,
        )
        .unwrap();
        let diagnostics = check_schema("Record.json", &schema);
        let sites: Vec<_> = diagnostics
            .iter()
            .map(|finding| (finding.code, finding.locus.as_str()))
            .collect();
        assert_eq!(
            sites,
            [
                (UNSUPPORTED_KEYWORD, "Record.json/$defs"),
                (
                    UNSUPPORTED_KEYWORD,
                    "Record.json/properties/~0field~1name/maxLength"
                ),
                (UNSUPPORTED_KEYWORD, "Record.json/allOf"),
                (UNSUPPORTED_SHAPE, "Record.json/properties/other/not/oneOf"),
            ],
        );
    }

    #[trace("FR-082-AC-1", "FR-082-AC-5", "FR-082-AC-12", "FR-082-AC-14")]
    #[test]
    fn native_kernel_lowering_matches_the_committed_document() {
        let declaration = parse(include_str!(
            "../../../../packages/semantic-kernel/bundle.json"
        ))
        .unwrap();
        let inventory = parse(include_str!(
            "../../../../packages/semantic-core/inventory.json"
        ))
        .unwrap();
        check_inventory(&declaration, &inventory).unwrap();
        let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("packages/semantic-core/generated/json-schema");
        let staged: Vec<_> = names(&declaration, "documents")
            .map(|file| {
                let text = std::fs::read_to_string(directory.join(file)).unwrap();
                (file, parse(&text).unwrap())
            })
            .collect();
        let reversed: Vec<_> = staged
            .iter()
            .rev()
            .map(|(file, schema)| (*file, schema))
            .collect();
        let lowered = lower_bundle(&reversed).unwrap();
        let archived = include_str!("../../../../packages/semantic-kernel/semantic-ir.json");
        let expected: serde_json::Value = serde_json::from_str(archived).unwrap();
        if lowered != expected {
            let expected_types = expected["types"].as_array().unwrap();
            let actual_types = lowered["types"].as_array().unwrap();
            assert_eq!(actual_types.len(), expected_types.len());
            for (actual, expected) in actual_types.iter().zip(expected_types) {
                assert_eq!(actual, expected, "type {}", expected["displayName"]);
            }
            assert_eq!(lowered, expected);
        }
        let checked = crate::read_ir(
            &serde_json::to_vec(&lowered).unwrap(),
            crate::ImportedExports::Unknown,
        )
        .unwrap();
        assert!(!checked.diagnostics().iter().any(|finding| finding.blocking));
        assert_eq!(artifact_json(&lowered).unwrap(), archived);
    }
}
