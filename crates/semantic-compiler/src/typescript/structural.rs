//! The generated subsets check, transition check and frame checks.

use std::fmt::Write;

use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

use super::model::{text, Entry, Form, Member, Model};
use super::names::identifier_for;
use super::types::literal;
use crate::enforcement::{
    self, Generated, FRAME_VIOLATION, SUBSET_VIOLATION, TRANSITION_NOT_DECLARED,
};

/// The codes the generated checks report, in registry order.
pub(super) const CODES: [(&str, &str); 3] = [
    ("SUBSET_VIOLATION", SUBSET_VIOLATION),
    ("TRANSITION_NOT_DECLARED", TRANSITION_NOT_DECLARED),
    ("FRAME_VIOLATION", FRAME_VIOLATION),
];

fn is_state_machine(entry: &Entry<'_>) -> bool {
    matches!(
        entry.form,
        Form::Record {
            states: Some(_),
            ..
        }
    )
}

fn machine<'a>(model: &Model<'a>, entry: &Entry<'a>) -> Option<enforcement::Machine<'a>> {
    if !is_state_machine(entry) {
        return None;
    }
    enforcement::machine(&model.types, entry.authored)
}

fn upper_first(name: &str) -> String {
    let mut characters = name.chars();
    characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}

fn frame_name(entry: &Entry<'_>, operation: &Json) -> String {
    let suffix = upper_first(&identifier_for(
        text(operation, "identity"),
        text(operation, "name"),
    ));
    format!("check{}{suffix}Frame", entry.name)
}

/// The name of the state machine's transition check.
pub(super) fn transition_check(entry: &Entry<'_>) -> String {
    format!("check{}Transition", entry.name)
}

/// Every exported name the checks of an entry generate, and whether each is
/// a type.
#[implements("FR-156-AC-8", "FR-156-AC-17")]
pub(super) fn exports<'a>(model: &Model<'a>, entry: &Entry<'a>) -> Vec<(String, bool)> {
    let mut names = Vec::new();
    if let Some(machine) = machine(model, entry) {
        names.push((format!("{}Trigger", entry.name), true));
        if !machine.guards.is_empty() {
            names.push((format!("{}Guard", entry.name), true));
        }
        names.push((format!("transitionsFrom{}", entry.name), false));
        names.push((transition_check(entry), false));
    }
    if matches!(entry.form, Form::Record { .. }) {
        names.extend(
            enforcement::frames(&model.types, entry.authored)
                .iter()
                .map(|frame| (frame_name(entry, frame.operation), false)),
        );
    }
    names
}

/// Records which pointers the generated TypeScript checks cover.
pub(super) fn generated(model: &Model<'_>) -> Generated {
    let mut generated = Generated::default();
    let ir = model.document;
    let positions = enforcement::type_index(ir);
    let present = |identity: &str| {
        model.entries.iter().any(|entry| {
            text(entry.authored, "identity") == identity
                && matches!(entry.form, Form::Record { .. })
        })
    };
    generated
        .admitted
        .extend(enforcement::subset_pointers(ir, &present));
    for entry in &model.entries {
        let Some(&index) = positions.get(text(entry.authored, "identity")) else {
            continue;
        };
        if machine(model, entry).is_some() {
            generated.transitions(ir, index, &transition_check(entry));
        }
        if matches!(entry.form, Form::Record { .. }) {
            let operations = entry
                .authored
                .get("operations")
                .and_then(Json::as_array)
                .unwrap_or_default();
            for frame in enforcement::frames(&model.types, entry.authored) {
                if let Some(position) = operations
                    .iter()
                    .position(|operation| std::ptr::eq(operation, frame.operation))
                {
                    generated.frame(index, position, &frame_name(entry, frame.operation));
                }
            }
        }
    }
    generated
}

/// The trigger and guard types of a state machine.
pub(super) fn aliases(output: &mut String, model: &Model<'_>, entry: &Entry<'_>) {
    let Some(machine) = machine(model, entry) else {
        return;
    };
    let name = &entry.name;
    let triggers: Vec<String> = machine.triggers.iter().map(|one| literal(one)).collect();
    writeln!(
        output,
        "\n/** The operations that trigger a transition of `{name}`. */\nexport type {name}Trigger = {};",
        triggers.join(" | ")
    )
    .expect("write into String");
    if !machine.guards.is_empty() {
        let guards: Vec<String> = machine
            .guards
            .iter()
            .map(|key| literal(&guard_key(key)))
            .collect();
        writeln!(
            output,
            "\n/** The guards of the transitions of `{name}`, keyed by declaring type and clause. */\nexport type {name}Guard = {};",
            guards.join(" | ")
        )
        .expect("write into String");
    }
}

fn guard_key(key: &enforcement::Guard<'_>) -> String {
    if key.shared_clause_id {
        format!("{}.{}", text(key.declaring, "displayName"), key.clause_id)
    } else {
        key.clause_id.to_owned()
    }
}

