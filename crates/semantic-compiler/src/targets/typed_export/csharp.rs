//! The C# export. Corvus.JsonSchema writes a type for every document of the
//! bundle. The bundle is changed only where no verdict changes: each union
//! variant becomes a document of its own, so that its type has a stable name; a
//! document the generator would fold into a built-in type keeps a type of its
//! own; and annotation text cannot end a line of a comment.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

use agent_ix_semantic_ir::json::{parse, to_document_string, Json};
use agent_ix_semantic_schema::COMMON;
use ix_trace_rs::implements;

use super::{
    camel, prepare,
    runner::{self, CsharpToolchain, Limits},
    Source,
};

const PROJECT: &str = include_str!("templates/package.csproj");
const PACKAGE_LOCK: &str = include_str!("templates/packages.lock.json");
const HEADER: &str = "// SPDX-License-Identifier: AGPL-3.0-or-later\n";
/// The cache file the generator writes beside the sources; it holds the time of
/// the run.
const GENERATOR_LOCK: &str = "corvusjson-jsonschema.lock";

/// Names a type cannot have: C# keywords, the names the generator declares or
/// qualifies with in the namespace of the package, and the names of members and
/// helpers of the generated types, which the generator does not rename itself.
/// A document of one of these names has the type `<Name>Model`.
pub const RESERVED: &[&str] = &[
    "Build",
    "Builder",
    "Clone",
    "ComplexValueBuilder",
    "Corvus",
    "Create",
    "CreateBuilder",
    "DebuggerDisplay",
    "DefaultInstance",
    "EnumerateArray",
    "EnumerateObject",
    "Equals",
    "EvaluateSchema",
    "Freeze",
    "From",
    "GetArrayLength",
    "GetHashCode",
    "GetPropertyCount",
    "IFormatProvider",
    "IFormattable",
    "IJsonDocument",
    "IJsonElement",
    "IJsonSchemaResultsCollector",
    "IMutableJsonDocument",
    "ISpanFormattable",
    "IUtf8SpanFormattable",
    "Ix",
    "JsonAny",
    "JsonArray",
    "JsonBase64Content",
    "JsonBase64String",
    "JsonBoolean",
    "JsonContent",
    "JsonDate",
    "JsonDateTime",
    "JsonDocumentOptions",
    "JsonDuration",
    "JsonElement",
    "JsonElementHelpers",
    "JsonInt64",
    "JsonInteger",
    "JsonNotAny",
    "JsonNull",
    "JsonNumber",
    "JsonObject",
    "JsonPropertyNames",
    "JsonSchema",
    "JsonSchemaEvaluation",
    "JsonString",
    "JsonTime",
    "JsonTokenType",
    "JsonUuid",
    "JsonValueKind",
    "JsonWorkspace",
    "Kind",
    "Match",
    "Mutable",
    "NodaTime",
    "ParseValue",
    "Rank",
    "Regex",
    "Source",
    "System",
    "ToString",
    "TryFormat",
    "TryGetProperty",
    "TryGetValue",
    "TryParseValue",
    "UnescapedUtf8JsonString",
    "Utf8Formatter",
    "Utf8JsonReader",
    "Utf8JsonWriter",
    "ValueKind",
    "WriteTo",
    "abstract",
    "as",
    "base",
    "bool",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "checked",
    "class",
    "const",
    "continue",
    "decimal",
    "default",
    "delegate",
    "do",
    "double",
    "dynamic",
    "else",
    "enum",
    "event",
    "explicit",
    "extern",
    "false",
    "finally",
    "fixed",
    "float",
    "for",
    "foreach",
    "goto",
    "if",
    "implicit",
    "in",
    "int",
    "interface",
    "internal",
    "is",
    "lock",
    "long",
    "namespace",
    "new",
    "nint",
    "nuint",
    "null",
    "object",
    "operator",
    "out",
    "override",
    "params",
    "private",
    "protected",
    "public",
    "readonly",
    "record",
    "ref",
    "required",
    "return",
    "sbyte",
    "sealed",
    "short",
    "sizeof",
    "stackalloc",
    "static",
    "string",
    "struct",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "uint",
    "ulong",
    "unchecked",
    "unsafe",
    "ushort",
    "using",
    "var",
    "virtual",
    "void",
    "volatile",
    "while",
];

