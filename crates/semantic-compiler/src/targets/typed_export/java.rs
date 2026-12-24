//! The Java export. jsonschema2pojo writes one class per record document, with
//! every member's Java type decided here; unions, enumerations, wrappers and
//! support classes are written here as whole files. No generated text is edited.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

use agent_ix_semantic_ir::json::{parse, to_document_string, Json};
use ix_trace_rs::implements;

use super::{
    prepare,
    runner::{self, Limits},
};
use crate::json_schema::JsonSchemaFile;

const NULLABLE: &str = include_str!("templates/Nullable.java");
const MAPPER: &str = include_str!("templates/Mapper.java");
const EXTENSION: &str = include_str!("templates/Extension.java");
const POM: &str = include_str!("templates/pom.xml");
const HEADER: &str = "// SPDX-License-Identifier: AGPL-3.0-or-later\n";

const STRING: &str = "java.lang.String";
const ANY: &str = "com.fasterxml.jackson.databind.JsonNode";

const KEYWORDS: &[&str] = &[
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "long",
    "native",
    "new",
    "null",
    "package",
    "permits",
    "private",
    "protected",
    "public",
    "record",
    "return",
    "sealed",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "var",
    "void",
    "volatile",
    "while",
    "yield",
    "_",
];

/// Simple names the generated files use unqualified: a model type of one of
/// these names would shadow it.
const RESERVED: &[&str] = &[
    "BigDecimal",
    "BigInteger",
    "Boolean",
    "Extension",
    "Generated",
    "HashMap",
    "JsonAnyGetter",
    "JsonAnySetter",
    "JsonCreator",
    "JsonIgnore",
    "JsonInclude",
    "JsonNode",
    "JsonProperty",
    "JsonPropertyOrder",
    "JsonSubTypes",
    "JsonTypeInfo",
    "JsonValue",
    "LinkedHashMap",
    "List",
    "Map",
    "Nullable",
    "Object",
    "Override",
    "Set",
    "String",
];

/// The sources of one package, split by who writes them.
#[derive(Debug)]
pub struct Plan {
    /// The Java package.
    pub package: String,
    /// The simple name of the mapper class.
    pub mapper: String,
    /// The schema documents handed to jsonschema2pojo, by file name.
    pub schemas: BTreeMap<String, String>,
    /// The classes written here: simple name to identity and source.
    pub sources: BTreeMap<String, (Option<String>, String)>,
    /// The identity of each record class.
    pub records: BTreeMap<String, String>,
}

fn text<'a>(node: &'a Json, key: &str) -> &'a str {
    node.get(key).and_then(Json::as_str).unwrap_or_default()
}

fn list<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    node.get(key).and_then(Json::as_array).unwrap_or_default()
}

fn members<'a>(node: &'a Json, key: &str) -> &'a [(String, Json)] {
    node.get(key).and_then(Json::as_object).unwrap_or_default()
}

