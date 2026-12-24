//! C99 types with fixed capacities, and the tables a small runtime reads,
//! checks and writes them by.

mod bounds;
mod checks;
mod codec;
mod extension;
mod json;
mod types;

use crate::enforcement::{subset_pointers, Generated};
use crate::rust_serde;
use crate::targets::{File, State};
use agent_ix_semantic_ir::diag::{locus_for, Located, Severity};
use agent_ix_semantic_ir::json::Json;
use bounds::{Bounds, Finding};
use ix_trace_rs::implements;
use json::{get, list, text};
use std::collections::BTreeSet;
use types::Package;

/// Semantic identity of the C99 backend.
pub const IDENTITY: &str = "ix://agent-ix/filament-core-data/backend/c99";
/// The backend option that carries the capacities.
pub const BOUNDS_OPTION: &str = "c99Bounds";

pub(crate) struct Projection {
    pub(crate) state: State,
    pub(crate) files: Vec<File>,
    pub(crate) diagnostics: Vec<Located>,
}

fn located(ir: &Json, finding: Finding) -> Located {
    let locus = finding
        .pointer
        .strip_prefix("/ir")
        .and_then(|at| locus_for(ir, at));
    Located {
        pointer: finding.pointer,
        code: finding.code,
        severity: Severity::Error,
        message: finding.message,
        owner: IDENTITY.to_owned(),
        blocking: true,
        locus,
    }
}

/// Projects the C99 package, or the diagnostics that refuse it.
#[implements("FR-196-AC-2", "FR-197-AC-3")]
pub(crate) fn generate(request: &Json, ir: &Json) -> Projection {
    let omissions: Vec<_> = list(get(request, "profile"), "allowedOmissions")
        .iter()
        .filter_map(Json::as_str)
        .collect();
    let mut diagnostics = rust_serde::project::project(ir, &omissions).diagnostics;
    let refused = |state, diagnostics| Projection {
        state,
        files: Vec::new(),
        diagnostics,
    };
    if diagnostics.iter().any(|entry| entry.blocking) {
        return refused(State::Unsupported, diagnostics);
    }
    let options = get(get(request, "backend"), "options").get(BOUNDS_OPTION);
    let bounds = match Bounds::read(ir, options) {
        Ok(bounds) => bounds,
        Err(finding) => return refused(State::Invalid, vec![located(ir, finding)]),
    };
    let package = text(get(ir, "package"), "identity");
    let prefix = rust_serde::names::crate_name(package)
        .unwrap_or_default()
        .replace('-', "_");
    let mut model = Package::new(ir, prefix, bounds);
    let omitted: BTreeSet<_> = omissions.into_iter().collect();
    for node in list(ir, "types") {
        let identity = text(node, "identity");
        if !omitted.contains(identity) && model.has_values(node) {
            let _ = model.named(identity);
        }
    }
    let extension = extension::envelope(&mut model, ir);
    let depth = codec::depth(&mut model);
    if !model.bounds.findings.is_empty() {
        let findings = std::mem::take(&mut model.bounds.findings);
        diagnostics.extend(findings.into_iter().map(|finding| located(ir, finding)));
        return refused(State::Unsupported, diagnostics);
    }
    // The advisories of the Rust projection name what generated Rust leaves open.
    diagnostics.retain(|entry| entry.code != "agent-ix.compiler.CONSTRUCT_MEMBER_UNENFORCED");
    let generated = Generated {
        admitted: subset_pointers(ir, &|identity| {
            model
                .exported
                .iter()
                .any(|entry| entry.identity == identity)
        }),
        ..Generated::default()
    };
    diagnostics.extend(crate::json_schema::advisories(ir, "C99", &generated));
    Projection {
        state: State::Success,
        files: codec::files(&model, package, extension, depth),
        diagnostics,
    }
}
