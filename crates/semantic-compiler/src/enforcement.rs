//! The structural checks a document's `subsets`, transitions and frames call
//! for, decided once so every target generates the same ones.
//!
//! A subsets check runs at admission. A transition check and a frame check are
//! callable: the target generates them and a consumer calls them. This module
//! owns the effective views the checks read (fields, states, transitions) and
//! the occurrence pointers the advisories of [`crate::json_schema`] consult.

use crate::rust_serde::constraints::instant;
use crate::rust_serde::patterns::CodePointReading;
use std::collections::{BTreeMap, BTreeSet};

use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::rules::NATIVE_PREFIX;
use agent_ix_semantic_ir::vocabulary::Shape;
use ix_trace_rs::implements;

use crate::rust_serde::model::Types;

/// The code of a value that breaks a `subsets` declaration.
pub(crate) const SUBSET_VIOLATION: &str = "agent-ix.instance.SUBSET_VIOLATION";
/// The code of a transition no effective transition declares.
pub(crate) const TRANSITION_NOT_DECLARED: &str = "agent-ix.instance.TRANSITION_NOT_DECLARED";
/// The code of a receiver field an operation's frame does not grant.
pub(crate) const FRAME_VIOLATION: &str = "agent-ix.instance.FRAME_VIOLATION";

fn get<'a>(node: &'a Json, key: &str) -> &'a Json {
    static NULL: Json = Json::Null;
    node.get(key).unwrap_or(&NULL)
}

fn list<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    get(node, key).as_array().unwrap_or_default()
}

fn text<'a>(node: &'a Json, key: &str) -> &'a str {
    get(node, key).as_str().unwrap_or_default()
}

fn is_abstract(node: &Json) -> bool {
    get(node, "abstract").as_bool() == Some(true)
}

/// The shape of a type that renders an instance with fields: a core `record`
/// or a construct of shape `record` or `state_machine`.
pub(crate) fn instance_shape<'a>(types: &Types<'a>, node: &'a Json) -> Option<Shape> {
    match types.shape(node) {
        Some(shape @ (Shape::Record | Shape::StateMachine)) => Some(shape),
        Some(_) => None,
        None => (types.kind(node) == "record").then_some(Shape::Record),
    }
}

/// Every type a type specializes, directly or not, and the type itself,
/// ordered by identity as UTF-8 bytes, each once.
fn lineage_types<'a>(types: &Types<'a>, node: &'a Json) -> Vec<&'a Json> {
    let mut all: Vec<&Json> = types.ancestors(node);
    all.push(node);
    all.sort_by(|left, right| text(left, "identity").cmp(text(right, "identity")));
    all.dedup_by(|left, right| text(left, "identity") == text(right, "identity"));
    all
}

/// The identities a field answers to: its own and those it redefines,
/// directly or transitively.
fn field_names<'a>(declared: &[&'a Json], field: &'a Json) -> Vec<&'a str> {
    let mut names = vec![text(field, "identity")];
    let mut current = field;
    while let Some(next) = get(current, "redefines").as_str() {
        if names.contains(&next) {
            break;
        }
        names.push(next);
        let Some(found) = declared.iter().find(|one| text(one, "identity") == next) else {
            break;
        };
        current = found;
    }
    names
}

/// Every field a type or its supertypes declare, redefined ones included.
fn declared_fields<'a>(types: &Types<'a>, node: &'a Json) -> Vec<&'a Json> {
    types
        .ancestors(node)
        .into_iter()
        .chain([node])
        .flat_map(|one| list(one, "fields"))
        .collect()
}

/// One subsets declaration a type's instances satisfy.
pub(crate) struct Subset<'a> {
    /// The effective field whose elements must appear in `subsetted`.
    pub subsetting: &'a Json,
    /// The effective field that holds them.
    pub subsetted: &'a Json,
    /// The identity of the field that declares the subsets entry.
    pub declared_by: &'a str,
    /// The identity the declaration names, before any redefinition.
    pub declared_target: &'a str,
}