fn object(entries: Vec<(&str, Json)>) -> Json {
    Json::Object(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

fn string(value: impl Into<String>) -> Json {
    Json::Str(value.into())
}

/// The ASCII words of `name`, joined in camel case.
fn camel(name: &str, upper_first: bool) -> String {
    let mut out = String::new();
    for word in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        let mut chars = word.chars();
        let Some(first) = chars.next() else {
            continue;
        };
        out.push(if out.is_empty() && !upper_first {
            first.to_ascii_lowercase()
        } else {
            first.to_ascii_uppercase()
        });
        out.extend(chars);
    }
    out
}

/// `base`, made a legal identifier that no earlier caller took. Two names that
/// differ only in case are one name, as their accessors and files would be.
fn unique(base: String, fallback: &str, taken: &mut BTreeSet<String>) -> String {
    let mut base = if base.is_empty() {
        fallback.to_owned()
    } else {
        base
    };
    if base.starts_with(|c: char| c.is_ascii_digit()) {
        base.insert(0, '_');
    }
    if KEYWORDS.contains(&base.as_str()) {
        base.push('_');
    }
    let mut candidate = base.clone();
    let mut suffix = 1;
    while !taken.insert(candidate.to_ascii_lowercase()) {
        suffix += 1;
        candidate = format!("{base}{suffix}");
    }
    candidate
}

/// A Java string literal. Every backslash is doubled, so no `\u` sequence of
/// the value is read as a unicode escape.
fn literal(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\{:03o}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Text that is safe inside a doc comment: Java reads `\u` escapes there too.
fn comment(value: &str) -> String {
    value.replace('\\', "&#92;").replace("*/", "*&#47;")
}

/// The Java package of an IR package identity.
fn package_name(identity: &str) -> String {
    let mut segments = vec!["ix".to_owned()];
    for segment in identity.split('/').filter(|segment| !segment.is_empty()) {
        let mut name: String = segment
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '_'
                }
            })
            .collect();
        if name.starts_with(|c: char| c.is_ascii_digit()) || KEYWORDS.contains(&name.as_str()) {
            name.insert(0, '_');
        }
        segments.push(name);
    }
    segments.join(".")
}

/// Java types of schema nodes in one package.
struct Types<'a> {
    package: &'a str,
    /// The documents of the bundle that are integers on the wire.
    integers: BTreeSet<&'a str>,
}

