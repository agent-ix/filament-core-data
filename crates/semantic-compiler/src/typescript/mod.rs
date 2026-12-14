//! The native TypeScript target and its independent conformance process.

mod adapter;
mod classify;
mod identity;
mod identity_header;
mod loss;
mod model;
mod names;
mod normalized;
mod package;
mod reader;
mod runtime;
mod structural;
mod types;
mod validators;

pub use adapter::conformance_answer;

use agent_ix_semantic_ir::diag::{Located, Severity};
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

use crate::{
    json_schema::advisories,
    targets::{File, State},
    IrLimits, NULL,
};

use reader::{check_document_members, Limits, MemberAdmission, ResourceStop};

const COMPILER: &str = "ix://agent-ix/filament-core-data/compiler";

pub(crate) struct Projection {
    pub(crate) state: State,
    pub(crate) files: Vec<File>,
    pub(crate) diagnostics: Vec<Located>,
}

impl Projection {
    fn refusal(state: State, diagnostics: Vec<Located>) -> Self {
        Self {
            state,
            files: Vec::new(),
            diagnostics,
        }
    }
}

#[implements("FR-068-AC-23", "FR-068-AC-27", "FR-068-AC-32")]
pub(crate) fn generate(
    bundle: &Json,
    limits: IrLimits,
    max_diagnostics: usize,
) -> Result<Projection, String> {
    let admission = check_document_members(
        bundle,
        &Limits {
            max_nodes: limits.max_nodes,
            max_collection_items: limits.max_collection_items,
            max_diagnostics,
            max_alias_depth: limits.max_depth,
        },
    )?;
    let (mut diagnostics, blocked, omitted) = match admission {
        MemberAdmission::Unavailable(stop) => return Ok(resource_refusal(stop)),
        MemberAdmission::Checked {
            diagnostics,
            blocked,
            omitted,
            suppressions: _,
        } => (diagnostics, blocked, omitted),
    };
    for diagnostic in &mut diagnostics {
        if !diagnostic.pointer.is_empty() {
            diagnostic.message = format!("{}: {}", diagnostic.pointer, diagnostic.message);
        }
    }
    if omitted > 0 {
        diagnostics.push(Located {
            pointer: String::new(),
            code: "agent-ix.compiler.DIAGNOSTIC_LIMIT_REACHED",
            severity: Severity::Warning,
            message: format!("IR admission omitted {omitted} diagnostics from the report"),
            owner: COMPILER.to_owned(),
            blocking: false,
            locus: None,
        });
    }
    if blocked {
        return Ok(Projection::refusal(State::Invalid, diagnostics));
    }
    let ir = bundle.get("ir").unwrap_or(&NULL);
    let subjects = crate::enforcement::Subjects::new(ir);
    let mut refusals = subjects.refused().to_vec();
    refusals.extend(crate::default_check::refused(ir, &subjects));
    if !refusals.is_empty() {
        let refused = refusals
            .into_iter()
            .map(|mut refusal| {
                refusal.locus = agent_ix_semantic_ir::diag::locus_for(bundle, &refusal.pointer);
                refusal
            })
            .collect();
        return Ok(Projection::refusal(State::Unsupported, refused));
    }
    let state = if diagnostics.is_empty() {
        State::Success
    } else {
        State::Lossy
    };
    let losses = loss::declared(bundle);
    if !losses.is_empty() {
        return Ok(Projection::refusal(State::Unsupported, losses));
    }
    let model = match model::resolve(bundle) {
        Ok(model) => model,
        Err(error) => {
            return Ok(Projection::refusal(
                State::Unsupported,
                loss::model(bundle, error),
            ))
        }
    };
    let losses = loss::generated_names(bundle, &model);
    if !losses.is_empty() {
        return Ok(Projection::refusal(State::Unsupported, losses));
    }
    let files = match package::render(&model) {
        Ok(files) => files,
        Err(error) => {
            return Ok(Projection::refusal(
                State::Unsupported,
                vec![loss::package(bundle, error)],
            ))
        }
    };
    diagnostics.extend(advisories(
        bundle.get("ir").unwrap_or(&NULL),
        "TypeScript",
        &structural::generated(&model),
    ));
    Ok(Projection {
        state,
        files,
        diagnostics,
    })
}

fn resource_refusal(stop: ResourceStop) -> Projection {
    let (code, kind, limit) = match stop {
        ResourceStop::Nodes(limit) => ("agent-ix.compiler.LIMIT_MAX_NODES", "maxNodes", limit),
        ResourceStop::CollectionItems(limit) => (
            "agent-ix.compiler.LIMIT_MAX_COLLECTION_ITEMS",
            "maxCollectionItems",
            limit,
        ),
    };
    Projection::refusal(
        State::Unavailable,
        vec![Located {
            pointer: String::new(),
            code,
            severity: Severity::Error,
            message: format!("IR admission stopped at the {kind} limit of {limit}"),
            owner: COMPILER.to_owned(),
            blocking: true,
            locus: None,
        }],
    )
}

#[cfg(test)]
mod tests;