/// The subsets checks generated for the instances of a type.
///
/// A declaration maps to the instance's effective fields: the subsetting
/// field is the one that is, or redefines, the declaring field, and the
/// subsetted field is the one that is, or redefines, the named identity. A
/// check exists only where both fields have the identical `typeRef` and the
/// same `nullable`; no other declaration has a comparison that holds
/// in every target.
#[implements("FR-156-AC-3", "FR-156-AC-4", "FR-156-AC-7")]
pub(crate) fn subset_checks<'a>(types: &Types<'a>, node: &'a Json) -> Vec<Subset<'a>> {
    if is_abstract(node) {
        return Vec::new();
    }
    let declared = declared_fields(types, node);
    let effective = types.fields(node);
    let mut checks = Vec::new();
    for subsetting in &effective {
        let names = field_names(&declared, subsetting);
        for field in declared
            .iter()
            .filter(|field| names.contains(&text(field, "identity")))
        {
            for target in list(field, "subsets").iter().filter_map(Json::as_str) {
                let Some(subsetted) = effective
                    .iter()
                    .find(|one| field_names(&declared, one).contains(&target))
                else {
                    continue;
                };
                if std::ptr::eq(*subsetting, *subsetted)
                    || text(subsetting, "typeRef") != text(subsetted, "typeRef")
                    || get(subsetting, "nullable") != get(subsetted, "nullable")
                {
                    continue;
                }
                checks.push(Subset {
                    subsetting,
                    subsetted,
                    declared_by: text(field, "identity"),
                    declared_target: target,
                });
            }
        }
    }
    checks
}

/// The pointers of the subsets declarations every instantiable type that
/// carries them checks, so a target that generated the checks for `emitted`
/// types withdraws the advisory there.
pub(crate) fn subset_pointers(ir: &Json, emitted: &dyn Fn(&str) -> bool) -> BTreeSet<String> {
    let types = Types::new(ir);
    let nodes = list(ir, "types");
    let mut admitted = BTreeSet::new();
    for (type_index, owner) in nodes.iter().enumerate() {
        for (field_index, field) in list(owner, "fields").iter().enumerate() {
            let targets: Vec<&str> = list(field, "subsets")
                .iter()
                .filter_map(Json::as_str)
                .collect();
            if targets.is_empty() {
                continue;
            }
            let carriers: Vec<&Json> = nodes
                .iter()
                .filter(|node| {
                    !is_abstract(node)
                        && emitted(text(node, "identity"))
                        && (std::ptr::eq(*node, owner)
                            || types
                                .ancestors(node)
                                .iter()
                                .any(|one| std::ptr::eq(*one, owner)))
                })
                .collect();
            let checked = |carrier: &&Json| {
                let checks = subset_checks(&types, carrier);
                targets.iter().all(|target| {
                    checks.iter().any(|check| {
                        check.declared_by == text(field, "identity")
                            && check.declared_target == *target
                    })
                })
            };
            if !carriers.is_empty() && carriers.iter().all(checked) {
                admitted.insert(format!(
                    "/ir/types/{type_index}/fields/{field_index}/subsets"
                ));
            }
        }
    }
    admitted
}

/// One declared transition over effective states and triggers.
pub(crate) struct Move<'a> {
    /// The state the transition leaves.
    pub from: &'a Json,
    /// The state it enters.
    pub to: &'a Json,
    /// The name of the operation that triggers it.
    pub trigger: &'a str,
    /// The index into [`Machine::guards`], when the transition is guarded.
    pub guard: Option<usize>,
}

/// A guard key: the declaring type and the clause id.
pub(crate) struct Guard<'a> {
    /// The type that declares the transition the guard belongs to.
    pub declaring: &'a Json,
    /// The id of the guarding clause.
    pub clause_id: &'a str,
    /// Whether another guard of the machine uses the same clause id.
    pub shared_clause_id: bool,
}

/// The effective states, triggers and transitions of a state machine.
pub(crate) struct Machine<'a> {
    /// The states of the type and its supertypes, each once.
    pub states: Vec<&'a Json>,
    /// The distinct trigger names, in the order the transitions use them.
    pub triggers: Vec<&'a str>,
    /// The effective transitions.
    pub moves: Vec<Move<'a>>,
    /// The distinct guard keys, in the order the transitions use them.
    pub guards: Vec<Guard<'a>>,
}

