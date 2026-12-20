// SPDX-License-Identifier: AGPL-3.0-or-later
//! Immutable analytical generations and their single publication point.

use super::column::Mapping;
use super::source::{path_in, read_input, Row, Validator};
use super::{digest, hex, invalid, unsupported, Profile, Request, Result, SourceKind};
use arrow_array::RecordBatch;
use arrow_ipc::{reader::FileReader, writer::FileWriter};
use chrono::{DateTime, Utc};
use ix_trace_rs::implements;
use parquet::{
    arrow::{arrow_reader::ParquetRecordBatchReaderBuilder, ArrowSchemaConverter, ArrowWriter},
    basic::{Compression, ZstdLevel},
    file::properties::WriterProperties,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

pub(super) const BATCH_SIZE: usize = 16;
const MANIFEST: &str = "projection.json";
const CURRENT: &str = "CURRENT";
const MAPPING_VERSION: u8 = 1;
const WRITERS: &str = "arrow-ipc 55.2.0; parquet 55.2.0";

/// A physical representation of the shared Arrow mapping.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// Arrow IPC file.
    Ipc,
    /// Parquet file.
    Parquet,
}

impl Format {
    fn extension(self) -> &'static str {
        match self {
            Self::Ipc => "arrow",
            Self::Parquet => "parquet",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Partition {
    pub(super) kind: SourceKind,
    pub(super) date: String,
    pub(super) schema_revision: u8,
    pub(super) partition_spec: u8,
}

impl Partition {
    fn of(kind: SourceKind, revision: u8, spec: u8, row: &Value) -> Self {
        let date = day(row.get("timestamp")).map_or_else(
            || "unknown".to_owned(),
            |mut date| {
                if spec == 2 {
                    date.truncate(7);
                }
                date
            },
        );
        Self {
            kind,
            date,
            schema_revision: revision,
            partition_spec: spec,
        }
    }

    fn path(&self, format: Format) -> PathBuf {
        PathBuf::from(format!(
            "{}-p{}-s{}-{}.{}",
            self.kind.name(),
            self.partition_spec,
            self.schema_revision,
            self.date,
            format.extension()
        ))
    }
}

pub(super) fn day(timestamp: Option<&Value>) -> Option<String> {
    let value = timestamp?.as_str()?;
    let parsed = DateTime::parse_from_rfc3339(value).ok()?;
    Some(parsed.with_timezone(&Utc).format("%Y-%m-%d").to_string())
}

/// A manifest-listed physical shard.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Artifact {
    /// Relative shard file name.
    pub path: PathBuf,
    /// Native format.
    pub format: Format,
    /// Raw artifact digest.
    pub digest: String,
    /// Number of source record rows in the shard.
    pub rows: usize,
    /// File length in bytes.
    pub bytes: u64,
    pub(super) partition: Partition,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Loss {
    source_digest: String,
    source_locus: String,
    reason: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SourceAdmission {
    version: String,
    executable_digest: String,
}

/// Published facts needed to verify a complete derived generation.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Manifest {
    /// Status, including declared loss where allowed.
    pub state: String,
    /// Derived projection authority.
    pub authority: String,
    /// Exact inputs, source profiles and timestamp.
    pub request: Request,
    /// Qualified native artifact inventory.
    pub artifacts: Vec<Artifact>,
    mapping_version: u8,
    writers: String,
    transformer: String,
    losses: Vec<Loss>,
    source_admission: Option<SourceAdmission>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Pointer {
    generation: String,
    digest: String,
}

/// The validated manifest pinned by a single read of the publication pointer.
pub struct Snapshot {
    root: PathBuf,
    manifest: Manifest,
}

impl Snapshot {
    /// Resolve the current immutable generation and verify its manifest digest.
    #[implements("FR-167-AC-1", "FR-168-AC-2")]
    pub fn open(root: &Path) -> Result<Self> {
        let root = root.canonicalize()?;
        if !root.join(CURRENT).symlink_metadata()?.file_type().is_file() {
            return Err(invalid("CURRENT must be a regular QA dataset pointer"));
        }
        let pointer: Pointer =
            serde_json::from_slice(&fs::read(path_in(&root, Path::new(CURRENT))?)?)?;
        let nonce = pointer
            .generation
            .strip_prefix("generation-")
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric()))
            .ok_or_else(|| invalid("invalid generation identity"))?;
        let generation = root.join(format!("generation-{nonce}"));
        if generation.symlink_metadata()?.file_type().is_symlink() {
            return Err(invalid("generation path cannot be a symbolic link"));
        }
        let snapshot = Self::at(generation, &pointer.digest)?;
        Ok(snapshot)
    }

    fn at(root: PathBuf, expected: &str) -> Result<Self> {
        let bytes = fs::read(path_in(&root, Path::new(MANIFEST))?)?;
        if digest(&bytes) != expected {
            return Err(invalid("generation manifest digest differs"));
        }
        let manifest: Manifest = serde_json::from_slice(&bytes)?;
        manifest.check()?;
        Ok(Self { root, manifest })
    }

    /// The pinned and verified manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }
}

impl Manifest {
    fn check(&self) -> Result<()> {
        self.request.check()?;
        let needs_owner = self
            .request
            .inputs
            .iter()
            .any(|input| input.kind != SourceKind::DecimalControl);
        if needs_owner
            && !self.source_admission.as_ref().is_some_and(|admission| {
                admission.version == "0.25.0"
                    && admission
                        .executable_digest
                        .strip_prefix("sha256:")
                        .is_some_and(|d| hex(d, 64))
            })
        {
            return Err(invalid("missing or inconsistent source admission evidence"));
        }
        if self.mapping_version != MAPPING_VERSION || self.writers != WRITERS {
            return Err(unsupported("unknown mapping or writer revision"));
        }
        let lossy = self.request.profile == Profile::MeasurementReport;
        let expected_state = if lossy { "lossy" } else { "success" };
        if self.state != expected_state
            || self.authority != "derived-projection"
            || self.transformer.trim().is_empty()
        {
            return Err(invalid(
                "unrecognized analytical authority, outcome or transformer",
            ));
        }
        verify_losses(&self.request, &self.losses)?;
        let mut files = BTreeSet::new();
        let mut fragments = BTreeMap::new();
        for artifact in &self.artifacts {
            if !matches!(artifact.partition.schema_revision, 1 | 2)
                || !matches!(artifact.partition.partition_spec, 1 | 2)
                || artifact.partition.date != "unknown" && !valid_date(&artifact.partition)
                || artifact.path != artifact.partition.path(artifact.format)
                || !files.insert(&artifact.path)
                || artifact.rows == 0
                || artifact.bytes == 0
                || !artifact
                    .digest
                    .strip_prefix("sha256:")
                    .is_some_and(|s| hex(s, 64))
            {
                return Err(invalid("invalid shard manifest entry"));
            }
            fragments
                .entry(&artifact.partition)
                .or_insert_with(BTreeMap::new)
                .insert(artifact.format, artifact.rows);
        }
        if fragments.is_empty()
            || fragments
                .values()
                .any(|pair| pair.len() != 2 || pair.get(&Format::Ipc) != pair.get(&Format::Parquet))
            || self
                .artifacts
                .iter()
                .filter(|a| a.format == Format::Ipc)
                .try_fold(0_usize, |total, a| total.checked_add(a.rows))
                != Some(self.request.inputs.len())
        {
            return Err(invalid(
                "the manifest must list complete paired format shards",
            ));
        }
        Ok(())
    }
}

fn valid_date(partition: &Partition) -> bool {
    let date = if partition.partition_spec == 2 {
        format!("{}-01", partition.date)
    } else {
        partition.date.clone()
    };
    chrono::NaiveDate::parse_from_str(&date, "%Y-%m-%d")
        .is_ok_and(|parsed| parsed.to_string() == date)
}

fn loss_for(row: &Row) -> Loss {
    Loss {
        source_digest: row.provenance.source_digest.clone(),
        source_locus: "agent-ix/quoin/MeasurementCollection/rawEvidence".to_owned(),
        reason: "measurement report profile retains the raw source reference".to_owned(),
    }
}

#[implements("FR-167-AC-2")]
fn verify_losses(request: &Request, losses: &[Loss]) -> Result<()> {
    let expected = if request.profile == Profile::MeasurementReport {
        request.inputs.len()
    } else {
        0
    };
    let mut sources = request
        .inputs
        .iter()
        .map(|input| &input.digest)
        .collect::<Vec<_>>();
    let mut omitted = losses
        .iter()
        .map(|loss| &loss.source_digest)
        .collect::<Vec<_>>();
    sources.sort_unstable();
    omitted.sort_unstable();
    if losses.len() != expected
        || expected > 0 && sources != omitted
        || losses.iter().any(|loss| {
            loss.source_locus != "agent-ix/quoin/MeasurementCollection/rawEvidence"
                || loss.reason != "measurement report profile retains the raw source reference"
        })
    {
        return Err(invalid("undeclared or inconsistent analytical loss"));
    }
    Ok(())
}

/// Qualify both native formats and publish the complete generation.
#[implements("FR-166-AC-1", "FR-167-AC-2", "FR-168-AC-2")]
pub fn publish(
    request: Request,
    source_root: &Path,
    output_root: &Path,
    validator: Option<&Validator>,
) -> Result<Manifest> {
    build(
        request,
        source_root,
        output_root,
        validator,
        |pointer, path, existing| {
            if existing {
                pointer.persist(path)
            } else {
                pointer.persist_noclobber(path)
            }
            .map(|_| ())
            .map_err(|e| e.error.into())
        },
    )
}

fn build(
    request: Request,
    source_root: &Path,
    output_root: &Path,
    validator: Option<&Validator>,
    replace: impl FnOnce(tempfile::NamedTempFile, &Path, bool) -> Result<()>,
) -> Result<Manifest> {
    request.check()?;
    let source_root = source_root.canonicalize()?;
    let output_root = destination_path(output_root)?;
    if source_root.starts_with(&output_root) || output_root.starts_with(&source_root) {
        return Err(invalid("source and output roots overlap"));
    }
    fs::create_dir_all(&output_root)?;
    existing_generation(&output_root)?;
    let stage = tempfile::Builder::new()
        .prefix("generation-")
        .tempdir_in(&output_root)?;
    let mut partitions = BTreeMap::<Partition, Vec<Value>>::new();
    let mut seen = BTreeSet::new();
    let mut losses = Vec::new();
    for input in &request.inputs {
        let mut row = read_input(&request, &source_root, input, validator)?;
        let (repo, kind, key) = row.key(input.kind);
        if !seen.insert((repo.to_owned(), kind, key.to_owned())) {
            return Err(invalid(format!("duplicate source record identity {key}")));
        }
        let partition = Partition::of(
            input.kind,
            input.schema_revision,
            input.partition_spec,
            &row.record,
        );
        if request.profile == Profile::MeasurementReport {
            row.record
                .as_object_mut()
                .and_then(|record| record.remove("rawEvidence"))
                .ok_or_else(|| invalid("missing declared rawEvidence omission"))?;
            losses.push(loss_for(&row));
        }
        partitions
            .entry(partition)
            .or_default()
            .push(serde_json::to_value(row)?);
    }
    let mut manifest = Manifest {
        state: if losses.is_empty() {
            "success"
        } else {
            "lossy"
        }
        .to_owned(),
        authority: "derived-projection".to_owned(),
        request,
        artifacts: Vec::new(),
        mapping_version: MAPPING_VERSION,
        writers: WRITERS.to_owned(),
        transformer: env!("CARGO_PKG_VERSION").to_owned(),
        losses,
        source_admission: validator.map(|validator| SourceAdmission {
            version: validator.version().to_owned(),
            executable_digest: validator.digest.clone(),
        }),
    };
    for (partition, expected) in &partitions {
        let mapping = mapping(partition, &manifest)?;
        let artifacts = write_shard(stage.path(), partition, &mapping, expected)?;
        for artifact in artifacts {
            let values = decode_shard(stage.path(), &manifest, &artifact)?;
            if values.len() != expected.len()
                || expected
                    .iter()
                    .zip(&values)
                    .any(|(a, b)| !mapping.equivalent(a, b))
            {
                return Err(invalid("semantic JSON differs after native readback"));
            }
            manifest.artifacts.push(artifact);
        }
    }
    let bytes = serde_json::to_vec_pretty(&manifest)?;
    fs::write(stage.path().join(MANIFEST), &bytes)?;
    let pointer = Pointer {
        generation: stage
            .path()
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| invalid("generation name"))?
            .to_owned(),
        digest: digest(&bytes),
    };
    Snapshot::at(stage.path().to_path_buf(), &pointer.digest)?;
    let mut temporary = tempfile::NamedTempFile::new_in(&output_root)?;
    serde_json::to_writer(&mut temporary, &pointer)?;
    temporary.flush()?;
    let destination = File::open(&output_root)?;
    destination.lock()?;
    let existing = existing_generation(&output_root)?;
    replace(temporary, &output_root.join(CURRENT), existing)?;
    let _ = stage.keep();
    Ok(manifest)
}

