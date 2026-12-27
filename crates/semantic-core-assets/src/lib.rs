// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! Compile-time access to the semantic-core module assets consumed by Dossier.
//!
//! Asset paths are relative to the `packages/semantic-core` module root and
//! use `/` separators. Each asset contains the exact bytes from the source
//! tree, embedded in the compiled program.

#![forbid(unsafe_code)]

/// One asset from the `semantic-core` module.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Asset {
    /// Path relative to the module root, using `/` separators.
    pub path: &'static str,
    /// Exact source bytes of the asset.
    pub bytes: &'static [u8],
}

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

/// Return all embedded module assets in stable path order.
pub fn assets() -> &'static [Asset] {
    ASSETS
}
