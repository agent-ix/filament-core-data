//! The published schema layer.
//!
//! This module decides `conformance/schema/input-bundle.schema.json` and the
//! published v1 schemas it composes — `semantic-ir.schema.json`,
//! `common.schema.json`, `package-manifest.schema.json`,
//! `profile.schema.json`, `mapping.schema.json`
//! and `consumer-policy.schema.json` — by walking the instance rather than by
//! interpreting the schema documents at run time.
//!
//! Two consequences of the published text shape it. First, a violation is
//! reported once, at the deepest failing instance location, with any location
//! that is a strict prefix of another dropped. Second, a schema that
//! discriminates by a member (`origin` by `source`/`generated`, `constraint` by
//! `keyword`, `typeDefinition` by `kind`) is walked by that member, so a
//! `oneOf` cascade cannot report the same defect at several depths.

use ix_trace_rs::implements;

use crate::diag::{child, index, is_relative_wire_path, is_semantic_identity, Located, Severity};
use crate::json::Json;
use crate::vocabulary::{
    Declaration, Member, Presence, Shape, POPULATION_MEANING, VALUE_TYPE_MEANING,
};

/// The code every schema-layer defect carries.
pub const SCHEMA_VIOLATION: &str = "agent-ix.semantic-ir.SCHEMA_VIOLATION";
/// The code a value that is not an input bundle at all carries.
pub const INVALID_DOCUMENT: &str = "agent-ix.semantic-ir.INVALID_DOCUMENT";
/// A schema-layer defect: where it is, and prose about it.
pub struct Finding {
    pointer: String,
    message: String,
}

/// Collects schema-layer defects.
pub struct Findings {
    /// Failures of the published schemas.
    items: Vec<Finding>,
    /// Failures of the rules that raise the same code beyond what JSON Schema
    /// expresses: construct obligations, a counter of 2^53 or more, and the
    /// rational value-type rules. They apply only to a bundle with no schema
    /// failure.
    rules: Vec<Finding>,
    /// Identities of the core aliases whose target chain reaches a clock or a
    /// well-formed quantity type reference: a member typed by one is a
    /// clock or quantity member, as one typed by the reference itself.
    special_aliases: std::collections::HashSet<String>,
}

impl Findings {
    /// Whether an object names a member outside `allowed`, which
    /// `propertyNames` refuses at the object.
    fn has_name_outside(&self, value: &Json, allowed: &[&str]) -> bool {
        value.as_object().is_some_and(|members| {
            members
                .iter()
                .any(|(name, _)| !allowed.contains(&name.as_str()))
        })
    }

    fn new() -> Self {
        Findings {
            items: Vec::new(),
            rules: Vec::new(),
            special_aliases: std::collections::HashSet::new(),
        }
    }

    fn push(&mut self, pointer: &str, message: impl Into<String>) {
        self.items.push(Finding {
            pointer: pointer.to_string(),
            message: message.into(),
        });
    }

    fn rule(&mut self, pointer: &str, message: impl Into<String>) {
        self.rules.push(Finding {
            pointer: pointer.to_string(),
            message: message.into(),
        });
    }

    /// The schema failures, or the rule failures when there are none, with
    /// every location that is a strict prefix of another dropped, so one
    /// violation inside a cascade yields one diagnostic at the deepest failing
    /// node.
    #[implements("FR-036-AC-26", "FR-068-AC-46")]
    fn deepest(mut self) -> Vec<Finding> {
        if self.items.is_empty() {
            self.items = std::mem::take(&mut self.rules);
        }
        // A finding is shadowed when another pointer begins with it followed
        // by `/`. Every such pointer lists the shadowed one among the
        // prefixes that end before one of its own `/`, so collecting those
        // prefixes finds every shadowed pointer without comparing pairs.
        let shadowed: std::collections::HashSet<String> = self
            .items
            .iter()
            .flat_map(|finding| {
                finding
                    .pointer
                    .match_indices('/')
                    .map(|(at, _)| finding.pointer[..at].to_owned())
            })
            .collect();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut kept: Vec<Finding> = Vec::new();
        for finding in self.items {
            if shadowed.contains(&finding.pointer) || !seen.insert(finding.pointer.clone()) {
                continue;
            }
            kept.push(finding);
        }
        kept
    }
}

