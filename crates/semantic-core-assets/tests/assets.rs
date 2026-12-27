// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! Check the stable in-memory module asset interface.

use semantic_core_assets::assets;

#[test]
fn semantic_core_assets_expose_stable_paths_and_exact_source_bytes() {
    let files = assets();
    assert!(!files.is_empty());
    assert!(files.windows(2).all(|pair| pair[0].path < pair[1].path));

    let schema = files
        .iter()
        .find(|asset| asset.path == "generated/json-schema/ClauseLanguage.json")
        .expect("Dossier's semantic-core schema is embedded");
    assert_eq!(
        schema.bytes,
        include_bytes!("../../../packages/semantic-core/generated/json-schema/ClauseLanguage.json")
    );
}
