//! The library entry the `lift` command calls (FR-099): one bundle under
//! one module set to one document and one sidecar.
//!
//! The pipeline is FR-091 load → FR-092/093/094 lower → FR-095 envelope →
//! FR-097 sort, decide, write. The output paths are checked
//! before the bundle is loaded; a refusal writes nothing; a lift with a
//! blocking diagnostic writes the diagnostics sidecar alone and consults no
//! reader, because its document is not a candidate; a document the reader
//! rejects blocks with one `INVALID_IR` per reader diagnostic.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use agent_ix_semantic_ir::ResultState;
use ix_trace_rs::implements;
use serde_json::Value;

use crate::bundle::{parsed_manifest, Bundle, Refusal};
use crate::diagnostics::{is_blocked, sort_diagnostics, Code, Diagnostic, Locus};
use crate::document::assemble;
use crate::envelope::{Envelope, ModuleManifest};
use crate::extract::extract;
use crate::limits::Limits;
use crate::lower::lower_bundle;
use crate::resolve::resolve;
use crate::scalars::check_library;
use crate::validate::validate_with_member_loci;
use crate::write::{check_output, read_manifest, write_lift, Emission, OutputPaths};

/// One lift as the command line names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiftRequest {
    /// Directory containing the specification bundle to lift.
    pub bundle_root: PathBuf,
    /// Every `--module`, in the given order.
    pub module_roots: Vec<PathBuf>,
    /// `--out`.
    pub out: PathBuf,
    /// `--diagnostics`, when given.
    pub diagnostics: Option<PathBuf>,
}

impl LiftRequest {
    /// The document and diagnostics paths, with the default sidecar path applied.
    pub fn paths(&self) -> OutputPaths {
        OutputPaths::new(&self.out, self.diagnostics.as_deref())
    }
}

/// What one lift did.
#[derive(Debug, Clone)]
pub enum LiftOutcome {
    /// The frontend could not set up the lift, load the bundle or its modules,
    /// or prepare or write the output. The CLI exits with status 2 (FR-099).
    Refused(Refusal),
    /// At least one blocking diagnostic. Only the diagnostics sidecar is written (exit `1`).
    Blocked {
        /// Findings written to the sidecar, in FR-096 order.
        diagnostics: Vec<Diagnostic>,
    },
    /// No blocking diagnostic: both files written (exit `0`).
    Written {
        /// Non-blocking findings written to the sidecar, in FR-096 order.
        diagnostics: Vec<Diagnostic>,
        /// The reader's verdict over the written document.
        result_state: ResultState,
        /// The document bytes as written.
        document: Vec<u8>,
    },
}

impl LiftOutcome {
    /// The diagnostics the lift reported, in FR-096 order; a refusal's one
    /// diagnostic.
    pub fn diagnostics(&self) -> Vec<Diagnostic> {
        match self {
            LiftOutcome::Refused(refusal) => vec![(*refusal.diagnostic).clone()],
            LiftOutcome::Blocked { diagnostics } | LiftOutcome::Written { diagnostics, .. } => {
                diagnostics.clone()
            }
        }
    }
}

/// The manifest of every module root as the envelope sees it.
fn manifests(bundle: &Bundle, module_roots: &[&Path]) -> Result<Vec<ModuleManifest>, Refusal> {
    module_roots
        .iter()
        .map(|root| {
            let bytes = read_manifest(root)?;
            let (name, _) = parsed_manifest(root, &bytes)?;
            ModuleManifest::from_bundle(bundle, &name).ok_or_else(|| {
                Refusal::new(Diagnostic::frontend(
                    Code::ModuleRefused,
                    format!(
                        "module root {} declares `name: {name}`, which the engine did not load",
                        root.display()
                    ),
                    None,
                ))
            })
        })
        .collect()
}

