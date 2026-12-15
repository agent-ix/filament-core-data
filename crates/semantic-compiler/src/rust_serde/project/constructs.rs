//! Declared construct members, identity metadata and non-record source forms.

use super::{get, list, name_error, text, Context, Entry, ProjectionResult};
use crate::rust_serde::envelope::{doc_comments, escape_doc};
use crate::rust_serde::literals::{const_item, rust_string, width, Literal};
use crate::rust_serde::model::Types;
use crate::rust_serde::names::{derive, serde_rename, NameCase};
use crate::rust_serde::rows;
use agent_ix_semantic_ir::diag::Located;
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::vocabulary::{Member, Presence};
use ix_trace_rs::implements;

const PRELUDE: &str = include_str!("../templates/construct-identity.rs.txt");

fn atom(value: &str) -> Literal {
    Literal::atom(rust_string(value))
}

fn named(node: &Json, name: &str) -> Literal {
    atom(text(node, name))
}

fn list_of<'a>(values: impl IntoIterator<Item = &'a str>) -> Literal {
    Literal::Slice(values.into_iter().map(atom).collect())
}

fn strings(node: &Json, key: &str) -> Literal {
    list_of(list(node, key).iter().filter_map(Json::as_str))
}

fn structure(name: &str, items: Vec<(&'static str, Literal)>) -> Literal {
    Literal::Struct(format!("crate::identity::{name}"), items)
}

fn admitted<'a>(types: &Types<'a>, node: &'a Json, member: Member) -> bool {
    types
        .declaration(node)
        .is_some_and(|declaration| declaration.presence(member) != Presence::Forbidden)
}

pub(super) fn state_type_name<'a>(types: &Types<'a>, entry: &Entry<'a>) -> Option<String> {
    admitted(types, entry.node, Member::States).then(|| format!("{}State", entry.name))
}

fn field_name<'a>(types: &Types<'a>, node: &'a Json, identity: &'a str) -> &'a str {
    std::iter::once(node)
        .chain(types.ancestors(node))
        .flat_map(|node| list(node, "fields"))
        .find(|field| text(field, "identity") == identity)
        .map_or(identity, |field| text(field, "name"))
}

fn resolve_member<'a>(node: &'a Json, list_key: &str, identity: &'a str) -> &'a str {
    list(node, list_key)
        .iter()
        .find(|one| text(one, "identity") == identity)
        .map_or(identity, |one| text(one, "name"))
}

fn transition(node: &Json, transition: &Json) -> Literal {
    structure(
        "TransitionMeta",
        vec![
            ("identity", named(transition, "identity")),
            (
                "from",
                atom(resolve_member(node, "states", text(transition, "from"))),
            ),
            (
                "to",
                atom(resolve_member(node, "states", text(transition, "to"))),
            ),
            (
                "trigger",
                atom(resolve_member(
                    node,
                    "operations",
                    text(transition, "trigger"),
                )),
            ),
            (
                "guard",
                Literal::option(get(transition, "guard").as_str().map(atom)),
            ),
            ("emits", strings(transition, "emits")),
        ],
    )
}

fn step(node: &Json) -> Literal {
    structure(
        "StepMeta",
        vec![
            ("identity", named(node, "identity")),
            ("name", named(node, "name")),
            ("step_kind", named(node, "stepKind")),
            ("consumes", strings(node, "consumes")),
            ("emits", strings(node, "emits")),
        ],
    )
}

fn term(node: &Json) -> Literal {
    structure(
        "TermMeta",
        vec![("term", named(node, "term")), ("doc", named(node, "doc"))],
    )
}

fn inline(operation: &Json, key: &str) -> Literal {
    Literal::Slice(
        list(operation, key)
            .iter()
            .filter(|node| node.as_object().is_some())
            .map(|node| {
                structure(
                    "InlineClauseMeta",
                    vec![
                        ("language", named(node, "language")),
                        ("text", named(node, "text")),
                    ],
                )
            })
            .collect(),
    )
}

