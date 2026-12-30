//! Evidence for the archived FR-088 declaration profile and its local schemas.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path};
use std::process::{Command, Stdio};

use agent_ix_semantic_ir::json::{parse_with, ReadLimits};
use ix_trace_rs::implements;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{invalid, Artifact, Run};
use crate::package_document::{admit_document, DocumentKind, PackageDocumentError};
use crate::IrLimits;
use sha2::{Digest, Sha256};

#[cfg(test)]
mod tests;

/// Receipt subject key for the report.
pub const SUBJECT: &str = "declaration-profile";
/// Retained filename of the report in the rehearsal root.
pub const REPORT: &str = "declaration-profile.json";
/// Fixed tracked path of the versioned FR-088 representation profile.
pub const PROFILE: &str = "packages/semantic-kernel/profiles/fr-088-declaration-schema.json";
/// Pinned producer used to compare the archived Semantic Core output.
pub const PRODUCER: &str = "packages/semantic-core/scripts/generate.mjs";
const INDEX: &str = "packages/semantic-kernel/json-schema/index.json";
const SCHEMAS: &str = "packages/semantic-core/generated/json-schema";
/// The published semantic-core versions retained with their original bytes.
const PUBLISHED: [Published; 2] = [
    Published {
        version: "0.4.5",
        schemas: agent_ix_semantic_schema::SEMANTIC_CORE_SCHEMAS_0_4_5,
    },
    Published {
        version: "0.4.6",
        schemas: agent_ix_semantic_schema::SEMANTIC_CORE_SCHEMAS_0_4_6,
    },
];
const CORE_INVENTORY: &str = "packages/semantic-core/inventory.json";
const BUNDLE: &str = "packages/semantic-kernel/bundle.json";
const CORE_PACKAGE: &str = "packages/semantic-core/package.json";
const GRAMMAR: &str = "packages/semantic-core/main.tsp";
const LOCK: &str = "pnpm-lock.yaml";
const DIALECT: &str = "https://json-schema.org/draft/2020-12/schema";
const AUTHOR: &str = "derived-projection";
const GOLDEN: &str = "packages/semantic-kernel/parity/golden";
const WITNESSES: [&str; 4] = ["PAR-0006", "PAR-0010", "PAR-0114", "PAR-0015"];
const LEGACY_REVISION: &str = "9dbc7377aa7d2da018f9eb99bc2bf02616c38dce";
const LEGACY_ARCHIVE_SHA256: &str =
    "c46b1f9b6366a89009077c2ad906c06cf8ae66918eda1e304330c68f2d867898";

/// One retained published version and its embedded documents.
struct Published {
    version: &'static str,
    schemas: &'static [(&'static str, &'static str)],
}

impl Published {
    fn root(&self) -> String {
        format!("packages/semantic-core/legacy/{}", self.version)
    }

    fn schemas(&self) -> String {
        format!("{}/generated/json-schema", self.root())
    }

    fn checksums(&self) -> String {
        format!("{}/SHA256SUMS", self.root())
    }

    fn source_checksums(&self) -> String {
        format!("{}/SOURCE.SHA256", self.root())
    }

    fn tracked_inputs(&self) -> impl Iterator<Item = String> + '_ {
        let root = self.root();
        let schemas = self.schemas();
        [
            self.checksums(),
            self.source_checksums(),
            format!("{root}/main.tsp"),
            format!("{root}/package.json"),
        ]
        .into_iter()
        .chain(
            self.schemas
                .iter()
                .map(move |(name, _)| format!("{schemas}/{name}")),
        )
    }
}

