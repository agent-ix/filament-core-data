//! Typed operation failures in a generated Python package.
//!
//! Python has no checked exceptions, so the Protocol signature of an operation
//! that declares `fails` stays as the generator rendered it. This pass adds, to
//! the construct module, one exception class per failure type and an
//! `OPERATION_FAILURES` table naming the exception each operation raises, and
//! documents the exception on each Protocol method. No type checker verifies
//! any of it.

use std::collections::{BTreeMap, BTreeSet};

use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

use super::naming;

pub(super) const MODULE: &str = "constructs.py";
const ROOT: &str = "__init__.py";
pub(super) const RUNNER_MARKER: &str = "\"\"\"Construct metadata of the generated types";
pub(super) const FUTURE: &str = "from __future__ import annotations";
const TABLE: &str = "OPERATION_FAILURES";

pub(super) const FRESH_MODULE: &str = concat!(
    "\"\"\"Operation failures of the generated types.\n",
    "\n",
    "Rendered from the `fails` member of each operation. Do not edit: regenerate\n",
    "through the backend seam.\"\"\"\n",
    "\n",
    "from __future__ import annotations\n",
);

/// A native failure type, as the annotation the qualified producer renders for
/// it and the import that annotation needs. A native type has no schema
/// document, so the producer's own table of annotations is the only source.
const NATIVES: &[(&str, &str, Option<&str>)] = &[
    ("UUID", "UUID", Some("from uuid import UUID")),
    ("Boolean", "bool", None),
    ("Integer", "int", None),
    ("Decimal", "Decimal", Some("from decimal import Decimal")),
    ("String", "str", None),
    (
        "Timestamp",
        "datetime",
        Some("from datetime import datetime"),
    ),
    ("Date", "date", Some("from datetime import date")),
    (
        "Duration",
        "timedelta",
        Some("from datetime import timedelta"),
    ),
    ("Bytes", "bytes", None),
    ("JsonObject", "Any", Some("from typing import Any")),
];

/// One operation that declares a failure type.
struct Failing {
    owner: String,
    protocol: bool,
    position: usize,
    operation: String,
    failure: String,
}

/// The exception class generated for one failure type.
struct Exception {
    name: String,
    annotation: String,
    import: Option<String>,
}

/// Adds the failure channel of every operation that declares `fails` to the
/// generated files, and leaves them untouched when none does.
#[implements("FR-157-AC-12")]
#[implements("FR-157-AC-13")]
#[implements("FR-157-AC-14")]
#[implements("FR-157-AC-24")]
#[implements("FR-157-AC-25")]
pub(super) fn apply(
    ir: &Json,
    request: &Json,
    files: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let failing = declared(ir, request)?;
    if failing.is_empty() {
        return Ok(());
    }
    let mut exceptions: BTreeMap<&str, Exception> = BTreeMap::new();
    for operation in &failing {
        if !exceptions.contains_key(operation.failure.as_str()) {
            let exception = exception(&operation.failure, request, files)?;
            exceptions.insert(operation.failure.as_str(), exception);
        }
    }
    let mut generated = BTreeSet::from([TABLE.to_owned()]);
    for exception in exceptions.values() {
        if !generated.insert(exception.name.clone()) {
            return Err(format!(
                "two failure types generate the exception {}",
                exception.name
            ));
        }
    }
    let root_names: Vec<String> = files
        .get(ROOT)
        .map(|root| naming::bound_names(root))
        .unwrap_or_default();
    let source = files
        .entry(MODULE.to_owned())
        .or_insert_with(|| FRESH_MODULE.to_owned());
    if !source.starts_with(FRESH_MODULE) && !source.contains(RUNNER_MARKER) {
        return Err(format!(
            "a generated module is named {MODULE}, the module that carries the operation failures; rename the type it is generated from"
        ));
    }
    let bound: BTreeSet<String> = naming::bound_names(source)
        .into_iter()
        .chain(root_names)
        .collect();
    if let Some(name) = generated.iter().find(|name| bound.contains(*name)) {
        return Err(format!(
            "the generated operation failure name {name} is already bound by the package; rename the type that binds it"
        ));
    }
    document_protocols(source, &failing, &exceptions)?;
    add_imports(source, &exceptions)?;
    for exception in exceptions.values() {
        source.push_str(&class(exception));
    }
    source.push_str(&table(&failing, &exceptions));
    export(files, &generated)
}

