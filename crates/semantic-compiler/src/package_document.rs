//! Schema-first admission for the documents that drive package resolution.

use std::sync::OnceLock;

use agent_ix_semantic_ir::diag::child;
use agent_ix_semantic_ir::json::positions::{parse_with_positions, Position, Positions, Token};
use agent_ix_semantic_ir::json::{JsonError, ReadLimits};
use agent_ix_semantic_schema::{COMMON, MAPPING, PACKAGE_MANIFEST, PROFILE};
use ix_trace_rs::implements;
use jsonschema::error::ValidationErrorKind;
use jsonschema::{Draft, Registry, Validator};
use serde_json::Value;

/// One of the published package resolution documents.
#[derive(Clone, Copy, Debug)]
pub enum DocumentKind {
    /// A package's manifest.
    Manifest,
    /// A selected representation mapping.
    Mapping,
    /// A selected compilation profile.
    Profile,
}

impl DocumentKind {
    fn validator(self) -> Result<&'static Validator, PackageDocumentError> {
        static MANIFEST_VALIDATOR: OnceLock<Result<Validator, String>> = OnceLock::new();
        static MAPPING_VALIDATOR: OnceLock<Result<Validator, String>> = OnceLock::new();
        static PROFILE_VALIDATOR: OnceLock<Result<Validator, String>> = OnceLock::new();
        let (schema, validator) = match self {
            Self::Manifest => (PACKAGE_MANIFEST, &MANIFEST_VALIDATOR),
            Self::Mapping => (MAPPING, &MAPPING_VALIDATOR),
            Self::Profile => (PROFILE, &PROFILE_VALIDATOR),
        };
        validator
            .get_or_init(|| compile_validator(schema))
            .as_ref()
            .map_err(|message| PackageDocumentError::EmbeddedSchema(message.clone()))
    }

    fn diagnostic_code(self) -> &'static str {
        match self {
            Self::Manifest => "agent-ix.compiler.INVALID_MANIFEST",
            Self::Mapping => "agent-ix.compiler.INVALID_MAPPING",
            Self::Profile => "agent-ix.compiler.INVALID_PROFILE",
        }
    }
}

fn compile_validator(schema: &str) -> Result<Validator, String> {
    let common: Value = serde_json::from_str(COMMON).map_err(|error| error.to_string())?;
    let schema: Value = serde_json::from_str(schema).map_err(|error| error.to_string())?;
    let common_id = common["$id"]
        .as_str()
        .ok_or("published common schema has no identifier")?;
    let registry = Registry::new()
        .add(
            common_id,
            Draft::Draft202012.create_resource(common.clone()),
        )
        .and_then(|registry| registry.prepare())
        .map_err(|error| error.to_string())?;
    jsonschema::draft202012::options()
        .with_registry(&registry)
        .should_validate_formats(true)
        .build(&schema)
        .map_err(|error| error.to_string())
}

/// One schema refusal at an authored JSON pointer and source position.
#[derive(Debug)]
pub struct PackageFinding {
    /// The document-specific compiler diagnostic code.
    pub code: &'static str,
    /// RFC 6901 pointer into the document.
    pub pointer: String,
    /// Position of the key, value or closest present ancestor.
    pub position: Position,
    /// The validator's explanation.
    pub message: String,
}

/// Why a package document could not be admitted.
#[derive(Debug)]
pub enum PackageDocumentError {
    /// Malformed or oversized JSON.
    Parse(JsonError),
    /// The schema validator could not represent an otherwise parsed input value.
    Instance(String),
    /// An embedded published schema could not be prepared.
    EmbeddedSchema(String),
    /// One or more located schema refusals.
    Invalid(Vec<PackageFinding>),
}

/// A validated document with locations in its original source text.
#[derive(Debug)]
pub struct PackageDocument<'source> {
    /// The admitted instance.
    pub value: Value,
    positions: Positions<'source>,
}

impl PackageDocument<'_> {
    /// A key position, or the closest present ancestor for an absent member.
    pub fn locate(&self, pointer: &str) -> Position {
        self.positions.locate(pointer, Token::Key)
    }
}

/// Validates one text document against the embedded Draft 2020-12 contract.
///
/// The caller bounds filesystem reads before passing text to this function.
#[implements("FR-047-AC-6")]
pub fn admit_document(
    kind: DocumentKind,
    text: &str,
    limits: ReadLimits,
) -> Result<PackageDocument<'_>, PackageDocumentError> {
    let (_, positions) = parse_with_positions(text, limits).map_err(PackageDocumentError::Parse)?;
    let value = serde_json::from_str(text)
        .map_err(|error| PackageDocumentError::Instance(error.to_string()))?;
    let validator = kind.validator()?;
    let mut findings = Vec::new();
    for error in validator.iter_errors(&value) {
        let path = error.instance_path().to_string();
        let pointers = match error.kind() {
            ValidationErrorKind::AdditionalProperties { unexpected } => {
                unexpected.iter().map(|key| child(&path, key)).collect()
            }
            ValidationErrorKind::Required { property } => {
                vec![property
                    .as_str()
                    .map_or(path.clone(), |key| child(&path, key))]
            }
            _ => vec![path],
        };
        let message = error.to_string();
        findings.extend(pointers.into_iter().map(|pointer| PackageFinding {
            position: positions.locate(&pointer, Token::Key),
            pointer,
            code: kind.diagnostic_code(),
            message: message.clone(),
        }));
    }
    if findings.is_empty() {
        Ok(PackageDocument { value, positions })
    } else {
        findings.sort_by(|left, right| {
            left.pointer
                .cmp(&right.pointer)
                .then(left.message.cmp(&right.message))
        });
        Err(PackageDocumentError::Invalid(findings))
    }
}

#[cfg(test)]
mod tests {
    use super::{admit_document, DocumentKind, PackageDocumentError, Position, ReadLimits};
    use ix_trace_rs::trace;

    const LIMITS: ReadLimits = ReadLimits {
        max_bytes: 64 * 1024,
        max_depth: Some(32),
    };

    #[test]
    #[trace("FR-047-AC-6")]
    fn admits_published_documents_and_resolves_the_embedded_common_schema() {
        let manifest = include_str!("../../../fixtures/semantic/v1/positive/package-manifest.json");
        let mapping = include_str!("../../../fixtures/semantic/v1/positive/mapping.json");
        let profile = include_str!("../../../fixtures/semantic/v1/positive/profile.json");
        for (kind, text) in [
            (DocumentKind::Manifest, manifest),
            (DocumentKind::Mapping, mapping),
            (DocumentKind::Profile, profile),
        ] {
            admit_document(kind, text, LIMITS).unwrap();
        }
    }

    #[test]
    #[trace("FR-047-AC-6", "FR-047-AC-7")]
    fn locates_schema_errors_at_the_key_or_the_nearest_present_ancestor() {
        let text = "{\n  \"package\": {\n    \"identity\": 3\n  }\n}";
        let error = admit_document(DocumentKind::Manifest, text, LIMITS).unwrap_err();
        let PackageDocumentError::Invalid(findings) = error else {
            panic!("expected package schema findings, got {error:?}");
        };
        assert!(findings
            .iter()
            .all(|finding| finding.code == "agent-ix.compiler.INVALID_MANIFEST"));
        for (pointer, position) in [
            ("/package/identity", Position { line: 3, column: 5 }),
            ("/package/version", Position { line: 2, column: 3 }),
        ] {
            let finding = findings
                .iter()
                .find(|finding| finding.pointer == pointer)
                .unwrap();
            assert_eq!(finding.position, position);
        }
    }
}
