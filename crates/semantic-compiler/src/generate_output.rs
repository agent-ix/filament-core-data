//! The native generation commands' staged output boundary.

use agent_ix_extraction_frontend::write::{stage_output, StagedOutput};
use agent_ix_semantic_compiler::targets::{Generation, State};
use ix_trace_rs::implements;
use std::fs;
use std::path::{Component, Path, PathBuf};

fn output_path(root: &Path, relative: &Path) -> Result<PathBuf, (u8, String)> {
    let refusal = || {
        (
            1,
            format!("output path escapes its root: {}", relative.display()),
        )
    };
    let mut parent = root.to_owned();
    let file = relative.file_name().ok_or_else(refusal)?;
    for component in relative.components() {
        if !matches!(component, Component::Normal(_)) {
            return Err(refusal());
        }
    }
    if let Some(relative_parent) = relative.parent() {
        for part in relative_parent.components() {
            parent.push(part);
            match fs::symlink_metadata(&parent) {
                Ok(metadata) if metadata.is_dir() => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    fs::create_dir(&parent)
                        .map_err(|error| (1, format!("{}: {error}", parent.display())))?;
                }
                _ => return Err(refusal()),
            }
        }
    }
    Ok(parent.join(file))
}

pub(crate) fn blocked(generation: &Generation) -> bool {
    !matches!(generation.state, State::Success | State::Lossy)
        || generation
            .diagnostics
            .iter()
            .any(|finding| finding.blocking)
}

#[implements("FR-071-AC-5")]
pub(crate) fn write(
    generation: &Generation,
    root: &Path,
    manifest: &str,
    manifest_path: Option<&Path>,
) -> Result<(), (u8, String)> {
    let mut staged = Vec::new();
    if !blocked(generation) && !generation.files.is_empty() {
        fs::create_dir_all(root).map_err(|error| (1, format!("{}: {error}", root.display())))?;
        for file in &generation.files {
            let path = output_path(root, Path::new(&file.path))?;
            staged.push(stage(&path, file.text.as_bytes())?);
        }
    }
    if let Some(path) = manifest_path {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent)
                .map_err(|error| (1, format!("{}: {error}", parent.display())))?;
        }
        staged.push(stage(path, manifest.as_bytes())?);
    }
    for (path, output) in staged {
        output
            .commit()
            .map_err(|error| (1, format!("{}: {error}", path.display())))?;
    }
    Ok(())
}

fn stage(path: &Path, bytes: &[u8]) -> Result<(PathBuf, StagedOutput), (u8, String)> {
    stage_output(path, bytes)
        .map(|output| (path.to_owned(), output))
        .map_err(|error| (1, format!("{}: {error}", path.display())))
}
