//! Derives optional FSL checks from the Rust projection and admitted IR.

use super::{
    fields, get, list, name_error, native_scalar, text, Artifact, Context, Entry, ProjectionResult,
};
use crate::rust_serde::model::Types;
use crate::rust_serde::{
    literals::{const_item, rust_string, Literal},
    names::{self, NameCase},
    rows::{self, FieldRefusal},
};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::vocabulary::Shape;
use checked_contracts::{host, ValueKind};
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
) -> ProjectionResult<Option<Artifact>> {
    let entries: Vec<_> = emitted
        .iter()
        .filter(|entry| {
            entry.rendering == "record"
                && get(entry.node, "abstract").as_bool() != Some(true)
                && !list(entry.node, "clauses").is_empty()
        })
        .collect();
    if entries.is_empty() {
        return Ok(None);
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
        owner(&mut output, context, entry)?;
    }
    Ok(Some(Artifact {
        path: "contracts/checked.rs".to_owned(),
        text: output,
        identity: format!("ix://{identity}"),
    }))
}

fn kind(types: &Types<'_>, reference: &str) -> Option<ValueKind> {
    let subject = types.subject(reference)?;
    match get(subject.terminal, "scalar")
        .as_str()
        .or_else(|| native_scalar(subject.reference))?
    {
        "boolean" => Some(ValueKind::Boolean),
        "integer" => Some(ValueKind::Integer),
        "string" => Some(ValueKind::Text),
        _ => None,
    }
}

fn member_kind(types: &Types<'_>, member: &Json) -> Option<ValueKind> {
    (text(member, "presence") != "optional"
        && get(member, "nullable").as_bool() != Some(true)
        && get(get(member, "multiplicity"), "upper").as_i64() == Some(1))
    .then(|| kind(types, text(member, "typeRef")))
    .flatten()
}

fn shape(types: &Types<'_>, members: &[&Json]) -> Option<Vec<(String, ValueKind)>> {
    members
        .iter()
        .map(|member| Some((text(member, "name").to_owned(), member_kind(types, member)?)))
        .collect()
}

fn field_kinds(result: Option<Vec<(String, ValueKind)>>) -> String {
    result.map_or_else(
        || "None".to_owned(),
        |result| {
            let kinds = result
                .iter()
                .map(|(name, kind)| {
                    format!(
                        "({}, checked_contracts::ValueKind::{kind:?})",
                        rust_string(name)
                    )
                })
                .collect::<Vec<_>>();
            format!("Some(&[{}])", kinds.join(", "))
        },
    )
}

struct ReceiverShape<'a> {
    key: Option<&'a str>,
    fields: Option<Vec<(String, ValueKind)>>,
}

fn receiver_shape<'a>(types: &Types<'a>, node: &'a Json) -> ReceiverShape<'a> {
    let fields = types.fields(node);
    let declared_keys = list(node, "identityFields");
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
        [field]
            if matches!(
                member_kind(types, field),
                Some(ValueKind::Integer | ValueKind::Text)
            ) =>
        {
            Some(text(field, "name"))
        }
        _ => None,
    };
    let kinds = if !keys.is_empty() && key.is_none() {
        None
    } else {
        shape(types, &fields)
    };
    ReceiverShape { key, fields: kinds }
}

fn parameter_shape(types: &Types<'_>, operation: &Json) -> Option<Vec<(String, ValueKind)>> {
    let frame = get(operation, "frame");
    if !list(frame, "creates").is_empty() || !list(frame, "deletes").is_empty() {
        return None;
    }
    shape(types, &list(operation, "params").iter().collect::<Vec<_>>())
}

fn clause_span(clause: &Json) -> Option<host::Span> {
    let span = get(clause, "sourceSpan");
    span.as_object()?;
    Some(host::Span {
        source: text(span, "sourceIdentity").to_owned(),
        path: text(span, "path").to_owned(),
        start: (
            get(span, "startLine").as_i64().unwrap_or_default(),
            get(span, "startColumn").as_i64().unwrap_or_default(),
        ),
        end: (
            get(span, "endLine").as_i64().unwrap_or_default(),
            get(span, "endColumn").as_i64().unwrap_or_default(),
        ),
    })
}

