//! Reproducible assurance for the native Rust/Serde backend.

use agent_ix_semantic_compiler::{
    read_ir, rust_serde,
    targets::{generate_target, Generation, State, Target},
    ImportedExports,
};
use agent_ix_semantic_ir::json::{parse, Json};
use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Command,
};

#[path = "mapping_outcomes/table.rs"]
mod table;

const CORE: &str = include_str!("../../../conformance/bases/core-2-0.json");
const REQUEST: &str = include_str!("../../../fixtures/semantic/v1/positive/compiler-request.json");
const PROFILE: &str = include_str!("../../../fixtures/semantic/v1/positive/profile.json");
const SEED: u64 = 0x947f_0945_6482_13ca;
const DOCUMENTS: usize = 256;
const LOCALE_REPORT: &str = "derived identifiers: ";

const AXES: [(&str, bool, bool, bool, &str); 8] = [
    ("one", false, false, false, "crate::Text"),
    ("maybe_one", false, false, true, "Option<crate::Text>"),
    (
        "null_one",
        false,
        true,
        false,
        "crate::support::Nullable<crate::Text>",
    ),
    (
        "maybe_null_one",
        false,
        true,
        true,
        "Option<crate::support::Nullable<crate::Text>>",
    ),
    ("many", true, false, false, "Vec<crate::Text>"),
    ("maybe_many", true, false, true, "Option<Vec<crate::Text>>"),
    (
        "null_items",
        true,
        true,
        false,
        "crate::support::Nullable<Vec<crate::Text>>",
    ),
    (
        "maybe_null_items",
        true,
        true,
        true,
        "Option<crate::support::Nullable<Vec<crate::Text>>>",
    ),
];

fn samples() -> impl Iterator<Item = u64> {
    std::iter::successors(Some(SEED), |&state| {
        Some(
            state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1),
        )
    })
    .take(DOCUMENTS)
}

#[trace("FR-062-AC-13")]
#[test]
fn locale_does_not_change_seeded_identifier_derivation() {
    let names = |locale| {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "derive_seeded_names", "--ignored", "--nocapture"])
            .env("LANG", locale)
            .env_remove("LC_ALL")
            .env_remove("LC_CTYPE")
            .output()
            .unwrap();
        assert!(output.status.success(), "{locale}: {output:?}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        stderr
            .lines()
            .find_map(|line| line.strip_prefix(LOCALE_REPORT))
            .unwrap_or_else(|| panic!("{locale}: missing seeded identifier report"))
            .to_owned()
    };
    assert_eq!(names("C"), names("tr_TR.UTF-8"), "seed {SEED:#x}");
}

#[test]
#[ignore = "called with a chosen locale by locale_does_not_change_seeded_identifier_derivation"]
fn derive_seeded_names() {
    use rust_serde::names::{derive, NameCase};

    let authored = ["Istanbul", "İzmir", "ışık", "IndexOfİtem"];
    let mut names = Vec::new();
    for sample in samples() {
        let mut ir = document(sample);
        ir["types"][0]["displayName"] =
            format!("{}_{sample}", authored[sample as usize % 4]).into();
        for definition in ir["types"].as_array().unwrap() {
            let identity = definition["identity"].as_str().unwrap();
            let name = definition["displayName"].as_str().unwrap();
            for case in [NameCase::Pascal, NameCase::Snake, NameCase::Constant] {
                names.push(derive(name, identity, case).unwrap());
            }
        }
    }
    assert!(names.len() >= 3 * DOCUMENTS);
    eprintln!("{LOCALE_REPORT}{}", serde_json::to_string(&names).unwrap());
}

fn document(sample: u64) -> Value {
    let mut bundle: Value = serde_json::from_str(CORE).unwrap();
    let types = bundle["ir"]["types"].as_array_mut().unwrap();
    let text = types
        .iter_mut()
        .find(|node| node["displayName"] == "Text")
        .unwrap();
    text["constraints"][0]["operands"]["value"] = json!(1 + (sample >> 32) % 13);
    let node = types
        .iter_mut()
        .find(|node| node["displayName"] == "Node")
        .unwrap();
    let fields = node["fields"].as_array_mut().unwrap();
    let mut base = fields[0].clone();
    for (at, (name, collection, nullable, optional, _)) in AXES.iter().enumerate() {
        let mut field = base.clone();
        field["identity"] = json!(format!("ix://agent-ix/conformance/Node/{name}"));
        field["name"] = json!(name);
        field["nullable"] = json!(nullable);
        field["presence"] = json!(if *optional { "optional" } else { "required" });
        field["origin"]["source"]["startLine"] = json!(50 + at + (sample as usize & 0xff_ffff));
        field["multiplicity"]["lower"] = json!(u8::from(!optional));
        field["multiplicity"]["upper"] = json!(if *collection { 3 } else { 1 });
        fields.push(field);
    }
    base["identity"] = json!("ix://agent-ix/conformance/Node/recursive");
    base["name"] = json!("recursive");
    base["presence"] = json!("optional");
    base["typeRef"] = json!("ix://agent-ix/conformance/Node");
    base["multiplicity"]["lower"] = json!(0);
    fields.push(base);
    bundle["ir"].take()
}

