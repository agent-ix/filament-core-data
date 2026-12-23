//! Licence acceptance and notices for the components a bundle redistributes.

use std::collections::BTreeSet;
use std::fs;
use std::iter::Peekable;
use std::path::Path;
use std::str::SplitWhitespace;

use ix_trace_rs::implements;
use serde::Serialize;
use serde_json::Value;

use crate::artifacts::{invalid, Result};

/// The FR-190 licences that are accepted for any component.
const ACCEPTED: [&str; 11] = [
    "MIT",
    "MIT-0",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "BlueOak-1.0.0",
    "Unicode-3.0",
    "CC0-1.0",
    "PSF-2.0",
];

/// The FR-190 licences that are accepted for the named components only.
const RESTRICTED: [(&str, Ecosystem, &str); 3] = [
    ("MPL-2.0", Ecosystem::Python, "pathspec"),
    ("AGPL-3.0-or-later", Ecosystem::Cargo, "quire-rs"),
    ("AGPL-3.0-or-later", Ecosystem::Cargo, "ix-trace-rs"),
];

const PYTHON_CLASSIFIERS: [(&str, &str); 4] = [
    ("MIT License", "MIT"),
    ("Apache Software License", "Apache-2.0"),
    ("BSD License", "BSD-3-Clause"),
    ("Mozilla Public License 2.0 (MPL 2.0)", "MPL-2.0"),
];

const BON: &str = include_str!("licences/bon.txt");
const JSONSCHEMA: &str = include_str!("licences/jsonschema.txt");
const SIMD: &str = include_str!("licences/simd.txt");
const CHANGE_CASE: &str = include_str!("licences/change-case.txt");

/// Packages published without a licence file: name, version, the licence text of
/// the package's own repository at that version, and where the text comes from.
const STATED_TEXTS: [(&str, &str, &str, &str); 7] = [
    (
        "bon",
        "3.7.0",
        BON,
        "https://github.com/elastio/bon/tree/v3.7.0",
    ),
    (
        "bon-macros",
        "3.7.0",
        BON,
        "https://github.com/elastio/bon/tree/v3.7.0",
    ),
    (
        "jsonschema-regex",
        "0.56.0",
        JSONSCHEMA,
        "https://github.com/Stranger6667/jsonschema/tree/rust-v0.56.0",
    ),
    (
        "jsonschema-value",
        "0.56.0",
        JSONSCHEMA,
        "https://github.com/Stranger6667/jsonschema/tree/rust-v0.56.0",
    ),
    (
        "uuid-simd",
        "0.8.0",
        SIMD,
        "https://github.com/Nugine/simd/tree/v0.8.0",
    ),
    (
        "vsimd",
        "0.8.0",
        SIMD,
        "https://github.com/Nugine/simd/tree/v0.8.0",
    ),
    (
        "change-case",
        "5.4.4",
        CHANGE_CASE,
        "https://github.com/blakeembrey/change-case/tree/change-case@5.4.4",
    ),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Ecosystem {
    Cargo,
    Npm,
    Python,
    Rust,
}

/// One component from outside this repository, as the bill of materials lists it.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Component {
    pub(super) ecosystem: Ecosystem,
    pub(super) name: String,
    pub(super) version: String,
    pub(super) license: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) source: Option<String>,
    #[serde(skip)]
    text: String,
}

impl Component {
    fn new(ecosystem: Ecosystem, name: &str, version: &str, license: &str, text: String) -> Self {
        let mut component = Self {
            ecosystem,
            name: name.to_owned(),
            version: version.to_owned(),
            license: license.to_owned(),
            source: None,
            text,
        };
        if component.text.is_empty() {
            let stated = STATED_TEXTS
                .iter()
                .find(|row| row.0 == name && row.1 == version);
            if let Some((_, _, text, source)) = stated {
                component.text = (*text).to_owned();
                component.source = Some((*source).to_owned());
            }
        }
        component
    }

    fn path(&self) -> String {
        let directory = match self.ecosystem {
            Ecosystem::Cargo => "cargo",
            Ecosystem::Npm => "npm",
            Ecosystem::Python => "python",
            Ecosystem::Rust => "rust",
        };
        format!("notices/{directory}/{}-{}.txt", self.name, self.version)
    }

