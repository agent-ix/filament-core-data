//! The author guide: its named command blocks and the hosts it advertises.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use ix_trace_rs::implements;

use crate::artifacts::{invalid, Result};

const LOCATION: &str = "docs/author-a-module.md";

/// The public directory of the semantic-core packages.
pub(super) const SEMANTIC_CORE_LOCATION: &str =
    "https://registry.npmjs.org/@agent-ix/semantic-core/-";

/// The lowest glibc version on which a bundle runs.
pub(super) const LOWEST_GLIBC: (u32, u32) = (2, 35);

pub(super) struct Guide(String);

impl Guide {
    pub(super) fn read(source: &Path) -> Result<Self> {
        Ok(Self(fs::read_to_string(source.join(LOCATION))?))
    }

    /// The commands of the one shell block with this name.
    pub(super) fn block(&self, name: &str) -> Result<String> {
        let opening = format!("\n```sh {name}\n");
        let mut parts = self.0.split(&opening).skip(1);
        let (Some(rest), None) = (parts.next(), parts.next()) else {
            return Err(invalid(format!("the guide needs one command block {name}")).into());
        };
        let (commands, _) = rest
            .split_once("\n```")
            .ok_or_else(|| invalid(format!("the guide's block {name} has no end")))?;
        Ok(commands.to_owned())
    }

    /// The commands of a block that contain `text`, with continued lines joined.
    pub(super) fn line(&self, name: &str, text: &str) -> Result<String> {
        self.block(name)?
            .replace("\\\n", "")
            .lines()
            .find(|line| line.contains(text))
            .map(|line| line.trim().to_owned())
            .ok_or_else(|| invalid(format!("the guide's block {name} has no {text}")).into())
    }

    /// The one semantic-core version that the guide names, in its text, its
    /// commands and the schemas of its example module.
    #[implements("FR-190-AC-6")]
    pub(super) fn semantic_core(&self) -> Result<String> {
        let versions = ["semantic-core-", "semantic-core/", "semantic-core` "]
            .iter()
            .flat_map(|name| self.0.split(name).skip(1))
            .filter_map(|rest| {
                rest.split(|letter: char| !letter.is_ascii_digit() && letter != '.')
                    .next()
            })
            .map(|version| version.trim_end_matches('.'))
            .filter(|version| !version.is_empty())
            .collect::<BTreeSet<_>>();
        let mut versions = versions.into_iter();
        match (versions.next(), versions.next()) {
            (Some(version), None) => Ok(version.to_owned()),
            (first, second) => Err(invalid(format!(
                "the guide needs one semantic-core version, and names {first:?} and {second:?}"
            ))
            .into()),
        }
    }

    /// The advertised hosts, each with its stated lowest glibc version.
    fn hosts(&self) -> BTreeMap<&str, &str> {
        let section = self
            .0
            .split_once("\n## Supported hosts\n")
            .map_or("", |(_, section)| section);
        section
            .lines()
            .skip_while(|line| !line.starts_with('|'))
            .take_while(|line| line.starts_with('|'))
            .skip(2)
            .filter_map(|row| {
                let mut cells = row.trim_matches('|').split('|').map(str::trim);
                Some((cells.next()?.trim_matches('`'), cells.next_back()?))
            })
            .collect()
    }