fn generate(ir: Json) -> Generation {
    let mut envelope: Value = serde_json::from_str(REQUEST).unwrap();
    envelope["profile"] = serde_json::from_str(PROFILE).unwrap();
    envelope["mappings"] = json!([]);
    envelope["backend"] = rust_serde::backend();
    let mut envelope = parse(&envelope.to_string()).unwrap();
    let Json::Object(members) = &mut envelope else {
        unreachable!()
    };
    members.iter_mut().find(|(name, _)| name == "ir").unwrap().1 = ir;
    generate_target(Target::Rust, &envelope, |text, _| text.to_owned()).unwrap()
}

fn generate_value(ir: &Value) -> Generation {
    generate(parse(&ir.to_string()).unwrap())
}

fn artifact<'a>(generation: &'a Generation, path: &str) -> &'a str {
    &generation
        .files
        .iter()
        .find(|file| file.path == path)
        .unwrap()
        .text
}

fn reverse_object_keys(node: &mut Json) {
    if let Json::Object(members) = node {
        members.reverse();
        for (key, value) in members {
            // These members can hold opaque instance JSON whose spelling the
            // metadata contract preserves. Reverse the IR schema members only.
            if !matches!(key.as_str(), "value" | "payload" | "defaultValue") {
                reverse_object_keys(value);
            }
        }
    } else if let Json::Array(values) = node {
        for value in values {
            reverse_object_keys(value);
        }
    }
}

fn constrained_text(text: &str) -> Result<(), &'static str> {
    if text.contains("pub struct Text(String);") && text.contains("constraint/text-min-length") {
        return Ok(());
    }
    Err("ix://agent-ix/conformance/Text degraded: expected the constrained Text newtype")
}

#[trace("TC-1419", "FR-133-AC-2", "FR-133-AC-3", "FR-133-AC-7")]
#[trace("TC-659", "FR-055-AC-2")]
#[test]
fn prelude_names_keep_their_meaning_in_declarations_and_references() {
    let mut bundle: Value =
        serde_json::from_str(include_str!("../../../conformance/bases/minimal-2-0.json")).unwrap();
    let types = bundle["ir"]["types"].as_array_mut().unwrap();
    let scalar = types[0].clone();
    let field = types[1]["fields"][0].clone();
    let prelude = [
        "Box", "Vec", "Option", "Some", "None", "Result", "Ok", "Err",
    ];
    for name in prelude.into_iter().chain(["String", "bool", "type"]) {
        let mut local = scalar.clone();
        local["displayName"] = json!(name);
        local["identity"] = json!(format!("ix://agent-ix/conformance/{name}"));
        if name == "bool" {
            local["scalar"] = json!("boolean");
        }
        types.push(local);
    }
    for name in prelude {
        let mut reference = field.clone();
        reference["name"] = json!(name);
        reference["identity"] = json!(format!("ix://agent-ix/conformance/Leaf/{name}"));
        reference["typeRef"] = json!(format!("ix://agent-ix/conformance/{name}"));
        reference["presence"] = json!("optional");
        types[1]["fields"].as_array_mut().unwrap().push(reference);
    }
    let generation = generate_value(&bundle["ir"]);
    assert_eq!(
        generation.state,
        State::Success,
        "{:?}",
        generation.diagnostics
    );
    let leaf = artifact(&generation, "src/types/leaf.rs");
    for name in prelude {
        let path = format!("src/types/{}.rs", name.to_lowercase());
        let source = artifact(&generation, &path);
        assert!(source.contains(&format!("pub struct Conformance{name}(String);")));
        assert!(source.contains(&format!(
            "Semantic identity: ix://agent-ix/conformance/{name}."
        )));
        assert!(leaf.contains(&format!("Option<crate::Conformance{name}>")));
    }
    assert!(artifact(&generation, "src/types/string.rs")
        .contains("pub struct String(::std::string::String);"));
    assert!(artifact(&generation, "src/types/bool.rs").contains("pub struct Bool(bool);"));
    assert!(artifact(&generation, "src/types.rs").contains("pub mod r#type;"));
    assert!(artifact(&generation, "src/types/type.rs").contains("pub struct Type(String);"));
}

#[trace("TC-1420", "FR-133-AC-4")]
#[test]
fn a_taken_prelude_resolution_refuses_both_claimants() {
    let mut bundle: Value =
        serde_json::from_str(include_str!("../../../conformance/bases/minimal-2-0.json")).unwrap();
    let types = bundle["ir"]["types"].as_array_mut().unwrap();
    for name in ["Vec", "ConformanceVec"] {
        let mut local = types[0].clone();
        local["displayName"] = json!(name);
        local["identity"] = json!(format!("ix://agent-ix/conformance/{name}"));
        types.push(local);
    }
    let generation = generate_value(&bundle["ir"]);
    assert!(generation.files.is_empty());
    assert!(
        generation.diagnostics.iter().any(|issue| {
            issue.blocking
                && issue.code == "agent-ix.rust-backend.NAME_COLLISION"
                && issue.message.contains("ix://agent-ix/conformance/Vec")
                && issue
                    .message
                    .contains("ix://agent-ix/conformance/ConformanceVec")
        }),
        "{:?}",
        generation.diagnostics
    );
}