/// Decides the schema layer over one input bundle.
///
/// Returns the diagnostics the layer produced, ordered by the caller.
pub fn decide(bundle: &Json) -> Vec<Located> {
    if bundle.as_object().is_none() {
        return vec![Located {
            pointer: String::new(),
            code: INVALID_DOCUMENT,
            severity: Severity::Error,
            message: "a conformance input bundle is a JSON object carrying an ir member"
                .to_string(),
            owner: crate::diag::ORACLE_OWNER.to_string(),
            blocking: true,
            locus: None,
        }];
    }
    let mut findings = Findings::new();
    bundle_schema(bundle, &mut findings);
    findings
        .deepest()
        .into_iter()
        .map(|finding| Located {
            code: SCHEMA_VIOLATION,
            severity: Severity::Error,
            message: finding.message,
            owner: crate::diag::owner_for(bundle, &finding.pointer),
            blocking: true,
            locus: crate::diag::locus_for(bundle, &finding.pointer),
            pointer: finding.pointer,
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Primitive shapes from common.schema.json
// ---------------------------------------------------------------------------

fn is_semver(text: &str) -> bool {
    // ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$
    let (without_build, build) = match text.split_once('+') {
        Some((head, tail)) => (head, Some(tail)),
        None => (text, None),
    };
    let (core, pre) = match without_build.split_once('-') {
        Some((head, tail)) => (head, Some(tail)),
        None => (without_build, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3 {
        return false;
    }
    let numeric_ok = parts.iter().all(|part| {
        !part.is_empty()
            && part.chars().all(|c| c.is_ascii_digit())
            && (part.len() == 1 || !part.starts_with('0'))
    });
    let tail_ok = |tail: Option<&str>| match tail {
        None => true,
        Some(tail) => {
            !tail.is_empty()
                && tail
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        }
    };
    numeric_ok && tail_ok(pre) && tail_ok(build)
}

/// Source and package revisions retain either SemVer or a canonical integer string.
fn is_package_revision(text: &str) -> bool {
    is_semver(text)
        || (!text.is_empty()
            && text.chars().all(|c| c.is_ascii_digit())
            && (text.len() == 1 || !text.starts_with('0')))
}

#[implements("FR-021-AC-8")]
fn is_package_identity(text: &str) -> bool {
    let (owner, name) = match text.split_once('/') {
        Some(parts) => parts,
        None => return false,
    };
    let segment_ok = |segment: &str| {
        matches!(segment.chars().next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
            && segment.chars().all(|c| {
                c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-')
            })
    };
    segment_ok(owner) && name.split('/').all(segment_ok)
}

/// `^[a-z0-9][a-z0-9.-]*:[A-Za-z0-9][A-Za-z0-9._-]*$` — the namespaced-name
/// shape `roles`, `format` operands, and clause `language` share.
fn is_namespaced_name(text: &str) -> bool {
    let (namespace, name) = match text.split_once(':') {
        Some(parts) => parts,
        None => return false,
    };
    let namespace_ok = matches!(namespace.chars().next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && namespace
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-'));
    let name_ok = matches!(name.chars().next(), Some(c) if c.is_ascii_alphanumeric())
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    namespace_ok && name_ok
}

/// Implements: FR-028-AC-5, FR-028-AC-6
fn is_clause_language(text: &str) -> bool {
    matches!(text, "filament" | "ocl" | "sysml" | "fretish") || is_namespaced_name(text)
}

fn is_unit(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| ('!'..='~').contains(&c))
}

/// RFC 3339 section 5.6 `date-time`: a valid calendar date and time, a numeric
/// offset or `Z`, and a leap second only at 23:59:60 UTC.
#[implements("FR-068-AC-51")]
fn is_date_time(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits = |from: usize, count: usize| -> Option<u32> {
        let part = bytes.get(from..from + count)?;
        part.iter().all(u8::is_ascii_digit).then(|| {
            part.iter()
                .fold(0, |sum, digit| sum * 10 + u32::from(digit - b'0'))
        })
    };
    let separator =
        |at: usize, expected: &[u8]| bytes.get(at).is_some_and(|byte| expected.contains(byte));
    let (Some(year), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = (
        digits(0, 4),
        digits(5, 2),
        digits(8, 2),
        digits(11, 2),
        digits(14, 2),
        digits(17, 2),
    ) else {
        return false;
    };
    if !(separator(4, b"-")
        && separator(7, b"-")
        && separator(10, b"Tt")
        && separator(13, b":")
        && separator(16, b":"))
    {
        return false;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=12).contains(&month) || day < 1 || day > days[month as usize - 1] {
        return false;
    }
    if hour > 23 || minute > 59 || second > 60 {
        return false;
    }
    let mut rest = 19;
    if separator(rest, b".") {
        let fraction = bytes[rest + 1..]
            .iter()
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if fraction == 0 {
            return false;
        }
        rest += 1 + fraction;
    }
    let offset_minutes: i64 = match bytes.get(rest) {
        Some(b'Z' | b'z') if rest + 1 == bytes.len() => 0,
        Some(sign @ (b'+' | b'-')) if rest + 6 == bytes.len() && separator(rest + 3, b":") => {
            let (Some(offset_hour), Some(offset_minute)) =
                (digits(rest + 1, 2), digits(rest + 4, 2))
            else {
                return false;
            };
            if offset_hour > 23 || offset_minute > 59 {
                return false;
            }
            let minutes = i64::from(offset_hour * 60 + offset_minute);
            if *sign == b'-' {
                -minutes
            } else {
                minutes
            }
        }
        _ => return false,
    };
    if second == 60 {
        let utc = (i64::from(hour * 60 + minute) - offset_minutes).rem_euclid(1440);
        return utc == 23 * 60 + 59;
    }
    true
}

const SCALARS: &[&str] = &[
    "boolean", "integer", "decimal", "float32", "float64", "string", "bytes", "date", "datetime",
    "duration", "uuid", "any", "rational",
];
/// The inclusive upper bound for an FR-144 JSON integer counter in Semantic IR.
pub const MAX_SAFE_INTEGER: i64 = 9_007_199_254_740_991;
/// The core kinds: every `typeDefinition.kind` that is a string. Every other
/// kind is a construct kind, `{module, name}`, that the document's
/// `constructs` table declares.
const CORE_KINDS: &[&str] = &[
    "scalar",
    "record",
    "enum",
    "union",
    "alias",
    "sequence",
    "map",
    "reference",
    "option",
];
const STEP_KINDS: &[&str] = &["command", "event", "decision", "compensation", "wait"];
const UNKNOWN_POLICIES: &[&str] = &["preserve", "reject", "surface"];
const CATEGORIES: &[&str] = &[
    "structural",
    "behavioral",
    "dataflow",
    "dependency",
    "realization",
    "governance",
    "traceability",
];
const DEFAULT_KINDS: &[&str] = &["none", "semantic", "representation", "migration"];
const PRESENCES: &[&str] = &["required", "optional"];
/// The text profiles a text field or text value type may carry: the
/// normalization and comparison domains of the text value contract.
const TEXT_PROFILES: &[&str] = &[
    "unicode-scalars",
    "nfc",
    "nfd",
    "nfkc",
    "nfkd",
    "binary-utf8",
];
const TARGETS: &[&str] = &[
    "json-schema",
    "rust",
    "typescript",
    "python-pydantic-v2",
    "python-dataclass",
    "java",
    "csharp",
    "c99",
];
const REPRESENTATION_FORMATS: &[&str] = &[
    "markdown",
    "json",
    "postgresql",
    "protobuf",
    "avro",
    "arrow",
    "parquet",
    "csv",
    "tsv",
];
const RESULT_STATES: &[&str] = &[
    "success",
    "invalid",
    "unsupported",
    "unavailable",
    "partial",
    "lossy",
];
const PRESERVATIONS: &[&str] = &[
    "byte-lossless",
    "structure-lossless",
    "semantic-lossless",
    "declared-lossy",
    "one-way",
];

// ---------------------------------------------------------------------------
// Generic helpers
// ---------------------------------------------------------------------------

fn require_members(value: &Json, pointer: &str, names: &[&str], f: &mut Findings) -> bool {
    let mut complete = true;
    for name in names {
        if !value.has(name) {
            f.push(pointer, format!("a required member {name} is absent"));
            complete = false;
        }
    }
    complete
}

fn forbid_extra(value: &Json, pointer: &str, allowed: &[&str], f: &mut Findings) {
    if let Some(members) = value.as_object() {
        for (name, _) in members {
            if !allowed.contains(&name.as_str()) {
                f.push(
                    pointer,
                    format!("the member {name} is not one this schema admits"),
                );
            }
        }
    }
}

fn expect_object(value: &Json, pointer: &str, what: &str, f: &mut Findings) -> bool {
    if value.as_object().is_some() {
        true
    } else {
        f.push(pointer, format!("{what} is an object"));
        false
    }
}

fn expect_array(value: &Json, pointer: &str, what: &str, f: &mut Findings) -> bool {
    if value.as_array().is_some() {
        true
    } else {
        f.push(pointer, format!("{what} is an array"));
        false
    }
}

fn expect_enum(
    value: Option<&Json>,
    pointer: &str,
    allowed: &[&str],
    what: &str,
    f: &mut Findings,
) {
    let value = match value {
        Some(value) => value,
        None => return,
    };
    match value.as_str() {
        Some(text) if allowed.contains(&text) => {}
        Some(text) => f.push(
            pointer,
            format!("{what} is a closed enumeration and {text} is not a member"),
        ),
        None => f.push(pointer, format!("{what} is a string from a closed set")),
    }
}

fn expect_string(
    value: Option<&Json>,
    pointer: &str,
    min_len: usize,
    what: &str,
    f: &mut Findings,
) {
    let value = match value {
        Some(value) => value,
        None => return,
    };
    match value.as_str() {
        Some(text) if text.len() >= min_len => {}
        _ => f.push(pointer, format!("{what} is a non-empty string")),
    }
}

fn expect_bool(value: Option<&Json>, pointer: &str, what: &str, f: &mut Findings) {
    if let Some(value) = value {
        if value.as_bool().is_none() {
            f.push(pointer, format!("{what} is a boolean"));
        }
    }
}

fn expect_shape(
    value: Option<&Json>,
    pointer: &str,
    ok: fn(&str) -> bool,
    what: &str,
    f: &mut Findings,
) {
    let value = match value {
        Some(value) => value,
        None => return,
    };
    match value.as_str() {
        Some(text) if ok(text) => {}
        _ => f.push(pointer, what.to_string()),
    }
}

fn expect_integer(value: Option<&Json>, pointer: &str, min: i64, what: &str, f: &mut Findings) {
    let value = match value {
        Some(value) => value,
        None => return,
    };
    match value.as_i64() {
        Some(number) if number >= min => {}
        Some(_) => f.push(pointer, what.to_string()),
        None => match value.as_f64() {
            // An integer beyond the safe range satisfies the published schema;
            // only the counter rule refuses it.
            Some(number)
                if number.is_finite()
                    && number.fract() == 0.0
                    && number > MAX_SAFE_INTEGER as f64 =>
            {
                f.rule(pointer, what.to_string());
            }
            _ => f.push(pointer, what.to_string()),
        },
    }
}

#[implements("FR-144-AC-5")]
fn decimal_policy_schema(policy: &Json, at: &str, f: &mut Findings) {
    if !expect_object(policy, at, "a decimal policy", f) {
        return;
    }
    require_members(policy, at, &["precision", "scale"], f);
    forbid_extra(policy, at, &["precision", "scale"], f);
    let precision_at = child(at, "precision");
    let scale_at = child(at, "scale");
    expect_integer(
        policy.get("precision"),
        &precision_at,
        1,
        "a decimal precision is a safe integer from 1 through 38",
        f,
    );
    expect_integer(
        policy.get("scale"),
        &scale_at,
        0,
        "a decimal scale is a safe non-negative integer",
        f,
    );
    // An absent precision satisfies every `if` that tests it, so every `then`
    // applies and the scale is at most 1; the absent member itself is the
    // `required` failure at the policy, which the deeper scale hides.
    if !policy.has("precision") {
        if let Some(scale) = policy.get("scale").and_then(Json::as_i64) {
            if scale > 1 {
                f.push(
                    &scale_at,
                    "a decimal scale is at most 1 beside an absent precision",
                );
            }
        }
    }
    if let Some(precision) = policy.get("precision").and_then(Json::as_i64) {
        let in_range = (1..=38).contains(&precision);
        if !in_range {
            f.push(&precision_at, "a decimal precision is between 1 and 38");
        }
        if let Some(scale) = policy.get("scale").and_then(Json::as_i64) {
            if !(0..=38).contains(&scale) || (in_range && scale > precision) {
                f.push(
                    &scale_at,
                    "a decimal scale is between zero and the precision",
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// input-bundle.schema.json
// ---------------------------------------------------------------------------

const BUNDLE_MEMBERS: &[&str] = &[
    "ir",
    "manifest",
    "packageGraph",
    "profile",
    "mappings",
    "consumerPolicy",
];

fn bundle_schema(bundle: &Json, f: &mut Findings) {
    require_members(bundle, "", &["ir"], f);
    forbid_extra(bundle, "", BUNDLE_MEMBERS, f);
    if let Some(ir) = bundle.get("ir") {
        semantic_ir(ir, "/ir", f);
    }
    if let Some(manifest) = bundle.get("manifest") {
        package_manifest(manifest, "/manifest", f);
    }
    if let Some(graph) = bundle.get("packageGraph") {
        package_graph(graph, "/packageGraph", f);
    }
    if let Some(profile) = bundle.get("profile") {
        profile_schema(profile, "/profile", f);
    }
    if let Some(mappings) = bundle.get("mappings") {
        if expect_array(mappings, "/mappings", "mappings", f) {
            for (at, mapping) in mappings.as_array().unwrap_or(&[]).iter().enumerate() {
                mapping_schema(mapping, &index("/mappings", at), f);
            }
        }
    }
    if let Some(policy) = bundle.get("consumerPolicy") {
        consumer_policy(policy, "/consumerPolicy", f);
    }
}

// ---------------------------------------------------------------------------
// semantic-ir.schema.json
// ---------------------------------------------------------------------------

const IR_MEMBERS: &[&str] = &[
    "contractVersion",
    "canonicalization",
    "source",
    "package",
    "types",
    "occurrences",
    "extensions",
];
const IR_OPTIONAL_MEMBERS: &[&str] = &[
    "contractVersion",
    "canonicalization",
    "source",
    "package",
    "types",
    "occurrences",
    "extensions",
    "constructs",
    "populations",
    "dimensions",
    "units",
];
const NORMALIZED_CANONICALIZATION_MEMBERS: &[&str] = &["algorithm"];
/// The members of one `constructs` entry.
const CONSTRUCT_ENTRY_MEMBERS: &[&str] = &["kind", "moduleVersion", "construct"];
/// The `direction` vocabulary of a port.
const DIRECTIONS: &[&str] = &["in", "out", "inout"];
/// The `flowDirection` vocabulary of a connection.
const FLOW_DIRECTIONS: &[&str] = &["source-to-target", "target-to-source", "bidirectional"];
/// The members of a connection end.
const CONNECTION_END_MEMBERS: &[&str] = &["type", "multiplicity"];
/// The members of a construct kind.
const CONSTRUCT_KIND_MEMBERS: &[&str] = &["module", "name"];

/// One `constructs` entry as the type definitions consult it.
struct ConstructEntry<'a> {
    module: &'a str,
    name: &'a str,
    /// The declaration, when the entry's `construct` reads as one.
    declaration: Option<Declaration>,
    used: bool,
}

/// The document's `constructs` table, keyed by kind.
struct ConstructTable<'a> {
    entries: Vec<ConstructEntry<'a>>,
}

impl<'a> ConstructTable<'a> {
    fn position(&self, module: &str, name: &str) -> Option<usize> {
        self.entries
            .iter()
            .position(|entry| entry.module == module && entry.name == name)
    }
}

/// `{module, name}`: the shape of a construct kind. Returns the pair when it
/// has that shape.
fn construct_kind<'a>(kind: &'a Json, at: &str, f: &mut Findings) -> Option<(&'a str, &'a str)> {
    if !expect_object(kind, at, "a construct kind", f) {
        return None;
    }
    require_members(kind, at, CONSTRUCT_KIND_MEMBERS, f);
    forbid_extra(kind, at, CONSTRUCT_KIND_MEMBERS, f);
    expect_shape(
        kind.get("module"),
        &child(at, "module"),
        is_package_identity,
        "a construct kind's module is a package identity <owner>/<name/path>",
        f,
    );
    expect_shape(
        kind.get("name"),
        &child(at, "name"),
        is_construct_name,
        "a construct kind's name is lower-case snake case",
        f,
    );
    let module = kind.get("module").and_then(Json::as_str)?;
    let name = kind.get("name").and_then(Json::as_str)?;
    (is_package_identity(module) && is_construct_name(name)).then_some((module, name))
}

/// `^[a-z][a-z0-9_]*$`: the name of a construct kind.
pub fn is_construct_name(text: &str) -> bool {
    matches!(text.chars().next(), Some(c) if c.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// The members a construct declaration may list under `members`.
const DECLARATION_MEMBER_NAMES: &[&str] = &[
    "fields",
    "variants",
    "relationships",
    "operations",
    "clauses",
    "supertypes",
    "abstract",
    "identityFields",
    "owner",
    "members",
    "occurrenceField",
    "states",
    "transitions",
    "steps",
    "persists",
    "vocabulary",
    "direction",
    "interfaceType",
    "multiplicity",
    "declaredType",
    "flowDirection",
    "sourceEnd",
    "targetEnd",
    "sourceElement",
    "targetElement",
    "featureOrder",
    "target",
    "positions",
];

/// The members a construct declaration may list under `references`.
const DECLARATION_REFERENCE_NAMES: &[&str] = &[
    "owner",
    "members",
    "transitions",
    "steps",
    "persists",
    "interfaceType",
    "declaredType",
    "sourceEnd",
    "targetEnd",
    "sourceElement",
    "targetElement",
    "target",
];

const DECLARATION_RULES: &[&str] = &[
    "identity_field_required",
    "identity_field_forbidden",
    "min_clauses",
    "occurrence_field_required",
    "no_fields",
    "no_operations",
    "min_operations",
    "single_owner",
    "exclusive_membership",
    "members_not_namespace",
];

/// `semantic-ir.schema.json#/$defs/constructDeclaration`: its members and the
/// conditionals that bind `members.target` and `members.positions` to the
/// declared shape and meaning.
fn construct_declaration_schema(construct: &Json, at: &str, f: &mut Findings) {
    if !expect_object(construct, at, "a construct declaration", f) {
        return;
    }
    const MEMBERS: &[&str] = &[
        "identity",
        "shape",
        "members",
        "references",
        "rules",
        "meaning",
        "immutable",
    ];
    require_members(
        construct,
        at,
        &["identity", "shape", "members", "meaning"],
        f,
    );
    forbid_extra(construct, at, MEMBERS, f);
    expect_enum(
        construct.get("identity"),
        &child(at, "identity"),
        &["identified", "value", "none"],
        "a declaration identity",
        f,
    );
    let shapes = &[
        "record",
        "enumeration",
        "interface",
        "state_machine",
        "sequence",
        "namespace",
        "alias",
        "tuple",
    ];
    expect_enum(
        construct.get("shape"),
        &child(at, "shape"),
        shapes,
        "a declaration shape",
        f,
    );
    expect_string(
        construct.get("meaning"),
        &child(at, "meaning"),
        1,
        "a meaning",
        f,
    );
    expect_bool(
        construct.get("immutable"),
        &child(at, "immutable"),
        "immutable",
        f,
    );
    let members_at = child(at, "members");
    if let Some(members) = construct.get("members") {
        if expect_object(members, &members_at, "declaration members", f) {
            if f.has_name_outside(members, DECLARATION_MEMBER_NAMES) {
                f.push(&members_at, "declaration members name core members only");
            }
            for (name, presence) in members.as_object().unwrap_or(&[]) {
                expect_enum(
                    Some(presence),
                    &child(&members_at, name),
                    &["required", "optional", "forbidden"],
                    "a member presence",
                    f,
                );
            }
        }
    }
    let references_at = child(at, "references");
    if let Some(references) = construct.get("references") {
        if expect_object(references, &references_at, "declaration references", f) {
            if f.has_name_outside(references, DECLARATION_REFERENCE_NAMES) {
                f.push(
                    &references_at,
                    "declaration references name core members only",
                );
            }
            for (name, roles) in references.as_object().unwrap_or(&[]) {
                let roles_at = child(&references_at, name);
                if !expect_array(roles, &roles_at, "a reference's roles", f) {
                    continue;
                }
                let items = roles.as_array().unwrap_or(&[]);
                if items.is_empty() {
                    f.push(&roles_at, "a reference admits at least one role");
                }
                for (position, role) in items.iter().enumerate() {
                    expect_shape(
                        Some(role),
                        &index(&roles_at, position),
                        is_namespaced_name,
                        "a role is <ns>:<name>",
                        f,
                    );
                }
                if has_duplicate_strings(items) {
                    f.push(&roles_at, "roles are unique");
                }
            }
        }
    }
    if let Some(rules) = construct.get("rules") {
        let rules_at = child(at, "rules");
        if expect_array(rules, &rules_at, "rules", f) {
            let items = rules.as_array().unwrap_or(&[]);
            for (position, rule) in items.iter().enumerate() {
                expect_enum(
                    Some(rule),
                    &index(&rules_at, position),
                    DECLARATION_RULES,
                    "a declaration rule",
                    f,
                );
            }
            if has_duplicate_strings(items) {
                f.push(&rules_at, "rules are unique");
            }
        }
    }
    // The conditionals on the declared shape and meaning.
    let shape = construct.get("shape");
    let is_shape = |name: &str| shape.and_then(Json::as_str) == Some(name);
    let meaning_is_value_type =
        construct.get("meaning").and_then(Json::as_str) == Some(VALUE_TYPE_MEANING);
    let target = construct.get("members").and_then(|m| m.get("target"));
    let positions = construct.get("members").and_then(|m| m.get("positions"));
    let members_object = construct
        .get("members")
        .is_some_and(|members| members.as_object().is_some());
    let target_is = |allowed: &[&str]| {
        target.is_none_or(|presence| {
            presence
                .as_str()
                .is_some_and(|text| allowed.contains(&text))
        })
    };
    if shape.is_some() && is_shape("alias") {
        if members_object && target.is_none() {
            f.push(&members_at, "an alias declares its target");
        } else if !target_is(&["required"]) {
            f.push(
                &child(&members_at, "target"),
                "an alias requires its target",
            );
        }
    }
    if shape.is_some() && !is_shape("alias") {
        let allowed: &[&str] = if meaning_is_value_type && construct.has("meaning") {
            &["optional", "forbidden"]
        } else {
            &["forbidden"]
        };
        if !target_is(allowed) {
            f.push(
                &child(&members_at, "target"),
                "only an alias or a value type admits a target",
            );
        }
    }
    if shape.is_some() && is_shape("tuple") {
        if members_object && positions.is_none() {
            f.push(&members_at, "a tuple declares its positions");
        } else if positions.is_some_and(|presence| presence.as_str() != Some("required")) {
            f.push(
                &child(&members_at, "positions"),
                "a tuple requires its positions",
            );
        }
    }
    if shape.is_some()
        && !is_shape("tuple")
        && positions.is_some_and(|presence| presence.as_str() != Some("forbidden"))
    {
        f.push(
            &child(&members_at, "positions"),
            "only a tuple admits positions",
        );
    }
}

/// Walks the `constructs` table: each entry's shape and declaration, and one
/// entry per kind.
fn constructs_schema<'a>(constructs: &'a Json, at: &str, f: &mut Findings) -> ConstructTable<'a> {
    let mut table = ConstructTable {
        entries: Vec::new(),
    };
    if !expect_array(constructs, at, "constructs", f) {
        return table;
    }
    for (position, entry) in constructs.as_array().unwrap_or(&[]).iter().enumerate() {
        let entry_at = index(at, position);
        if !expect_object(entry, &entry_at, "a constructs entry", f) {
            continue;
        }
        require_members(entry, &entry_at, CONSTRUCT_ENTRY_MEMBERS, f);
        forbid_extra(entry, &entry_at, CONSTRUCT_ENTRY_MEMBERS, f);
        expect_shape(
            entry.get("moduleVersion"),
            &child(&entry_at, "moduleVersion"),
            is_semver,
            "a module version is a semantic version",
            f,
        );
        let construct_at = child(&entry_at, "construct");
        if let Some(construct) = entry.get("construct") {
            construct_declaration_schema(construct, &construct_at, f);
        }
        let declaration = entry.get("construct").and_then(|construct| {
            Declaration::read(construct)
                .map_err(|refused| {
                    f.rule(
                        &format!("{construct_at}{}", refused.pointer),
                        refused.message,
                    );
                })
                .ok()
        });
        let kind_at = child(&entry_at, "kind");
        let Some((module, name)) = entry
            .get("kind")
            .and_then(|kind| construct_kind(kind, &kind_at, f))
        else {
            continue;
        };
        if table.position(module, name).is_some() {
            f.rule(
                &kind_at,
                format!("constructs declares the kind {module}/{name} once"),
            );
            continue;
        }
        table.entries.push(ConstructEntry {
            module,
            name,
            declaration,
            used: false,
        });
    }
    table
}

fn identity_list(value: Option<&Json>, at: &str, what: &str, f: &mut Findings) {
    if let Some(items) = identity_entries(value, at, what, f) {
        if has_duplicate_strings(items) {
            f.push(at, format!("{what} entries are unique"));
        }
    }
}

/// An array of identities, with no uniqueness check; its entries when it is one.
fn identity_entries<'a>(
    value: Option<&'a Json>,
    at: &str,
    what: &str,
    f: &mut Findings,
) -> Option<&'a [Json]> {
    let value = value?;
    if !expect_array(value, at, what, f) {
        return None;
    }
    let items = value.as_array().unwrap_or(&[]);
    for (position, item) in items.iter().enumerate() {
        expect_shape(
            Some(item),
            &index(at, position),
            is_semantic_identity,
            "an identity is ix://<owner>/<name>",
            f,
        );
    }
    Some(items)
}

fn dimension_unit_schema(ir: &Json, at: &str, f: &mut Findings) {
    for (name, is_dimension) in [("dimensions", true), ("units", false)] {
        let Some(value) = ir.get(name) else { continue };
        let list_at = child(at, name);
        if !expect_array(value, &list_at, name, f) {
            continue;
        }
        for (position, node) in value.as_array().unwrap_or(&[]).iter().enumerate() {
            let node_at = index(&list_at, position);
            if !expect_object(node, &node_at, name, f) {
                continue;
            }
            let required: &[&str] = if is_dimension {
                &["identity", "name", "base", "terms", "origin"]
            } else {
                &["identity", "name", "dimension", "scale", "offset", "origin"]
            };
            require_members(node, &node_at, required, f);
            let mut allowed = required.to_vec();
            if !is_dimension {
                allowed.push("target");
            }
            forbid_extra(node, &node_at, &allowed, f);
            for member in ["identity", "dimension", "target"] {
                if node.has(member) {
                    expect_shape(
                        node.get(member),
                        &child(&node_at, member),
                        is_semantic_identity,
                        "a semantic identity",
                        f,
                    );
                }
            }
            expect_shape(
                node.get("name"),
                &child(&node_at, "name"),
                |name| {
                    let mut bytes = name.bytes();
                    bytes
                        .next()
                        .is_some_and(|first| first.is_ascii_alphabetic())
                        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
                },
                "a dimension or unit name",
                f,
            );
            if let Some(origin) = node.get("origin") {
                origin_schema(origin, &child(&node_at, "origin"), f);
            }
            if is_dimension {
                expect_bool(node.get("base"), &child(&node_at, "base"), "base", f);
                if let Some(terms) = node.get("terms") {
                    let terms_at = child(&node_at, "terms");
                    if expect_array(terms, &terms_at, "terms", f) {
                        for (offset, term) in terms.as_array().unwrap_or(&[]).iter().enumerate() {
                            let term_at = index(&terms_at, offset);
                            if !expect_object(term, &term_at, "a dimension term", f) {
                                continue;
                            }
                            require_members(term, &term_at, &["dimension", "exponent"], f);
                            forbid_extra(term, &term_at, &["dimension", "exponent"], f);
                            expect_shape(
                                term.get("dimension"),
                                &child(&term_at, "dimension"),
                                is_semantic_identity,
                                "a dimension identity",
                                f,
                            );
                            expect_string(
                                term.get("exponent"),
                                &child(&term_at, "exponent"),
                                0,
                                "an exponent string",
                                f,
                            );
                        }
                    }
                }
            } else {
                for member in ["scale", "offset"] {
                    expect_string(
                        node.get(member),
                        &child(&node_at, member),
                        0,
                        "a rational string",
                        f,
                    );
                }
            }
        }
    }
}

fn semantic_ir(ir: &Json, at: &str, f: &mut Findings) {
    if !expect_object(ir, at, "a semantic IR document", f) {
        return;
    }
    require_members(ir, at, IR_MEMBERS, f);
    forbid_extra(ir, at, IR_OPTIONAL_MEMBERS, f);
    // fcd#179: contract 2.0.0 is the only one; the 1.0.0/1.1.0 discriminator
    // this document's shape once turned on is gone.
    expect_enum(
        ir.get("contractVersion"),
        &child(at, "contractVersion"),
        &["2.0.0"],
        "contractVersion",
        f,
    );

    if let Some(canonicalization) = ir.get("canonicalization") {
        let canonicalization_at = child(at, "canonicalization");
        if expect_object(
            canonicalization,
            &canonicalization_at,
            "a normalized canonicalization descriptor",
            f,
        ) {
            require_members(
                canonicalization,
                &canonicalization_at,
                NORMALIZED_CANONICALIZATION_MEMBERS,
                f,
            );
            forbid_extra(
                canonicalization,
                &canonicalization_at,
                NORMALIZED_CANONICALIZATION_MEMBERS,
                f,
            );
            expect_enum(
                canonicalization.get("algorithm"),
                &child(&canonicalization_at, "algorithm"),
                &["rfc8785-v1"],
                "the normalized canonicalization algorithm",
                f,
            );
        }
    }

    if let Some(source) = ir.get("source") {
        ir_source(source, &child(at, "source"), f);
    }
    if let Some(package) = ir.get("package") {
        ir_package(package, &child(at, "package"), f);
    }
    if !ir.has("constructs") {
        f.push(at, "a required member constructs is absent");
    }
    let constructs_at = child(at, "constructs");
    let mut table = match ir.get("constructs") {
        Some(constructs) => constructs_schema(constructs, &constructs_at, f),
        None => ConstructTable {
            entries: Vec::new(),
        },
    };
    if let Some(types) = ir.get("types") {
        let types_at = child(at, "types");
        if expect_array(types, &types_at, "types", f) {
            let items = types.as_array().unwrap_or(&[]);
            f.special_aliases = special_alias_identities(items, ir);
            if items.is_empty() {
                f.push(&types_at, "a document declares at least one type");
            }
            for (position, definition) in items.iter().enumerate() {
                type_definition(definition, &index(&types_at, position), &mut table, f);
            }
        }
    }
    dimension_unit_schema(ir, at, f);
    if let Some(populations) = ir.get("populations") {
        let populations_at = child(at, "populations");
        if expect_array(populations, &populations_at, "populations", f) {
            for (position, population) in populations.as_array().unwrap_or(&[]).iter().enumerate() {
                population_schema(population, &index(&populations_at, position), &mut table, f);
            }
        }
    }
    // TC-235 K2 retains its population declaration without an instance.
    {
        let entries = ir.get("constructs").and_then(Json::as_array).unwrap_or(&[]);
        for (position, entry) in entries.iter().enumerate() {
            let Some((module, name)) = entry.get("kind").and_then(|kind| {
                Some((
                    kind.get("module").and_then(Json::as_str)?,
                    kind.get("name").and_then(Json::as_str)?,
                ))
            }) else {
                continue;
            };
            if table
                .position(module, name)
                .is_some_and(|found| !table.entries[found].used)
                && entry
                    .get("construct")
                    .and_then(|declaration| declaration.get("meaning"))
                    .and_then(Json::as_str)
                    != Some(POPULATION_MEANING)
            {
                f.rule(
                    &child(&index(&constructs_at, position), "kind"),
                    format!("constructs declares {module}/{name}, and no type definition or population is of that kind"),
                );
            }
        }
    }
    if let Some(occurrences) = ir.get("occurrences") {
        let occurrences_at = child(at, "occurrences");
        if expect_array(occurrences, &occurrences_at, "occurrences", f) {
            for (position, occurrence) in occurrences.as_array().unwrap_or(&[]).iter().enumerate() {
                occurrence_schema(occurrence, &index(&occurrences_at, position), f);
            }
        }
    }
    if let Some(extensions) = ir.get("extensions") {
        extension_array(extensions, &child(at, "extensions"), f);
    }
}

const POPULATION_MEMBERS: &[&str] = &[
    "identity",
    "displayName",
    "kind",
    "members",
    "extent",
    "origin",
];
/// Optional population members: `symmetric` marks a symmetric population
/// (FSpec FR-381); absent means false.
const POPULATION_OPTIONAL_MEMBERS: &[&str] = &["symmetric"];
/// A population's `extent`: one value for the whole population (FSpec
/// FR-153/AD-006), never a per-member multiplicity.
const POPULATION_EXTENTS: &[&str] = &["closed", "open"];

fn population_schema(
    population: &Json,
    at: &str,
    table: &mut ConstructTable<'_>,
    f: &mut Findings,
) {
    if !expect_object(population, at, "a population", f) {
        return;
    }
    require_members(population, at, POPULATION_MEMBERS, f);
    let allowed: Vec<&str> = POPULATION_MEMBERS
        .iter()
        .chain(POPULATION_OPTIONAL_MEMBERS)
        .copied()
        .collect();
    forbid_extra(population, at, &allowed, f);
    expect_bool(
        population.get("symmetric"),
        &child(at, "symmetric"),
        "symmetric",
        f,
    );
    expect_shape(
        population.get("identity"),
        &child(at, "identity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_string(
        population.get("displayName"),
        &child(at, "displayName"),
        1,
        "a display name",
        f,
    );
    let kind_at = child(at, "kind");
    // Every population kind resolves against the document's constructs table.
    if let Some((module, name)) = population
        .get("kind")
        .and_then(|kind| construct_kind(kind, &kind_at, f))
    {
        match table.position(module, name) {
            Some(found) => table.entries[found].used = true,
            None => f.rule(
                &kind_at,
                format!("the kind {module}/{name} names no constructs entry"),
            ),
        }
    }
    identity_list(
        population.get("members"),
        &child(at, "members"),
        "members",
        f,
    );
    expect_enum(
        population.get("extent"),
        &child(at, "extent"),
        POPULATION_EXTENTS,
        "extent",
        f,
    );
    if let Some(origin) = population.get("origin") {
        origin_schema(origin, &child(at, "origin"), f);
    }
}

const SOURCE_MEMBERS: &[&str] = &["identity", "version", "dialect"];

fn ir_source(source: &Json, at: &str, f: &mut Findings) {
    if !expect_object(source, at, "the source envelope", f) {
        return;
    }
    require_members(source, at, SOURCE_MEMBERS, f);
    forbid_extra(source, at, SOURCE_MEMBERS, f);
    expect_shape(
        source.get("identity"),
        &child(at, "identity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_shape(
        source.get("version"),
        &child(at, "version"),
        is_package_revision,
        "a revision is SemVer or a canonical non-negative integer string",
        f,
    );
    if let Some(dialect) = source.get("dialect") {
        let dialect_at = child(at, "dialect");
        let text = dialect.as_str().unwrap_or("");
        // fcd#179: contract 2.0.0 is the only one; every document declares a
        // frontend dialect, and the 1.0.0 JSON Schema draft URI dialect that
        // 1.0.0 documents declared no longer has a contract to belong to.
        if !matches!(text, "typespec" | "spec-bundle") {
            f.push(&dialect_at, "a document declares a frontend dialect");
        }
    }
}

const PACKAGE_MEMBERS: &[&str] = &["identity", "version", "mappingVersions", "profileVersions"];

fn ir_package(package: &Json, at: &str, f: &mut Findings) {
    if !expect_object(package, at, "the package envelope", f) {
        return;
    }
    require_members(package, at, PACKAGE_MEMBERS, f);
    forbid_extra(package, at, PACKAGE_MEMBERS, f);
    expect_shape(
        package.get("identity"),
        &child(at, "identity"),
        is_package_identity,
        "a package identity is <owner>/<name/path>",
        f,
    );
    expect_shape(
        package.get("version"),
        &child(at, "version"),
        is_package_revision,
        "a revision is SemVer or a canonical non-negative integer string",
        f,
    );
    for name in ["mappingVersions", "profileVersions"] {
        if let Some(versions) = package.get(name) {
            let versions_at = child(at, name);
            if expect_array(versions, &versions_at, name, f) {
                for (position, version) in versions.as_array().unwrap_or(&[]).iter().enumerate() {
                    expect_shape(
                        Some(version),
                        &index(&versions_at, position),
                        is_semver,
                        "a version is SemVer",
                        f,
                    );
                }
            }
        }
    }
}

const TYPE_MEMBERS: &[&str] = &[
    "identity",
    "displayName",
    "kind",
    "roles",
    "origin",
    "constraints",
    "extensions",
    "unknownPolicy",
    "scalar",
    "unit",
    "decimal",
    "fields",
    "variants",
    "representation",
    "target",
    "items",
    "values",
    "relationships",
    "operations",
    "clauses",
    "supertypes",
    "abstract",
    "textProfile",
    "identityFields",
    "owner",
    "members",
    "occurrenceField",
    "stateField",
    "states",
    "transitions",
    "steps",
    "persists",
    "vocabulary",
    "direction",
    "interfaceType",
    "multiplicity",
    "declaredType",
    "flowDirection",
    "sourceEnd",
    "targetEnd",
    "sourceElement",
    "targetElement",
    "featureOrder",
    "positions",
    "inner",
    "keys",
    "bound",
];
const TYPE_REQUIRED: &[&str] = &[
    "identity",
    "displayName",
    "kind",
    "roles",
    "origin",
    "constraints",
    "extensions",
    "unknownPolicy",
];

/// Implements: FR-142-AC-18.
#[implements("FR-068-AC-46", "FR-141-AC-12")]
fn type_definition(definition: &Json, at: &str, table: &mut ConstructTable<'_>, f: &mut Findings) {
    if !expect_object(definition, at, "a type definition", f) {
        return;
    }
    require_members(definition, at, TYPE_REQUIRED, f);
    forbid_extra(definition, at, TYPE_MEMBERS, f);
    if let Some(decimal) = definition.get("decimal") {
        decimal_policy_schema(decimal, &child(at, "decimal"), f);
    }
    expect_shape(
        definition.get("identity"),
        &child(at, "identity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_string(
        definition.get("displayName"),
        &child(at, "displayName"),
        1,
        "a display name",
        f,
    );
    let kind_at = child(at, "kind");
    // A string kind is a core kind; an object kind names a constructs entry.
    let construct = match definition.get("kind") {
        Some(Json::Object(_)) => definition
            .get("kind")
            .and_then(|kind| construct_kind(kind, &kind_at, f)),
        other => {
            expect_enum(other, &kind_at, CORE_KINDS, "kind", f);
            None
        }
    };
    let declaration_position = construct.and_then(|(module, name)| table.position(module, name));
    let rational = definition.get("scalar").and_then(Json::as_str) == Some("rational");
    if let Some(representation) = definition.get("representation") {
        expect_enum(
            Some(representation),
            &child(at, "representation"),
            &["tagged", "untagged"],
            "a union representation",
            f,
        );
        if definition.get("kind").and_then(Json::as_str) != Some("union") {
            f.push(
                &child(at, "representation"),
                "representation is only valid on a union",
            );
        }
        if representation.as_str() == Some("untagged")
            && definition.get("unknownPolicy").and_then(Json::as_str) != Some("reject")
        {
            f.push(
                &child(at, "unknownPolicy"),
                "an untagged union must reject unknown variants",
            );
        }
    }
    let rational_value_type = rational
        && declaration_position
            .and_then(|position| table.entries[position].declaration.as_ref())
            .is_some_and(|declaration| declaration.meaning == VALUE_TYPE_MEANING);
    // A kind that names no constructs entry has no meaning to check: its own
    // finding stands alone.
    let other_meaning = rational && declaration_position.is_some() && !rational_value_type;
    if other_meaning {
        f.rule(
            &child(at, "scalar"),
            "the Rational scalar is carried by a Rational value type only",
        );
    }
    if definition.has("unit") && other_meaning {
        f.rule(
            &child(at, "unit"),
            "a type-level unit is carried by a Rational value type only",
        );
    }
    expect_enum(
        definition.get("unknownPolicy"),
        &child(at, "unknownPolicy"),
        UNKNOWN_POLICIES,
        "the unknown policy vocabulary",
        f,
    );
    if let Some(roles) = definition.get("roles") {
        let roles_at = child(at, "roles");
        if expect_array(roles, &roles_at, "roles", f) {
            let items = roles.as_array().unwrap_or(&[]);
            for (position, role) in items.iter().enumerate() {
                expect_shape(
                    Some(role),
                    &index(&roles_at, position),
                    is_namespaced_name,
                    "a role is <ns>:<name>",
                    f,
                );
            }
            if has_duplicate_strings(items) {
                f.push(&roles_at, "roles are unique");
            }
        }
    }
    if let Some(origin) = definition.get("origin") {
        origin_schema(origin, &child(at, "origin"), f);
    }
    if let Some(constraints) = definition.get("constraints") {
        let constraints_at = child(at, "constraints");
        if expect_array(constraints, &constraints_at, "constraints", f) {
            for (position, constraint) in constraints.as_array().unwrap_or(&[]).iter().enumerate() {
                constraint_schema(constraint, &index(&constraints_at, position), rational, f);
            }
        }
    }
    if let Some(extensions) = definition.get("extensions") {
        extension_array(extensions, &child(at, "extensions"), f);
    }

    kind_conditionals(definition, at, f);
    option_schema(definition, at, f);
    map_schema(definition, at, f);
    if let Some((module, name)) = construct {
        match declaration_position {
            Some(found) => {
                let entry = &mut table.entries[found];
                entry.used = true;
                if let Some(declaration) = &entry.declaration {
                    construct_schema(definition, at, name, declaration, f);
                }
            }
            None => f.rule(
                &kind_at,
                format!("the kind {module}/{name} names no constructs entry"),
            ),
        }
    }
    expect_bool(
        definition.get("abstract"),
        &child(at, "abstract"),
        "abstract",
        f,
    );
    for name in ["supertypes", "members", "persists"] {
        identity_list(definition.get(name), &child(at, name), name, f);
    }
    for name in ["identityFields", "featureOrder"] {
        identity_list(definition.get(name), &child(at, name), name, f);
    }
    // The published schema gives each of these arrays `minItems: 1`, whatever
    // the kind of the type that carries it.
    for name in ["identityFields", "featureOrder", "positions"] {
        if definition
            .get(name)
            .and_then(Json::as_array)
            .is_some_and(<[Json]>::is_empty)
        {
            f.push(
                &child(at, name),
                format!("{name} carries at least one entry"),
            );
        }
    }
    expect_enum(
        definition.get("direction"),
        &child(at, "direction"),
        DIRECTIONS,
        "direction",
        f,
    );
    expect_enum(
        definition.get("flowDirection"),
        &child(at, "flowDirection"),
        FLOW_DIRECTIONS,
        "flowDirection",
        f,
    );
    if let Some(multiplicity) = definition.get("multiplicity") {
        multiplicity_schema(multiplicity, &child(at, "multiplicity"), f);
    }
    for name in ["sourceEnd", "targetEnd"] {
        if let Some(end) = definition.get(name) {
            connection_end(end, &child(at, name), f);
        }
    }
    for name in [
        "owner",
        "occurrenceField",
        "stateField",
        "interfaceType",
        "declaredType",
        "sourceElement",
        "targetElement",
    ] {
        expect_shape(
            definition.get(name),
            &child(at, name),
            is_semantic_identity,
            "an identity is ix://<owner>/<name>",
            f,
        );
    }
    construct_lists(definition, at, f);
    expect_enum(
        definition.get("scalar"),
        &child(at, "scalar"),
        SCALARS,
        "scalar",
        f,
    );
    expect_enum(
        definition.get("textProfile"),
        &child(at, "textProfile"),
        TEXT_PROFILES,
        "textProfile",
        f,
    );
    for name in ["target", "items", "values"] {
        expect_shape(
            definition.get(name),
            &child(at, name),
            is_semantic_identity,
            "an identity is ix://<owner>/<name>",
            f,
        );
    }
    if let Some(fields) = definition.get("fields") {
        let fields_at = child(at, "fields");
        if expect_array(fields, &fields_at, "fields", f) {
            for (position, field) in fields.as_array().unwrap_or(&[]).iter().enumerate() {
                field_schema(field, &index(&fields_at, position), f);
            }
        }
    }
    if let Some(variants) = definition.get("variants") {
        let variants_at = child(at, "variants");
        if expect_array(variants, &variants_at, "variants", f) {
            for (position, variant) in variants.as_array().unwrap_or(&[]).iter().enumerate() {
                variant_schema(variant, &index(&variants_at, position), f);
            }
        }
    }
    if let Some(relationships) = definition.get("relationships") {
        let relationships_at = child(at, "relationships");
        if expect_array(relationships, &relationships_at, "relationships", f) {
            for (position, relationship) in
                relationships.as_array().unwrap_or(&[]).iter().enumerate()
            {
                relationship_schema(relationship, &index(&relationships_at, position), f);
            }
        }
    }
    if let Some(operations) = definition.get("operations") {
        let operations_at = child(at, "operations");
        if expect_array(operations, &operations_at, "operations", f) {
            for (position, operation) in operations.as_array().unwrap_or(&[]).iter().enumerate() {
                operation_schema(operation, &index(&operations_at, position), f);
            }
        }
    }
    if let Some(clauses) = definition.get("clauses") {
        let clauses_at = child(at, "clauses");
        if expect_array(clauses, &clauses_at, "clauses", f) {
            for (position, clause) in clauses.as_array().unwrap_or(&[]).iter().enumerate() {
                clause_schema(clause, &index(&clauses_at, position), f);
            }
        }
    }
}

/// Trace: FR-142-AC-17.
///
/// The requirements a type's construct declaration places on it: each
/// member's presence, and the cardinality each `nonEmpty` rule states.
#[implements("FR-068-AC-46", "FR-141-AC-12")]
fn construct_schema(
    definition: &Json,
    at: &str,
    kind: &str,
    declaration: &Declaration,
    f: &mut Findings,
) {
    if definition.has("stateField")
        && (declaration.shape != Shape::StateMachine
            || declaration.immutable
            || definition.get("abstract").and_then(Json::as_bool) == Some(true))
    {
        f.rule(
            &child(at, "stateField"),
            "a state field belongs to a concrete mutable state machine",
        );
    }
    let value_type = declaration.shape != Shape::Alias && declaration.meaning == VALUE_TYPE_MEANING;
    if declaration.shape == Shape::Alias || value_type {
        if let Some(target) = definition.get("target") {
            if !target.as_str().is_some_and(is_semantic_identity) {
                f.rule(
                    &child(at, "target"),
                    "an alias target is a document or native type identity",
                );
            }
        }
    }
    for member in Member::ALL {
        let name = member.name();
        let presence = if *member == Member::Target && value_type {
            Presence::Optional
        } else {
            declaration.presence(*member)
        };
        match presence {
            Presence::Required if !definition.has(name) => {
                f.rule(at, format!("a {kind} construct requires {name}"));
            }
            Presence::Forbidden if definition.has(name) => {
                f.rule(
                    &child(at, name),
                    format!("a {kind} construct carries no {name}"),
                );
            }
            Presence::Required | Presence::Optional | Presence::Forbidden => {}
        }
    }
    for rule in declaration.rules.iter().filter(|rule| rule.non_empty()) {
        let name = rule.requires().0.name();
        if definition
            .get(name)
            .and_then(Json::as_array)
            .is_some_and(<[Json]>::is_empty)
        {
            f.rule(
                &child(at, name),
                format!("a {kind} construct declares at least one of {name}"),
            );
        }
    }
}

/// The shape of an option type's `inner` (FR-148). A well-formed identity that
/// names no type, a nested option and a clock are decided by the rule layer.
fn option_schema(definition: &Json, at: &str, f: &mut Findings) {
    expect_shape(
        definition.get("inner"),
        &child(at, "inner"),
        is_semantic_identity,
        "an option inner is one type identity ix://<owner>/<name>",
        f,
    );
}

/// The shape of a map type's `keys` and `bound` (FSpec FR-154 "Map types").
/// A key that names no type, or no scalar key type, and an unordered bound are
/// decided by the rule layer.
fn map_schema(definition: &Json, at: &str, f: &mut Findings) {
    expect_shape(
        definition.get("keys"),
        &child(at, "keys"),
        is_semantic_identity,
        "a map key is one type identity ix://<owner>/<name>",
        f,
    );
    if let Some(bound) = definition.get("bound") {
        let bound_at = child(at, "bound");
        if expect_object(bound, &bound_at, "a map bound", f) {
            require_members(bound, &bound_at, &["lower"], f);
            forbid_extra(bound, &bound_at, &["lower", "upper"], f);
            for (name, what) in [
                ("lower", "a lower bound is a non-negative integer"),
                ("upper", "an upper bound is a non-negative integer"),
            ] {
                expect_integer(bound.get(name), &child(&bound_at, name), 0, what, f);
            }
        }
    }
}

/// The conditionals of `typeDefinition.allOf` that turn on `kind`, `scalar` and
/// `textProfile`. A conditional that names `properties.kind` without requiring
/// it holds when `kind` is absent, so its `then` applies to the type.
#[implements("FR-036-AC-24")]
fn kind_conditionals(definition: &Json, at: &str, f: &mut Findings) {
    const CONSTRUCT_MEMBERS: &[&str] = &[
        "identityFields",
        "owner",
        "members",
        "occurrenceField",
        "stateField",
        "states",
        "transitions",
        "steps",
        "persists",
        "vocabulary",
        "direction",
        "interfaceType",
        "multiplicity",
        "declaredType",
        "flowDirection",
        "sourceEnd",
        "targetEnd",
        "sourceElement",
        "targetElement",
        "featureOrder",
        "positions",
    ];
    let kind = definition.get("kind");
    let text = kind.and_then(Json::as_str);
    let present = kind.is_some();
    let is = |names: &[&str]| !present || text.is_some_and(|text| names.contains(&text));
    let forbid = |names: &[&str], f: &mut Findings| {
        for name in names {
            if definition.has(name) {
                f.push(
                    &child(at, name),
                    format!("{name} is not admitted by this kind"),
                );
            }
        }
    };
    let require = |name: &str, f: &mut Findings| {
        if !definition.has(name) {
            f.push(at, format!("this kind requires {name}"));
        }
    };
    if definition.has("textProfile") {
        if !present || !definition.has("scalar") {
            require("kind", f);
            require("scalar", f);
        }
        if present && text != Some("scalar") {
            f.push(
                &child(at, "kind"),
                "a text profile is carried by a scalar type",
            );
        }
        if definition
            .get("scalar")
            .is_some_and(|scalar| scalar.as_str() != Some("string"))
        {
            f.push(
                &child(at, "scalar"),
                "a text profile is carried by a string scalar",
            );
        }
    }
    if definition.get("scalar").and_then(Json::as_str) == Some("rational") {
        if present && kind.is_some_and(|kind| kind.as_object().is_none()) {
            f.push(&child(at, "kind"), "a Rational type names a construct kind");
        }
    } else {
        forbid(&["unit"], f);
    }
    if is(&["scalar"]) {
        require("scalar", f);
    }
    if is(&[
        "scalar", "record", "enum", "union", "sequence", "map", "option",
    ]) && present
    {
        forbid(&["target"], f);
    }
    if is(&["record"]) {
        require("fields", f);
    }
    if is(&["enum", "union"]) {
        require("variants", f);
    }
    if is(&["alias", "reference"]) {
        require("target", f);
    }
    if is(&["sequence"]) {
        require("items", f);
    }
    if is(&["map"]) {
        require("values", f);
        if definition.has("keys") != definition.has("bound") {
            f.push(
                at,
                "a map type that declares keys declares bound, and the reverse",
            );
        }
        forbid(
            &[
                "fields",
                "identityFields",
                "operations",
                "supertypes",
                "clauses",
                "positions",
                "variants",
                "items",
                "inner",
            ],
            f,
        );
    }
    if present && text != Some("map") {
        forbid(&["keys", "bound"], f);
    }
    if text == Some("option") {
        require("inner", f);
        forbid(
            &[
                "fields",
                "supertypes",
                "items",
                "values",
                "variants",
                "positions",
                "clauses",
            ],
            f,
        );
        if definition
            .get("constraints")
            .and_then(Json::as_array)
            .is_some_and(|constraints| !constraints.is_empty())
        {
            f.push(
                &child(at, "constraints"),
                "an option type carries no constraints",
            );
        }
    }
    if present && text != Some("option") {
        forbid(&["inner"], f);
    }
    if text.is_some_and(|text| {
        [
            "scalar",
            "enum",
            "union",
            "alias",
            "sequence",
            "map",
            "reference",
            "option",
        ]
        .contains(&text)
    }) {
        forbid(&["relationships", "operations"], f);
    }
    if text.is_some() {
        forbid(CONSTRUCT_MEMBERS, f);
    }
}

/// The members of one tuple position (FR-147): an identity, the one type the
/// position holds, and an origin. A position has no name.
const POSITION_MEMBERS: &[&str] = &["identity", "typeRef", "origin"];

/// The shapes of `states`, `transitions`, `steps`, `vocabulary` and
/// `positions`.
fn construct_lists(definition: &Json, at: &str, f: &mut Findings) {
    let each = |name: &str, f: &mut Findings, check: &dyn Fn(&Json, &str, &mut Findings)| {
        if let Some(items) = definition.get(name) {
            let items_at = child(at, name);
            if expect_array(items, &items_at, name, f) {
                for (position, item) in items.as_array().unwrap_or(&[]).iter().enumerate() {
                    check(item, &index(&items_at, position), f);
                }
            }
        }
    };
    each("states", f, &|state, state_at, f| {
        named_node(
            state,
            state_at,
            &["identity", "name", "origin"],
            &[],
            "a state",
            f,
        );
    });
    each("transitions", f, &|transition, transition_at, f| {
        let members = &["identity", "from", "to", "trigger", "emits", "origin"];
        if !named_node(
            transition,
            transition_at,
            members,
            &["guard"],
            "a transition",
            f,
        ) {
            return;
        }
        for name in ["from", "to", "trigger"] {
            expect_shape(
                transition.get(name),
                &child(transition_at, name),
                is_semantic_identity,
                "an identity is ix://<owner>/<name>",
                f,
            );
        }
        expect_string(
            transition.get("guard"),
            &child(transition_at, "guard"),
            1,
            "a guard clause id",
            f,
        );
        identity_list(
            transition.get("emits"),
            &child(transition_at, "emits"),
            "emits",
            f,
        );
    });
    each("steps", f, &|step, step_at, f| {
        let members = &[
            "identity", "name", "stepKind", "consumes", "emits", "origin",
        ];
        if !named_node(step, step_at, members, &[], "a step", f) {
            return;
        }
        expect_enum(
            step.get("stepKind"),
            &child(step_at, "stepKind"),
            STEP_KINDS,
            "the step kind vocabulary",
            f,
        );
        for name in ["consumes", "emits"] {
            identity_list(step.get(name), &child(step_at, name), name, f);
        }
    });
    each("positions", f, &|position, position_at, f| {
        if !expect_object(position, position_at, "a position", f) {
            return;
        }
        require_members(position, position_at, POSITION_MEMBERS, f);
        forbid_extra(position, position_at, POSITION_MEMBERS, f);
        for name in ["identity", "typeRef"] {
            expect_shape(
                position.get(name),
                &child(position_at, name),
                is_semantic_identity,
                "an identity is ix://<owner>/<name>",
                f,
            );
        }
        if let Some(origin) = position.get("origin") {
            origin_schema(origin, &child(position_at, "origin"), f);
        }
    });
    each("vocabulary", f, &|term, term_at, f| {
        if !expect_object(term, term_at, "a term", f) {
            return;
        }
        require_members(term, term_at, &["term", "doc", "origin"], f);
        forbid_extra(term, term_at, &["term", "doc", "origin"], f);
        expect_string(term.get("term"), &child(term_at, "term"), 1, "a term", f);
        if term.get("doc").is_some_and(|doc| doc.as_str().is_none()) {
            f.push(&child(term_at, "doc"), "a term's doc is a string");
        }
        if let Some(origin) = term.get("origin") {
            origin_schema(origin, &child(term_at, "origin"), f);
        }
    });
}

/// An object with `required` members, `optional` extras, an identity, an
/// optional name and an origin. Returns whether it is an object.
fn named_node(
    node: &Json,
    at: &str,
    required: &[&str],
    optional: &[&str],
    what: &str,
    f: &mut Findings,
) -> bool {
    if !expect_object(node, at, what, f) {
        return false;
    }
    require_members(node, at, required, f);
    let allowed: Vec<&str> = required.iter().chain(optional).copied().collect();
    forbid_extra(node, at, &allowed, f);
    expect_shape(
        node.get("identity"),
        &child(at, "identity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_string(node.get("name"), &child(at, "name"), 1, "a name", f);
    if let Some(origin) = node.get("origin") {
        origin_schema(origin, &child(at, "origin"), f);
    }
    true
}

fn has_duplicate_strings(items: &[Json]) -> bool {
    let mut seen: Vec<&str> = Vec::new();
    for item in items {
        if let Some(text) = item.as_str() {
            if seen.contains(&text) {
                return true;
            }
            seen.push(text);
        }
    }
    false
}

/// Whether two entries are the same JSON value, as `uniqueItems` compares
/// them: by canonical form, so `1` and `1.0` repeat each other.
fn has_duplicate_values(items: &[Json]) -> bool {
    let mut seen = std::collections::HashSet::new();
    items
        .iter()
        .any(|item| !seen.insert(crate::json::to_canonical_string(item)))
}

const FIELD_MEMBERS: &[&str] = &[
    "identity",
    "name",
    "typeRef",
    "decimal",
    "presence",
    "nullable",
    "defaultKind",
    "defaultValue",
    "origin",
    "extensions",
    "multiplicity",
    "unit",
    "subsets",
    "redefines",
    "textProfile",
    "constraints",
];
const FIELD_REQUIRED: &[&str] = &[
    "identity",
    "name",
    "typeRef",
    "presence",
    "nullable",
    "defaultKind",
    "origin",
];

/// Whether a member names a well-formed consumer-owned quantity type.
pub(crate) fn is_quantity_type_ref(identity: &str) -> bool {
    fn unit_name(name: &str) -> bool {
        let mut bytes = name.bytes();
        bytes
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
            && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    }
    fn package_segment(name: &str) -> bool {
        let mut bytes = name.bytes();
        bytes
            .next()
            .is_some_and(|first| first.is_ascii_lowercase() || first.is_ascii_digit())
            && bytes.all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'.' | b'_' | b'-')
            })
    }
    let Some(name) = identity.strip_prefix("ix://filament/unit/") else {
        return false;
    };
    let mut parts = name.rsplit('/');
    parts.next().is_some_and(unit_name)
        && parts.all(|part| unit_name(part) || package_segment(part))
}

fn is_special_type_ref(identity: &str) -> bool {
    identity == "ix://filament/native/Clock" || is_quantity_type_ref(identity)
}

/// The core aliases whose `target` chain reaches a clock or a well-formed
/// quantity type reference.
fn special_alias_identities(types: &[Json], ir: &Json) -> std::collections::HashSet<String> {
    // A type of a construct kind whose declaration selects the alias shape is
    // an alias as a core `alias` is (FR-142, FR-146-AC-2).
    let alias_kinds: std::collections::HashSet<(&str, &str)> = ir
        .get("constructs")
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .filter(|entry| {
            entry
                .get("construct")
                .and_then(|construct| construct.get("shape"))
                .and_then(Json::as_str)
                == Some("alias")
        })
        .filter_map(|entry| {
            let kind = entry.get("kind")?;
            Some((kind.get("module")?.as_str()?, kind.get("name")?.as_str()?))
        })
        .collect();
    let is_alias = |definition: &Json| {
        let Some(kind) = definition.get("kind") else {
            return false;
        };
        kind.as_str() == Some("alias")
            || matches!(
                (
                    kind.get("module").and_then(Json::as_str),
                    kind.get("name").and_then(Json::as_str),
                ),
                (Some(module), Some(name)) if alias_kinds.contains(&(module, name))
            )
    };
    let targets: std::collections::HashMap<&str, &str> = types
        .iter()
        .filter(|definition| is_alias(definition))
        .filter_map(|definition| {
            Some((
                definition.get("identity").and_then(Json::as_str)?,
                definition.get("target").and_then(Json::as_str)?,
            ))
        })
        .collect();
    // Each chain is walked once: every alias on it shares the verdict.
    let mut verdict: std::collections::HashMap<&str, bool> = std::collections::HashMap::new();
    for &start in targets.keys() {
        let mut path: Vec<&str> = Vec::new();
        let mut on_path: std::collections::HashSet<&str> = std::collections::HashSet::new();
        let mut at = start;
        let reaches = loop {
            if let Some(&known) = verdict.get(at) {
                break known;
            }
            let Some(&next) = targets.get(at) else {
                break false;
            };
            if !on_path.insert(at) {
                break false;
            }
            path.push(at);
            if is_special_type_ref(next) {
                break true;
            }
            at = next;
        };
        for step in path {
            verdict.insert(step, reaches);
        }
    }
    verdict
        .into_iter()
        .filter(|(_, reaches)| *reaches)
        .map(|(identity, _)| identity.to_string())
        .collect()
}

fn special_member_shape(field: &Json, f: &Findings) -> bool {
    field
        .get("typeRef")
        .and_then(Json::as_str)
        .is_some_and(|identity| {
            is_special_type_ref(identity) || f.special_aliases.contains(identity)
        })
}

fn field_schema(field: &Json, at: &str, f: &mut Findings) {
    if !expect_object(field, at, "a field", f) {
        return;
    }
    require_members(field, at, FIELD_REQUIRED, f);
    forbid_extra(field, at, FIELD_MEMBERS, f);
    if let Some(decimal) = field.get("decimal") {
        decimal_policy_schema(decimal, &child(at, "decimal"), f);
    }
    identity_list(field.get("subsets"), &child(at, "subsets"), "subsets", f);
    expect_shape(
        field.get("redefines"),
        &child(at, "redefines"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    // fcd#179: contract 2.0.0 is the only one; every field carries an
    // explicit multiplicity (the 1.1.0-vs-1.0.0 discriminator this once was
    // is gone).
    if !field.has("multiplicity") {
        f.push(at, "a field carries an explicit multiplicity");
    }
    expect_shape(
        field.get("identity"),
        &child(at, "identity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_shape(
        field.get("typeRef"),
        &child(at, "typeRef"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_string(field.get("name"), &child(at, "name"), 1, "a field name", f);
    expect_enum(
        field.get("presence"),
        &child(at, "presence"),
        PRESENCES,
        "presence",
        f,
    );
    expect_bool(field.get("nullable"), &child(at, "nullable"), "nullable", f);
    expect_enum(
        field.get("defaultKind"),
        &child(at, "defaultKind"),
        DEFAULT_KINDS,
        "defaultKind",
        f,
    );
    let default_kind = field.get("defaultKind").and_then(Json::as_str);
    match default_kind.filter(|_| !special_member_shape(field, f)) {
        Some("none") if field.has("defaultValue") => f.push(
            at,
            "a field whose defaultKind is none carries no defaultValue",
        ),
        Some(kind) if kind != "none" && !field.has("defaultValue") => f.push(
            at,
            "a field whose defaultKind is not none carries a defaultValue",
        ),
        _ => {}
    }
    if let Some(origin) = field.get("origin") {
        origin_schema(origin, &child(at, "origin"), f);
    }
    if let Some(extensions) = field.get("extensions") {
        extension_array(extensions, &child(at, "extensions"), f);
    }
    if let Some(multiplicity) = field.get("multiplicity") {
        multiplicity_schema(multiplicity, &child(at, "multiplicity"), f);
    }
    expect_shape(
        field.get("unit"),
        &child(at, "unit"),
        is_unit,
        "a unit is a non-empty run of printable ASCII",
        f,
    );
    if special_member_shape(field, f) {
        expect_string(
            field.get("textProfile"),
            &child(at, "textProfile"),
            0,
            "a text profile string",
            f,
        );
    } else {
        expect_enum(
            field.get("textProfile"),
            &child(at, "textProfile"),
            TEXT_PROFILES,
            "textProfile",
            f,
        );
    }
    if let Some(constraints) = field.get("constraints") {
        let constraints_at = child(at, "constraints");
        if expect_array(constraints, &constraints_at, "constraints", f) {
            for (position, constraint) in constraints.as_array().unwrap_or(&[]).iter().enumerate() {
                constraint_schema(constraint, &index(&constraints_at, position), false, f);
            }
        }
    }
}

const MULTIPLICITY_MEMBERS: &[&str] = &["lower", "upper", "ordered", "unique"];

/// A connection end: the type it attaches to and its optional multiplicity.
fn connection_end(end: &Json, at: &str, f: &mut Findings) {
    if !expect_object(end, at, "a connection end", f) {
        return;
    }
    require_members(end, at, &["type"], f);
    forbid_extra(end, at, CONNECTION_END_MEMBERS, f);
    expect_shape(
        end.get("type"),
        &child(at, "type"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    if let Some(multiplicity) = end.get("multiplicity") {
        multiplicity_schema(multiplicity, &child(at, "multiplicity"), f);
    }
}

fn multiplicity_schema(multiplicity: &Json, at: &str, f: &mut Findings) {
    if !expect_object(multiplicity, at, "a multiplicity", f) {
        return;
    }
    require_members(multiplicity, at, &["lower", "ordered", "unique"], f);
    forbid_extra(multiplicity, at, MULTIPLICITY_MEMBERS, f);
    expect_integer(
        multiplicity.get("lower"),
        &child(at, "lower"),
        0,
        "a lower bound is a non-negative integer",
        f,
    );
    expect_integer(
        multiplicity.get("upper"),
        &child(at, "upper"),
        0,
        "an upper bound is a non-negative integer",
        f,
    );
    expect_bool(
        multiplicity.get("ordered"),
        &child(at, "ordered"),
        "ordered",
        f,
    );
    expect_bool(
        multiplicity.get("unique"),
        &child(at, "unique"),
        "unique",
        f,
    );
}

const VARIANT_MEMBERS: &[&str] = &["identity", "name", "payloadType", "origin"];

fn variant_schema(variant: &Json, at: &str, f: &mut Findings) {
    if !expect_object(variant, at, "a variant", f) {
        return;
    }
    require_members(variant, at, &["identity", "name", "origin"], f);
    forbid_extra(variant, at, VARIANT_MEMBERS, f);
    expect_shape(
        variant.get("identity"),
        &child(at, "identity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_string(
        variant.get("name"),
        &child(at, "name"),
        1,
        "a variant name",
        f,
    );
    expect_shape(
        variant.get("payloadType"),
        &child(at, "payloadType"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    if let Some(origin) = variant.get("origin") {
        origin_schema(origin, &child(at, "origin"), f);
    }
}

/// The `direction` vocabulary of a relationship (gap 3 of FCD #199/#200).
/// Lowering always emits `source-to-target`; the other three are read-only
/// values a hand-authored or future-sourced relationship may carry.
const RELATIONSHIP_DIRECTIONS: &[&str] = &[
    "source-to-target",
    "target-to-source",
    "bidirectional",
    "undirected",
];
/// The members of one relationship end. `role` is absent when the end
/// declares none (the target end of a verb with no registry `inverse`).
const RELATIONSHIP_END_MEMBERS: &[&str] = &["role", "multiplicity", "type"];

const RELATIONSHIP_MEMBERS: &[&str] = &[
    "identity",
    "category",
    "composite",
    "direction",
    "sourceEnd",
    "targetEnd",
    "origin",
];

fn relationship_schema(relationship: &Json, at: &str, f: &mut Findings) {
    if !expect_object(relationship, at, "a relationship", f) {
        return;
    }
    require_members(relationship, at, RELATIONSHIP_MEMBERS, f);
    forbid_extra(relationship, at, RELATIONSHIP_MEMBERS, f);
    expect_shape(
        relationship.get("identity"),
        &child(at, "identity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_enum(
        relationship.get("category"),
        &child(at, "category"),
        CATEGORIES,
        "the edge category vocabulary",
        f,
    );
    expect_bool(
        relationship.get("composite"),
        &child(at, "composite"),
        "composite",
        f,
    );
    expect_enum(
        relationship.get("direction"),
        &child(at, "direction"),
        RELATIONSHIP_DIRECTIONS,
        "the relationship direction vocabulary",
        f,
    );
    relationship_source_end_schema(relationship.get("sourceEnd"), &child(at, "sourceEnd"), f);
    relationship_target_end_schema(relationship.get("targetEnd"), &child(at, "targetEnd"), f);
    if let Some(origin) = relationship.get("origin") {
        origin_schema(origin, &child(at, "origin"), f);
    }
}

/// The source end of a relationship: `role` (the edge vocabulary's verb) is
/// required (H4 of the FCD #199/#200 review, FR-094-AC-14) — a relationship
/// always has a verb, whatever the target end's role turns out to be.
fn relationship_source_end_schema(end: Option<&Json>, at: &str, f: &mut Findings) {
    relationship_end_schema(end, at, &["role", "multiplicity", "type"], f);
}

/// The target end of a relationship: `role` (the edge vocabulary's
/// `inverse`) is optional, absent exactly when the verb's registry entry
/// declares no `inverse` (H4 of the FCD #199/#200 review). Whether a
/// declared `inverse` <=> a present target role is a frontend obligation,
/// checked where the registry is in hand (R4-READER); this reader has no
/// registry, so it enforces nothing more here.
fn relationship_target_end_schema(end: Option<&Json>, at: &str, f: &mut Findings) {
    relationship_end_schema(end, at, &["multiplicity", "type"], f);
}

/// One `sourceEnd` or `targetEnd` of a relationship: `required` differs by
/// end (see the two callers above); both share the same member set, shape
/// checks, and `role` format check.
fn relationship_end_schema(end: Option<&Json>, at: &str, required: &[&str], f: &mut Findings) {
    let Some(end) = end else {
        return;
    };
    if !expect_object(end, at, "a relationship end", f) {
        return;
    }
    require_members(end, at, required, f);
    forbid_extra(end, at, RELATIONSHIP_END_MEMBERS, f);
    expect_string(end.get("role"), &child(at, "role"), 1, "a role", f);
    expect_shape(
        end.get("type"),
        &child(at, "type"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    if let Some(multiplicity) = end.get("multiplicity") {
        multiplicity_schema(multiplicity, &child(at, "multiplicity"), f);
    }
}

const OPERATION_MEMBERS: &[&str] = &[
    "identity",
    "name",
    "params",
    "returns",
    "fails",
    "pre",
    "post",
    "origin",
    "redefines",
    "frame",
];
const FRAME_MEMBERS: &[&str] = &["modifies", "creates", "deletes"];
/// The optional receiver-scoped members (FSpec model contract, Frames).
const FRAME_RECEIVER_MEMBERS: &[&str] = &[
    "modifies_receiver",
    "deletes_receiver",
    "deletes_parameters",
];
const INLINE_CLAUSE_MEMBERS: &[&str] = &["language", "text", "sourceSpan", "origin"];

/// A frame declares `modifies`, `creates` and `deletes` as declaration
/// references: each entry is a `semanticIdentity`, never a dotted access
/// path. `modifies` names a field or relationship; `creates` and `deletes`
/// name a type. Which identity kind an entry must resolve to is a semantic
/// rule (`constructs.rs`), not a schema-layer shape check.
///
/// Three optional members carry the receiver-scoped entries:
/// `modifies_receiver` and `deletes_parameters` are arrays of strings and
/// `deletes_receiver` is a boolean. A wrong type, or an array element that is
/// not a string, is reported at the member.
fn frame_schema(frame: &Json, at: &str, f: &mut Findings) {
    if !expect_object(frame, at, "a frame", f) {
        return;
    }
    // An absent required member and a member the schema does not name are
    // both reported at the frame, as the published schema's `required` and
    // `additionalProperties` keywords report them.
    require_members(frame, at, FRAME_MEMBERS, f);
    let allowed: Vec<&str> = FRAME_MEMBERS
        .iter()
        .chain(FRAME_RECEIVER_MEMBERS)
        .copied()
        .collect();
    forbid_extra(frame, at, &allowed, f);
    // A frame entry written twice is one entry (FSpec Frames), so no uniqueness.
    for name in FRAME_MEMBERS {
        identity_entries(frame.get(name), &child(at, name), name, f);
    }
    for name in ["modifies_receiver", "deletes_parameters"] {
        string_list(frame.get(name), &child(at, name), name, f);
    }
    expect_bool(
        frame.get("deletes_receiver"),
        &child(at, "deletes_receiver"),
        "deletes_receiver",
        f,
    );
}

/// An array whose every element is a string; an element that is not one is
/// reported at the element, as the schema's `items` reports it.
#[implements("FR-068-AC-46")]
fn string_list(value: Option<&Json>, at: &str, what: &str, f: &mut Findings) {
    let Some(value) = value else {
        return;
    };
    if !expect_array(value, at, what, f) {
        return;
    }
    for (position, item) in value.as_array().unwrap_or(&[]).iter().enumerate() {
        if item.as_str().is_none() {
            f.push(&index(at, position), format!("{what} entries are strings"));
        }
    }
}

fn inline_clause_schema(clause: &Json, at: &str, f: &mut Findings) {
    if !expect_object(clause, at, "an inline clause", f) {
        return;
    }
    require_members(clause, at, &["language", "text", "origin"], f);
    forbid_extra(clause, at, INLINE_CLAUSE_MEMBERS, f);
    expect_shape(
        clause.get("language"),
        &child(at, "language"),
        is_clause_language,
        "a clause language is a core language or a namespaced name",
        f,
    );
    if clause
        .get("text")
        .is_some_and(|text| text.as_str().is_none())
    {
        f.push(&child(at, "text"), "clause text is a string");
    }
    if let Some(span) = clause.get("sourceSpan") {
        source_locus_schema(span, &child(at, "sourceSpan"), f);
    }
    if let Some(origin) = clause.get("origin") {
        origin_schema(origin, &child(at, "origin"), f);
    }
}
/// One `pre` or `post` item: a clause id, or from contract 2.0.0 an inline
/// clause.
fn contract_item_schema(item: &Json, at: &str, f: &mut Findings) {
    if item.as_str().is_some() {
        expect_string(Some(item), at, 1, "a clause id", f);
        return;
    }
    inline_clause_schema(item, at, f);
}

/// Whether two items of `items` are the same JSON value.
fn has_duplicate_items(items: &[Json]) -> bool {
    let mut seen: Vec<String> = Vec::new();
    for item in items {
        let canonical = crate::json::to_canonical_string(item);
        if seen.contains(&canonical) {
            return true;
        }
        seen.push(canonical);
    }
    false
}

const RETURNS_MEMBERS: &[&str] = &["typeRef", "decimal", "multiplicity", "nullable"];
const FAILS_MEMBERS: &[&str] = &["typeRef"];

#[implements("FR-157-AC-1")]
#[implements("FR-157-AC-2")]
fn operation_schema(operation: &Json, at: &str, f: &mut Findings) {
    if !expect_object(operation, at, "an operation", f) {
        return;
    }
    require_members(
        operation,
        at,
        &["identity", "name", "params", "pre", "post", "origin"],
        f,
    );
    forbid_extra(operation, at, OPERATION_MEMBERS, f);
    expect_shape(
        operation.get("identity"),
        &child(at, "identity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_string(
        operation.get("name"),
        &child(at, "name"),
        1,
        "an operation name",
        f,
    );
    if let Some(params) = operation.get("params") {
        let params_at = child(at, "params");
        if expect_array(params, &params_at, "params", f) {
            for (position, param) in params.as_array().unwrap_or(&[]).iter().enumerate() {
                field_schema(param, &index(&params_at, position), f);
            }
        }
    }
    expect_shape(
        operation.get("redefines"),
        &child(at, "redefines"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    if let Some(frame) = operation.get("frame") {
        frame_schema(frame, &child(at, "frame"), f);
    }
    for name in ["pre", "post"] {
        if let Some(bound) = operation.get(name) {
            let bound_at = child(at, name);
            if expect_array(bound, &bound_at, name, f) {
                let items = bound.as_array().unwrap_or(&[]);
                for (position, item) in items.iter().enumerate() {
                    contract_item_schema(item, &index(&bound_at, position), f);
                }
                if has_duplicate_items(items) {
                    f.push(&bound_at, format!("{name} entries are unique"));
                }
            }
        }
    }
    if let Some(returns) = operation.get("returns") {
        let returns_at = child(at, "returns");
        if expect_object(returns, &returns_at, "a return", f) {
            require_members(
                returns,
                &returns_at,
                &["typeRef", "multiplicity", "nullable"],
                f,
            );
            forbid_extra(returns, &returns_at, RETURNS_MEMBERS, f);
            if let Some(decimal) = returns.get("decimal") {
                decimal_policy_schema(decimal, &child(&returns_at, "decimal"), f);
            }
            expect_shape(
                returns.get("typeRef"),
                &child(&returns_at, "typeRef"),
                is_semantic_identity,
                "an identity is ix://<owner>/<name>",
                f,
            );
            expect_bool(
                returns.get("nullable"),
                &child(&returns_at, "nullable"),
                "nullable",
                f,
            );
            if let Some(multiplicity) = returns.get("multiplicity") {
                multiplicity_schema(multiplicity, &child(&returns_at, "multiplicity"), f);
            }
        }
    }
    if let Some(fails) = operation.get("fails") {
        let fails_at = child(at, "fails");
        if expect_object(fails, &fails_at, "a failure", f) {
            require_members(fails, &fails_at, FAILS_MEMBERS, f);
            forbid_extra(fails, &fails_at, FAILS_MEMBERS, f);
            expect_shape(
                fails.get("typeRef"),
                &child(&fails_at, "typeRef"),
                is_semantic_identity,
                "an identity is ix://<owner>/<name>",
                f,
            );
        }
    }
    if let Some(origin) = operation.get("origin") {
        origin_schema(origin, &child(at, "origin"), f);
    }
}

const CLAUSE_MEMBERS: &[&str] = &[
    "identity",
    "language",
    "clauseId",
    "text",
    "sourceSpan",
    "origin",
];

fn clause_schema(clause: &Json, at: &str, f: &mut Findings) {
    if !expect_object(clause, at, "a clause", f) {
        return;
    }
    require_members(
        clause,
        at,
        &["identity", "language", "clauseId", "text", "origin"],
        f,
    );
    forbid_extra(clause, at, CLAUSE_MEMBERS, f);
    expect_shape(
        clause.get("identity"),
        &child(at, "identity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_shape(
        clause.get("language"),
        &child(at, "language"),
        is_clause_language,
        "a clause language is a core language or a namespaced name",
        f,
    );
    expect_string(
        clause.get("clauseId"),
        &child(at, "clauseId"),
        1,
        "a clause id",
        f,
    );
    if let Some(text) = clause.get("text") {
        if text.as_str().is_none() {
            f.push(&child(at, "text"), "clause text is a string");
        }
    }
    if let Some(span) = clause.get("sourceSpan") {
        source_locus_schema(span, &child(at, "sourceSpan"), f);
    }
    if let Some(origin) = clause.get("origin") {
        origin_schema(origin, &child(at, "origin"), f);
    }
}

const OCCURRENCE_MEMBERS: &[&str] = &["identity", "definition", "observedAt", "value"];

#[implements("FR-068-AC-51")]
fn occurrence_schema(occurrence: &Json, at: &str, f: &mut Findings) {
    if !expect_object(occurrence, at, "an occurrence", f) {
        return;
    }
    require_members(occurrence, at, OCCURRENCE_MEMBERS, f);
    forbid_extra(occurrence, at, OCCURRENCE_MEMBERS, f);
    for name in ["identity", "definition"] {
        expect_shape(
            occurrence.get(name),
            &child(at, name),
            is_semantic_identity,
            "an identity is ix://<owner>/<name>",
            f,
        );
    }
    if let Some(observed) = occurrence.get("observedAt") {
        if !observed.as_str().is_some_and(is_date_time) {
            f.push(
                &child(at, "observedAt"),
                "observedAt is an RFC 3339 date-time",
            );
        }
    }
}

const EXTENSION_MEMBERS: &[&str] = &["identity", "version", "required", "capability", "payload"];

fn extension_array(extensions: &Json, at: &str, f: &mut Findings) {
    if !expect_array(extensions, at, "extensions", f) {
        return;
    }
    for (position, extension) in extensions.as_array().unwrap_or(&[]).iter().enumerate() {
        let extension_at = index(at, position);
        if !expect_object(extension, &extension_at, "an extension", f) {
            continue;
        }
        require_members(
            extension,
            &extension_at,
            &["identity", "version", "required", "payload"],
            f,
        );
        forbid_extra(extension, &extension_at, EXTENSION_MEMBERS, f);
        expect_shape(
            extension.get("identity"),
            &child(&extension_at, "identity"),
            is_semantic_identity,
            "an identity is ix://<owner>/<name>",
            f,
        );
        expect_shape(
            extension.get("version"),
            &child(&extension_at, "version"),
            is_semver,
            "a version is SemVer",
            f,
        );
        expect_bool(
            extension.get("required"),
            &child(&extension_at, "required"),
            "required",
            f,
        );
        expect_string(
            extension.get("capability"),
            &child(&extension_at, "capability"),
            1,
            "a capability",
            f,
        );
    }
}

fn origin_schema(origin: &Json, at: &str, f: &mut Findings) {
    if !expect_object(origin, at, "an origin", f) {
        return;
    }
    let has_source = origin.has("source");
    let has_generated = origin.has("generated");
    if has_source == has_generated {
        f.push(at, "an origin carries exactly one of source and generated");
        return;
    }
    forbid_extra(origin, at, &["source", "generated"], f);
    if has_source {
        if let Some(source) = origin.get("source") {
            source_locus_schema(source, &child(at, "source"), f);
        }
        return;
    }
    let generated = match origin.get("generated") {
        Some(generated) => generated,
        None => return,
    };
    let generated_at = child(at, "generated");
    if !expect_object(generated, &generated_at, "a generated origin", f) {
        return;
    }
    let members = &["generatorIdentity", "generatorVersion", "inputIdentities"];
    require_members(generated, &generated_at, members, f);
    forbid_extra(generated, &generated_at, members, f);
    expect_shape(
        generated.get("generatorIdentity"),
        &child(&generated_at, "generatorIdentity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_shape(
        generated.get("generatorVersion"),
        &child(&generated_at, "generatorVersion"),
        is_semver,
        "a version is SemVer",
        f,
    );
    if let Some(inputs) = generated.get("inputIdentities") {
        let inputs_at = child(&generated_at, "inputIdentities");
        if expect_array(inputs, &inputs_at, "inputIdentities", f) {
            let items = inputs.as_array().unwrap_or(&[]);
            if items.is_empty() {
                f.push(&inputs_at, "a generated origin names at least one input");
            }
            for (position, input) in items.iter().enumerate() {
                expect_shape(
                    Some(input),
                    &index(&inputs_at, position),
                    is_semantic_identity,
                    "an identity is ix://<owner>/<name>",
                    f,
                );
            }
        }
    }
}

const LOCUS_MEMBERS: &[&str] = &[
    "sourceIdentity",
    "path",
    "startLine",
    "startColumn",
    "endLine",
    "endColumn",
];

/// Implements: FR-057-AC-7.
fn source_locus_schema(locus: &Json, at: &str, f: &mut Findings) {
    if !expect_object(locus, at, "a source locus", f) {
        return;
    }
    require_members(
        locus,
        at,
        &["sourceIdentity", "path", "startLine", "startColumn"],
        f,
    );
    forbid_extra(locus, at, LOCUS_MEMBERS, f);
    expect_shape(
        locus.get("sourceIdentity"),
        &child(at, "sourceIdentity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    if let Some(path) = locus.get("path") {
        let path_at = child(at, "path");
        match path.as_str() {
            Some(text) if is_relative_wire_path(text) => {}
            _ => f.push(
                &path_at,
                "a source path is non-empty and relative, with no drive prefix, backslash, parent segment, NUL or line terminator",
            ),
        }
    }
    for name in ["startLine", "startColumn", "endLine", "endColumn"] {
        expect_integer(
            locus.get(name),
            &child(at, name),
            1,
            "a source locus counts lines and columns from one",
            f,
        );
    }
}

const CONSTRAINT_MEMBERS: &[&str] = &[
    "identity",
    "keyword",
    "operands",
    "appliesTo",
    "diagnosticCode",
    "origin",
];

/// Implements: FR-142-AC-18.
#[implements("FR-068-AC-46")]
fn constraint_schema(constraint: &Json, at: &str, rational_value_type: bool, f: &mut Findings) {
    if !expect_object(constraint, at, "a constraint", f) {
        return;
    }
    let mark = f.items.len();
    require_members(constraint, at, CONSTRAINT_MEMBERS, f);
    forbid_extra(constraint, at, CONSTRAINT_MEMBERS, f);
    for name in ["identity", "appliesTo"] {
        expect_shape(
            constraint.get(name),
            &child(at, name),
            is_semantic_identity,
            "an identity is ix://<owner>/<name>",
            f,
        );
    }
    expect_string(
        constraint.get("diagnosticCode"),
        &child(at, "diagnosticCode"),
        1,
        "a diagnostic code",
        f,
    );
    if let Some(origin) = constraint.get("origin") {
        origin_schema(origin, &child(at, "origin"), f);
    }

    // The published `constraint` is a `oneOf` discriminated by `keyword`: a
    // keyword outside the closed set matches no branch, so the failing location
    // is the constraint object itself rather than any member of it.
    let keyword = match constraint.get("keyword").and_then(Json::as_str) {
        Some(keyword) => keyword,
        None => {
            // No branch is selected, so the combinator yields the constraint
            // alone and no failure inside a member survives.
            f.items.truncate(mark);
            f.push(at, "a constraint keyword is a member of the closed set");
            return;
        }
    };
    if rational_value_type
        && matches!(
            keyword,
            "minNumerator" | "maxNumerator" | "minDenominator" | "maxDenominator"
        )
    {
        // Filament decides the operand form and value after checking the
        // complete set of bounds.
        return;
    }
    let operands = constraint.get("operands");
    let operands_at = child(at, "operands");
    let operands = match operands {
        Some(operands) if operands.as_object().is_some() => operands,
        Some(_) => {
            f.push(&operands_at, "constraint operands are an object");
            return;
        }
        None => return,
    };
    match keyword {
        "min" | "max" | "exclusiveMin" | "exclusiveMax" => {
            forbid_extra(operands, &operands_at, &["value"], f);
            match operands.get("value") {
                None => f.push(&operands_at, "this keyword takes a value operand"),
                Some(Json::Number(_)) => {}
                Some(Json::Str(text)) if !text.is_empty() => {}
                Some(_) => f.push(
                    &child(&operands_at, "value"),
                    "this keyword takes a number or a non-empty string operand",
                ),
            }
        }
        "minLength" | "maxLength" => {
            forbid_extra(operands, &operands_at, &["value"], f);
            match operands.get("value") {
                None => f.push(&operands_at, "this keyword takes a value operand"),
                Some(value) => expect_integer(
                    Some(value),
                    &child(&operands_at, "value"),
                    0,
                    "a length operand is a non-negative integer",
                    f,
                ),
            }
        }
        "pattern" => {
            forbid_extra(operands, &operands_at, &["regex", "dialect"], f);
            require_members(operands, &operands_at, &["regex", "dialect"], f);
            expect_string(
                operands.get("regex"),
                &child(&operands_at, "regex"),
                1,
                "a pattern operand",
                f,
            );
            expect_enum(
                operands.get("dialect"),
                &child(&operands_at, "dialect"),
                &["ecma-262"],
                "the pattern dialect",
                f,
            );
        }
        "enumValues" => {
            forbid_extra(operands, &operands_at, &["values"], f);
            require_members(operands, &operands_at, &["values"], f);
            if let Some(values) = operands.get("values") {
                let values_at = child(&operands_at, "values");
                if expect_array(values, &values_at, "enum values", f) {
                    let items = values.as_array().unwrap_or(&[]);
                    if items.is_empty() {
                        f.push(&values_at, "enumValues carries at least one value");
                    }
                    if has_duplicate_values(items) {
                        f.push(&values_at, "enumValues entries are unique");
                    }
                    for (position, value) in items.iter().enumerate() {
                        if !matches!(value, Json::Str(_) | Json::Number(_) | Json::Bool(_)) {
                            f.push(
                                &index(&values_at, position),
                                "an enum value is a string, a number or a boolean",
                            );
                        }
                    }
                }
            }
        }
        "notEnumValues" => {
            forbid_extra(operands, &operands_at, &["values"], f);
            require_members(operands, &operands_at, &["values"], f);
            if let Some(values) = operands.get("values") {
                let values_at = child(&operands_at, "values");
                if expect_array(values, &values_at, "excluded enum values", f) {
                    let items = values.as_array().unwrap_or(&[]);
                    if items.is_empty() {
                        f.push(&values_at, "notEnumValues carries at least one value");
                    }
                    if has_duplicate_values(items) {
                        f.push(&values_at, "notEnumValues entries are unique");
                    }
                    for (position, value) in items.iter().enumerate() {
                        if !matches!(value, Json::Str(_) | Json::Number(_) | Json::Bool(_)) {
                            f.push(
                                &index(&values_at, position),
                                "an excluded enum value is a string, a number or a boolean",
                            );
                        }
                    }
                }
            }
        }
        "nonEmpty" | "unique" => {
            forbid_extra(operands, &operands_at, &[], f);
        }
        "format" => {
            forbid_extra(operands, &operands_at, &["name"], f);
            require_members(operands, &operands_at, &["name"], f);
            expect_shape(
                operands.get("name"),
                &child(&operands_at, "name"),
                is_namespaced_name,
                "a format name is <ns>:<name>",
                f,
            );
        }
        other => {
            f.push(
                at,
                format!("the constraint keyword vocabulary is closed and {other} is not a member"),
            );
        }
    }
}

// ---------------------------------------------------------------------------
// package-manifest.schema.json
// ---------------------------------------------------------------------------

const MANIFEST_MEMBERS: &[&str] = &[
    "contractVersion",
    "package",
    "schemaDialect",
    "sourceRoots",
    "exports",
    "imports",
    "profiles",
    "targets",
    "mappings",
    "extensions",
];

/// An array of non-empty strings, with the `minItems` and `uniqueItems` the
/// published schema states for it.
fn string_array(value: Option<&Json>, at: &str, min_items: usize, unique: bool, f: &mut Findings) {
    let Some(values) = value else { return };
    if !expect_array(values, at, "a list of strings", f) {
        return;
    }
    let items = values.as_array().unwrap_or(&[]);
    if items.len() < min_items {
        f.push(at, "a list carries at least one entry");
    }
    for (position, item) in items.iter().enumerate() {
        expect_string(Some(item), &index(at, position), 1, "an entry", f);
    }
    if unique && has_duplicate_strings(items) {
        f.push(at, "entries are unique");
    }
}

/// An array of identities that repeats none.
fn unique_identities(value: Option<&Json>, at: &str, f: &mut Findings) {
    identity_array(value, at, f);
    if let Some(items) = value.and_then(Json::as_array) {
        if has_duplicate_strings(items) {
            f.push(at, "entries are unique");
        }
    }
}

#[implements("FR-068-AC-49", "FR-068-AC-50")]
fn package_manifest(manifest: &Json, at: &str, f: &mut Findings) {
    if !expect_object(manifest, at, "a package manifest", f) {
        return;
    }
    require_members(manifest, at, MANIFEST_MEMBERS, f);
    forbid_extra(manifest, at, MANIFEST_MEMBERS, f);
    expect_enum(
        manifest.get("contractVersion"),
        &child(at, "contractVersion"),
        &["1.0.0"],
        "a manifest contractVersion",
        f,
    );
    expect_enum(
        manifest.get("schemaDialect"),
        &child(at, "schemaDialect"),
        &["https://json-schema.org/draft/2020-12/schema"],
        "a manifest schemaDialect",
        f,
    );
    if let Some(package) = manifest.get("package") {
        let package_at = child(at, "package");
        if expect_object(package, &package_at, "a manifest package", f) {
            require_members(package, &package_at, &["identity", "version"], f);
            forbid_extra(package, &package_at, &["identity", "version"], f);
            expect_shape(
                package.get("identity"),
                &child(&package_at, "identity"),
                is_package_identity,
                "a package identity is <owner>/<name/path>",
                f,
            );
            expect_shape(
                package.get("version"),
                &child(&package_at, "version"),
                is_semver,
                "a version is SemVer",
                f,
            );
        }
    }
    string_array(
        manifest.get("sourceRoots"),
        &child(at, "sourceRoots"),
        1,
        true,
        f,
    );
    unique_identities(manifest.get("mappings"), &child(at, "mappings"), f);
    if let Some(exports) = manifest.get("exports") {
        let exports_at = child(at, "exports");
        if expect_array(exports, &exports_at, "exports", f) {
            for (position, export) in exports.as_array().unwrap_or(&[]).iter().enumerate() {
                let export_at = index(&exports_at, position);
                if !expect_object(export, &export_at, "an export", f) {
                    continue;
                }
                let members = &["name", "typeIdentity", "visibility"];
                require_members(export, &export_at, members, f);
                forbid_extra(export, &export_at, members, f);
                expect_string(
                    export.get("name"),
                    &child(&export_at, "name"),
                    1,
                    "a name",
                    f,
                );
                expect_shape(
                    export.get("typeIdentity"),
                    &child(&export_at, "typeIdentity"),
                    is_semantic_identity,
                    "an identity is ix://<owner>/<name>",
                    f,
                );
                expect_enum(
                    export.get("visibility"),
                    &child(&export_at, "visibility"),
                    &["public", "private"],
                    "visibility",
                    f,
                );
            }
        }
    }
    if let Some(imports) = manifest.get("imports") {
        let imports_at = child(at, "imports");
        if expect_array(imports, &imports_at, "imports", f) {
            for (position, import) in imports.as_array().unwrap_or(&[]).iter().enumerate() {
                let import_at = index(&imports_at, position);
                if !expect_object(import, &import_at, "an import", f) {
                    continue;
                }
                let members = &[
                    "packageIdentity",
                    "versionConstraint",
                    "exports",
                    "capabilities",
                ];
                require_members(import, &import_at, members, f);
                forbid_extra(import, &import_at, members, f);
                expect_shape(
                    import.get("packageIdentity"),
                    &child(&import_at, "packageIdentity"),
                    is_package_identity,
                    "a package identity is <owner>/<name/path>",
                    f,
                );
                expect_string(
                    import.get("versionConstraint"),
                    &child(&import_at, "versionConstraint"),
                    1,
                    "a version constraint",
                    f,
                );
                for name in ["exports", "capabilities"] {
                    string_array(import.get(name), &child(&import_at, name), 0, true, f);
                }
            }
        }
    }
    if let Some(profiles) = manifest.get("profiles") {
        let profiles_at = child(at, "profiles");
        if expect_array(profiles, &profiles_at, "profiles", f) {
            for (position, profile) in profiles.as_array().unwrap_or(&[]).iter().enumerate() {
                let profile_at = index(&profiles_at, position);
                if !expect_object(profile, &profile_at, "a named profile", f) {
                    continue;
                }
                let members = &[
                    "name",
                    "version",
                    "exports",
                    "targets",
                    "mappings",
                    "options",
                    "compatibilityPosture",
                ];
                require_members(profile, &profile_at, members, f);
                forbid_extra(profile, &profile_at, members, f);
                expect_enum(
                    profile.get("compatibilityPosture"),
                    &child(&profile_at, "compatibilityPosture"),
                    &["strict", "additive", "declared-lossy"],
                    "a compatibility posture",
                    f,
                );
                expect_shape(
                    profile.get("version"),
                    &child(&profile_at, "version"),
                    is_semver,
                    "a version is SemVer",
                    f,
                );
                manifest_targets(profile.get("targets"), &child(&profile_at, "targets"), f);
                expect_string(
                    profile.get("name"),
                    &child(&profile_at, "name"),
                    1,
                    "a profile name",
                    f,
                );
                string_array(
                    profile.get("exports"),
                    &child(&profile_at, "exports"),
                    0,
                    true,
                    f,
                );
                unique_identities(profile.get("mappings"), &child(&profile_at, "mappings"), f);
                if let Some(options) = profile.get("options") {
                    expect_object(
                        options,
                        &child(&profile_at, "options"),
                        "profile options",
                        f,
                    );
                }
            }
        }
    }
    manifest_targets(manifest.get("targets"), &child(at, "targets"), f);
    if let Some(extensions) = manifest.get("extensions") {
        extension_array(extensions, &child(at, "extensions"), f);
    }
}

fn manifest_targets(targets: Option<&Json>, at: &str, f: &mut Findings) {
    let targets = match targets {
        Some(targets) => targets,
        None => return,
    };
    if !expect_array(targets, at, "targets", f) {
        return;
    }
    let entries = targets.as_array().unwrap_or(&[]);
    if has_duplicate_strings(entries) {
        f.push(at, "targets are unique");
    }
    for (position, target) in entries.iter().enumerate() {
        match target.as_str() {
            Some(text) if TARGETS.contains(&text) || REPRESENTATION_FORMATS.contains(&text) => {}
            _ => f.push(
                &index(at, position),
                "a manifest target is a generated target or a representation format",
            ),
        }
    }
}

// ---------------------------------------------------------------------------
// conformance/schema/package-graph.schema.json
// ---------------------------------------------------------------------------

const GRAPH_MEMBERS: &[&str] = &["rootPackage", "packages"];

fn package_graph(graph: &Json, at: &str, f: &mut Findings) {
    if !expect_object(graph, at, "a resolved package graph", f) {
        return;
    }
    require_members(graph, at, &["rootPackage", "packages"], f);
    forbid_extra(graph, at, GRAPH_MEMBERS, f);
    expect_shape(
        graph.get("rootPackage"),
        &child(at, "rootPackage"),
        is_package_identity,
        "a package identity is <owner>/<name/path>",
        f,
    );
    if let Some(packages) = graph.get("packages") {
        let packages_at = child(at, "packages");
        if expect_array(packages, &packages_at, "packages", f) {
            let mut root_count = 0;
            let mut previous_identity: Option<&str> = None;
            for (position, package) in packages.as_array().unwrap_or(&[]).iter().enumerate() {
                let package_at = index(&packages_at, position);
                if !expect_object(package, &package_at, "a resolved package", f) {
                    continue;
                }
                if let Some(identity) = package.get("identity").and_then(Json::as_str) {
                    if graph.get("rootPackage").and_then(Json::as_str) == Some(identity) {
                        root_count += 1;
                    }
                    if previous_identity.is_some_and(|previous| previous >= identity) {
                        f.rule(
                            &child(&package_at, "identity"),
                            "package identities must increase",
                        );
                    }
                    previous_identity = Some(identity);
                }
                let members = &["identity", "version", "imports", "exports"];
                require_members(package, &package_at, members, f);
                forbid_extra(package, &package_at, members, f);
                expect_shape(
                    package.get("identity"),
                    &child(&package_at, "identity"),
                    is_package_identity,
                    "a package identity is <owner>/<name/path>",
                    f,
                );
                expect_shape(
                    package.get("version"),
                    &child(&package_at, "version"),
                    is_semver,
                    "a version is SemVer",
                    f,
                );
                for (name, shape) in [
                    ("imports", is_package_identity as fn(&str) -> bool),
                    ("exports", is_semantic_identity as fn(&str) -> bool),
                ] {
                    let values_at = child(&package_at, name);
                    if let Some(values) = package.get(name) {
                        if expect_array(values, &values_at, name, f) {
                            let mut previous: Option<&str> = None;
                            for (item, value) in values.as_array().unwrap_or(&[]).iter().enumerate()
                            {
                                if let Some(identity) = value.as_str() {
                                    if previous.is_some_and(|prior| prior >= identity) {
                                        f.rule(
                                            &index(&values_at, item),
                                            format!("{name} must increase by identity"),
                                        );
                                    }
                                    previous = Some(identity);
                                }
                                expect_shape(
                                    Some(value),
                                    &index(&values_at, item),
                                    shape,
                                    "an import or export identity",
                                    f,
                                );
                            }
                            if has_duplicate_strings(values.as_array().unwrap_or(&[])) {
                                f.push(&values_at, format!("{name} are unique"));
                            }
                        }
                    }
                }
            }
            if graph.get("rootPackage").and_then(Json::as_str).is_some() && root_count != 1 {
                f.rule(
                    &child(at, "rootPackage"),
                    "root package must appear exactly once",
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// profile.schema.json
// ---------------------------------------------------------------------------

const PROFILE_MEMBERS: &[&str] = &[
    "contractVersion",
    "identity",
    "version",
    "authority",
    "editDirection",
    "roundTrip",
    "unknownPolicy",
    "allowedOmissions",
    "enrichment",
    "materializationLifetime",
    "options",
    "extensions",
];

#[implements("FR-068-AC-50")]
fn profile_schema(profile: &Json, at: &str, f: &mut Findings) {
    if !expect_object(profile, at, "a profile", f) {
        return;
    }
    require_members(
        profile,
        at,
        &[
            "contractVersion",
            "identity",
            "version",
            "authority",
            "editDirection",
            "roundTrip",
            "unknownPolicy",
            "allowedOmissions",
            "enrichment",
            "materializationLifetime",
        ],
        f,
    );
    forbid_extra(profile, at, PROFILE_MEMBERS, f);
    expect_enum(
        profile.get("contractVersion"),
        &child(at, "contractVersion"),
        &["1.0.0"],
        "a profile contractVersion",
        f,
    );
    expect_shape(
        profile.get("identity"),
        &child(at, "identity"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_shape(
        profile.get("version"),
        &child(at, "version"),
        is_semver,
        "a version is SemVer",
        f,
    );
    expect_enum(
        profile.get("authority"),
        &child(at, "authority"),
        &[
            "semantic-source",
            "authored-representation",
            "runtime-store",
            "derived-projection",
            "compatibility-bridge",
        ],
        "a profile authority",
        f,
    );
    expect_enum(
        profile.get("editDirection"),
        &child(at, "editDirection"),
        &["read-only", "write-only", "bidirectional"],
        "an edit direction",
        f,
    );
    expect_enum(
        profile.get("roundTrip"),
        &child(at, "roundTrip"),
        PRESERVATIONS,
        "a round trip",
        f,
    );
    expect_enum(
        profile.get("unknownPolicy"),
        &child(at, "unknownPolicy"),
        UNKNOWN_POLICIES,
        "the unknown policy vocabulary",
        f,
    );
    expect_enum(
        profile.get("materializationLifetime"),
        &child(at, "materializationLifetime"),
        &["request", "run", "session", "durable"],
        "a materialization lifetime",
        f,
    );
    expect_bool(
        profile.get("enrichment"),
        &child(at, "enrichment"),
        "enrichment",
        f,
    );
    unique_identities(
        profile.get("allowedOmissions"),
        &child(at, "allowedOmissions"),
        f,
    );
    if let Some(options) = profile.get("options") {
        expect_object(options, &child(at, "options"), "profile options", f);
    }
    if let Some(extensions) = profile.get("extensions") {
        extension_array(extensions, &child(at, "extensions"), f);
    }
}

fn identity_array(values: Option<&Json>, at: &str, f: &mut Findings) {
    let values = match values {
        Some(values) => values,
        None => return,
    };
    if !expect_array(values, at, "an identity list", f) {
        return;
    }
    for (position, value) in values.as_array().unwrap_or(&[]).iter().enumerate() {
        expect_shape(
            Some(value),
            &index(at, position),
            is_semantic_identity,
            "an identity is ix://<owner>/<name>",
            f,
        );
    }
}

// ---------------------------------------------------------------------------
// mapping.schema.json
// ---------------------------------------------------------------------------

const MAPPING_MEMBERS: &[&str] = &[
    "contractVersion",
    "identity",
    "version",
    "sourceType",
    "targetType",
    "representation",
    "correspondences",
    "transformation",
];

fn mapping_schema(mapping: &Json, at: &str, f: &mut Findings) {
    if !expect_object(mapping, at, "a mapping", f) {
        return;
    }
    require_members(mapping, at, MAPPING_MEMBERS, f);
    forbid_extra(mapping, at, MAPPING_MEMBERS, f);
    expect_enum(
        mapping.get("contractVersion"),
        &child(at, "contractVersion"),
        &["1.0.0"],
        "a mapping contractVersion",
        f,
    );
    for name in ["identity", "sourceType", "targetType"] {
        expect_shape(
            mapping.get(name),
            &child(at, name),
            is_semantic_identity,
            "an identity is ix://<owner>/<name>",
            f,
        );
    }
    expect_shape(
        mapping.get("version"),
        &child(at, "version"),
        is_semver,
        "a version is SemVer",
        f,
    );
    expect_string(
        mapping.get("representation"),
        &child(at, "representation"),
        1,
        "a representation",
        f,
    );
    if let Some(correspondences) = mapping.get("correspondences") {
        let correspondences_at = child(at, "correspondences");
        if expect_array(correspondences, &correspondences_at, "correspondences", f) {
            let items = correspondences.as_array().unwrap_or(&[]);
            if items.is_empty() {
                f.push(
                    &correspondences_at,
                    "a mapping carries at least one correspondence",
                );
            }
            for (position, correspondence) in items.iter().enumerate() {
                let correspondence_at = index(&correspondences_at, position);
                if !expect_object(correspondence, &correspondence_at, "a correspondence", f) {
                    continue;
                }
                let members = &["sourceIdentity", "targetLocus"];
                require_members(correspondence, &correspondence_at, members, f);
                forbid_extra(correspondence, &correspondence_at, members, f);
                expect_shape(
                    correspondence.get("sourceIdentity"),
                    &child(&correspondence_at, "sourceIdentity"),
                    is_semantic_identity,
                    "an identity is ix://<owner>/<name>",
                    f,
                );
                expect_string(
                    correspondence.get("targetLocus"),
                    &child(&correspondence_at, "targetLocus"),
                    1,
                    "a target locus",
                    f,
                );
            }
        }
    }
    if let Some(transformation) = mapping.get("transformation") {
        transformation_schema(transformation, &child(at, "transformation"), f);
    }
}

const TRANSFORMATION_MEMBERS: &[&str] = &[
    "kind",
    "purity",
    "deterministic",
    "externalReads",
    "externalWrites",
    "failureStates",
    "retryIdempotent",
    "preservation",
    "omittedIdentities",
    "getPutLaws",
    "conflictPolicy",
    "groupingKeys",
    "window",
    "ordering",
    "lateDataPolicy",
    "aggregateSemantics",
    "provenanceSources",
    "lifetime",
    "encoding",
    "decodePolicy",
    "selectedIdentities",
    "sourceLoci",
    "presentationMediaType",
];

#[implements("FR-022-AC-7", "FR-022-AC-8", "FR-022-AC-9")]
fn transformation_schema(transformation: &Json, at: &str, f: &mut Findings) {
    if !expect_object(transformation, at, "a transformation", f) {
        return;
    }
    let required = &[
        "kind",
        "purity",
        "deterministic",
        "externalReads",
        "externalWrites",
        "failureStates",
        "retryIdempotent",
    ];
    require_members(transformation, at, required, f);
    forbid_extra(transformation, at, TRANSFORMATION_MEMBERS, f);
    expect_enum(
        transformation.get("kind"),
        &child(at, "kind"),
        &[
            "codec",
            "lens",
            "projection",
            "extraction",
            "rendering",
            "aggregation",
            "enrichment",
            "materialization",
        ],
        "a transformation kind",
        f,
    );
    expect_enum(
        transformation.get("purity"),
        &child(at, "purity"),
        &["pure", "effectful"],
        "a transformation purity",
        f,
    );
    expect_bool(
        transformation.get("deterministic"),
        &child(at, "deterministic"),
        "deterministic",
        f,
    );
    expect_bool(
        transformation.get("retryIdempotent"),
        &child(at, "retryIdempotent"),
        "retryIdempotent",
        f,
    );
    if let Some(states) = transformation.get("failureStates") {
        let states_at = child(at, "failureStates");
        if expect_array(states, &states_at, "failureStates", f) {
            for (position, state) in states.as_array().unwrap_or(&[]).iter().enumerate() {
                expect_enum(
                    Some(state),
                    &index(&states_at, position),
                    RESULT_STATES,
                    "a result state",
                    f,
                );
            }
        }
    }
    for name in [
        "externalReads",
        "externalWrites",
        "omittedIdentities",
        "provenanceSources",
        "groupingKeys",
        "selectedIdentities",
    ] {
        identity_array(transformation.get(name), &child(at, name), f);
    }
    for name in ["omittedIdentities", "selectedIdentities", "failureStates"] {
        if let Some(items) = transformation.get(name).and_then(Json::as_array) {
            if has_duplicate_strings(items) {
                f.push(&child(at, name), "entries are unique");
            }
        }
    }
    if transformation
        .get("selectedIdentities")
        .and_then(Json::as_array)
        .is_some_and(<[Json]>::is_empty)
    {
        f.push(
            &child(at, "selectedIdentities"),
            "at least one identity is selected",
        );
    }
    string_array(
        transformation.get("sourceLoci"),
        &child(at, "sourceLoci"),
        1,
        true,
        f,
    );
    for name in [
        "window",
        "ordering",
        "aggregateSemantics",
        "encoding",
        "presentationMediaType",
    ] {
        expect_string(
            transformation.get(name),
            &child(at, name),
            1,
            "a text member",
            f,
        );
    }
    expect_enum(
        transformation.get("conflictPolicy"),
        &child(at, "conflictPolicy"),
        &["reject", "source-wins", "target-wins", "merge"],
        "a conflict policy",
        f,
    );
    expect_enum(
        transformation.get("lateDataPolicy"),
        &child(at, "lateDataPolicy"),
        &["reject", "revise", "side-output"],
        "a late data policy",
        f,
    );
    expect_enum(
        transformation.get("lifetime"),
        &child(at, "lifetime"),
        &["request", "run", "session", "durable"],
        "a lifetime",
        f,
    );
    expect_enum(
        transformation.get("decodePolicy"),
        &child(at, "decodePolicy"),
        &["strict", "preserve-unknown"],
        "a decode policy",
        f,
    );
    if let Some(laws) = transformation.get("getPutLaws") {
        let laws_at = child(at, "getPutLaws");
        if expect_array(laws, &laws_at, "getPutLaws", f) {
            let items = laws.as_array().unwrap_or(&[]);
            for (position, law) in items.iter().enumerate() {
                expect_enum(
                    Some(law),
                    &index(&laws_at, position),
                    &["get-put", "put-get", "put-put"],
                    "a lens law",
                    f,
                );
            }
            if has_duplicate_strings(items) {
                f.push(&laws_at, "laws are unique");
            }
        }
    }
    expect_enum(
        transformation.get("preservation"),
        &child(at, "preservation"),
        PRESERVATIONS,
        "a preservation",
        f,
    );
    let kind = transformation
        .get("kind")
        .and_then(Json::as_str)
        .unwrap_or("");
    let obliged: &[&str] = match kind {
        "codec" => &["encoding", "decodePolicy"],
        "lens" => &["getPutLaws", "conflictPolicy"],
        "projection" => &["selectedIdentities", "preservation"],
        "extraction" => &["sourceLoci", "preservation"],
        "rendering" => &["presentationMediaType", "preservation"],
        "aggregation" => &[
            "groupingKeys",
            "window",
            "ordering",
            "lateDataPolicy",
            "aggregateSemantics",
        ],
        "enrichment" => &["provenanceSources"],
        "materialization" => &["lifetime"],
        _ => &[],
    };
    require_members(transformation, at, obliged, f);
    // A conditional on `purity` holds when `purity` is absent.
    let purity = transformation.get("purity");
    let applies = |name: &str| purity.is_none() || purity.and_then(Json::as_str) == Some(name);
    if applies("effectful") {
        require_members(transformation, at, &["provenanceSources"], f);
        let lacks_entries = |name: &str| {
            transformation
                .get(name)
                .is_some_and(|value| value.as_array().is_none_or(<[Json]>::is_empty))
        };
        if lacks_entries("provenanceSources") {
            f.push(
                &child(at, "provenanceSources"),
                "an effectful transformation names at least one provenance source",
            );
        }
        if lacks_entries("externalReads") && lacks_entries("externalWrites") {
            f.push(
                at,
                "an effectful transformation declares an external read or write",
            );
        }
    }
    if applies("pure") {
        for name in ["externalReads", "externalWrites"] {
            if transformation
                .get(name)
                .and_then(Json::as_array)
                .is_some_and(|identities| !identities.is_empty())
            {
                f.push(
                    &child(at, name),
                    "a pure transformation declares no external reads or writes",
                );
            }
        }
    }
    if transformation.get("preservation").and_then(Json::as_str) == Some("declared-lossy") {
        require_members(transformation, at, &["omittedIdentities"], f);
    }
}

// ---------------------------------------------------------------------------
// consumer-policy.schema.json
// ---------------------------------------------------------------------------

const POLICY_MEMBERS: &[&str] = &[
    "contractVersion",
    "consumer",
    "mode",
    "exports",
    "unknownModules",
    "unknownExtensions",
    "identityPlanes",
];

#[implements("FR-068-AC-46")]
fn consumer_policy(policy: &Json, at: &str, f: &mut Findings) {
    if !expect_object(policy, at, "a consumer policy", f) {
        return;
    }
    require_members(policy, at, POLICY_MEMBERS, f);
    forbid_extra(policy, at, POLICY_MEMBERS, f);
    expect_enum(
        policy.get("contractVersion"),
        &child(at, "contractVersion"),
        &["1.0.0"],
        "a consumer policy contractVersion",
        f,
    );
    expect_shape(
        policy.get("consumer"),
        &child(at, "consumer"),
        is_semantic_identity,
        "an identity is ix://<owner>/<name>",
        f,
    );
    expect_enum(
        policy.get("mode"),
        &child(at, "mode"),
        &["dynamic", "generated"],
        "a consumer mode",
        f,
    );
    for name in ["unknownModules", "unknownExtensions"] {
        expect_enum(
            policy.get(name),
            &child(at, name),
            UNKNOWN_POLICIES,
            "the unknown policy vocabulary",
            f,
        );
    }
    unique_identities(policy.get("exports"), &child(at, "exports"), f);
    if let Some(planes) = policy.get("identityPlanes") {
        let planes_at = child(at, "identityPlanes");
        if expect_array(planes, &planes_at, "identityPlanes", f) {
            let items = planes.as_array().unwrap_or(&[]);
            if items.len() != 6 || has_duplicate_strings(items) {
                f.push(&planes_at, "the six identity planes are named exactly once");
            }
            for (position, plane) in items.iter().enumerate() {
                expect_enum(
                    Some(plane),
                    &index(&planes_at, position),
                    &[
                        "package",
                        "type",
                        "field",
                        "profile",
                        "mapping",
                        "fingerprint",
                    ],
                    "an identity plane",
                    f,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ix_trace_rs::trace;

    use super::{Findings, decide, is_clause_language, is_package_identity, transformation_schema};
    use crate::json::parse;

    const PACKAGE_IDENTITY_PATTERN: &str =
        "^[a-z0-9][a-z0-9._-]*/[a-z0-9][a-z0-9._-]*(/[a-z0-9][a-z0-9._-]*)*$";
    const COMMON_V2: &str = include_str!("../../../schema/semantic/v2/common.schema.json");
    const MODULE_MANIFEST_V2: &str =
        include_str!("../../../schema/semantic/v2/module-manifest.schema.json");
    const IDENTITY_IR: &str =
        include_str!("../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json");

    /// A package identity keeps the existing owner/name shape and permits a
    /// hierarchy below the owner, with each segment using the same grammar.
    #[test]
    #[trace("TC-2685", "FR-021-AC-8")]
    fn package_identity_accepts_single_and_hierarchical_names() {
        for schema in [COMMON_V2, MODULE_MANIFEST_V2] {
            assert!(schema.contains(PACKAGE_IDENTITY_PATTERN));
        }
        for identity in [
            "agent-ix/semantic-core",
            "example/qsl-5114/hanoi",
            "a.b_c-2/2.name/path_part/end-3",
        ] {
            assert!(is_package_identity(identity), "{identity}");
        }
    }

    /// Every package name path segment is required and follows the lowercase
    /// package segment grammar.
    #[test]
    #[trace("TC-2686", "FR-021-AC-8")]
    fn package_identity_refuses_malformed_segments() {
        for schema in [COMMON_V2, MODULE_MANIFEST_V2] {
            assert!(schema.contains(PACKAGE_IDENTITY_PATTERN));
        }
        for identity in [
            "agent-ix/semantic-core/",
            "agent-ix//semantic-core",
            "agent-ix/semantic//core",
            "agent-ix/Semantic-core",
            "Agent-ix/semantic-core",
            "agent-ix/semantic core",
            "agent-ix/semantic/core/",
            "agent-ix",
            "/semantic-core",
        ] {
            assert!(!is_package_identity(identity), "{identity}");
        }
    }

    #[test]
    #[trace("TC-2690", "FR-021-AC-8")]
    fn decide_accepts_hierarchical_package_identity_and_refuses_malformed_one() {
        let hierarchical = IDENTITY_IR
            .replace("agent-ix/orders", "example/qsl-5114/hanoi")
            .replace(
                "agent-ix/spec-objects-business",
                "example/qsl-5114/business",
            );
        let bundle = parse(&format!(r#"{{"ir":{hierarchical}}}"#)).expect("bundle");
        assert!(decide(&bundle).is_empty());

        let malformed_package = IDENTITY_IR.replace("agent-ix/orders", "example//hanoi");
        let bundle = parse(&format!(r#"{{"ir":{malformed_package}}}"#)).expect("bundle");
        assert!(decide(&bundle).iter().any(|diagnostic| {
            diagnostic.code == super::SCHEMA_VIOLATION
                && diagnostic.pointer == "/ir/package/identity"
        }));

        let malformed = IDENTITY_IR
            .replace("agent-ix/orders", "example/qsl-5114/hanoi")
            .replace("agent-ix/spec-objects-business", "example//business");
        let bundle = parse(&format!(r#"{{"ir":{malformed}}}"#)).expect("bundle");
        let diagnostics = decide(&bundle);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == super::SCHEMA_VIOLATION
                && diagnostic.pointer == "/ir/constructs/0/kind/module"
        }));
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == super::SCHEMA_VIOLATION
                && diagnostic.pointer == "/ir/populations/0/kind/module"
        }));
    }

    /// Trace: FR-028-AC-5
    #[test]
    fn tc_214_accepts_the_core_clause_languages() {
        for language in ["filament", "ocl", "sysml", "fretish"] {
            assert!(is_clause_language(language), "{language}");
        }
    }

    /// Trace: FR-028-AC-6
    #[test]
    fn tc_215_accepts_a_namespaced_clause_language() {
        assert!(is_clause_language("acme:tla"));
    }

    /// Trace: FR-028-AC-6
    #[test]
    fn tc_215_refuses_a_bare_unknown_an_uppercase_and_an_empty_name() {
        for language in [
            "quire", "fsl", "Filament", "QUIRE", "", "tla", "OCL", "acme:",
        ] {
            assert!(!is_clause_language(language), "{language}");
        }
    }

    /// Only a location that is a strict path prefix of another is dropped:
    /// siblings at any depth, a name that begins with another's and equal
    /// locations are kept (once).
    #[test]
    #[trace("TC-2042", "FR-068-AC-46")]
    fn deepest_drops_only_a_strict_path_prefix() {
        let table: &[(&str, &[&str], &[&str])] = &[
            ("nested", &["/ir/a", "/ir/a/b"], &["/ir/a/b"]),
            (
                "siblings at different depths",
                &[
                    "/ir/types/9/origin/source/startLine",
                    "/ir/types/9/clauses/2/origin/source/startLine",
                ],
                &[
                    "/ir/types/9/origin/source/startLine",
                    "/ir/types/9/clauses/2/origin/source/startLine",
                ],
            ),
            (
                "siblings at equal depth",
                &["/ir/a/x", "/ir/a/y"],
                &["/ir/a/x", "/ir/a/y"],
            ),
            (
                "a name that begins with another name is not a prefix",
                &["/ir/types/1", "/ir/types/10"],
                &["/ir/types/1", "/ir/types/10"],
            ),
            (
                "a name that begins with another name plus a lower byte",
                &["/ir/a", "/ir/a-b", "/ir/a/c"],
                &["/ir/a-b", "/ir/a/c"],
            ),
            (
                "an equal location is reported once",
                &["/ir/a", "/ir/a"],
                &["/ir/a"],
            ),
            (
                "the root yields to any location",
                &["", "/ir/a"],
                &["/ir/a"],
            ),
            ("no location", &[], &[]),
        ];
        for (name, pointers, expected) in table {
            let mut findings = Findings::new();
            for pointer in *pointers {
                findings.push(pointer, "m");
            }
            let found: Vec<String> = findings
                .deepest()
                .into_iter()
                .map(|finding| finding.pointer)
                .collect();
            assert_eq!(found, *expected, "{name}");
        }
    }

    /// A pure transformation declares neither external reads nor external
    /// writes; an effectful one may.
    #[test]
    #[trace("TC-2093", "FR-022-AC-7")]
    fn a_pure_transformation_declares_no_external_access() {
        let table: &[(&str, &str, &str, &str, &[&str])] = &[
            (
                "pure with a read",
                "pure",
                r#"["ix://a/b"]"#,
                "[]",
                &["/mappings/0/transformation/externalReads"],
            ),
            (
                "pure with a write",
                "pure",
                "[]",
                r#"["ix://a/b"]"#,
                &["/mappings/0/transformation/externalWrites"],
            ),
            ("pure with neither", "pure", "[]", "[]", &[]),
            (
                "effectful with a read",
                "effectful",
                r#"["ix://a/b"]"#,
                "[]",
                &[],
            ),
        ];
        for (name, purity, reads, writes, expected) in table {
            let transformation = parse(&format!(
                r#"{{"kind":"codec","purity":"{purity}","deterministic":true,"externalReads":{reads},"externalWrites":{writes},"failureStates":[],"retryIdempotent":true,"preservation":"byte-lossless","encoding":"utf-8","decodePolicy":"strict","provenanceSources":["ix://a/p"]}}"#
            ))
            .expect("a transformation");
            let mut findings = Findings::new();
            transformation_schema(&transformation, "/mappings/0/transformation", &mut findings);
            let found: Vec<String> = findings
                .deepest()
                .into_iter()
                .map(|finding| finding.pointer)
                .collect();
            assert_eq!(found, *expected, "{name}");
        }
    }

    /// A pure transformation that declares both external reads and external
    /// writes is refused; which sites are reported is not pinned here.
    #[test]
    #[trace("TC-2093", "FR-022-AC-7")]
    fn a_pure_transformation_with_reads_and_writes_is_refused() {
        let transformation = parse(
            r#"{"kind":"codec","purity":"pure","deterministic":true,"externalReads":["ix://a/b"],"externalWrites":["ix://a/c"],"failureStates":[],"retryIdempotent":true,"preservation":"byte-lossless","encoding":"utf-8","decodePolicy":"strict"}"#,
        )
        .expect("a transformation");
        let mut findings = Findings::new();
        transformation_schema(&transformation, "/mappings/0/transformation", &mut findings);
        let found = findings.deepest();
        assert!(!found.is_empty());
        assert!(found
            .iter()
            .all(|finding| finding.pointer.starts_with("/mappings/0/transformation")));
    }
}
