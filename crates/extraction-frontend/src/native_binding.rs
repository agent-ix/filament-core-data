//! Lower the binding cells of a native value type through Quire's locators.

use agent_ix_semantic_ir::vocabulary::{Shape, VALUE_TYPE_MEANING};
use ix_trace_rs::implements;
use quire_rs::extract::locator::{eval_locator, eval_locator_located, Locator, LocatorPrimitive};
use quire_rs::{evaluate_assert, parse_tables, section, sections, QuireDocument};
use serde_json::{Map, Value};

use crate::bundle::{Document, ObjectType};
use crate::constructs::refusal;
use crate::lower::{
    diagnostic_code, ArtifactContext, ConstraintNode, LowerError, Origin, TypeDefinition,
};
use crate::scalars::KernelScalar;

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
    let locators = object_type
        .archetype
        .body_extraction()
        .and_then(|dsl| dsl.yield_pattern.r#match.as_ref())
        .ok_or_else(|| blocked("it requires native binding locators", ctx.head()))?;
    let native_locator = locators
        .get("native_type")
        .ok_or_else(|| blocked("it requires a native type binding locator", ctx.head()))?;
    let doc = document.loaded().body();
    if !unique_binding_source(doc, native_locator) {
        return Err(blocked(
            "it requires exactly one binding section with one table and one row",
            ctx.head(),
        ));
    }
    let (native, native_line) = binding_cell(doc, native_locator)
        .ok_or_else(|| blocked("it requires one native type binding cell", ctx.head()))?;
    let locus = ctx.at(native_line, 1);
    let (constraint, constraint_line) = locators
        .get("constraint")
        .and_then(|locator| binding_cell(doc, locator))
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
            if lower.parse::<i128>().is_err() || upper.parse::<i128>().is_err() {
                return Err(blocked(
                    "its Int bounds must fit the signed 128-bit interval",
                    locus,
                ));
            }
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

/// Quire's table-row locator selects the first table of the first match.
/// Check the whole source for ambiguity before reading either cell.
#[implements("FR-143-AC-13")]
fn unique_binding_source(doc: &QuireDocument, locator: &Locator) -> bool {
    let Locator::Primitive(LocatorPrimitive::TableRow {
        under_section: Some(heading),
        ..
    }) = locator
    else {
        return false;
    };
    let Some(selected) = section(doc, heading) else {
        return false;
    };
    let tables = parse_tables(&selected.content);
    let [table] = tables.as_slice() else {
        return false;
    };
    if table.rows.len() != 1 {
        return false;
    }

    // The unfiltered heading locator and section query walk the same sections
    // in the same order. The locator supplies Quire's normalized names.
    let Some(position) = sections(doc, None)
        .iter()
        .position(|candidate| std::ptr::eq(*candidate, selected))
    else {
        return false;
    };
    let heading_locator = Locator::Primitive(LocatorPrimitive::Heading {
        level: None,
        path: None,
        required: false,
        multiple: true,
        regex: None,
        assert: None,
    });
    let (headings, _) = eval_locator(doc, &heading_locator);
    let Some(name) = headings.get(position).and_then(Value::as_str) else {
        return false;
    };
    let name = name.to_lowercase();
    headings
        .iter()
        .filter_map(Value::as_str)
        .filter(|heading| heading.to_lowercase() == name)
        .nth(1)
        .is_none()
}

/// Evaluate the module's table-row locator and carry Quire's row line through
/// to the IR. Each locator must name exactly one cell.
#[implements("FR-143-AC-13")]
fn binding_cell(doc: &QuireDocument, locator: &Locator) -> Option<(String, usize)> {
    let Locator::Primitive(
        primitive @ LocatorPrimitive::TableRow {
            assert,
            column: Some(_),
            under_section: Some(_),
            ..
        },
    ) = locator
    else {
        return None;
    };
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
