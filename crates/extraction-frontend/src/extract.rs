//! One `SemanticExtraction` per object-typed artifact (FR-091 "Extraction").
//!
//! The engine reads every declaration; this module only decides which
//! documents to hand it, under which context, and records what it says.
//!
//! # The object type's model tables
//!
//! quire-rs FR-075 reads a model table (`States`, `Transitions`, `Workflow`
//! steps, `Ubiquitous Language`, `Members`, `Values`) only where the object
//! type's `body_extraction` declares a `table_row` locator for it, and
//! refuses one it does not declare. The frontend hands that typed DSL to
//! the engine with `SemanticContext::with_body_extraction` (quire-rs#442).

use std::collections::BTreeMap;

use ix_trace_rs::implements;
use quire_rs::semantic::{
    extract_semantic, RelationVocabulary, RequiredSections, SemanticContext, SemanticExtraction,
    FIELD_LINKS_TOKEN, LOCATED_RELATIONSHIPS_TOKEN, RECORD_SECTIONS_TOKEN, RELATIONSHIPS_TOKEN,
};

use crate::bundle::{Bundle, Document, ObjectType};
use crate::diagnostics::{Code, Diagnostic, Locus};

/// The engine's extraction of one object-typed artifact.
#[derive(Debug, Clone)]
pub struct Extracted {
    /// Frontmatter `id`.
    pub id: String,
    /// Bundle-root-relative document path.
    pub path: String,
    /// Frontmatter `object`: the declaring object type.
    pub object: String,
    /// Semantic declarations and findings returned by the extraction engine.
    pub extraction: SemanticExtraction,
}

/// Every extraction keyed by artifact id, in id order, plus the frontend's
/// diagnostics: `UNKNOWN_OBJECT_TYPE` per undeclared type and one
/// `ENGINE_DIAGNOSTIC` per engine diagnostic, in the engine's order.
#[derive(Debug, Clone, Default)]
pub struct Extractions {
    /// Engine results indexed by the authored artifact identifier.
    pub artifacts: BTreeMap<String, Extracted>,
    /// Findings raised while identifying object types and running the engine.
    pub diagnostics: Vec<Diagnostic>,
}

/// The engine context `document` is extracted under: its object type's
/// semantic module, the bundle index, the bundle's source identity and the
/// object type's body-extraction locators.
#[implements("FR-094-AC-18")]
pub(crate) fn context_for(
    bundle: &Bundle,
    document: &Document,
    object_type: &ObjectType,
) -> SemanticContext {
    let mut context = SemanticContext::new(
        object_type.semantic.clone(),
        document.path(),
        bundle.index().clone(),
    )
    .with_source_identity(bundle.package().source_identity());
    let mappings = &object_type.semantic.mappings;
    let located_relationships = [RELATIONSHIPS_TOKEN, LOCATED_RELATIONSHIPS_TOKEN]
        .iter()
        .all(|&token| mappings.iter().any(|mapping| mapping == token));
    // The links of a field are read by the verbs its type allows.
    if located_relationships || mappings.iter().any(|mapping| mapping == FIELD_LINKS_TOKEN) {
        context = context
            .with_object_type(&object_type.archetype.name)
            .with_relation_vocabulary(RelationVocabulary::from_registry(
                bundle.registry(),
                &object_type.archetype,
            ));
    }
    if located_relationships
        || mappings
            .iter()
            .any(|mapping| mapping == RECORD_SECTIONS_TOKEN)
    {
        if let Some(schema) = object_type.archetype.data_schema.as_deref() {
            let empty = BTreeMap::new();
            context = context.with_data_schema(schema).with_record_schema(
                schema,
                object_type
                    .archetype
                    .data_schema_documents
                    .as_deref()
                    .unwrap_or(&empty),
            );
        }
    }
    match object_type.archetype.body_extraction() {
        Some(dsl) => context.with_body_extraction(dsl),
        None => context,
    }
}

/// Extract every document whose `object` a loaded module declares.
#[implements("FR-143-AC-18")]
pub fn extract(bundle: &Bundle) -> Extractions {
    let source_identity = bundle.package().source_identity();
    let mut out = Extractions::default();
    for document in bundle.documents() {
        // Requirement, use-case, and review artifacts are not declarations.
        let Some(object) = document.object() else {
            continue;
        };
        let Some(object_type) = bundle.object_type(object) else {
            out.diagnostics.push(Diagnostic::frontend(
                Code::UnknownObjectType,
                format!(
                    "{} declares `object: {object}`, which no loaded module declares",
                    document.path()
                ),
                Some(Locus::head(&source_identity, document.path())),
            ));
            continue;
        };
        let dsl = object_type.archetype.body_extraction();
        let required = dsl
            .map(RequiredSections::from_extraction)
            .unwrap_or_default();
        let context = context_for(bundle, document, object_type);
        let extraction = extract_semantic(document.raw(), &context, &required);
        for diagnostic in &extraction.diagnostics {
            if diagnostic.code == "semantic.record-key-no-block"
                && diagnostic.section.as_ref().is_some_and(|section| {
                    section
                        .chars()
                        .filter(|c| !matches!(c, ' ' | '-' | '_'))
                        .flat_map(char::to_lowercase)
                        .eq("statefield".chars())
                })
            {
                out.diagnostics.push(Diagnostic::frontend(
                    Code::ArtifactNotLowered,
                    "State Field requires one inline-code property identifier",
                    diagnostic.source_span.as_ref().map(Locus::from_span),
                ));
            } else if diagnostic.code == "agent-ix.semantic-core.MISSING_DECIMAL_POLICY" {
                let locus = diagnostic.line.map(|line| {
                    Locus::new(
                        &source_identity,
                        document.path(),
                        line,
                        diagnostic.column.unwrap_or(1),
                    )
                });
                out.diagnostics.push(Diagnostic::frontend(
                    Code::DecimalPolicyMissing,
                    diagnostic.message.clone(),
                    locus,
                ));
            } else {
                out.diagnostics.push(Diagnostic::engine(
                    diagnostic,
                    &source_identity,
                    document.path(),
                ));
            }
        }
        out.artifacts.insert(
            document.id().to_string(),
            Extracted {
                id: document.id().to_string(),
                path: document.path().to_string(),
                object: object.to_string(),
                extraction,
            },
        );
    }
    out
}