    fn notice(&self) -> String {
        let source = self
            .source
            .as_ref()
            .map_or_else(String::new, |source| format!("Source: {source}\n"));
        format!(
            "Name: {}\nVersion: {}\nLicence: {}\n{source}\n{}",
            self.name, self.version, self.license, self.text
        )
    }

    fn accepted(&self) -> bool {
        let expression = self
            .license
            .replace('/', " OR ")
            .replace('(', " ( ")
            .replace(')', " ) ");
        let mut tokens = expression.split_whitespace().peekable();
        let listed = |licence: &str| {
            ACCEPTED.contains(&licence)
                || RESTRICTED.contains(&(licence, self.ecosystem, self.name.as_str()))
        };
        alternatives(&mut tokens, &listed) == Some(true) && tokens.next().is_none()
    }
}

type Tokens<'a> = Peekable<SplitWhitespace<'a>>;

/// Whether the listed licences satisfy the next SPDX expression. `None` for a
/// malformed one.
fn alternatives(tokens: &mut Tokens, listed: &dyn Fn(&str) -> bool) -> Option<bool> {
    let mut any = combination(tokens, listed)?;
    while tokens.next_if_eq(&"OR").is_some() {
        any |= combination(tokens, listed)?;
    }
    Some(any)
}

fn combination(tokens: &mut Tokens, listed: &dyn Fn(&str) -> bool) -> Option<bool> {
    let mut all = licence(tokens, listed)?;
    while tokens.next_if_eq(&"AND").is_some() {
        all &= licence(tokens, listed)?;
    }
    Some(all)
}

fn licence(tokens: &mut Tokens, listed: &dyn Fn(&str) -> bool) -> Option<bool> {
    match tokens.next()? {
        "(" => {
            let inner = alternatives(tokens, listed)?;
            (tokens.next()? == ")").then_some(inner)
        }
        ")" | "AND" | "OR" | "WITH" => None,
        name => {
            if tokens.next_if_eq(&"WITH").is_some() {
                // The accepted list names no licence with an exception.
                tokens.next()?;
                return Some(false);
            }
            Some(listed(name))
        }
    }
}

fn is_licence_file(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let code = [".rs", ".js", ".mjs", ".ts", ".py", ".json", ".toml"];
    [
        "license",
        "licence",
        "unlicense",
        "copying",
        "copyright",
        "notice",
        "thirdparty",
        "third-party",
    ]
    .iter()
    .any(|word| name.starts_with(word))
        && !code.iter().any(|suffix| name.ends_with(suffix))
}

/// The licence and notice files of one package directory, in name order.
fn licence_texts(directory: &Path, all: bool) -> Result<String> {
    let mut entries = fs::read_dir(directory)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    let mut texts = String::new();
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !all && !is_licence_file(&name) {
            continue;
        }
        if entry.file_type()?.is_dir() {
            texts.push_str(&licence_texts(&entry.path(), true)?);
        } else {
            let text = String::from_utf8_lossy(&fs::read(entry.path())?).into_owned();
            texts.push_str(&format!("{name}\n\n{}\n\n", text.trim_end()));
        }
    }
    Ok(texts)
}

/// The packages that `cargo tree` lists for the two commands.
pub(super) fn cargo(tree: &str, metadata: &Value) -> Result<Vec<Component>> {
    let packages = metadata["packages"]
        .as_array()
        .ok_or_else(|| invalid("Cargo metadata has no packages"))?;
    let listed = tree
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            Some((words.next()?, words.next()?.strip_prefix('v')?))
        })
        .collect::<BTreeSet<_>>();
    let mut components = Vec::new();
    for (name, version) in listed {
        let package = packages
            .iter()
            .find(|package| package["name"] == name && package["version"] == version)
            .ok_or_else(|| invalid(format!("Cargo metadata has no {name} {version}")))?;
        let Some(source) = package["source"].as_str() else {
            continue;
        };
        let directory = package["manifest_path"]
            .as_str()
            .and_then(|path| Path::new(path).parent())
            .ok_or_else(|| invalid(format!("{name} has no manifest path")))?;
        let mut component = Component::new(
            Ecosystem::Cargo,
            name,
            version,
            package["license"].as_str().unwrap_or(""),
            licence_texts(directory, false)?,
        );
        if let Some((repository, commit)) = source
            .strip_prefix("git+")
            .and_then(|location| location.split_once('#'))
        {
            let repository = repository.split('?').next().unwrap_or(repository);
            component.source = Some(format!("{repository} at commit {commit}"));
        }
        components.push(component);
    }
    Ok(components)
}