fn existing_generation(root: &Path) -> Result<bool> {
    match root.join(CURRENT).symlink_metadata() {
        Ok(_) => {
            Snapshot::open(root).map_err(|fault| {
                invalid(format!(
                    "refusing to replace an unrelated or invalid CURRENT: {fault}"
                ))
            })?;
            Ok(true)
        }
        Err(fault) if fault.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(fault) => Err(fault.into()),
    }
}

fn destination_path(path: &Path) -> Result<PathBuf> {
    let path = std::path::absolute(path)?;
    let mut missing = Vec::new();
    let mut ancestor = path.as_path();
    loop {
        match ancestor.canonicalize() {
            Ok(mut base) => {
                for name in missing.into_iter().rev() {
                    base.push(name);
                }
                return Ok(base);
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                missing.push(
                    ancestor
                        .file_name()
                        .ok_or_else(|| invalid("invalid output path"))?,
                );
                ancestor = ancestor
                    .parent()
                    .ok_or_else(|| invalid("output path has no existing ancestor"))?;
            }
            Err(error) => return Err(error.into()),
        }
    }
}

fn mapping(partition: &Partition, manifest: &Manifest) -> Result<Mapping> {
    let mut metadata = HashMap::from([
        (
            "filament:partition".to_owned(),
            serde_json::to_string(partition)?,
        ),
        (
            "filament:mapping_revision".to_owned(),
            manifest.mapping_version.to_string(),
        ),
        (
            "filament:profile".to_owned(),
            serde_json::to_string(&manifest.request.profile)?,
        ),
        (
            "filament:contract_revision".to_owned(),
            manifest.request.contract_revision.clone(),
        ),
        ("filament:authority".to_owned(), manifest.authority.clone()),
        (
            "filament:materialized_at".to_owned(),
            manifest.request.materialized_at.clone(),
        ),
        (
            "filament:workload".to_owned(),
            manifest.request.workload.clone(),
        ),
    ]);
    if let Some(admission) = &manifest.source_admission {
        metadata.insert(
            "filament:source_admission".to_owned(),
            serde_json::to_string(admission)?,
        );
    }
    Mapping::new(partition.kind, partition.schema_revision, metadata)
}

