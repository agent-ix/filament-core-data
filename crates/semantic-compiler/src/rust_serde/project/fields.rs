//! Maps fields from admitted IR into their checked Rust and Serde record form.

use super::{
    defaults, docs, get, list, name_error, native_scalar, text, Context, Entry, ProjectionResult,
};
use crate::enforcement::Generated;
use crate::record_presence::RecordPresence;
use crate::rust_serde::names::{self, NameCase};
use crate::rust_serde::rows::{self, FieldMapping, FieldRefusal};
use crate::rust_serde::source::{
    render_construct_record, Constraint, ConstructRecord, FrameCheck, Record, RecordField,
    StateMutation,
};
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

struct Mapped<'a> {
    node: &'a Json,
    identity: &'a str,
    identifier: String,
    docs: Vec<String>,
    mapping: FieldMapping,
    default: Option<String>,
    optional: bool,
    nullable: bool,
    collection: bool,
    element: String,
    scalar: Option<&'a str>,
    primitive: Option<&'static str>,
    decimal: Option<(u64, u64)>,
    wrapper_depth: usize,
    constraints: Vec<Constraint<'a>>,
}

#[implements("FR-160-AC-1")]
pub(super) fn operation_parameter<'a>(
    context: &Context<'a>,
    owner: &Entry<'_>,
    parameter: &'a Json,
    pointer: &str,
) -> ProjectionResult<(String, String, bool)> {
    let mapped = map(context, owner, parameter, pointer.to_owned()).map_err(|mut failure| {
        if failure.pointer == owner.pointer() {
            failure.pointer = format!("{pointer}/typeRef");
        }
        failure
    })?;
    Ok((mapped.identifier, mapped.mapping.rust_type, mapped.optional))
}

impl<'a> Mapped<'a> {
    fn declaration(&self) -> RecordField<'_> {
        RecordField {
            declaration: self.node,
            identifier: &self.identifier,
            docs: &self.docs,
            mapping: &self.mapping,
            default: self.default.as_deref(),
            optional: self.optional,
            nullable: self.nullable,
            collection: self.collection,
            element: &self.element,
            scalar: self.scalar,
            primitive: self.primitive,
            decimal: self.decimal,
            wrapper_depth: self.wrapper_depth,
            constraints: &self.constraints,
        }
    }
}

