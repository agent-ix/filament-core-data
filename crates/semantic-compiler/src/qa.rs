// SPDX-License-Identifier: AGPL-3.0-or-later
//! Governed analytical qualification for retained QA records (FR-165 through FR-169).

mod column;
mod dataset;
mod query;
mod source;

pub use dataset::{publish, read, Artifact, Format, Manifest, Snapshot};
pub use query::{
    coverage, diagnostics, query_json, query_snapshot, scan_status, Binding, Coverage,
    CoverageSelection, Diagnostic, MeasurementQuery, QueryResult, ScanStatus,
};
pub use source::{inventory, Input, Profile, Request, SourceKind, Validator, QUOIN_CONTRACT};

use sha2::{Digest, Sha256};
use std::path::{Component, Path};

/// Machine-readable analytical refusal.
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// Invalid source, manifest or data.
    Invalid,
    /// Unregistered profile, type or version.
    Unsupported,
    /// Input, output or publication could not be accessed.
    Unavailable,
}

/// A blocking analytical qualification error.
#[derive(Debug, thiserror::Error)]
#[error("{code:?}: {message}")]
pub struct Error {
    /// Stable refusal category.
    pub code: ErrorCode,
    /// Evidence of the failure.
    pub message: String,
}

type Result<T> = std::result::Result<T, Error>;

fn invalid(message: impl Into<String>) -> Error {
    Error {
        code: ErrorCode::Invalid,
        message: message.into(),
    }
}

fn unsupported(message: impl Into<String>) -> Error {
    Error {
        code: ErrorCode::Unsupported,
        message: message.into(),
    }
}

impl From<std::io::Error> for Error {
    fn from(cause: std::io::Error) -> Self {
        Self {
            code: ErrorCode::Unavailable,
            message: cause.to_string(),
        }
    }
}

impl From<serde_json::Error> for Error {
    fn from(cause: serde_json::Error) -> Self {
        invalid(cause.to_string())
    }
}

impl From<arrow_schema::ArrowError> for Error {
    fn from(cause: arrow_schema::ArrowError) -> Self {
        invalid(cause.to_string())
    }
}

impl From<parquet::errors::ParquetError> for Error {
    fn from(cause: parquet::errors::ParquetError) -> Self {
        invalid(cause.to_string())
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn relative(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

fn hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