fn write_shard(
    root: &Path,
    partition: &Partition,
    mapping: &Mapping,
    rows: &[Value],
) -> Result<[Artifact; 2]> {
    let ipc = partition.path(Format::Ipc);
    let parquet = partition.path(Format::Parquet);
    let schema = mapping.schema();
    let mut ipc_writer = FileWriter::try_new(File::create(root.join(&ipc))?, &schema)?;
    let props = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::default()))
        .set_max_row_group_size(BATCH_SIZE)
        .build();
    let mut parquet_writer =
        ArrowWriter::try_new(File::create(root.join(&parquet))?, schema, Some(props))?;
    for group in rows.chunks(BATCH_SIZE) {
        let batch = mapping.encode(group)?;
        ipc_writer.write(&batch)?;
        parquet_writer.write(&batch)?;
    }
    ipc_writer.finish()?;
    parquet_writer.close()?;
    let entry = |format, path: PathBuf| -> Result<Artifact> {
        let bytes = fs::read(root.join(&path))?;
        Ok(Artifact {
            format,
            path,
            digest: digest(&bytes),
            bytes: bytes.len() as u64,
            rows: rows.len(),
            partition: partition.clone(),
        })
    };
    Ok([entry(Format::Ipc, ipc)?, entry(Format::Parquet, parquet)?])
}

