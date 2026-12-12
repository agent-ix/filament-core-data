//! Located TypeSpec identity claims before Semantic IR emission.

use super::{Node, NodeId, Packet, Span};
use agent_ix_extraction_frontend::{slug, PackageIdentity, Unsluggable};
use ix_trace_rs::implements;
use std::collections::BTreeMap;

const UNSLUGGABLE: &str = "agent-ix.compiler.UNSLUGGABLE_NAME";
const DUPLICATE: &str = "agent-ix.semantic-ir.DUPLICATE_IDENTITY";
const NAMESPACE: &str = "AgentIx.Semantic";

/// A refused identity claim with its authored evidence.
#[derive(Debug, Eq, PartialEq)]
pub struct IdentityFinding {
    /// The registered refusal code.
    pub code: &'static str,
    /// The primary authored span.
    pub span: Span,
    /// The earlier claimant for a duplicate identity.
    pub related: Option<Span>,
    /// The refused identity or spelling.
    pub message: String,
}

/// Admitted type and field claims for the initial native lowering.
#[derive(Debug)]
pub struct IdentityPlan {
    /// Top-level type identities by checker node.
    pub types: BTreeMap<NodeId, String>,
    /// Record field identities by owning type and member checker node.
    pub fields: BTreeMap<(NodeId, NodeId), String>,
    /// Width alias identities by owning type and field checker node.
    pub width_aliases: BTreeMap<(NodeId, NodeId), String>,
}

struct Claim<'a> {
    identity: String,
    span: &'a Span,
    authored_type_name: Option<&'a str>,
}

#[derive(Default)]
struct Claims<'a> {
    nodes: Vec<Claim<'a>>,
    diagnostics: Vec<IdentityFinding>,
}

impl<'a> Claims<'a> {
    fn collect(
        &mut self,
        identity: Result<String, Unsluggable>,
        span: &'a Span,
        authored_type_name: Option<&'a str>,
    ) -> Option<String> {
        match identity {
            Ok(identity) => {
                self.nodes.push(Claim {
                    identity: identity.clone(),
                    span,
                    authored_type_name,
                });
                Some(identity)
            }
            Err(error) => {
                self.diagnostics.push(IdentityFinding {
                    code: UNSLUGGABLE,
                    span: span.clone(),
                    related: None,
                    message: error.to_string(),
                });
                None
            }
        }
    }

    #[implements("FR-053-AC-10", "FR-053-AC-17")]
    fn validate(mut self) -> Vec<IdentityFinding> {
        self.nodes.sort_by(|left, right| left.span.cmp(right.span));
        let mut seen = BTreeMap::<String, Claim<'a>>::new();
        for claim in self.nodes {
            if let Some(first) = seen.get(&claim.identity) {
                let (code, message, related) =
                    match (first.authored_type_name, claim.authored_type_name) {
                        (Some(first), Some(later)) if first != later => (
                            UNSLUGGABLE,
                            format!(
                                "{later} and {first} reduce to the same identity {}",
                                claim.identity
                            ),
                            None,
                        ),
                        _ => (
                            DUPLICATE,
                            format!(
                                "identity {} is already minted by an earlier declaration",
                                claim.identity
                            ),
                            Some(first.span.clone()),
                        ),
                    };
                self.diagnostics.push(IdentityFinding {
                    code,
                    span: claim.span.clone(),
                    related,
                    message,
                });
            } else {
                seen.insert(claim.identity.clone(), claim);
            }
        }
        self.diagnostics
            .sort_by(|left, right| left.span.cmp(&right.span));
        self.diagnostics
    }
}

/// Plans authored types, record members and direct integer-width aliases.
///
/// The plan is issued only when the claims agree. Identity diagnostics name
/// the source declaration rather than a node in an emitted IR document.
#[implements("FR-053-AC-10", "FR-053-AC-17")]
pub fn plan_identities(
    packet: &Packet,
    package: &PackageIdentity,
) -> Result<IdentityPlan, Vec<IdentityFinding>> {
    let mut claims = Claims::default();
    let mut plan = IdentityPlan {
        types: BTreeMap::new(),
        fields: BTreeMap::new(),
        width_aliases: BTreeMap::new(),
    };
    for node in packet
        .roots
        .iter()
        .filter_map(|id| packet.nodes.get(*id))
        .filter(|node| owned_type(node))
    {
        let (Some(name), Some(span)) = (node.name.as_deref(), node.span.as_ref()) else {
            continue;
        };
        let slugged = match slug(name) {
            Ok(slugged) => slugged,
            Err(error) => {
                claims.collect(Err(error), span, Some(name));
                continue;
            }
        };
        let Some(identity) = claims.collect(package.type_identity(&slugged), span, Some(name))
        else {
            continue;
        };
        plan.types.insert(node.id, identity);
        if node.kind != "Model" || node.indexer.is_some() {
            continue;
        }
        for field in node.members.iter().filter_map(|id| packet.nodes.get(*id)) {
            let (Some(name), Some(span)) = (field.name.as_deref(), field.span.as_ref()) else {
                continue;
            };
            let Some(identity) = claims.collect(package.field_identity(&slugged, name), span, None)
            else {
                continue;
            };
            plan.fields.insert((node.id, field.id), identity);
            if has_direct_width(packet, field) {
                if let Some(alias) =
                    claims.collect(package.alias_identity(&slugged, name), span, None)
                {
                    plan.width_aliases.insert((node.id, field.id), alias);
                }
            }
        }
    }
    let diagnostics = claims.validate();
    if diagnostics.is_empty() {
        Ok(plan)
    } else {
        Err(diagnostics)
    }
}

fn owned_type(node: &Node) -> bool {
    node.span.as_ref().is_some_and(|span| span.root == 0)
        && matches!(node.kind.as_str(), "Model" | "Scalar" | "Enum" | "Union")
        && node.namespace.as_ref().is_some_and(|name| {
            name == NAMESPACE
                || name
                    .strip_prefix(NAMESPACE)
                    .is_some_and(|tail| tail.starts_with('.'))
        })
}

fn has_direct_width(packet: &Packet, field: &Node) -> bool {
    // A nullable or inline array field still uses the checked item type. A
    // separately declared model is a normal type reference.
    let Some(mut target) = field.type_ref.and_then(|id| packet.nodes.get(id)) else {
        return false;
    };
    if target.kind == "Union" && target.name.is_none() {
        let mut items = target
            .members
            .iter()
            .filter_map(|id| packet.nodes.get(*id))
            .filter_map(|variant| variant.type_ref.and_then(|id| packet.nodes.get(id)))
            .filter(|node| node.kind != "Intrinsic" || node.name.as_deref() != Some("null"));
        let Some(item) = items.next().filter(|_| items.next().is_none()) else {
            return false;
        };
        target = item;
    }
    if target.standard && target.kind == "Model" && target.name.as_deref() == Some("Array") {
        let Some(item) = target
            .indexer
            .as_ref()
            .and_then(|indexer| packet.nodes.get(indexer.value))
        else {
            return false;
        };
        target = item;
    }
    target.standard
        && target.kind == "Scalar"
        && matches!(
            target.name.as_deref(),
            Some("int8" | "int16" | "int32" | "int64" | "uint8" | "uint16" | "uint32" | "uint64")
        )
}
