//! FR-094 relationships lower from Quire's located rows for opted-in
//! modules and from harvested frontmatter pairs for legacy modules.
//!
//! Located rows come from Quire's typed carrier and record projections. This
//! module lowers navigable rows and keeps the source loci of projected
//! dependencies for the construct fixed point. Legacy lowering keeps only
//! pairs declared in frontmatter from `quire_rs::corpus::harvest_edges`.
//!
//! The declared inverse supplies the target role. Composition comes from
//! the explicit registry flag for located rows and the historical
//! `part_of` inverse rule for legacy frontmatter.

use std::collections::BTreeSet;

use agent_ix_semantic_ir::vocabulary::{Declaration, Member, Presence, Shape};
use ix_trace_rs::implements;
use quire_rs::corpus::harvest_edges;
use quire_rs::semantic::{
    Multiplicity, RelationDecl, SemanticExtraction, SEMANTIC_LOCATED_RELATIONS_FORMAT_VERSION,
};
use quire_rs::vocab::EdgeCategory;
use serde::Serialize;

use crate::bundle::{Bundle, Document, ObjectType};
use crate::diagnostics::{message_with_token, Code, Diagnostic, Locus};
use crate::lower::{roles, ArtifactContext, Origin, Sink};
use crate::resolve::{indexed_artifact, Outcome, Outcomes};

/// The registry `inverse` label that makes a verb composite (FR-094
/// "Relationships"): the one spelling the requirement fixes.
pub const PART_OF: &str = "part_of";
/// The frontmatter key the pairs are declared under.
const RELATIONSHIPS: &str = "relationships";
/// The frontmatter keys of one entry, as the engine reads them.
const TARGET: &str = "target";
const TYPE: &str = "type";
/// The verb the engine gives an entry without a `type`, and the one verb a
/// body `ix://` autolink is harvested under.
const DEFAULT_VERB: &str = "references";
pub(crate) const NAMESPACE_MEMBERSHIP: &str = "contains";
pub(crate) const PERSISTENCE: &str = "persists";
const EMITS: &str = "emits";
const OBJECT_MEANING: &str = "filament.meaning.model.object-type/v1";
const PROCESS_MEANING: &str = "filament.meaning.model.process/v1";
const EVENT_MEANING: &str = "filament.meaning.model.event-type/v1";
const PERSISTENCE_MEANING: &str = "filament.meaning.model.persistence-interface/v1";

/// `semantic-ir.schema.json#/$defs/relationshipSourceEnd` or
/// `relationshipTargetEnd` (H4 of the FCD #199/#200 review split the one
/// `relationshipEnd` def in two so `role` could be required on the source
/// end and left optional on the target end): one end of a relationship, its
/// role, its multiplicity, and the type it names (FR-094 "Relationships",
/// gap 3 of FCD #199/#200).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RelationshipEnd {
    /// The edge vocabulary's verb (source end) or `inverse` (target end).
    /// Omitted on the target end when the verb declares no `inverse`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Cardinality carried by this endpoint of the relationship.
    pub multiplicity: Multiplicity,
    /// IR identity of the type named at this endpoint.
    #[serde(rename = "type")]
    pub type_ref: String,
}

/// `source-to-target` | `target-to-source` | `bidirectional` | `undirected`
/// (FR-094 "Relationships", gap 3 of FCD #199/#200). Lowering always emits
/// `SourceToTarget`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    /// Navigation follows the edge from its source to its target.
    SourceToTarget,
    /// Navigation follows the edge from its target to its source.
    TargetToSource,
    /// Navigation follows the edge in either direction.
    Bidirectional,
    /// The edge carries no direction of navigation.
    Undirected,
}