#[trace("TC-1357", "FR-055-AC-15")]
#[test]
fn published_support_scalars_reexport_native_types_and_keep_typed_fields() {
    let mut bundle: Value = serde_json::from_str(CORE).unwrap();
    let types = bundle["ir"]["types"].as_array_mut().unwrap();
    let textual = types
        .iter()
        .find(|node| node["displayName"] == "Text")
        .unwrap()
        .clone();
    let cases = [
        ("bytes", "Bytes", "Bytes"),
        ("date", "Date", "Date"),
        ("datetime", "DateTime", "DateTime"),
        ("duration", "Duration", "Duration"),
        ("uuid", "UUID", "Uuid"),
    ];
    for (scalar, display, rendered) in cases {
        let mut definition = textual.clone();
        let identity = format!("ix://agent-ix/conformance/{rendered}");
        definition["identity"] = json!(identity);
        definition["displayName"] = json!(display);
        definition["scalar"] = json!(scalar);
        definition["constraints"] = json!([]);
        types.push(definition);
        let node = types
            .iter_mut()
            .find(|node| node["displayName"] == "Node")
            .unwrap();
        let fields = node["fields"].as_array_mut().unwrap();
        let mut field = fields[0].clone();
        field["identity"] = json!(format!("ix://agent-ix/conformance/Node/{scalar}"));
        field["name"] = json!(scalar);
        field["typeRef"] = json!(identity);
        fields.push(field);
    }
    let projection = generate_value(&bundle["ir"]);
    assert_eq!(
        projection.state,
        State::Success,
        "{:?}",
        projection.diagnostics
    );
    let node = artifact(&projection, "src/types/node.rs");
    for (scalar, _, rendered) in cases {
        assert!(
            node.contains(&format!("pub {scalar}: crate::support::{rendered},")),
            "wrong support field type for {scalar}"
        );
        let identity = format!("ix://agent-ix/conformance/{rendered}");
        assert!(
            !projection
                .files
                .iter()
                .any(|file| file.path.starts_with("src/types/")
                    && file.semantic_identities.contains(&identity)),
            "redundant facade for {scalar}"
        );
    }
}

#[trace("TC-728", "FR-062-AC-11", "FR-062-AC-12")]
#[test]
#[ignore = "run with make rust-deep"]
fn seeded_documents_preserve_native_representation_and_emission() {
    eprintln!("Rust/Serde property seed {SEED:#018x}, {DOCUMENTS} documents");
    for (at, sample) in samples().enumerate() {
        let document = document(sample);
        let ir = parse(&document.to_string()).unwrap();
        let generated = generate(ir.clone());
        let context = || format!("seed {SEED:#018x}, document {at}, sample {sample:#018x}");
        assert_eq!(
            generated.state,
            State::Success,
            "{}: {:?}",
            context(),
            generated.diagnostics
        );
        let node = artifact(&generated, "src/types/node.rs");
        let text = artifact(&generated, "src/types/text.rs");
        assert!(constrained_text(text).is_ok(), "{}", context());
        let forms = AXES
            .iter()
            .map(|(name, _, _, _, expected)| {
                let member = format!("pub {name}: ");
                let rendered = node
                    .lines()
                    .find_map(|line| line.trim_start().strip_prefix(&member))
                    .unwrap_or_else(|| panic!("{}: missing {member}", context()));
                let rendered = rendered.trim_end_matches(',');
                assert_eq!(rendered, *expected, "{}: {name}", context());
                rendered
            })
            .collect::<BTreeSet<_>>();
        assert_eq!(forms.len(), AXES.len(), "{}", context());
        assert!(
            node.contains("pub recursive: Option<Box<crate::Node>>"),
            "{}",
            context()
        );

        let repeat = generate(ir.clone());
        assert_eq!(
            generated.manifest_json().unwrap(),
            repeat.manifest_json().unwrap(),
            "{}",
            context()
        );
        let mut permuted = ir;
        reverse_object_keys(&mut permuted);
        let regenerated = generate(permuted);
        assert_eq!(
            regenerated.state,
            State::Success,
            "{}: {:?}",
            context(),
            regenerated.diagnostics
        );
        assert_eq!(
            generated.manifest_json().unwrap(),
            regenerated.manifest_json().unwrap(),
            "{}",
            context()
        );
        for other in [repeat, regenerated] {
            assert_eq!(generated.files.len(), other.files.len(), "{}", context());
            for (left, right) in generated.files.iter().zip(&other.files) {
                assert!(
                    left.path == right.path
                        && left.semantic_identities == right.semantic_identities
                        && left.text == right.text,
                    "{}: {}",
                    context(),
                    left.path
                );
            }
        }
    }
}