fn is_legacy(revision: &str, digest: &str) -> bool {
    revision == LEGACY_REVISION && digest == LEGACY_ARCHIVE_SHA256
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Report {
    source_revision: String,
    archive_sha256: String,
    tracked_inputs: BTreeSet<String>,
    declarations: Declarations,
    producer: Producer,
    validator: ValidatorObservation,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Declarations {
    profile: Value,
    package_name: String,
    package_version: String,
    schema_base: String,
    dialect: String,
    references: usize,
    external_resolutions: usize,
    exports: Vec<Export>,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Export {
    path: String,
    schema_id: String,
    semantic_id: String,
    authority: String,
    allowed_omissions: Vec<String>,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Producer {
    command: [String; 3],
    node_version: String,
    compared_documents: usize,
    output: String,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ValidatorObservation {
    source_revision: String,
    archive_sha256: String,
    node_version: String,
    ajv_version: String,
    compiled_schemas: Vec<String>,
    socket_attempts: usize,
    cases: Vec<Witness>,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Witness {
    id: String,
    instance: Value,
    accepted: bool,
    after_validation: Value,
    errors: Vec<AjvDiagnostic>,
}

#[derive(Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct AjvDiagnostic {
    keyword: String,
    schema_path: String,
    instance_path: String,
    params: Value,
    message: String,
}

fn require(condition: bool, detail: impl std::fmt::Display) -> io::Result<()> {
    if !condition {
        return Err(invalid(format!("FR-088 declaration profile: {detail}")));
    }
    Ok(())
}

fn bounded(mut reader: impl Read, path: &str, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader
        .by_ref()
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)?;
    require(
        bytes.len() <= limit,
        format_args!("{path}: exceeds maxInputBytes {limit}"),
    )?;
    Ok(bytes)
}

fn tracked_path(root: &Path, relative: &str) -> io::Result<std::path::PathBuf> {
    let path = Path::new(relative);
    require(
        !relative.is_empty()
            && path
                .components()
                .all(|part| matches!(part, Component::Normal(_))),
        format_args!("{relative} escapes its permitted root"),
    )?;
    let expected = root.join(path);
    let path = expected
        .canonicalize()
        .map_err(|error| invalid(format!("FR-088 tracked input {relative}: {error}")))?;
    require(
        path == expected && path.starts_with(root) && path.is_file(),
        format_args!("{relative} is outside its permitted root, aliased or not a file"),
    )?;
    Ok(path)
}

fn bytes(root: &Path, relative: &str) -> io::Result<Vec<u8>> {
    let path = tracked_path(root, relative)?;
    bounded(
        File::open(path)?,
        relative,
        IrLimits::default().max_input_bytes,
    )
}

fn json_input(root: &Path, path: &str) -> io::Result<Value> {
    serde_json::from_slice(&bytes(root, path)?)
        .map_err(|error| invalid(format!("FR-088 tracked input {path}: {error}")))
}

#[implements("FR-088-AC-18")]
fn scoped_profile(input: &[u8], limit: IrLimits, package_version: &str) -> io::Result<Value> {
    require(
        input.len() <= limit.max_input_bytes,
        format_args!("{PROFILE}: exceeds maxInputBytes {}", limit.max_input_bytes),
    )?;
    let text =
        std::str::from_utf8(input).map_err(|error| invalid(format!("{PROFILE}: {error}")))?;
    let document = admit_document(
        DocumentKind::Profile,
        text,
        ReadLimits {
            max_bytes: limit.max_input_bytes,
            max_depth: Some(limit.max_depth),
        },
    )
    .map_err(|error| {
        let detail = match error {
            PackageDocumentError::Invalid(findings) => findings
                .into_iter()
                .map(|finding| format!("{}: {}", finding.pointer, finding.message))
                .collect::<Vec<_>>()
                .join(", "),
            other => format!("{other:?}"),
        };
        invalid(format!("{PROFILE}: {detail}"))
    })?;
    let expected = json!({
        "contractVersion": "1.0.0",
        "identity": "ix://agent-ix/filament-core-data/profile/fr088-declaration-schema",
        "version": "1.0.0",
        "authority": AUTHOR,
        "editDirection": "read-only",
        "roundTrip": "one-way",
        "unknownPolicy": "reject",
        "allowedOmissions": [],
        "enrichment": false,
        "materializationLifetime": "durable",
        "options": {
            "target": "json-schema",
            "indexPath": INDEX,
            "semanticCoreVersion": package_version,
            "schemaMediaType": "application/schema+json",
            "indexMediaType": "application/json",
            "instanceMediaType": "application/json",
            "schemaIdentity": "indexed-absolute-id",
            "discriminator": "kind",
            "canonicalization": "validation-only"
        }
    });
    let value = &document.value;
    for (field, wanted) in expected.as_object().expect("profile policy literal") {
        if field == "options" {
            for (option, wanted) in wanted.as_object().expect("option policy literal") {
                require(
                    value["options"][option] == *wanted,
                    format_args!("{PROFILE}/options/{option}: expected {wanted}"),
                )?;
            }
            require(
                value["options"] == *wanted,
                format_args!("{PROFILE}/options: unexpected option"),
            )?;
        } else {
            require(
                value[field] == *wanted,
                format_args!("{PROFILE}/{field}: expected {wanted}"),
            )?;
        }
    }
    require(
        value
            .get("extensions")
            .is_none_or(|extensions| *extensions == json!([])),
        format_args!("{PROFILE}/extensions: expected no extensions"),
    )?;
    Ok(document.value)
}

fn inventory_names(root: &Path) -> io::Result<BTreeSet<String>> {
    let options = ReadLimits::default();
    let inputs = [BUNDLE, CORE_INVENTORY].map(|path| {
        let input = bytes(root, path)?;
        let input =
            std::str::from_utf8(&input).map_err(|error| invalid(format!("{path}: {error}")))?;
        parse_with(input, options).map_err(|error| invalid(format!("{path}: {error:?}")))
    });
    let [bundle, inventory] = inputs;
    crate::frontend::kernel::check_inventory(&bundle?, &inventory?)
        .map_err(|finding| invalid(finding.message))?;
    let bundle = json_input(root, BUNDLE)?;
    let manifest = bundle["documents"]
        .as_array()
        .ok_or_else(|| invalid("FR-088 bundle documents must be an array"))?;
    let mut names = BTreeSet::new();
    for name in manifest {
        let name = name
            .as_str()
            .ok_or_else(|| invalid("FR-088 bundle document must have a filename"))?;
        require(
            names.insert(name.to_owned()),
            format_args!("{BUNDLE}: duplicate {name}"),
        )?;
    }
    Ok(names)
}

fn document_names(root: &Path) -> io::Result<BTreeSet<String>> {
    let directory = root.join(SCHEMAS).canonicalize()?;
    require(
        directory.starts_with(root),
        format_args!("{SCHEMAS} is outside its permitted root"),
    )?;
    fs::read_dir(directory)?
        .map(|file| {
            file?
                .file_name()
                .into_string()
                .map_err(|_| invalid(format!("{SCHEMAS}: non-UTF-8 filename")))
        })
        .collect()
}

fn validate_legacy_documents(root: &Path, published: &Published) -> io::Result<()> {
    let version = published.version;
    let legacy_root = published.root();
    let legacy_schemas = published.schemas();
    let legacy_checksums = published.checksums();
    let legacy_source_checksums = published.source_checksums();
    let expected: BTreeSet<_> = published
        .schemas
        .iter()
        .map(|(name, _)| (*name).to_owned())
        .collect();
    let directory = root.join(&legacy_schemas).canonicalize()?;
    require(
        directory.starts_with(root),
        format_args!("{legacy_schemas} is outside its permitted root"),
    )?;
    let actual: BTreeSet<_> = fs::read_dir(directory)?
        .map(|entry| {
            entry?
                .file_name()
                .into_string()
                .map_err(|_| invalid(format!("{legacy_schemas}: non-UTF-8 filename")))
        })
        .collect::<io::Result<_>>()?;
    compare_names(&actual, &expected, &legacy_schemas)?;

    let checksum_bytes = bytes(root, &legacy_checksums)?;
    let sums = std::str::from_utf8(&checksum_bytes)
        .map_err(|error| invalid(format!("{legacy_checksums}: {error}")))?;
    let mut checksummed = BTreeSet::new();
    let mut schemas = BTreeMap::new();
    let base = format!("https://schemas.agent-ix.org/semantic-core/{version}/");
    for line in sums.lines() {
        let (expected_digest, relative) = line
            .split_once("  ")
            .ok_or_else(|| invalid(format!("{legacy_checksums}: invalid checksum row")))?;
        let name = relative
            .strip_prefix("generated/json-schema/")
            .filter(|name| !name.is_empty() && !name.contains('/'))
            .ok_or_else(|| invalid(format!("{legacy_checksums}: invalid path {relative}")))?;
        require(
            checksummed.insert(name.to_owned()),
            format_args!("{legacy_checksums}: duplicate {name}"),
        )?;
        let path = format!("{legacy_root}/{relative}");
        let input = bytes(root, &path)?;
        require(
            format!("{:x}", Sha256::digest(&input)) == expected_digest,
            format_args!("{path}: published {version} checksum mismatch"),
        )?;
        let embedded = agent_ix_semantic_schema::semantic_core_by_uri(&format!("{base}{name}"))
            .ok_or_else(|| invalid(format!("{path}: no embedded published document")))?;
        require(
            input == embedded.as_bytes(),
            format_args!("{path}: differs from the embedded published document"),
        )?;
        let schema: Value =
            serde_json::from_slice(&input).map_err(|error| invalid(format!("{path}: {error}")))?;
        require(
            schema["$id"] == format!("{base}{name}"),
            format_args!("{path}: published identifier changed"),
        )?;
        schemas.insert(name.to_owned(), schema);
    }
    compare_names(&checksummed, &expected, &legacy_checksums)?;
    for (name, schema) in &schemas {
        references(&base, &schemas, name, "", schema)?;
    }
    let source_checksum_bytes = bytes(root, &legacy_source_checksums)?;
    let source_checksums = std::str::from_utf8(&source_checksum_bytes)
        .map_err(|error| invalid(format!("{legacy_source_checksums}: {error}")))?;
    let expected_source_files = BTreeSet::from(["main.tsp".to_owned(), "package.json".to_owned()]);
    let mut source_files = BTreeSet::new();
    for line in source_checksums.lines() {
        let (expected_digest, name) = line
            .split_once("  ")
            .ok_or_else(|| invalid(format!("{legacy_source_checksums}: invalid checksum row")))?;
        require(
            expected_source_files.contains(name) && source_files.insert(name.to_owned()),
            format_args!("{legacy_source_checksums}: invalid or duplicate {name}"),
        )?;
        let input = bytes(root, &format!("{legacy_root}/{name}"))?;
        require(
            format!("{:x}", Sha256::digest(&input)) == expected_digest,
            format_args!("{legacy_root}/{name}: published source checksum mismatch"),
        )?;
    }
    compare_names(
        &source_files,
        &expected_source_files,
        &legacy_source_checksums,
    )?;
    Ok(())
}

fn compare_names(
    actual: &BTreeSet<String>,
    expected: &BTreeSet<String>,
    label: &str,
) -> io::Result<()> {
    if let Some(missing) = expected.difference(actual).next() {
        return Err(invalid(format!("{label}: missing {missing}")));
    }
    if let Some(extra) = actual.difference(expected).next() {
        return Err(invalid(format!("{label}: unexpected {extra}")));
    }
    Ok(())
}

fn load_schema(root: &Path, base: &str, name: &str, row: &Value) -> io::Result<(Export, Value)> {
    let stem = name
        .strip_suffix(".json")
        .ok_or_else(|| invalid(format!("{INDEX}: invalid schema filename {name}")))?;
    require(
        !stem.is_empty() && stem.bytes().all(|byte| byte.is_ascii_alphanumeric()),
        format_args!("{INDEX}: invalid schema filename {name}"),
    )?;
    let relative = format!("../../semantic-core/generated/json-schema/{name}");
    require(
        *row == json!({"name": name, "path": relative}),
        format_args!("{INDEX}: invalid row for {name}"),
    )?;
    let path = format!("{SCHEMAS}/{name}");
    let schema = json_input(root, &path)?;
    let schema_id = format!("{base}{name}");
    let semantic_id = format!("ix://agent-ix/semantic-core/{stem}");
    require(
        schema["$id"] == schema_id
            && schema["$schema"] == DIALECT
            && schema["x-agent-ix-semantic-id"] == semantic_id,
        format_args!("{path}: mismatched schema identity or dialect"),
    )?;
    Ok((
        Export {
            path,
            schema_id,
            semantic_id,
            authority: AUTHOR.into(),
            allowed_omissions: Vec::new(),
        },
        schema,
    ))
}

fn references(
    base: &str,
    schemas: &BTreeMap<String, Value>,
    name: &str,
    at: &str,
    value: &Value,
) -> io::Result<usize> {
    let mut count = 0;
    if let Some(object) = value.as_object() {
        for (key, child) in object {
            let locus = agent_ix_semantic_ir::diag::child(at, key);
            if key == "$ref" {
                let resolved = child.as_str().and_then(|reference| {
                    let (document, fragment) = reference.split_once('#').unwrap_or((reference, ""));
                    let target = if document.is_empty() {
                        name
                    } else {
                        document.strip_prefix(base)?
                    };
                    schemas.get(target)?.pointer(fragment)
                });
                require(
                    resolved.is_some(),
                    format_args!("{name}{locus}: unresolved local reference {child}"),
                )?;
                count += 1;
            } else {
                count += references(base, schemas, name, &locus, child)?;
            }
        }
    }
    if let Some(array) = value.as_array() {
        for (position, child) in array.iter().enumerate() {
            count += references(base, schemas, name, &format!("{at}/{position}"), child)?;
        }
    }
    Ok(count)
}

impl Declarations {
    #[implements("FR-088-AC-1", "FR-088-AC-8", "FR-088-AC-19")]
    fn read(root: &Path) -> io::Result<Self> {
        let package = json_input(root, CORE_PACKAGE)?;
        let package_name = "@agent-ix/semantic-core";
        require(
            package["name"] == package_name,
            format_args!("{CORE_PACKAGE}: expected {package_name}"),
        )?;
        let version = package["version"]
            .as_str()
            .ok_or_else(|| invalid(format!("{CORE_PACKAGE}: missing version")))?;
        let base = format!("https://schemas.agent-ix.org/semantic-core/{version}/");
        let profile = scoped_profile(&bytes(root, PROFILE)?, IrLimits::default(), version)?;
        let index = json_input(root, INDEX)?;
        let keys = ["$comment", "base", "license", "publication", "documents"];
        require(
            index.as_object().is_some_and(|item| {
                item.len() == keys.len() && keys.iter().all(|key| item.contains_key(*key))
            }),
            format_args!("{INDEX}: mismatched index fields"),
        )?;
        require(
            index["base"] == base
                && index["license"] == "AGPL-3.0-or-later"
                && index["license"] == package["license"]
                && index["publication"]["published"] == false,
            format_args!("{INDEX}: mismatched package base, license or publication disposition"),
        )?;
        let grammar = bytes(root, GRAMMAR)?;
        let grammar = std::str::from_utf8(&grammar)
            .map_err(|error| invalid(format!("{GRAMMAR}: {error}")))?;
        require(
            grammar
                .lines()
                .any(|line| line == format!("@jsonSchema(\"{base}\")")),
            format_args!("{GRAMMAR}: index base differs from @jsonSchema"),
        )?;
        let expected = inventory_names(root)?;
        compare_names(&document_names(root)?, &expected, SCHEMAS)?;
        for published in &PUBLISHED {
            validate_legacy_documents(root, published)?;
        }
        let rows = index["documents"]
            .as_array()
            .ok_or_else(|| invalid(format!("{INDEX}: missing document rows")))?;
        let mut exports = Vec::new();
        let mut schemas = BTreeMap::new();
        let mut prior = "";
        for row in rows {
            let name = row["name"]
                .as_str()
                .ok_or_else(|| invalid(format!("{INDEX}: row has no name")))?;
            require(
                prior < name,
                format_args!("{INDEX}: duplicate or unsorted schema {name}"),
            )?;
            require(
                expected.contains(name),
                format_args!("{INDEX}: unexpected {name}"),
            )?;
            let (export, schema) = load_schema(root, &base, name, row)?;
            exports.push(export);
            schemas.insert(name.to_owned(), schema);
            prior = name;
        }
        compare_names(&schemas.keys().cloned().collect(), &expected, INDEX)?;
        let references = schemas.iter().try_fold(0, |total, (name, schema)| {
            references(&base, &schemas, name, "", schema).map(|count| total + count)
        })?;
        Ok(Self {
            profile,
            package_name: package_name.into(),
            package_version: version.into(),
            schema_base: base,
            dialect: DIALECT.into(),
            references,
            external_resolutions: 0,
            exports,
        })
    }

    fn tracked_inputs(&self) -> BTreeSet<String> {
        [
            PROFILE,
            PRODUCER,
            INDEX,
            CORE_INVENTORY,
            BUNDLE,
            CORE_PACKAGE,
            GRAMMAR,
            LOCK,
            "packages/semantic-core/tspconfig.yaml",
            "package.json",
            "biome.json",
            "schema/semantic/v2/profile.schema.json",
            "schema/semantic/v2/common.schema.json",
        ]
        .into_iter()
        .map(str::to_owned)
        .chain(PUBLISHED.iter().flat_map(Published::tracked_inputs))
        .chain(WITNESSES.map(|id| format!("{GOLDEN}/{id}.json")))
        .chain(self.exports.iter().map(|export| export.path.clone()))
        .collect()
    }
}

impl Producer {
    fn verify(&self, count: usize, node: &str) -> io::Result<()> {
        require(
            self.command == ["node", PRODUCER, "--check"]
                && self.node_version == node
                && self.compared_documents == count
                && self.output.trim()
                    == format!("semantic-core projection is up to date ({count} files)"),
            format_args!("{PRODUCER}: missing archived full producer byte comparison"),
        )
    }
}

fn golden(root: &Path, id: &str, declaration: &str) -> io::Result<Value> {
    let path = format!("{GOLDEN}/{id}.json");
    let case = json_input(root, &path)?;
    require(
        case["id"] == id && case["declaration"] == declaration && case["instance"].is_object(),
        format_args!("{path}: unexpected witness"),
    )?;
    Ok(case["instance"].clone())
}

fn witness(
    observation: &Witness,
    id: &str,
    instance: &Value,
    closure: Option<(&str, &str)>,
) -> io::Result<()> {
    require(
        observation.id == id
            && observation.instance == *instance
            && observation.after_validation == *instance
            && observation.accepted == closure.is_none(),
        format_args!("{id}: wrong or altered validator instance or verdict"),
    )?;
    if let Some((instance_path, schema_path)) = closure {
        require(
            observation.errors.iter().any(|error| {
                error.keyword == "not"
                    && error.instance_path == instance_path
                    && error.schema_path == schema_path
                    && error.params == json!({})
            }),
            format_args!("{id}: missing closure diagnostic at {instance_path} ({schema_path})"),
        )?;
    } else {
        require(
            observation.errors.is_empty(),
            format_args!("{id}: accepted witness carries errors"),
        )?;
    }
    Ok(())
}

/// The `ajv` version locked for the root project. pnpm writes a lockfile
/// document for its own version before the document of the project.
fn locked_ajv(lock: &[u8]) -> io::Result<Option<String>> {
    let mut version = None;
    for document in yaml_serde::Deserializer::from_slice(lock) {
        let document =
            Value::deserialize(document).map_err(|error| invalid(format!("{LOCK}: {error}")))?;
        let ajv = &document["importers"]["."]["devDependencies"]["ajv"]["version"];
        if let Some(ajv) = ajv.as_str() {
            version = Some(ajv.to_owned());
        }
    }
    Ok(version)
}

impl ValidatorObservation {
    #[implements("FR-088-AC-20")]
    fn verify(
        &self,
        root: &Path,
        revision: &str,
        digest: &str,
        node: &str,
        declarations: &Declarations,
    ) -> io::Result<()> {
        let pinned_ajv = locked_ajv(&bytes(root, LOCK)?)?;
        require(
            self.source_revision == revision && self.archive_sha256 == digest,
            "validator observation names a different candidate archive",
        )?;
        require(
            pinned_ajv.as_ref() == Some(&self.ajv_version) && node == self.node_version,
            format_args!(
                "validator observation does not name the archived Node/Ajv version in {LOCK}"
            ),
        )?;
        require(
            self.socket_attempts == 0
                && self
                    .compiled_schemas
                    .iter()
                    .map(String::as_str)
                    .eq(declarations
                        .exports
                        .iter()
                        .map(|export| export.schema_id.as_str())),
            "validator observation does not compile every indexed schema with zero socket attempts",
        )?;
        let original = golden(root, "PAR-0006", "TypeRef")?;
        require(
            original["target"]["kind"] == "KernelScalar",
            "PAR-0006 does not select the KernelScalar envelope",
        )?;
        let root_extra = golden(root, "PAR-0010", "TypeRef")?;
        let nested_extra = golden(root, "PAR-0114", "TypeRef")?;
        let mut expected_root = original.clone();
        expected_root["extra"] = json!(true);
        let mut expected_nested = original.clone();
        expected_nested["target"]["extra"] = json!(1);
        require(
            root_extra == expected_root && nested_extra == expected_nested,
            "PAR-0010 or PAR-0114 differs from PAR-0006 beyond its single added member",
        )?;
        let mut default = golden(root, "PAR-0015", "DefaultDecl")?;
        default["value"] = json!({"outer": {"values": [true, null, "example"]}});
        let mut default_extra = default.clone();
        default_extra["extra"] = json!(true);
        let cases = [
            ("PAR-0006", &original, None),
            (
                "PAR-0010",
                &root_extra,
                Some(("/extra", "#/unevaluatedProperties/not")),
            ),
            (
                "PAR-0114",
                &nested_extra,
                Some(("/target/extra", "#/oneOf/1/unevaluatedProperties/not")),
            ),
            ("PAR-0015-open-value", &default, None),
            (
                "PAR-0015-closed-declaration",
                &default_extra,
                Some(("/extra", "#/unevaluatedProperties/not")),
            ),
        ];
        require(
            self.cases.len() == cases.len(),
            "validator observation has a missing or extra witness",
        )?;
        for (observation, (id, instance, closure)) in self.cases.iter().zip(cases) {
            witness(observation, id, instance, closure)?;
        }
        Ok(())
    }
}

/// Create the report from isolated producer output and a read-only archived Ajv observation.
///
/// The caller runs the archived producer with network and source checkout access denied.
/// The Ajv observation is explicitly supplied as evidence and is never regenerated here.
pub fn record(
    run: &Path,
    root: &Path,
    source_revision: &str,
    archive: &Artifact,
    node_version: &str,
    producer_output: &str,
    validator_path: &Path,
) -> io::Result<()> {
    let root = root.canonicalize()?;
    let declarations = Declarations::read(&root)?;
    let tracked_inputs = declarations.tracked_inputs();
    let source_archive = archive.verify(run)?;
    require(
        git_revision(&source_archive)? == source_revision,
        format_args!("{REPORT}: different candidate archive or source revision"),
    )?;
    verify_archive_inputs(&source_archive, &root, &tracked_inputs)?;
    let raw = bounded(
        File::open(validator_path)?,
        "archived Ajv observation",
        IrLimits::default().max_input_bytes,
    )?;
    let validator: ValidatorObservation = serde_json::from_slice(&raw).map_err(|error| {
        invalid(format!(
            "archived Ajv observation {}: {error}",
            validator_path.display()
        ))
    })?;
    validator.verify(
        &root,
        source_revision,
        &archive.sha256,
        node_version,
        &declarations,
    )?;
    let count = declarations.exports.len();
    let producer = Producer {
        command: ["node", PRODUCER, "--check"].map(str::to_owned),
        node_version: node_version.into(),
        compared_documents: count,
        output: producer_output.trim().into(),
    };
    producer.verify(count, node_version)?;
    let report = Report {
        source_revision: source_revision.into(),
        archive_sha256: archive.sha256.clone(),
        tracked_inputs,
        declarations,
        producer,
        validator,
    };
    super::write_json(&run.join(REPORT), &report)
}

fn git_revision(archive: &Path) -> io::Result<String> {
    let output = Command::new("git")
        .arg("get-tar-commit-id")
        .stdin(Stdio::from(File::open(archive)?))
        .output()?;
    require(
        output.status.success(),
        "verified archive has no embedded source revision",
    )?;
    String::from_utf8(output.stdout)
        .map(|text| text.trim().to_owned())
        .map_err(|_| invalid("verified archive embeds a non-UTF-8 source revision"))
}

fn verify_archive_inputs(archive: &Path, root: &Path, inputs: &BTreeSet<String>) -> io::Result<()> {
    // Resolve retained paths before asking tar for data. Only exact, regular
    // archive members from the derived input set can reach the content read.
    let members: Vec<_> = inputs.iter().map(|path| format!("source/{path}")).collect();
    for path in inputs {
        tracked_path(root, path)?;
    }
    let listing = Command::new("tar")
        .arg("-tvf")
        .arg(archive)
        .arg("--")
        .args(&members)
        .output()?;
    require(
        listing.status.success(),
        format_args!(
            "verified archive tracked input listing failed: {}",
            String::from_utf8_lossy(&listing.stderr).trim()
        ),
    )?;
    let names = std::str::from_utf8(&listing.stdout)
        .map_err(|_| invalid("verified archive member listing is not UTF-8"))?;
    let mut listed = BTreeSet::new();
    for line in names.lines() {
        let member = line.split_whitespace().last().unwrap_or("");
        require(
            line.starts_with('-')
                && members.iter().any(|expected| expected == member)
                && listed.insert(member.to_owned()),
            format_args!("verified archive tracked input must be a unique regular member: {line}"),
        )?;
    }
    compare_names(&listed, &members.into_iter().collect(), "verified archive")?;
    for path in inputs {
        let retained = bytes(root, path)?;
        let mut process = Command::new("tar")
            .arg("-xOf")
            .arg(archive)
            .arg("--")
            .arg(format!("source/{path}"))
            .stdout(Stdio::piped())
            .spawn()?;
        let stdout = process.stdout.take().expect("archive stdout was piped");
        let archived = bounded(stdout, path, IrLimits::default().max_input_bytes);
        if archived.is_err() {
            let _ = process.kill();
        }
        let status = process.wait()?;
        require(
            archived? == retained && status.success(),
            format_args!("tracked input differs from the verified archive at {path}"),
        )?;
    }
    Ok(())
}

fn archive_selects_declarations(archive: &Path) -> io::Result<bool> {
    let listing = Command::new("tar").arg("-tf").arg(archive).output()?;
    require(
        listing.status.success(),
        format_args!("could not inspect verified archive for {INDEX}"),
    )?;
    let members: BTreeSet<_> = listing.stdout.split(|byte| *byte == b'\n').collect();
    if !members.contains(format!("source/{INDEX}").as_bytes()) {
        return Ok(false);
    }
    require(
        members.contains(format!("source/{PROFILE}").as_bytes()),
        format_args!(
            "{INDEX} selects the declaration route but the verified archive is missing {PROFILE}"
        ),
    )?;
    Ok(true)
}

/// Select archive staging by the tracked FR-088 index and check its required companion.
#[implements("FR-088-AC-18")]
pub fn selected_for_staging(
    run: &Path,
    source: &Path,
    source_revision: &str,
    artifact: &Artifact,
) -> io::Result<bool> {
    if is_legacy(source_revision, &artifact.sha256) {
        return Ok(false);
    }
    let archive = artifact.verify(run)?;
    if !archive_selects_declarations(&archive)? {
        return Ok(false);
    }
    let source = source.canonicalize()?;
    tracked_path(&source, INDEX)?;
    tracked_path(&source, PROFILE)?;
    Ok(true)
}

impl Run {
    #[implements("FR-171-AC-8")]
    pub(super) fn verify_declaration_profile(&self) -> io::Result<()> {
        let artifact = self.receipt.subject("compiler")?;
        let report = self.receipt.subjects.get(SUBJECT);
        if report.is_none() && is_legacy(&self.receipt.source_revision, &artifact.sha256) {
            return Ok(());
        }
        let archive = self.verify_subject("compiler", artifact)?;
        let Some(report) = report else {
            if archive_selects_declarations(&archive)? {
                return Err(invalid(format!(
                    "missing run subject {SUBJECT} for {PROFILE}"
                )));
            }
            return Ok(());
        };
        let file = self.verify_subject(SUBJECT, report)?;
        let raw = bounded(
            File::open(file)?,
            REPORT,
            IrLimits::default().max_input_bytes,
        )?;
        let report: Report =
            serde_json::from_slice(&raw).map_err(|error| invalid(format!("{REPORT}: {error}")))?;
        require(
            report.source_revision == self.receipt.source_revision
                && report.archive_sha256 == artifact.sha256
                && git_revision(&archive)? == report.source_revision,
            format_args!("{REPORT}: different candidate archive or source revision"),
        )?;
        let source_path = archive
            .parent()
            .ok_or_else(|| invalid("verified archive has no parent"))?
            .join("unpacked/source");
        let source = source_path
            .canonicalize()
            .map_err(|error| invalid(format!("{REPORT}: retained source root: {error}")))?;
        require(
            source == source_path && source.starts_with(&self.root),
            format_args!("{REPORT}: retained source root escapes the verified run"),
        )?;
        let declarations = Declarations::read(&source)?;
        require(
            report.declarations == declarations,
            format_args!("{REPORT}: derived declaration-profile facts differ from tracked inputs"),
        )?;
        require(
            report.tracked_inputs == declarations.tracked_inputs(),
            format_args!("{REPORT}: tracked input set differs from the selected profile"),
        )?;
        verify_archive_inputs(&archive, &source, &report.tracked_inputs)?;
        let provenance = self.observation("provenance")?;
        let node = provenance["candidate"]["tools"]["node"]
            .as_str()
            .ok_or_else(|| {
                invalid(format!(
                    "{REPORT}: missing archived Node version in provenance"
                ))
            })?;
        report.producer.verify(declarations.exports.len(), node)?;
        report.validator.verify(
            &source,
            &report.source_revision,
            &report.archive_sha256,
            node,
            &declarations,
        )
    }

    pub(super) fn verify_profile_gate(&self, evidence: &Artifact, root: &Path) -> io::Result<()> {
        let Some(report) = self.receipt.subjects.get(SUBJECT) else {
            return evidence.verify(root).map(|_| ());
        };
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct ProfileGate {
            declaration_profile: Artifact,
            native_profile_subjects: BTreeMap<String, Artifact>,
        }
        let path = evidence.verify(root)?;
        let raw = bounded(
            File::open(path)?,
            "profile-authority gate",
            IrLimits::default().max_input_bytes,
        )?;
        let gate: ProfileGate = serde_json::from_slice(&raw)?;
        let targets = ["rust", "typescript", "python-pydantic-v2"];
        require(
            gate.declaration_profile == *report
                && gate.native_profile_subjects.len() == targets.len()
                && targets.iter().all(|target| {
                    gate.native_profile_subjects.get(*target) == self.receipt.subjects.get(*target)
                        && gate.native_profile_subjects.contains_key(*target)
                }),
            "profile-authority gate names a different report or native profile subjects",
        )
    }
}
