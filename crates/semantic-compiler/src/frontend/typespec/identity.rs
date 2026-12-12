//! Located TypeSpec identity claims before Semantic IR emission.

use super::{indexer_kind, integer_width, member_shape, CheckedValue, Node, NodeId, Packet, Span};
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
    plan.operation_claims(packet, package, &mut claims);
    let diagnostics = claims.validate();
    if diagnostics.is_empty() {
        Ok(plan)
    } else {
        Err(diagnostics)
    }
}

impl IdentityPlan {
    #[implements("FR-053-AC-19", "FR-053-AC-20")]
    fn operation_claims<'a>(
        &mut self,
        packet: &'a Packet,
        package: &PackageIdentity,
        claims: &mut Claims<'a>,
    ) {
        let models: BTreeMap<_, _> = self
            .types
            .keys()
            .filter_map(|id| {
                let node = packet.nodes.get(*id)?;
                (node.kind == "Model" && node.indexer.is_none())
                    .then(|| (node.name.as_deref().unwrap_or_default(), node))
            })
            .collect();
        for interface in packet
            .roots
            .iter()
            .filter_map(|id| packet.nodes.get(*id))
            .filter(|node| node.kind == "Interface" && inhabits_package(node))
        {
            let Some(owner) = operation_owner(interface).and_then(|name| models.get(name)) else {
                continue;
            };
            let Some(owner_name) = owner.name.as_deref() else {
                continue;
            };
            let Ok(owner_slug) = slug(owner_name) else {
                continue;
            };
            for operation in interface
                .members
                .iter()
                .filter_map(|id| packet.nodes.get(*id))
            {
                let Some(name) = operation.name.as_deref() else {
                    continue;
                };
                if package.operation_identity(&owner_slug, name).is_err() {
                    continue;
                }
                let mut claim = |site: &'a Node, parameter| {
                    let Some(span) = site.span.as_ref().or(operation.span.as_ref()) else {
                        return;
                    };
                    if member_shape(packet, site)
                        .and_then(|(target, _, _)| integer_width(target))
                        .is_some()
                    {
                        if let Some(alias) = claims.collect(
                            operation_width_identity(package, owner_name, name, parameter),
                            span,
                            None,
                        ) {
                            self.width_aliases.insert((owner.id, site.id), alias);
                        }
                    }
                };
                for param in operation
                    .members
                    .iter()
                    .filter_map(|id| packet.nodes.get(*id))
                {
                    if let Some(param_name) = param.name.as_deref() {
                        if package
                            .param_identity(&owner_slug, name, param_name)
                            .is_ok()
                        {
                            claim(param, Some(param_name));
                        }
                    }
                }
                claim(operation, None);
            }
        }
    }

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
    matches!(node.kind.as_str(), "Model" | "Scalar" | "Enum" | "Union") && inhabits_package(node)
}

pub(super) fn inhabits_package(node: &Node) -> bool {
    node.span.as_ref().is_some_and(|span| span.root == 0)
        && node.namespace.as_ref().is_some_and(|name| {
            name == NAMESPACE
                || name
                    .strip_prefix(NAMESPACE)
                    .is_some_and(|tail| tail.starts_with('.'))
        })
}

fn operation_owner(node: &Node) -> Option<&str> {
    let declaration = node
        .decorators
        .iter()
        .filter(|application| {
            application.name.as_deref() == Some("@operations")
                && application.namespace.as_deref() == Some("AgentIx.Semantic.Decorators")
                && application.span.is_some()
        })
        .min_by_key(|application| application.span.as_ref())?;
    match &declaration.arguments.first()?.value {
        CheckedValue::StringValue { value } => Some(value),
        _ => None,
    }
}

fn operation_width_identity(
    package: &PackageIdentity,
    owner: &str,
    operation: &str,
    parameter: Option<&str>,
) -> Result<String, Unsluggable> {
    let owner = slug(owner)?;
    let operation = slug(operation)?;
    if let Some(parameter) = parameter {
        Ok(format!(
            "ix://{}/{owner}/{operation}/{}/width",
            package.package(),
            slug(parameter)?
        ))
    } else {
        package.alias_identity(&owner, &format!("{operation}Return"))
    }
}
