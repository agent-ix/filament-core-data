//! EnumValueName
//!
//! Semantic identity: ix://agent-ix/semantic-core/EnumValueName.
//!
//! Unknown policy: `reject`, which is inert for a
//! `scalar` — the kind has no unknown member for a policy to govern. The
//! declared value is carried verbatim in this type's metadata constant.

use serde::{Deserialize, Serialize};

/// The pattern of ix://agent-ix/semantic-core/EnumValueName/constraint/pattern, lowered to a matcher program.
const ENUM_VALUE_NAME_PATTERN_0: &[crate::support::MatcherInst] = &[
    crate::support::MatcherInst::Bol,
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(65, 90), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Split(3, 5),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (65, 90), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Jump(2),
    crate::support::MatcherInst::Split(6, 10),
    crate::support::MatcherInst::Char(45),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (65, 90), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Split(7, 9),
    crate::support::MatcherInst::Jump(5),
    crate::support::MatcherInst::Eol,
    crate::support::MatcherInst::Match,
];

/// EnumValueName
///
/// Semantic identity: ix://agent-ix/semantic-core/EnumValueName.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct EnumValueName(String);

impl EnumValueName {
    /// Builds the value, enforcing every constraint the contract declares
    /// on it. Deserialization routes through this constructor, so a value
    /// that violates a constraint cannot arrive from the wire either.
    pub fn try_new(value: String) -> Result<Self, crate::support::ValidationError> {
        {
            if crate::support::matches_pattern(ENUM_VALUE_NAME_PATTERN_0, value.as_str())
                != crate::support::MatchOutcome::Matched
            {
                return Err(crate::support::ValidationError::with_input(
                    "ix://agent-ix/semantic-core/EnumValueName/constraint/pattern",
                    "pattern",
                    "",
                    "^[A-Za-z_][A-Za-z0-9_]*(?:-[A-Za-z0-9_]+)*$",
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

impl<'de> Deserialize<'de> for EnumValueName {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let inner = <String as Deserialize>::deserialize(deserializer)?;
        Self::try_new(inner).map_err(serde::de::Error::custom)
    }
}