fn decode_shard(root: &Path, manifest: &Manifest, artifact: &Artifact) -> Result<Vec<Value>> {
    let (decoder, declared) = open_shard(root, manifest, artifact)?;
    let mut decoded = Vec::new();
    for batch in decoder {
        decoded.extend(declared.decode(&batch?)?);
    }
    if decoded.len() != artifact.rows {
        return Err(invalid("artifact row count differs"));
    }
    for value in &decoded {
        let expected = Partition::of(
            artifact.partition.kind,
            artifact.partition.schema_revision,
            artifact.partition.partition_spec,
            &value["record"],
        );
        if expected != artifact.partition {
            return Err(invalid("row does not belong to the recorded partition"));
        }
    }
    Ok(decoded)
}

type BatchReader =
    Box<dyn Iterator<Item = std::result::Result<RecordBatch, arrow_schema::ArrowError>>>;

fn open_shard(
    root: &Path,
    manifest: &Manifest,
    artifact: &Artifact,
) -> Result<(BatchReader, Mapping)> {
    let path = path_in(root, &artifact.path)?;
    let mut file = File::open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    if bytes.len() as u64 != artifact.bytes || digest(&bytes) != artifact.digest {
        return Err(invalid("artifact bytes differ from inventory"));
    }
    drop(bytes);
    file.rewind()?;
    let mapping = mapping(&artifact.partition, manifest)?;
    let schema = mapping.schema();
    let reader: BatchReader = match artifact.format {
        Format::Ipc => {
            let reader = FileReader::try_new(file, None)?;
            if reader.schema() != schema {
                return Err(invalid(
                    "IPC schema or metadata differs from the declared mapping",
                ));
            }
            Box::new(reader)
        }
        Format::Parquet => {
            let builder = ParquetRecordBatchReaderBuilder::try_new(file)?;
            let expected_physical = ArrowSchemaConverter::new().convert(&schema)?;
            if builder.schema().as_ref() != schema.as_ref()
                || builder.parquet_schema().root_schema() != expected_physical.root_schema()
            {
                return Err(invalid(
                    "Parquet schema or metadata differs from the declared mapping",
                ));
            }
            Box::new(builder.with_batch_size(BATCH_SIZE).build()?)
        }
    };
    Ok((reader, mapping))
}

