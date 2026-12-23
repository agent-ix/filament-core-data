//! The two private file formats of the packing tool. Each type here is both
//! the writer and the reader of its document.

use std::collections::BTreeMap;
use std::fmt::{self, Display};
use std::path::{Path, PathBuf};

use ix_trace_rs::implements;
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use super::{read, refuse, write, Check, Result};
use crate::release_support::Artifact;

/// What a module supplies in `native/declarations.json`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeclarationInputs {
    /// Directories of the schemas that the declarations import.
    pub providers: Providers,
    /// Manifest registry to declaration name to sample.
    pub samples: BTreeMap<String, BTreeMap<String, Sample>>,
    /// File name and digest of the presence codec wheel the module is tested
    /// with. A published build requires it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codec: Option<Artifact>,
}

/// Schema provider directories by the checkout that holds them.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Providers {
    /// Directories relative to the module repository.
    #[serde(default)]
    pub module: Vec<PathBuf>,
    /// Directories relative to the compiler checkout.
    #[serde(default)]
    pub compiler: Vec<PathBuf>,
}

/// Records of one declaration. Each reference is a JSON file relative to the
/// module repository, optionally followed by `#` and a JSON pointer.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sample {
    /// A record that the schema and every generated type accept.
    pub record: String,
    /// Records that the schema and every generated type refuse.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub refused: Vec<String>,
}

/// The record of one bundle, `native-release.json`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NativeRelease {
    /// The provenance that each package also carries.
    pub provenance: Provenance,
    /// Version reports of the packing tools.
    pub tools: BTreeMap<String, String>,
    /// The presence codec wheel that the bundle was built for.
    pub codec: Artifact,
    /// The packed archives.
    pub packages: BTreeMap<Language, Package>,
}

/// The language of one packed archive.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    /// The Rust crate.
    Rust,
    /// The npm package.
    TypeScript,
    /// The wheel with both Python profiles.
    Python,
}

impl Language {
    /// Every packed language.
    pub const ALL: [Self; 3] = [Self::Rust, Self::TypeScript, Self::Python];
}

impl Display for Language {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(match self {
            Self::Rust => "rust",
            Self::TypeScript => "typescript",
            Self::Python => "python",
        })
    }
}

/// One packed archive and its files.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Package {
    /// The name consumers install.
    pub name: String,
    /// The archive relative to the bundle.
    pub archive: Artifact,
    /// Every file in the archive.
    pub members: Vec<String>,
}

/// The sources a package was generated from.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Provenance {
    /// The module release.
    pub module: ModuleSource,
    /// The npm archive that supplied the declarations.
    pub archive: ArchiveSource,
    /// The compiler that generated the types.
    pub compiler: Compiler,
}

/// The identity of one module release.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModuleSource {
    /// The module's semantic package identity.
    pub package: String,
    /// The version consumers install.
    pub release_version: String,
    /// The manifest version that other modules import.
    pub contract_version: String,
    /// Commit of the module repository.
    pub commit: String,
    /// Whether the module checkout had changes. Never true for a published archive.
    pub modified: bool,
}

/// The npm archive's digests and where it came from.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArchiveSource {
    /// SHA-256 of the archive.
    pub sha256: String,
    /// SHA-512 in the form the npm registry records.
    pub integrity: String,
    /// The registry address, or a local pack.
    pub origin: Origin,
}

/// Where the npm archive came from.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Origin {
    /// Packed from a working tree. Not a release.
    Local,
    /// Downloaded from this registry address and checked against its record.
    Published(String),
}

/// The compiler that generated the types.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Compiler {
    /// Commit of the compiler checkout.
    pub commit: String,
    /// Whether the checkout had changes. Never true for a published archive.
    pub modified: bool,
    /// SHA-256 of the `semantic-compiler` binary.
    pub sha256: String,
}

/// Read one of the tool's own documents and refuse unknown members.
#[implements("FR-191-AC-10")]
pub(super) fn load<T: DeserializeOwned>(path: &Path) -> Result<T> {
    serde_json::from_slice(&read(path)?).map_err(refuse(Check::Input, path.display()))
}

/// Write one of the tool's own documents.
pub(super) fn store(path: &Path, document: &impl Serialize) -> Result<()> {
    let mut bytes =
        serde_json::to_vec_pretty(document).map_err(refuse(Check::Input, path.display()))?;
    bytes.push(b'\n');
    write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;
    use serde_json::{json, Value};

    #[test]
    #[trace("TC-2618", "FR-191-AC-10")]
    fn unknown_members_are_refused_in_both_documents() {
        let inputs =
            json!({"providers":{},"samples":{"object_types":{"item":{"record":"a.json"}}}});
        let digest = json!({"path":"a","sha256":"0"});
        let release = json!({
            "provenance":{
                "module":{"package":"a/b","releaseVersion":"1.0.0","contractVersion":"0.1.0",
                    "commit":"c","modified":false},
                "archive":{"sha256":"0","integrity":"sha512-","origin":{"published":"https://a"}},
                "compiler":{"commit":"c","modified":false,"sha256":"0"}},
            "tools":{},
            "codec":digest,
            "packages":{"rust":{"name":"a-b","archive":digest,"members":[]}}
        });
        serde_json::from_value::<DeclarationInputs>(inputs.clone()).unwrap();
        let read: NativeRelease = serde_json::from_value(release.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), release);

        let extended = |document: &Value, pointer: &str| {
            let mut changed = document.clone();
            changed.pointer_mut(pointer).unwrap()["extra"] = json!(1);
            changed
        };
        for pointer in ["", "/providers", "/samples/object_types/item"] {
            let error = serde_json::from_value::<DeclarationInputs>(extended(&inputs, pointer))
                .unwrap_err();
            assert!(error.to_string().contains("extra"), "{pointer}: {error}");
        }
        for pointer in [
            "",
            "/provenance",
            "/provenance/module",
            "/provenance/archive",
            "/provenance/compiler",
            "/codec",
            "/packages/rust",
        ] {
            let error =
                serde_json::from_value::<NativeRelease>(extended(&release, pointer)).unwrap_err();
            assert!(error.to_string().contains("extra"), "{pointer}: {error}");
        }
    }
}