fn operation_contract(operation: &Json) -> Option<Literal> {
    let frame = get(operation, "frame");
    let has_frame = frame.as_object().is_some();
    let has_clauses = ["pre", "post"].iter().any(|part| {
        list(operation, part)
            .iter()
            .any(|item| item.as_object().is_some())
    });
    if !has_frame && !has_clauses {
        return None;
    }
    let frame = has_frame.then(|| {
        structure(
            "FrameMeta",
            vec![
                ("modifies", strings(frame, "modifies")),
                ("creates", strings(frame, "creates")),
                ("deletes", strings(frame, "deletes")),
            ],
        )
    });
    Some(structure(
        "OperationContractMeta",
        vec![
            ("operation", named(operation, "name")),
            ("frame", Literal::option(frame)),
            ("pre", inline(operation, "pre")),
            ("post", inline(operation, "post")),
        ],
    ))
}

fn field_links(types: &Types<'_>, node: &Json, key: &str) -> Vec<Literal> {
    list(node, "fields")
        .iter()
        .filter_map(|field| {
            let link = get(field, key);
            let targets: Vec<_> = match link {
                Json::Str(target) => vec![target.as_str()],
                Json::Array(targets) => targets.iter().filter_map(Json::as_str).collect(),
                _ => Vec::new(),
            };
            if targets.is_empty() {
                return None;
            }
            Some(structure(
                "FieldLinkMeta",
                vec![
                    ("field", named(field, "name")),
                    (
                        "targets",
                        list_of(
                            targets
                                .into_iter()
                                .map(|target| field_name(types, node, target)),
                        ),
                    ),
                ],
            ))
        })
        .collect()
}

#[implements("FR-054-AC-17", "FR-142-AC-20", "FR-157-AC-21")]
pub(super) fn items<'a>(types: &Types<'a>, entry: &Entry<'a>) -> Vec<String> {
    let node = entry.node;
    let name = format!("\x60{}\x60", entry.name);
    let mut output = Vec::new();
    let mut item = |doc: String, name: &str, ty: &str, value: Literal| {
        output.push(format!("/// {doc}"));
        output.extend(const_item("pub ", name, ty, &value));
        output.push(String::new());
    };
    if !list(node, "supertypes").is_empty() {
        item(
            format!("The semantic identities of the direct supertypes of {name}."),
            "SUPERTYPES",
            "&[&str]",
            strings(node, "supertypes"),
        );
    }
    if get(node, "abstract").as_bool() == Some(true) {
        item(
            format!("Whether {name} is abstract: every instance is an instance of a subtype."),
            "ABSTRACT",
            "bool",
            Literal::atom("true"),
        );
    }
    if let Some(owner) = get(node, "owner")
        .as_str()
        .filter(|_| admitted(types, node, Member::Owner))
    {
        item(
            format!("The semantic identity of the type that owns {name}."),
            "OWNER",
            "&str",
            atom(owner),
        );
    }
    if admitted(types, node, Member::Members) {
        item(
            format!("The semantic identities of the members of {name}."),
            "MEMBERS",
            "&[&str]",
            strings(node, "members"),
        );
    }
    for (key, constant, value) in crate::targets::structural_members(node) {
        let (value, encoding) = match value.as_str() {
            Some(value) => (atom(value), ""),
            None => (
                atom(&agent_ix_semantic_ir::json::to_document_string(value)),
                " as JSON",
            ),
        };
        item(
            format!("The declared `{key}` of {name}{encoding}."),
            constant,
            "&str",
            value,
        );
    }
    if let Some(reference) = get(node, "occurrenceField")
        .as_str()
        .filter(|_| admitted(types, node, Member::OccurrenceField))
    {
        item(
            format!("The member of {name} that records when the occurrence happened."),
            "OCCURRENCE_FIELD",
            "&str",
            atom(field_name(types, node, reference)),
        );
    }
    if admitted(types, node, Member::Transitions) {
        let values = list(node, "transitions")
            .iter()
            .map(|value| transition(node, value))
            .collect();
        item(
            format!("The transitions of {name}, in the order the contract declares them."),
            "TRANSITIONS",
            "&[crate::identity::TransitionMeta]",
            Literal::Slice(values),
        );
    }
    if admitted(types, node, Member::Steps) {
        item(
            format!("The steps of {name}, in the order the contract declares them."),
            "STEPS",
            "&[crate::identity::StepMeta]",
            Literal::Slice(list(node, "steps").iter().map(step).collect()),
        );
    }
    if admitted(types, node, Member::Persists) {
        item(
            format!("The semantic identities of the types {name} persists."),
            "PERSISTS",
            "&[&str]",
            strings(node, "persists"),
        );
    }
    if admitted(types, node, Member::Vocabulary) {
        item(
            format!("The vocabulary of {name}, in the order the contract declares it."),
            "VOCABULARY",
            "&[crate::identity::TermMeta]",
            Literal::Slice(list(node, "vocabulary").iter().map(term).collect()),
        );
    }
    let subsets = field_links(types, node, "subsets");
    if !subsets.is_empty() {
        item(
            format!("The members of {name} whose values are a subset of other members' values."),
            "FIELD_SUBSETS",
            "&[crate::identity::FieldLinkMeta]",
            Literal::Slice(subsets),
        );
    }
    let redefinitions = field_links(types, node, "redefines");
    if !redefinitions.is_empty() {
        item(
            format!("The members of {name} that redefine an inherited member."),
            "FIELD_REDEFINES",
            "&[crate::identity::FieldLinkMeta]",
            Literal::Slice(redefinitions),
        );
    }
    let contracts: Vec<_> = list(node, "operations")
        .iter()
        .filter_map(operation_contract)
        .collect();
    if !contracts.is_empty() {
        item(
            format!("The frame and inline Filament clauses of the operations of {name}."),
            "OPERATION_CONTRACTS",
            "&[crate::identity::OperationContractMeta]",
            Literal::Slice(contracts),
        );
    }
    let failures: Vec<_> = list(node, "operations")
        .iter()
        .filter_map(|operation| {
            let failure = get(get(operation, "fails"), "typeRef").as_str()?;
            Some(Literal::Tuple(vec![
                named(operation, "name"),
                atom(failure),
            ]))
        })
        .collect();
    if entry.rendering != "interface" && !failures.is_empty() {
        item(
            format!("The failure type identity of each operation of {name} that declares one."),
            "OPERATION_FAILURES",
            "&[(&str, &str)]",
            Literal::Slice(failures),
        );
    }
    if entry.rendering == "record" && crate::targets::structural_members(node).next().is_some() {
        output.push(format!("impl {} {{", entry.name));
        for (key, constant, _) in crate::targets::structural_members(node)
            .chain(node.get("owner").map(|owner| ("owner", "OWNER", owner)))
        {
            output.push(format!("    /// The declared `{key}` of {name}."));
            output.push(format!(
                "    pub const {constant}: &'static str = {constant};"
            ));
        }
        output.push("}".into());
        output.push(String::new());
    }
    output
}

