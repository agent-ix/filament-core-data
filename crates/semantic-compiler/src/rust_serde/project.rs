//! Pure assembly of generated Rust Serde crate files from admitted IR.

use super::constraints::{self, Refusal};
use super::envelope::{self, Export};
use super::identity::{self, TypeMetadata};
use super::model::Types;
use super::names::{self, NameCase};
use super::source::{self, Constraint, Enumeration, Variant};
use super::support;
use crate::enforcement::Generated;
use agent_ix_semantic_ir::diag::{locus_for, Located, Severity};
use agent_ix_semantic_ir::json::Json;
use agent_ix_semantic_ir::vocabulary::Shape;
use ix_trace_rs::implements;
use std::collections::{BTreeMap, BTreeSet};

const OWNER: &str = "ix://agent-ix/filament-core-data/rust-backend";
static NULL: Json = Json::Null;
type ProjectionResult<T> = Result<T, Box<Located>>;

const RESERVED: &[&str] = &[
    // Generated modules use these prelude types and constructors unqualified.
    "Box",
    "Vec",
    "Option",
    "Some",
    "None",
    "Result",
    "Ok",
    "Err",
    "Bytes",
    "Date",
    "DateTime",
    "Duration",
    "Extension",
    "Nullable",
    "NumberLexeme",
    "SemanticIdentity",
    "SemanticType",
    "SemanticValue",
    "SourceLocusPath",
    "UnknownMembers",
    "UnknownVariant",
    "Uuid",
    "ValidationError",
    "Diagnostic",
    "TypeMeta",
    "FieldMeta",
    "MatcherError",
];

/// May be handed to the target writer once every declaration is projected.
pub struct Artifact {
    /// Crate-relative file path.
    pub path: String,
    /// File contents.
    pub text: String,
    /// Semantic identity carried by the file.
    pub identity: String,
}

/// The memory-only result of a Rust target projection.
pub struct Projection {
    /// All files in code-point order by path.
    pub files: Vec<Artifact>,
    /// Diagnostics of every reached rule packaged for the caller.
    pub diagnostics: Vec<Located>,
}

struct Entry<'a> {
    node: &'a Json,
    identity: &'a str,
    display_name: &'a str,
    index: usize,
    kind: &'a str,
    rendering: &'a str,
    name: String,
    module: String,
    constant: String,
    docs: Vec<String>,
    extensions: Vec<&'a str>,
    support: Option<String>,
}

impl<'a> Entry<'a> {
    fn export(&self) -> Export<'_> {
        Export {
            identity: self.identity,
            module_name: &self.module,
            type_name: &self.name,
            docs: &self.docs,
            extensions: &self.extensions,
        }
    }

    fn pointer(&self) -> String {
        format!("/ir/types/{}", self.index)
    }
}

struct Context<'a> {
    types: Types<'a>,
    entries: Vec<Entry<'a>>,
    names: BTreeMap<&'a str, usize>,
    boxed: BTreeSet<String>,
    omitted: BTreeSet<&'a str>,
    derives_hash: BTreeSet<&'a str>,
}

fn get<'a>(node: &'a Json, key: &str) -> &'a Json {
    node.get(key).unwrap_or(&NULL)
}

fn text<'a>(node: &'a Json, key: &str) -> &'a str {
    get(node, key).as_str().unwrap_or_default()
}

fn list<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    get(node, key).as_array().unwrap_or_default()
}

fn extensions(node: &Json) -> Vec<&str> {
    list(node, "extensions")
        .iter()
        .map(|node| text(node, "identity"))
        .collect()
}

fn docs(node: &Json, identity: &str, unit: Option<&str>) -> Vec<String> {
    let fallback = identity.rsplit('/').next().unwrap_or(identity);
    let roles: Vec<_> = list(node, "roles")
        .iter()
        .filter_map(Json::as_str)
        .collect();
    envelope::docs(
        identity,
        fallback,
        get(node, "displayName").as_str(),
        &roles,
        unit,
    )
}

fn located(code: &'static str, pointer: String, diagnostic: String, warning: bool) -> Located {
    Located {
        pointer,
        code,
        severity: if warning {
            Severity::Warning
        } else {
            Severity::Error
        },
        message: diagnostic,
        owner: if code.starts_with("agent-ix.semantic-ir.") {
            "ix://agent-ix/filament-core-data/semantic-ir".to_owned()
        } else {
            OWNER.to_owned()
        },
        blocking: !warning,
        locus: None,
    }
}