/// The states of a type and its supertypes, each once, ordered by declaring
/// type identity as bytes and then by position.
#[implements("FR-156-AC-13", "FR-156-AC-15")]
pub(crate) fn effective_states<'a>(types: &Types<'a>, node: &'a Json) -> Vec<&'a Json> {
    let mut seen = BTreeSet::new();
    lineage_types(types, node)
        .into_iter()
        .flat_map(|one| list(one, "states"))
        .filter(|state| seen.insert(text(state, "identity")))
        .collect()
}

/// The field selected by an admitted state-field binding.
pub(crate) fn state_field<'a>(types: &Types<'a>, node: &'a Json) -> Option<&'a Json> {
    let identity = get(node, "stateField").as_str()?;
    types
        .fields(node)
        .into_iter()
        .find(|field| text(field, "identity") == identity)
}

/// Transition occurrences enforced by every generated concrete receiver.
#[implements("FR-156-AC-49")]
pub(crate) fn mutation_pointers(
    ir: &Json,
    concrete: &BTreeSet<&str>,
    checked: &BTreeSet<&str>,
) -> BTreeSet<String> {
    let types = Types::new(ir);
    let nodes = list(ir, "types");
    let mut covered = BTreeSet::new();
    for (index, owner) in nodes.iter().enumerate() {
        let transitions = list(owner, "transitions");
        if transitions.is_empty() {
            continue;
        }
        let mut receivers = nodes
            .iter()
            .filter(|node| {
                concrete.contains(text(node, "identity"))
                    && (std::ptr::eq(*node, owner)
                        || types
                            .ancestors(node)
                            .iter()
                            .any(|ancestor| std::ptr::eq(*ancestor, owner)))
            })
            .peekable();
        if receivers.peek().is_some()
            && receivers.all(|node| checked.contains(text(node, "identity")))
        {
            covered.extend(
                (0..transitions.len())
                    .map(|position| format!("/ir/types/{index}/transitions/{position}")),
            );
        }
    }
    covered
}

/// The machine of a type of shape `state_machine` with at least one
/// transition; none for any other type.
#[implements(
    "FR-156-AC-8",
    "FR-156-AC-13",
    "FR-156-AC-14",
    "FR-156-AC-15",
    "FR-156-AC-16"
)]
pub(crate) fn machine<'a>(types: &Types<'a>, node: &'a Json) -> Option<Machine<'a>> {
    if types.shape(node) != Some(Shape::StateMachine)
        || get(node, "abstract").as_bool() == Some(true)
    {
        return None;
    }
    let lineage = lineage_types(types, node);
    let states = effective_states(types, node);
    let operations: BTreeMap<&str, &str> = lineage
        .iter()
        .flat_map(|one| list(one, "operations"))
        .map(|operation| (text(operation, "identity"), text(operation, "name")))
        .collect();
    let mut triggers: Vec<&str> = Vec::new();
    let mut guards: Vec<Guard<'a>> = Vec::new();
    let mut moves = Vec::new();
    for owner in &lineage {
        for transition in list(owner, "transitions") {
            let find = |key: &str| {
                states
                    .iter()
                    .find(|state| text(state, "identity") == text(transition, key))
                    .copied()
            };
            let (Some(from), Some(to), Some(trigger)) = (
                find("from"),
                find("to"),
                operations.get(text(transition, "trigger")).copied(),
            ) else {
                continue;
            };
            if !triggers.contains(&trigger) {
                triggers.push(trigger);
            }
            let guard = get(transition, "guard").as_str().map(|clause_id| {
                let known = guards.iter().position(|guard| {
                    std::ptr::eq(guard.declaring, *owner) && guard.clause_id == clause_id
                });
                known.unwrap_or_else(|| {
                    guards.push(Guard {
                        declaring: owner,
                        clause_id,
                        shared_clause_id: false,
                    });
                    guards.len() - 1
                })
            });
            moves.push(Move {
                from,
                to,
                trigger,
                guard,
            });
        }
    }
    let ids: Vec<&str> = guards.iter().map(|guard| guard.clause_id).collect();
    for guard in &mut guards {
        guard.shared_clause_id = ids.iter().filter(|id| **id == guard.clause_id).count() > 1;
    }
    (!moves.is_empty()).then_some(Machine {
        states,
        triggers,
        moves,
        guards,
    })
}