/// The items and associated functions the states and transitions of a type
/// render as.
pub(super) struct StateItems {
    /// The state, trigger and guard enumerations.
    pub items: Vec<String>,
    /// The `transitions_from` and `check_transition` functions, indented for
    /// the record's `impl` block; empty where the type has no transition check.
    pub methods: Vec<String>,
    pub mutation: Option<crate::rust_serde::source::StateMutation>,
}

fn variant_error(entry: &Entry<'_>, error: crate::rust_serde::names::NameRefusal) -> Box<Located> {
    name_error(format!("{}/states", entry.pointer()), error)
}

fn enumeration_lines(
    entry: &Entry<'_>,
    name: &str,
    docs: &str,
    variants: &[(String, &str, Option<String>)],
    derives: &str,
) -> ProjectionResult<Vec<String>> {
    let collisions = crate::rust_serde::names::collisions(
        variants
            .iter()
            .map(|(variant, wire, _)| (variant.as_str(), *wire)),
    );
    if let Some(collision) = collisions.first() {
        return Err(rust_error!(
            "NAME_COLLISION",
            entry.pointer(),
            format!(
                "the variant name {} of {name} is claimed by {} and {}",
                collision.identifier, collision.first, collision.second
            )
        ));
    }
    let mut lines = vec![
        docs.to_owned(),
        derives.to_owned(),
        format!("pub enum {name} {{"),
    ];
    for (variant, wire, identity) in variants {
        lines.push(format!("    /// {}", escape_doc(wire)));
        if let Some(identity) = identity {
            lines.push("    ///".to_owned());
            lines.push(format!(
                "    /// Semantic identity: {}.",
                escape_doc(identity)
            ));
        }
        if let Some(rename) = serde_rename(variant, wire) {
            lines.push(format!("    #[serde(rename = {})]", rust_string(rename)));
        }
        lines.push(format!("    {variant},"));
    }
    lines.push("}".to_owned());
    lines.push(String::new());
    Ok(lines)
}

