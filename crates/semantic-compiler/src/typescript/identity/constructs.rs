use std::collections::BTreeMap;
use std::fmt::Write;

use agent_ix_semantic_ir::json::{to_document_string, Json};
use agent_ix_semantic_ir::vocabulary::{Identity, Member, Presence};
use ix_trace_rs::implements;

use super::{get, list, literal, map, object, string_list, text, value, Model, Table};
use crate::array;
use crate::typescript::identity_header::CONSTRUCT_HEADER;
use crate::typescript::model::Form;

const TYPE_STRING: &str = "Partial<Record<ExportedTypeName, string>>";
const TYPE_STRINGS: &str = "Partial<Record<ExportedTypeName, readonly string[]>>";
const TYPE_TRUE: &str = "Partial<Record<ExportedTypeName, true>>";

#[implements("FR-067-AC-19", "FR-067-AC-20", "FR-157-AC-22")]
pub(super) fn render(output: &mut String, model: &Model<'_>) {
    let populations = array(model.document, "populations");
    let mut tables: BTreeMap<&str, Table> = BTreeMap::new();
    let mut construct_without_identity = false;
    let field_name = |identity| model.field_names.get(identity).copied().unwrap_or(identity);
    for entry in &model.entries {
        let node = entry.authored;
        let declaration = model.declaration(node);
        construct_without_identity |=
            declaration.is_some_and(|kind| kind.identity != Identity::Identified);
        let admits =
            |member| declaration.is_some_and(|kind| kind.presence(member) != Presence::Forbidden);
        let mut set = |table, value| {
            tables
                .entry(table)
                .or_default()
                .insert(entry.name.clone(), value);
        };
        if !array(node, "supertypes").is_empty() {
            set("TYPE_SUPERTYPES", strings(node, "supertypes"));
        }
        if get(node, "abstract").as_bool() == Some(true) {
            set("TYPE_ABSTRACT", "true".to_owned());
        }
        if declaration.is_some_and(|kind| kind.identity == Identity::Value) {
            set("TYPE_EQUALITY", literal("value"));
        }
        if declaration.is_some_and(|kind| kind.immutable) {
            set("TYPE_IMMUTABLE", "true".to_owned());
        }
        if admits(Member::Owner) {
            if let Some(owner) = node.get("owner").and_then(Json::as_str) {
                set("TYPE_OWNER", literal(owner));
            }
        }
        if admits(Member::OccurrenceField) {
            if let Some(occurrence) = node.get("occurrenceField").and_then(Json::as_str) {
                set("TYPE_OCCURRENCE_FIELD", literal(field_name(occurrence)));
            }
        }
        for (member, name) in [
            (Member::Members, "TYPE_MEMBERS"),
            (Member::Persists, "TYPE_PERSISTS"),
        ] {
            if admits(member) {
                set(name, strings(node, member.name()));
            }
        }
        if admits(Member::States) {
            set(
                "TYPE_STATES",
                string_list(
                    array(node, "states")
                        .iter()
                        .map(|state| text(state, "name")),
                ),
            );
        }
        if admits(Member::Transitions) {
            set(
                "TYPE_TRANSITIONS",
                list(array(node, "transitions").iter(), "\t", |transition, at| {
                    project_transition(node, transition, at)
                }),
            );
        }
        if admits(Member::Steps) {
            set(
                "TYPE_STEPS",
                list(array(node, "steps").iter(), "\t", project_step),
            );
        }
        if admits(Member::Vocabulary) {
            set(
                "TYPE_VOCABULARY",
                list(array(node, "vocabulary").iter(), "\t", |term, at| {
                    object(
                        [
                            ("doc", literal(text(term, "doc"))),
                            ("term", literal(text(term, "term"))),
                        ],
                        at,
                    )
                }),
            );
        }
        for field in array(node, "fields") {
            let key = format!("{}.{}", entry.name, text(field, "name"));
            let subsets = array(field, "subsets");
            if !subsets.is_empty() {
                let names = string_list(subsets.iter().filter_map(Json::as_str).map(field_name));
                tables
                    .entry("FIELD_SUBSETS")
                    .or_default()
                    .insert(key.clone(), names);
            }
            if let Some(redefines) = field.get("redefines").and_then(Json::as_str) {
                tables
                    .entry("FIELD_REDEFINES")
                    .or_default()
                    .insert(key, literal(field_name(redefines)));
            }
        }
        for operation in array(node, "operations") {
            if let Some(failure) = operation
                .get("fails")
                .filter(|_| !matches!(entry.form, Form::Interface { .. }))
            {
                tables.entry("TYPE_OPERATION_FAILURES").or_default().insert(
                    format!("{}.{}", entry.name, text(operation, "name")),
                    literal(text(failure, "typeRef")),
                );
            }
            if let Some(contract) = operation_contract(operation) {
                let key = format!("{}.{}", entry.name, text(operation, "name"));
                tables
                    .entry("OPERATION_CONTRACTS")
                    .or_default()
                    .insert(key, contract);
            }
        }
    }
    if tables.is_empty() && !construct_without_identity && populations.is_empty() {
        return;
    }
    output.push_str(CONSTRUCT_HEADER);
    let mut members = vec![
        (
            "TYPE_SUPERTYPES",
            "The supertype identities each type specializes, in declared order.",
            TYPE_STRINGS,
        ),
        (
            "TYPE_ABSTRACT",
            "The types declared abstract: no instance is of the type alone.",
            TYPE_TRUE,
        ),
        (
            "TYPE_OWNER",
            "The owner type identity of each nested entity.",
            TYPE_STRING,
        ),
        (
            "TYPE_MEMBERS",
            "The member type identities of each aggregate root and domain.",
            TYPE_STRINGS,
        ),
        (
            "TYPE_OCCURRENCE_FIELD",
            "The field naming when each event occurred.",
            TYPE_STRING,
        ),
        (
            "TYPE_EQUALITY",
            "The value objects, compared by value with `<Name>Equals`.",
            TYPE_STRING,
        ),
        (
            "TYPE_IMMUTABLE",
            "The events: an event is a record of what occurred and is never changed.",
            TYPE_TRUE,
        ),
        (
            "TYPE_STATES",
            "The state names of each state machine; `<Name>State` is their union.",
            TYPE_STRINGS,
        ),
        (
            "TYPE_TRANSITIONS",
            "The transitions of each state machine.",
            "Partial<Record<ExportedTypeName, readonly TransitionDescriptor[]>>",
        ),
        (
            "TYPE_STEPS",
            "The steps of each process, in declared order.",
            "Partial<Record<ExportedTypeName, readonly StepDescriptor[]>>",
        ),
        (
            "TYPE_PERSISTS",
            "The type identities each repository persists.",
            TYPE_STRINGS,
        ),
        (
            "TYPE_VOCABULARY",
            "The vocabulary of each domain.",
            "Partial<Record<ExportedTypeName, readonly TermDescriptor[]>>",
        ),
        (
            "FIELD_SUBSETS",
            "The field names each field subsets.",
            "Partial<Record<ExportedFieldKey, readonly string[]>>",
        ),
        (
            "FIELD_REDEFINES",
            "The field name each field redefines.",
            "Partial<Record<ExportedFieldKey, string>>",
        ),
        (
            "OPERATION_CONTRACTS",
            "The frame and inline clauses of each `<Type>.<operation>` declaring any.",
            "Record<string, OperationContractDescriptor>",
        ),
    ];
    if tables.contains_key("TYPE_OPERATION_FAILURES") {
        members.push((
            "TYPE_OPERATION_FAILURES",
            "The failure type identity of each `<Type>.<operation>` declaring one.",
            "Record<string, string>",
        ));
    }
    for (name, description, kind) in members {
        map(
            output,
            name,
            description,
            kind,
            tables.remove(name).unwrap_or_default(),
        );
    }
    let populations = list(populations.iter(), "", project_population);
    writeln!(output, "/** The populations the document declares. */\nexport const POPULATIONS = {populations} as const satisfies readonly PopulationDescriptor[];\n").expect("write into String");
}

