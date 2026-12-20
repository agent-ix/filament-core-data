//! The native TypeScript target and its conformance process.

mod adapter;
mod classify;
mod contracts;
mod identity;
mod identity_header;
mod loss;
mod model;
mod names;
mod normalized;
mod package;
mod runtime;
mod structural;
mod types;
mod validators;

pub use adapter::conformance_answer;

use agent_ix_semantic_ir::diag::Located;
use ix_trace_rs::implements;

use crate::{
    json_schema::advisories,
    targets::{File, State},
    ReadIr, NULL,
};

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

#[cfg(test)]
pub(crate) fn generate(read: &ReadIr) -> Projection {
    generate_with_contracts(read, false)
}

#[implements("FR-068-AC-23", "FR-068-AC-32")]
pub(crate) fn generate_with_contracts(read: &ReadIr, include_contracts: bool) -> Projection {
    let bundle = &read.bundle;
    let mut diagnostics = read.diagnostics().to_vec();
    if diagnostics.iter().any(|diagnostic| diagnostic.blocking) {
        return Projection::refusal(State::Invalid, diagnostics);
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
        return Projection::refusal(State::Unsupported, refused);
    }
    let state = if diagnostics.is_empty() {
        State::Success
    } else {
        State::Lossy
    };
    let losses = loss::declared(bundle);
    if !losses.is_empty() {
        return Projection::refusal(State::Unsupported, losses);
    }
    let model = match model::resolve(bundle) {
        Ok(model) => model,
        Err(error) => return Projection::refusal(State::Unsupported, loss::model(bundle, error)),
    };
    let losses = loss::generated_names(bundle, &model);
    if !losses.is_empty() {
        return Projection::refusal(State::Unsupported, losses);
    }
    let companion = if include_contracts {
        match contracts::render(&model) {
            Ok(projected) => projected,
            Err(message) => {
                return Projection::refusal(
                    State::Unsupported,
                    vec![crate::targets::diagnostic(
                        "/ir/types".to_owned(),
                        "agent-ix.compiler.BACKEND_CONTRACT_VIOLATION",
                        message,
                    )],
                );
            }
        }
    } else {
        Vec::new()
    };
    let mut files = match package::render(&model, !companion.is_empty()) {
        Ok(files) => files,
        Err(error) => {
            return Projection::refusal(State::Unsupported, vec![loss::package(bundle, error)])
        }
    };
    files.extend(companion);
    diagnostics.extend(advisories(
        bundle.get("ir").unwrap_or(&NULL),
        "TypeScript",
        &structural::generated(&model),
    ));
    Projection {
        state,
        files,
        diagnostics,
    }
}

#[cfg(test)]
mod tests;