impl Types<'_> {
    fn named(&self, name: &str) -> String {
        format!("{}.{name}", self.package)
    }

    fn of(&self, node: &Json) -> String {
        if let Some(name) = prepare::sibling(text(node, "$ref")) {
            return self.named(name);
        }
        let branches = list(node, "anyOf");
        if !branches.is_empty() {
            let is_null = |branch: &&Json| text(branch, "type") == "null";
            let value = branches
                .iter()
                .find(|branch| !is_null(branch))
                .map_or_else(|| ANY.to_owned(), |branch| self.of(branch));
            return if branches.iter().any(|branch| is_null(&branch)) {
                format!("{}<{value}>", self.named("Nullable"))
            } else {
                value
            };
        }
        let restrictions = list(node, "allOf");
        if !restrictions.is_empty() {
            // A member whose restrictions are wide over a safe integer type is
            // written as text: the form of the member, not of the type.
            let widened = restrictions
                .iter()
                .any(|branch| text(branch, "type") == "string")
                && restrictions.iter().any(|branch| {
                    prepare::sibling(text(branch, "$ref"))
                        .is_some_and(|name| self.integers.contains(name))
                });
            if widened {
                return STRING.to_owned();
            }
            return restrictions
                .iter()
                .find(|branch| branch.has("$ref"))
                .map(|branch| self.of(branch))
                .or_else(|| {
                    restrictions
                        .iter()
                        .map(|branch| self.of(branch))
                        .find(|found| found != ANY)
                })
                .unwrap_or_else(|| ANY.to_owned());
        }
        match text(node, "type") {
            "string" => STRING.to_owned(),
            "integer" => "java.math.BigInteger".to_owned(),
            "number" => "java.math.BigDecimal".to_owned(),
            "boolean" => "java.lang.Boolean".to_owned(),
            "array" => format!(
                "java.util.List<{}>",
                node.get("items")
                    .map_or_else(|| ANY.to_owned(), |items| self.of(items))
            ),
            "object" => match node.get("additionalProperties") {
                Some(values @ Json::Object(_)) => {
                    format!("java.util.Map<{STRING}, {}>", self.of(values))
                }
                _ => ANY.to_owned(),
            },
            _ => ANY.to_owned(),
        }
    }

    /// The head of a written file: package and doc comment.
    fn head(&self, schema: &Json) -> String {
        let mut out = format!("{HEADER}package {};\n\n", self.package);
        let description = text(schema, "description");
        if !description.is_empty() {
            out.push_str("/**\n");
            for line in comment(description).lines() {
                out.push_str(&format!(" * {line}\n"));
            }
            out.push_str(" */\n");
        }
        out
    }

    fn wrapper(&self, name: &str, schema: &Json) -> String {
        let inner = self.of(schema);
        format!(
            "{}public record {name}(@com.fasterxml.jackson.annotation.JsonValue {inner} value) {{\n    \
             @com.fasterxml.jackson.annotation.JsonCreator(\n            \
             mode = com.fasterxml.jackson.annotation.JsonCreator.Mode.DELEGATING)\n    \
             public static {name} of({inner} value) {{\n        return new {name}(value);\n    }}\n}}\n",
            self.head(schema)
        )
    }

    fn enumeration(&self, name: &str, schema: &Json) -> String {
        let mut taken = BTreeSet::new();
        let constants: Vec<_> = list(schema, "enum")
            .iter()
            .filter_map(Json::as_str)
            .map(|value| {
                let spelled: String = value
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() {
                            c.to_ascii_uppercase()
                        } else {
                            '_'
                        }
                    })
                    .collect();
                let constant = unique(spelled, "VALUE", &mut taken);
                format!("    {constant}({})", literal(value))
            })
            .collect();
        format!(
            "{}public enum {name} {{\n{};\n\n    private final java.lang.String value;\n\n    \
             {name}(java.lang.String value) {{\n        this.value = value;\n    }}\n\n    \
             @com.fasterxml.jackson.annotation.JsonValue\n    \
             public java.lang.String value() {{\n        return value;\n    }}\n\n    \
             @com.fasterxml.jackson.annotation.JsonCreator\n    \
             public static {name} of(java.lang.String value) {{\n        \
             for ({name} constant : values()) {{\n            \
             if (constant.value.equals(value)) {{\n                return constant;\n            }}\n        \
             }}\n        throw new java.lang.IllegalArgumentException(\"not a {name}: \" + value);\n    \
             }}\n}}\n",
            self.head(schema),
            constants.join(",\n")
        )
    }

    #[implements("FR-194-AC-2")]
    fn union(&self, name: &str, schema: &Json) -> String {
        let mut taken = BTreeSet::from([name.to_ascii_lowercase()]);
        taken.extend(RESERVED.iter().map(|name| name.to_ascii_lowercase()));
        let mut subtypes = Vec::new();
        let mut permits = Vec::new();
        let mut records = Vec::new();
        for branch in list(schema, "oneOf") {
            let properties = branch.get("properties");
            let tag = properties
                .and_then(|properties| properties.get("kind"))
                .map_or("", |kind| text(kind, "const"));
            let variant = unique(camel(tag, true), "Variant", &mut taken);
            let payload = properties
                .and_then(|properties| properties.get("value"))
                .map_or_else(String::new, |value| {
                    format!(
                        "@com.fasterxml.jackson.annotation.JsonProperty(\"value\") {} value",
                        self.of(value)
                    )
                });
            subtypes.push(format!(
                "    @com.fasterxml.jackson.annotation.JsonSubTypes.Type(\n            \
                 value = {name}.{variant}.class, name = {})",
                literal(tag)
            ));
            permits.push(format!("{name}.{variant}"));
            records.push(format!(
                "    @com.fasterxml.jackson.annotation.JsonInclude(\n            \
                 com.fasterxml.jackson.annotation.JsonInclude.Include.NON_NULL)\n    \
                 record {variant}({payload}) implements {name} {{}}"
            ));
        }
        format!(
            "{}@com.fasterxml.jackson.annotation.JsonTypeInfo(\n        \
             use = com.fasterxml.jackson.annotation.JsonTypeInfo.Id.NAME,\n        \
             property = \"kind\")\n\
             @com.fasterxml.jackson.annotation.JsonSubTypes({{\n{}\n}})\n\
             public sealed interface {name}\n        permits {} {{\n{}\n}}\n",
            self.head(schema),
            subtypes.join(",\n"),
            permits.join(", "),
            records.join("\n\n")
        )
    }

    /// The schema of a record as jsonschema2pojo reads it.
    fn record(&self, name: &str, schema: &Json) -> Json {
        let mut taken = BTreeSet::from(["additionalproperties".to_owned(), "class".to_owned()]);
        let properties: Vec<_> = members(schema, "properties")
            .iter()
            .map(|(member, node)| {
                let mut entries = vec![
                    ("type", string("object")),
                    ("existingJavaType", string(self.of(node))),
                    (
                        "javaName",
                        string(unique(camel(member, false), "member", &mut taken)),
                    ),
                ];
                if let Some(description) = node.get("description").and_then(Json::as_str) {
                    entries.push(("description", string(comment(description))));
                }
                (member.clone(), object(entries))
            })
            .collect();
        let mut entries = vec![
            ("type", string("object")),
            ("javaType", string(self.named(name))),
            ("properties", Json::Object(properties)),
        ];
        if let Some(required) = schema.get("required") {
            entries.push(("required", required.clone()));
        }
        if schema.get("additionalProperties").and_then(Json::as_bool) == Some(false) {
            entries.push(("additionalProperties", Json::Bool(false)));
        }
        if let Some(description) = schema.get("description").and_then(Json::as_str) {
            entries.push(("description", string(comment(description))));
        }
        object(entries)
    }
}