fn phase_clauses<'a>(
    operation: &'a Json,
    member: &str,
    clauses: &'a [Json],
) -> impl Iterator<Item = &'a Json> {
    list(operation, member)
        .iter()
        .filter_map(Json::as_str)
        .filter_map(move |reference| {
            clauses
                .iter()
                .find(|clause| text(clause, "clauseId") == reference)
        })
}

#[implements("FR-185-AC-1", "FR-186-AC-1")]
pub(crate) fn descriptor(ir: &Json) -> host::Descriptor {
    let types = Types::new(ir);
    let package = get(ir, "package");
    let clause = |clause: &Json| host::Clause {
        identity: text(clause, "identity").to_owned(),
        supported: text(clause, "language") == "filament",
        span: clause_span(clause),
    };
    let owners = list(ir, "types")
        .iter()
        .filter_map(|node| {
            let clauses = list(node, "clauses");
            let record = matches!(
                types.shape(node),
                Some(Shape::Record | Shape::Sequence | Shape::StateMachine)
            ) || types.kind(node) == "record";
            if clauses.is_empty() || !record || get(node, "abstract").as_bool() == Some(true) {
                return None;
            }
            let operations = list(node, "operations");
            let used: BTreeSet<_> = operations
                .iter()
                .flat_map(|op| list(op, "pre").iter().chain(list(op, "post")))
                .filter_map(Json::as_str)
                .collect();
            let shape = receiver_shape(&types, node);
            Some(host::Owner {
                identity: text(node, "identity").to_owned(),
                key: shape.key.map(str::to_owned),
                fields: shape.fields,
                invariants: clauses
                    .iter()
                    .filter(|item| !used.contains(text(item, "clauseId")))
                    .map(clause)
                    .collect(),
                operations: operations
                    .iter()
                    .filter_map(|op| {
                        let before: Vec<_> =
                            phase_clauses(op, "pre", clauses).map(clause).collect();
                        let after: Vec<_> =
                            phase_clauses(op, "post", clauses).map(clause).collect();
                        if before.is_empty() && after.is_empty() {
                            return None;
                        }
                        let returns = get(op, "returns");
                        Some(host::Operation {
                            identity: text(op, "identity").to_owned(),
                            name: text(op, "name").to_owned(),
                            arguments: parameter_shape(&types, op),
                            result: if matches!(returns, Json::Null) {
                                host::ResultShape::Void
                            } else {
                                member_kind(&types, returns).map_or(
                                    host::ResultShape::Unsupported,
                                    host::ResultShape::Scalar,
                                )
                            },
                            before,
                            after,
                        })
                    })
                    .collect(),
            })
        })
        .collect();
    host::Descriptor {
        format: host::FORMAT.to_owned(),
        package: text(package, "identity").to_owned(),
        version: text(package, "version").to_owned(),
        content_id: content_id(ir),
        owners,
    }
}

fn unique_names<'a>(
    mut entries: impl Iterator<Item = (&'a str, &'a str, &'a str)> + Clone,
) -> ProjectionResult<()> {
    let claims = entries.clone().map(|(name, identity, _)| (name, identity));
    if let Some(collision) = names::collisions(claims).first() {
        let pointer = entries
            .find(|(_, identity, _)| *identity == collision.second)
            .map_or("", |(_, _, pointer)| pointer);
        return Err(rust_error!(
            "NAME_COLLISION",
            pointer.to_owned(),
            format!(
                "the generated name {} is claimed by {} and {}",
                collision.identifier, collision.first, collision.second
            )
        ));
    }
    Ok(())
}

