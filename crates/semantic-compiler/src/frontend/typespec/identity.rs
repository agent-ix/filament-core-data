//! Located TypeSpec identity claims before Semantic IR emission.

use super::{indexer_kind, integer_width, member_shape, Node, NodeId, Packet, Span};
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
    /// Width aliases by owning type and site. An indexer uses its model as the site.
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
        plan.member_claims(packet, package, node, &slugged, span, &mut claims);
    }
    let diagnostics = claims.validate();
    if diagnostics.is_empty() {
        Ok(plan)
    } else {
        Err(diagnostics)
    }
}

impl IdentityPlan {
    #[implements("FR-053-AC-18")]
    fn member_claims<'a>(
        &mut self,
        packet: &'a Packet,
        package: &PackageIdentity,
        owner: &Node,
        owner_slug: &str,
        owner_span: &'a Span,
        claims: &mut Claims<'a>,
    ) {
        let mut width_claim = |claims: &mut Claims<'a>, site, name: &str, span| {
            if let Some(alias) =
                claims.collect(package.alias_identity(owner_slug, name), span, None)
            {
                self.width_aliases.insert((owner.id, site), alias);
            }
        };
        if let Some(indexer) = owner.indexer.as_ref() {
            if let Some((_, member)) = packet.nodes.get(indexer.key).and_then(indexer_kind) {
                if packet
                    .nodes
                    .get(indexer.value)
                    .and_then(integer_width)
                    .is_some()
                {
                    width_claim(claims, owner.id, member, owner_span);
                }
            }
            return;
        }
        for member in owner.members.iter().filter_map(|id| packet.nodes.get(*id)) {
            let Some(name) = member.name.as_deref() else {
                continue;
            };
            if owner.kind == "Union" {
                if member
                    .type_ref
                    .and_then(|target| packet.nodes.get(target))
                    .and_then(integer_width)
                    .is_some()
                {
                    width_claim(
                        claims,
                        member.id,
                        name,
                        member.span.as_ref().unwrap_or(owner_span),
                    );
                }
            } else if owner.kind == "Model" {
                let Some(span) = member.span.as_ref() else {
                    continue;
                };
                let Some(identity) =
                    claims.collect(package.field_identity(owner_slug, name), span, None)
                else {
                    continue;
                };
                self.fields.insert((owner.id, member.id), identity);
                if member_shape(packet, member)
                    .is_some_and(|(target, _, _)| integer_width(target).is_some())
                {
                    width_claim(claims, member.id, name, span);
                }
            }
        }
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