    /// Require the advertised hosts to be exactly the hosts with a staged bundle.
    #[implements("FR-190-AC-1", "FR-190-AC-12")]
    pub(super) fn check_hosts(&self, staged: &[&str]) -> Result<()> {
        let (major, minor) = LOWEST_GLIBC;
        let glibc = format!("{major}.{minor}");
        let expected = staged
            .iter()
            .map(|host| (*host, glibc.as_str()))
            .collect::<BTreeMap<_, _>>();
        let advertised = self.hosts();
        if advertised.is_empty() || advertised != expected {
            return Err(invalid(format!(
                "the guide advertises {advertised:?} and the staged bundles are for {expected:?}"
            ))
            .into());
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use agent_ix_semantic_compiler::release_support::HOSTS;
    use agent_ix_semantic_compiler::support::SETUP;
    use ix_trace_rs::trace;

    use super::*;

    pub(crate) fn tracked() -> Guide {
        Guide::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    }

    #[test]
    #[trace("FR-190-AC-1", "FR-190-AC-12", "TC-2590", "TC-2601")]
    fn the_guide_advertises_only_hosts_with_a_bundle() {
        let guide = tracked();
        guide.check_hosts(&HOSTS).unwrap();
        assert!(guide.check_hosts(&[]).is_err());
        assert!(guide.check_hosts(&[HOSTS[0], "aarch64-linux"]).is_err());

        let row = guide
            .0
            .lines()
            .find(|line| line.starts_with("| `x86_64-linux`"))
            .unwrap();
        let extra = row.replace("x86_64", "aarch64");
        let two = Guide(guide.0.replace(row, &format!("{row}\n{extra}")));
        let refusal = two.check_hosts(&HOSTS).unwrap_err().to_string();
        assert!(refusal.contains("aarch64-linux"), "{refusal}");
        let none = Guide(guide.0.replace(&format!("{row}\n"), ""));
        assert!(none.check_hosts(&[]).is_err());
        let later = Guide(guide.0.replace(row, &row.replace("2.35", "2.36")));
        assert!(later.check_hosts(&HOSTS).is_err());
    }

    #[test]
    #[trace("FR-190-AC-3", "TC-2592")]
    fn the_guide_and_the_messages_give_the_same_setup_command() {
        let setup = tracked().block("setup").unwrap();
        let bundle = format!(
            "semantic-compiler-{}-{}",
            env!("CARGO_PKG_VERSION"),
            HOSTS[0]
        );
        assert_eq!(setup, format!("{} {bundle}/python", SETUP.join(" ")));
    }

    #[test]
    #[trace("FR-190-AC-6", "TC-2595")]
    fn the_guide_names_one_semantic_core_version() {
        let guide = tracked();
        let version = guide.semantic_core().unwrap();
        for stated in [
            format!("`@agent-ix/semantic-core` {version}"),
            format!("{SEMANTIC_CORE_LOCATION}/semantic-core-{version}.tgz"),
            format!("https://schemas.agent-ix.org/semantic-core/{version}/FieldDecl.json"),
        ] {
            assert!(guide.0.contains(&stated), "{stated}");
            let other = Guide(guide.0.replace(&stated, &stated.replace(&version, "0.0.1")));
            assert!(other.semantic_core().is_err(), "{stated}");
        }
        assert!(Guide(String::new()).semantic_core().is_err());
    }

    #[test]
    #[trace("FR-190-AC-7", "TC-2596")]
    fn the_guide_names_the_locked_consumer_packages() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let guide = tracked().0;
        for (lockfile, entry, key, stated) in [
            (
                "pnpm-lock.yaml",
                "\n      typescript:\n",
                "version: ",
                "`typescript` ",
            ),
            ("pnpm-lock.yaml", "\n      ajv:\n", "version: ", "`ajv` "),
            (
                "poetry.lock",
                "\nname = \"pydantic\"\n",
                "version = \"",
                "`pydantic` ",
            ),
            (
                "Cargo.lock",
                "\nname = \"serde_json\"\n",
                "version = \"",
                "serde_json = \"=",
            ),
        ] {
            let lock = fs::read_to_string(root.join(lockfile)).unwrap();
            let (_, rest) = lock.split_once(entry).unwrap();
            let (_, rest) = rest.split_once(key).unwrap();
            let version = rest.split(['\n', '"']).next().unwrap();
            assert!(
                guide.contains(&format!("{stated}{version}")),
                "the guide does not state {stated}{version}"
            );
        }
    }

    #[test]
    #[trace("FR-190-AC-11", "TC-2600")]
    fn an_absent_repeated_or_open_block_is_refused() {
        let guide = |text: &str| Guide(text.to_owned());
        let one = "\n```sh a\nfirst \\\n  second\n```\n";
        assert_eq!(guide(one).block("a").unwrap(), "first \\\n  second");
        assert_eq!(guide(one).line("a", "second").unwrap(), "first   second");
        assert!(guide(one).line("a", "third").is_err());
        assert!(guide(one).block("b").is_err());
        assert!(guide(&one.repeat(2)).block("a").is_err());
        assert!(guide("\n```sh a\nfirst\n").block("a").is_err());
    }
}
