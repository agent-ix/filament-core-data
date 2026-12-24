//! The files of the package: its header, its tables with the functions of each
//! type, and the runtime.

use super::extension::Decision;
use super::json::{comment, literal};
use super::types::{Exported, Package, Use};
use crate::targets::File;
use ix_trace_rs::implements;
use std::fmt::Write as _;

const HEADER: &str = include_str!("templates/agx_runtime.h");
const RUNTIME: &str = include_str!("templates/agx_runtime.c");
/// The instance code of a value the capacities of a type do not hold.
const CAPACITY_EXCEEDED: &str = "agent-ix.instance.CAPACITY_EXCEEDED";

/// The nesting the reader admits, with its source.
pub(super) fn depth(package: &mut Package<'_>) -> (u64, &'static str) {
    if let Some(depth) = package.bounds.default("depth") {
        return (depth, "set by the request");
    }
    let open = package
        .pools
        .keys()
        .next()
        .cloned()
        .or_else(|| package.raw.clone());
    if let Some(identity) = open {
        package.bounds.unbounded(&identity, "depth");
    }
    (package.nest, "from the model")
}

impl Package<'_> {
    pub(super) fn export(&mut self, identity: &str, name: &str, value: &Use) {
        self.nest = self.nest.max(value.nest);
        self.exported.push(Exported {
            identity: identity.to_owned(),
            name: name.to_owned(),
            table: value.table.clone(),
        });
    }

    fn header(&self, title: &str, extension: Option<&Decision>, depth: (u64, &str)) -> String {
        let guard = format!("{}_H", self.prefix.to_uppercase());
        let mut out = format!(
            "/* {title}\n   A capacity is a count of bytes, items or entries. The JSON nests at most\n   {} levels, {}. */\n#ifndef {guard}\n#define {guard}\n\n#include \"agx_runtime.h\"\n\n#ifdef __cplusplus\nextern \"C\" {{\n#endif\n\n#define {}_DEPTH {}u\n",
            depth.0, depth.1, self.prefix.to_uppercase(), depth.0
        );
        for declaration in &self.declarations {
            let _ = write!(out, "\n{declaration}\n");
        }
        if !self.pools.is_empty() {
            out.push_str("\n/* The nodes of the recursive types. Zero it before its first use. */\ntypedef struct {\n");
            for (identity, capacity) in &self.pools {
                let name = &self.names[identity];
                let _ = writeln!(
                    out,
                    "  /* {}: {} nodes, {}. */\n  struct {{ uint32_t used; {name} nodes[{}]; }} {name}_pool;",
                    comment(identity), capacity.count, capacity.source, capacity.count
                );
            }
            let _ = writeln!(out, "}} {}_pools;", self.prefix);
        }
        out.push_str("\n/* Each returns false with *error set where the value is refused. */\n");
        for entry in &self.exported {
            for signature in self.signatures(&entry.name) {
                let _ = writeln!(out, "{signature};");
            }
        }
        if let Some(extension) = extension {
            let _ = writeln!(out, "\n/* Whether the extension may be read past, over the declared extensions of the\n   package and the capabilities the caller admits. */\n{};", decide(extension));
        }
        out.push_str("\n#ifdef __cplusplus\n}\n#endif\n#endif\n");
        out
    }

    fn signatures(&self, name: &str) -> [String; 3] {
        let pools = |qualifier: &str| {
            if self.pools.is_empty() {
                String::new()
            } else {
                format!(" {qualifier}{}_pools *pools,", self.prefix)
            }
        };
        [
            format!("bool {name}_decode(const char *json, size_t length, {name} *value,{} agx_error *error)", pools("")),
            format!("bool {name}_validate(const {name} *value,{} agx_error *error)", pools("const ")),
            format!("bool {name}_encode(const {name} *value,{} char *buffer, size_t capacity, size_t *written, agx_error *error)", pools("const ")),
        ]
    }

    fn source(&self, title: &str, extension: Option<&Decision>) -> String {
        let mut out = format!(
            "/* {title} */\n#include \"{}.h\"\n\n#include <string.h>\n\n",
            self.prefix
        );
        for (name, _) in &self.tables {
            let _ = writeln!(out, "static const agx_type {name};");
        }
        for identity in self.pools.keys() {
            let _ = writeln!(out, "static const agx_type {}_node;", self.names[identity]);
        }
        for data in &self.data {
            let _ = write!(out, "\n{data}\n");
        }
        for (name, body) in &self.tables {
            let _ = write!(out, "\nstatic const agx_type {name} =\n  {body};\n");
        }
        for (identity, capacity) in &self.pools {
            let name = &self.names[identity];
            let table = self
                .exported
                .iter()
                .find(|entry| entry.identity == *identity)
                .map_or("NULL", |entry| &entry.table);
            let pools = format!("{}_pools", self.prefix);
            let _ = write!(
                out,
                "\nstatic const agx_type {name}_node =\n  {{.kind = AGX_KIND_NODE, .size = sizeof(uint32_t), .capacity = {}u, .item = {table}, .pool_used = offsetof({pools}, {name}_pool.used), .pool_nodes = offsetof({pools}, {name}_pool.nodes)}};\n",
                capacity.count
            );
        }
        let pools = if self.pools.is_empty() {
            "NULL"
        } else {
            "pools"
        };
        let depth = format!("{}_DEPTH", self.prefix.to_uppercase());
        for entry in &self.exported {
            let table = &entry.table;
            for (signature, call) in self.signatures(&entry.name).iter().zip([
                format!("agx_decode({table}, json, length, {depth}, value, {pools}, error)"),
                format!("agx_validate({table}, value, {pools}, {depth}, error)"),
                format!("agx_encode({table}, value, {pools}, {depth}, buffer, capacity, written, error)"),
            ]) {
                let _ = write!(out, "\n{signature} {{\n  return {call};\n}}\n");
            }
        }
        if let Some(extension) = extension {
            let count = extension.declared.len();
            let names = if count == 0 {
                "NULL".to_owned()
            } else {
                extension
                    .declared
                    .iter()
                    .map(|name| literal(name))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let _ = write!(
                out,
                "\n/* The text, or \"\" where a NUL would cut it short of the name it is. */\nstatic const char *whole(const char *text, uint32_t length) {{\n  return memchr(text, 0, length) == NULL ? text : \"\";\n}}\n\n{} {{\n  static const char *const declared[] = {{{names}}};\n  const char *capability = value->capability_presence == AGX_PRESENT\n    ? whole(value->capability.data, value->capability.len) : NULL;\n  return agx_extension_decide(whole(value->identity.data, value->identity.len), value->required,\n                              capability, declared, {count}, admitted, admitted_count, error);\n}}\n",
                decide(extension)
            );
        }
        out
    }
}