#[trace("FR-058-AC-3", "FR-060-AC-15")]
#[test]
#[ignore = "run with make rust-deep"]
fn seeded_schema_fuzz_refuses_without_emitting_artifacts() {
    const MEMBERS: [&str; 4] = ["canonicalization", "package", "types", "source"];
    eprintln!("Rust/Serde schema fuzz seed {SEED:#018x}, {DOCUMENTS} documents");
    for (at, sample) in samples().enumerate() {
        let mut ir = document(sample);
        let member = MEMBERS[(sample >> 32) as usize % MEMBERS.len()];
        ir[member] = json!([sample, null]);
        let result = generate_value(&ir);
        assert_eq!(
            result.state,
            State::Invalid,
            "seed {SEED:#018x}, case {at}, {member}"
        );
        assert!(
            result.files.is_empty(),
            "seed {SEED:#018x}, case {at}, {member}"
        );
        let pointer = format!("/ir/{member}");
        assert!(
            result.diagnostics.iter().any(|entry| {
                entry.blocking
                    && entry.code == "agent-ix.semantic-ir.SCHEMA_VIOLATION"
                    && (entry.pointer == pointer
                        || member == "types" && entry.pointer.starts_with("/ir/types/"))
            }),
            "seed {SEED:#018x}, case {at}, {member}: {:?}",
            result.diagnostics
        );
    }
}

/// The most sites one operator mutates.
const SITES_PER_OPERATOR: usize = 8;

/// Where an operator makes its edit.
#[derive(Clone, Copy)]
enum Edit {
    /// One replacement in the emitted source of a seeded document.
    Source {
        before: &'static str,
        after: &'static str,
    },
    /// One change to the recorded outcome of an input of the outcome table.
    Outcome(Change),
}

#[derive(Clone, Copy)]
enum Change {
    /// The recorded outcome no longer carries diagnostics of this code.
    DropDiagnostic(&'static str),
    /// The recorded outcome carries its blocking diagnostics as warnings.
    ClearBlocking,
}

#[derive(Clone, Copy)]
struct Operator {
    name: &'static str,
    edit: Edit,
    /// The part of a finding that names the declaration or input it concerns.
    declaration: &'static str,
}

impl Operator {
    fn before(&self) -> &'static str {
        match self.edit {
            Edit::Source { before, .. } => before,
            Edit::Outcome(_) => unreachable!("{} edits no source", self.name),
        }
    }

    fn after(&self) -> &'static str {
        match self.edit {
            Edit::Source { after, .. } => after,
            Edit::Outcome(_) => unreachable!("{} edits no source", self.name),
        }
    }
}

const OPERATORS: &[Operator] = &[
    Operator {
        name: "substitute-string-for-constrained-scalar",
        edit: Edit::Source {
            before: "pub struct Text(String);",
            after: "pub type Text = String;",
        },
        declaration: "Text",
    },
    Operator {
        name: "drop-box-at-cycle-edge",
        edit: Edit::Source {
            before: "pub recursive: Option<Box<crate::Node>>,",
            after: "pub recursive: Option<crate::Node>,",
        },
        declaration: "Node.recursive",
    },
    Operator {
        name: "drop-option-wrapper",
        edit: Edit::Source {
            before: "pub maybe_one: Option<crate::Text>,",
            after: "pub maybe_one: crate::Text,",
        },
        declaration: "Node.maybe_one",
    },
    Operator {
        name: "flip-deny-unknown-fields",
        edit: Edit::Source {
            before: "#[serde(deny_unknown_fields)]\nstruct NodeWire",
            after: "struct NodeWire",
        },
        declaration: "NodeWire",
    },
    Operator {
        name: "drop-deserialize-with",
        edit: Edit::Source {
            before: "#[serde(default, deserialize_with = \"crate::support::present_or_absent\")]\n    label:",
            after: "#[serde(default)]\n    label:",
        },
        declaration: "NodeWire.label",
    },
    Operator {
        name: "drop-skip-serializing-if",
        edit: Edit::Source {
            before: "#[serde(skip_serializing_if = \"Option::is_none\")]\n    ",
            after: "",
        },
        declaration: "lost skip_serializing_if",
    },
    Operator {
        name: "invert-bound-comparison",
        edit: Edit::Source {
            before: ".chars().count() < ",
            after: ".chars().count() > ",
        },
        declaration: "comparison inverted",
    },
    Operator {
        name: "drop-serde-rename",
        edit: Edit::Source {
            before: "#[serde(rename = \"",
            after: "#[serde(alias = \"",
        },
        declaration: "lost serde(rename)",
    },
    Operator {
        name: "relax-pattern-classification",
        edit: Edit::Outcome(Change::DropDiagnostic("UNSUPPORTED_PATTERN")),
        declaration: "outcome:",
    },
    Operator {
        name: "widen-applicability-row",
        edit: Edit::Outcome(Change::DropDiagnostic("CONSTRAINT_NOT_APPLICABLE")),
        declaration: "outcome:",
    },
    Operator {
        name: "drop-blocking-flag",
        edit: Edit::Outcome(Change::ClearBlocking),
        declaration: "outcome:",
    },
];