macro_rules! rust_error {
    ($code:literal, $pointer:expr, $message:expr $(,)?) => {
        Box::new($crate::rust_serde::project::located(
            concat!("agent-ix.rust-backend.", $code),
            $pointer,
            $message,
            false,
        ))
    };
}

mod constructs;
mod contracts;
pub(crate) use contracts::descriptor as contract_descriptor;
mod defaults;
mod fields;
mod graph;
mod scalar;

fn limit_fragment(raw: &str) -> String {
    let mut fragment = String::new();
    let mut space = false;
    for point in raw.chars() {
        if point.is_whitespace() {
            if !space {
                fragment.push(' ');
            }
            space = true;
        } else {
            fragment.push(point);
            space = false;
        }
    }
    if let Some((index, _)) = fragment.char_indices().nth(120) {
        let last = fragment[..index]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index);
        fragment.truncate(last);
        fragment.push('…');
    }
    fragment
}

fn name_error(pointer: String, error: names::NameRefusal) -> Box<Located> {
    let identity = limit_fragment(&error.identity);
    rust_error!(
        "UNRENDERABLE_NAME",
        pointer,
        format!("the name of {identity} {}", error.reason)
    )
}

#[implements("FR-133-AC-2", "FR-133-AC-7")]
fn named<'a>(node: &'a Json, index: usize, types: &Types<'a>) -> ProjectionResult<Entry<'a>> {
    let identity = text(node, "identity");
    let authored = get(node, "displayName")
        .as_str()
        .filter(|name| !name.is_empty());
    let display_name = authored.unwrap_or_else(|| identity.rsplit('/').next().unwrap_or(identity));
    let derived = |name, case| {
        names::derive(name, identity, case)
            .map_err(|error| name_error(format!("/ir/types/{index}"), error))
    };
    let name = derived(display_name, NameCase::Pascal)?;
    let kind = types.kind(node);
    let rendering = match types.shape(node) {
        Some(Shape::Record | Shape::Sequence | Shape::StateMachine) => "record",
        Some(Shape::Enumeration) => "enum",
        Some(Shape::Interface) => "interface",
        Some(Shape::Namespace) => "namespace",
        Some(Shape::Alias) => "alias",
        Some(Shape::Tuple) => "tuple",
        None => kind,
    };
    let support = if kind == "scalar" {
        super::rows::scalar_base(text(node, "scalar"))
            .filter(|support| support.strip_prefix("crate::support::") == Some(name.as_str()))
    } else {
        None
    };
    let name = if support.is_none() && RESERVED.contains(&name.as_str()) {
        let qualifier = names::package_qualifier(identity)
            .map_err(|error| name_error(format!("/ir/types/{index}"), error))?;
        format!("{qualifier}{name}")
    } else {
        name
    };
    Ok(Entry {
        node,
        identity,
        display_name,
        index,
        kind,
        rendering,
        name,
        module: derived(display_name, NameCase::Snake)?,
        constant: derived(display_name, NameCase::Constant)?,
        docs: docs(node, identity, None),
        extensions: extensions(node),
        support,
    })
}

pub(crate) fn native_scalar(reference: &str) -> Option<&'static str> {
    let name = reference.strip_prefix(agent_ix_semantic_ir::rules::NATIVE_PREFIX)?;
    Some(match name {
        "UUID" => "uuid",
        "Boolean" => "boolean",
        "Integer" => "integer",
        "Decimal" => "decimal",
        "Float32" => "float32",
        "Float64" => "float64",
        "String" => "string",
        "Timestamp" => "datetime",
        "Date" => "date",
        "Duration" => "duration",
        "Bytes" => "bytes",
        "JsonObject" => "any",
        _ => return None,
    })
}