/// Sorts the documents of a bundle into the schemas the generator reads and
/// the classes written here. `documents` are `(name, identity, schema)`.
#[implements("FR-194-AC-1", "FR-194-AC-3", "NFR-045-AC-2")]
pub fn plan(package_identity: &str, documents: &[(String, String, Json)]) -> Result<Plan, String> {
    let package = package_name(package_identity);
    let stem = camel(package.rsplit('.').next().unwrap_or_default(), true);
    let mapper = format!("{stem}Json");
    let known: BTreeSet<&str> = documents.iter().map(|(name, ..)| name.as_str()).collect();
    let mut taken = BTreeSet::new();
    for (name, identity, schema) in documents {
        let legal = name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !legal
            || KEYWORDS.contains(&name.as_str())
            || RESERVED.contains(&name.as_str())
            || name == &mapper
            || !taken.insert(name.to_ascii_lowercase())
        {
            return Err(format!(
                "{identity}: {name:?} cannot name a Java class of this package"
            ));
        }
        // The generator writes member names into doc comments, where Java
        // reads a `\u` sequence as an escape.
        if let Some((member, _)) = members(schema, "properties")
            .iter()
            .find(|(member, _)| member.contains("\\u"))
        {
            return Err(format!(
                "{identity}: the member name {member:?} holds a unicode escape"
            ));
        }
        if let Some(reference) =
            prepare::outside_reference(schema, &|target| known.contains(target))
        {
            return Err(format!(
                "{identity}: the reference {reference:?} names no document of the bundle"
            ));
        }
    }

    let types = Types {
        package: &package,
        integers: documents
            .iter()
            .filter(|(.., schema)| text(schema, "type") == "integer")
            .map(|(name, ..)| name.as_str())
            .collect(),
    };
    let mut schemas = BTreeMap::new();
    let mut sources = BTreeMap::new();
    let mut records = BTreeMap::new();
    for (name, identity, schema) in documents {
        let kind = text(schema, "type");
        let composed = schema.has("allOf") || schema.has("anyOf");
        let map = matches!(schema.get("additionalProperties"), Some(Json::Object(_)))
            && !schema.has("properties");
        let source = if schema.has("oneOf") {
            types.union(name, schema)
        } else if !composed && kind == "object" && !map {
            records.insert(name.clone(), identity.clone());
            schemas.insert(
                format!("{name}.json"),
                to_document_string(&types.record(name, schema)),
            );
            continue;
        } else if !composed && kind == "string" && schema.has("enum") && !schema.has("format") {
            types.enumeration(name, schema)
        } else if !composed && kind.is_empty() && schema.has("not") {
            format!(
                "{}public final class {name} {{\n    private {name}() {{}}\n}}\n",
                types.head(schema)
            )
        } else {
            types.wrapper(name, schema)
        };
        sources.insert(name.clone(), (Some(identity.clone()), source));
    }
    let fill = |template: &str| {
        format!(
            "{HEADER}{}",
            template
                .replace("@PACKAGE@", &package)
                .replace("@MAPPER@", &mapper)
        )
    };
    for (name, template) in [
        ("Nullable", NULLABLE),
        (mapper.as_str(), MAPPER),
        ("Extension", EXTENSION),
    ] {
        sources.insert(name.to_owned(), (None, fill(template)));
    }
    Ok(Plan {
        package,
        mapper,
        schemas,
        sources,
        records,
    })
}