#[implements("FR-167-AC-1", "FR-168-AC-1")]
pub(super) fn selected_rows(
    snapshot: &Snapshot,
    format: Format,
    select: impl Fn(&Artifact) -> bool,
) -> Result<(usize, Vec<(SourceKind, Value)>)> {
    let manifest = &snapshot.manifest;
    let inputs: BTreeMap<_, _> = manifest
        .request
        .inputs
        .iter()
        .map(|input| (&input.path, input))
        .collect();
    let mut unique = BTreeSet::new();
    let mut count = 0;
    let mut rows = Vec::new();
    for artifact in manifest
        .artifacts
        .iter()
        .filter(|a| a.format == format && select(a))
    {
        count += 1;
        for value in decode_shard(&snapshot.root, manifest, artifact)? {
            let row: Row = serde_json::from_value(value.clone())?;
            let (repository, kind, id) = row.key(artifact.partition.kind);
            let input = inputs
                .get(&row.provenance.relative_path)
                .ok_or_else(|| invalid("undeclared row source path"))?;
            let p = &value["provenance"];
            if repository != manifest.request.repository
                || kind != input.kind
                || input.digest != row.provenance.source_digest
                || p["revision"] != manifest.request.revision
                || p["sourceExport"] != kind.export()
                || p["contractRevision"] != manifest.request.contract_revision
                || p.get("sourceUri").and_then(Value::as_str) != input.source_uri.as_deref()
                || input.schema_revision != artifact.partition.schema_revision
                || input.partition_spec != artifact.partition.partition_spec
                || !unique.insert((repository.to_owned(), kind, id.to_owned()))
            {
                return Err(invalid("row lineage or uniqueness differs from inventory"));
            }
            rows.push((kind, value));
        }
    }
    rows.sort_by(|(a_kind, a), (b_kind, b)| {
        (a_kind, a["provenance"]["recordId"].as_str())
            .cmp(&(b_kind, b["provenance"]["recordId"].as_str()))
    });
    Ok((count, rows))
}