#[implements("FR-054-AC-27", "FR-054-AC-32", "FR-144-AC-13", "FR-100-AC-51")]
fn map<'a>(
    context: &Context<'a>,
    owner: &Entry<'_>,
    field: &'a Json,
    at: String,
) -> ProjectionResult<Mapped<'a>> {
    let identity = text(field, "identity");
    let wire = text(field, "name");
    let identifier = names::derive(wire, identity, NameCase::Snake)
        .map_err(|error| name_error(at.clone(), error))?;
    let bounds = get(field, "multiplicity");
    let upper = get(bounds, "upper").as_i64();
    let collection = upper.is_none_or(|upper| upper > 1);
    let optional = text(field, "presence") == "optional";
    let nullable = get(field, "nullable").as_bool() == Some(true);
    let reference = text(field, "typeRef");
    let inherited = context.types.subject(reference);
    let terminal = inherited.as_ref().map(|subject| subject.terminal);
    let scalar = inherited.as_ref().and_then(|subject| {
        get(subject.terminal, "scalar")
            .as_str()
            .or_else(|| native_scalar(subject.reference))
    });
    let decimal = terminal
        .and_then(|node| node.get("decimal"))
        .or_else(|| field.get("decimal"))
        .and_then(|policy| {
            let precision = u64::try_from(get(policy, "precision").as_i64()?).ok()?;
            let scale = u64::try_from(get(policy, "scale").as_i64()?).ok()?;
            Some((precision, scale))
        });
    let own = list(field, "constraints");
    let all = inherited
        .as_ref()
        .into_iter()
        .flat_map(|subject| subject.constraints.iter().copied())
        .chain(own);
    let integer = (scalar == Some("integer")).then(|| rows::integer_storage(all.clone()));
    let primitive = match scalar {
        Some("integer") => integer.map(|integer| integer.primitive),
        Some("float32") => Some("f32"),
        Some("number" | "float64") => Some("f64"),
        _ => None,
    };
    let inline_integer = !own.is_empty() && scalar == Some("integer");
    let element = if inline_integer {
        primitive.unwrap_or("i64").to_owned()
    } else {
        context.reference(
            reference,
            &format!("{identity}#typeRef"),
            "field typeRef",
            owner,
        )?
    };
    // An inline primitive holds no wrapper, so the type's checks read it as is.
    let generated = element.starts_with("crate::") && !element.starts_with("crate::support::");
    // An integer alias of any chain length is one newtype over the primitive.
    let mut wrapper_depth = if inline_integer {
        0
    } else if scalar == Some("integer") && generated {
        1
    } else {
        inherited.as_ref().map_or(0, |subject| subject.aliases)
    };
    if scalar != Some("integer")
        && generated
        && terminal
            .is_some_and(|node| matches!(context.types.kind(node), "scalar" | "sequence" | "map"))
    {
        wrapper_depth += 1;
    }

    let wide_native = integer.filter(|integer| {
        integer.wide && (inline_integer || native_scalar(reference) == Some("integer"))
    });
    let mapping = rows::field(&element, upper, nullable, optional, wide_native.map(|storage| storage.primitive))
        .map_err(|reason| match reason {
            FieldRefusal::UpperZero => rust_error!("UNSUPPORTED_MULTIPLICITY", at.clone(),
                format!("the field {identity} declares multiplicity.upper 0, so the member may never be present and has no Rust form serde round-trips")),
            FieldRefusal::MissingRow(key) => rust_error!("UNSUPPORTED_CONSTRUCT", at.clone(),
                format!("the field {identity} selects the unavailable mapping row {key}")),
        })?;
    let subject_kind = if scalar.is_some() {
        "scalar"
    } else {
        terminal.map_or("scalar", |node| context.types.kind(node))
    };
    let constraints = context.constraints(at.clone(), all, subject_kind, scalar)?;
    let default = if text(field, "defaultKind") == "semantic" {
        let axes = defaults::Axes {
            collection,
            nullable,
            optional,
        };
        let rendered = defaults::render(context, field, &element, scalar, primitive, axes);
        Some(rendered.ok_or_else(|| {
            let json = super::super::identity::metadata_json(get(field, "defaultValue"));
            let value = super::limit_fragment(&json);
            let rust_type = &mapping.rust_type;
            rust_error!("UNREPRESENTABLE_DEFAULT_VALUE", at,
                format!("the field {identity} declares the default {value}, which its mapped Rust type \x60{rust_type}\x60 does not admit")
            )
        })?)
    } else {
        None
    };
    Ok(Mapped {
        node: field,
        identity,
        identifier,
        docs: docs(field, identity, get(field, "unit").as_str()),
        mapping,
        default,
        optional,
        nullable,
        collection,
        element,
        scalar,
        primitive,
        decimal,
        wrapper_depth,
        constraints,
    })
}

