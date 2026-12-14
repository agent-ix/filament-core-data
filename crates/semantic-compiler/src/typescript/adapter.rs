use agent_ix_semantic_ir::json::{write_string, Json};
use agent_ix_semantic_ir::rules::RuleLimits;
use agent_ix_semantic_ir::{decide_with, ResultState};
use ix_trace_rs::implements;

use super::classify::{classify, VariantPolicy};
use super::normalized::comparison_bytes;
use crate::NULL;

/// Appends one TypeScript adapter answer for a materialized corpus case.
/// Admission is decided by the Rust IR reader; the normalizer and classifier are the TypeScript target's.
#[implements("FR-070-AC-2", "FR-070-AC-21")]
pub fn conformance_answer(
    id: &str,
    case: &Json,
    limits: RuleLimits,
    output: &mut String,
) -> Result<(), String> {
    let bundle = case
        .get("input")
        .ok_or("materialized input bundle is missing")?;
    write_identity(output, id);
    let verdict = decide_with(bundle, limits);
    let blocked = verdict.result_state == ResultState::Invalid;
    let comparison = if let Some(before) = case.get("before") {
        let before_blocked = decide_with(before, limits).result_state == ResultState::Invalid;
        Some(classify(
            before.get("ir").unwrap_or(&NULL),
            bundle.get("ir").unwrap_or(&NULL),
            bundle.get("consumerPolicy"),
            before_blocked || blocked,
            VariantPolicy::Corpus,
        ))
    } else {
        None
    };
    output.push_str(",\"support\":\"supported\",\"resultState\":");
    write_string(output, verdict.result_state.as_str());
    output.push_str(",\"diagnostics\":[");
    for (position, diagnostic) in verdict.diagnostics.iter().enumerate() {
        if position > 0 {
            output.push(',');
        }
        diagnostic.write_json(output);
    }
    output.push_str("],\"normalized\":");
    write_string(
        output,
        &comparison_bytes(bundle.get("ir").unwrap_or(&NULL))?,
    );
    if let Some(classification) = comparison {
        output.push_str(",\"classification\":");
        write_string(output, classification.as_str());
    }
    output.push('}');
    Ok(())
}

fn write_identity(output: &mut String, id: &str) {
    output.push_str("{\"adapter\":\"typescript-backend\",\"adapterVersion\":\"1.0.0\",\"caseId\":");
    write_string(output, id);
}
