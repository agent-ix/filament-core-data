use agent_ix_semantic_compiler::{
    frontend::kernel::{artifact_json, check_inventory, loss_artifact, lower_bundle, Diagnostic},
    read_ir,
    targets::bind_kernel_nullability,
    ImportedExports, IrLimits, MAX_IR_BYTES,
};
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    io::{Read, Write},
    path::{Path, PathBuf},
};

use crate::{read_file, read_wire_flag, value};

pub(crate) struct KernelArgs {
    bundle: PathBuf,
    inventory: PathBuf,
    schema_root: PathBuf,
}

pub(crate) fn parse_args(mut args: impl Iterator<Item = OsString>) -> Result<KernelArgs, String> {
    let mut bundle = None;
    let mut inventory = None;
    let mut schema_root = None;
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--bundle") => bundle = Some(value(&mut args, "--bundle")?.into()),
            Some("--inventory") => inventory = Some(value(&mut args, "--inventory")?.into()),
            Some("--schema-root") => schema_root = Some(value(&mut args, "--schema-root")?.into()),
            _ => {
                return Err(format!(
                    "unknown kernel-ir flag: {}",
                    flag.to_string_lossy()
                ))
            }
        }
    }
    Ok(KernelArgs {
        bundle: bundle.ok_or("kernel-ir requires --bundle")?,
        inventory: inventory.ok_or("kernel-ir requires --inventory")?,
        schema_root: schema_root.ok_or("kernel-ir requires --schema-root")?,
    })
}

fn input_documents(bundle: &Json) -> Result<Vec<&str>, (u8, String)> {
    let invalid = || {
        (
            1,
            "kernel bundle documents must be a bounded list of JSON filenames".to_owned(),
        )
    };
    let documents = bundle
        .get("documents")
        .and_then(Json::as_array)
        .ok_or_else(invalid)?;
    if documents.len() > IrLimits::default().max_collection_items {
        return Err(invalid());
    }
    documents
        .iter()
        .map(|element| {
            let name = element.as_str().ok_or_else(invalid)?;
            let path = Path::new(name);
            if path.file_name().and_then(|name| name.to_str()) != Some(name)
                || path.extension().and_then(|value| value.to_str()) != Some("json")
                || !agent_ix_semantic_ir::diag::is_relative_wire_path(name)
            {
                return Err(invalid());
            }
            Ok(name)
        })
        .collect()
}

fn format_diagnostic(diagnostic: Diagnostic) -> String {
    format!(
        "{} {}: {}",
        diagnostic.code, diagnostic.locus, diagnostic.message
    )
}

pub(crate) fn losses(output: &mut impl Write) -> Result<u8, (u8, String)> {
    let artifact = loss_artifact().map_err(|error| (1, error))?;
    output
        .write_all(artifact.as_bytes())
        .map_err(|error| (1, error.to_string()))?;
    Ok(0)
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct KernelPythonFiles {
    profile_id: String,
    files: BTreeMap<String, String>,
}

#[implements("FR-087-AC-20")]
pub(crate) fn python_nullability(
    path: &Path,
    input: impl Read,
    output: &mut impl Write,
) -> Result<u8, (u8, String)> {
    let bytes = read_file(path).map_err(|error| (2, format!("{}: {error}", path.display())))?;
    let ir = read_ir(&bytes, ImportedExports::Unknown)
        .map_err(|error| (2, format!("{}: {error}", path.display())))?;
    if let Some(finding) = ir.diagnostics().iter().find(|finding| finding.blocking) {
        return Err((1, format!("{}: {}", finding.pointer, finding.message)));
    }
    let mut request = Vec::new();
    input
        .take(MAX_IR_BYTES as u64 + 1)
        .read_to_end(&mut request)
        .map_err(|error| (2, error.to_string()))?;
    if request.len() > MAX_IR_BYTES {
        return Err((
            2,
            "kernel Python file map exceeds the input limit".to_owned(),
        ));
    }
    let mut request: KernelPythonFiles =
        serde_json::from_slice(&request).map_err(|error| (2, error.to_string()))?;
    bind_kernel_nullability(ir.document(), &request.profile_id, &mut request.files)
        .map_err(|error| (1, error))?;
    serde_json::to_writer(output, &request.files).map_err(|error| (1, error.to_string()))?;
    Ok(0)
}

#[implements("FR-081-AC-3", "FR-082-AC-1", "FR-082-AC-26")]
pub(crate) fn run(arguments: &KernelArgs, output: &mut impl Write) -> Result<u8, (u8, String)> {
    let bundle = read_wire_flag(&arguments.bundle, "--bundle")?;
    let inventory = read_wire_flag(&arguments.inventory, "--inventory")?;
    let documents = input_documents(&bundle)?;
    check_inventory(&bundle, &inventory).map_err(|error| (1, format_diagnostic(error)))?;
    let root = arguments.schema_root.canonicalize().map_err(|error| {
        (
            2,
            format!("--schema-root {}: {error}", arguments.schema_root.display()),
        )
    })?;
    let mut staged = Vec::with_capacity(documents.len());
    for name in documents {
        let path = root
            .join(name)
            .canonicalize()
            .map_err(|error| (2, format!("kernel document {name}: {error}")))?;
        if !path.starts_with(&root) {
            return Err((
                2,
                format!("kernel document {name} resolves outside the schema root"),
            ));
        }
        staged.push((name, read_wire_flag(&path, "kernel document")?));
    }
    let documents: Vec<_> = staged
        .iter()
        .map(|(name, schema)| (*name, schema))
        .collect();
    let document = lower_bundle(&documents).map_err(|diagnostics| {
        let text = diagnostics
            .into_iter()
            .map(format_diagnostic)
            .collect::<Vec<_>>()
            .join("\n");
        (1, text)
    })?;
    let text = artifact_json(&document).map_err(|error| (1, error.to_string()))?;
    output
        .write_all(text.as_bytes())
        .map_err(|error| (1, error.to_string()))?;
    Ok(0)
}