/// The element equality of a subset or frame check over two expressions.
fn equal(scalar: Option<&str>, left: &str, right: &str) -> String {
    match scalar {
        Some("decimal") => format!(
            "typeof {left} === \"string\" && typeof {right} === \"string\" && compareDecimal({left}, {right}) === 0"
        ),
        Some("float32") => format!(
            "typeof {left} === \"number\" && typeof {right} === \"number\" && Math.fround({left}) === Math.fround({right})"
        ),
        _ => format!("!isUniqueCollection([{left}, {right}])"),
    }
}

/// The elements of a field value as an array, in a record check's scope.
fn elements(variable: &str, field: &Member<'_>) -> String {
    if field.collection {
        format!("{variable}.state === \"value\" && Array.isArray({variable}.value) ? {variable}.value : []")
    } else {
        format!(
            "{variable}.state === \"value\" && {variable}.value !== null ? [{variable}.value] : []"
        )
    }
}

/// Appends the subsets checks of a record to its validator, after every field
/// check passed.
#[implements("FR-156-AC-1", "FR-156-AC-2", "FR-156-AC-5", "FR-156-AC-6")]
pub(super) fn subsets<'a>(
    check: &mut String,
    model: &Model<'a>,
    entry: &Entry<'a>,
    fields: &[Member<'a>],
) {
    let checks = enforcement::subset_checks(&model.types, entry.authored);
    let member = |identity: &str| {
        fields
            .iter()
            .find(|field| text(field.authored, "identity") == identity)
    };
    let pairs: Vec<_> = checks
        .iter()
        .filter_map(|one| {
            Some((
                member(text(one.subsetting, "identity"))?,
                member(text(one.subsetted, "identity"))?,
            ))
        })
        .collect();
    if pairs.is_empty() {
        return;
    }
    check.push_str("\tif (errors.length === before) {\n");
    for (subsetting, subsetted) in pairs {
        let scalar = model
            .native_scalar(text(subsetting.authored, "typeRef"))
            .or_else(|| {
                model
                    .entries
                    .iter()
                    .find(|one| {
                        text(one.authored, "identity") == text(subsetting.authored, "typeRef")
                    })
                    .and_then(|one| one.validation.scalar)
            });
        let name = literal(subsetting.name);
        let callback = if subsetting.collection {
            "(item, at)"
        } else {
            "(item)"
        };
        let target = literal(subsetted.name);
        let message = literal(&format!(
            "{} is not a subset of {}",
            subsetting.name, subsetted.name
        ));
        let pointer = if subsetting.collection {
            "join(join(pointer, NAME), String(at))"
        } else {
            "join(pointer, NAME)"
        }
        .replace("NAME", &name);
        writeln!(
            check,
            "\t\t{{\n\t\t\tconst subsetting = ownMember(candidate, {name});\n\t\t\tconst subsetted = ownMember(candidate, {target});\n\t\t\tconst held: readonly unknown[] = {};\n\t\t\tconst items: readonly unknown[] = {};\n\t\t\titems.forEach({callback} => {{\n\t\t\t\tif (item !== null && !held.some((other) => {})) {{\n\t\t\t\t\tfail(errors, {pointer}, CODES.SUBSET_VIOLATION, {message});\n\t\t\t\t}}\n\t\t\t}});\n\t\t}}",
            elements("subsetted", subsetted),
            elements("subsetting", subsetting),
            equal(scalar, "other", "item"),
        )
        .expect("write into String");
    }
    check.push_str("\t}\n");
}

/// Renders the transition check, the transition table and the frame checks
/// of an entry.
#[implements(
    "FR-156-AC-8",
    "FR-156-AC-9",
    "FR-156-AC-10",
    "FR-156-AC-11",
    "FR-156-AC-12",
    "FR-156-AC-17",
    "FR-156-AC-18",
    "FR-156-AC-32",
    "FR-156-AC-33",
    "FR-156-AC-34",
    "FR-156-AC-35"
)]
pub(super) fn render<'a>(output: &mut String, model: &Model<'a>, entry: &Entry<'a>) {
    let name = &entry.name;
    if let Some(machine) = machine(model, entry) {
        transitions(output, name, &machine);
    }
    if !matches!(entry.form, Form::Record { .. }) {
        return;
    }
    let Form::Record { fields, .. } = &entry.form else {
        return;
    };
    for frame in enforcement::frames(&model.types, entry.authored) {
        let operation = text(frame.operation, "name");
        let function = frame_name(entry, frame.operation);
        let compared: Vec<&Member<'_>> = frame
            .checked
            .iter()
            .filter_map(|field| {
                fields
                    .iter()
                    .find(|member| text(member.authored, "identity") == text(field, "identity"))
            })
            .collect();
        let (before, after) = if compared.is_empty() {
            ("_before", "_after")
        } else {
            ("before", "after")
        };
        writeln!(
            output,
            "/** Refuse a change to a field the frame of `{operation}` does not grant. */\nexport function {function}(\n\t{before}: {name},\n\t{after}: {name},\n): ValidationResult<{name}> {{"
        )
        .expect("write into String");
        for field in compared {
            let property = literal(field.name);
            let scalar = model
                .native_scalar(text(field.authored, "typeRef"))
                .or_else(|| {
                    model
                        .entries
                        .iter()
                        .find(|one| {
                            text(one.authored, "identity") == text(field.authored, "typeRef")
                        })
                        .and_then(|one| one.validation.scalar)
                });
            let decimal = scalar == Some("decimal");
            let same = format!("sameMember(before[{property}], after[{property}], {decimal})");
            let message = literal(&format!(
                "the field {} changed and the frame of {operation} does not grant it",
                field.name
            ));
            writeln!(
                output,
                "\tif (!({same})) {{\n\t\treturn {{ ok: false, errors: [{{ pointer: join(\"\", {property}), code: CODES.FRAME_VIOLATION, message: {message} }}] }};\n\t}}"
            )
            .expect("write into String");
        }
        writeln!(
            output,
            "\treturn {{ ok: true, value: {after}, surfaced: [] }};\n}}\n"
        )
        .expect("write into String");
    }
}