#[implements(
    "FR-156-AC-5",
    "FR-156-AC-7",
    "FR-156-AC-8",
    "FR-156-AC-10",
    "FR-156-AC-11",
    "FR-156-AC-12",
    "FR-156-AC-13",
    "FR-156-AC-14",
    "FR-156-AC-15",
    "FR-156-AC-16",
    "FR-156-AC-48"
)]
pub(super) fn states<'a>(context: &Context<'a>, entry: &Entry<'a>) -> ProjectionResult<StateItems> {
    let types = &context.types;
    let bound = crate::enforcement::state_field(types, entry.node);
    let name = if let Some(field) = bound {
        let edge = format!("{}#typeRef", text(field, "identity"));
        Some(context.reference(text(field, "typeRef"), &edge, "stateField", entry)?)
    } else {
        state_type_name(types, entry)
    };
    let Some(name) = name else {
        return Ok(StateItems {
            items: Vec::new(),
            methods: Vec::new(),
            mutation: None,
        });
    };
    let record = &entry.name;
    let mut variants = Vec::new();
    for state in crate::enforcement::effective_states(types, entry.node) {
        let wire = text(state, "name");
        let identity = text(state, "identity");
        let variant = derive(wire, identity, NameCase::Pascal)
            .map_err(|error| variant_error(entry, error))?;
        variants.push((variant, wire, Some(identity.to_owned())));
    }
    let mut items = if bound.is_some() {
        Vec::new()
    } else {
        enumeration_lines(
            entry,
            &name,
            &format!(
                "/// The states of \x60{record}\x60, in the order the contract declares them."
            ),
            &variants,
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]",
        )?
    };
    let Some(machine) = crate::enforcement::machine(types, entry.node) else {
        return Ok(StateItems {
            items,
            methods: Vec::new(),
            mutation: None,
        });
    };
    let state_variant = |state: &Json| {
        variants
            .iter()
            .find(|(_, _, identity)| identity.as_deref() == Some(text(state, "identity")))
            .map_or_else(String::new, |(variant, _, _)| variant.clone())
    };
    let trigger = format!("{record}Trigger");
    let mut triggers = Vec::new();
    for wire in &machine.triggers {
        let variant =
            derive(wire, wire, NameCase::Pascal).map_err(|error| variant_error(entry, error))?;
        triggers.push((variant, *wire, None));
    }
    items.extend(enumeration_lines(
        entry,
        &trigger,
        &format!("/// The operations that trigger a transition of \x60{record}\x60."),
        &triggers,
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]",
    )?);
    let guarded = !machine.guards.is_empty();
    let guard = format!("{record}Guard");
    let state_parameter = if bound.is_some() {
        format!("&{name}")
    } else {
        name.clone()
    };
    let wires: Vec<String> = machine
        .guards
        .iter()
        .map(|key| {
            if key.shared_clause_id {
                format!("{}.{}", text(key.declaring, "displayName"), key.clause_id)
            } else {
                key.clause_id.to_owned()
            }
        })
        .collect();
    let mut guard_variants = Vec::new();
    for (key, wire) in machine.guards.iter().zip(&wires) {
        let source = if key.shared_clause_id {
            format!("{} {}", text(key.declaring, "displayName"), key.clause_id)
        } else {
            key.clause_id.to_owned()
        };
        let variant = derive(&source, text(key.declaring, "identity"), NameCase::Pascal)
            .map_err(|error| variant_error(entry, error))?;
        guard_variants.push((variant, wire.as_str(), None));
    }
    if guarded {
        let docs = format!("/// The guards of the transitions of \x60{record}\x60, keyed by declaring type and clause.");
        items.extend(enumeration_lines(
            entry,
            &guard,
            &docs,
            &guard_variants,
            "#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]",
        )?);
    }
    let mut methods = Vec::new();
    let mut pairs: Vec<(usize, &str)> = Vec::new();
    for step in &machine.moves {
        let key = (
            machine
                .states
                .iter()
                .position(|state| std::ptr::eq(*state, step.from))
                .unwrap_or_default(),
            step.trigger,
        );
        if !pairs.contains(&key) {
            pairs.push(key);
        }
    }
    let target = if guarded {
        format!("({name}, Option<{guard}>)")
    } else {
        name.clone()
    };
    methods
        .push("    /// The declared targets of a state on a trigger, in the order the".to_owned());
    methods.push("    /// contract declares them.".to_owned());
    methods.extend(crate::rust_serde::literals::call(
        "    ",
        "pub fn transitions_from",
        &[
            format!("from: {state_parameter}"),
            format!("trigger: {trigger}"),
        ],
        &format!(" -> &'static [{target}] {{"),
    ));
    methods.push("        match (from, trigger) {".to_owned());
    for (from, wire) in pairs {
        let state = machine.states[from];
        let trigger_variant = triggers
            .iter()
            .find(|(_, name, _)| *name == wire)
            .map_or("", |(variant, _, _)| variant.as_str());
        let targets: Vec<(String, Option<String>)> = machine
            .moves
            .iter()
            .filter(|step| std::ptr::eq(step.from, state) && step.trigger == wire)
            .map(|step| {
                let to = format!("{name}::{}", state_variant(step.to));
                let held = match step.guard {
                    Some(at) if guarded => Some(format!("Some({guard}::{})", guard_variants[at].0)),
                    _ if guarded => Some("None".to_owned()),
                    _ => None,
                };
                (to, held)
            })
            .collect();
        let rendered: Vec<String> = targets
            .iter()
            .map(|(to, held)| match held {
                Some(held) => format!("({to}, {held})"),
                None => to.clone(),
            })
            .collect();
        let pattern = format!(
            "({name}::{}, {trigger}::{trigger_variant})",
            state_variant(state)
        );
        let single = match targets.as_slice() {
            [(to, Some(held))]
                if crate::rust_serde::literals::width(&format!("{to}, {held}")) > 60 =>
            {
                Some((to, held))
            }
            _ => None,
        };
        let inline = format!("            {pattern} => &[{}],", rendered.join(", "));
        if crate::rust_serde::literals::width(&inline) <= 100
            && crate::rust_serde::literals::width(&rendered.join(", ")) <= 60
        {
            methods.push(inline);
        } else if let Some((to, held)) = single {
            methods.push(format!("            {pattern} => &[("));
            methods.push(format!("                {to},"));
            methods.push(format!("                {held},"));
            methods.push("            )],".to_owned());
        } else if matches!(targets.as_slice(), [(_, Some(_))]) {
            methods.push(format!("            {pattern} => {{"));
            methods.push(format!("                &[{}]", rendered[0]));
            methods.push("            }".to_owned());
        } else {
            methods.push(format!("            {pattern} => &["));
            for ((to, held), one) in targets.iter().zip(&rendered) {
                let line = format!("                {one},");
                match held {
                    Some(held)
                        if crate::rust_serde::literals::width(&format!("{to}, {held}")) > 60 =>
                    {
                        methods.extend([
                            "                (".to_owned(),
                            format!("                    {to},"),
                            format!("                    {held},"),
                            "                ),".to_owned(),
                        ]);
                    }
                    _ => methods.push(line),
                }
            }
            methods.push("            ],".to_owned());
        }
    }
    methods.extend([
        "            _ => &[],".to_owned(),
        "        }".to_owned(),
        "    }".to_owned(),
        String::new(),
        "    /// Refuses a change of state that no declared transition makes.".to_owned(),
    ]);
    let mut parameters = vec![
        format!("from: {state_parameter}"),
        format!("trigger: {trigger}"),
        format!("to: {state_parameter}"),
    ];
    if guarded {
        parameters.push(format!("guard: impl Fn({guard}) -> bool"));
    }
    methods.extend(crate::rust_serde::literals::call(
        "    ",
        "pub fn check_transition",
        &parameters,
        " -> Result<(), crate::support::ValidationError> {",
    ));
    if guarded {
        methods.extend([
            "        let declared = Self::transitions_from(from, trigger)".to_owned(),
            "            .iter()".to_owned(),
            "            .any(|(target, key)| {".to_owned(),
            if bound.is_some() {
                "                target == to"
            } else {
                "                *target == to"
            }
            .to_owned(),
            "                    && match key {".to_owned(),
            "                        Some(key) => guard(*key),".to_owned(),
            "                        None => true,".to_owned(),
            "                    }".to_owned(),
            "            });".to_owned(),
            "        if declared {".to_owned(),
        ]);
    } else {
        let target = if bound.is_some() { "to" } else { "&to" };
        methods.push(format!(
            "        if Self::transitions_from(from, trigger).contains({target}) {{"
        ));
    }
    methods.extend([
        "            return Ok(());".to_owned(),
        "        }".to_owned(),
    ]);
    methods.extend(crate::rust_serde::literals::call(
        "        ",
        "Err(crate::support::ValidationError::new",
        &[
            rust_string(entry.identity),
            rust_string(crate::enforcement::TRANSITION_NOT_DECLARED),
            rust_string(""),
            "&format!(\"{from:?} -{trigger:?}-> {to:?}\")".to_owned(),
        ],
        ")",
    ));
    methods.push("    }".to_owned());
    let mutation = bound.map(|_| crate::rust_serde::source::StateMutation {
        trigger,
        guard: guarded.then_some(guard),
    });
    Ok(StateItems {
        items,
        methods,
        mutation,
    })
}

