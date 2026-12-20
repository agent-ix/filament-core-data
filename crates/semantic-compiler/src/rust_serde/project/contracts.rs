//! Derives optional FSL checks from the Rust projection and admitted IR.

use super::{fields, get, list, native_scalar, text, Artifact, Context, Entry};
use crate::rust_serde::{
    literals::{const_item, rust_string, Literal},
    names::{self, NameCase},
};
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fmt::Write};

const SCHEMA: &[u8] = b"core-data/rust-contract-projection/1\0";

fn content_id(ir: &Json) -> String {
    fn digest_node(digest: &mut Sha256, node: &Json) {
        match node {
            Json::Object(members) => {
                let mut members: Vec<_> = members.iter().collect();
                members.sort_by(|(left, _), (right, _)| left.cmp(right));
                digest.update(b"{");
                for (key, value) in members {
                    digest.update(rust_string(key).as_bytes());
                    digest_node(digest, value);
                }
                digest.update(b"}");
            }
            Json::Array(items) => {
                digest.update(b"[");
                for item in items {
                    digest_node(digest, item);
                }
                digest.update(b"]");
            }
            Json::Number(lexeme) => {
                digest.update(b"#");
                digest.update(lexeme.as_bytes());
                digest.update(b";");
            }
            Json::Str(value) => digest.update(rust_string(value).as_bytes()),
            Json::Null => digest.update(b"null"),
            Json::Bool(true) => digest.update(b"true"),
            Json::Bool(false) => digest.update(b"false"),
        }
    }

    let mut digest = Sha256::new();
    digest.update(SCHEMA);
    digest_node(&mut digest, ir);
    format!("sha256:{:x}", digest.finalize())
}

