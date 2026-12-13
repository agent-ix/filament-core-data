use std::collections::HashMap;

use agent_ix_semantic_ir::diag::{child, index, locus_for, Located, Severity};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::rules::{Document, Resolved};
use ix_trace_rs::implements;

use super::model::{text, Form, Model, ModelError, OPERATION_RESULT};
use super::package::PackageError;
use super::validators::{format_check, order};
use crate::{array, NULL};

const FORMAT: &str = "agent-ix.typescript-backend.FORMAT_NOT_IMPLEMENTED";
const DURATION_ORDER: &str = "agent-ix.typescript-backend.DURATION_ORDER_NOT_REPRESENTABLE";
const ABSTRACT: &str = "agent-ix.typescript-backend.ABSTRACT_TYPE_HELD";
const COLLISION: &str = "agent-ix.typescript-backend.IDENTIFIER_COLLISION";
const CONTRACT: &str = "agent-ix.compiler.BACKEND_CONTRACT_VIOLATION";
const LOSS: &str = "agent-ix.compiler.UNDECLARED_LOSS";
const COMPILER: &str = "ix://agent-ix/filament-core-data/compiler";

#[implements("FR-068-AC-11", "FR-068-AC-28")]
pub(super) fn declared(bundle: &Json) -> Vec<Located> {
    let Some(document) = Document::read(bundle) else {
        return Vec::new();
    };
    let mut diagnostics = Vec::new();
    for (position, definition) in array(bundle.get("ir").unwrap_or(&NULL), "types")
        .iter()
        .enumerate()
    {
        let at = index("/ir/types", position);
        let owner = text(definition, "identity");
        let mut rule_sites = vec![(at.clone(), definition)];
        rule_sites.extend(
            array(definition, "fields")
                .iter()
                .enumerate()
                .map(|(position, field)| (index(&child(&at, "fields"), position), field)),
        );
        for (pointer, subject) in rule_sites {
            for (position, constraint) in array(subject, "constraints").iter().enumerate() {
                let constraint_at = index(&child(&pointer, "constraints"), position);
                let keyword = text(constraint, "keyword");
                let operand = constraint
                    .get("operands")
                    .and_then(|operands| operands.get("name"))
                    .and_then(Json::as_str)
                    .unwrap_or_default();
                if keyword == "format" && format_check(operand).is_none() {
                    let pointer = child(&child(&constraint_at, "operands"), "name");
                    diagnostics.push(diagnostic(
                        bundle,
                        FORMAT,
                        owner,
                        pointer,
                        "format-constraint",
                        operand,
                    ));
                }
                let applies = constraint
                    .get("appliesTo")
                    .and_then(Json::as_str)
                    .unwrap_or_else(|| text(subject, "identity"));
                let duration = match document.resolve(applies) {
                    Some(Resolved::Native(scalar)) => scalar == "duration",
                    Some(Resolved::Node(node)) => text(node, "scalar") == "duration",
                    None => false,
                };
                if order(keyword).is_some() && duration {
                    let pointer = child(&constraint_at, "keyword");
                    diagnostics.push(diagnostic(
                        bundle,
                        DURATION_ORDER,
                        owner,
                        pointer,
                        "duration-order",
                        keyword,
                    ));
                }
            }
        }
        let mut held = Vec::new();
        for (collection, member) in [("fields", "typeRef"), ("variants", "payloadType")] {
            held.extend(array(definition, collection).iter().enumerate().map(
                |(position, node)| {
                    let pointer = child(&index(&child(&at, collection), position), member);
                    (pointer, text(node, member))
                },
            ));
        }
        if text(definition, "kind") != "reference" {
            held.extend(
                ["target", "items", "values"]
                    .map(|member| (child(&at, member), text(definition, member))),
            );
        }
        for (pointer, identity) in held {
            if document
                .type_of(identity)
                .and_then(|node| node.get("abstract"))
                .and_then(Json::as_bool)
                == Some(true)
            {
                diagnostics.push(diagnostic(
                    bundle,
                    ABSTRACT,
                    owner,
                    pointer,
                    "abstract-type-held",
                    identity,
                ));
            }
        }
    }
    diagnostics
}

