//! NotEnumValuesConstraintKeyword
//!
//! Semantic identity: ix://agent-ix/semantic-core/NotEnumValuesConstraintKeyword.

use serde::{Deserialize, Serialize};

/// NotEnumValuesConstraintKeyword
///
/// Semantic identity: ix://agent-ix/semantic-core/NotEnumValuesConstraintKeyword.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum NotEnumValuesConstraintKeyword {
    /// notEnumValues
    ///
    /// Semantic identity: ix://agent-ix/semantic-core/NotEnumValuesConstraintKeyword/variant/notEnumValues.
    #[serde(rename = "notEnumValues")]
    NotEnumValues,
}

impl NotEnumValuesConstraintKeyword {
    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}