/// `semantic-ir.schema.json#/$defs/relationship`: two ends, source and
/// target (FR-094 "Relationships", gap 3 of FCD #199/#200). The source end's
/// role is the edge verb and its type is the owning artifact; the target
/// end's role is the edge vocabulary's `inverse` (absent when none is
/// declared) and its type is the resolved target.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Relationship {
    /// IR identity minted from the source artifact and edge declaration.
    pub identity: String,
    /// Classification assigned to the edge verb by the module vocabulary.
    pub category: EdgeCategory,
    /// Whether the edge represents a composition.
    pub composite: bool,
    /// Direction in which callers can navigate the edge.
    pub direction: Direction,
    /// Owning type and its role and cardinality at the source.
    #[serde(rename = "sourceEnd")]
    pub source_end: RelationshipEnd,
    /// Resolved type and its role and cardinality at the target.
    #[serde(rename = "targetEnd")]
    pub target_end: RelationshipEnd,
    /// Source locus of the relationship row or frontmatter declaration.
    pub origin: Origin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Projection {
    Members,
    Persists,
    Event,
}

impl Projection {
    pub(crate) fn verb(self) -> &'static str {
        match self {
            Self::Members => NAMESPACE_MEMBERSHIP,
            Self::Persists => PERSISTENCE,
            Self::Event => EMITS,
        }
    }
}

/// An authored row that contributes a dependency without IR navigation.
#[derive(Debug, Clone)]
pub(crate) struct ProjectedRelationship {
    pub destination: Projection,
    pub target: String,
    pub locus: Locus,
}

#[derive(Default)]
pub(crate) struct RelationshipRows {
    pub navigation: Vec<Relationship>,
    pub projections: Vec<ProjectedRelationship>,
}

/// The `(target, verb)` pairs `harvest_edges` returns for `document` that
/// its frontmatter `relationships:` list declares, in the engine's order,
/// de-duplicated on `(verb, target)` by the engine.
///
/// Every pair, and every reduced target id in it, is the engine's
/// (`quire_rs::corpus::harvest_edges`); nothing here reduces a target
/// (SR-169 FND-1493). The frontmatter subset is decided against the
/// engine's parsed frontmatter map, never by re-lexing: a harvested pair
/// is kept when the `relationships:` list carries an entry with the same
/// verb whose authored `target` names the engine's id — the id itself, or
/// the id as the last `/`-segment of the authored URI, which is the
/// engine's documented reduction contract (quire-rs FR-026-AC-6). A verb
/// other than `references` can only come from frontmatter (a body autolink
/// is always `references`), so only `references` pairs need the target
/// check; when the engine's reduction changes, the goldens move and
/// TC-1231/TC-1236 fail naming the pair.
pub fn frontmatter_edges(document: &Document) -> Vec<(String, String)> {
    let declared: Vec<(&str, &str)> = document
        .frontmatter()
        .and_then(|fm| fm.get(RELATIONSHIPS))
        .and_then(|v| v.as_array())
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| {
                    let target = entry.get(TARGET)?.as_str()?;
                    let verb = entry
                        .get(TYPE)
                        .and_then(|v| v.as_str())
                        .unwrap_or(DEFAULT_VERB);
                    Some((target, verb))
                })
                .collect()
        })
        .unwrap_or_default();
    let names = |authored: &str, id: &str| {
        authored == id
            || authored
                .strip_suffix(id)
                .is_some_and(|prefix| prefix.ends_with('/'))
    };
    harvest_edges(document.loaded())
        .into_iter()
        .filter(|(id, verb)| {
            declared
                .iter()
                .any(|(target, declared_verb)| *declared_verb == verb && names(target, id))
        })
        .collect()
}

/// Lower the navigable relationships of the record `ctx` names (FR-094).
///
/// For legacy frontmatter, every pair whose verb the object type does not list under
/// `allowed_links` is skipped without a diagnostic (artifact-axis verbs:
/// `traces_to`, `implements`, `depends_on`, ...). A listed verb no loaded
/// module's `edge_types` declares raises `UNKNOWN_EDGE_VERB`; a target the
/// bundle index does not resolve, or whose pass-one outcome is not a
/// definition, raises `UNRESOLVED_RELATIONSHIP_TARGET` naming the token.
/// Both sit at the document's line 1, column 1 — the frontmatter block —
/// and block; the relationships of a blocked document are not returned.
#[implements("FR-094-AC-18")]
pub fn lower_relationships(
    document: &Document,
    object_type: &ObjectType,
    bundle: &Bundle,
    outcomes: &Outcomes,
    ctx: &ArtifactContext<'_>,
    extraction: &SemanticExtraction,
) -> Result<Vec<Relationship>, Vec<Diagnostic>> {
    lower_relationship_rows(document, object_type, bundle, outcomes, ctx, extraction)
        .map(|rows| rows.navigation)
}

