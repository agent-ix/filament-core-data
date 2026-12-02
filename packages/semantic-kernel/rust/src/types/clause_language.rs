//! ClauseLanguage
//!
//! Semantic identity: ix://agent-ix/semantic-core/ClauseLanguage.
//!
//! Unknown policy: `reject`, which is inert for a
//! `scalar` — the kind has no unknown member for a policy to govern. The
//! declared value is carried verbatim in this type's metadata constant.

use serde::{Deserialize, Serialize};

/// The pattern of ix://agent-ix/semantic-core/ClauseLanguage/constraint/pattern, lowered to a matcher program.
const CLAUSE_LANGUAGE_PATTERN_0: &[crate::support::MatcherInst] = &[
    crate::support::MatcherInst::Bol,
    crate::support::MatcherInst::Split(2, 11),
    crate::support::MatcherInst::Char(102),
    crate::support::MatcherInst::Char(105),
    crate::support::MatcherInst::Char(108),
    crate::support::MatcherInst::Char(97),
    crate::support::MatcherInst::Char(109),
    crate::support::MatcherInst::Char(101),
    crate::support::MatcherInst::Char(110),
    crate::support::MatcherInst::Char(116),
    crate::support::MatcherInst::Jump(41),
    crate::support::MatcherInst::Split(12, 16),
    crate::support::MatcherInst::Char(111),
    crate::support::MatcherInst::Char(99),
    crate::support::MatcherInst::Char(108),
    crate::support::MatcherInst::Jump(41),
    crate::support::MatcherInst::Split(17, 23),
    crate::support::MatcherInst::Char(115),
    crate::support::MatcherInst::Char(121),
    crate::support::MatcherInst::Char(115),
    crate::support::MatcherInst::Char(109),
    crate::support::MatcherInst::Char(108),
    crate::support::MatcherInst::Jump(41),
    crate::support::MatcherInst::Split(24, 32),
    crate::support::MatcherInst::Char(102),
    crate::support::MatcherInst::Char(114),
    crate::support::MatcherInst::Char(101),
    crate::support::MatcherInst::Char(116),
    crate::support::MatcherInst::Char(105),
    crate::support::MatcherInst::Char(115),
    crate::support::MatcherInst::Char(104),
    crate::support::MatcherInst::Jump(41),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (97, 122)],
    },
    crate::support::MatcherInst::Split(34, 36),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(45, 46), (48, 57), (97, 122)],
    },
    crate::support::MatcherInst::Jump(33),
    crate::support::MatcherInst::Char(58),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(48, 57), (65, 90), (97, 122)],
    },
    crate::support::MatcherInst::Split(39, 41),
    crate::support::MatcherInst::Class {
        negated: false,
        ranges: &[(45, 46), (48, 57), (65, 90), (95, 95), (97, 122)],
    },
    crate::support::MatcherInst::Jump(38),
    crate::support::MatcherInst::Eol,
    crate::support::MatcherInst::Match,
];

/// ClauseLanguage
///
/// Semantic identity: ix://agent-ix/semantic-core/ClauseLanguage.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(transparent)]
pub struct ClauseLanguage(String);

impl ClauseLanguage {
    /// Builds the value, enforcing every constraint the contract declares
    /// on it. Deserialization routes through this constructor, so a value
    /// that violates a constraint cannot arrive from the wire either.
    pub fn try_new(value: String) -> Result<Self, crate::support::ValidationError> {
        {
            if crate::support::matches_pattern(CLAUSE_LANGUAGE_PATTERN_0, value.as_str())
                != crate::support::MatchOutcome::Matched
            {
                return Err(crate::support::ValidationError::with_input(
                    "ix://agent-ix/semantic-core/ClauseLanguage/constraint/pattern",
                    "pattern",
                    "",
                    "^(filament|ocl|sysml|fretish|[a-z0-9][a-z0-9.-]*:[A-Za-z0-9][A-Za-z0-9._-]*)$",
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

impl<'de> Deserialize<'de> for ClauseLanguage {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let inner = <String as Deserialize>::deserialize(deserializer)?;
        Self::try_new(inner).map_err(serde::de::Error::custom)
    }
}
