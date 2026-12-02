//! SemanticId
//!
//! Semantic identity: ix://agent-ix/semantic-core/SemanticId.
//!
//! Unknown policy: `reject`, which is inert for a
//! `scalar` — the kind has no unknown member for a policy to govern. The
//! declared value is carried verbatim in this type's metadata constant.

use serde::{Deserialize, Serialize};

/// The pattern of ix://agent-ix/semantic-core/SemanticId/constraint/pattern, lowered to a matcher program.
const SEMANTIC_ID_PATTERN_0: &[crate::support::MatcherInst] = &[
    crate::support::MatcherInst::Bol,
    crate::support::MatcherInst::Char(105),
    crate::support::MatcherInst::Char(120),
    crate::support::MatcherInst::Char(58),
    crate::support::MatcherInst::Char(47),
    crate::support::MatcherInst::Char(47),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (97, 122)],
    },
    crate::support::MatcherInst::Split(8, 10),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(45, 46), (48, 57), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Jump(7),
    crate::support::MatcherInst::Char(47),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (65, 90), (97, 122)],
    },
    crate::support::MatcherInst::Split(13, 15),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(45, 58), (65, 90), (95, 95), (97, 122), (126, 126)],
    },
    crate::support::MatcherInst::Jump(12),
    crate::support::MatcherInst::Eol,
    crate::support::MatcherInst::Match,
];

/// SemanticId
///
/// Semantic identity: ix://agent-ix/semantic-core/SemanticId.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct SemanticId(String);

impl SemanticId {
    /// Builds the value, enforcing every constraint the contract declares
    /// on it. Deserialization routes through this constructor, so a value
    /// that violates a constraint cannot arrive from the wire either.
    pub fn try_new(value: String) -> Result<Self, crate::support::ValidationError> {
        {
            if crate::support::matches_pattern(SEMANTIC_ID_PATTERN_0, value.as_str())
                != crate::support::MatchOutcome::Matched
            {
                return Err(crate::support::ValidationError::with_input(
                    "ix://agent-ix/semantic-core/SemanticId/constraint/pattern",
                    "pattern",
                    "",
                    "^ix://[a-z0-9][a-z0-9._-]*/[A-Za-z0-9][A-Za-z0-9._~:/-]*$",
                    value.as_str(),
                ));
            }
        }
        Ok(Self(value))
    }

    /// The wrapped value.
    pub fn get(&self) -> &String {
        &self.0
    }

    /// The wrapped value, consuming the newtype.
    pub fn into_inner(self) -> String {
        self.0
    }

    /// The non-blocking diagnostics this value carries.
    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {
        Vec::new()
    }
}

impl<'de> Deserialize<'de> for SemanticId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let inner = <String as Deserialize>::deserialize(deserializer)?;
        Self::try_new(inner).map_err(serde::de::Error::custom)
    }
}