#[implements("FR-094-AC-18", "FR-094-AC-21", "FR-094-AC-22")]
pub(crate) fn lower_relationship_rows(
    document: &Document,
    object_type: &ObjectType,
    bundle: &Bundle,
    outcomes: &Outcomes,
    ctx: &ArtifactContext<'_>,
    extraction: &SemanticExtraction,
) -> Result<RelationshipRows, Vec<Diagnostic>> {
    if extraction.format_version == SEMANTIC_LOCATED_RELATIONS_FORMAT_VERSION {
        return lower_located_relationships(
            extraction,
            bundle,
            outcomes,
            ctx,
            &object_type.archetype.name,
        );
    }
    let registry = bundle.registry();
    let allowed = registry.resolve_allowed_links(&object_type.archetype, None);
    let edge_types = registry.edge_types();
    let head = ctx.head();
    let mut sink = Sink::default();
    let mut out = Vec::new();
    // The source end's type on every relationship this artifact declares
    // (gap 3 of FCD #199/#200): the artifact's own type identity, computed
    // once rather than per relationship.
    let source_type = match ctx.package.type_identity(ctx.id) {
        Ok(identity) => identity,
        Err(unsluggable) => return Err(vec![unsluggable.diagnostic(head.clone())]),
    };
    for (token, verb) in frontmatter_edges(document) {
        if !allowed.contains_key(&verb) {
            continue;
        }
        let Some(definition) = edge_types.get(&verb) else {
            sink.push(Diagnostic::frontend(
                Code::UnknownEdgeVerb,
                message_with_token(
                    &format!(
                        "artifact {} ({}) declares the `{verb}` edge, which object type {} lists under allowed_links but no loaded module declares under edge_types; target `",
                        ctx.id, ctx.path, object_type.archetype.name
                    ),
                    &token,
                    "`",
                ),
                Some(head.clone()),
            ));
            continue;
        };
        let target = match resolve_target(bundle, outcomes, &token) {
            Some(target) => target,
            None => {
                sink.push(Diagnostic::frontend(
                    Code::UnresolvedRelationshipTarget,
                    message_with_token(
                        &format!(
                            "artifact {} ({}) declares the `{verb}` edge to `",
                            ctx.id, ctx.path
                        ),
                        &token,
                        "`, which names no indexed artifact that produced a definition",
                    ),
                    Some(head.clone()),
                ));
                continue;
            }
        };
        let identity = match ctx
            .package
            .relationship_identity(ctx.id, &verb, target.id())
        {
            Ok(identity) => identity,
            Err(unsluggable) => {
                sink.push(unsluggable.diagnostic(head.clone()));
                continue;
            }
        };
        let target_type = match ctx.package.type_identity(target.id()) {
            Ok(identity) => identity,
            Err(unsluggable) => {
                sink.push(unsluggable.diagnostic(head.clone()));
                continue;
            }
        };
        out.push(Relationship {
            identity,
            category: definition.category,
            composite: definition.inverse.as_deref() == Some(PART_OF),
            direction: Direction::SourceToTarget,
            source_end: RelationshipEnd {
                role: Some(verb),
                multiplicity: crate::document::normalized_multiplicity(Multiplicity {
                    lower: 0,
                    ..Multiplicity::default()
                }),
                type_ref: source_type.clone(),
            },
            target_end: RelationshipEnd {
                role: definition.inverse.clone(),
                multiplicity: crate::document::normalized_multiplicity(Multiplicity::one()),
                type_ref: target_type,
            },
            origin: Origin::Source(head.clone()),
        });
    }
    if sink.blocked {
        Err(sink.diagnostics)
    } else {
        Ok(RelationshipRows {
            navigation: out,
            ..RelationshipRows::default()
        })
    }
}