fn strings(node: &Json, member: &str) -> String {
    string_list(array(node, member).iter().filter_map(Json::as_str))
}

fn project_transition(owner: &Json, node: &Json, indent: &str) -> String {
    let short_name = |member, identity| {
        array(owner, member)
            .iter()
            .find(|entry| text(entry, "identity") == identity)
            .map_or(identity, |entry| text(entry, "name"))
    };
    let mut fields = vec![
        ("emits", strings(node, "emits")),
        ("from", literal(short_name("states", text(node, "from")))),
        ("identity", literal(text(node, "identity"))),
        ("to", literal(short_name("states", text(node, "to")))),
        (
            "trigger",
            literal(short_name("operations", text(node, "trigger"))),
        ),
    ];
    if let Some(guard) = node.get("guard").and_then(Json::as_str) {
        fields.insert(2, ("guard", literal(guard)));
    }
    object(fields, indent)
}

fn project_step(node: &Json, indent: &str) -> String {
    object(
        [
            ("consumes", strings(node, "consumes")),
            ("emits", strings(node, "emits")),
            ("identity", literal(text(node, "identity"))),
            ("name", literal(text(node, "name"))),
            ("stepKind", literal(text(node, "stepKind"))),
        ],
        indent,
    )
}

fn operation_contract(operation: &Json) -> Option<String> {
    let mut members = Vec::new();
    if let Some(frame) = operation
        .get("frame")
        .filter(|frame| frame.as_object().is_some())
    {
        members.push((
            "frame",
            object(
                ["modifies", "creates", "deletes"].map(|key| (key, strings(frame, key))),
                "\t\t",
            ),
        ));
    }
    for key in ["pre", "post"] {
        let mut inline = array(operation, key)
            .iter()
            .filter(|clause| clause.as_object().is_some())
            .peekable();
        if inline.peek().is_some() {
            members.push((
                key,
                list(inline, "\t\t", |clause, indent| {
                    object(
                        [
                            ("language", literal(text(clause, "language"))),
                            ("text", literal(text(clause, "text"))),
                        ],
                        indent,
                    )
                }),
            ));
        }
    }
    (!members.is_empty()).then(|| object(members, "\t"))
}

fn project_population(node: &Json, indent: &str) -> String {
    object(
        [
            ("identity", literal(text(node, "identity"))),
            ("displayName", literal(text(node, "displayName"))),
            ("kind", value(get(node, "kind"), &format!("{indent}\t"))),
            ("members", strings(node, "members")),
            ("extent", to_document_string(get(node, "extent"))),
        ],
        indent,
    )
}
