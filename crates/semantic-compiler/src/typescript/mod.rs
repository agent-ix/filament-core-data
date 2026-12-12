//! The native TypeScript target's resolved model and renderers.

mod adapter;
mod classify;
#[cfg(test)]
mod identity;
#[cfg(test)]
mod identity_header;
#[cfg(test)]
mod loss;
#[cfg(test)]
mod model;
#[cfg(test)]
mod names;
mod normalized;
#[cfg(test)]
mod package;
mod reader;
#[cfg(test)]
mod runtime;
#[cfg(test)]
mod types;
#[cfg(test)]
mod validators;

pub use adapter::conformance_answer;

#[cfg(test)]
use agent_ix_semantic_ir::diag::Located;

#[cfg(test)]
use crate::{json_schema::advisories, targets::File, ReadIr};

#[cfg(test)]
pub(crate) struct Projection {
    pub(crate) files: Vec<File>,
    pub(crate) diagnostics: Vec<Located>,
}

#[cfg(test)]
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