/// One operation frame a type's instances can be checked against.
pub(crate) struct Frame<'a> {
    /// The operation the frame belongs to.
    pub operation: &'a Json,
    /// The effective fields the frame does not grant, in effective order.
    pub checked: Vec<&'a Json>,
}

/// The frame checks of a type: one per operation it declares with a frame,
/// when the type renders an instance with fields.
///
/// A `modifies` entry is a class-wide grant, so a field of the instance
/// granted by `modifies` or `modifies_receiver` is not compared. An entry
/// grants the effective field that is, or redefines, the identity it names.
#[implements("FR-156-AC-17", "FR-156-AC-18", "FR-156-AC-19")]
pub(crate) fn frames<'a>(types: &Types<'a>, node: &'a Json) -> Vec<Frame<'a>> {
    if is_abstract(node) || instance_shape(types, node).is_none() {
        return Vec::new();
    }
    let declared = declared_fields(types, node);
    let effective = types.fields(node);
    list(node, "operations")
        .iter()
        .filter(|operation| get(operation, "frame").as_object().is_some())
        .map(|operation| {
            let frame = get(operation, "frame");
            let granted: Vec<&str> = ["modifies", "modifies_receiver"]
                .iter()
                .flat_map(|key| list(frame, key))
                .filter_map(Json::as_str)
                .collect();
            let checked = effective
                .iter()
                .filter(|field| {
                    !field_names(&declared, field)
                        .iter()
                        .any(|name| granted.contains(name))
                })
                .copied()
                .collect();
            Frame { operation, checked }
        })
        .collect()
}

/// The generated callable checks of a document, by the occurrence pointer
/// whose advisory they qualify. Each target adds the checks it generated.
#[derive(Debug, Default)]
pub(crate) struct Generated {
    /// The occurrences refused at admission.
    pub admitted: BTreeSet<String>,
    /// The occurrences a callable check covers, with the check's name.
    pub callable: BTreeMap<String, String>,
}

impl Generated {
    /// Records the callable transition and guard checks of the state machine
    /// declared by type `index`.
    pub(crate) fn transitions(&mut self, ir: &Json, index: usize, check: &str) {
        let node = &list(ir, "types")[index];
        for (position, transition) in list(node, "transitions").iter().enumerate() {
            let at = format!("/ir/types/{index}/transitions/{position}");
            if get(transition, "guard").as_str().is_some() {
                self.callable
                    .insert(format!("{at}/guard"), check.to_owned());
            }
            self.callable.insert(at, check.to_owned());
        }
    }

    /// Records the frame check of operation `position` of type `index`.
    pub(crate) fn frame(&mut self, index: usize, position: usize, check: &str) {
        self.callable.insert(
            format!("/ir/types/{index}/operations/{position}/frame"),
            check.to_owned(),
        );
    }
}

/// The position of each type's identity in the document, for pointers.
pub(crate) fn type_index(ir: &Json) -> BTreeMap<&str, usize> {
    list(ir, "types")
        .iter()
        .enumerate()
        .map(|(index, node)| (text(node, "identity"), index))
        .collect()
}

/// A decimal default spelled at the scale of its subject, so `"1.5"` on a
/// scale-2 subject is `"1.50"`; a value that is not a plain decimal spelling is
/// returned as it is.
#[implements("FR-066-AC-30", "FR-100-AC-20")]
pub(crate) fn at_scale(default: &Json, scale: Option<usize>) -> Json {
    let Some(scale) = scale.filter(|scale| *scale > 0) else {
        return default.clone();
    };
    let pad = |value: &Json| match value.as_str() {
        Some(text) if !text.contains(['e', 'E']) => {
            let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
            Json::Str(format!("{whole}.{fraction:0<scale$}"))
        }
        _ => value.clone(),
    };
    match default.as_array() {
        Some(items) => Json::Array(items.iter().map(pad).collect()),
        None => pad(default),
    }
}

