//! Backend-specific mapping for the Rust/Serde target.

/// Semantic identity stamped into Rust Serde target manifests.
pub const IDENTITY: &str = "ix://agent-ix/filament-core-data/rust-backend";

pub mod constraints;
pub mod envelope;
pub mod graph;
pub mod identity;
mod literals;
pub mod model;
pub mod names;
pub mod patterns;
pub mod project;
pub mod rows;
pub mod source;
pub mod support;