/// The npm packages carried in a flat `node_modules` directory.
///
/// Biome publishes its licence files with its launcher, which is not carried.
pub(super) fn npm(modules: &Path, biome_launcher: &Path) -> Result<Vec<Component>> {
    let mut components = Vec::new();
    for entry in fs::read_dir(modules)? {
        let path = entry?.path();
        if !path.join("package.json").is_file() {
            components.extend(npm(&path, biome_launcher)?);
            continue;
        }
        let manifest: Value = serde_json::from_slice(&fs::read(path.join("package.json"))?)?;
        let field = |name: &str| manifest[name].as_str().unwrap_or("");
        let texts = if field("name").starts_with("@biomejs/") {
            licence_texts(biome_launcher, false)?
                + &fs::read_to_string(biome_launcher.join("ROME-LICENSE-MIT"))?
        } else {
            licence_texts(&path, false)?
        };
        components.push(Component::new(
            Ecosystem::Npm,
            field("name"),
            field("version"),
            field("license"),
            texts,
        ));
    }
    Ok(components)
}

/// The Python distributions carried in a `site-packages` directory.
pub(super) fn python(site: &Path) -> Result<Vec<Component>> {
    let mut components = Vec::new();
    for entry in fs::read_dir(site)? {
        let path = entry?.path();
        if path.extension().is_none_or(|suffix| suffix != "dist-info") {
            continue;
        }
        let metadata = fs::read_to_string(path.join("METADATA"))?;
        let field = |name: &str| {
            metadata
                .lines()
                .take_while(|line| !line.is_empty())
                .filter_map(move |line| line.split_once(": "))
                .filter(move |(key, _)| *key == name)
                .map(|(_, value)| value)
                .collect::<Vec<_>>()
        };
        let mut licences = field("License-Expression");
        if licences.is_empty() {
            licences = field("Classifier")
                .into_iter()
                .filter(|classifier| classifier.starts_with("License :: "))
                .filter_map(|classifier| classifier.rsplit(" :: ").next())
                .map(|name| {
                    PYTHON_CLASSIFIERS
                        .iter()
                        .find(|(classifier, _)| *classifier == name)
                        .map_or(name, |(_, licence)| *licence)
                })
                .collect();
        }
        let single = |name: &str| field(name).first().copied().unwrap_or("").to_owned();
        components.push(Component::new(
            Ecosystem::Python,
            &single("Name"),
            &single("Version"),
            &licences.join(" AND "),
            licence_texts(&path, false)?,
        ));
    }
    Ok(components)
}

/// The Rust standard library, with the copyright file its toolchain ships.
pub(super) fn rust(sysroot: &Path, channel: &str) -> Result<Component> {
    let text = fs::read_to_string(sysroot.join("share/doc/rust/COPYRIGHT-library.html"))?;
    Ok(Component::new(
        Ecosystem::Rust,
        "Rust standard library",
        channel,
        "MIT OR Apache-2.0",
        text,
    ))
}

#[implements("FR-190-AC-10")]
pub(super) fn write(bundle: &Path, components: &[Component]) -> Result<()> {
    for component in components {
        let path = bundle.join(component.path());
        fs::create_dir_all(path.parent().unwrap_or(bundle))?;
        fs::write(path, component.notice())?;
    }
    Ok(())
}