pub(super) fn identity_tail(ir: &Json, has_construct_members: bool) -> String {
    if !has_construct_members && list(ir, "populations").is_empty() {
        return String::new();
    }
    let populations = list(ir, "populations")
        .iter()
        .map(|node| {
            let kind = get(node, "kind");
            structure(
                "PopulationMeta",
                vec![
                    ("identity", named(node, "identity")),
                    ("display_name", named(node, "displayName")),
                    (
                        "kind",
                        structure(
                            "PopulationKindMeta",
                            vec![
                                ("module", named(kind, "module")),
                                ("name", named(kind, "name")),
                            ],
                        ),
                    ),
                    ("members", strings(node, "members")),
                    ("extent", named(node, "extent")),
                ],
            )
        })
        .collect();
    let rendered = const_item(
        "pub ",
        "POPULATIONS",
        "&[PopulationMeta]",
        &Literal::Slice(populations),
    )
    .join("\n");
    format!(
        "\n{PRELUDE}\n/// Every population the contract declared, in document order.\n{rendered}\n"
    )
}

fn header(entry: &Entry<'_>, items: &[String]) -> Vec<String> {
    let mut lines = crate::rust_serde::source::inert_header(
        entry.display_name,
        entry.identity,
        entry.kind,
        text(entry.node, "unknownPolicy"),
    );
    lines.extend_from_slice(items);
    let mut rendered = String::new();
    doc_comments(&mut rendered, &entry.docs, "");
    lines.extend(rendered.lines().map(str::to_owned));
    lines
}