/// The documents of a JSON Schema projection, without its index.
pub(crate) fn documents(files: &[JsonSchemaFile]) -> Result<Vec<(String, String, Json)>, String> {
    files
        .iter()
        .filter(|file| file.path != "index.json")
        .map(|file| {
            let schema = parse(&file.text).map_err(|error| error.to_string())?;
            let name = file.path.strip_suffix(".json").unwrap_or(&file.path);
            let identity = file
                .semantic_identities
                .first()
                .cloned()
                .unwrap_or_default();
            Ok((name.to_owned(), identity, schema))
        })
        .collect()
}

/// One file of the Java package.
pub struct Source {
    /// Package-relative path.
    pub path: String,
    /// The identity of the type the file declares.
    pub identity: Option<String>,
    /// Its text.
    pub text: String,
}

/// Runs the pinned generator over a plan and returns the whole package.
#[implements("FR-194-AC-4", "NFR-045-AC-5")]
pub fn write(
    plan: &Plan,
    version: &str,
    toolchain: &runner::JavaToolchain,
    limits: Limits,
) -> Result<Vec<Source>, String> {
    let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
    let (input, out) = (directory.path().join("in"), directory.path().join("out"));
    for path in [&input, &out] {
        fs::create_dir(path).map_err(|error| error.to_string())?;
    }
    for (name, schema) in &plan.schemas {
        fs::write(input.join(name), schema).map_err(|error| error.to_string())?;
    }
    let mut generated = BTreeMap::new();
    if !plan.schemas.is_empty() {
        runner::jsonschema2pojo(
            toolchain,
            &input,
            &out,
            &plan.package,
            runner::CLOSED_PORT,
            limits,
        )?;
        generated = runner::files(&out)?;
    }
    let directory = format!("src/main/java/{}", plan.package.replace('.', "/"));
    let artifact = plan
        .package
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .replace('_', "-");
    let mut sources = vec![Source {
        path: "pom.xml".to_owned(),
        identity: None,
        text: POM
            .replace("@PACKAGE@", &plan.package)
            .replace("@ARTIFACT@", &artifact)
            .replace("@VERSION@", version),
    }];
    let mut expected: BTreeSet<&str> = plan.records.keys().map(String::as_str).collect();
    for (path, text) in generated {
        let name = path
            .rsplit('/')
            .next()
            .and_then(|file| file.strip_suffix(".java"))
            .unwrap_or_default()
            .to_owned();
        if !expected.remove(name.as_str()) {
            return Err(format!("the generator wrote the unexpected file {path:?}"));
        }
        sources.push(Source {
            path: format!("{directory}/{name}.java"),
            identity: plan.records.get(&name).cloned(),
            text: format!("{HEADER}{text}"),
        });
    }
    if let Some(missing) = expected.first() {
        return Err(format!("the generator wrote no class {missing}"));
    }
    sources.extend(plan.sources.iter().map(|(name, (identity, text))| Source {
        path: format!("{directory}/{name}.java"),
        identity: identity.clone(),
        text: text.clone(),
    }));
    sources.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(sources)
}