#[implements("FR-094-AC-18", "FR-094-AC-19", "FR-094-AC-21", "FR-094-AC-22")]
fn lower_located_relationships(
    extraction: &SemanticExtraction,
    bundle: &Bundle,
    outcomes: &Outcomes,
    ctx: &ArtifactContext<'_>,
    object: &str,
) -> Result<RelationshipRows, Vec<Diagnostic>> {
    let package_prefix = format!("ix://{}/", ctx.package.package());
    let edge_types = bundle.registry().edge_types();
    let source_type = ctx
        .package
        .type_identity(ctx.id)
        .map_err(|error| vec![error.diagnostic(ctx.head())])?;
    let mut sink = Sink::default();
    let mut out = RelationshipRows::default();
    let owner = ctx.construct.map(|construct| &construct.declaration);
    let events = projected_targets(extraction, EMITS);
    let persisted = projected_targets(extraction, PERSISTENCE);
    for relation in extraction.relations.iter().flatten() {
        let Some(row) = &relation.located else {
            // The construct gate diagnoses legacy rows which cannot be lifted.
            continue;
        };
        let locus = Locus::from_span(&row.source_span);
        let Some(definition) = edge_types.get(&relation.verb) else {
            sink.push(Diagnostic::frontend(
                Code::UnknownEdgeVerb,
                format!(
                    "located relationship `{}` has unknown verb `{}`",
                    row.name, relation.verb
                ),
                Some(locus),
            ));
            continue;
        };
        let target = relation
            .target
            .strip_prefix(&package_prefix)
            .and_then(|id| resolve_target(bundle, outcomes, id));
        let Some(target) = target else {
            sink.push(Diagnostic::frontend(
                Code::UnresolvedRelationshipTarget,
                message_with_token(
                    &format!("located relationship `{}` targets `", row.name),
                    &relation.target,
                    "`, which names no indexed artifact that produced a definition",
                ),
                Some(locus),
            ));
            continue;
        };
        let target_type = match ctx.package.type_identity(target.id()) {
            Ok(identity) => identity,
            Err(error) => {
                sink.push(error.diagnostic(locus));
                continue;
            }
        };
        let target_object = target
            .object()
            .and_then(|object| bundle.object_type(object));
        let typed = match relation.verb.as_str() {
            EMITS => events.contains(relation.target.as_str()),
            PERSISTENCE => persisted.contains(relation.target.as_str()),
            _ => false,
        };
        match projection(owner, target_object, relation, typed) {
            Ok(Some(destination)) => {
                out.projections.push(ProjectedRelationship {
                    destination,
                    target: target_type,
                    locus,
                });
                continue;
            }
            Ok(None) => {}
            Err(reason) => {
                sink.push(crate::constructs::refusal(
                    ctx.id,
                    ctx.path,
                    object,
                    &format!("located relationship `{}` {reason}", row.name),
                    locus,
                ));
                continue;
            }
        }
        let identity = match ctx.package.located_relationship_identity(ctx.id, &row.name) {
            Ok(identity) => identity,
            Err(error) => {
                sink.push(error.diagnostic(locus));
                continue;
            }
        };
        out.navigation.push(Relationship {
            identity,
            category: definition.category,
            composite: definition.composite,
            direction: Direction::SourceToTarget,
            source_end: RelationshipEnd {
                role: Some(relation.verb.clone()),
                multiplicity: crate::document::normalized_multiplicity(
                    row.source_multiplicity.clone(),
                ),
                type_ref: source_type.clone(),
            },
            target_end: RelationshipEnd {
                role: definition.inverse.clone(),
                multiplicity: crate::document::normalized_multiplicity(
                    relation.multiplicity.clone(),
                ),
                type_ref: target_type,
            },
            origin: Origin::Source(locus),
        });
    }
    if sink.blocked {
        Err(sink.diagnostics)
    } else {
        Ok(out)
    }
}

