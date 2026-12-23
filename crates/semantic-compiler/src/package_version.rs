//! Import constraints and candidate precedence for compiler package resolution.

use std::cmp::Ordering;

use ix_trace_rs::implements;

#[derive(Clone, Copy, Debug)]
struct Version<'a> {
    release: [&'a str; 3],
    prerelease: Option<&'a str>,
}

impl<'a> Version<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        let (without_build, build) = split_suffix(text, '+')?;
        let (release, prerelease) = split_suffix(without_build, '-')?;
        let mut numbers = release.split('.');
        let release = [numbers.next()?, numbers.next()?, numbers.next()?];
        if numbers.next().is_some()
            || !release
                .iter()
                .all(|part| digits(part) && (part.len() == 1 || !part.starts_with('0')))
        {
            return None;
        }
        for suffix in [build, prerelease].into_iter().flatten() {
            if !suffix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'))
            {
                return None;
            }
        }
        Some(Self {
            release,
            prerelease,
        })
    }

    fn precedence(self, other: Self) -> Ordering {
        for (left, right) in self.release.into_iter().zip(other.release) {
            let order = compare_digits(left, right);
            if order != Ordering::Equal {
                return order;
            }
        }
        match (self.prerelease, other.prerelease) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(left), Some(right)) => compare_prereleases(left, right),
        }
    }
}

/// The three release numbers of a version, without pre-release and build suffixes.
/// A text that equals its own release part is a release version.
#[implements("FR-155-AC-10")]
pub fn release_part(text: &str) -> Option<String> {
    Version::parse(text).map(|version| version.release.join("."))
}

fn split_suffix(text: &str, separator: char) -> Option<(&str, Option<&str>)> {
    match text.split_once(separator) {
        Some((_, "")) => None,
        Some((head, tail)) => Some((head, Some(tail))),
        None => Some((text, None)),
    }
}

fn digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn compare_digits(left: &str, right: &str) -> Ordering {
    let left = left.trim_start_matches('0');
    let right = right.trim_start_matches('0');
    left.len().cmp(&right.len()).then_with(|| left.cmp(right))
}

fn compare_prereleases(left: &str, right: &str) -> Ordering {
    let mut right_parts = right.split('.');
    for left_part in left.split('.') {
        let Some(right_part) = right_parts.next() else {
            return Ordering::Greater;
        };
        let order = match (digits(left_part), digits(right_part)) {
            (true, true) => compare_digits(left_part, right_part),
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => left_part.cmp(right_part),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    if right_parts.next().is_some() {
        Ordering::Less
    } else {
        Ordering::Equal
    }
}

/// A checked import constraint borrowing its authored version.
#[derive(Clone, Copy, Debug)]
pub struct VersionConstraint<'a> {
    base: Version<'a>,
    caret: bool,
}

impl<'a> VersionConstraint<'a> {
    /// Parses an exact or caret version. Returns `None` for unsupported syntax.
    #[implements("FR-047-AC-11")]
    pub fn parse(text: &'a str) -> Option<Self> {
        let caret = text.starts_with('^');
        let base = Version::parse(text.strip_prefix('^').unwrap_or(text))?;
        Some(Self { base, caret })
    }

    fn admits(self, candidate: Version<'_>) -> bool {
        let precedence = candidate.precedence(self.base);
        if !self.caret {
            return precedence == Ordering::Equal;
        }
        if candidate.prerelease.is_some()
            && (self.base.prerelease.is_none() || candidate.release != self.base.release)
        {
            return false;
        }
        let matching_parts = match self.base.release {
            ["0", "0", _] => 3,
            ["0", _, _] => 2,
            _ => 1,
        };
        precedence != Ordering::Less
            && candidate.release[..matching_parts] == self.base.release[..matching_parts]
    }
}

/// Selects the highest admitted version from candidates in search-path order.
///
/// Versions with equal precedence preserve the first candidate. Callers check
/// candidate manifests against the published schema before making a selection.
#[implements("FR-047-AC-11")]
pub fn select_version<'a>(
    candidates: impl IntoIterator<Item = &'a str>,
    constraints: &[VersionConstraint<'_>],
) -> Option<&'a str> {
    let mut best: Option<(&str, Version<'_>)> = None;
    for spelling in candidates {
        let Some(version) = Version::parse(spelling) else {
            continue;
        };
        if constraints
            .iter()
            .all(|constraint| constraint.admits(version))
            && best.is_none_or(|(_, current)| version.precedence(current) == Ordering::Greater)
        {
            best = Some((spelling, version));
        }
    }
    best.map(|(spelling, _)| spelling)
}

#[cfg(test)]
mod tests {
    use super::{select_version, VersionConstraint};
    use ix_trace_rs::trace;

    #[test]
    #[trace("FR-047-AC-11")]
    fn chooses_the_highest_version_satisfying_all_constraints() {
        assert!(VersionConstraint::parse(">=1.0.0").is_none());
        let caret = VersionConstraint::parse("^1.2.0").unwrap();
        let exact = VersionConstraint::parse("1.3.0").unwrap();
        let candidates = ["1.3.0", "1.9.0", "2.0.0", "1.10.0-beta"];
        assert_eq!(select_version(candidates, &[caret]), Some("1.9.0"));
        assert_eq!(select_version(candidates, &[caret, exact]), Some("1.3.0"));
        assert_eq!(select_version(["1.9.0"], &[exact]), None);
    }

    #[test]
    #[trace("FR-047-AC-11")]
    fn compares_prereleases_and_preserves_search_order_at_equal_precedence() {
        let caret = VersionConstraint::parse("^0.2.3-alpha.1").unwrap();
        assert_eq!(
            select_version(
                [
                    "0.2.3-alpha.2",
                    "0.2.3-alpha.10+a",
                    "0.2.3-alpha.10+b",
                    "0.2.4-beta",
                    "0.3.0"
                ],
                &[caret],
            ),
            Some("0.2.3-alpha.10+a"),
        );
        let exact_line = VersionConstraint::parse("^0.0.3").unwrap();
        assert_eq!(
            select_version(["0.0.3", "0.0.4"], &[exact_line]),
            Some("0.0.3")
        );
    }
}