impl<'a> Context<'a> {
    fn entry(&self, identity: &str) -> Option<&Entry<'a>> {
        self.names
            .get(identity)
            .and_then(|at| self.entries.get(*at))
    }

    #[implements("FR-133-AC-3")]
    fn reference(
        &self,
        reference: &str,
        edge: &str,
        position: &str,
        source: &Entry<'_>,
    ) -> ProjectionResult<String> {
        if let Some(base) = native_scalar(reference).and_then(super::rows::scalar_base) {
            return Ok(base);
        }
        let owner = limit_fragment(source.identity);
        let identity = limit_fragment(reference);
        if self.omitted.contains(reference) {
            return Err(Box::new(located(
                "agent-ix.semantic-ir.UNDECLARED_LOSS", source.pointer(),
                format!("the {position} of {owner} names {identity}, which the profile drops while {owner} is retained; the profile does not list {owner} in allowedOmissions"),
                false,
            )));
        }
        let Some(target) = self.entry(reference) else {
            return Err(Box::new(located(
                "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF",
                source.pointer(),
                format!("the {position} of {owner} names {identity}, which resolves to nothing"),
                false,
            )));
        };
        if get(target.node, "abstract").as_bool() == Some(true) && position != "reference target" {
            return Err(rust_error!("UNSUPPORTED_CONSTRUCT", source.pointer(),
                format!("the {position} of {owner} names the abstract type {identity}, which has no Rust value type of its own"),
            ));
        }
        if let Some(support) = &target.support {
            return Ok(support.clone());
        }
        let base = format!("crate::{}", target.name);
        if self.boxed.contains(edge) {
            Ok(format!("Box<{base}>"))
        } else {
            Ok(base)
        }
    }

    fn constraints(
        &self,
        pointer: String,
        declared: impl IntoIterator<Item = &'a Json>,
        kind: &str,
        scalar: Option<&str>,
    ) -> ProjectionResult<Vec<Constraint<'a>>> {
        declared.into_iter().map(|constraint| {
            let identity = text(constraint, "identity");
            let keyword = text(constraint, "keyword");
            let check = constraints::lower(constraint, kind, scalar).map_err(|reason| {
                let (code, detail, reader) = match reason {
                    Refusal::UnknownKeyword => ("UNSUPPORTED_CONSTRUCT", format!("names an unsupported keyword {keyword}"), false),
                    Refusal::NotApplicable => ("CONSTRAINT_NOT_APPLICABLE", format!("names the keyword {keyword}, which does not apply to a subject of kind {kind}"), true),
                    Refusal::UnorderedSubject => ("UNORDERED_SUBJECT", format!("bounds a {} subject, and the contract states no order over it", scalar.unwrap_or(kind)), false),
                    Refusal::InvalidOperand => ("INVALID_OPERAND", format!("carries an invalid operand for {keyword}"), true),
                    Refusal::UnsupportedPattern(error) => ("UNSUPPORTED_PATTERN", format!("carries a pattern the backend cannot express: {}", error.construct), false),
                    Refusal::UnknownFormat(name) => ("UNKNOWN_FORMAT", format!("names the format {}, which the generated registry does not carry", limit_fragment(name)), false),
                };
                let code = match (code, reader) {
                    ("UNSUPPORTED_CONSTRUCT", _) => "agent-ix.rust-backend.UNSUPPORTED_CONSTRUCT",
                    ("UNORDERED_SUBJECT", _) => "agent-ix.rust-backend.UNORDERED_SUBJECT",
                    ("UNSUPPORTED_PATTERN", _) => "agent-ix.rust-backend.UNSUPPORTED_PATTERN",
                    ("UNKNOWN_FORMAT", _) => "agent-ix.rust-backend.UNKNOWN_FORMAT",
                    ("CONSTRAINT_NOT_APPLICABLE", true) => "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE",
                    _ => "agent-ix.semantic-ir.INVALID_OPERAND",
                };
                Box::new(located(code, pointer.clone(), format!("the constraint {} {detail}", limit_fragment(identity)), false))
            })?;
            Ok(Constraint { identity, keyword, check })
        }).collect()
    }
}