fn inspect_representation(
    path: &str,
    text: &str,
    suppressed: Option<&str>,
) -> BTreeSet<&'static str> {
    let mut findings = BTreeSet::new();
    match path {
        "src/types/text.rs" => findings.extend(
            constrained_text(text)
                .err()
                .filter(|failure| suppressed != Some(*failure)),
        ),
        "src/types/node.rs" => {
            for (expected, failure) in [
                (
                    "pub recursive: Option<Box<crate::Node>>,",
                    "Node.recursive lost its indirection",
                ),
                (
                    "pub maybe_one: Option<crate::Text>,",
                    "Node.maybe_one lost its optional presence",
                ),
                (
                    "#[serde(deny_unknown_fields)]\nstruct NodeWire",
                    "NodeWire no longer rejects unknown fields",
                ),
                (
                    "deserialize_with = \"crate::support::present_or_absent\")]\n    label:",
                    "NodeWire.label lost absent/null distinction",
                ),
            ] {
                if suppressed != Some(failure) && !text.contains(expected) {
                    findings.insert(failure);
                }
            }
        }
        _ => {}
    }
    findings
}

/// The findings of the structure checks over one emitted type file: a
/// serialized optional member skips its absent value, an enum variant carries
/// its wire spelling, and a length bound compares in the direction its name
/// states.
fn inspect_structure(path: &str, text: &str, suppressed: Option<&str>) -> BTreeSet<String> {
    let mut findings = BTreeSet::new();
    let mut note = |finding: String| {
        if suppressed != Some(finding.as_str()) {
            findings.insert(finding);
        }
    };
    if !path.starts_with("src/types/") {
        return findings;
    }
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let (mut owner, mut serialized, mut variants, mut function) = ("", false, false, "");
    let mut derives_serialize = false;
    for (at, line) in lines.iter().enumerate() {
        if line.starts_with("#[derive(") {
            derives_serialize = line.contains("Serialize");
        } else if let Some(rest) = line.strip_prefix("pub struct ") {
            owner = rest.split(['(', ' ', ';']).next().unwrap_or("");
            (serialized, variants) = (derives_serialize, false);
        } else if let Some(rest) = line.strip_prefix("pub enum ") {
            owner = rest.split(' ').next().unwrap_or("");
            (serialized, variants) = (false, derives_serialize);
        } else if let Some(rest) = line.strip_prefix("struct ") {
            owner = rest.split(' ').next().unwrap_or("");
            (serialized, variants) = (false, false);
        } else if let Some(rest) = line.strip_prefix("pub fn ") {
            function = rest.split(['(', '<']).next().unwrap_or("");
        }
        if serialized && line.starts_with("pub ") && line.contains(": Option<") {
            let member = line[4..].split(':').next().unwrap_or("");
            if at == 0 || lines[at - 1] != "#[serde(skip_serializing_if = \"Option::is_none\")]" {
                note(format!("{owner}.{member} lost skip_serializing_if"));
            }
        }
        if variants
            && line.ends_with(',')
            && line.starts_with(|first: char| first.is_ascii_uppercase())
            && !line.contains(": ")
        {
            let variant = line.split(['(', ',']).next().unwrap_or("");
            if at == 0 || !lines[at - 1].starts_with("#[serde(rename = \"") {
                note(format!("{owner}::{variant} lost serde(rename)"));
            }
        }
        if let Some((_, rest)) = line.split_once(".chars().count() ") {
            let comparison = rest.chars().next().unwrap_or(' ');
            let named = lines[at..lines.len().min(at + 8)]
                .iter()
                .find_map(|following| {
                    ["minLength", "maxLength"]
                        .into_iter()
                        .find(|name| following.contains(&format!("\"{name}\"")))
                });
            let direction = match named {
                Some("minLength") => '<',
                Some("maxLength") => '>',
                _ => continue,
            };
            if comparison != direction {
                note(format!(
                    "{owner}::{function} {} comparison inverted",
                    named.unwrap_or("length")
                ));
            }
        }
    }
    findings
}

fn inspect_emitted(path: &str, text: &str, suppressed: Option<&str>) -> BTreeSet<String> {
    let mut findings: BTreeSet<String> = inspect_representation(path, text, suppressed)
        .into_iter()
        .map(str::to_owned)
        .collect();
    findings.extend(inspect_structure(path, text, suppressed));
    findings
}

/// The measured detection of one family of mutants.
#[derive(Default)]
struct Tally {
    sites: BTreeMap<&'static str, usize>,
    caught: usize,
}

impl Tally {
    fn caught(&mut self, operator: &'static str) {
        *self.sites.entry(operator).or_default() += 1;
        self.caught += 1;
    }

