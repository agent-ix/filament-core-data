//! Maps scalar and transparent declarations to native Rust source models.

use super::{get, native_scalar, text, Context, Entry, ProjectionResult};
use crate::rust_serde::rows::{integer_storage, scalar_base};
use crate::rust_serde::source::{render_newtype, Newtype};

pub(super) fn render(context: &Context<'_>, entry: &Entry<'_>) -> ProjectionResult<String> {
    let resolved = context
        .types
        .subject(entry.identity)
        .expect("admitted non-cyclic alias");
    let terminal = resolved.terminal;
    let scalar = get(terminal, "scalar")
        .as_str()
        .or_else(|| native_scalar(resolved.reference));
    let subject_kind = if scalar.is_some() {
        "scalar"
    } else {
        context.types.kind(terminal)
    };
    let constraints = context.constraints(
        entry.pointer(),
        resolved.constraints.iter().copied(),
        subject_kind,
        scalar,
    )?;
    let storage =
        (scalar == Some("integer")).then(|| integer_storage(resolved.constraints.iter().copied()));

    let identity = entry.identity;
    let target = |member, position| {
        context.reference(
            text(entry.node, member),
            &format!("{identity}#{member}"),
            position,
            entry,
        )
    };
    let mut item = None;
    let mut inner = match entry.rendering {
        "scalar" | "alias" if storage.is_some() => storage.unwrap().primitive.to_owned(),
        "scalar" => scalar.and_then(scalar_base).ok_or_else(|| {
            rust_error!(
                "UNSUPPORTED_SCALAR",
                entry.pointer(),
                format!(
                    "the type {identity} names the scalar {}, which this backend does not support",
                    text(entry.node, "scalar")
                ),
            )
        })?,
        "alias" => target("target", "alias target")?,
        "sequence" => {
            item = Some(target("items", "sequence items")?);
            format!("Vec<{}>", item.as_deref().unwrap_or_default())
        }
        "map" => {
            let value = target("values", "map values")?;
            format!("::std::collections::BTreeMap<String, {value}>")
        }
        "reference" => {
            let _ = target("target", "reference target")?;
            "crate::support::SemanticIdentity".to_owned()
        }
        _ => unreachable!("scalar renderer received a non-transparent declaration"),
    };
    // Preserve the public declaration name while avoiding a self-reference
    // when the declaration shadows Rust's prelude string.
    if entry.name == "String" && inner == "String" {
        inner = "::std::string::String".to_owned();
    }

    let mut subject = "value".to_owned();
    if entry.rendering == "alias" && storage.is_none() {
        let steps = if terminal.as_object().is_some() {
            resolved.aliases
                - usize::from(
                    scalar == Some("decimal") && text(terminal, "displayName") == "Decimal",
                )
        } else {
            resolved.aliases.saturating_sub(1)
        };
        for _ in 0..steps {
            subject.push_str(".get()");
        }
    }
    let policy = get(entry.node, "decimal")
        .as_object()
        .map(|_| get(entry.node, "decimal"))
        .unwrap_or_else(|| get(terminal, "decimal"));
    let decimal = get(policy, "precision")
        .as_i64()
        .zip(get(policy, "scale").as_i64())
        .and_then(|(precision, scale)| {
            Some((u64::try_from(precision).ok()?, u64::try_from(scale).ok()?))
        });
    let item_scalar = context
        .types
        .subject(text(entry.node, "items"))
        .and_then(|item| {
            get(item.terminal, "scalar")
                .as_str()
                .or_else(|| native_scalar(item.reference))
        });
    Ok(render_newtype(
        &Newtype {
            identity,
            display_name: entry.display_name,
            kind: entry.kind,
            unknown_policy: text(entry.node, "unknownPolicy"),
            name: &entry.name,
            constant: &entry.constant,
            docs: &entry.docs,
            inner: &inner,
            scalar,
            subject_scalar: scalar,
            subject: &subject,
            item_type: item.as_deref(),
            item_scalar,
            decimal,
            wide_integer: storage.is_some_and(|storage| storage.wide),
            derives_hash: context.derives_hash.contains(entry.identity),
        },
        &constraints,
    ))
}