pub(super) fn namespace(entry: &Entry<'_>, items: &[String]) -> String {
    let mut lines = header(entry, items);
    lines.push("#[derive(Clone, Copy, Debug, PartialEq, Eq)]".to_owned());
    lines.push(format!("pub struct {};", entry.name));
    lines.push(String::new());
    lines.join("\n")
}

fn method_type(context: &Context<'_>, owner: &Entry<'_>, node: &Json) -> ProjectionResult<String> {
    let identity = text(node, "identity");
    let element = context.reference(
        text(node, "typeRef"),
        &format!("{identity}#typeRef"),
        "operation typeRef",
        owner,
    )?;
    let bounds = get(node, "multiplicity");
    let nullable = get(node, "nullable").as_bool() == Some(true);
    let upper = get(bounds, "upper").as_i64();
    let optional = text(node, "presence") == "optional";
    rows::field(&element, upper, nullable, optional, None)
        .map(|mapping| mapping.rust_type)
        .map_err(|_| {
            rust_error!(
                "UNSUPPORTED_MULTIPLICITY",
                owner.pointer(),
                format!("the operation member {identity} cannot round trip its multiplicity")
            )
        })
}

/// Whether the operation declares a frame that changes nothing: every member
/// empty, and no receiver deleted.
#[implements("FR-054-AC-20", "FR-054-AC-23")]
fn frame_is_empty(frame: &Json) -> bool {
    frame.as_object().is_some()
        && [
            "modifies",
            "creates",
            "deletes",
            "modifies_receiver",
            "deletes_parameters",
        ]
        .iter()
        .all(|member| list(frame, member).is_empty())
        && get(frame, "deletes_receiver").as_bool() != Some(true)
}