#[implements("FR-160-AC-1", "FR-160-AC-2")]
fn owner(output: &mut String, context: &Context<'_>, entry: &Entry<'_>) -> ProjectionResult<()> {
    let operations = list(entry.node, "operations");
    let operations = operations
        .iter()
        .enumerate()
        .filter(|(_, operation)| {
            !list(operation, "pre").is_empty() || !list(operation, "post").is_empty()
        })
        .map(|(index, operation)| {
            let pointer = format!("{}/operations/{index}", entry.pointer());
            let module = names::derive(
                text(operation, "name"),
                text(operation, "identity"),
                NameCase::Snake,
            )
            .map_err(|error| name_error(pointer.clone(), error))?;
            Ok((operation, pointer, module))
        })
        .collect::<ProjectionResult<Vec<_>>>()?;
    unique_names(operations.iter().map(|(operation, pointer, module)| {
        (
            module.as_str(),
            text(operation, "identity"),
            pointer.as_str(),
        )
    }))?;
    let used: BTreeSet<_> = operations
        .iter()
        .flat_map(|(operation, _, _)| list(operation, "pre").iter().chain(list(operation, "post")))
        .filter_map(Json::as_str)
        .collect();
    let shape = receiver_shape(&context.types, entry.node);
    let kinds = field_kinds(shape.fields);
    let key = shape.key.map_or_else(
        || "None".to_owned(),
        |field| format!("Some({})", rust_string(field)),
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
    pub fn invariants(runtime: &Runtime<'_>, receiver: &Receiver<'_, Model>) -> Vec<Decision> {{
        INVARIANTS
            .iter()
            .map(|check| RECEIVER.invariant(runtime, check, receiver))
            .collect()
    }}"
    );
    for (operation, pointer, module) in operations {
        render_operation(
            output, context, entry, operation, &pointer, &module, clauses,
        )?;
    }
    let _ = writeln!(output, "}}");
    Ok(())
}

fn span(clause: &Json) -> String {
    let Some(span) = clause_span(clause) else {
        return "None".to_owned();
    };
    format!(
        "Some(checked_contracts::SourceSpan {{ source: {}, path: {}, start: ({}, {}), end: ({}, {}) }})",
        rust_string(&span.source),
        rust_string(&span.path),
        span.start.0, span.start.1, span.end.0, span.end.1,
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
    pointer: &str,
    module: &str,
    clauses: &[Json],
) -> ProjectionResult<()> {
    let name = text(operation, "name");
    let identity = text(operation, "identity");
    let params = list(operation, "params");
    let arguments = params
        .iter()
        .enumerate()
        .map(|(index, parameter)| {
            let pointer = format!("{pointer}/params/{index}");
            let mapped = fields::operation_parameter(context, entry, parameter, &pointer)?;
            Ok((parameter, pointer, mapped))
        })
        .collect::<ProjectionResult<Vec<_>>>()?;
    unique_names(arguments.iter().map(|(parameter, pointer, (name, _, _))| {
        (name.as_str(), text(parameter, "identity"), pointer.as_str())
    }))?;
    let returns = get(operation, "returns");
    let (result_type, result_kind) = if matches!(returns, Json::Null) {
        ("()".to_owned(), "Some(None)".to_owned())
    } else {
        let kind = member_kind(&context.types, returns).map_or_else(
            || "None".to_owned(),
            |kind| format!("Some(Some(checked_contracts::ValueKind::{kind:?}))"),
        );
        let base = context
            .reference(text(returns, "typeRef"), "", "return type", entry)
            .map_err(|mut failure| {
                failure.pointer = format!("{pointer}/returns/typeRef");
                failure
            })?;
        let upper = get(get(returns, "multiplicity"), "upper").as_i64();
        let nullable = get(returns, "nullable").as_bool() == Some(true);
        let ty = rows::field(&base, upper, nullable, false, None)
            .map_err(|reason| match reason {
                FieldRefusal::UpperZero => rust_error!(
                    "UNSUPPORTED_MULTIPLICITY",
                    format!("{pointer}/returns"),
                    format!("the return of {identity} has upper multiplicity zero")
                ),
                FieldRefusal::MissingRow(key) => rust_error!(
                    "UNSUPPORTED_CONSTRUCT",
                    format!("{pointer}/returns"),
                    format!("the return of {identity} selects the unavailable mapping row {key}")
                ),
            })?
            .rust_type;
        (ty.replace("crate::", "contract_model::"), kind)
    };
    let parameter_kind = field_kinds(parameter_shape(&context.types, operation));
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
    for (param, _, (name, ty, optional)) in arguments {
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
            prior: &Receiver<'_, Model>,
            arguments: &Arguments,
        ) -> Result<Invocation, Failure> {{
            OPERATION.prepare(prior, arguments).map(Invocation)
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
                final_state: Option<&Receiver<'_, Model>>,
                result: Completion<&{result_type}>,
            ) -> Vec<Decision> {{
                AFTER
                    .iter()
                    .map(|check| self.0.after(runtime, check, final_state, result))
                    .collect()
            }}
        }}
    }}",
    );
    Ok(())
}