    fn total(&self) -> usize {
        self.sites.values().sum()
    }

    fn report(&self, family: &str) {
        for (operator, sites) in &self.sites {
            eprintln!("mutation operator {operator}: {sites} sites");
        }
        eprintln!(
            "{family}: detected {} of {} mutants, score {:.4}",
            self.caught,
            self.total(),
            self.caught as f64 / self.total() as f64
        );
        assert_eq!(
            self.caught,
            self.total(),
            "{family}: a mutant went undetected"
        );
    }
}

#[trace(
    "FR-062-AC-3",
    "FR-062-AC-4",
    "FR-062-AC-6",
    "FR-062-AC-7",
    "FR-062-AC-10",
    "NFR-022-AC-5"
)]
#[test]
#[ignore = "run with make rust-deep"]
fn native_scratch_catalogue_detects_representation_mutations() {
    let scratch = tempfile::tempdir().unwrap();
    let generation = generate_value(&document(SEED));
    assert_eq!(generation.state, State::Success);
    for file in &generation.files {
        assert!(
            inspect_emitted(&file.path, &file.text, None).is_empty(),
            "{}: {:?}",
            file.path,
            inspect_emitted(&file.path, &file.text, None)
        );
    }
    let mut tally = Tally::default();
    for operator in OPERATORS
        .iter()
        .filter(|operator| matches!(operator.edit, Edit::Source { .. }))
    {
        let mut applicable = 0;
        'files: for file in &generation.files {
            for (at, _) in file.text.match_indices(operator.before()) {
                if applicable == SITES_PER_OPERATOR {
                    break 'files;
                }
                let mut mutant = file.text.clone();
                mutant.replace_range(at..at + operator.before().len(), operator.after());
                let candidate = scratch
                    .path()
                    .join(format!("mutation-{}.rs", tally.total()));
                fs::write(&candidate, mutant).unwrap();
                let emitted = fs::read_to_string(&candidate).unwrap();
                let detected = inspect_emitted(&file.path, &emitted, None);
                let detector = detected
                    .iter()
                    .find(|entry| entry.contains(operator.declaration))
                    .unwrap_or_else(|| {
                        panic!(
                            "undetected {} at {}:{at}: {detected:?}",
                            operator.name, file.path
                        )
                    })
                    .clone();
                eprintln!("detected {}@{}:{at}: {detector}", operator.name, file.path);
                assert_eq!(detected.len(), 1, "mutant must isolate one detector");
                assert!(
                    inspect_emitted(&file.path, &emitted, Some(&detector)).is_empty(),
                    "suppressing {detector} must leave {} undetected",
                    operator.name
                );
                tally.caught(operator.name);
                applicable += 1;
            }
        }
        assert!(applicable > 0, "no emitted site for {}", operator.name);
    }
    eprintln!("mutation seed {SEED:#018x}, {DOCUMENTS} documents");
    tally.report("emitted-source mutants");
}

fn distinct_detectors(findings: &[table::Finding]) -> BTreeSet<&str> {
    findings
        .iter()
        .map(|(detector, _)| detector.as_str())
        .collect()
}

/// Applies one change to the recorded outcome of one input, returning whether
/// the input had anything to change.
fn change_outcome(change: Change, observed: &mut table::Observed) -> bool {
    match change {
        Change::DropDiagnostic(code) => {
            let before = observed.diagnostics.len();
            observed
                .diagnostics
                .retain(|seen| seen.code.rsplit('.').next() != Some(code));
            observed.diagnostics.len() != before
        }
        Change::ClearBlocking => {
            let mut changed = false;
            for seen in observed.diagnostics.iter_mut().filter(|seen| seen.blocking) {
                seen.blocking = false;
                changed = true;
            }
            changed
        }
    }
}

/// A single edit of the mapping table or the diagnostics register.
struct DataMutant {
    operator: &'static str,
    subject: String,
    mapping: Value,
    register: Value,
}

fn rows_of(mapping: &Value) -> Vec<usize> {
    (0..mapping["rows"].as_array().unwrap().len()).collect()
}