#[implements("FR-155-AC-16", "FR-156-AC-48")]
pub(super) fn render(
    context: &Context<'_>,
    entry: &Entry<'_>,
    items: &[String],
    machine: &[String],
    mutation: Option<&StateMutation>,
    generated: &mut Generated,
) -> ProjectionResult<String> {
    let fields: Vec<_> = context
        .types
        .fields(entry.node)
        .into_iter()
        .enumerate()
        .map(|(index, field)| {
            map(
                context,
                entry,
                field,
                format!("{}/fields/{index}", entry.pointer()),
            )
        })
        .collect::<Result<_, _>>()?;
    let immutable = context
        .types
        .declaration(entry.node)
        .is_some_and(|declaration| declaration.immutable);
    let state_field = get(entry.node, "stateField")
        .as_str()
        .and_then(|identity| fields.iter().find(|field| field.identity == identity))
        .map(|field| field.identifier.as_str());
    let frames = frame_checks(context, entry, generated)?;
    let getter_frame_claims = frames
        .iter()
        .filter(|frame| state_field == Some(frame.function.as_str()))
        .map(|frame| (frame.function.as_str(), frame.identity.as_str()));
    let claims = fields
        .iter()
        .map(|field| (field.identifier.as_str(), field.identity))
        .chain(
            (immutable || state_field.is_some())
                .then_some([
                    (
                        "try_new",
                        "ix://agent-ix/filament-core-data/rust-backend/reserved/try_new",
                    ),
                    (
                        "validate",
                        "ix://agent-ix/filament-core-data/rust-backend/reserved/validate",
                    ),
                ])
                .into_iter()
                .flatten(),
        )
        .chain(
            mutation
                .is_some()
                .then_some([
                    (
                        "try_transition",
                        "ix://agent-ix/filament-core-data/rust-backend/reserved/try_transition",
                    ),
                    (
                        "check_transition",
                        "ix://agent-ix/filament-core-data/rust-backend/reserved/check_transition",
                    ),
                    (
                        "transitions_from",
                        "ix://agent-ix/filament-core-data/rust-backend/reserved/transitions_from",
                    ),
                ])
                .into_iter()
                .flatten(),
        )
        .chain(getter_frame_claims);
    if let Some(collision) = names::collisions(claims).first() {
        return Err(rust_error!(
            "NAME_COLLISION",
            entry.pointer(),
            format!(
                "the member name {} is claimed by {} and {}",
                collision.identifier, collision.first, collision.second
            )
        ));
    }

    let identity_fields = identifies(&context.types, entry).then(|| {
        list(entry.node, "identityFields")
            .iter()
            .filter_map(Json::as_str)
            .map(|reference| {
                fields
                    .iter()
                    .find(|field| field.identity == reference)
                    .map_or(reference, |field| text(field.node, "name"))
            })
            .collect::<Vec<_>>()
    });
    let abstract_record = get(entry.node, "abstract").as_bool() == Some(true);
    let identity_members = identity_fields
        .as_ref()
        .map(|names| {
            names
                .iter()
                .filter_map(|identity| {
                    fields
                        .iter()
                        .find(|field| text(field.node, "name") == *identity)
                        .map(|field| field.identifier.as_str())
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let record_presence = RecordPresence::from_type(entry.node).map_err(|detail| {
        rust_error!(
            "UNSUPPORTED_CONSTRUCT_SHAPE",
            entry.pointer(),
            format!("the required record-presence extension cannot be enforced: {detail}")
        )
    })?;
    if !abstract_record {
        for field in fields
            .iter()
            .filter(|field| identity_members.contains(&field.identifier.as_str()))
        {
            if field.nullable || hash_path(context, text(field.node, "typeRef")).is_none() {
                return Err(rust_error!("UNSUPPORTED_CONSTRUCT", entry.pointer(),
                    format!("the identity field {} of {} maps to \x60{}\x60, which has no Eq and Hash, so instances cannot compare by identity", field.identity, entry.identity, field.mapping.rust_type)));
            }
        }
    }
    let implementations = if abstract_record {
        Vec::new()
    } else {
        abstract_traits(context, entry, &fields)?
    };
    let subsets: Vec<(String, String)> = if abstract_record {
        Vec::new()
    } else {
        crate::enforcement::subset_checks(&context.types, entry.node)
            .iter()
            .map(|check| {
                (
                    text(check.subsetting, "identity").to_owned(),
                    text(check.subsetted, "identity").to_owned(),
                )
            })
            .collect()
    };
    let fields = fields.iter().map(Mapped::declaration).collect::<Vec<_>>();

    Ok(render_construct_record(
        &Record {
            identity: entry.identity,
            display_name: entry.display_name,
            name: &entry.name,
            module_name: &entry.module,
            constant: &entry.constant,
            unknown_policy: text(entry.node, "unknownPolicy"),
            docs: &entry.docs,
            fields: &fields,
            identity_members: &identity_members,
            identity_fields: identity_fields.as_deref(),
            record_presence,
        },
        ConstructRecord {
            members: items,
            immutable,
            abstract_record,
            implementations: &implementations,
            subsets: &subsets,
            frames: &frames,
            methods: machine,
            state_field,
            mutation,
        },
    ))
}

#[implements("FR-054-AC-18", "FR-142-AC-7")]
fn identifies<'a>(types: &crate::rust_serde::model::Types<'a>, entry: &Entry<'a>) -> bool {
    types.declaration(entry.node).is_some_and(|declaration| {
        declaration.identity == agent_ix_semantic_ir::vocabulary::Identity::Identified
    })
}

fn hash_path<'a>(context: &Context<'a>, reference: &'a str) -> Option<Vec<&'a str>> {
    let supports_hash = |scalar| {
        matches!(
            scalar,
            "boolean" | "integer" | "string" | "date" | "datetime" | "duration" | "uuid"
        )
    };
    let mut path = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    let mut current = reference;
    while seen.insert(current) {
        path.push(current);
        if let Some(native) = native_scalar(current) {
            return supports_hash(native).then_some(path);
        }
        let declaration = context.entry(current)?;
        current = match declaration.rendering {
            "alias" => text(declaration.node, "target"),
            "sequence" => text(declaration.node, "items"),
            "map" => text(declaration.node, "values"),
            "reference" => return Some(path),
            "scalar" => return supports_hash(text(declaration.node, "scalar")).then_some(path),
            _ => return None,
        };
    }
    None
}

pub(super) fn identity_hash<'a>(context: &Context<'a>) -> std::collections::BTreeSet<&'a str> {
    let mut result = std::collections::BTreeSet::new();
    for entry in &context.entries {
        if !identifies(&context.types, entry) || get(entry.node, "abstract").as_bool() == Some(true)
        {
            continue;
        }
        for identity in list(entry.node, "identityFields")
            .iter()
            .filter_map(Json::as_str)
        {
            if let Some(field) = context
                .types
                .fields(entry.node)
                .into_iter()
                .find(|field| text(field, "identity") == identity)
            {
                if let Some(path) = hash_path(context, text(field, "typeRef")) {
                    result.extend(path);
                }
            }
        }
    }
    result
}

fn abstract_traits(
    context: &Context<'_>,
    owner: &Entry<'_>,
    fields: &[Mapped<'_>],
) -> ProjectionResult<Vec<String>> {
    let mut output = Vec::new();
    for parent in context.types.ancestors(owner.node) {
        if get(parent, "abstract").as_bool() != Some(true) {
            continue;
        }
        let identity = text(parent, "identity");
        let Some(supertype) = context.entry(identity) else {
            continue;
        };
        let inherited = context.types.fields(parent);
        let header = format!(
            "impl crate::types::{}::{} for {}",
            supertype.module, supertype.name, owner.name
        );
        if inherited.is_empty() {
            output.push(format!("{header} {{}}"));
            output.push(String::new());
            continue;
        }
        output.push(format!("{header} {{"));
        for (index, inherited) in inherited.into_iter().enumerate() {
            if index > 0 {
                output.push(String::new());
            }
            let declared = map(
                context,
                supertype,
                inherited,
                format!("{}/fields/{index}", supertype.pointer()),
            )?;
            let wire = text(inherited, "name");
            let own = fields.iter().find(|field| text(field.node, "name") == wire);
            let Some(own) = own.filter(|own| own.mapping.rust_type == declared.mapping.rust_type)
            else {
                return Err(rust_error!("UNSUPPORTED_CONSTRUCT", owner.pointer(),
                    format!("the field {wire} of {} does not map to \x60{}\x60, the type the abstract supertype {identity} reads it as", owner.identity, declared.mapping.rust_type),
                ));
            };
            output.push(format!(
                "    fn {}(&self) -> &{} {{",
                own.identifier, own.mapping.rust_type
            ));
            output.push(format!("        &self.{}", own.identifier));
            output.push("    }".to_owned());
        }
        output.push("}".to_owned());
        output.push(String::new());
    }
    Ok(output)
}

/// The receiver frame checks of a record, one per operation that declares a
/// frame, named for the operation.
#[implements("FR-156-AC-17", "FR-156-AC-19")]
fn frame_checks(
    context: &Context<'_>,
    entry: &Entry<'_>,
    generated: &mut Generated,
) -> ProjectionResult<Vec<FrameCheck>> {
    let operations = list(entry.node, "operations");
    let mut checks = Vec::new();
    for frame in crate::enforcement::frames(&context.types, entry.node) {
        let operation = text(frame.operation, "name");
        let identity = text(frame.operation, "identity");
        let snake = names::derive(operation, identity, NameCase::Snake)
            .map_err(|error| name_error(entry.pointer(), error))?;
        let function = format!("check_{snake}_frame");
        if let Some(position) = operations
            .iter()
            .position(|candidate| std::ptr::eq(candidate, frame.operation))
        {
            generated.frame(
                entry.index,
                position,
                &format!("{}::{function}", entry.name),
            );
        }
        checks.push(FrameCheck {
            function,
            identity: identity.to_owned(),
            operation: operation.to_owned(),
            fields: frame
                .checked
                .iter()
                .map(|field| text(field, "identity").to_owned())
                .collect(),
        });
    }
    let claims = checks
        .iter()
        .map(|check| (check.function.as_str(), check.identity.as_str()));
    if let Some(collision) = names::collisions(claims).first() {
        return Err(rust_error!(
            "NAME_COLLISION",
            entry.pointer(),
            format!(
                "the frame check name {} is claimed by {} and {}",
                collision.identifier, collision.first, collision.second
            )
        ));
    }
    Ok(checks)
}
