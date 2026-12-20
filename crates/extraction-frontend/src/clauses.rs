//! FR-094 "Operations" and "Clauses": one IR `operation` per engine
//! `OperationDecl` and one IR `clause` per located `ClauseRef`, with the
//! clause text taken from the engine byte for byte.
//!
//! # Clauses
//!
//! [`lower_clauses`] takes every `ClauseRef` of `SemanticExtraction.clauses`
//! that carries a `source_span` — the `### <clauseId>` fences under
//! the Invariants section — and emits `language`, `clauseId`, `text` from
//! `clause_text[clause_id]` and `sourceSpan` as the engine reports them.
//! The text is never parsed, trimmed, normalised or typechecked
//! (FR-094-CON-3). A `ClauseRef` inside an operation's `pre` or `post`
//! carries no span and contributes only its `clause_id` to that list; no
//! second clause node is minted for it.
//!
//! # Operations
//!
//! [`lower_operations`] lowers each `OperationDecl` with its params as
//! FR-093 fields through `crate::lower::lower_field`, under
//! `param/<record-slug>-<op-slug>-<param-slug>`; `returns` from the FR-092
//! resolution of the `Returns:` token with `nullable: false`; and `pre` /
//! `post` as the engine's `clause_id` lists. The origin is the `### <name>`
//! heading, re-read through [`crate::rows::operation_rows`]. A parameter or
//! return token FR-092 left unresolved has already raised its diagnostic
//! at the row (`Returns:` line for a return, FR-094-AC-12); the operation
//! is then not lowered ([`LowerError::Unresolved`]).
//! A `Fails:` token carries its resolved type or an unresolved placeholder to
//! the IR reader, with the authored span available for diagnostics (FR-157).
//!
//! A parameter row's constraints have no IR home — `operation.params` are
//! `field`s and `constraints[]` is the definition's — and FR-094 says
//! nothing of them; they are not lowered, and that gap is reported with
//! Task-133.

use std::collections::BTreeSet;

use ix_trace_rs::implements;
use quire_rs::semantic::{
    ClauseRef, DecimalPolicy, Multiplicity, OperationDecl, SemanticExtraction,
};
use serde::Serialize;

use crate::diagnostics::{Diagnostic, Locus};
use crate::lower::{lower_field, ArtifactContext, Field, LowerError, Origin, Sink};
use crate::resolve::{Resolved, Site, RETURNS, UNRESOLVED_SEGMENT};
use crate::rows::{locate, OperationLocus};

/// `common.schema.json#/$defs/sourceLocus` with its end position: a clause's
/// `sourceSpan`, as the engine's `SourceLocus` reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceSpan {
    /// Identity of the bundle containing the clause.
    pub source_identity: String,
    /// Bundle-relative path of the clause's document.
    pub path: String,
    /// One-based line at which the engine located the start of the clause.
    pub start_line: usize,
    /// One-based column at the start of the clause.
    pub start_column: usize,
    /// One-based ending line, when the engine reports it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_line: Option<usize>,
    /// One-based ending column, when the engine reports it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_column: Option<usize>,
}

impl SourceSpan {
    /// The engine's span, member by member.
    fn of(span: &quire_rs::semantic::SourceLocus) -> Self {
        Self {
            source_identity: span.source_identity.clone(),
            path: span.path.clone(),
            start_line: span.start_line,
            start_column: span.start_column,
            end_line: span.end_line,
            end_column: span.end_column,
        }
    }

    /// The span's start: the clause's origin.
    fn start(&self) -> Locus {
        Locus::new(
            &self.source_identity,
            &self.path,
            self.start_line,
            self.start_column,
        )
    }
}

/// `semantic-ir.schema.json#/$defs/clause`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Clause {
    /// IR identity minted from the declaring artifact and the clause identifier.
    pub identity: String,
    /// Language tag of the clause's source text.
    pub language: String,
    /// Authored identifier used by operation preconditions and postconditions.
    pub clause_id: String,
    /// Clause body as extracted by the engine.
    pub text: String,
    /// Source range reported by the engine for the clause.
    pub source_span: SourceSpan,
    /// Source locus at the start of the clause's span.
    pub origin: Origin,
}