/// The keywords the generator folds a document of into a built-in type.
const FOLDED: &[&str] = &[
    "$schema",
    "$id",
    "$comment",
    "$anchor",
    "$defs",
    "title",
    "description",
    "type",
    "format",
    "contentEncoding",
    "contentMediaType",
    "default",
    "examples",
    "readOnly",
    "deprecated",
];

/// The namespace and documents of one package.
#[derive(Debug)]
pub struct Plan {
    /// The C# namespace, also the name of the project.
    pub namespace: String,
    /// The documents handed to the generator, by name.
    pub schemas: BTreeMap<String, Document>,
    /// The identity each type declares, by type name.
    pub identities: BTreeMap<String, String>,
}

/// One document of the bundle.
#[derive(Debug)]
pub struct Document {
    /// Its `$id`.
    pub id: String,
    /// The name of its C# type.
    pub type_name: String,
    /// Its schema.
    pub schema: Json,
}

/// The type name of the document `name`: the name itself unless it is
/// [`RESERVED`] or a segment of the namespace. `taken` holds the type names in
/// use, without case, as some file systems compare the files they name.
fn type_name(name: &str, segments: &[&str], taken: &mut BTreeSet<String>) -> String {
    let base = if RESERVED.contains(&name) || segments.contains(&name) {
        format!("{name}Model")
    } else {
        name.to_owned()
    };
    let mut candidate = base.clone();
    let mut suffix = 1;
    while !taken.insert(candidate.to_ascii_lowercase()) {
        suffix += 1;
        candidate = format!("{base}{suffix}");
    }
    candidate
}

fn text<'a>(node: &'a Json, key: &str) -> &'a str {
    node.get(key).and_then(Json::as_str).unwrap_or_default()
}

/// The C# namespace of an IR package identity.
fn namespace(identity: &str) -> String {
    let mut segments = vec!["Ix".to_owned()];
    for segment in identity.split('/') {
        let mut name = camel(segment, true);
        if name.starts_with(|c: char| c.is_ascii_digit()) {
            name.insert(0, '_');
        }
        if !name.is_empty() {
            segments.push(name);
        }
    }
    segments.join(".")
}

fn with_entry(node: &Json, key: &str, value: Json) -> Json {
    let mut entries = node.as_object().unwrap_or_default().to_vec();
    match entries.iter_mut().find(|(name, _)| name == key) {
        Some(entry) => entry.1 = value,
        None => entries.push((key.to_owned(), value)),
    }
    Json::Object(entries)
}

