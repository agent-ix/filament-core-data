use std::fmt::Write;

use crate::record_presence::RecordPresence;
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

use super::{
    constraints, constraints_with_unique, emit_constraints, guard, js_value, literal,
    number_operand, ConstraintDomain, Entry, IntegerBounds, Subject, Targets, Unsupported,
};
use crate::typescript::model::{text, Member, Variant};

pub(super) fn alias<'a>(
    entry: &Entry<'a>,
    targets: &Targets<'_, 'a>,
    prepare: &mut String,
    check: &mut String,
) -> Result<(), Unsupported<'a>> {
    let subject = targets.subject(text(entry.authored, "target"), entry.authored)?;
    let prepared = subject.prepare("value");
    let checked = subject.check("candidate", "pointer", "errors", "surfaced");
    writeln!(prepare, "\treturn {prepared};").expect("write into String");
    writeln!(check, "\tif (!{checked}) return false;").expect("write into String");
    constraints(check, entry)
}

pub(super) fn sequence<'a>(
    entry: &Entry<'a>,
    targets: &Targets<'_, 'a>,
    prepare: &mut String,
    check: &mut String,
) -> Result<(), Unsupported<'a>> {
    let subject = targets.subject(text(entry.authored, "items"), entry.authored)?;
    if matches!(subject, Subject::Named(..)) {
        prepare.push_str("\tif (!Array.isArray(value)) return value;\n");
        let prepared = subject.prepare("member");
        writeln!(prepare, "\treturn value.map((member) => {prepared});")
            .expect("write into String");
    }
    guard(
        check,
        "Array.isArray(candidate)",
        "NOT_AN_ARRAY",
        "the value is not an array",
    );
    let checked = subject.check(
        "candidate[index]",
        "join(pointer, String(index))",
        "errors",
        "surfaced",
    );
    writeln!(
        check,
        "\tfor (let index = 0; index < candidate.length; index += 1) {{\n\t\t{checked};\n\t}}"
    )
    .expect("write into String");
    constraints_with_unique(check, entry, &uniqueness(&subject))
}

pub(super) fn map<'a>(
    entry: &Entry<'a>,
    targets: &Targets<'_, 'a>,
    prepare: &mut String,
    check: &mut String,
) -> Result<(), Unsupported<'a>> {
    let subject = targets.subject(text(entry.authored, "values"), entry.authored)?;
    prepare.push_str(concat!(
        "\tif (!isPlainObject(value)) return value;\n",
        "\tconst out: Record<string, unknown> = Object.create(null);\n",
        "\tlet accessor = false;\n",
        "\tfor (const key of ownKeys(value)) {\n",
        "\t\tconst member = ownMember(value, key);\n",
        "\t\tif (member.state === \"accessor\") {\n",
        "\t\t\tcopyAccessor(out, value, key);\n",
        "\t\t\taccessor = true;\n",
        "\t\t\tcontinue;\n",
        "\t\t}\n",
        "\t\tif (member.state !== \"value\") continue;\n",
    ));
    let prepared = subject.prepare("member.value");
    writeln!(
        prepare,
        "\t\tout[key] = {prepared};\n\t}}\n\treturn accessor ? out : {{ ...out }};"
    )
    .expect("write into String");
    guard(
        check,
        "isPlainObject(candidate)",
        "NOT_AN_OBJECT",
        "the value is not an object",
    );
    check.push_str(concat!(
        "\tfor (const key of ownKeys(candidate)) {\n",
        "\t\tconst member = ownMember(candidate, key);\n",
        "\t\tif (member.state === \"accessor\") {\n",
        "\t\t\tfail(errors, join(pointer, key), CODES.ACCESSOR_MEMBER, \"the member is an accessor and is not read\");\n",
        "\t\t\tcontinue;\n",
        "\t\t}\n",
    ));
    let checked = subject.check("member.value", "join(pointer, key)", "errors", "surfaced");
    writeln!(check, "\t\t{checked};\n\t}}").expect("write into String");
    constraints(check, entry)
}