/// `semantic-ir.schema.json#/$defs/operation/properties/returns`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Returns {
    /// IR reference for the returned value's type.
    pub type_ref: String,
    /// Precision and scale when the return declaration carries a decimal policy.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimal: Option<DecimalPolicy>,
    /// Cardinality of the returned values, defaulting to one.
    pub multiplicity: Multiplicity,
    /// Whether the return value admits null. Lowered operations set this to false.
    pub nullable: bool,
}

/// `semantic-ir.schema.json#/$defs/operation/properties/fails` and its source locus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperationFailure {
    /// The failure type's IR identity.
    pub type_ref: String,
    /// The authored type name's span for a reader diagnostic.
    #[serde(skip)]
    pub source_span: Locus,
}

/// `semantic-ir.schema.json#/$defs/operation`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Operation {
    /// IR identity minted from the declaring artifact and operation name.
    pub identity: String,
    /// Operation name in the source declaration.
    pub name: String,
    /// Lowered parameter fields in declaration order.
    pub params: Vec<Field>,
    /// Return type and cardinality when the operation declares a result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub returns: Option<Returns>,
    /// The operation's declared failure type, when authored.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fails: Option<OperationFailure>,
    /// Referenced precondition clause identifiers, deduplicated in engine order.
    pub pre: Vec<String>,
    /// Referenced postcondition clause identifiers, deduplicated in engine order.
    pub post: Vec<String>,
    /// Operation heading locus, falling back to the document head when unlocated.
    pub origin: Origin,
}

/// Lower every located `ClauseRef` of `extraction` to a clause (FR-094
/// "Clauses"). Fails only on an unsluggable `clauseId` (`UNSLUGGABLE_NAME`
/// at the span's start, blocking).
pub fn lower_clauses(
    extraction: &SemanticExtraction,
    ctx: &ArtifactContext<'_>,
) -> Result<Vec<Clause>, LowerError> {
    let refs = extraction.clauses.as_deref().unwrap_or(&[]);
    let mut sink = Sink::default();
    let mut out = Vec::with_capacity(refs.len());
    for clause in refs {
        let Some(span) = clause.source_span.as_ref().map(SourceSpan::of) else {
            continue;
        };
        // The engine inserts `clause_text[clause_id]` with every located
        // clause; a missing entry is an engine invariant broken and the
        // clause cannot be represented, so it is not.
        let Some(text) = extraction
            .clause_text
            .as_ref()
            .and_then(|texts| texts.get(&clause.clause_id))
        else {
            continue;
        };
        let origin = span.start();
        let identity = match ctx.package.clause_identity(ctx.id, &clause.clause_id) {
            Ok(identity) => identity,
            Err(unsluggable) => {
                sink.push(unsluggable.diagnostic(origin));
                continue;
            }
        };
        out.push(Clause {
            identity,
            language: clause.language.clone(),
            clause_id: clause.clause_id.clone(),
            text: text.clone(),
            source_span: span,
            origin: Origin::Source(origin),
        });
    }
    sink.finish_with(out)
}

/// The `clause_id`s of `refs`, each once, in the engine's order.
fn clause_ids(refs: &[ClauseRef]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    refs.iter()
        .filter(|r| seen.insert(r.clause_id.as_str()))
        .map(|r| r.clause_id.clone())
        .collect()
}