#[implements("FR-054-AC-20", "FR-054-AC-23", "FR-142-AC-20", "FR-157-AC-9")]
pub(super) fn interface(
    context: &Context<'_>,
    entry: &Entry<'_>,
    items: &[String],
) -> ProjectionResult<String> {
    let mut output = header(entry, items);
    let node = entry.node;
    let trait_name = &entry.name;
    output.push(format!("pub trait {trait_name} {{"));
    let mut names = std::collections::BTreeSet::new();
    for field in context.types.fields(node) {
        let identity = text(field, "identity");
        let name = derive(text(field, "name"), identity, NameCase::Snake)
            .map_err(|error| name_error(entry.pointer(), error))?;
        if !names.insert(name.clone()) {
            return Err(rust_error!(
                "NAME_COLLISION",
                entry.pointer(),
                format!("the interface member {name} is declared twice")
            ));
        }
        let result = method_type(context, entry, field)?;
        output.push(format!("    /// Reads `{}`.", escape_doc(identity)));
        output.push(format!("    fn {name}(&self) -> {result};"));
    }
    for (index, operation) in list(node, "operations").iter().enumerate() {
        if index != 0 {
            output.push(String::new());
        }
        let pointer = format!("{}/operations/{index}", entry.pointer());
        let identity = text(operation, "identity");
        let name = text(operation, "name");
        let method = derive(name, identity, NameCase::Snake)
            .map_err(|error| name_error(pointer.clone(), error))?;
        if !names.insert(method.clone()) {
            return Err(rust_error!(
                "NAME_COLLISION",
                pointer,
                format!("the interface member {method} is declared twice")
            ));
        }
        let receiver = if frame_is_empty(get(operation, "frame")) {
            "&self"
        } else {
            "&mut self"
        };
        let mut parameters = vec![receiver.to_owned()];
        for parameter in list(operation, "params") {
            let name = derive(
                text(parameter, "name"),
                text(parameter, "identity"),
                NameCase::Snake,
            )
            .map_err(|error| name_error(pointer.clone(), error))?;
            parameters.push(format!(
                "{name}: {}",
                method_type(context, entry, parameter)?
            ));
        }
        let returns = get(operation, "returns");
        let fails = get(operation, "fails");
        let tail = match (returns.as_object().is_some(), fails.as_object().is_some()) {
            (true, false) => format!(" -> {};", method_type(context, entry, returns)?),
            (false, false) => ";".to_owned(),
            (has_returns, true) => {
                let value = if has_returns {
                    method_type(context, entry, returns)?
                } else {
                    "()".to_owned()
                };
                let failure = context.reference(
                    text(fails, "typeRef"),
                    &format!("{identity}#fails"),
                    "operation fails",
                    entry,
                )?;
                format!(" -> Result<{value}, {failure}>;")
            }
        };
        let mut rendered = String::new();
        doc_comments(
            &mut rendered,
            &crate::rust_serde::envelope::docs(identity, name, Some(name), &[], None),
            "    ",
        );
        output.extend(rendered.lines().map(str::to_owned));
        let inline = format!("    fn {method}({}){tail}", parameters.join(", "));
        if width(&inline) <= 100 {
            output.push(inline);
        } else {
            output.push(format!("    fn {method}("));
            output.extend(
                parameters
                    .into_iter()
                    .map(|parameter| format!("        {parameter},")),
            );
            output.push(format!("    ){tail}"));
        }
    }
    output.push("}".to_owned());
    output.push(String::new());
    Ok(output.join("\n"))
}

#[cfg(test)]
mod test {
    use super::super::project;
    use crate::{read_ir, ImportedExports};
    use ix_trace_rs::trace;

    const CONSTRUCTS: &[u8] = include_bytes!(
        "../../../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json"
    );

