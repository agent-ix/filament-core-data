//! UnitSymbol
//!
//! Semantic identity: ix://agent-ix/semantic-core/UnitSymbol.
//!
//! Unknown policy: `reject`, which is inert for a
//! `scalar` — the kind has no unknown member for a policy to govern. The
//! declared value is carried verbatim in this type's metadata constant.

use serde::{Deserialize, Serialize};

/// The pattern of ix://agent-ix/semantic-core/UnitSymbol/constraint/pattern, lowered to a matcher program.
const UNIT_SYMBOL_PATTERN_0: &[crate::support::MatcherInst] = &[
    crate::support::MatcherInst::Bol,
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(33, 126)],
    },
    crate::support::MatcherInst::Split(1, 3),
    crate::support::MatcherInst::Eol,
    crate::support::MatcherInst::Match,
];

/// UnitSymbol
///
/// Semantic identity: ix://agent-ix/semantic-core/UnitSymbol.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct UnitSymbol(String);

impl UnitSymbol {
    /// Builds the value, enforcing every constraint the contract declares
    /// on it. Deserialization routes through this constructor, so a value
    /// that violates a constraint cannot arrive from the wire either.
    pub fn try_new(value: String) -> Result<Self, crate::support::ValidationError> {
        {
            if crate::support::matches_pattern(UNIT_SYMBOL_PATTERN_0, value.as_str())
                != crate::support::MatchOutcome::Matched
            {
                return Err(crate::support::ValidationError::with_input(
                    "ix://agent-ix/semantic-core/UnitSymbol/constraint/pattern",
                    "pattern",
                    "",
                    "^[!-~]+$",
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

impl<'de> Deserialize<'de> for UnitSymbol {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let inner = <String as Deserialize>::deserialize(deserializer)?;
        Self::try_new(inner).map_err(serde::de::Error::custom)
    }
}
