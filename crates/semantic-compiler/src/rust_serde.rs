//! Backend-specific mapping for the Rust/Serde target.

/// Semantic identity stamped into Rust Serde target manifests.
pub const IDENTITY: &str = "ix://agent-ix/filament-core-data/rust-backend";

/// Boolean backend option for the separate checked-contract artifact.
pub const CONTRACTS_OPTION: &str = "checkedContracts";

/// Published Rust/Serde backend descriptor used by generation requests.
pub fn backend() -> serde_json::Value {
    use agent_ix_semantic_ir::vocabulary::{Identity, Shape};

    let mut features = [
        "scalar",
        "record",
        "enum",
        "union",
        "alias",
        "sequence",
        "map",
        "reference",
    ]
    .map(|kind| format!("kind:{kind}"))
    .to_vec();
    features.extend(
        Shape::names()
            .into_iter()
            .map(|shape| format!("shape:{shape}")),
    );
    features.extend(
        Identity::names()
            .into_iter()
            .map(|identity| format!("identity:{identity}")),
    );
    serde_json::json!({
        "identity": IDENTITY, "version":"0.1.0", "supportedIrVersions":["2.0.0"],
        "supportedFeatures": features, "options": {}
    })
}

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