#[implements("FR-094-AC-21", "FR-094-AC-22", "FR-143-AC-17")]
fn projection(
    owner: Option<&Declaration>,
    target: Option<&ObjectType>,
    relation: &RelationDecl,
    typed: bool,
) -> Result<Option<Projection>, &'static str> {
    let target_declaration = target.and_then(|object| {
        object
            .construct
            .as_ref()
            .map(|construct| &construct.declaration)
    });
    let target_meaning = target_declaration.map(|declaration| declaration.meaning.as_str());
    if relation.verb == EMITS && typed {
        return if target_meaning == Some(EVENT_MEANING) {
            Ok(Some(Projection::Event))
        } else {
            Err("requires an event type target for its typed `emits` projection")
        };
    }
    let Some(owner) = owner else {
        return Ok(None);
    };
    let (destination, member, admits_meaning) = match relation.verb.as_str() {
        NAMESPACE_MEMBERSHIP if owner.shape == Shape::Namespace => (
            Projection::Members,
            Member::Members,
            target_declaration.is_none_or(|declaration| declaration.shape != Shape::Namespace),
        ),
        PERSISTENCE if owner.meaning == PERSISTENCE_MEANING && typed => (
            Projection::Persists,
            Member::Persists,
            target_meaning == Some(OBJECT_MEANING),
        ),
        _ => {
            if owner.meaning.starts_with("filament.meaning.model.")
                && !(matches!(owner.meaning.as_str(), OBJECT_MEANING | PROCESS_MEANING)
                    && matches!(target_meaning, Some(OBJECT_MEANING | PROCESS_MEANING)))
            {
                return Err("requires object type or process meanings for both navigation ends");
            }
            return Ok(None);
        }
    };
    if owner.presence(member) == Presence::Forbidden || !admits_meaning {
        return Err("has no admitted identity projection for its owner and target meanings");
    }
    if owner.roles(member).is_some_and(|allowed| {
        target.is_none_or(|target| {
            !roles(
                &target.module,
                &target.archetype.name,
                target.archetype.roles(),
            )
            .iter()
            .any(|role| allowed.contains(role))
        })
    }) {
        return Err("targets a type without a role admitted by its identity projection");
    }
    if relation.multiplicity != Multiplicity::default()
        || relation
            .located
            .as_ref()
            .is_some_and(|row| row.source_multiplicity != Multiplicity::default())
    {
        return Err("requires 0..* and neither collection flag on both identity-projection ends");
    }
    Ok(Some(destination))
}

/// A format-2 typed record projection carries the first contributing row's
/// span as its source. Verify it once and index the projected targets without
/// changing the order in which authored rows are lowered.
#[implements("FR-094-AC-21", "FR-094-AC-22")]
fn projected_targets<'a>(extraction: &'a SemanticExtraction, verb: &str) -> BTreeSet<&'a str> {
    let Some(targets) = extraction
        .record
        .as_ref()
        .and_then(|record| record.get(verb))
        .and_then(serde_json::Value::as_array)
    else {
        return BTreeSet::new();
    };
    let Some(first_row) = extraction
        .relations
        .iter()
        .flatten()
        .filter(|row| row.verb == verb)
        .find_map(|row| row.located.as_ref())
    else {
        return BTreeSet::new();
    };
    if !extraction
        .record_sources
        .iter()
        .flatten()
        .any(|source| source.key == verb && source.source_span == first_row.source_span)
    {
        return BTreeSet::new();
    }
    targets
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect()
}

/// The artifact `token` names through the bundle index (by `id`, `title`
/// or `name`, in the engine's precedence), when its pass-one outcome is a
/// definition.
fn resolve_target<'a>(
    bundle: &'a Bundle,
    outcomes: &Outcomes,
    token: &str,
) -> Option<&'a Document> {
    let document = indexed_artifact(bundle, token)?;
    match outcomes.get(document.id()) {
        Some(Outcome::Definition) => Some(document),
        Some(Outcome::NotLowered { .. }) | None => None,
    }
}
