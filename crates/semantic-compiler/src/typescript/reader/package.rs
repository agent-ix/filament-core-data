use std::collections::{HashMap, HashSet};

use agent_ix_semantic_ir::diag::{child, index, Located};
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

use super::{finding, Suppression, SCHEMA_VIOLATION};
use crate::array;

#[implements("FR-068-AC-31")]
pub(super) fn checks(bundle: &Json, ir: &Json, findings: &mut Vec<Located>) -> Vec<Suppression> {
    let mut suppressed = Vec::new();
    let mut suppress = |rule, missing: &str| {
        suppressed.push(Suppression {
            rule,
            missing: missing.to_owned(),
        })
    };
    let mut emit = |code, at, message| findings.push(finding(bundle, code, at, message));
    let manifest = bundle.get("manifest");
    let graph = bundle.get("packageGraph");
    match (manifest, graph) {
        (None, _) => suppress("unresolved-import", "manifest"),
        (_, None) => suppress("unresolved-import", "packageGraph"),
        (Some(manifest), Some(graph)) => {
            let resolved: HashSet<_> = array(graph, "packages")
                .iter()
                .filter_map(|entry| text(entry, "identity"))
                .collect();
            for (position, entry) in array(manifest, "imports").iter().enumerate() {
                if text(entry, "packageIdentity")
                    .is_some_and(|identity| !resolved.contains(identity))
                {
                    emit(
                        "agent-ix.semantic-ir.UNRESOLVED_IMPORT",
                        child(&index("/manifest/imports", position), "packageIdentity"),
                        "an import names a package the package graph resolves",
                    );
                }
            }
        }
    }
    if let Some(graph) = graph {
        for position in closing_imports(graph) {
            emit(
                "agent-ix.semantic-ir.PACKAGE_CYCLE",
                child(&index("/packageGraph/packages", position), "imports"),
                "the selected package graph is acyclic",
            );
        }
    } else {
        suppress("package-cycle", "packageGraph");
    }
    if let Some(mappings) = bundle.get("mappings").and_then(Json::as_array) {
        let types: HashSet<_> = array(ir, "types")
            .iter()
            .filter_map(|entry| text(entry, "identity"))
            .collect();
        for (position, mapping) in mappings.iter().enumerate() {
            if text(mapping, "sourceType").is_some_and(|identity| !types.contains(identity)) {
                emit(
                    "agent-ix.semantic-ir.UNKNOWN_MAPPING_TARGET",
                    child(&index("/mappings", position), "sourceType"),
                    "a mapping names a semantic identity a declaration owns",
                );
            }
        }
    } else {
        suppress("unknown-mapping-target", "mappings");
    }
    if let Some(manifest) = manifest {
        let names: HashSet<_> = array(manifest, "exports")
            .iter()
            .filter_map(|entry| text(entry, "typeIdentity"))
            .collect();
        let omitted: HashSet<_> = bundle
            .get("profile")
            .into_iter()
            .flat_map(|profile| array(profile, "allowedOmissions"))
            .filter_map(Json::as_str)
            .collect();
        for (position, definition) in array(ir, "types").iter().enumerate() {
            let entity = array(definition, "roles")
                .iter()
                .filter_map(Json::as_str)
                .any(|role| role.ends_with(":entity"));
            if entity
                && text(definition, "identity")
                    .is_some_and(|name| !names.contains(name) && !omitted.contains(name))
            {
                emit(
                    "agent-ix.semantic-ir.UNDECLARED_LOSS",
                    child(&index("/ir/types", position), "identity"),
                    "an entity type the manifest exports or the profile declares omitted",
                );
            }
        }
    } else {
        suppress("undeclared-loss", "manifest");
    }
    if let Some(policy) = bundle.get("consumerPolicy") {
        if text(policy, "unknownExtensions") == Some("reject") {
            let declared: HashSet<_> = manifest
                .into_iter()
                .flat_map(|manifest| array(manifest, "extensions"))
                .filter_map(Json::as_str)
                .collect();
            for (position, extension) in array(ir, "extensions").iter().enumerate() {
                if extension.get("required").and_then(Json::as_bool) == Some(true)
                    && text(extension, "identity")
                        .is_some_and(|identity| !declared.contains(identity))
                {
                    emit(
                        "agent-ix.semantic-ir.UNKNOWN_REQUIRED_EXTENSION",
                        child(&index("/ir/extensions", position), "identity"),
                        "a required extension names a capability the consumer policy admits",
                    );
                }
            }
        }
    } else {
        suppress("unknown-required-extension", "consumerPolicy");
    }
    suppressed
}

