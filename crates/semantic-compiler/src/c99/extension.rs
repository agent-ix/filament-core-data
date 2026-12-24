//! The extension envelope as a C type, and the decision over one.

use super::json::{list, text};
use super::types::{Member, Package, Use};
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

const IDENTITY: &str = "ix://agent-ix/filament-core-data/c99/Extension";

/// The declaration and the definition of the decision function.
pub(super) struct Decision {
    pub(super) name: String,
    pub(super) declared: Vec<String>,
}

/// Adds the envelope. A document without extensions has one where the request
/// bounds its text and its payload.
#[implements("FR-197-AC-1")]
pub(super) fn envelope(package: &mut Package<'_>, ir: &Json) -> Option<Decision> {
    let declared: Vec<_> = list(ir, "extensions")
        .iter()
        .map(|entry| text(entry, "identity").to_owned())
        .collect();
    let sized = ["stringBytes", "rawJsonBytes", "depth"]
        .iter()
        .all(|key| package.bounds.default(key).is_some());
    if declared.is_empty() && !sized {
        return None;
    }
    let name = package.claim(&format!("{}_Extension", package.prefix));
    package.claim_functions(&name);
    let part = |package: &mut Package<'_>, member: &str, scalar: &str| -> Use {
        let own = package.claim(&format!("{name}_{member}"));
        package.scalar(&own, IDENTITY, scalar, &[], None)
    };
    let mut members = Vec::new();
    for (wire, scalar) in [
        ("identity", "string"),
        ("version", "string"),
        ("required", "boolean"),
        ("capability", "string"),
        ("payload", "any"),
    ] {
        members.push(Member {
            wire: wire.to_owned(),
            name: wire.to_owned(),
            value: part(package, wire, scalar),
            optional: wire == "capability",
            nullable: false,
            default: None,
            identity: false,
            note: String::new(),
            source: IDENTITY.to_owned(),
        });
    }
    let title = "/* The envelope of an extension. */";
    let value = package.finish_record(IDENTITY, &name, title, &members, None, &[], false);
    package.export(IDENTITY, &name, &value);
    Some(Decision { name, declared })
}
