// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! Generate the compile-time table for semantic-core's embedded JSON schemas.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let crate_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let module_dir = crate_dir.join("../../packages/semantic-core");
    let asset_dir = module_dir.join("generated/json-schema");
    println!("cargo:rerun-if-changed={}", asset_dir.display());

    let mut paths = Vec::new();
    collect_files(&asset_dir, &module_dir, &mut paths);
    paths.sort();

    let mut generated = String::from("static ASSETS: &[Asset] = &[\n");
    for path in paths {
        let relative = path
            .to_str()
            .expect("semantic-core asset path is UTF-8")
            .replace('\\', "/");
        generated.push_str(&format!(
            "    Asset {{ path: {relative:?}, bytes: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../packages/semantic-core/{relative}\")) }},\n"
        ));
        println!(
            "cargo:rerun-if-changed={}",
            module_dir.join(&path).display()
        );
    }
    generated.push_str("];\n");

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("assets.rs");
    fs::write(output, generated).expect("write generated asset table");
}

fn collect_files(directory: &Path, root: &Path, paths: &mut Vec<PathBuf>) {
    let mut entries = fs::read_dir(directory)
        .expect("read semantic-core schema directory")
        .map(|entry| entry.expect("read semantic-core schema entry").path())
        .collect::<Vec<_>>();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_files(&path, root, paths);
        } else if path.is_file() {
            paths.push(
                path.strip_prefix(root)
                    .expect("asset under semantic-core module root")
                    .to_owned(),
            );
        }
    }
}
