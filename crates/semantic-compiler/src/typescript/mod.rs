//! The native TypeScript target's resolved model and renderers.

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
mod types;
mod validators;

use agent_ix_semantic_ir::diag::Located;

use crate::{json_schema::advisories, targets::File, ReadIr};

pub(crate) struct Projection {
    pub(crate) files: Vec<File>,
    pub(crate) diagnostics: Vec<Located>,
}

pub(crate) fn generate(read: &ReadIr) -> Projection {
    let mut diagnostics = read.diagnostics().to_vec();
    if diagnostics.iter().any(|entry| entry.blocking) {
        return Projection {
            files: Vec::new(),
            diagnostics,
        };
    }
    diagnostics.extend(loss::declared(read));
    if diagnostics.iter().any(|entry| entry.blocking) {
        return Projection {
            files: Vec::new(),
            diagnostics,
        };
    }
    let model = match model::resolve(read) {
        Ok(model) => model,
        Err(error) => {
            diagnostics.extend(loss::model(read, error));
            return Projection {
                files: Vec::new(),
                diagnostics,
            };
        }
    };
    diagnostics.extend(loss::generated_names(read, &model));
    if diagnostics.iter().any(|entry| entry.blocking) {
        return Projection {
            files: Vec::new(),
            diagnostics,
        };
    }
    let files = match package::render(&model) {
        Ok(files) => files,
        Err(error) => {
            diagnostics.push(loss::package(read, error));
            return Projection {
                files: Vec::new(),
                diagnostics,
            };
        }
    };
    diagnostics.extend(advisories(read.document(), "TypeScript"));
    Projection { files, diagnostics }
}

#[cfg(test)]
mod tests;