pub(super) fn union<'a>(
    entry: &Entry<'a>,
    variants: &[Variant<'a>],
    untagged: bool,
    targets: &Targets<'_, 'a>,
    prepare: &mut String,
    check: &mut String,
) -> Result<(), Unsupported<'a>> {
    if untagged {
        for identity in variants.iter().filter_map(|variant| variant.type_ref) {
            let subject = targets.subject(identity, entry.authored)?;
            if matches!(subject, Subject::Named(..)) {
                let prepared = subject.prepare("value");
                let trial = subject.check("value", "\"\"", "[]", "[]");
                writeln!(prepare, "\tif ({trial}) return {prepared};").expect("write into String");
            }
            let trial = subject.check("candidate", "pointer", "[]", "surfaced");
            writeln!(check, "\tif ({trial}) return true;").expect("write into String");
        }
        prepare.push_str("\treturn value;\n");
        check.push_str("\tfail(errors, pointer, CODES.SHAPE_MISMATCH, \"the value matches no declared union branch\");\n\treturn false;\n");
        return Ok(());
    }

    let with_payload = variants.iter().any(|variant| variant.type_ref.is_some());
    if with_payload {
        prepare.push_str(concat!(
            "\tif (!isPlainObject(value)) return value;\n",
            "\tconst tag = ownMember(value, \"kind\");\n",
            "\tconst payload = ownMember(value, \"value\");\n",
            "\tif (tag.state !== \"value\" || payload.state !== \"value\") return value;\n",
            "\tswitch (tag.value) {\n",
        ));
    }
    guard(
        check,
        "isPlainObject(candidate)",
        "NOT_AN_OBJECT",
        "the value is not an object",
    );
    check.push_str(concat!(
        "\tconst tag = ownMember(candidate, \"kind\");\n",
        "\tif (tag.state !== \"value\" || typeof tag.value !== \"string\") {\n",
        "\t\tfail(errors, pointer, CODES.MISSING_DISCRIMINANT, \"the discriminant is absent or is not a string\");\n",
        "\t\treturn false;\n",
        "\t}\n\tswitch (tag.value) {\n",
    ));
    for variant in variants {
        let tag = literal(variant.name);
        writeln!(check, "\t\tcase {tag}: {{").expect("write into String");
        let allowed = if variant.type_ref.is_some() {
            "key === \"kind\" || key === \"value\""
        } else {
            "key === \"kind\""
        };
        writeln!(check, "\t\t\tfor (const key of ownKeys(candidate)) {{\n\t\t\t\tif ({allowed}) continue;\n\t\t\t\tfail(errors, join(pointer, key), CODES.UNKNOWN_MEMBER, \"the member is not declared by this union variant\");\n\t\t\t}}").expect("write into String");
        if let Some(identity) = variant.type_ref {
            let subject = targets.subject(identity, entry.authored)?;
            let prepared = subject.prepare("payload.value");
            writeln!(prepare, "\t\tcase {tag}: {{\n\t\t\tconst out: Record<string, unknown> = {{}};\n\t\t\tcopyAccessor(out, value, \"kind\");\n\t\t\tfor (const key of ownKeys(value)) {{\n\t\t\t\tif (key !== \"kind\" && key !== \"value\") copyAccessor(out, value, key);\n\t\t\t}}\n\t\t\tout.value = {prepared};\n\t\t\treturn out;\n\t\t}}").expect("write into String");
            check.push_str(concat!(
                "\t\t\tconst payload = ownMember(candidate, \"value\");\n",
                "\t\t\tif (payload.state !== \"value\") {\n",
                "\t\t\t\tfail(errors, join(pointer, \"value\"), CODES.MISSING_REQUIRED, \"the variant payload is absent\");\n",
                "\t\t\t\tbreak;\n",
                "\t\t\t}\n",
            ));
            let checked = subject.check(
                "payload.value",
                "join(pointer, \"value\")",
                "errors",
                "surfaced",
            );
            writeln!(check, "\t\t\t{checked};").expect("write into String");
        }
        check.push_str("\t\t\tbreak;\n\t\t}\n");
    }
    check.push_str("\t\tdefault:\n\t\t\tfail(errors, pointer, CODES.NOT_A_DECLARED_VARIANT, \"the discriminant names no declared variant\");\n\t}\n");
    if with_payload {
        prepare.push_str("\t\tdefault:\n\t\t\treturn value;\n\t}\n");
    }
    Ok(())
}