fn decide(extension: &Decision) -> String {
    let name = &extension.name;
    format!("bool {name}_decide(const {name} *value, const char *const *admitted, size_t admitted_count, agx_error *error)")
}

/// The files in path order.
#[implements("FR-197-AC-1", "FR-197-AC-3", "FR-197-AC-4")]
pub(super) fn files(
    package: &Package<'_>,
    identity: &str,
    extension: Option<Decision>,
    depth: (u64, &str),
) -> Vec<File> {
    let title = format!(
        "The C99 types of {}. Generated; do not edit.",
        comment(identity)
    );
    let runtime = |text: &str| {
        text.replace("@CAPACITY_EXCEEDED@", CAPACITY_EXCEEDED)
            .replace("@PROGRAM_MAX@", &package.program_max.to_string())
            .replace("@FIELDS_MAX@", &package.fields_max.to_string())
    };
    let own = vec![format!("ix://{identity}")];
    let mut types: Vec<_> = package
        .exported
        .iter()
        .map(|entry| entry.identity.clone())
        .collect();
    types.sort_unstable();
    let mut files = vec![
        ("agx_runtime.h".to_owned(), runtime(HEADER), own.clone()),
        ("agx_runtime.c".to_owned(), runtime(RUNTIME), own),
        (
            format!("{}.h", package.prefix),
            package.header(&title, extension.as_ref(), depth),
            types.clone(),
        ),
        (
            format!("{}.c", package.prefix),
            package.source(&title, extension.as_ref()),
            types,
        ),
    ];
    files.sort_unstable_by(|left, right| left.0.cmp(&right.0));
    files
        .into_iter()
        .map(|(path, text, semantic_identities)| File {
            media_type: if path.ends_with(".h") {
                "text/x-chdr"
            } else {
                "text/x-csrc"
            },
            path,
            semantic_identities,
            text,
        })
        .collect()
}