fn data_mutants(
    cases: &[table::Case],
    observed: &[table::Observed],
    mapping: &Value,
    register: &Value,
) -> Vec<DataMutant> {
    let claimed: BTreeSet<&str> = cases
        .iter()
        .flat_map(|case| case.rows.iter().copied())
        .collect();
    let seen: BTreeSet<&str> = observed
        .iter()
        .flat_map(|run| run.diagnostics.iter().map(|entry| entry.code.as_str()))
        .collect();
    let mut mutants = Vec::new();
    let row_edit = |operator: &'static str,
                    keep: &dyn Fn(&Value) -> bool,
                    edit: &dyn Fn(&mut Value),
                    mutants: &mut Vec<DataMutant>| {
        let mut sites = 0;
        for at in rows_of(mapping) {
            let row = &mapping["rows"][at];
            let key = row["rowKey"].as_str().unwrap();
            if sites == SITES_PER_OPERATOR || !claimed.contains(key) || !keep(row) {
                continue;
            }
            let mut mutated = mapping.clone();
            edit(&mut mutated["rows"][at]);
            mutants.push(DataMutant {
                operator,
                subject: key.to_owned(),
                mapping: mutated,
                register: register.clone(),
            });
            sites += 1;
        }
    };
    row_edit(
        "mutate-mapping-rust-form",
        &|row| {
            let key = row["rowKey"].as_str().unwrap();
            (key.starts_with("scalar:") || key.starts_with("field:"))
                && row["supportType"].is_null()
        },
        &|row| {
            let form = format!("{}_", row["rustForm"].as_str().unwrap());
            row["rustForm"] = json!(form);
        },
        &mut mutants,
    );
    row_edit(
        "mutate-mapping-support-type",
        &|row| row["supportType"].is_string(),
        &|row| {
            let support = format!("{}_", row["supportType"].as_str().unwrap());
            row["supportType"] = json!(support);
        },
        &mut mutants,
    );
    row_edit(
        "drop-mapping-serde-attributes",
        &|row| {
            row["rowKey"].as_str().unwrap().starts_with("field:")
                && !row["serdeAttributes"].as_array().unwrap().is_empty()
        },
        &|row| row["serdeAttributes"] = json!([]),
        &mut mutants,
    );
    row_edit(
        "redirect-mapping-diagnostic-code",
        &|row| row["diagnosticCode"].is_string(),
        &|row| row["diagnosticCode"] = json!("agent-ix.rust-backend.NOT_A_CODE"),
        &mut mutants,
    );
    for (operator, flag) in [
        ("flip-register-severity", "severity"),
        ("flip-register-blocking", "blocking"),
    ] {
        let mut sites = 0;
        for (at, entry) in register["entries"].as_array().unwrap().iter().enumerate() {
            let code = entry["code"].as_str().unwrap();
            if sites == SITES_PER_OPERATOR || !seen.contains(code) {
                continue;
            }
            let mut mutated = register.clone();
            let slot = &mut mutated["entries"][at][flag];
            *slot = match flag {
                "severity" => json!(if *slot == "error" { "warning" } else { "error" }),
                _ => json!(!slot.as_bool().unwrap()),
            };
            mutants.push(DataMutant {
                operator,
                subject: code.to_owned(),
                mapping: mapping.clone(),
                register: mutated,
            });
            sites += 1;
        }
    }
    mutants
}

#[trace("FR-062-AC-3", "FR-062-AC-4", "FR-062-AC-16", "FR-062-AC-17")]
#[test]
#[ignore = "run with make rust-deep"]
fn outcome_and_data_mutants_are_each_caught_by_one_table_detector() {
    let cases = table::cases();
    let observed: Vec<table::Observed> = cases
        .iter()
        .map(|case| table::run(&(case.build)()))
        .collect();
    let mapping: Value = serde_json::from_str(table::MAPPING).unwrap();
    let register: Value = serde_json::from_str(table::REGISTER).unwrap();
    let pristine = table::battery(&cases, &observed, &mapping, &register);
    assert!(pristine.is_empty(), "{pristine:?}");

    let mut tally = Tally::default();
    for operator in OPERATORS {
        let Edit::Outcome(change) = operator.edit else {
            continue;
        };
        let mut applicable = 0;
        for (case, recorded) in cases.iter().zip(&observed) {
            if applicable == SITES_PER_OPERATOR {
                break;
            }
            let mut mutant = recorded.clone();
            if !change_outcome(change, &mut mutant) {
                continue;
            }
            let found = table::judge(case, &mutant, &mapping, &register);
            let detectors = distinct_detectors(&found);
            assert_eq!(
                detectors.len(),
                1,
                "{} at {}: {found:?}",
                operator.name,
                case.name
            );
            let detector = *detectors.iter().next().unwrap();
            assert!(detector.contains(operator.declaration) && detector.contains(case.name));
            eprintln!("detected {}@{}: {detector}", operator.name, case.name);
            let rest: Vec<_> = found.iter().filter(|(name, _)| name != detector).collect();
            assert!(
                rest.is_empty(),
                "suppressing {detector} must leave {} undetected: {rest:?}",
                operator.name
            );
            tally.caught(operator.name);
            applicable += 1;
        }
        assert!(applicable > 0, "no recorded site for {}", operator.name);
    }
    for mutant in data_mutants(&cases, &observed, &mapping, &register) {
        let found = table::battery(&cases, &observed, &mutant.mapping, &mutant.register);
        let detectors = distinct_detectors(&found);
        assert_eq!(
            detectors.len(),
            1,
            "{} at {}: {found:?}",
            mutant.operator,
            mutant.subject
        );
        let detector = *detectors.iter().next().unwrap();
        eprintln!(
            "detected {}@{}: {detector}",
            mutant.operator, mutant.subject
        );
        let rest: Vec<_> = found.iter().filter(|(name, _)| name != detector).collect();
        assert!(
            rest.is_empty(),
            "suppressing {detector} must leave {} undetected: {rest:?}",
            mutant.operator
        );
        tally.caught(mutant.operator);
    }
    eprintln!("mutation sites are fixed by the table, no seed");
    tally.report("outcome and data mutants");
}

