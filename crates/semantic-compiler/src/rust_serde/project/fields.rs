//! Maps fields from admitted IR into their checked Rust and Serde record form.

use super::{defaults, docs, get, list, name_error, native_scalar, text, Context, Entry};
use crate::rust_serde::names::{self, NameCase};
use crate::rust_serde::rows::{self, FieldMapping, FieldRefusal};
use crate::rust_serde::source::{render_record, Constraint, Record, RecordField};
use agent_ix_semantic_ir::diag::Located;
use agent_ix_semantic_ir::json::Json;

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
    wrapper_depth: usize,
    constraints: Vec<Constraint<'a>>,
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
            wrapper_depth: self.wrapper_depth,
            constraints: &self.constraints,
        }
    }
}

fn map<'a>(
    context: &Context<'a>,
    owner: &Entry<'_>,
    field: &'a Json,
    index: usize,
) -> Result<Mapped<'a>, Located> {
    let identity = text(field, "identity");
    let wire = text(field, "name");
    let at = format!("{}/fields/{index}", owner.pointer());
    let identifier = names::derive(wire, identity, NameCase::Snake)
        .map_err(|error| name_error(field, at.clone(), error))?;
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
    let element = if !own.is_empty() && scalar == Some("integer") {
        primitive.unwrap_or("i64").to_owned()
    } else {
        context.reference(
            reference,
            &format!("{identity}#typeRef"),
            "field typeRef",
            owner,
        )?
    };
    let mut wrapper_depth = inherited.as_ref().map_or(0, |subject| subject.aliases);
    if terminal.is_some_and(|node| context.types.kind(node) == "scalar")
        && element.starts_with("crate::")
        && !element.starts_with("crate::support::")
    {
        wrapper_depth = if scalar == Some("integer") {
            1
        } else {
            wrapper_depth + 1
        };
    }

    let wide_native =
        integer.filter(|integer| integer.wide && native_scalar(reference) == Some("integer"));
    let mapping = rows::field(&element, upper, nullable, optional, wide_native.map(|storage| storage.primitive))
        .map_err(|reason| match reason {
            FieldRefusal::UpperZero => rust_error!("UNSUPPORTED_MULTIPLICITY", field, at.clone(),
                format!("the field {identity} declares multiplicity.upper 0, so the member may never be present and has no Rust form serde round-trips")),
            FieldRefusal::MissingRow(key) => rust_error!("UNSUPPORTED_CONSTRUCT", field, at.clone(),
                format!("the field {identity} selects the unavailable mapping row {key}")),
        })?;
    let subject_kind = if scalar.is_some() {
        "scalar"
    } else {
        terminal.map_or("scalar", |node| context.types.kind(node))
    };
    let constraints = context.constraints(field, at.clone(), all, subject_kind, scalar)?;
    let default = if text(field, "defaultKind") == "semantic" {
        Some(defaults::render(context, field, &element, scalar, primitive, collection, nullable, optional).ok_or_else(|| {
            let value = super::limit_fragment(&super::super::identity::metadata_json(get(field, "defaultValue")));
            rust_error!("UNREPRESENTABLE_DEFAULT_VALUE", field, at,
                    format!("the field {identity} declares the default {value}, which its mapped Rust type \x60{}\x60 does not admit", mapping.rust_type))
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
        wrapper_depth,
        constraints,
    })
}

pub(super) fn render(context: &Context<'_>, entry: &Entry<'_>) -> Result<String, Located> {
    let fields: Vec<_> = list(entry.node, "fields")
        .iter()
        .enumerate()
        .map(|(index, field)| map(context, entry, field, index))
        .collect::<Result<_, _>>()?;
    let claims = fields
        .iter()
        .map(|field| (field.identifier.as_str(), field.identity));
    if let Some(collision) = names::collisions(claims).first() {
        return Err(rust_error!(
            "NAME_COLLISION",
            entry.node,
            entry.pointer(),
            format!(
                "the member name {} is claimed by {} and {}",
                collision.identifier, collision.first, collision.second
            )
        ));
    }

    let identity_fields = (entry.kind == "entity").then(|| {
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
    let fields = fields.iter().map(Mapped::declaration).collect::<Vec<_>>();

    Ok(render_record(&Record {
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
    }))
}