/// Decode a complete verified physical representation as semantic JSON records.
pub fn read(snapshot: &Snapshot, format: Format) -> Result<Vec<Value>> {
    selected_rows(snapshot, format, |_| true)
        .map(|(_, rows)| rows.into_iter().map(|(_, row)| row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::qa::Input;
    use ix_trace_rs::trace;
    use serde_json::json;

    fn request(root: &Path, id: &str) -> Request {
        let source = format!("{id}.json");
        let raw = serde_json::to_vec(&json!({
            "schemaVersion":1,"id":id,"timestamp":"2026-08-26T04:32:00Z",
            "amount":"1.0000",

        }))
        .unwrap();
        fs::write(root.join(&source), &raw).unwrap();
        Request {
            repository: "agent-ix/example".to_owned(),
            revision: "0".repeat(40),
            contract_revision: SourceKind::DecimalControl.contract().to_owned(),
            workload: "test".to_owned(),
            materialized_at: "2026-12-20T00:00:00Z".to_owned(),
            profile: Profile::Full,
            inputs: vec![Input {
                path: source.into(),
                digest: digest(&raw),
                kind: SourceKind::DecimalControl,
                schema_revision: 2,
                partition_spec: 2,
                source_uri: None,
            }],
        }
    }

    #[trace("FR-168-AC-2")]
    #[test]
    fn publication_refuses_foreign_current_and_source_overlap() {
        let source = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        let request = request(source.path(), "one");
        let foreign = output.path().join(CURRENT);
        fs::write(&foreign, b"unrelated file").unwrap();
        let error = publish(request.clone(), source.path(), output.path(), None).unwrap_err();
        assert!(error.to_string().contains("unrelated or invalid CURRENT"));
        assert_eq!(fs::read(foreign).unwrap(), b"unrelated file");
        let nested = source.path().join("new/subdirectory");
        let error = publish(request, source.path(), &nested, None).unwrap_err();
        assert!(error.to_string().contains("roots overlap"));
        assert!(!source.path().join("new").exists());
    }

    #[trace("FR-167-AC-1", "FR-168-AC-1")]
    #[test]
    fn physical_metadata_is_checked_independently_of_compatible_transformer_provenance() {
        let source = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        let manifest = publish(
            request(source.path(), "one"),
            source.path(),
            output.path(),
            None,
        )
        .unwrap();
        let pointer_path = output.path().join(CURRENT);
        let mut pointer: Pointer =
            serde_json::from_slice(&fs::read(&pointer_path).unwrap()).unwrap();
        let generation = output.path().join(&pointer.generation);
        let mut earlier = manifest;
        earlier.transformer = "0.0.1".to_owned();
        let rewrite = |manifest: &Manifest, pointer: &mut Pointer| {
            let bytes = serde_json::to_vec(manifest).unwrap();
            pointer.digest = digest(&bytes);
            fs::write(generation.join(MANIFEST), bytes).unwrap();
            fs::write(&pointer_path, serde_json::to_vec(pointer).unwrap()).unwrap();
            Snapshot::open(output.path()).unwrap()
        };
        let compatible = rewrite(&earlier, &mut pointer);
        assert_eq!(compatible.manifest().transformer, "0.0.1");
        for format in [Format::Ipc, Format::Parquet] {
            assert_eq!(read(&compatible, format).unwrap().len(), 1);
        }
        // Leave the file bytes and manifest digest entries intact while changing the declared
        // partition. The schema read must reject the mismatch after verifying the file hash.
        for artifact in &mut earlier.artifacts {
            artifact.partition.date = "2026-09".to_owned();
            let renamed = artifact.partition.path(artifact.format);
            fs::rename(generation.join(&artifact.path), generation.join(&renamed)).unwrap();
            artifact.path = renamed;
        }
        let altered = rewrite(&earlier, &mut pointer);
        for format in [Format::Ipc, Format::Parquet] {
            let error = read(&altered, format).unwrap_err();
            assert!(
                error.to_string().contains("schema or metadata differs"),
                "{error}"
            );
        }
    }

    #[trace("FR-168-AC-2")]
    #[test]
    fn verified_generation_remains_pinned_at_publication_boundary() {
        let source = tempfile::tempdir().unwrap();
        let destination = tempfile::tempdir().unwrap();
        let path = destination.path();
        let first = request(source.path(), "first");
        let second = request(source.path(), "second");

        let refuse = |temp: tempfile::NamedTempFile, _: &Path, _| {
            let pointer: Pointer = serde_json::from_slice(&fs::read(temp.path())?)?;
            let staged = Snapshot::at(path.join(&pointer.generation), &pointer.digest)?;
            for format in [Format::Ipc, Format::Parquet] {
                assert_eq!(read(&staged, format)?[0]["record"]["id"], "second");
            }
            Err(std::io::Error::other("injected publication failure").into())
        };
        assert!(build(second.clone(), source.path(), path, None, refuse).is_err());
        assert!(!path.join(CURRENT).exists());
        publish(first, source.path(), path, None).unwrap();
        let pinned = Snapshot::open(path).unwrap();
        let error = build(second.clone(), source.path(), path, None, refuse).unwrap_err();
        assert!(error.to_string().contains("injected publication failure"));
        let also_first = Snapshot::open(path).unwrap();
        for format in [Format::Ipc, Format::Parquet] {
            assert_eq!(
                read(&also_first, format).unwrap()[0]["record"]["id"],
                "first"
            );
        }
        publish(second, source.path(), path, None).unwrap();
        for format in [Format::Ipc, Format::Parquet] {
            assert_eq!(
                read(&Snapshot::open(path).unwrap(), format).unwrap()[0]["record"]["id"],
                "second"
            );
            assert_eq!(read(&pinned, format).unwrap()[0]["record"]["id"], "first");
        }
    }
}