/// The operations of the document that declare a failure type, with the class
/// their owner is generated as.
fn declared(ir: &Json, request: &Json) -> Result<Vec<Failing>, String> {
    let mut failing = Vec::new();
    for definition in ir.get("types").and_then(Json::as_array).unwrap_or_default() {
        let operations = definition
            .get("operations")
            .and_then(Json::as_array)
            .unwrap_or_default();
        if !operations
            .iter()
            .any(|operation| operation.get("fails").is_some())
        {
            continue;
        }
        let identity = definition
            .get("identity")
            .and_then(Json::as_str)
            .ok_or("a type declares no identity")?;
        let (_, document) = document_of(request, identity)
            .ok_or_else(|| format!("no schema document projects {identity}"))?;
        let title = document
            .get("title")
            .and_then(Json::as_str)
            .ok_or("missing schema title")?;
        let protocol = document
            .get("not")
            .and_then(Json::as_object)
            .is_some_and(<[_]>::is_empty);
        for (position, operation) in operations.iter().enumerate() {
            let Some(failure) = operation
                .get("fails")
                .and_then(|fails| fails.get("typeRef"))
                .and_then(Json::as_str)
            else {
                continue;
            };
            failing.push(Failing {
                owner: naming::class_name(title),
                protocol,
                position,
                operation: operation
                    .get("name")
                    .and_then(Json::as_str)
                    .ok_or("an operation declares no name")?
                    .to_owned(),
                failure: failure.to_owned(),
            });
        }
    }
    Ok(failing)
}

pub(super) fn document_of<'a>(request: &'a Json, identity: &str) -> Option<(&'a str, &'a Json)> {
    request
        .get("documents")
        .and_then(Json::as_object)
        .unwrap_or_default()
        .iter()
        .find(|(_, document)| {
            document
                .get("x-agent-ix-semantic-id")
                .and_then(Json::as_str)
                == Some(identity)
        })
        .map(|(path, document)| (path.as_str(), document))
}

/// The exception generated for a failure type: named for the class the
/// generator derives from the type's title, and importing the model the
/// generator rendered for it, whether a class or a `type` statement.
fn exception(
    identity: &str,
    request: &Json,
    files: &BTreeMap<String, String>,
) -> Result<Exception, String> {
    if let Some(tail) = identity.strip_prefix("ix://filament/native/") {
        let (_, annotation, import) = NATIVES
            .iter()
            .find(|(name, _, _)| *name == tail)
            .ok_or_else(|| {
                format!("the native failure type {identity} has no Python annotation")
            })?;
        return Ok(Exception {
            name: format!("{tail}Failure"),
            annotation: (*annotation).to_owned(),
            import: import.map(str::to_owned),
        });
    }
    let (path, document) = document_of(request, identity)
        .ok_or_else(|| format!("no schema document projects the failure type {identity}"))?;
    let title = document
        .get("title")
        .and_then(Json::as_str)
        .ok_or("missing schema title")?;
    let class = naming::class_name(title);
    let module = naming::module_file(path);
    let source = files
        .get(&module)
        .ok_or_else(|| format!("missing model module {module} for the failure type {identity}"))?;
    let model = naming::model_name(source, &class)
        .ok_or_else(|| format!("missing model for the failure type {identity}"))?;
    let stem = module.trim_end_matches(".py");
    Ok(Exception {
        name: format!("{class}Failure"),
        import: Some(format!("from .{stem} import {model}")),
        annotation: model,
    })
}

/// Names the exception each Protocol method raises, in a docstring after the
/// method's unchanged signature.
fn document_protocols(
    source: &mut String,
    failing: &[Failing],
    exceptions: &BTreeMap<&str, Exception>,
) -> Result<(), String> {
    if !failing.iter().any(|operation| operation.protocol) {
        return Ok(());
    }
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    for operation in failing.iter().filter(|operation| operation.protocol) {
        let header = format!("class {}(Protocol):", operation.owner);
        let start = lines
            .iter()
            .position(|line| *line == header)
            .ok_or_else(|| format!("missing protocol class {}", operation.owner))?;
        let methods: Vec<usize> = lines[start + 1..]
            .iter()
            .take_while(|line| line.is_empty() || line.starts_with(' '))
            .enumerate()
            .filter(|(_, line)| line.starts_with("    def "))
            .map(|(offset, _)| start + 1 + offset)
            .collect();
        let at = *methods.get(operation.position).ok_or_else(|| {
            format!(
                "missing protocol method for {}.{}",
                operation.owner, operation.operation
            )
        })?;
        let signature = lines[at]
            .strip_suffix(": ...")
            .ok_or_else(|| {
                format!(
                    "the protocol method {}.{} is not a stub",
                    operation.owner, operation.operation
                )
            })?
            .to_owned();
        let exception = &exceptions[operation.failure.as_str()];
        lines[at] = format!(
            "{signature}:\n        \"\"\"Raises `{}` carrying a `{}`.\"\"\"\n        ...",
            exception.name, exception.annotation
        );
    }
    let mut documented = lines.join("\n");
    documented.push('\n');
    *source = documented;
    Ok(())
}