fn check_namespace(
    entries: &[Entry<'_>],
    key: impl for<'a> Fn(&'a Entry<'_>) -> &'a str,
    diagnostics: &mut Vec<Located>,
) {
    let mut claimed = BTreeMap::new();
    for entry in entries.iter().filter(|entry| entry.support.is_none()) {
        let name = key(entry);
        if let Some(first) = claimed.get(name) {
            diagnostics.push(*rust_error!(
                "NAME_COLLISION",
                entry.pointer(),
                format!(
                    "the generated name {name} is claimed by {first} and {}",
                    entry.identity
                ),
            ));
        } else {
            claimed.insert(name, entry.identity);
        }
    }
}

#[implements("FR-055-AC-18")]
fn check_state_names<'a>(types: &Types<'a>, entries: &[Entry<'a>], diagnostics: &mut Vec<Located>) {
    let mut names = BTreeMap::new();
    for entry in entries.iter().filter(|entry| entry.support.is_none()) {
        names.insert(entry.name.clone(), entry.identity);
    }
    for entry in entries {
        let name = constructs::state_type_name(types, entry);
        let bound = entry.node.has("stateField");
        if name.is_none() && !bound {
            continue;
        }
        let machine = crate::enforcement::machine(types, entry.node);
        let generated = [
            name.filter(|_| !bound),
            machine.as_ref().map(|_| format!("{}Trigger", entry.name)),
        ]
        .into_iter()
        .flatten()
        .chain(
            machine
                .as_ref()
                .filter(|machine| !machine.guards.is_empty())
                .map(|_| format!("{}Guard", entry.name)),
        );
        for name in generated {
            if let Some(previous) = names.insert(name.clone(), entry.identity) {
                diagnostics.push(*rust_error!(
                    "NAME_COLLISION",
                    entry.pointer(),
                    format!(
                        "the generated name {name} is claimed by {previous} and {}",
                        entry.identity
                    )
                ));
            }
        }
    }
}

fn enumeration(context: &Context<'_>, entry: &Entry<'_>) -> ProjectionResult<String> {
    let union = entry.rendering == "union";
    let policy = text(entry.node, "unknownPolicy");
    let variants = list(entry.node, "variants");
    let mapped: Vec<_> = variants.iter().enumerate().map(|(index, variant)| {
        let identity = text(variant, "identity");
        let wire = text(variant, "name");
        let pointer = format!("{}/variants/{index}", entry.pointer());
        let derived = names::derive(wire, identity, NameCase::Pascal)
            .map_err(|error| name_error(pointer.clone(), error))?;
        let payload = get(variant, "payloadType").as_str().map(|reference| {
            if !union {
                return Err(rust_error!("PAYLOAD_ON_ENUM_VARIANT", pointer,
                    format!("the enum variant {} carries a payloadType, which only a union variant may", limit_fragment(identity)),
                ));
            }
            context.reference(reference, &format!("{identity}#payloadType"), "variant payloadType", entry)
        }).transpose()?;
        Ok((identity, derived, wire, payload, docs(variant, identity, None)))
    }).collect::<ProjectionResult<_>>()?;

    let mut claimed: Vec<_> = mapped
        .iter()
        .map(|(identity, identifier, ..)| (identifier.as_str(), *identity))
        .collect();
    if policy != "reject" {
        claimed.push((
            "Unknown",
            "ix://agent-ix/filament-core-data/rust-backend/reserved/UnknownVariant",
        ));
    }
    if let Some(collision) = names::collisions(claimed).first() {
        return Err(rust_error!(
            "NAME_COLLISION",
            entry.pointer(),
            format!(
                "the variant name {} is claimed by {} and {}",
                collision.identifier, collision.first, collision.second
            ),
        ));
    }

    let variants = mapped
        .iter()
        .map(|(_, identifier, wire, payload, docs)| Variant {
            identifier,
            wire,
            payload: payload.as_deref(),
            docs,
        })
        .collect::<Vec<_>>();
    Ok(source::render_enum(&Enumeration {
        identity: entry.identity,
        display_name: entry.display_name,
        name: &entry.name,
        docs: &entry.docs,
        union,
        untagged: text(entry.node, "representation") == "untagged",
        unknown_policy: policy,
        variants: &variants,
    }))
}

/// Gives each diagnostic the locus the shared precedence selects for its
/// pointer. A pointer names a node of the bundle, whose `ir` member is `ir`.
#[implements("FR-068-AC-33", "FR-068-AC-34", "FR-068-AC-37", "FR-068-AC-38")]
fn with_loci(ir: &Json, mut diagnostics: Vec<Located>) -> Vec<Located> {
    // A constraint the shared refusal path names at its pointer is not named
    // again by the lowering of the types that use it.
    let named: Vec<(String, String, String)> = diagnostics
        .iter()
        .filter(|known| {
            known
                .message
                .starts_with(&format!("{}: the constraint ", known.pointer))
        })
        .filter_map(|known| {
            let rest = known.message.split("the constraint ").nth(1)?;
            Some((
                known.code.to_owned(),
                known.pointer.clone(),
                rest.split(' ').next()?.to_owned(),
            ))
        })
        .collect();
    diagnostics.retain(|diagnostic| {
        !named.iter().any(|(code, pointer, identity)| {
            *code == diagnostic.code
                && *pointer != diagnostic.pointer
                && diagnostic.message.contains(identity.as_str())
        })
    });
    for diagnostic in &mut diagnostics {
        diagnostic.locus = diagnostic
            .pointer
            .strip_prefix("/ir")
            .and_then(|pointer| locus_for(ir, pointer));
    }
    diagnostics
}

/// Projects all files of a Rust crate or returns diagnostics with an empty file set.
#[implements("FR-054-AC-18", "FR-142-AC-7", "FR-055-AC-2", "FR-133-AC-4")]
pub fn project(ir: &Json, allowed_omissions: &[&str]) -> Projection {
    project_with_contracts(ir, allowed_omissions, false)
}

#[implements("FR-160-AC-1")]
pub(crate) fn project_with_contracts(
    ir: &Json,
    allowed_omissions: &[&str],
    include_contracts: bool,
) -> Projection {
    let types = Types::new(ir);
    let mut diagnostics: Vec<_> = types.refused().to_vec();
    diagnostics.extend(types.default_refusals(ir));
    let omitted: BTreeSet<_> = allowed_omissions.iter().copied().collect();
    let mut entries = Vec::new();
    for (index, node) in list(ir, "types").iter().enumerate() {
        let identity = text(node, "identity");
        if omitted.contains(identity) {
            diagnostics.push(located(
                "agent-ix.rust-backend.DECLARED_LOSS", format!("/ir/types/{index}"),
                format!("the type {} is dropped from the generated crate because the profile lists it in allowedOmissions", limit_fragment(identity)), true,
            ));
            continue;
        }
        match named(node, index, &types) {
            Ok(entry) => entries.push(entry),
            Err(diagnostic) => diagnostics.push(*diagnostic),
        }
    }
    // The shared refusal of a pattern already stands at the constraint's pointer.
    let mut refused_patterns = BTreeSet::new();
    diagnostics.retain(|diagnostic| {
        diagnostic.code != "agent-ix.rust-backend.UNSUPPORTED_PATTERN"
            || refused_patterns.insert(diagnostic.pointer.clone())
    });
    check_namespace(&entries, |entry| &entry.name, &mut diagnostics);
    check_namespace(&entries, |entry| &entry.module, &mut diagnostics);
    check_state_names(&types, &entries, &mut diagnostics);
    let package = get(ir, "package");
    let package_name = text(package, "identity");
    let package_id = format!("ix://{package_name}");
    let package_files =
        envelope::package_files(package_name, text(package, "version")).map_err(|error| {
            diagnostics.push(*name_error("/ir/package".to_owned(), error));
        });
    let Ok(package_files) = package_files else {
        return Projection {
            files: vec![],
            diagnostics: with_loci(ir, diagnostics),
        };
    };
    let (names, boxed) = graph::layout(&entries, &types);
    let mut context = Context {
        types,
        entries,
        names,
        boxed,
        omitted,
        derives_hash: BTreeSet::new(),
    };
    context.derives_hash = fields::identity_hash(&context);
    let emitted: Vec<_> = context
        .entries
        .iter()
        .filter(|entry| entry.support.is_none())
        .collect();
    let mut files = Vec::new();
    let mut construct_members = false;
    let mut generated = Generated::default();
    let mut checked_mutation = BTreeSet::new();
    for entry in &emitted {
        let mut items = constructs::items(&context.types, entry);
        let mut machine = Vec::new();
        let mut mutation = None;
        match constructs::states(&context, entry) {
            Ok(states) => {
                items.extend(states.items);
                machine = states.methods;
                mutation = states.mutation;
            }
            Err(diagnostic) => diagnostics.push(*diagnostic),
        }
        construct_members |= !items.is_empty();
        if entry.rendering == "record" && !machine.is_empty() {
            generated.transitions(
                ir,
                entry.index,
                &format!("{}::check_transition", entry.name),
            );
        }
        let rendered = match entry.rendering {
            "scalar" | "alias" | "sequence" | "map" | "reference" => {
                scalar::render(&context, entry)
            }
            "record" => {
                if mutation.is_some() {
                    checked_mutation.insert(entry.identity);
                }
                fields::render(
                    &context,
                    entry,
                    &items,
                    &machine,
                    mutation.as_ref(),
                    &mut generated,
                )
            }
            "enum" | "union" | "enumeration" => enumeration(&context, entry),
            "interface" => constructs::interface(&context, entry, &items),
            "namespace" => Ok(constructs::namespace(entry, &items)),
            other => Err(rust_error!(
                "UNSUPPORTED_CONSTRUCT",
                entry.pointer(),
                format!(
                    "the type {} declares the kind {other}, which selects no mapping row",
                    limit_fragment(entry.identity)
                ),
            )),
        };
        match rendered {
            Ok(text) => files.push(Artifact {
                // A raw identifier escapes the module declaration, not its filename.
                path: format!("src/types/{}.rs", entry.module.trim_start_matches("r#")),
                text,
                identity: entry.identity.to_owned(),
            }),
            Err(diagnostic) => diagnostics.push(*diagnostic),
        }
    }
    let shared: Vec<String> = diagnostics
        .iter()
        .filter(|entry| entry.code == "agent-ix.rust-backend.UNREPRESENTABLE_DEFAULT_VALUE")
        .map(|entry| entry.pointer.clone())
        .collect();
    diagnostics.retain(|entry| {
        entry.code != "agent-ix.rust-backend.UNREPRESENTABLE_DEFAULT_VALUE"
            || !shared
                .iter()
                .any(|pointer| pointer.starts_with(&format!("{}/", entry.pointer)))
    });
    if diagnostics.iter().any(|entry| entry.blocking) {
        return Projection {
            files: vec![],
            diagnostics: with_loci(ir, diagnostics),
        };
    }

    let exports: Vec<_> = emitted.iter().map(|entry| entry.export()).collect();
    let metadata: Vec<_> = emitted
        .iter()
        .map(|entry| TypeMetadata {
            export: entry.export(),
            declaration: entry.node,
            constant_name: &entry.constant,
            kind: entry.kind,
            has_fields: entry.rendering == "record",
        })
        .collect();
    let support = match support::render() {
        Ok(support) => support,
        Err(error) => {
            diagnostics.push(*rust_error!(
                "UNSUPPORTED_CONSTRUCT",
                "/ir".to_owned(),
                error
            ));
            return Projection {
                files: vec![],
                diagnostics: with_loci(ir, diagnostics),
            };
        }
    };
    let mut identity = identity::render(ir, &metadata);
    identity.push_str(&constructs::identity_tail(ir, construct_members));
    for (path, text) in package_files.into_iter().chain([
        ("src/types.rs", envelope::modules(&exports)),
        (
            "src/lib.rs",
            envelope::lib(package_name, &exports, &extensions(ir)),
        ),
        ("src/identity.rs", identity),
        ("src/support.rs", support),
    ]) {
        files.push(Artifact {
            path: path.to_owned(),
            text,
            identity: package_id.clone(),
        });
    }
    if include_contracts {
        match contracts::artifact(ir, &context, &emitted) {
            Ok(artifact) => files.extend(artifact),
            Err(failure) => {
                diagnostics.push(*failure);
                return Projection {
                    files: vec![],
                    diagnostics: with_loci(ir, diagnostics),
                };
            }
        }
    }
    files.sort_unstable_by(|left, right| left.path.cmp(&right.path));
    let records: BTreeSet<_> = emitted
        .iter()
        .filter(|entry| entry.rendering == "record")
        .map(|entry| entry.identity)
        .collect();
    let concrete: BTreeSet<_> = emitted
        .iter()
        .filter(|entry| {
            entry.rendering == "record" && get(entry.node, "abstract").as_bool() != Some(true)
        })
        .map(|entry| entry.identity)
        .collect();
    generated
        .admitted
        .extend(crate::enforcement::mutation_pointers(
            ir,
            &concrete,
            &checked_mutation,
        ));
    generated
        .admitted
        .extend(crate::enforcement::subset_pointers(ir, &|identity| {
            records.contains(identity)
        }));
    let mut diagnostics = with_loci(ir, diagnostics);
    diagnostics.extend(crate::json_schema::advisories(ir, "Rust", &generated));
    Projection { files, diagnostics }
}

#[cfg(test)]
mod tests {
    use super::project;
    use crate::{read_ir, ImportedExports};
    use agent_ix_semantic_ir::json::parse;
    use ix_trace_rs::trace;
    use std::path::{Path, PathBuf};

    fn entries(root: &Path) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        for entry in std::fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                paths.extend(entries(&path));
            } else {
                paths.push(path);
            }
        }
        paths
    }

    #[trace("FR-054-AC-18", "FR-142-AC-7")]
    #[test]
    fn construct_declaration_selects_identity_even_for_equal_kind_names() {
        let mut document: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json"
        ))
        .unwrap();
        let alternate = serde_json::json!({ "module": "agent-ix/values", "name": "entity" });
        let declarations = document["constructs"].as_array_mut().unwrap();
        let value_record = declarations
            .iter_mut()
            .find(|declaration| declaration["kind"]["name"] == "value_object")
            .unwrap();
        value_record["kind"] = alternate.clone();
        let types = document["types"].as_array_mut().unwrap();
        let line = types
            .iter_mut()
            .find(|node| node["displayName"] == "OrderLine")
            .unwrap();
        line["kind"] = alternate;

        let bytes = serde_json::to_vec(&document).unwrap();
        let admitted = read_ir(&bytes, ImportedExports::Unknown).unwrap();
        assert!(
            admitted.diagnostics().iter().all(|entry| !entry.blocking),
            "{:?}",
            admitted.diagnostics()
        );
        let generated = project(admitted.document(), &[]);
        assert!(
            generated.diagnostics.iter().all(|entry| !entry.blocking),
            "{:?}",
            generated.diagnostics
        );
        let contents = |path| {
            generated
                .files
                .iter()
                .find(|file| file.path == path)
                .unwrap()
                .text
                .as_str()
        };
        let order = contents("src/types/order.rs");
        assert!(order.contains("pub const IDENTITY_FIELDS"));
        assert!(order.contains("impl Eq for Order {}"));
        assert!(order.contains("impl ::std::hash::Hash for Order"));
        assert!(order.contains("self.id == other.id"));
        let line = contents("src/types/order_line.rs");
        assert!(line.contains("PartialEq"));
        assert!(!line.contains("pub const IDENTITY_FIELDS"));
        assert!(!line.contains("impl ::std::hash::Hash for OrderLine"));
    }

    #[trace("FR-054-AC-9", "FR-054-AC-21", "FR-144-AC-18")]
    #[test]
    fn native_numeric_defaults_render_in_the_declared_wire_representation() {
        let fixture = include_str!("../../../../conformance/bases/minimal-2-0.json");
        let mut bundle: serde_json::Value = serde_json::from_str(fixture).unwrap();
        let types = bundle["ir"]["types"].as_array_mut().unwrap();
        let leaf = types
            .iter_mut()
            .find(|node| node["displayName"] == "Leaf")
            .unwrap();
        let fields = leaf["fields"].as_array_mut().unwrap();
        let mut total = fields[0].clone();
        fields[0]["typeRef"] = "ix://filament/native/Integer".into();
        fields[0]["defaultKind"] = "semantic".into();
        fields[0]["defaultValue"] = "42".into();
        total["identity"] = "ix://agent-ix/conformance/Leaf/total".into();
        total["name"] = "total".into();
        total["typeRef"] = "ix://filament/native/Decimal".into();
        total["decimal"] = serde_json::json!({"precision": 5, "scale": 2});
        total["defaultKind"] = "semantic".into();
        total["defaultValue"] = "1.5".into();
        fields.push(total);
        let bytes = serde_json::to_vec(&bundle["ir"]).unwrap();
        let read = read_ir(&bytes, ImportedExports::Unknown).unwrap();
        assert!(read.diagnostics().is_empty(), "{:?}", read.diagnostics());
        let projected = project(read.document(), &[]);
        assert!(
            projected.diagnostics.is_empty(),
            "{:?}",
            projected.diagnostics
        );
        let file = &projected
            .files
            .iter()
            .find(|file| file.path == "src/types/leaf.rs")
            .unwrap()
            .text;
        assert!(file.contains("fn default_id() -> i64 {\n    42i64"));
        assert!(file.contains(
            "fn default_total() -> crate::support::Decimal {\n    String::from(\"1.5\")"
        ));
        assert!(file.contains("decimal_normalize(&value, 5usize, 2usize)"));
        assert!(file.contains("let total = normalize_decimal_1(total)?;"));
    }

    #[trace(
        "TC-1979",
        "FR-056-AC-5",
        "FR-056-AC-14",
        "FR-060-AC-4",
        "FR-060-AC-10",
        "FR-157-AC-15",
        "TC-2006",
        "FR-156-AC-24"
    )]
    #[test]
    fn admitted_base_documents_render_their_complete_frozen_crates() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for base in ["minimal-2-0", "core-2-0", "package-2-0"] {
            let ir = std::fs::read_to_string(root.join(format!("conformance/bases/{base}.json")))
                .unwrap();
            let ir = parse(&ir).unwrap();
            let ir = ir.get("ir").unwrap();
            let wire = agent_ix_semantic_ir::json::to_document_string(ir);
            let read = read_ir(wire.as_bytes(), ImportedExports::Unknown).unwrap();
            assert!(
                read.diagnostics().is_empty(),
                "{base}: {:?}",
                read.diagnostics()
            );
            let ir = read.document();
            let projection = project(ir, &[]);
            assert_eq!(
                projection.diagnostics.len(),
                usize::from(base != "minimal-2-0"),
                "{base}: {:?}",
                projection.diagnostics
            );
            assert!(projection.diagnostics.iter().all(|entry| !entry.blocking
                && entry.code == "agent-ix.compiler.CONSTRUCT_MEMBER_UNENFORCED"));
            let expected_root = root.join(format!("test/fixtures/rust-serde/goldens/{base}"));
            let mut expected_paths = entries(&expected_root);
            expected_paths.sort_by(|left, right| left.as_os_str().cmp(right.as_os_str()));
            let actual_paths: Vec<_> = projection
                .files
                .iter()
                .map(|file| expected_root.join(&file.path))
                .collect();
            assert_eq!(actual_paths, expected_paths, "{base}");
            for file in &projection.files {
                let expected = std::fs::read_to_string(expected_root.join(&file.path)).unwrap();
                assert!(
                    file.text == expected,
                    "{base}/{} differs at {:?}",
                    file.path,
                    file.text
                        .lines()
                        .zip(expected.lines())
                        .enumerate()
                        .find(|(_, (actual, expected))| actual != expected)
                );
                let identity = if let Some(module) = file
                    .path
                    .strip_prefix("src/types/")
                    .and_then(|name| name.strip_suffix(".rs"))
                {
                    ir.get("types")
                        .and_then(|types| types.as_array())
                        .unwrap()
                        .iter()
                        .find(|node| {
                            let name = node
                                .get("displayName")
                                .and_then(|name| name.as_str())
                                .unwrap();
                            let identity = node
                                .get("identity")
                                .and_then(|identity| identity.as_str())
                                .unwrap();
                            super::names::derive(name, identity, super::NameCase::Snake).unwrap()
                                == module
                        })
                        .unwrap()
                        .get("identity")
                        .and_then(|identity| identity.as_str())
                        .unwrap()
                } else {
                    "ix://agent-ix/conformance"
                };
                assert_eq!(file.identity, identity, "{base}/{}", file.path);
            }
        }
    }

    /// A refusal of a field takes the locus of the shared precedence: the field's
    /// own origin, else the nearest valid ancestor's, else none.
    #[trace(
        "TC-2022",
        "FR-068-AC-33",
        "FR-068-AC-34",
        "FR-068-AC-37",
        "FR-068-AC-38"
    )]
    #[test]
    fn a_refusal_takes_the_locus_of_the_shared_precedence() {
        use agent_ix_semantic_ir::json::to_canonical_string;
        use serde_json::json;

        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json"
        ))
        .unwrap();
        let at = fixture["types"]
            .as_array()
            .unwrap()
            .iter()
            .position(|node| node["displayName"] == "OrderLine")
            .unwrap();
        let own = fixture["types"][at]["fields"][0]["origin"]["source"].clone();
        let ancestor = fixture["types"][at]["origin"]["source"].clone();
        let mut farther = ancestor.clone();
        farther["startLine"] = json!(77);
        let invalid = json!("generated");
        for (name, field, owner, root, expected) in [
            (
                "own",
                Some(own.clone()),
                invalid.clone(),
                None,
                Some(own.clone()),
            ),
            (
                "ancestor, own absent",
                None,
                ancestor.clone(),
                None,
                Some(ancestor.clone()),
            ),
            (
                "ancestor, own invalid",
                Some(invalid.clone()),
                ancestor.clone(),
                None,
                Some(ancestor.clone()),
            ),
            (
                "farther ancestor, nearest invalid",
                None,
                invalid.clone(),
                Some(farther.clone()),
                Some(farther.clone()),
            ),
            ("none", Some(invalid.clone()), invalid.clone(), None, None),
        ] {
            let mut document = fixture.clone();
            document["types"][at]["origin"]["source"] = owner;
            match field {
                Some(source) => document["types"][at]["fields"][0]["origin"]["source"] = source,
                None => {
                    document["types"][at]["fields"][0]
                        .as_object_mut()
                        .unwrap()
                        .remove("origin");
                }
            }
            if let Some(source) = root {
                document["origin"] = json!({ "source": source });
            }
            document["types"][at]["fields"][0]["multiplicity"]["upper"] = json!(0);
            let ir = parse(&document.to_string()).unwrap();
            let projection = project(&ir, &[]);
            let refusal = projection
                .diagnostics
                .iter()
                .find(|entry| entry.code == "agent-ix.rust-backend.UNSUPPORTED_MULTIPLICITY")
                .unwrap_or_else(|| panic!("{name}: {:?}", projection.diagnostics));
            let expected =
                expected.map(|locus| to_canonical_string(&parse(&locus.to_string()).unwrap()));
            let found = refusal.locus.as_ref().map(to_canonical_string);
            assert_eq!(found, expected, "{name}");
        }
    }
}