/// The `format` names every target enforces, with one grammar each.
pub(crate) const FORMATS: [&str; 8] = [
    "agent-ix:uuid",
    "agent-ix:date",
    "agent-ix:date-time",
    "agent-ix:duration",
    "agent-ix:email",
    "agent-ix:uri",
    "iana:email",
    "iana:uri",
];

/// The grammar of a format whose text a regular expression decides, written
/// with ASCII classes so that every target reads it alike: the WHATWG HTML
/// email address and an RFC 3986 absolute URI in ASCII.
#[implements("FR-100-AC-30")]
pub(crate) fn grammar(name: &str) -> Option<&'static str> {
    match name {
        "agent-ix:email" | "iana:email" => Some(EMAIL),
        "agent-ix:uri" | "iana:uri" => Some(URI),
        "agent-ix:duration" => Some(DURATION),
        "agent-ix:uuid" => Some(UUID),
        _ => None,
    }
}

pub(crate) const EMAIL: &str = r"^[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:[.][a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$";
pub(crate) const URI: &str =
    r"^[A-Za-z][A-Za-z0-9+.-]*:(?:[A-Za-z0-9._~:/?#\[\]@!$&'()*+,;=-]|%[0-9A-Fa-f]{2})*$";

/// A UUID as eight, four, four, four and twelve hexadecimal digits of either
/// case, separated by hyphens.
pub(crate) const UUID: &str =
    r"^[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}$";

/// An ISO 8601 duration with no sign: years, months, weeks and days in that
/// order, then a `T` and hours, minutes and seconds in that order, each a
/// decimal number, with at least one component.
pub(crate) const DURATION: &str = r"^P(?:(?:[0-9]+(?:[.][0-9]+)?Y(?:[0-9]+(?:[.][0-9]+)?M)?(?:[0-9]+(?:[.][0-9]+)?W)?(?:[0-9]+(?:[.][0-9]+)?D)?|[0-9]+(?:[.][0-9]+)?M(?:[0-9]+(?:[.][0-9]+)?W)?(?:[0-9]+(?:[.][0-9]+)?D)?|[0-9]+(?:[.][0-9]+)?W(?:[0-9]+(?:[.][0-9]+)?D)?|[0-9]+(?:[.][0-9]+)?D)(?:T(?:[0-9]+(?:[.][0-9]+)?H(?:[0-9]+(?:[.][0-9]+)?M)?(?:[0-9]+(?:[.][0-9]+)?S)?|[0-9]+(?:[.][0-9]+)?M(?:[0-9]+(?:[.][0-9]+)?S)?|[0-9]+(?:[.][0-9]+)?S))?|T(?:[0-9]+(?:[.][0-9]+)?H(?:[0-9]+(?:[.][0-9]+)?M)?(?:[0-9]+(?:[.][0-9]+)?S)?|[0-9]+(?:[.][0-9]+)?M(?:[0-9]+(?:[.][0-9]+)?S)?|[0-9]+(?:[.][0-9]+)?S))$";

/// The kind and scalar a type reference resolves to through aliases and
/// native references.
fn resolved<'a>(ir: &'a Json, identity: &'a str) -> (Option<&'a str>, Option<String>) {
    let mut current = identity;
    for _ in 0..32 {
        if let Some(name) = current.strip_prefix(agent_ix_semantic_ir::rules::NATIVE_PREFIX) {
            return (Some("scalar"), Some(name.to_ascii_lowercase()));
        }
        let Some(node) = list(ir, "types")
            .iter()
            .find(|node| text(node, "identity") == current)
        else {
            return (None, None);
        };
        match text(node, "kind") {
            "alias" => current = text(node, "target"),
            "scalar" => return (Some("scalar"), Some(text(node, "scalar").to_owned())),
            kind => return (Some(kind), None),
        }
    }
    (None, None)
}

/// The constraints a type states, in its own list and in the lists of its
/// members, each with its pointer and the type it constrains.
fn sites(position: usize, node: &Json) -> Vec<(String, &Json, &str)> {
    let own = text(node, "identity");
    let mut sites: Vec<(String, &Json, &str)> = list(node, "constraints")
        .iter()
        .enumerate()
        .map(|(at, entry)| {
            let named = entry.get("appliesTo").and_then(Json::as_str).unwrap_or(own);
            (
                format!("/ir/types/{position}/constraints/{at}"),
                entry,
                named,
            )
        })
        .collect();
    for (member, field) in list(node, "fields").iter().enumerate() {
        for (at, entry) in list(field, "constraints").iter().enumerate() {
            sites.push((
                format!("/ir/types/{position}/fields/{member}/constraints/{at}"),
                entry,
                text(field, "typeRef"),
            ));
        }
    }
    sites
}