fn add_imports(source: &mut String, exceptions: &BTreeMap<&str, Exception>) -> Result<(), String> {
    let needed: BTreeSet<&str> = exceptions
        .values()
        .filter_map(|exception| exception.import.as_deref())
        .filter(|statement| !source.lines().any(|line| line == *statement))
        .collect();
    if needed.is_empty() {
        return Ok(());
    }
    let at = source
        .find(FUTURE)
        .map(|start| start + FUTURE.len())
        .ok_or("missing annotations import")?;
    let statements: Vec<&str> = needed.into_iter().collect();
    source.insert_str(at, &format!("\n\n{}", statements.join("\n")));
    Ok(())
}

fn class(exception: &Exception) -> String {
    format!(
        "\n\nclass {name}(Exception):\n    \"\"\"Raised by an operation that declares `{annotation}` as its failure type.\"\"\"\n\n    def __init__(self, error: {annotation}) -> None:\n        super().__init__(error)\n        self.error = error\n",
        name = exception.name,
        annotation = exception.annotation,
    )
}

fn table(failing: &[Failing], exceptions: &BTreeMap<&str, Exception>) -> String {
    let rows: BTreeMap<String, &str> = failing
        .iter()
        .map(|operation| {
            (
                format!("{}.{}", operation.owner, operation.operation),
                exceptions[operation.failure.as_str()].name.as_str(),
            )
        })
        .collect();
    let mut text = format!(
        "\n\n#: The exception each operation that declares a failure type raises.\n{TABLE}: dict[str, type[Exception]] = {{\n"
    );
    for (key, name) in rows {
        text.push_str(&format!("    {}: {name},\n", string(&key)));
    }
    text.push_str("}\n");
    text
}

/// Re-exports the generated names from the package root, beside the other
/// construct tables.
pub(super) fn export(
    files: &mut BTreeMap<String, String>,
    names: &BTreeSet<String>,
) -> Result<(), String> {
    let Some(root) = files.get_mut(ROOT) else {
        return Ok(());
    };
    let import = "from .constructs import ";
    let mut lines: Vec<String> = root.lines().map(str::to_owned).collect();
    let mut exported: BTreeSet<String> = names.clone();
    match lines.iter().position(|line| line.starts_with(import)) {
        Some(at) => {
            exported.extend(naming::imported_names(&lines[at][import.len()..]));
            lines[at] = format!("{import}{}", join(&exported));
        }
        None => {
            let at = lines
                .iter()
                .rposition(|line| line.starts_with("from "))
                .ok_or("missing package imports")?;
            lines.insert(at + 1, format!("{import}{}", join(&exported)));
        }
    }
    let start = lines
        .iter()
        .position(|line| line == "__all__ = [")
        .ok_or("missing package exports")?;
    let end = start
        + lines[start..]
            .iter()
            .position(|line| line == "]")
            .ok_or("unterminated package exports")?;
    let mut listed: BTreeSet<String> = lines[start + 1..end]
        .iter()
        .filter_map(|line| {
            line.trim()
                .strip_suffix(',')?
                .strip_prefix('"')?
                .strip_suffix('"')
        })
        .map(str::to_owned)
        .collect();
    listed.extend(names.iter().cloned());
    lines.splice(
        start + 1..end,
        listed.iter().map(|name| format!("    \"{name}\",")),
    );
    *root = format!("{}\n", lines.join("\n"));
    Ok(())
}

fn join(names: &BTreeSet<String>) -> String {
    names
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// A Python string literal for `value`.
pub(super) fn string(value: &str) -> String {
    let mut literal = String::from("'");
    for character in value.chars() {
        match character {
            '\\' => literal.push_str("\\\\"),
            '\'' => literal.push_str("\\'"),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
            control if control.is_control() => {
                literal.push_str(&format!("\\x{:02x}", u32::from(control)));
            }
            other => literal.push(other),
        }
    }
    literal.push('\'');
    literal
}