fn write_crate(root: &Path, generation: &Generation, probes: &str) {
    for file in &generation.files {
        let path = root.join(&file.path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, &file.text).unwrap();
    }
    let manifest = root.join("Cargo.toml");
    let text = fs::read_to_string(&manifest).unwrap();
    fs::write(
        manifest,
        format!("{text}\n[dev-dependencies]\nserde_json = \"=1.0.151\"\n"),
    )
    .unwrap();
    fs::create_dir(root.join("tests")).unwrap();
    fs::write(root.join("tests/wire.rs"), probes).unwrap();
}

#[trace("TC-688", "FR-054-AC-4", "FR-057-AC-12", "FR-062-AC-3")]
#[test]
#[ignore = "run with make rust-deep"]
fn emitted_serde_probes_detect_scalar_nullable_and_path_mutations() {
    let mut bundle: Value = serde_json::from_str(CORE).unwrap();
    let document = bundle["ir"].take();
    let bytes = document.to_string();
    let admitted = read_ir(bytes.as_bytes(), ImportedExports::Unknown).unwrap();
    assert!(admitted.diagnostics().iter().all(|entry| !entry.blocking));
    let generation = generate_value(&document);
    assert_eq!(generation.state, State::Success);
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().join("native-crate");
    write_crate(
        &root,
        &generation,
        include_str!("fixtures/rust-backend-wire.rs"),
    );
    let run = |root: &Path| {
        Command::new(env!("CARGO"))
            .args([
                "test",
                "--offline",
                "-j",
                "4",
                "--test",
                "wire",
                "--",
                "--test-threads=4",
            ])
            .current_dir(root)
            .env("RUSTC", Path::new(env!("CARGO")).with_file_name("rustc"))
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_TARGET_DIR", scratch.path().join("target"))
            .output()
            .unwrap()
    };
    let baseline = run(&root);
    assert!(baseline.status.success(), "{baseline:?}");
    let present_or_absent = OPERATORS
        .iter()
        .find(|operator| operator.name == "drop-deserialize-with")
        .unwrap();
    for (path, before, after, probes) in [
        (
            "src/types/node.rs",
            present_or_absent.before(),
            present_or_absent.after(),
            &["absent_and_present_null_stay_distinct"][..],
        ),
        (
            "src/support.rs",
            r"value.contains(['\n', '\r', '\u{2028}', '\u{2029}'])",
            r"value.contains('\n')",
            &[
                "source_path_refuses_carriage_return",
                "source_path_refuses_u2028",
            ][..],
        ),
        (
            "src/support.rs",
            "        let bytes = value.as_bytes();\n        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {\n            return reject(\"a path not beginning with a drive letter\");\n        }\n",
            "",
            &["source_path_refuses_c_drive"][..],
        ),
    ] {
        let path = root.join(path);
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(
            text.matches(before).count(),
            1,
            "must identify one emitted mutation site"
        );
        let altered = text.replacen(before, after, 1);
        fs::write(&path, altered).unwrap();
        let control = run(&root);
        fs::write(&path, text).unwrap();
        let output = String::from_utf8_lossy(&control.stdout);
        assert!(!control.status.success(), "{control:?}");
        for probe in probes {
            assert!(
                output.contains(&format!("{probe} ... FAILED")),
                "mutant must compile, then fail {probe}: {control:?}"
            );
            eprintln!("detected compiled mutant via {probe}");
        }
    }

    let mut scalar = document;
    scalar["types"]
        .as_array_mut()
        .unwrap()
        .retain(|node| node["displayName"] == "Text");
    scalar["occurrences"] = json!([]);
    let generation = generate_value(&scalar);
    assert_eq!(
        generation.state,
        State::Success,
        "{:?}",
        generation.diagnostics
    );
    let scalar_root = scratch.path().join("native-scalar");
    write_crate(
        &scalar_root,
        &generation,
        include_str!("fixtures/rust-backend-constrained-text.rs"),
    );
    let baseline = run(&scalar_root);
    assert!(baseline.status.success(), "{baseline:?}");
    fs::write(scalar_root.join("src/types/text.rs"), "//! Seeded scalar representation.\n\n/// Scalar without its declared checks.\npub type Text = String;\n").unwrap();
    let control = run(&scalar_root);
    assert!(!control.status.success(), "{control:?}");
    assert!(
        String::from_utf8_lossy(&control.stdout)
            .contains("constrained_text_checks_wire_values_before_roundtrip ... FAILED"),
        "String mutant must compile and then admit the invalid value: {control:?}"
    );
    eprintln!("detected compiled String substitution via ix://agent-ix/conformance/Text");
}