#[implements("FR-155-AC-16")]
pub(super) fn record<'a>(
    entry: &Entry<'a>,
    fields: &[Member<'a>],
    targets: &Targets<'_, 'a>,
    prepare: &mut String,
    check: &mut String,
) -> Result<(), Unsupported<'a>> {
    prepare.push_str(concat!(
        "\tif (!isPlainObject(value)) return value;\n",
        "\tconst out: Record<string, unknown> = Object.create(null);\n",
        "\tlet accessor = false;\n",
    ));
    guard(
        check,
        "isPlainObject(candidate)",
        "NOT_AN_OBJECT",
        "the value is not an object",
    );
    for field in fields {
        let subject = targets.subject(text(field.authored, "typeRef"), field.authored)?;
        prepare_field(prepare, field, &subject);
        check_field(check, field, &subject)?;
    }
    let names = fields
        .iter()
        .map(|field| literal(field.name))
        .collect::<Vec<_>>()
        .join(", ");
    writeln!(prepare, "\tconst declared: readonly string[] = [{names}];")
        .expect("write into String");
    let policy = text(entry.authored, "unknownPolicy");
    if matches!(policy, "preserve" | "surface") {
        prepare.push_str(concat!(
            "\tconst carried: Record<string, unknown> = Object.create(null);\n",
            "\tlet carriedAny = false;\n",
            "\tfor (const key of ownKeys(value)) {\n",
            "\t\tif (declared.includes(key)) continue;\n",
            "\t\tconst member = ownMember(value, key);\n",
            "\t\tif (member.state !== \"value\") continue;\n",
            "\t\tcarried[key] = member.value;\n",
            "\t\tcarriedAny = true;\n",
            "\t}\n",
            "\tif (carriedAny) out[\"__unknown\"] = carried;\n",
        ));
    } else {
        prepare.push_str(concat!(
            "\tfor (const key of ownKeys(value)) {\n",
            "\t\tif (declared.includes(key)) continue;\n",
            "\t\tconst member = ownMember(value, key);\n",
            "\t\tif (member.state === \"value\") out[key] = member.value;\n",
            "\t\telse if (member.state === \"accessor\") {\n",
            "\t\t\tcopyAccessor(out, value, key);\n",
            "\t\t\taccessor = true;\n",
            "\t\t}\n",
            "\t}\n",
        ));
    }
    prepare.push_str("\treturn accessor ? out : { ...out };\n");
    if policy == "reject" {
        writeln!(check, "\tconst declared: readonly string[] = [{names}];\n\tfor (const key of ownKeys(candidate)) {{\n\t\tif (!declared.includes(key)) fail(errors, join(pointer, key), CODES.UNKNOWN_MEMBER, \"the member is not declared and this record rejects unknown members\");\n\t}}").expect("write into String");
    } else if policy == "surface" {
        check.push_str(concat!(
            "\tconst carried = ownMember(candidate, \"__unknown\");\n",
            "\tif (carried.state === \"value\" && isPlainObject(carried.value)) {\n",
            "\t\tfor (const key of ownKeys(carried.value)) {\n",
            "\t\t\tfail(surfaced, join(pointer, key), CODES.UNKNOWN_MEMBER_SURFACED, \"the member is not declared and this record surfaces unknown members\");\n",
            "\t\t}\n\t}\n",
        ));
    }
    constraints(check, entry)?;
    super::super::structural::subsets(check, targets.model, entry, fields);
    let presence = RecordPresence::from_type(entry.authored).map_err(|_| Unsupported {
        identity: text(entry.authored, "identity"),
        feature: "unsupported required record-presence extension",
    })?;
    if let Some(presence) = presence {
        let expression = presence.typescript_expression();
        writeln!(
            check,
            "\tif (!({expression})) fail(errors, pointer, CODES.SHAPE_MISMATCH, \"the record-level member-presence clauses are not satisfied\");"
        )
        .expect("write into String");
    }
    Ok(())
}

