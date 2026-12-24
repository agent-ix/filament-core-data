//! Prepare one module's native generation input and declaration map.
use agent_ix_semantic_compiler::frontend::module::{schema_documents, Module};
use agent_ix_semantic_compiler::support::{check_semantic_core, typespec};
use ix_trace_rs::implements;
use serde_json::Value;
use std::{collections::BTreeMap, env, fs, path::Path};

#[implements("FR-155-AC-2", "FR-190-AC-9")]
fn emit(source: &Path, core: &Path, namespace: &str) -> Result<BTreeMap<String, Value>, String> {
    check_semantic_core(core).map_err(|e| e.to_string())?;
    let output = typespec("module.mjs")
        .map_err(|e| e.to_string())?
        .arg(source)
        .arg(core)
        .arg(namespace)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "{}: {}",
            source.display(),
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let emitted: BTreeMap<String, Value> =
        serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    Ok(emitted
        .into_iter()
        .map(|(file, schema)| (format!("schemas/{file}"), schema))
        .collect())
}
#[implements("FR-155-AC-1", "FR-155-AC-2", "FR-155-AC-3", "FR-155-AC-10")]
fn main() -> Result<(), String> {
    let mut args = env::args_os().skip(1);
    let root = args.next().ok_or("expected module root")?;
    let root = Path::new(&root);
    if args.next().is_none_or(|flag| flag != "--release-version") {
        return Err("expected --release-version after the module root".into());
    }
    let release = args
        .next()
        .and_then(|version| version.into_string().ok())
        .ok_or("expected a release version")?;
    let manifest = fs::read_to_string(root.join("manifest.yaml")).map_err(|e| e.to_string())?;
    let mut args = args.peekable();
    let from_typespec = args.peek().is_some_and(|flag| flag == "--typespec");
    let docs = if from_typespec {
        args.next();
        let source = args.next().ok_or("expected TypeSpec entrypoint")?;
        let core = args
            .next()
            .ok_or("expected pinned semantic-core entrypoint")?;
        let namespace = args
            .next()
            .and_then(|s| s.into_string().ok())
            .ok_or("expected module namespace")?;
        emit(Path::new(&source), Path::new(&core), &namespace)?
    } else {
        schema_documents(&root.join("schemas"))?
    };
    let mut imports = Vec::new();
    for dep in args {
        imports.extend(schema_documents(Path::new(&dep))?.into_values());
    }
    let lowered = Module {
        manifest: &manifest,
        release: &release,
        documents: &docs,
        imports: &imports,
    }
    .lower()?;
    println!(
        "{}",
        serde_json::to_string(&lowered).map_err(|e| e.to_string())?
    );
    Ok(())
}