/// The bounds and the listed values of a date that name no day, which every
/// target that checks a day at run time refuses with one code at the pointer of
/// the constraint.
#[implements("FR-032-AC-12", "FR-032-AC-14")]
pub(crate) fn nameless_days(ir: &Json) -> Vec<agent_ix_semantic_ir::diag::Located> {
    use agent_ix_semantic_ir::diag::{Located, Severity};
    let types = Types::new(ir);
    let day = |value: &Json| {
        value
            .as_str()
            .is_some_and(|day| instant(day, false).is_some())
    };
    let mut found = Vec::new();
    for (position, node) in list(ir, "types").iter().enumerate() {
        for (pointer, entry, subject) in sites(position, node) {
            let keyword = text(entry, "keyword");
            let operands = get(entry, "operands");
            let named = match keyword {
                "min" | "max" | "exclusiveMin" | "exclusiveMax" => day(get(operands, "value")),
                "enumValues" => list(operands, "values").iter().all(day),
                _ => true,
            };
            let date = || {
                types.subject(subject).is_some_and(|subject| {
                    text(subject.terminal, "scalar") == "date"
                        || subject.reference.strip_prefix(NATIVE_PREFIX) == Some("Date")
                })
            };
            if named || !date() {
                continue;
            }
            found.push(Located {
                message: format!(
                    "{pointer}: the constraint {} carries an invalid operand for {keyword}",
                    text(entry, "identity")
                ),
                pointer,
                code: "agent-ix.semantic-ir.INVALID_OPERAND",
                severity: Severity::Error,
                owner: text(node, "identity").to_owned(),
                blocking: true,
                locus: None,
            });
        }
    }
    found
}

/// The constraints no target can enforce, found once for every target: a
/// bound over a duration and a `format` outside the registry, each in a type's
/// list or in a member's own list, at the constraint's pointer, a `pattern` the
/// Rust matcher cannot lower, and a map whose key type carries a constraint, at
/// the map's `keys`.
#[implements("FR-100-AC-31", "FR-100-AC-32", "FR-100-AC-40", "FR-100-AC-57")]
fn unsupported(
    ir: &Json,
    constrained: &BTreeMap<&str, Vec<&Json>>,
) -> Vec<agent_ix_semantic_ir::diag::Located> {
    use agent_ix_semantic_ir::diag::{Located, Severity};
    let mut found = Vec::new();
    for (position, node) in list(ir, "types").iter().enumerate() {
        let own = text(node, "identity");
        if text(node, "kind") == "map" {
            if let Some(key) = constrained_key(ir, constrained, text(node, "keys")) {
                let pointer = format!("/ir/types/{position}/keys");
                found.push(Located {
                    message: format!("{pointer}: the map {own} has the key type {key}, which carries a constraint that no target renders on a key"),
                    pointer,
                    code: "agent-ix.compiler.UNSUPPORTED_MAP_KEY",
                    severity: Severity::Error,
                    owner: own.to_owned(),
                    blocking: true,
                    locus: None,
                });
            }
        }
        for (pointer, entry, subject) in sites(position, node) {
            let keyword = text(entry, "keyword");
            let (_, scalar) = resolved(ir, subject);
            let identity = text(entry, "identity");
            let refusal = match keyword {
                "min" | "max" | "exclusiveMin" | "exclusiveMax"
                    if scalar.as_deref() == Some("duration") =>
                {
                    Some((
                        "agent-ix.rust-backend.UNORDERED_SUBJECT",
                        format!("bounds the duration {subject}, and the contract states no order over it"),
                    ))
                }
                "format" => {
                    let name = text(get(entry, "operands"), "name");
                    (!FORMATS.contains(&name)).then(|| {
                        (
                            "agent-ix.rust-backend.UNKNOWN_FORMAT",
                            format!("names the format {name}, which no target enforces"),
                        )
                    })
                }
                "pattern" => {
                    let regex = text(get(entry, "operands"), "regex");
                    let construct = crate::rust_serde::patterns::lower(regex)
                        .err()
                        .map(|refusal| refusal.construct)
                        .or_else(|| crate::json_schema::unspellable_class(regex))
                        .or_else(|| {
                            match crate::rust_serde::patterns::code_point_reading(regex) {
                                CodePointReading::Refused(construct) => Some(construct.to_owned()),
                                _ => None,
                            }
                        });
                    construct.map(|construct| {
                        (
                            "agent-ix.rust-backend.UNSUPPORTED_PATTERN",
                            format!("carries a pattern the backend cannot express: {construct}"),
                        )
                    })
                }
                _ => None,
            };
            if let Some((code, detail)) = refusal {
                found.push(Located {
                    message: format!("{pointer}: the constraint {identity} {detail}"),
                    pointer,
                    code,
                    severity: Severity::Error,
                    owner: own.to_owned(),
                    blocking: true,
                    locus: None,
                });
            }
        }
    }
    found
}