/// Require an accepted licence and a complete notice for every component.
#[implements("FR-190-AC-10")]
pub(super) fn check(bundle: &Path, components: &[Component]) -> Result<()> {
    for component in components {
        let Component { name, version, .. } = component;
        if !component.accepted() {
            return Err(invalid(format!(
                "the licence {:?} of {name} {version} is not accepted",
                component.license
            ))
            .into());
        }
        if component.text.trim().is_empty() {
            return Err(invalid(format!("{name} {version} has no licence text")).into());
        }
        if fs::read_to_string(bundle.join(component.path())).ok() != Some(component.notice()) {
            return Err(invalid(format!("the bundle has no notice for {name} {version}")).into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use ix_trace_rs::trace;
    use serde_json::json;

    use super::*;

    fn component(ecosystem: Ecosystem, name: &str, license: &str) -> Component {
        Component::new(ecosystem, name, "1.0.0", license, "terms".into())
    }

    #[test]
    #[trace("FR-190-AC-10", "TC-2599")]
    fn the_whole_expression_must_be_satisfied() {
        for (license, accepted) in [
            ("MIT", true),
            ("Unlicense/MIT", true),
            ("Apache-2.0 / MIT", true),
            ("Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT", true),
            ("(MIT OR Apache-2.0) AND Unicode-3.0", true),
            ("MIT AND GPL-3.0-only", false),
            ("Apache-2.0 WITH LLVM-exception", false),
            ("GPL-3.0-only OR (MIT AND LGPL-2.1-only)", false),
            ("MPL-2.0", false),
            ("AGPL-3.0-or-later", false),
            ("MIT OR", false),
            ("(MIT", false),
            ("MIT License", false),
            ("", false),
        ] {
            let found = component(Ecosystem::Cargo, "example", license).accepted();
            assert_eq!(found, accepted, "{license}");
        }
        assert!(component(Ecosystem::Python, "pathspec", "MPL-2.0").accepted());
        assert!(!component(Ecosystem::Npm, "pathspec", "MPL-2.0").accepted());
        assert!(component(Ecosystem::Cargo, "quire-rs", "AGPL-3.0-or-later").accepted());
    }

    #[test]
    #[trace("FR-190-AC-10", "TC-2599")]
    fn a_missing_notice_or_licence_names_the_component() {
        let bundle = tempfile::tempdir().unwrap();
        let components = [
            component(Ecosystem::Cargo, "first", "MIT"),
            component(Ecosystem::Npm, "@scope/second", "ISC"),
        ];
        write(bundle.path(), &components).unwrap();
        check(bundle.path(), &components).unwrap();
        fs::remove_file(bundle.path().join(components[1].path())).unwrap();
        let refusal = check(bundle.path(), &components).unwrap_err().to_string();
        assert!(refusal.contains("@scope/second"), "{refusal}");

        for refused in [
            component(Ecosystem::Cargo, "third", "GPL-3.0-only"),
            component(Ecosystem::Python, "fourth", "MPL-2.0"),
            Component::new(Ecosystem::Cargo, "fifth", "1.0.0", "MIT", String::new()),
        ] {
            let refused = [refused];
            write(bundle.path(), &refused).unwrap();
            let refusal = check(bundle.path(), &refused).unwrap_err().to_string();
            assert!(refusal.contains(&refused[0].name), "{refusal}");
        }
    }

    #[test]
    #[trace("FR-190-AC-10", "TC-2599")]
    fn package_metadata_gives_the_licence_text_and_commit() {
        let root = tempfile::tempdir().unwrap();
        let site = root.path().join("site-packages");
        let info = site.join("example-2.0.dist-info");
        fs::create_dir_all(info.join("licenses")).unwrap();
        fs::write(info.join("licenses/AUTHORS"), "the authors").unwrap();
        fs::write(
            info.join("METADATA"),
            "Name: example\nVersion: 2.0\nClassifier: License :: OSI Approved :: BSD License\n\nLicense-Expression: none\n",
        )
        .unwrap();
        let found = python(&site).unwrap();
        assert_eq!(found[0].license, "BSD-3-Clause");
        assert!(found[0].notice().contains("the authors"));

        let package = root.path().join("quire-rs");
        fs::create_dir(&package).unwrap();
        fs::write(package.join("LICENSE"), "AGPL terms").unwrap();
        let metadata = json!({"packages": [
            {"name": "quire-rs", "version": "0.1.0", "license": "AGPL-3.0-or-later",
             "manifest_path": package.join("Cargo.toml"),
             "source": "git+https://example.org/quire-rs?rev=abc#abcdef"},
            {"name": "own", "version": "0.1.0", "license": "AGPL-3.0-or-later",
             "manifest_path": package.join("Cargo.toml"), "source": null},
        ]});
        let tree =
            "own v0.1.0 (/somewhere)\nquire-rs v0.1.0 (https://example.org)\nquire-rs v0.1.0 (*)";
        let found = cargo(tree, &metadata).unwrap();
        assert_eq!(found.len(), 1);
        let notice = found[0].notice();
        assert!(
            notice.contains("Source: https://example.org/quire-rs at commit abcdef\n"),
            "{notice}"
        );
        assert!(cargo("absent v1.0.0", &metadata).is_err());
    }
}
