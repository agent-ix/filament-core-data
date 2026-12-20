//! Shared rendering data for opt-in non-Rust companion artifacts.

use super::File;
use agent_ix_semantic_ir::{
    diag::{locus_for, owner_for, Located},
    json::Json,
};
use checked_contracts::{host, CallableRef, Phase};

/// The canonical, reviewed companion descriptor path.
pub const DESCRIPTOR: &str = "contracts/descriptor.json";

/// Source site for a failure in a checked companion's native mapping.
pub(crate) struct Site<'a> {
    document: &'a Json,
    pointer: String,
}

impl<'a> Site<'a> {
    pub(crate) fn root(document: &'a Json) -> Self {
        Self {
            document,
            pointer: String::new(),
        }
    }

    pub(crate) fn child(&self, suffix: &str) -> Self {
        Self {
            document: self.document,
            pointer: format!("{}{suffix}", self.pointer),
        }
    }

    pub(crate) fn refuse(&self, message: impl Into<String>) -> Box<Located> {
        let mut diagnostic = super::diagnostic(
            format!("/ir{}", self.pointer),
            "agent-ix.compiler.BACKEND_CONTRACT_VIOLATION",
            message.into(),
        );
        diagnostic.locus = locus_for(self.document, &self.pointer);
        if !self.pointer.is_empty() {
            diagnostic.owner = owner_for(self.document, &self.pointer).to_owned();
        }
        Box::new(diagnostic)
    }
}

pub(crate) fn enabled(request: &Json) -> bool {
    request
        .get("backend")
        .and_then(|node| node.get("options"))
        .and_then(|node| node.get(crate::rust_serde::CONTRACTS_OPTION))
        .and_then(Json::as_bool)
        .unwrap_or(false)
}

pub(crate) fn descriptor(document: &Json) -> Result<(host::Descriptor, File, String), String> {
    let descriptor = crate::rust_serde::project::contract_descriptor(document);
    let text = serde_json::to_string_pretty(&descriptor).map_err(|error| error.to_string())?;
    let digest = host::digest(text.as_bytes());
    let file = File {
        path: DESCRIPTOR.to_owned(),
        media_type: "application/json",
        semantic_identities: vec![format!("ix://{}", descriptor.package)],
        text,
    };
    Ok((descriptor, file, digest))
}

pub(crate) fn checks(
    descriptor: &host::Descriptor,
    owner: &host::Owner,
    operation: Option<&host::Operation>,
    phase: Phase,
) -> Result<String, String> {
    let clauses = match (operation, phase) {
        (None, Phase::Invariant) => &owner.invariants,
        (Some(op), Phase::Before) => &op.before,
        (Some(op), Phase::After) => &op.after,
        _ => return Err("invalid generated contract phase".to_owned()),
    };
    let call = operation.map(|op| CallableRef {
        identity: &op.identity,
        name: &op.name,
    });
    serde_json::to_string(&host::checks(descriptor, owner, call, phase, clauses))
        .map_err(|error| error.to_string())
}