/// The first type of the alias chain that starts at `key` whose subject has a
/// constraint, in its own list or in a list that names it.
fn constrained_key<'a>(
    ir: &'a Json,
    constrained: &BTreeMap<&str, Vec<&Json>>,
    key: &'a str,
) -> Option<&'a str> {
    let mut current = key;
    for _ in 0..32 {
        if constrained
            .get(current)
            .is_some_and(|entries| !entries.is_empty())
        {
            return Some(current);
        }
        let node = list(ir, "types")
            .iter()
            .find(|node| text(node, "identity") == current)?;
        if text(node, "kind") != "alias" {
            return None;
        }
        current = text(node, "target");
    }
    None
}

/// The type each constraint of a type list constrains.
///
/// An entry with no `appliesTo`, or one naming its own list's type, constrains
/// that type. An entry naming another type of the document constrains the
/// named type. An entry naming a native type or a unit has no type of this document to
/// render on: no target may apply it to the declaring type or drop it, so each
/// refuses generation. A type of another package never reaches here, because
/// admission refuses it.
pub(crate) struct Subjects<'a> {
    by_subject: BTreeMap<&'a str, Vec<&'a Json>>,
    refused: Vec<agent_ix_semantic_ir::diag::Located>,
}

impl<'a> Subjects<'a> {
    #[implements("FR-100-AC-19", "FR-100-AC-22")]
    pub(crate) fn new(ir: &'a Json) -> Self {
        use agent_ix_semantic_ir::diag::{Located, Severity};
        let defined: BTreeSet<&str> = list(ir, "types")
            .iter()
            .map(|node| text(node, "identity"))
            .collect();
        let mut by_subject: BTreeMap<&str, Vec<&Json>> = BTreeMap::new();
        let mut refused = Vec::new();
        for (position, node) in list(ir, "types").iter().enumerate() {
            let own = text(node, "identity");
            for (at, entry) in list(node, "constraints").iter().enumerate() {
                let named = entry.get("appliesTo").and_then(Json::as_str).unwrap_or(own);
                if defined.contains(named) {
                    by_subject.entry(named).or_default().push(entry);
                } else {
                    let pointer = format!("/ir/types/{position}/constraints/{at}");
                    refused.push(Located {
                        message: format!("{pointer}: the constraint names {named}, which is no type of this document, so no target can render it on its subject"),
                        pointer,
                        code: "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE",
                        severity: Severity::Error,
                        owner: own.to_owned(),
                        blocking: true,
                        locus: None,
                    });
                }
            }
        }
        refused.extend(unsupported(ir, &by_subject));
        Self {
            by_subject,
            refused,
        }
    }

    /// The constraints whose subject is the type `identity`.
    pub(crate) fn of(&self, identity: &str) -> Vec<&'a Json> {
        self.by_subject.get(identity).cloned().unwrap_or_default()
    }

    /// The diagnostics for the entries that name no type of the document.
    pub(crate) fn refused(&self) -> &[agent_ix_semantic_ir::diag::Located] {
        &self.refused
    }
}