#[implements("FR-060-AC-3", "FR-160-AC-1", "FR-160-AC-3", "FR-161-AC-3")]
pub(super) fn artifact(
    ir: &Json,
    context: &Context<'_>,
    emitted: &[&Entry<'_>],
) -> Option<Artifact> {
    let entries: Vec<_> = emitted
        .iter()
        .filter(|entry| {
            entry.rendering == "record"
                && get(entry.node, "abstract").as_bool() != Some(true)
                && !list(entry.node, "clauses").is_empty()
        })
        .collect();
    if entries.is_empty() {
        return None;
    }
    let package = get(ir, "package");
    let identity = text(package, "identity");
    let mut output = String::from(
        "// Generated Core Data contract calls. Include in a separate consumer.\n\
         /// Content ID to be reviewed with a matching checked FSL handoff.\n",
    );
    for (visibility, name, value) in [
        ("pub ", "CONTENT_ID", content_id(ir)),
        ("", "PACKAGE", identity.to_owned()),
        ("", "VERSION", text(package, "version").to_owned()),
    ] {
        let literal = Literal::atom(rust_string(&value));
        for line in const_item(visibility, name, "&str", &literal) {
            let _ = writeln!(output, "{line}");
        }
    }
    for entry in entries {
        owner(&mut output, context, entry);
    }
    Some(Artifact {
        path: "contracts/checked.rs".to_owned(),
        text: output,
        identity: format!("ix://{identity}"),
    })
}

fn kind(context: &Context<'_>, reference: &str) -> Option<&'static str> {
    let subject = context.types.subject(reference)?;
    match get(subject.terminal, "scalar")
        .as_str()
        .or_else(|| native_scalar(subject.reference))?
    {
        "boolean" => Some("Boolean"),
        "integer" => Some("Integer"),
        "string" => Some("Text"),
        _ => None,
    }
}

fn member_kind(context: &Context<'_>, member: &Json) -> Option<&'static str> {
    (text(member, "presence") != "optional"
        && get(member, "nullable").as_bool() != Some(true)
        && get(get(member, "multiplicity"), "upper").as_i64() == Some(1))
    .then(|| kind(context, text(member, "typeRef")))
    .flatten()
}

fn field_kinds(context: &Context<'_>, members: &[&Json]) -> String {
    let result: Option<Vec<_>> = members
        .iter()
        .map(|member| {
            Some(format!(
                "({}, checked_contracts::ValueKind::{})",
                rust_string(text(member, "name")),
                member_kind(context, member)?
            ))
        })
        .collect();
    result.map_or_else(
        || "None".to_owned(),
        |result| format!("Some(&[{}])", result.join(", ")),
    )
}

fn owner(output: &mut String, context: &Context<'_>, entry: &Entry<'_>) {
    let operations = list(entry.node, "operations");
    let used: BTreeSet<_> = operations
        .iter()
        .flat_map(|operation| list(operation, "pre").iter().chain(list(operation, "post")))
        .filter_map(Json::as_str)
        .collect();
    let fields = context.types.fields(entry.node);
    let declared_keys = list(entry.node, "identityFields");
    let keys: Vec<_> = fields
        .iter()
        .filter(|field| {
            if !declared_keys.is_empty() {
                return declared_keys
                    .iter()
                    .any(|key| key.as_str() == Some(text(field, "identity")));
            }
            list(field, "extensions").iter().any(|extension| {
                text(extension, "identity") == "ix://agent-ix/semantic-core/ext/identity"
                    && get(get(extension, "payload"), "identity").as_bool() == Some(true)
            })
        })
        .collect();
    let key = match keys.as_slice() {
        [field] if matches!(member_kind(context, field), Some("Integer" | "Text")) => Some(*field),
        _ => None,
    };
    let kinds = if !keys.is_empty() && key.is_none() {
        "None".to_owned()
    } else {
        field_kinds(context, &fields)
    };
    let key = key.map_or_else(
        || "None".to_owned(),
        |field| format!("Some({})", rust_string(text(field, "name"))),
    );
    let _ = writeln!(
        output,
        "
/// Checked contracts for {name}.
// Preserve the generated descriptor layout, including unbounded identities.
#[rustfmt::skip]
pub mod {module} {{
    use super::{{CONTENT_ID, PACKAGE, VERSION}};
    use checked_contracts::{{Check, Decision, Phase, Receiver, ReceiverModel, Runtime}};
    type Model = contract_model::{name};
    const RECEIVER: ReceiverModel = ReceiverModel {{
        owner: {owner},
        key: {key},
        fields: {kinds},
    }};",
        name = entry.name,
        module = entry.module,
        owner = rust_string(entry.identity),
    );
    let clauses = list(entry.node, "clauses");
    let invariants = clauses
        .iter()
        .filter(|clause| !used.contains(text(clause, "clauseId")));
    let _ = writeln!(output, "    /// Invariant checks declared on this receiver.\n    pub static INVARIANTS: &[Check] = &[");
    for clause in invariants {
        check(output, entry, clause, "Invariant", "None", "        ");
    }
    let _ = writeln!(
        output,
        "    ];

    /// Evaluate this receiver's current-state invariants.
    pub fn invariants(runtime: &Runtime<'_>, population: &str, value: &Model) -> Vec<Decision> {{
        INVARIANTS
            .iter()
            .map(|check| RECEIVER.invariant(runtime, check, Receiver {{ population, value }}))
            .collect()
    }}"
    );
    for operation in operations {
        if !list(operation, "pre").is_empty() || !list(operation, "post").is_empty() {
            render_operation(output, context, entry, operation, clauses);
        }
    }
    let _ = writeln!(output, "}}");
}

fn span(clause: &Json) -> String {
    let span = get(clause, "sourceSpan");
    if span.as_object().is_none() {
        return "None".to_owned();
    }
    format!(
        "Some(checked_contracts::SourceSpan {{ source: {}, path: {}, start: ({}, {}), end: ({}, {}) }})",
        rust_string(text(span, "sourceIdentity")),
        rust_string(text(span, "path")),
        get(span, "startLine").as_i64().unwrap_or_default(),
        get(span, "startColumn").as_i64().unwrap_or_default(),
        get(span, "endLine").as_i64().unwrap_or_default(),
        get(span, "endColumn").as_i64().unwrap_or_default(),
    )
}

fn check(
    output: &mut String,
    owner: &Entry<'_>,
    clause: &Json,
    phase: &str,
    callable: &str,
    indent: &str,
) {
    let _ = writeln!(
        output,
        "{indent}Check {{
{indent}    package: PACKAGE,
{indent}    version: VERSION,
{indent}    content_id: CONTENT_ID,
{indent}    owner: {},
{indent}    clause: {},
{indent}    span: {},
{indent}    phase: Phase::{phase},
{indent}    callable: {callable},
{indent}    supported: {},
{indent}}},",
        rust_string(owner.identity),
        rust_string(text(clause, "identity")),
        span(clause),
        text(clause, "language") == "filament",
    );
}

#[implements("FR-160-AC-2", "FR-162-AC-2", "FR-163-AC-1")]
fn render_operation(
    output: &mut String,
    context: &Context<'_>,
    entry: &Entry<'_>,
    operation: &Json,
    clauses: &[Json],
) {
    let name = text(operation, "name");
    let identity = text(operation, "identity");
    let Ok(module) = names::derive(name, identity, NameCase::Snake) else {
        return;
    };
    let params = list(operation, "params");
    let params_refs: Vec<_> = params.iter().collect();
    let returns = get(operation, "returns");
    let (result_type, result_kind) = if matches!(returns, Json::Null) {
        ("()".to_owned(), "Some(None)".to_owned())
    } else {
        let kind = member_kind(context, returns).map_or_else(
            || "None".to_owned(),
            |kind| format!("Some(Some(checked_contracts::ValueKind::{kind}))"),
        );
        let base = context
            .reference(text(returns, "typeRef"), "", "return type", entry)
            .unwrap_or_else(|_| "()".to_owned());
        let upper = get(get(returns, "multiplicity"), "upper").as_i64();
        let nullable = get(returns, "nullable").as_bool() == Some(true);
        let ty = super::super::rows::field(&base, upper, nullable, false, None)
            .map_or(base, |mapping| mapping.rust_type);
        (ty.replace("crate::", "contract_model::"), kind)
    };
    let frame = get(operation, "frame");
    let parameter_kind = if list(frame, "creates").is_empty() && list(frame, "deletes").is_empty() {
        field_kinds(context, &params_refs)
    } else {
        "None".to_owned()
    };
    let _ = writeln!(
        output,
        "
    /// Checked boundaries for {name}.
    pub mod {module} {{
        use super::{{CONTENT_ID, PACKAGE, VERSION, Model, RECEIVER}};
        use checked_contracts::{{Callable, Check, Completion, Decision, Failure, Operation, Phase, Receiver, Runtime}};
        const CALLABLE: Callable = Callable {{
            identity: {},
            name: {},
        }};
        static OPERATION: Operation = Operation {{
            receiver: RECEIVER,
            callable: CALLABLE,
            parameters: {parameter_kind},
            result: {result_kind},
        }};

        /// Native arguments captured before the operation.
        #[derive(serde::Serialize)]
        pub struct Arguments {{",
        rust_string(identity),
        rust_string(name),
    );
    for (index, param) in params.iter().enumerate() {
        if let Ok((name, ty, optional)) = fields::operation_parameter(context, entry, param, index)
        {
            let param_name = rust_string(text(param, "name"));
            let omit = if optional {
                ", skip_serializing_if = \"Option::is_none\""
            } else {
                ""
            };
            let _ = writeln!(
                output,
                "            /// Native argument.
            #[serde(rename = {param_name}{omit})]
            pub {name}: {},",
                ty.replace("crate::", "contract_model::")
            );
        }
    }
    let _ = writeln!(output, "        }}");
    for (member, upper, phase) in [("pre", "BEFORE", "Before"), ("post", "AFTER", "After")] {
        let _ = writeln!(
            output,
            "\n        /// Checks for this boundary.\n        pub static {upper}: &[Check] = &["
        );
        for clause in list(operation, member).iter().filter_map(Json::as_str) {
            if let Some(clause) = clauses
                .iter()
                .find(|candidate| text(candidate, "clauseId") == clause)
            {
                check(
                    output,
                    entry,
                    clause,
                    phase,
                    "Some(CALLABLE)",
                    "            ",
                );
            }
        }
        let _ = writeln!(output, "        ];");
    }
    let _ = writeln!(
        output,
        "
        /// Prior state and arguments for this operation.
        #[derive(Debug)]
        pub struct Invocation(checked_contracts::Capture);

        /// Capture the native receiver and arguments before executing the operation.
        pub fn prepare(
            population: &str,
            value: &Model,
            arguments: &Arguments,
        ) -> Result<Invocation, Failure> {{
            OPERATION
                .prepare(Receiver {{ population, value }}, arguments)
                .map(Invocation)
        }}

        impl Invocation {{
            /// Run the preconditions using the captured prior inputs.
            pub fn before(&self, runtime: &Runtime<'_>) -> Vec<Decision> {{
                BEFORE.iter().map(|check| self.0.before(runtime, check)).collect()
            }}

            /// Run the postconditions after the application reports completion.
            pub fn after(
                &self,
                runtime: &Runtime<'_>,
                final_state: Option<(&str, &Model)>,
                result: Completion<&{result_type}>,
            ) -> Vec<Decision> {{
                AFTER
                    .iter()
                    .map(|check| {{
                        let receiver =
                            final_state.map(|(population, value)| Receiver {{ population, value }});
                        self.0.after(runtime, check, receiver, result)
                    }})
                    .collect()
            }}
        }}
    }}",
    );
}