/// Lift `request` (FR-097, FR-099).
#[implements("FR-143-AC-14")]
pub fn lift(request: &LiftRequest) -> LiftOutcome {
    let module_roots: Vec<&Path> = request.module_roots.iter().map(PathBuf::as_path).collect();
    let paths = request.paths();
    if let Err(refusal) = check_output(&paths, &request.bundle_root, &module_roots) {
        return LiftOutcome::Refused(refusal);
    }
    let bundle = match Bundle::load(&request.bundle_root, &module_roots) {
        Ok(bundle) => bundle,
        Err(refusal) => return LiftOutcome::Refused(refusal),
    };
    let modules = match manifests(&bundle, &module_roots) {
        Ok(modules) => modules,
        Err(refusal) => return LiftOutcome::Refused(refusal),
    };
    let limits = match Limits::declared() {
        Ok(limits) => limits,
        Err(error) => {
            return LiftOutcome::Refused(Refusal::new(Diagnostic::frontend(
                Code::OutputUnwritable,
                format!("the crate's limits.json does not parse: {error}"),
                None,
            )));
        }
    };
    // SR-169 FND-1494: an unparseable embedded kernel-scalar library is a
    // build defect surfaced here, never an empty map that turns every
    // `Type` cell into `UNRESOLVED_TYPE_TOKEN`.
    if let Err(error) = check_library() {
        return LiftOutcome::Refused(Refusal::new(Diagnostic::frontend(
            Code::OutputUnwritable,
            format!("the crate's embedded kernel-scalars.json does not parse: {error}"),
            None,
        )));
    }
    let extractions = extract(&bundle);
    let resolutions = resolve(&bundle, &extractions);
    let lowered = lower_bundle(&bundle, &extractions, &resolutions, &limits);
    let mut diagnostics = extractions.diagnostics;
    diagnostics.extend(lowered.diagnostics);
    let envelope = Envelope::new(&bundle, &modules);
    let document = match assemble(
        &envelope,
        &lowered.types,
        &lowered.populations,
        &lowered.constructs,
    ) {
        Ok(document) => document,
        Err(error) => {
            return LiftOutcome::Refused(Refusal::new(Diagnostic::frontend(
                Code::OutputUnwritable,
                format!("a construct declaration does not render as JSON: {error}"),
                None,
            )));
        }
    };
    let member_loci = lowered
        .types
        .iter()
        .flat_map(|definition| definition.operations.iter().flatten())
        .filter_map(|op| {
            op.fails
                .as_ref()
                .map(|failure| (op.identity.as_str(), &failure.source_span))
        })
        .chain(lowered.types.iter().filter_map(|definition| {
            definition
                .construct
                .state_field_locus
                .as_ref()
                .map(|locus| (definition.identity.as_str(), locus))
        }))
        .collect();
    emit_with_member_loci(&paths, document, diagnostics, &member_loci)
}

/// The FR-097 tail of a lift over an assembled `document`: sort, decide,
/// write. `diagnostics` are the frontend's own findings so far;
/// when one blocks, the document is not a candidate and only the
/// diagnostics sidecar is written.
pub fn emit(paths: &OutputPaths, document: Value, diagnostics: Vec<Diagnostic>) -> LiftOutcome {
    emit_with_member_loci(paths, document, diagnostics, &BTreeMap::new())
}

fn emit_with_member_loci(
    paths: &OutputPaths,
    document: Value,
    mut diagnostics: Vec<Diagnostic>,
    member_loci: &BTreeMap<&str, &Locus>,
) -> LiftOutcome {
    if is_blocked(&diagnostics) {
        sort_diagnostics(&mut diagnostics);
        return match write_lift(paths, Emission::Blocked, &diagnostics) {
            Ok(()) => LiftOutcome::Blocked { diagnostics },
            Err(refusal) => LiftOutcome::Refused(refusal),
        };
    }
    let valid = match validate_with_member_loci(document, member_loci) {
        Ok(valid) => valid,
        Err(invalid) => {
            diagnostics.extend(invalid);
            sort_diagnostics(&mut diagnostics);
            return match write_lift(paths, Emission::Blocked, &diagnostics) {
                Ok(()) => LiftOutcome::Blocked { diagnostics },
                Err(refusal) => LiftOutcome::Refused(refusal),
            };
        }
    };
    sort_diagnostics(&mut diagnostics);
    let emission = Emission::Document { document: &valid };
    match write_lift(paths, emission, &diagnostics) {
        Ok(()) => LiftOutcome::Written {
            diagnostics,
            result_state: valid.result_state(),
            document: valid.bytes().to_vec(),
        },
        Err(refusal) => LiftOutcome::Refused(refusal),
    }
}