/// The helper a frame check calls for each field it compares.
pub(super) const FRAME_HELPER: &str = r#"/** Whether a field holds the same state before and after: absent, null and a value are three states, and two values are the same when their elements are equal, a decimal by numeric value. */
function sameMember(left: unknown, right: unknown, decimal: boolean): boolean {
	if (left === undefined || left === null || right === undefined || right === null) {
		return left === right;
	}
	if (!decimal) return !isUniqueCollection([left, right]);
	const before = Array.isArray(left) ? left : [left];
	const after = Array.isArray(right) ? right : [right];
	return (
		before.length === after.length &&
		before.every((item, at) => {
			const other = after[at];
			if (item === null || other === null) return item === other;
			return typeof item === "string" && typeof other === "string" && compareDecimal(item, other) === 0;
		})
	);
}

"#;

fn transitions(output: &mut String, name: &str, machine: &enforcement::Machine<'_>) {
    let state = format!("{name}State");
    let trigger = format!("{name}Trigger");
    let guarded = !machine.guards.is_empty();
    let guard = format!("{name}Guard");
    let row = if guarded {
        format!("{{ readonly to: {state}; readonly guard?: {guard} }}")
    } else {
        format!("{{ readonly to: {state} }}")
    };
    writeln!(
        output,
        "const {name}Transitions: readonly {{\n\treadonly from: {state};\n\treadonly trigger: {trigger};\n\treadonly to: {state};{}\n}}[] = [",
        if guarded {
            format!("\n\treadonly guard?: {guard};")
        } else {
            String::new()
        }
    )
    .expect("write into String");
    for step in &machine.moves {
        let guard_member = step
            .guard
            .map(|at| format!(", guard: {}", literal(&guard_key(&machine.guards[at]))))
            .unwrap_or_default();
        writeln!(
            output,
            "\t{{ from: {}, trigger: {}, to: {}{guard_member} }},",
            literal(text(step.from, "name")),
            literal(step.trigger),
            literal(text(step.to, "name")),
        )
        .expect("write into String");
    }
    output.push_str("];\n\n");
    let projection = if guarded {
        "row.guard === undefined ? { to: row.to } : { to: row.to, guard: row.guard }"
    } else {
        "{ to: row.to }"
    };
    writeln!(
        output,
        "/** The declared targets of `from` on `trigger`, in effective order. */\nexport function transitionsFrom{name}(\n\tfrom: {state},\n\ttrigger: {trigger},\n): readonly {row}[] {{\n\treturn {name}Transitions\n\t\t.filter((row) => row.from === from && row.trigger === trigger)\n\t\t.map((row) => ({projection}));\n}}\n"
    )
    .expect("write into String");
    let (hook, enabled) = if guarded {
        (
            format!("\n\tguard: (key: {guard}) => boolean,"),
            "row.guard === undefined || guard(row.guard)",
        )
    } else {
        (String::new(), "true")
    };
    writeln!(
        output,
        "/** Refuse a change of state that no declared transition makes. */\nexport function check{name}Transition(\n\tfrom: {state},\n\ttrigger: {trigger},\n\tto: {state},{hook}\n): ValidationResult<{state}> {{\n\tconst declared = transitionsFrom{name}(from, trigger).some((row) => row.to === to && ({enabled}));\n\tif (declared) return {{ ok: true, value: to, surfaced: [] }};\n\treturn {{\n\t\tok: false,\n\t\terrors: [{{ pointer: \"\", code: CODES.TRANSITION_NOT_DECLARED, message: `${{from}} -${{trigger}}-> ${{to}}` }}],\n\t}};\n}}\n"
    )
    .expect("write into String");
}

/// Whether the entry is a state machine with a generated transition check.
pub(super) fn has_machine<'a>(model: &Model<'a>, entry: &Entry<'a>) -> bool {
    machine(model, entry).is_some()
}