/// Lower every `OperationDecl` of `extraction` to an operation (FR-094
/// "Operations"). `resolutions` are the classifications of the record's
/// parameter, return, and failure tokens; `rows` are the operations'
/// loci re-read from the document. The result carries any non-blocking
/// parameter diagnostics with the operations.
#[implements("FR-093-AC-8", "FR-157-AC-27")]
pub fn lower_operations(
    extraction: &SemanticExtraction,
    resolutions: &[Resolved],
    rows: &[OperationLocus],
    ctx: &ArtifactContext<'_>,
) -> Result<(Vec<Operation>, Vec<Diagnostic>), LowerError> {
    let decls = extraction.operations.as_deref().unwrap_or(&[]);
    let mut sink = Sink::default();
    let mut out = Vec::with_capacity(decls.len());
    for decl in decls {
        let located = rows.iter().find(|r| r.name == decl.name);
        let heading = located
            .map(|r| ctx.at(r.line, 1))
            .unwrap_or_else(|| ctx.head());
        let identity = match ctx.package.operation_identity(ctx.id, &decl.name) {
            Ok(identity) => identity,
            Err(unsluggable) => {
                sink.push(unsluggable.diagnostic(heading));
                continue;
            }
        };
        let params = lower_params(decl, resolutions, located, ctx, &mut sink)?;
        let returns = match &decl.returns {
            Some(type_ref) => {
                let resolved = resolutions
                    .iter()
                    .find(|r| {
                        r.artifact == ctx.id
                            && r.site
                                == Site::Returns {
                                    operation: decl.name.clone(),
                                }
                    })
                    .and_then(|r| r.resolution.type_ref(ctx.package));
                let Some(type_ref_identity) = resolved else {
                    return Err(LowerError::Unresolved {
                        field: format!("{}.{RETURNS}", decl.name),
                    });
                };
                Some(Returns {
                    type_ref: type_ref_identity,
                    decimal: type_ref.decimal.clone(),
                    multiplicity: crate::document::normalized_multiplicity(
                        type_ref
                            .multiplicity
                            .clone()
                            .unwrap_or_else(Multiplicity::one),
                    ),
                    nullable: false,
                })
            }
            None => None,
        };
        let fails = decl.fails.as_ref().map(|failure| {
            let type_ref = resolutions
                .iter()
                .find(|r| {
                    r.artifact == ctx.id
                        && matches!(&r.site, Site::Fails { operation } if operation == &decl.name)
                })
                .and_then(|r| r.resolution.type_ref(ctx.package))
                // Bundle type identities have only one segment after the package.
                // This placeholder cannot name a type and the reader must refuse it.
                .unwrap_or_else(|| {
                    format!(
                        "ix://{}/{UNRESOLVED_SEGMENT}/{}",
                        ctx.package.package(),
                        failure.type_name
                    )
                });
            OperationFailure {
                type_ref,
                source_span: Locus::from_span(&failure.source_span),
            }
        });
        out.push(Operation {
            identity,
            name: decl.name.clone(),
            params,
            returns,
            fails,
            pre: clause_ids(&decl.pre),
            post: clause_ids(&decl.post),
            origin: Origin::Source(heading),
        });
    }
    if sink.blocked {
        Err(LowerError::Blocked(sink.diagnostics))
    } else {
        Ok((out, sink.diagnostics))
    }
}

/// The parameters of one operation as FR-093 fields under
/// `param/<record-slug>-<op-slug>-<param-slug>`, each at its row.
fn lower_params(
    decl: &OperationDecl,
    resolutions: &[Resolved],
    located: Option<&OperationLocus>,
    ctx: &ArtifactContext<'_>,
    sink: &mut Sink,
) -> Result<Vec<Field>, LowerError> {
    let mut out = Vec::with_capacity(decl.params.len());
    for (index, param) in decl.params.iter().enumerate() {
        let locus = located
            .and_then(|r| locate(&r.params, index, &param.name))
            .map(|r| ctx.at(r.line, r.column))
            .unwrap_or_else(|| ctx.head());
        let resolved = resolutions
            .iter()
            .find(|r| {
                r.artifact == ctx.id
                    && r.field == param.name
                    && r.site
                        == Site::Param {
                            operation: decl.name.clone(),
                        }
            })
            .map(|r| &r.resolution);
        let identity = match ctx.package.param_identity(ctx.id, &decl.name, &param.name) {
            Ok(identity) => identity,
            Err(unsluggable) => {
                sink.push(unsluggable.diagnostic(locus));
                continue;
            }
        };
        out.push(lower_field(
            param, None, resolved, identity, locus, ctx, sink,
        )?);
    }
    Ok(out)
}