fn closing_imports(graph: &Json) -> Vec<usize> {
    let packages = array(graph, "packages");
    let by_name: HashMap<_, _> = packages
        .iter()
        .enumerate()
        .filter_map(|(at, node)| Some((text(node, "identity")?, at)))
        .collect();
    let mut open = vec![false; packages.len()];
    let mut visited = vec![false; packages.len()];
    let mut closing = Vec::new();
    for start in 0..packages.len() {
        if visited[start] {
            continue;
        }
        visited[start] = true;
        open[start] = true;
        let mut stack = vec![(start, 0)];
        let mut reported = HashSet::new();
        while let Some((active, at)) = stack.last_mut() {
            let Some(declared) = array(&packages[*active], "imports").get(*at) else {
                open[*active] = false;
                stack.pop();
                continue;
            };
            *at += 1;
            let Some(imported) = declared
                .as_str()
                .and_then(|name| by_name.get(name))
                .copied()
            else {
                continue;
            };
            if open[imported] && reported.insert(*active) {
                closing.push(*active);
            }
            if !visited[imported] {
                visited[imported] = true;
                open[imported] = true;
                stack.push((imported, 0));
            }
        }
    }
    closing
}

fn text<'a>(node: &'a Json, key: &str) -> Option<&'a str> {
    node.get(key).and_then(Json::as_str)
}

/// The package graph rows the published schema cannot state: the root package
/// is named by exactly one entry, entry identities increase, and each entry's
/// imports and exports increase, all in code-unit order.
#[implements("FR-068-AC-52", "FR-068-AC-53", "FR-068-AC-54")]
pub(super) fn order(bundle: &Json) -> Vec<Located> {
    let Some(graph) = bundle.get("packageGraph") else {
        return Vec::new();
    };
    let mut found = Vec::new();
    let mut emit = |at: String, message: &str| {
        found.push(finding(bundle, SCHEMA_VIOLATION, at, message));
    };
    let packages = array(graph, "packages");
    let root = text(graph, "rootPackage");
    if packages
        .iter()
        .filter(|entry| text(entry, "identity") == root)
        .count()
        != 1
    {
        emit(
            "/packageGraph/rootPackage".to_owned(),
            "the root package appears exactly once",
        );
    }
    for (position, pair) in packages.windows(2).enumerate() {
        if !increases(text(&pair[0], "identity"), text(&pair[1], "identity")) {
            emit(
                child(&index("/packageGraph/packages", position + 1), "identity"),
                "package identities increase",
            );
        }
    }
    for (position, entry) in packages.iter().enumerate() {
        for name in ["imports", "exports"] {
            let items = array(entry, name);
            for (at, pair) in items.windows(2).enumerate() {
                if !increases(pair[0].as_str(), pair[1].as_str()) {
                    let list = child(&index("/packageGraph/packages", position), name);
                    emit(
                        index(&list, at + 1),
                        "imports and exports increase by identity",
                    );
                }
            }
        }
    }
    found
}

/// Whether `next` follows `previous` in code-unit order.
fn increases(previous: Option<&str>, next: Option<&str>) -> bool {
    match (previous, next) {
        (Some(previous), Some(next)) => previous.encode_utf16().lt(next.encode_utf16()),
        _ => true,
    }
}
