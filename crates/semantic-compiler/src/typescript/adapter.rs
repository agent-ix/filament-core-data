use agent_ix_semantic_ir::diag::Located;
use agent_ix_semantic_ir::json::{write_string, Json};
use ix_trace_rs::implements;

use super::classify::{classify, VariantPolicy};
use super::normalized::comparison_bytes;
use super::reader::{check_document_members, Limits, MemberAdmission};
use crate::NULL;

/// Appends one TypeScript adapter answer for a materialized corpus case.
/// The answer uses the TypeScript reader, normalizer, and classifier.
#[implements("FR-070-AC-2", "FR-070-AC-21")]
pub fn conformance_answer(id: &str, case: &Json, output: &mut String) -> Result<(), String> {
    let bundle = case
        .get("input")
        .ok_or("materialized input bundle is missing")?;
    write_identity(output, id);
    let Some((diagnostics, blocked)) = decision(bundle)? else {
        output.push_str(",\"support\":\"unavailable\"}");
        return Ok(());
    };
    let comparison = if let Some(before) = case.get("before") {
        let Some((_, before_blocked)) = decision(before)? else {
            output.push_str(",\"support\":\"unavailable\"}");
            return Ok(());
        };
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
    write_string(
        output,
        if blocked {
            "invalid"
        } else if diagnostics.is_empty() {
            "success"
        } else {
            "lossy"
        },
    );
    output.push_str(",\"diagnostics\":[");
    for (position, diagnostic) in diagnostics.iter().enumerate() {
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

fn decision(bundle: &Json) -> Result<Option<(Vec<Located>, bool)>, String> {
    let admission = check_document_members(bundle, &Limits::default())?;
    match admission {
        MemberAdmission::Unavailable(_) | MemberAdmission::Checked { omitted: 1.., .. } => Ok(None),
        MemberAdmission::Checked {
            diagnostics,
            blocked,
            suppressions,
            omitted: 0,
        } => {
            // The target records absent-input suppressions internally. The
            // conformance wire format only compares diagnostics and state.
            drop(suppressions);
            Ok(Some((diagnostics, blocked)))
        }
    }
}