fn prepare_field(output: &mut String, field: &Member<'_>, subject: &Subject<'_, '_>) {
    let member = literal(field.name);
    writeln!(output, "\t{{\n\t\tconst member = ownMember(value, {member});\n\t\tif (member.state === \"value\") {{").expect("write into String");
    if matches!(subject, Subject::Native { .. }) {
        writeln!(output, "\t\t\tout[{member}] = member.value;").expect("write into String");
    } else if field.collection {
        let prepared = subject.prepare("value");
        writeln!(output, "\t\t\tout[{member}] = Array.isArray(member.value) ? member.value.map((value) => {prepared}) : member.value;").expect("write into String");
    } else {
        let prepared = subject.prepare("member.value");
        writeln!(
            output,
            "\t\t\tout[{member}] = member.value === null ? member.value : {prepared};"
        )
        .expect("write into String");
    }
    if text(field.authored, "defaultKind") == "semantic" {
        let default = field.authored.get("defaultValue").unwrap_or(&crate::NULL);
        let safe = subject.scalar() == Some("integer")
            && !field.local.as_ref().map_or_else(
                || matches!(subject, Subject::Named(entry, _) if entry.validation.wide()),
                |local| local.rules.wide(),
            );
        let default = &crate::enforcement::at_scale(default, subject.decimal_scale());
        let rendered = if safe {
            match default.as_array() {
                Some(values) => format!(
                    "[{}]",
                    values
                        .iter()
                        .map(|value| number_operand(value).unwrap_or_else(|| js_value(value)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None => number_operand(default).unwrap_or_else(|| js_value(default)),
            }
        } else {
            js_value(default)
        };
        writeln!(
            output,
            "\t\t}} else if (member.state === \"absent\") {{\n\t\t\tout[{member}] = {rendered};"
        )
        .expect("write into String");
    }
    writeln!(output, "\t\t}} else if (member.state === \"accessor\") {{\n\t\t\tcopyAccessor(out, value, {member});\n\t\t\taccessor = true;\n\t\t}}\n\t}}").expect("write into String");
}

fn check_field<'a>(
    output: &mut String,
    field: &Member<'a>,
    subject: &Subject<'_, '_>,
) -> Result<(), Unsupported<'a>> {
    let member = literal(field.name);
    writeln!(output, "\t{{\n\t\tconst member = ownMember(candidate, {member});\n\t\tconst at = join(pointer, {member});").expect("write into String");
    output.push_str(concat!(
        "\t\tif (member.state === \"accessor\") {\n",
        "\t\t\tfail(errors, at, CODES.ACCESSOR_MEMBER, \"the member is an accessor and is not read\");\n",
        "\t\t} else if (member.state === \"absent\") {\n",
    ));
    if !field.optional {
        output.push_str(
            "\t\t\tfail(errors, at, CODES.MISSING_REQUIRED, \"the property is absent\");\n",
        );
    }
    output.push_str(concat!(
        "\t\t} else if (member.value === undefined) {\n",
        "\t\t\tfail(errors, at, CODES.EXPLICIT_UNDEFINED, \"the property is present with the value undefined\");\n",
        "\t\t} else if (member.value === null) {\n",
    ));
    if !field.nullable {
        output.push_str("\t\t\tfail(errors, at, CODES.NULL_NOT_PERMITTED, \"the property is null and the field is not nullable\");\n");
    }
    output.push_str("\t\t} else {\n");
    if field.collection {
        output.push_str(concat!(
            "\t\t\tif (!Array.isArray(member.value)) {\n",
            "\t\t\t\tfail(errors, at, CODES.NOT_AN_ARRAY, \"the value is not an array\");\n",
            "\t\t\t} else {\n",
        ));
        let bounds = field.authored.get("multiplicity").unwrap_or(&crate::NULL);
        if let Some(lower) = bounds
            .get("lower")
            .and_then(Json::as_i64)
            .filter(|bound| *bound > 0)
        {
            writeln!(output, "\t\t\t\tif (member.value.length < {lower}) fail(errors, at, CODES.COLLECTION_TOO_SHORT, \"the collection is shorter than its declared lower bound\");").expect("write into String");
        }
        if let Some(upper) = bounds.get("upper").and_then(Json::as_i64) {
            writeln!(output, "\t\t\t\tif (member.value.length > {upper}) fail(errors, at, CODES.COLLECTION_TOO_LONG, \"the collection is longer than its declared upper bound\");").expect("write into String");
        }
        if bounds.get("unique").and_then(Json::as_bool) == Some(true) {
            let check = uniqueness(subject);
            writeln!(output, "\t\t\t\tif (!{check}(member.value)) fail(errors, at, CODES.COLLECTION_NOT_UNIQUE, \"two members share a canonical form\");").expect("write into String");
        }
        output.push_str("\t\t\t\tfor (let index = 0; index < member.value.length; index += 1) {\n");
        check_atom(
            output,
            field,
            subject,
            "member.value[index]",
            "join(at, String(index))",
            "\t\t\t\t\t",
        )?;
        output.push_str("\t\t\t\t}\n\t\t\t}\n");
    } else {
        check_atom(output, field, subject, "member.value", "at", "\t\t\t")?;
    }
    output.push_str("\t\t}\n\t}\n");
    Ok(())
}

#[implements("FR-066-AC-36")]
fn check_atom<'a>(
    output: &mut String,
    field: &Member<'a>,
    subject: &Subject<'_, '_>,
    value: &str,
    pointer: &str,
    indent: &str,
) -> Result<(), Unsupported<'a>> {
    let checked = subject.check(value, pointer, "errors", "surfaced");
    let Some(local) = field.local.as_ref() else {
        writeln!(output, "{indent}{checked};").expect("write into String");
        return Ok(());
    };
    let wide = local.rules.wide();
    let scalar = local.rules.scalar.unwrap_or_default();
    let domain = ConstraintDomain {
        kind: local.kind,
        scalar,
        wide,
        uniqueness: &uniqueness(subject),
        native_field: matches!(subject, Subject::Native { .. }),
    };
    if local.own_wire {
        let bounds = local
            .rules
            .bounds
            .as_ref()
            .expect("integer only changes scalar wire");
        let shape = if wide {
            "typeof candidate === \"string\" && /^(0|-?[1-9][0-9]*)$/.test(candidate)"
        } else {
            "typeof candidate === \"number\" && Number.isSafeInteger(candidate)"
        };
        writeln!(output, "{indent}{{\n{indent}\tconst candidate = {value};\n{indent}\tif (!({shape})) {{\n{indent}\t\tfail(errors, {pointer}, CODES.NOT_AN_INTEGER, \"the integer wire value has the wrong type\");\n{indent}\t}} else {{").expect("write into String");
        if wide {
            for (implicit, comparison, bound) in [
                (bounds.lower.is_none(), "<", -IntegerBounds::SAFE),
                (bounds.upper.is_none(), ">", IntegerBounds::SAFE),
            ] {
                if implicit {
                    writeln!(output, "{indent}\t\tif (BigInt(candidate) {comparison} BigInt(\"{bound}\")) fail(errors, {pointer}, CODES.INTEGER_OUT_OF_SAFE_RANGE, \"the integer is outside its effective range\");").expect("write into String");
                }
            }
        }
        emit_constraints(
            output,
            &local.rules.constraints,
            domain,
            &format!("{indent}\t\t"),
            pointer,
        )?;
        writeln!(output, "{indent}\t}}\n{indent}}}").expect("write into String");
    } else {
        let narrow = match (local.kind, scalar, wide) {
            ("sequence", _, _) => "Array.isArray(candidate)",
            ("map", _, _) => "isPlainObject(candidate)",
            (_, "integer", true) => "typeof candidate === \"string\"",
            (_, "integer" | "float32" | "float64", _) => "typeof candidate === \"number\"",
            (_, "boolean", _) => "typeof candidate === \"boolean\"",
            (_, "any" | "", _) => "true",
            _ => "typeof candidate === \"string\"",
        };
        writeln!(output, "{indent}if ({checked}) {{\n{indent}\tconst candidate = {value};\n{indent}\tif ({narrow}) {{").expect("write into String");
        emit_constraints(
            output,
            &local.rules.constraints,
            domain,
            &format!("{indent}\t\t"),
            pointer,
        )?;
        writeln!(output, "{indent}\t}}\n{indent}}}").expect("write into String");
    }
    Ok(())
}

fn uniqueness(subject: &Subject<'_, '_>) -> String {
    match subject.scalar() {
        Some("float32") => "isUniqueFloat32Collection".to_owned(),
        Some("decimal") => "isUniqueDecimalCollection".to_owned(),
        _ => match subject {
            Subject::Named(_, Some(by_value)) => by_value.clone(),
            _ => "isUniqueCollection".to_owned(),
        },
    }
}