/// `value` with every line terminator C# knows written as a line feed: the
/// generator splits comment text at line feeds only, so any other terminator
/// would end the comment.
fn lines(value: &Json) -> Json {
    match value {
        Json::Str(text) => Json::Str(
            text.replace("\r\n", "\n")
                .replace(['\r', '\u{85}', '\u{2028}', '\u{2029}'], "\n"),
        ),
        Json::Array(items) => Json::Array(items.iter().map(lines).collect()),
        Json::Object(entries) => Json::Object(
            entries
                .iter()
                .map(|(key, value)| (key.clone(), lines(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// `schema` with the annotation text of every subschema passed through
/// [`lines`] and every `default` removed: the accessor of an absent member with
/// a `default` would answer with it, so that absent could not be told from
/// present. Values that decide a verdict are left as they are.
fn annotations(schema: &Json) -> Json {
    match schema {
        Json::Object(entries) => Json::Object(
            entries
                .iter()
                .filter(|(key, _)| key != "default")
                .map(|(key, value)| {
                    let value = match (key.as_str(), value) {
                        ("title" | "description" | "$comment", Json::Str(_)) | ("examples", _) => {
                            lines(value)
                        }
                        // Member names are data: a member may be called `title`.
                        ("properties" | "$defs", Json::Object(members)) => Json::Object(
                            members
                                .iter()
                                .map(|(name, member)| (name.clone(), annotations(member)))
                                .collect(),
                        ),
                        ("const" | "enum", _) => value.clone(),
                        _ => annotations(value),
                    };
                    (key.clone(), value)
                })
                .collect(),
        ),
        Json::Array(items) => Json::Array(items.iter().map(annotations).collect()),
        other => other.clone(),
    }
}

/// A document of nothing but [`FOLDED`] keywords, given an `allOf` that asserts
/// nothing, so that the generator writes a type of its name.
fn named(schema: Json) -> Json {
    let folded = schema.as_object().is_some_and(|entries| {
        entries
            .iter()
            .all(|(key, _)| FOLDED.contains(&key.as_str()) || key.starts_with("x-"))
    });
    if folded {
        with_entry(
            &schema,
            "allOf",
            Json::Array(vec![Json::Object(Vec::new())]),
        )
    } else {
        schema
    }
}

/// The document a union variant becomes, beside the union's own `$id`.
#[implements("FR-195-AC-2")]
fn variant(union: &Json, id: &str, name: &str, branch: &Json) -> (String, Json) {
    let base = id.rsplit_once('/').map_or("", |(base, _)| base);
    let id = format!("{base}/{name}.json");
    let mut entries = vec![
        (
            "$schema".to_owned(),
            Json::Str(text(union, "$schema").to_owned()),
        ),
        ("$id".to_owned(), Json::Str(id.clone())),
        ("title".to_owned(), Json::Str(name.to_owned())),
    ];
    entries.extend(
        branch
            .as_object()
            .unwrap_or_default()
            .iter()
            .filter(|(key, _)| !matches!(key.as_str(), "$schema" | "$id" | "title"))
            .cloned(),
    );
    (id, Json::Object(entries))
}

/// `node` with each reference into `definitions` written out.
fn inlined(node: &Json, definitions: &Json) -> Json {
    if let Some(found) = node
        .get("$ref")
        .and_then(Json::as_str)
        .and_then(|reference| reference.strip_prefix("#/$defs/"))
        .and_then(|name| definitions.get(name))
    {
        return inlined(found, definitions);
    }
    match node {
        Json::Object(entries) => Json::Object(
            entries
                .iter()
                .map(|(key, value)| (key.clone(), inlined(value, definitions)))
                .collect(),
        ),
        Json::Array(items) => Json::Array(
            items
                .iter()
                .map(|item| inlined(item, definitions))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The schema of a semantic-IR extension envelope, as the IR contract defines
/// it.
#[implements("FR-195-AC-3")]
pub fn extension_schema() -> Result<Json, String> {
    let common = parse(COMMON).map_err(|error| error.to_string())?;
    let definitions = common.get("$defs").ok_or("the IR schema has no $defs")?;
    let extension = definitions
        .get("extension")
        .ok_or("the IR schema defines no extension")?;
    Ok(inlined(extension, definitions))
}

/// Checks the names and references of a bundle and hoists its union variants.
/// `documents` are `(name, identity, schema)`.
#[implements("FR-195-AC-1", "FR-195-AC-2", "FR-195-AC-5", "NFR-045-AC-1")]
pub fn plan(package_identity: &str, documents: &[(String, String, Json)]) -> Result<Plan, String> {
    let namespace = namespace(package_identity);
    let segments: Vec<&str> = namespace.split('.').collect();
    let known: BTreeSet<&str> = documents.iter().map(|(name, ..)| name.as_str()).collect();
    // Document names are file names, compared without case.
    let mut files = BTreeSet::new();
    for (name, identity, schema) in documents {
        let legal = name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !legal || !files.insert(name.to_ascii_lowercase()) {
            return Err(format!(
                "{identity}: {name:?} cannot name a C# type of this package"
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

    let mut taken = BTreeSet::new();
    let mut schemas = BTreeMap::new();
    let mut identities = BTreeMap::new();
    let mut add = |name: String, identity: &str, id: String, schema: Json| {
        let type_name = type_name(&name, &segments, &mut taken);
        identities.insert(type_name.clone(), identity.to_owned());
        let document = Document {
            id,
            type_name,
            schema,
        };
        schemas.insert(name, document);
    };
    for (name, identity, schema) in documents {
        let id = match text(schema, "$id") {
            "" => format!("https://agent-ix.dev/schema/{package_identity}/{name}.json"),
            id => id.to_owned(),
        };
        let mut schema = schema.clone();
        if let Some(branches) = schema.get("oneOf").and_then(Json::as_array) {
            let mut references = Vec::new();
            for branch in branches {
                let tag = branch
                    .get("properties")
                    .and_then(|properties| properties.get("kind"))
                    .map_or("", |kind| text(kind, "const"));
                let tag = camel(tag, true);
                let base = format!("{name}{}", if tag.is_empty() { "Variant" } else { &tag });
                let mut hoisted = base.clone();
                let mut suffix = 1;
                while !files.insert(hoisted.to_ascii_lowercase()) {
                    suffix += 1;
                    hoisted = format!("{base}{suffix}");
                }
                references.push(Json::Object(vec![(
                    "$ref".to_owned(),
                    Json::Str(format!("./{hoisted}.json")),
                )]));
                let (id, schema) = variant(&schema, &id, &hoisted, branch);
                add(hoisted, identity, id, schema);
            }
            schema = with_entry(&schema, "oneOf", Json::Array(references));
        }
        schema = named(with_entry(&schema, "$id", Json::Str(id.clone())));
        add(name.clone(), identity, id, schema);
    }
    // The extension envelope of the IR contract, which the bundle has no
    // document for. A model's own type of the name keeps it.
    let name = if files.contains("extension") {
        "SemanticExtension"
    } else {
        "Extension"
    };
    let id = format!("https://agent-ix.dev/schema/{package_identity}/{name}.json");
    let schema = with_entry(&extension_schema()?, "$id", Json::Str(id.clone()));
    add(
        name.to_owned(),
        &format!("ix://{package_identity}"),
        id,
        schema,
    );
    for document in schemas.values_mut() {
        document.schema = annotations(&document.schema);
    }
    Ok(Plan {
        namespace,
        schemas,
        identities,
    })
}

fn object(entries: Vec<(&str, Json)>) -> Json {
    Json::Object(
        entries
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
    )
}

/// The generation specification: every document is a root type, and each is
/// listed with its `$id` so that no reference is resolved anywhere else.
fn specification(plan: &Plan) -> Json {
    let string = |value: &str| Json::Str(value.to_owned());
    let roots = plan
        .schemas
        .values()
        .map(|document| {
            object(vec![
                ("schemaFile", string(&document.id)),
                ("outputRootTypeName", string(&document.type_name)),
            ])
        })
        .collect();
    let files = plan
        .schemas
        .iter()
        .map(|(name, document)| {
            object(vec![
                ("canonicalUri", string(&document.id)),
                ("contentPath", string(&format!("./{name}.json"))),
            ])
        })
        .collect();
    object(vec![
        ("rootNamespace", string(&plan.namespace)),
        ("typesToGenerate", Json::Array(roots)),
        ("additionalFiles", Json::Array(files)),
        ("outputPath", string("../out")),
    ])
}

/// Runs the pinned generator over a plan and returns the whole package.
#[implements("FR-195-AC-4", "NFR-045-AC-5")]
pub fn write(
    plan: &Plan,
    version: &str,
    toolchain: &CsharpToolchain,
    limits: Limits,
) -> Result<Vec<Source>, String> {
    let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
    let (input, out) = (directory.path().join("in"), directory.path().join("out"));
    for path in [&input, &out] {
        fs::create_dir(path).map_err(|error| error.to_string())?;
    }
    for (name, document) in &plan.schemas {
        fs::write(
            input.join(format!("{name}.json")),
            to_document_string(&document.schema),
        )
        .map_err(|error| error.to_string())?;
    }
    let specification_file = input.join("generation.config");
    fs::write(
        &specification_file,
        to_document_string(&specification(plan)),
    )
    .map_err(|error| error.to_string())?;
    let mut generated = BTreeMap::new();
    if !plan.schemas.is_empty() {
        runner::corvusjson(
            toolchain,
            &specification_file,
            &out,
            runner::CLOSED_PORT,
            limits,
        )?;
        generated = runner::files(&out)?;
    }
    let mut sources = vec![
        Source {
            path: format!("{}.csproj", plan.namespace),
            identity: None,
            text: PROJECT
                .replace("@NAMESPACE@", &plan.namespace)
                .replace("@VERSION@", version),
        },
        Source {
            path: "packages.lock.json".to_owned(),
            identity: None,
            text: PACKAGE_LOCK.to_owned(),
        },
    ];
    let mut expected: BTreeSet<&str> = plan.identities.keys().map(String::as_str).collect();
    for (path, text) in generated {
        if path == GENERATOR_LOCK {
            continue;
        }
        if !path.ends_with(".cs") {
            return Err(format!("the generator wrote the unexpected file {path:?}"));
        }
        let name = path.split('.').next().unwrap_or_default();
        expected.remove(name);
        sources.push(Source {
            identity: plan.identities.get(name).cloned(),
            text: format!("{HEADER}{text}"),
            path,
        });
    }
    if let Some(missing) = expected.first() {
        return Err(format!("the generator wrote no type {missing}"));
    }
    sources.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(sources)
}
