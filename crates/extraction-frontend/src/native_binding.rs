//! Lower the binding cells of a native value type through Quire's locators.

use agent_ix_semantic_ir::vocabulary::Shape;
use ix_trace_rs::implements;
use quire_rs::evaluate_assert;
use quire_rs::extract::locator::{eval_locator_located, Locator, LocatorPrimitive};
use serde_json::{Map, Value};

use crate::bundle::{Document, ObjectType};
use crate::constructs::refusal;
use crate::lower::{
    diagnostic_code, ArtifactContext, ConstraintNode, LowerError, Origin, TypeDefinition,
};
use crate::scalars::KernelScalar;

const VALUE_TYPE_MEANING: &str = "filament.meaning.model.value-type/v1";

#[implements("FR-143-AC-13")]
pub(crate) fn lower_native_binding(
    document: &Document,
    object_type: &ObjectType,
    definition: &mut TypeDefinition,
    ctx: &ArtifactContext<'_>,
) -> Result<(), LowerError> {
    let Some(construct) = ctx.construct.filter(|construct| {
        let declaration = &construct.declaration;
        declaration.shape == Shape::Record && declaration.meaning == VALUE_TYPE_MEANING
    }) else {
        return Ok(());
    };

    let blocked = |reason, locus| {
        LowerError::Blocked(vec![refusal(
            ctx.id,
            ctx.path,
            &construct.kind.name,
            reason,
            locus,
        )])
    };
    let (native, native_line) = binding_cell(document, object_type, "native_type")
        .ok_or_else(|| blocked("it requires one native type binding cell", ctx.head()))?;
    let locus = ctx.at(native_line, 1);
    let (constraint, constraint_line) = binding_cell(document, object_type, "constraint")
        .ok_or_else(|| {
            blocked(
                "it requires one native binding constraint cell",
                locus.clone(),
            )
        })?;
    if constraint_line != native_line {
        return Err(blocked("its binding cells must be on the same row", locus));
    }

    match (native.as_str(), constraint.as_str()) {
        ("Boolean", "none") => {
            definition.target = Some(KernelScalar::Boolean.native_type_ref());
        }
        ("Integer", "none") => {
            definition.target = Some(KernelScalar::Integer.native_type_ref());
        }
        ("Int", bounds) => {
            let bounds = bounds
                .strip_prefix('[')
                .and_then(|bounds| bounds.strip_suffix(']'))
                .and_then(|bounds| bounds.split_once(','));
            let Some((lower, upper)) =
                bounds.filter(|(lo, hi)| canonical_integer(lo) && canonical_integer(hi))
            else {
                return Err(blocked(
                    "its Int binding must give canonical bounds [lo,hi]",
                    locus,
                ));
            };
            definition.scalar = Some("integer".to_owned());
            for (keyword, value) in [("min", lower), ("max", upper)] {
                let identity = ctx
                    .package
                    .type_constraint_identity(ctx.id, keyword)
                    .map_err(|error| LowerError::Blocked(vec![error.diagnostic(locus.clone())]))?;
                definition.constraints.push(ConstraintNode {
                    identity,
                    keyword: keyword.to_owned(),
                    operands: Map::from_iter([(
                        "value".to_owned(),
                        Value::String(value.to_owned()),
                    )]),
                    applies_to: definition.identity.clone(),
                    diagnostic_code: diagnostic_code(ctx.package, ctx.display_name, "", keyword),
                    origin: Origin::Source(locus.clone()),
                });
            }
        }
        _ => {
            return Err(blocked(
                "its native binding is invalid or unsupported",
                locus,
            ))
        }
    }
    Ok(())
}

/// Evaluate the module's table-row locator and carry Quire's row line through
/// to the IR. Each locator must name exactly one cell.
#[implements("FR-143-AC-13")]
fn binding_cell(
    document: &Document,
    object_type: &ObjectType,
    key: &str,
) -> Option<(String, usize)> {
    let locator = object_type
        .archetype
        .body_extraction()?
        .yield_pattern
        .r#match
        .as_ref()?
        .get(key)?;
    let Locator::Primitive(
        primitive @ LocatorPrimitive::TableRow {
            assert,
            column: Some(_),
            ..
        },
    ) = locator
    else {
        return None;
    };
    let doc = document.loaded().body();
    if let Some(assert) = assert {
        if !evaluate_assert(doc, primitive, assert, doc.frontmatter.as_ref()).is_empty() {
            return None;
        }
    }
    let (mut values, _) = eval_locator_located(doc, locator);
    if values.len() != 1 {
        return None;
    }
    let found = values.pop()?;
    let Value::String(value) = found.value else {
        return None;
    };
    Some((value, found.line?))
}

#[implements("FR-143-AC-13")]
fn canonical_integer(value: &str) -> bool {
    if value == "0" {
        return true;
    }
    let digits = value.strip_prefix('-').unwrap_or(value);
    matches!(digits.as_bytes(), [b'1'..=b'9', rest @ ..] if rest.iter().all(u8::is_ascii_digit))
}