#[implements("FR-064-AC-26", "FR-068-AC-28")]
pub(super) fn generated_names(bundle: &Json, model: &Model<'_>) -> Vec<Located> {
    let defined: HashMap<_, _> = model
        .entries
        .iter()
        .map(|entry| (entry.name.as_str(), text(entry.authored, "identity")))
        .collect();
    let mut diagnostics = Vec::new();
    let mut minted: HashMap<String, &str> = HashMap::new();
    for entry in &model.entries {
        let owner = text(entry.authored, "identity");
        let state_name = matches!(
            &entry.form,
            Form::Record {
                states: Some(_),
                ..
            }
        )
        .then(|| format!("{}State", entry.name));
        let equality_name = model
            .equality(entry)
            .map(|_| format!("{}Equals", entry.name));
        let checks = super::structural::exports(model, entry)
            .into_iter()
            .map(|(name, _)| name);
        for name in [state_name, equality_name]
            .into_iter()
            .flatten()
            .chain(checks)
        {
            let clash = defined
                .get(name.as_str())
                .copied()
                .or_else(|| minted.insert(name.clone(), owner));
            if let Some(clash) = clash {
                let detail = format!("{name} is minted by {owner} and by {clash}");
                diagnostics.push(diagnostic(
                    bundle,
                    COLLISION,
                    owner,
                    type_pointer(bundle, owner),
                    "identifier-collision",
                    &detail,
                ));
            }
        }
    }
    diagnostics
}

pub(super) fn model(bundle: &Json, error: ModelError<'_>) -> Vec<Located> {
    match error {
        ModelError::Names(collisions) => collisions
            .into_iter()
            .map(|collision| {
                // The generated type has no document node to point at, so the
                // diagnostic names the document type that clashes with it.
                let owner = collision
                    .owners
                    .iter()
                    .copied()
                    .find(|owner| *owner != OPERATION_RESULT.0)
                    .unwrap_or(collision.owners[0]);
                let detail = format!(
                    "{} is minted by {}",
                    collision.identifier,
                    collision.owners.join(", ")
                );
                diagnostic(
                    bundle,
                    COLLISION,
                    owner,
                    type_pointer(bundle, owner),
                    "identifier-collision",
                    &detail,
                )
            })
            .collect(),
        ModelError::InheritedField { identity, name } => vec![diagnostic(
            bundle,
            COLLISION,
            identity,
            type_pointer(bundle, identity),
            "inherited-field-collision",
            &format!("two effective fields are named {name}; neither redefines the other"),
        )],
        ModelError::Unsupported { identity, kind } => vec![diagnostic(
            bundle,
            LOSS,
            identity,
            type_pointer(bundle, identity),
            "type-kind",
            kind,
        )],
        ModelError::Invalid => vec![diagnostic(
            bundle,
            CONTRACT,
            COMPILER,
            "/ir".to_owned(),
            "admitted document",
            "model construction failed",
        )],
    }
}

pub(super) fn package(bundle: &Json, error: PackageError<'_>) -> Located {
    match error {
        PackageError::Validator(error) => diagnostic(
            bundle,
            LOSS,
            error.identity,
            type_pointer(bundle, error.identity),
            error.feature,
            "validator generation refused",
        ),
        error => diagnostic(
            bundle,
            CONTRACT,
            COMPILER,
            "/ir/package".to_owned(),
            "package",
            &error.to_string(),
        ),
    }
}

fn type_pointer(bundle: &Json, identity: &str) -> String {
    array(bundle.get("ir").unwrap_or(&NULL), "types")
        .iter()
        .position(|node| text(node, "identity") == identity)
        .map_or_else(
            || "/ir/types".to_owned(),
            |position| index("/ir/types", position),
        )
}

fn diagnostic(
    bundle: &Json,
    code: &'static str,
    owner: &str,
    pointer: String,
    feature: &str,
    detail: &str,
) -> Located {
    let message = format!(
        "{pointer}: the TypeScript target cannot represent {feature} on {owner} ({detail})"
    );
    let locus = locus_for(bundle, &pointer);
    Located {
        code,
        owner: owner.to_owned(),
        pointer,
        message,
        blocking: true,
        severity: Severity::Error,
        locus,
    }
}