    #[trace(
        "FR-054-AC-17",
        "FR-054-AC-18",
        "FR-054-AC-19",
        "FR-142-AC-5",
        "FR-142-AC-8",
        "FR-156-AC-26"
    )]
    #[test]
    fn projects_declared_construct_shapes_and_reports_deferred_enforcement() {
        let ir = read_ir(CONSTRUCTS, ImportedExports::Unknown).unwrap();
        assert!(ir.diagnostics().is_empty(), "{:?}", ir.diagnostics());
        let projection = project(ir.document(), &[]);
        assert_eq!(projection.diagnostics.len(), 5);
        assert!(projection
            .diagnostics
            .iter()
            .all(|entry| !entry.message.contains("subsets")));
        assert!(projection.diagnostics.iter().any(|entry| entry
            .message
            .contains("the generated check `OrderLifecycle::check_transition` refuses")));
        assert!(projection.diagnostics.iter().all(|entry| {
            !entry.blocking && entry.code == "agent-ix.compiler.CONSTRUCT_MEMBER_UNENFORCED"
        }));
        assert_eq!(projection.files.len(), 30);
        let file = |path| {
            projection
                .files
                .iter()
                .find(|file| file.path == path)
                .unwrap()
                .text
                .as_str()
        };
        assert!(file("src/types/string.rs").contains("pub struct String(::std::string::String);"));
        for (module, items) in [
            (
                "src/types/order.rs",
                &[
                    "pub const IDENTITY_FIELDS",
                    "pub const FIELD_SUBSETS",
                    "pub const FIELD_REDEFINES",
                    "impl crate::types::party::Party for Order",
                    "impl Eq for Order",
                ][..],
            ),
            (
                "src/types/party.rs",
                &["pub const ABSTRACT: bool = true", "pub trait Party"],
            ),
            (
                "src/types/order_placed.rs",
                &["pub const OCCURRENCE_FIELD", "pub fn placed_at"],
            ),
            (
                "src/types/order_lifecycle.rs",
                &[
                    "pub enum OrderLifecycleState",
                    "pub const TRANSITIONS",
                    "pub const OPERATION_CONTRACTS",
                ],
            ),
            (
                "src/types/fulfilment.rs",
                &["pub const STEPS", "impl Eq for Fulfilment"],
            ),
            (
                "src/types/order_repository.rs",
                &["pub const PERSISTS", "pub trait OrderRepository"],
            ),
            (
                "src/types/ordering.rs",
                &["pub const VOCABULARY", "pub struct Ordering;"],
            ),
            ("src/identity.rs", &["pub const POPULATIONS"]),
        ] {
            for item in items {
                assert!(file(module).contains(item), "{module} is missing {item}");
            }
        }
    }

    #[trace("FR-055-AC-18")]
    #[test]
    fn generated_state_type_name_collides_with_an_authored_type_in_the_same_scope() {
        let mut fixture: serde_json::Value = serde_json::from_slice(CONSTRUCTS).unwrap();
        let types = fixture["types"].as_array_mut().unwrap();
        let mut collision = types
            .iter()
            .find(|node| node["displayName"] == "String")
            .unwrap()
            .clone();
        collision["identity"] = "ix://agent-ix/orders/StateNameCollision".into();
        collision["displayName"] = "OrderLifecycleState".into();
        collision["constraints"] = serde_json::json!([]);
        types.push(collision);
        let bytes = serde_json::to_vec(&fixture).unwrap();
        let ir = read_ir(&bytes, ImportedExports::Unknown).unwrap();
        assert!(ir.diagnostics().is_empty(), "{:?}", ir.diagnostics());
        let projection = project(ir.document(), &[]);
        assert!(projection.files.is_empty());
        let [finding] = projection.diagnostics.as_slice() else {
            panic!("expected one collision: {:?}", projection.diagnostics);
        };
        assert_eq!(finding.code, "agent-ix.rust-backend.NAME_COLLISION");
        assert!(finding.message.contains("OrderLifecycleState"));
        assert!(finding.message.contains("ix://agent-ix/orders/SM-001"));
        assert!(finding
            .message
            .contains("ix://agent-ix/orders/StateNameCollision"));
    }
}
