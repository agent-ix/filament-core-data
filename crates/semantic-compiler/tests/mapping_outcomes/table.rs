//! The fixed outcome table of the Rust/Serde mapping: every input, the row or
//! register code it reaches, and the outcome it must produce.
//!
//! The table is reconciled against `mapping-table.json` and the diagnostics
//! register, so a row or code without an input fails, and so does an entry
//! naming a row or code that no longer exists. Nothing here is random.
#![allow(dead_code)]

use agent_ix_semantic_compiler::{
    rust_serde,
    targets::{generate_target, State, Target},
};
use agent_ix_semantic_ir::json::{parse, Json};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

pub const CORE: &str = include_str!("../../../../conformance/bases/core-2-0.json");
pub const ORDERS: &str =
    include_str!("../../../../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json");
const REQUEST: &str =
    include_str!("../../../../fixtures/semantic/v1/positive/compiler-request.json");
const PROFILE: &str = include_str!("../../../../fixtures/semantic/v1/positive/profile.json");
pub const MAPPING: &str = include_str!("../../data/rust-serde/mapping-table.json");
pub const REGISTER: &str = include_str!("../../data/rust-serde/diagnostics.json");

/// Everything a generation request varies for one input.
pub struct Input {
    pub ir: Value,
    pub omissions: Vec<String>,
    /// Request limits that differ from the fixture's.
    pub limits: Vec<(&'static str, i64)>,
    pub output_root: Option<&'static str>,
    /// Call the projection directly, as a caller of the backend library does,
    /// instead of going through the generation seam.
    pub direct: bool,
}

/// The outcome an input must reach.
#[derive(Clone, Copy)]
pub enum Expect {
    /// Success without a blocking diagnostic; each marker is in its file.
    Emits(&'static [(&'static str, &'static str)]),
    /// Success carrying one warning at a pointer, with markers.
    Warns(
        &'static str,
        &'static str,
        &'static [(&'static str, &'static str)],
    ),
    /// No files and one blocking diagnostic, by code leaf and pointer.
    Refuses(&'static str, &'static str),
}

pub struct Case {
    pub name: &'static str,
    /// Mapping row keys this input reaches.
    pub rows: &'static [&'static str],
    /// Register code leaves this input reaches, as a diagnostic or as text
    /// the generated crate carries.
    pub codes: &'static [&'static str],
    pub build: fn() -> Input,
    pub expect: Expect,
}

/// What one generation returned, reduced to what the table compares.
#[derive(Clone)]
pub struct Observed {
    pub state: State,
    pub files: Vec<(String, String)>,
    pub diagnostics: Vec<Seen>,
}

#[derive(Clone)]
pub struct Seen {
    pub code: String,
    pub severity: String,
    pub blocking: bool,
    pub pointer: String,
}

fn seen(entry: &agent_ix_semantic_ir::diag::Located) -> Seen {
    Seen {
        code: entry.code.to_owned(),
        severity: format!("{:?}", entry.severity).to_lowercase(),
        blocking: entry.blocking,
        pointer: entry.pointer.clone(),
    }
}

pub fn run(input: &Input) -> Observed {
    if input.direct {
        let omissions: Vec<&str> = input.omissions.iter().map(String::as_str).collect();
        let projected =
            rust_serde::project::project(&parse(&input.ir.to_string()).unwrap(), &omissions);
        let state = if projected.diagnostics.iter().any(|entry| entry.blocking) {
            State::Unsupported
        } else {
            State::Success
        };
        return Observed {
            state,
            files: projected
                .files
                .into_iter()
                .map(|file| (file.path, file.text))
                .collect(),
            diagnostics: projected.diagnostics.iter().map(seen).collect(),
        };
    }
    let mut envelope: Value = serde_json::from_str(REQUEST).unwrap();
    envelope["profile"] = serde_json::from_str(PROFILE).unwrap();
    envelope["profile"]["allowedOmissions"] = json!(input.omissions);
    envelope["mappings"] = json!([]);
    envelope["backend"] = rust_serde::backend();
    for (limit, value) in &input.limits {
        envelope["limits"][*limit] = json!(value);
    }
    if let Some(root) = input.output_root {
        envelope["outputRoot"] = json!(root);
    }
    let mut envelope = parse(&envelope.to_string()).unwrap();
    let Json::Object(members) = &mut envelope else {
        unreachable!()
    };
    members.iter_mut().find(|(name, _)| name == "ir").unwrap().1 =
        parse(&input.ir.to_string()).unwrap();
    let generated = generate_target(Target::Rust, &envelope, |text, _| text.to_owned()).unwrap();
    Observed {
        state: generated.state,
        files: generated
            .files
            .iter()
            .map(|file| (file.path.clone(), file.text.clone()))
            .collect(),
        diagnostics: generated.diagnostics.iter().map(seen).collect(),
    }
}

// ---------------------------------------------------------------- builders

fn id(name: &str) -> String {
    format!("ix://agent-ix/conformance/{name}")
}

pub fn core() -> Value {
    serde_json::from_str::<Value>(CORE).unwrap()["ir"].take()
}

pub fn orders() -> Value {
    serde_json::from_str(ORDERS).unwrap()
}

fn input(ir: Value) -> Input {
    Input {
        ir,
        omissions: Vec::new(),
        limits: Vec::new(),
        output_root: None,
        direct: false,
    }
}

fn set(ir: &mut Value, pointer: &str, value: Value) {
    let (parent, member) = pointer.rsplit_once('/').unwrap();
    let parent = ir
        .pointer_mut(parent)
        .unwrap_or_else(|| panic!("no node at {parent}"));
    match parent {
        Value::Array(items) => items[member.parse::<usize>().unwrap()] = value,
        other => other[member] = value,
    }
}

fn add(ir: &mut Value, pointer: &str, member: &str, value: Value) {
    ir.pointer_mut(pointer)
        .unwrap_or_else(|| panic!("no node at {pointer}"))[member] = value;
}

fn push(ir: &mut Value, pointer: &str, value: Value) {
    ir.pointer_mut(pointer)
        .unwrap_or_else(|| panic!("no node at {pointer}"))
        .as_array_mut()
        .unwrap()
        .push(value);
}

/// A copy of the core document's type at `from`, renamed and re-identified.
fn copy_type(ir: &Value, from: usize, name: &str) -> Value {
    let mut node = ir["types"][from].clone();
    node["identity"] = json!(id(name));
    node["displayName"] = json!(name);
    for member in ["relationships", "operations", "clauses"] {
        if node.get(member).is_some() {
            node[member] = json!([]);
        }
    }
    if let Some(constraints) = node["constraints"].as_array_mut() {
        for constraint in constraints {
            constraint["appliesTo"] = json!(id(name));
        }
    }
    node
}

fn scalar_type(ir: &Value, name: &str, scalar: &str) -> Value {
    let mut node = copy_type(ir, 0, name);
    node["scalar"] = json!(scalar);
    node["constraints"] = json!([]);
    node
}

/// A record `name` holding one member `member` of the given type and axes.
fn one_member(
    ir: &Value,
    name: &str,
    type_ref: &str,
    nullable: bool,
    optional: bool,
    many: bool,
) -> Value {
    let mut node = copy_type(ir, 8, name);
    let mut field = ir["types"][8]["fields"][0].clone();
    field["identity"] = json!(id(&format!("{name}/member")));
    field["name"] = json!("member");
    field["typeRef"] = json!(type_ref);
    field["nullable"] = json!(nullable);
    field["presence"] = json!(if optional { "optional" } else { "required" });
    field["multiplicity"]["lower"] = json!(u8::from(!optional));
    field["multiplicity"]["upper"] = json!(if many { 3 } else { 1 });
    node["fields"] = json!([field]);
    node
}

fn constraint(target: &str, keyword: &str, operands: Value) -> Value {
    let mut node = core()["types"][0]["constraints"][0].clone();
    node["identity"] = json!(id(&format!("constraint/{target}-{keyword}")));
    node["keyword"] = json!(keyword);
    node["operands"] = operands;
    node["appliesTo"] = json!(id(target));
    node
}

fn with(mut ir: Value, edit: impl FnOnce(&mut Value)) -> Input {
    edit(&mut ir);
    input(ir)
}

// ------------------------------------------------------------------- cases

const NODE: &str = "src/types/node.rs";

pub fn cases() -> Vec<Case> {
    let mut table = Vec::new();
    kinds(&mut table);
    unknown_policies(&mut table);
    constructs(&mut table);
    scalars(&mut table);
    fields(&mut table);
    metadata(&mut table);
    indirection(&mut table);
    refusals(&mut table);
    boundaries(&mut table);
    table
}

fn kinds(table: &mut Vec<Case>) {
    table.extend([
        Case {
            name: "scalar kind is a validating newtype over its base",
            rows: &["kind:scalar"],
            codes: &[],
            build: || input(core()),
            expect: Expect::Emits(&[(
                "src/types/text.rs",
                "#[serde(transparent)]\npub struct Text(String);",
            )]),
        },
        Case {
            name: "an unknown policy on a scalar is recorded as inert",
            rows: &["unknownPolicy:inert"],
            codes: &[],
            build: || input(core()),
            expect: Expect::Emits(&[(
                "src/types/text.rs",
                "Unknown policy: `reject`, which is inert for a\n//! `scalar`",
            )]),
        },
        Case {
            name: "record kind is a struct that rejects unknown members",
            rows: &["kind:record", "unknownPolicy:record/reject"],
            codes: &[],
            build: || input(core()),
            expect: Expect::Emits(&[
                (NODE, "pub struct Node {"),
                (NODE, "#[serde(deny_unknown_fields)]\nstruct NodeWire"),
            ]),
        },
        Case {
            name: "enum kind renames each variant to its wire name",
            rows: &["kind:enum", "unknownPolicy:variants/reject"],
            codes: &[],
            build: || input(core()),
            expect: Expect::Emits(&[(
                "src/types/status.rs",
                "#[serde(rename = \"draft\")]\n    Draft,",
            )]),
        },
        Case {
            name: "union kind is adjacently tagged",
            rows: &["kind:union", "unknownPolicy:variants/surface"],
            codes: &["UNKNOWN_MEMBER_SURFACED"],
            build: || input(core()),
            expect: Expect::Emits(&[
                ("src/types/payload.rs", "    Text(crate::Text),"),
                (
                    "src/types/payload.rs",
                    "serialize_adjacent_payload(serializer, \"text\", payload)",
                ),
                (
                    "src/types/payload.rs",
                    "Unknown(crate::support::UnknownVariant),",
                ),
            ]),
        },
        Case {
            name: "alias kind is a newtype over the target representation",
            rows: &["kind:alias"],
            codes: &[],
            build: || input(core()),
            expect: Expect::Emits(&[(
                "src/types/millis.rs",
                "#[serde(transparent)]\npub struct Millis(i64);",
            )]),
        },
        Case {
            name: "sequence kind is a newtype over a vector",
            rows: &["kind:sequence", "indirection:sequence-items"],
            codes: &[],
            build: || input(core()),
            expect: Expect::Emits(&[(
                "src/types/text_list.rs",
                "pub struct TextList(Vec<crate::Text>);",
            )]),
        },
        Case {
            name: "map kind is a newtype over an ordered string-keyed map",
            rows: &["kind:map", "indirection:map-values"],
            codes: &[],
            build: || input(core()),
            expect: Expect::Emits(&[(
                "src/types/text_map.rs",
                "pub struct TextMap(::std::collections::BTreeMap<String, crate::Text>);",
            )]),
        },
        Case {
            name: "reference kind wraps the validated identity",
            rows: &["kind:reference", "indirection:reference-target"],
            codes: &[],
            build: || input(core()),
            expect: Expect::Emits(&[(
                "src/types/node_ref.rs",
                "pub struct NodeRef(crate::support::SemanticIdentity);",
            )]),
        },
    ]);
}

fn unknown_policies(table: &mut Vec<Case>) {
    table.extend([
        Case {
            name: "record preserving unknown members flattens them",
            rows: &["unknownPolicy:record/preserve"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/8/unknownPolicy", json!("preserve"))
                })
            },
            expect: Expect::Emits(&[(NODE, "#[serde(flatten)]")]),
        },
        Case {
            name: "record surfacing unknown members reports each retained member",
            rows: &["unknownPolicy:record/surface"],
            codes: &["UNKNOWN_MEMBER_SURFACED"],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/8/unknownPolicy", json!("surface"))
                })
            },
            expect: Expect::Emits(&[
                (NODE, "#[serde(flatten)]"),
                (NODE, "agent-ix.rust-backend.UNKNOWN_MEMBER_SURFACED"),
            ]),
        },
        Case {
            name: "enum preserving unknown variants keeps the raw tag",
            rows: &["unknownPolicy:variants/preserve"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/3/unknownPolicy", json!("preserve"))
                })
            },
            expect: Expect::Emits(&[("src/types/status.rs", "Unknown(String),")]),
        },
        Case {
            name: "union rejecting unknown variants has no catch-all",
            rows: &["unknownPolicy:variants/reject"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/6/unknownPolicy", json!("reject"))
                })
            },
            expect: Expect::Emits(&[("src/types/payload.rs", "pub enum Payload {")]),
        },
    ]);
}

fn constructs(table: &mut Vec<Case>) {
    table.extend([
        Case {
            name: "record shape of an entity construct",
            rows: &[
                "shape:record",
                "identity:identified",
                "construct:supertypes",
                "construct:subsets",
                "construct:redefines",
            ],
            codes: &[],
            build: || input(orders()),
            expect: Expect::Emits(&[
                ("src/types/order.rs", "pub struct Order {"),
                (
                    "src/types/order.rs",
                    "pub const IDENTITY_FIELDS: &[&str] = &[\"id\"];",
                ),
                (
                    "src/types/order.rs",
                    "pub const SUPERTYPES: &[&str] = &[\"ix://agent-ix/orders/FR-000\"];",
                ),
                (
                    "src/types/order.rs",
                    "pub const FIELD_SUBSETS: &[crate::identity::FieldLinkMeta]",
                ),
                (
                    "src/types/order.rs",
                    "pub const FIELD_REDEFINES: &[crate::identity::FieldLinkMeta]",
                ),
            ]),
        },
        Case {
            name: "abstract construct renders as a trait",
            rows: &["construct:abstract"],
            codes: &[],
            build: || input(orders()),
            expect: Expect::Emits(&[
                ("src/types/party.rs", "pub trait Party {"),
                ("src/types/party.rs", "pub const ABSTRACT: bool = true;"),
            ]),
        },
        Case {
            name: "value identity derives structural equality",
            rows: &["identity:value"],
            codes: &[],
            build: || input(orders()),
            expect: Expect::Emits(&[(
                "src/types/order_line.rs",
                "#[derive(Clone, Debug, PartialEq, Serialize)]\npub struct OrderLine {",
            )]),
        },
        Case {
            name: "identity none keeps the shape row unchanged",
            rows: &["identity:none"],
            codes: &[],
            build: || input(orders()),
            expect: Expect::Emits(&[
                ("src/types/order_placed.rs", "pub struct OrderPlaced {"),
                ("src/types/order_placed.rs", "!IDENTITY_FIELDS"),
                ("src/types/fulfilment.rs", "pub const IDENTITY_FIELDS: &[&str] = &[\"id\"];"),
            ]),
        },
        Case {
            name: "sequence shape of a process construct",
            rows: &["shape:sequence"],
            codes: &[],
            build: || input(orders()),
            expect: Expect::Emits(&[
                ("src/types/fulfilment.rs", "pub struct Fulfilment {"),
                (
                    "src/types/fulfilment.rs",
                    "/// The steps of `Fulfilment`, in the order the contract declares them.\npub const STEPS: &[crate::identity::StepMeta]",
                ),
            ]),
        },
        Case {
            name: "enumeration shape renders a fieldless enum",
            rows: &["shape:enumeration"],
            codes: &[],
            build: || input(orders()),
            expect: Expect::Emits(&[("src/types/order_status.rs", "pub enum OrderStatus {")]),
        },
        Case {
            name: "state machine shape carries its state enum",
            rows: &["shape:state_machine", "construct:operation-contract"],
            codes: &[],
            build: || input(orders()),
            expect: Expect::Emits(&[
                (
                    "src/types/order_lifecycle.rs",
                    "pub enum OrderLifecycleState {",
                ),
                (
                    "src/types/order_lifecycle.rs",
                    "pub struct OrderLifecycle {",
                ),
                (
                    "src/types/order_lifecycle.rs",
                    "pub const OPERATION_CONTRACTS",
                ),
            ]),
        },
        Case {
            name: "interface shape renders a trait",
            rows: &["shape:interface"],
            codes: &[],
            build: || input(orders()),
            expect: Expect::Emits(&[(
                "src/types/order_repository.rs",
                "pub trait OrderRepository {",
            )]),
        },
        Case {
            name: "namespace shape renders a unit struct with members",
            rows: &["shape:namespace", "construct:populations"],
            codes: &[],
            build: || input(orders()),
            expect: Expect::Emits(&[
                ("src/types/ordering.rs", "pub struct Ordering;"),
                (
                    "src/identity.rs",
                    "pub const POPULATIONS: &[PopulationMeta]",
                ),
            ]),
        },
    ]);
}

/// Rows a direct call reaches because no document can name them: the IR
/// scalar vocabulary has no `number`.
pub const API_ROWS: &[&str] = &["scalar:number"];

fn scalars(table: &mut Vec<Case>) {
    macro_rules! scalar_case {
        ($row:literal, $scalar:literal, $base:literal) => {
            Case {
                name: concat!("scalar ", $scalar, " maps to its base"),
                rows: &[$row],
                codes: &[],
                build: || {
                    with(core(), |ir| {
                        let node = scalar_type(ir, "Sample", $scalar);
                        push(ir, "/types", node);
                    })
                },
                expect: Expect::Emits(&[(
                    "src/types/sample.rs",
                    concat!("pub struct Sample(", $base, ");"),
                )]),
            }
        };
    }
    table.extend([
        scalar_case!("scalar:any", "any", "crate::support::SemanticValue"),
        scalar_case!("scalar:boolean", "boolean", "bool"),
        scalar_case!("scalar:integer", "integer", "i64"),
        scalar_case!("scalar:decimal", "decimal", "crate::support::Decimal"),
        scalar_case!("scalar:float32", "float32", "f32"),
        scalar_case!("scalar:float64", "float64", "f64"),
        scalar_case!("scalar:string", "string", "String"),
        scalar_case!("scalar:bytes", "bytes", "crate::support::Bytes"),
        scalar_case!("scalar:date", "date", "crate::support::Date"),
        scalar_case!("scalar:datetime", "datetime", "crate::support::DateTime"),
        scalar_case!("scalar:duration", "duration", "crate::support::Duration"),
        scalar_case!("scalar:uuid", "uuid", "crate::support::Uuid"),
    ]);
}

fn member_case(
    row: &'static [&'static str],
    name: &'static str,
    build: fn() -> Input,
    expect: &'static [(&'static str, &'static str)],
) -> Case {
    Case {
        name,
        rows: row,
        codes: &[],
        build,
        expect: Expect::Emits(expect),
    }
}

const PROBE: &str = "src/types/probe.rs";

fn probe(nullable: bool, optional: bool, many: bool) -> Input {
    with(core(), |ir| {
        let node = one_member(ir, "Probe", &id("Text"), nullable, optional, many);
        push(ir, "/types", node);
    })
}

fn fields(table: &mut Vec<Case>) {
    table.extend([
        member_case(
            &["field:single/non-null/required"],
            "single required member",
            || probe(false, false, false),
            &[
                (PROBE, "Semantic identity: ix://agent-ix/conformance/Probe/member.\n    pub member: crate::Text,"),
                (PROBE, "struct ProbeWire {\n    member: crate::Text,"),
            ],
        ),
        member_case(
            &["field:single/non-null/optional"],
            "single optional member",
            || probe(false, true, false),
            &[
                (PROBE, "Semantic identity: ix://agent-ix/conformance/Probe/member.\n    #[serde(skip_serializing_if = \"Option::is_none\")]\n    pub member: Option<crate::Text>,"),
                (PROBE, "struct ProbeWire {\n    #[serde(default, deserialize_with = \"crate::support::present_or_absent\")]\n    member: Option<crate::Text>,"),
            ],
        ),
        member_case(
            &["field:single/nullable/required"],
            "single nullable member",
            || probe(true, false, false),
            &[
                (PROBE, "Semantic identity: ix://agent-ix/conformance/Probe/member.\n    pub member: crate::support::Nullable<crate::Text>,"),
                (PROBE, "struct ProbeWire {\n    #[serde(deserialize_with = \"serde::Deserialize::deserialize\")]\n    member: crate::support::Nullable<crate::Text>,"),
            ],
        ),
        member_case(
            &["field:single/nullable/optional"],
            "single nullable optional member",
            || probe(true, true, false),
            &[
                (PROBE, "Semantic identity: ix://agent-ix/conformance/Probe/member.\n    #[serde(skip_serializing_if = \"Option::is_none\")]\n    pub member: Option<crate::support::Nullable<crate::Text>>,"),
                (PROBE, "struct ProbeWire {\n    #[serde(default, deserialize_with = \"crate::support::present_or_absent\")]\n    member: Option<crate::support::Nullable<crate::Text>>,"),
            ],
        ),
        member_case(
            &["field:collection/non-null/required"],
            "collection member",
            || probe(false, false, true),
            &[
                (PROBE, "Semantic identity: ix://agent-ix/conformance/Probe/member.\n    pub member: Vec<crate::Text>,"),
                (PROBE, "struct ProbeWire {\n    member: Vec<crate::Text>,"),
            ],
        ),
        member_case(
            &["field:collection/non-null/optional"],
            "optional collection member",
            || probe(false, true, true),
            &[
                (PROBE, "Semantic identity: ix://agent-ix/conformance/Probe/member.\n    #[serde(skip_serializing_if = \"Option::is_none\")]\n    pub member: Option<Vec<crate::Text>>,"),
                (PROBE, "struct ProbeWire {\n    #[serde(default, deserialize_with = \"crate::support::present_or_absent\")]\n    member: Option<Vec<crate::Text>>,"),
            ],
        ),
        member_case(
            &["field:collection/nullable/required"],
            "nullable collection member",
            || probe(true, false, true),
            &[
                (PROBE, "Semantic identity: ix://agent-ix/conformance/Probe/member.\n    pub member: crate::support::Nullable<Vec<crate::Text>>,"),
                (PROBE, "struct ProbeWire {\n    #[serde(deserialize_with = \"serde::Deserialize::deserialize\")]\n    member: crate::support::Nullable<Vec<crate::Text>>,"),
            ],
        ),
        member_case(
            &["field:collection/nullable/optional"],
            "optional nullable collection member",
            || probe(true, true, true),
            &[
                (PROBE, "Semantic identity: ix://agent-ix/conformance/Probe/member.\n    #[serde(skip_serializing_if = \"Option::is_none\")]\n    pub member: Option<crate::support::Nullable<Vec<crate::Text>>>,"),
                (PROBE, "struct ProbeWire {\n    #[serde(default, deserialize_with = \"crate::support::present_or_absent\")]\n    member: Option<crate::support::Nullable<Vec<crate::Text>>>,"),
            ],
        ),
        Case {
            name: "a member that may never be present is refused",
            rows: &["field:multiplicity/upper-zero"],
            codes: &["UNSUPPORTED_MULTIPLICITY"],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/8/fields/1/multiplicity/upper", json!(0));
                })
            },
            expect: Expect::Refuses("UNSUPPORTED_MULTIPLICITY", "/ir/types/8/fields/1"),
        },
        Case {
            name: "a semantic default is carried as a serde default",
            rows: &["defaultKind:semantic"],
            codes: &[],
            build: || input(core()),
            expect: Expect::Emits(&[(
                NODE,
                "#[serde(default = \"crate::types::node::default_status\")]",
            )]),
        },
        Case {
            name: "a field without a default carries none",
            rows: &["defaultKind:none"],
            codes: &[],
            build: || input(core()),
            expect: Expect::Emits(&[(NODE, "struct NodeWire {\n    id: crate::Text,")]),
        },
        Case {
            name: "a representation default is metadata only",
            rows: &["defaultKind:representation"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/8/fields/3/defaultKind", json!("representation"));
                })
            },
            expect: Expect::Emits(&[(NODE, "    status: crate::Status,")]),
        },
        Case {
            name: "a migration default is metadata only",
            rows: &["defaultKind:migration"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/8/fields/3/defaultKind", json!("migration"));
                })
            },
            expect: Expect::Emits(&[(NODE, "    status: crate::Status,")]),
        },
        Case {
            name: "a semantic default that is not a value of its type is refused",
            rows: &["defaultKind:semantic"],
            codes: &["UNREPRESENTABLE_DEFAULT_VALUE"],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/8/fields/3/defaultValue", json!("bogus"));
                })
            },
            expect: Expect::Refuses(
                "UNREPRESENTABLE_DEFAULT_VALUE",
                "/ir/types/8/fields/3/defaultValue",
            ),
        },
    ]);
}

fn metadata(table: &mut Vec<Case>) {
    table.extend([
        Case {
            name: "extensions render as a value type beside their metadata",
            rows: &["extension:node", "metadata:contract"],
            codes: &["UNKNOWN_REQUIRED_EXTENSION"],
            build: || input(core()),
            expect: Expect::Emits(&[
                (
                    "src/support.rs",
                    "agent-ix.semantic-ir.UNKNOWN_REQUIRED_EXTENSION",
                ),
                ("src/identity.rs", "roles: &[\"agent-ix:value\"],"),
            ]),
        },
        Case {
            name: "a reserved identifier yields to the package prefix",
            rows: &["name:reserved-resolution"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    let mut node = scalar_type(ir, "Vec", "string");
                    node["identity"] = json!(id("Vec"));
                    push(ir, "/types", node);
                })
            },
            expect: Expect::Emits(&[("src/types/vec.rs", "pub struct ConformanceVec(String);")]),
        },
    ]);
}

fn indirection(table: &mut Vec<Case>) {
    table.extend([
        Case {
            name: "an alias closing a cycle is boxed",
            rows: &["indirection:alias-target"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    let mut alias = copy_type(ir, 2, "Wrap");
                    alias["target"] = json!(id("Node"));
                    push(ir, "/types", alias);
                    let mut field = ir["types"][8]["fields"][0].clone();
                    field["identity"] = json!(id("Node/wrapped"));
                    field["name"] = json!("wrapped");
                    field["typeRef"] = json!(id("Wrap"));
                    field["presence"] = json!("optional");
                    field["multiplicity"]["lower"] = json!(0);
                    push(ir, "/types/8/fields", field);
                })
            },
            expect: Expect::Emits(&[("src/types/wrap.rs", "pub struct Wrap(Box<crate::Node>);")]),
        },
        Case {
            name: "a variant payload closing a cycle is boxed",
            rows: &["indirection:variant-payload"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/6/variants/0/payloadType", json!(id("Node")));
                    let mut field = ir["types"][8]["fields"][0].clone();
                    field["identity"] = json!(id("Node/carried"));
                    field["name"] = json!("carried");
                    field["typeRef"] = json!(id("Payload"));
                    field["presence"] = json!("optional");
                    field["multiplicity"]["lower"] = json!(0);
                    push(ir, "/types/8/fields", field);
                })
            },
            expect: Expect::Emits(&[("src/types/payload.rs", "Text(Box<crate::Node>),")]),
        },
        Case {
            name: "operation parameters are metadata, not a position to box",
            rows: &["indirection:operation-edge"],
            codes: &[],
            build: || input(orders()),
            expect: Expect::Emits(&[(
                "src/identity.rs",
                "const BASKET_OPERATIONS: &[OperationMeta]",
            )]),
        },
        Case {
            name: "a self edge is boxed",
            rows: &["indirection:field-single"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    let mut field = ir["types"][8]["fields"][0].clone();
                    field["identity"] = json!(id("Node/next"));
                    field["name"] = json!("next");
                    field["typeRef"] = json!(id("Node"));
                    field["presence"] = json!("optional");
                    field["multiplicity"]["lower"] = json!(0);
                    push(ir, "/types/8/fields", field);
                })
            },
            expect: Expect::Emits(&[(NODE, "pub next: Option<Box<crate::Node>>,")]),
        },
        Case {
            name: "a collection edge needs no box",
            rows: &["indirection:field-collection"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    let mut field = ir["types"][8]["fields"][0].clone();
                    field["identity"] = json!(id("Node/kids"));
                    field["name"] = json!("kids");
                    field["typeRef"] = json!(id("Node"));
                    field["presence"] = json!("optional");
                    field["multiplicity"]["lower"] = json!(0);
                    field["multiplicity"]["upper"] = json!(3);
                    push(ir, "/types/8/fields", field);
                })
            },
            expect: Expect::Emits(&[(NODE, "pub kids: Option<Vec<crate::Node>>,")]),
        },
    ]);
}

// ---------------------------------------------------------------- judgement

/// One failed check: the detector that raised it and what it saw.
pub type Finding = (String, String);

fn mapping_row<'a>(mapping: &'a Value, key: &str) -> Option<&'a Value> {
    mapping["rows"]
        .as_array()?
        .iter()
        .find(|row| row["rowKey"] == key)
}

fn leaf(code: &str) -> &str {
    code.rsplit('.').next().unwrap_or(code)
}

/// The register codes a case reached: as a diagnostic or as text in a file.
fn reached_codes(observed: &Observed, registered: &BTreeSet<String>) -> BTreeSet<String> {
    let mut reached: BTreeSet<String> = observed
        .diagnostics
        .iter()
        .filter(|seen| registered.contains(&seen.code))
        .map(|seen| seen.code.clone())
        .collect();
    for code in registered {
        if observed
            .files
            .iter()
            .any(|(_, text)| text.contains(code.as_str()))
        {
            reached.insert(code.clone());
        }
    }
    reached
}

fn registered_codes(register: &Value) -> BTreeMap<&str, &Value> {
    register["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| (entry["code"].as_str().unwrap(), entry))
        .collect()
}

/// The findings of one case's expectation against what was observed. Every
/// finding of one case belongs to one detector, `outcome:<case>`.
pub fn judge(case: &Case, observed: &Observed, register: &Value) -> Vec<Finding> {
    let detector = format!("outcome:{}", case.name);
    let mut findings: Vec<String> = Vec::new();
    let registry = registered_codes(register);
    let registered: BTreeSet<String> = registry.keys().map(|code| (*code).to_owned()).collect();
    let reached = reached_codes(observed, &registered);
    for name in case.codes {
        let reached_it = reached.iter().any(|code| leaf(code) == *name);
        if !reached_it {
            findings.push(format!("does not reach the code {name}"));
        }
    }
    let marker_findings = |markers: &[(&str, &str)], findings: &mut Vec<String>| {
        for (path, marker) in markers {
            let (absent, marker) = match marker.strip_prefix('!') {
                Some(rest) => (true, rest),
                None => (false, *marker),
            };
            match observed.files.iter().find(|(file, _)| file == path) {
                None => findings.push(format!("no file {path}")),
                Some((_, text)) if absent == text.contains(marker) => {
                    let relation = if absent { "carries" } else { "lacks" };
                    findings.push(format!("{path} {relation} {marker:?}"));
                }
                Some(_) => {}
            }
        }
    };
    let blocking: Vec<_> = observed
        .diagnostics
        .iter()
        .filter(|seen| seen.blocking)
        .collect();
    let succeeded = matches!(observed.state, State::Success | State::Lossy);
    match case.expect {
        Expect::Emits(markers) => {
            if !succeeded {
                findings.push(format!("state {:?}", observed.state));
            }
            if !blocking.is_empty() {
                findings.push(format!(
                    "unexpected blocking {:?}",
                    blocking
                        .iter()
                        .map(|seen| (&seen.code, &seen.pointer))
                        .collect::<Vec<_>>()
                ));
            }
            marker_findings(markers, &mut findings);
        }
        Expect::Warns(code, pointer, markers) => {
            if !observed
                .diagnostics
                .iter()
                .any(|seen| leaf(&seen.code) == code && seen.pointer == pointer && !seen.blocking)
            {
                findings.push(format!("no warning {code} at {pointer}"));
            }
            if !blocking.is_empty() {
                findings.push("unexpected blocking diagnostic".to_owned());
            }
            marker_findings(markers, &mut findings);
        }
        Expect::Refuses(code, pointer) => {
            if succeeded {
                findings.push(format!("state {:?}", observed.state));
            }
            if !observed.files.is_empty() {
                findings.push(format!("{} files on a refusal", observed.files.len()));
            }
            if !blocking
                .iter()
                .any(|seen| leaf(&seen.code) == code && seen.pointer == pointer)
            {
                findings.push(format!(
                    "no blocking {code} at {pointer}; saw {:?}",
                    observed
                        .diagnostics
                        .iter()
                        .map(|seen| (&seen.code, &seen.pointer, seen.blocking))
                        .collect::<Vec<_>>()
                ));
            }
        }
    }
    findings
        .into_iter()
        .map(|detail| (detector.clone(), detail))
        .collect()
}

/// Reconciles the cases with the two published registers, and what the cases
/// observed with what the registers declare. Detectors are named by the check
/// and the row or code it concerns.
pub fn reconcile(
    cases: &[Case],
    observed: &[Observed],
    mapping: &Value,
    register: &Value,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut found = |detector: String, detail: String| findings.push((detector, detail));
    let rows: BTreeSet<&str> = mapping["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["rowKey"].as_str().unwrap())
        .collect();
    let entries = registered_codes(register);
    let registered: BTreeSet<String> = entries.keys().map(|code| (*code).to_owned()).collect();
    let by_leaf: BTreeMap<&str, &str> = entries.keys().map(|code| (leaf(code), *code)).collect();

    let mut covered_rows = BTreeSet::new();
    let mut covered_codes = BTreeSet::new();
    let mut seen_flags: BTreeMap<String, (String, bool)> = BTreeMap::new();
    let mut row_codes: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for (case, observed) in cases.iter().zip(observed) {
        let reached = reached_codes(observed, &registered);
        for row in case.rows {
            if !rows.contains(row) {
                found(
                    format!("row-unknown:{row}"),
                    format!("{} names {row}", case.name),
                );
            }
            covered_rows.insert(*row);
            row_codes
                .entry(*row)
                .or_default()
                .extend(reached.iter().cloned());
        }
        for name in case.codes {
            match by_leaf.get(name) {
                None => found(
                    format!("code-unknown:{name}"),
                    format!("{} names {name}", case.name),
                ),
                Some(code) => {
                    covered_codes.insert(*code);
                }
            }
        }
        for seen in &observed.diagnostics {
            if registered.contains(&seen.code) {
                seen_flags.insert(seen.code.clone(), (seen.severity.clone(), seen.blocking));
            }
        }
    }
    for key in &covered_rows {
        if let Some(code) = mapping_row(mapping, key).and_then(|row| row["diagnosticCode"].as_str())
        {
            if !row_codes[key].contains(code) {
                found(
                    format!("row-code:{key}"),
                    format!("declares {code}, which no input claiming the row reaches"),
                );
            }
        }
    }
    for row in rows.difference(&covered_rows) {
        if !API_ROWS.contains(row) {
            found(
                format!("row-uncovered:{row}"),
                "no input reaches it".to_owned(),
            );
        }
    }
    for code in entries.keys() {
        if !covered_codes.contains(code) {
            found(
                format!("code-uncovered:{code}"),
                "no input reaches it".to_owned(),
            );
        }
    }
    for (code, (severity, blocking)) in &seen_flags {
        let entry = entries[code.as_str()];
        if entry["severity"] != severity.as_str() {
            found(
                format!("register-severity:{code}"),
                format!("raised as {severity}"),
            );
        }
        if entry["blocking"] != *blocking {
            found(
                format!("register-blocking:{code}"),
                format!("raised with blocking {blocking}"),
            );
        }
    }
    findings
}

/// Every detector of the table over one set of observations and registers.
pub fn battery(
    cases: &[Case],
    observed: &[Observed],
    mapping: &Value,
    register: &Value,
) -> Vec<Finding> {
    let mut findings: Vec<Finding> = cases
        .iter()
        .zip(observed)
        .flat_map(|(case, seen)| judge(case, seen, register))
        .collect();
    findings.extend(reconcile(cases, observed, mapping, register));
    findings
}

/// An orders document with one more construct declaration and a type of it.
fn constructed(shape: &str, members: Value, extra: Value) -> Input {
    with(orders(), |ir| {
        push(
            ir,
            "/constructs",
            json!({
                "kind": {"module": "agent-ix/spec-objects-business", "name": "probe_kind"},
                "moduleVersion": "0.4.0",
                "construct": {
                    "identity": "none", "shape": shape, "members": members,
                    "references": {}, "rules": [], "meaning": "filament.meaning.namespace"
                }
            }),
        );
        let mut node = ir["types"][7].clone();
        node["identity"] = json!("ix://agent-ix/orders/ProbeKind");
        node["displayName"] = json!("ProbeKind");
        node["kind"] = json!({"module": "agent-ix/spec-objects-business", "name": "probe_kind"});
        node["constraints"] = json!([]);
        for (key, value) in extra.as_object().unwrap() {
            if value.is_null() {
                node.as_object_mut().unwrap().remove(key);
            } else {
                node[key] = value.clone();
            }
        }
        push(ir, "/types", node);
    })
}

fn tuple() -> Input {
    let origin = orders()["types"][7]["origin"].clone();
    constructed(
        "tuple",
        json!({"positions": "required"}),
        json!({
            "target": null,
            "positions": [{
                "identity": "ix://agent-ix/orders/ProbeKind/p0",
                "typeRef": "ix://agent-ix/orders/String",
                "origin": origin,
            }],
        }),
    )
}

fn refusals(table: &mut Vec<Case>) {
    table.extend([
        Case {
            name: "an alias construct is a newtype over its target",
            rows: &["shape:alias"],
            codes: &[],
            build: || constructed("alias", json!({"target": "required"}), json!({})),
            expect: Expect::Emits(&[("src/types/probe_kind.rs", "pub struct ProbeKind(")]),
        },
        Case {
            name: "the seam refuses a tuple construct before the backend runs",
            rows: &["shape:tuple"],
            codes: &[],
            build: tuple,
            expect: Expect::Refuses("UNSUPPORTED_CONSTRUCT_SHAPE", "/types/24"),
        },
        Case {
            name: "the backend itself refuses a tuple that reaches it",
            rows: &["shape:tuple", "unknownPolicy:tuple"],
            codes: &["UNSUPPORTED_CONSTRUCT"],
            build: || Input {
                direct: true,
                ..tuple()
            },
            expect: Expect::Refuses("UNSUPPORTED_CONSTRUCT", "/ir/types/24"),
        },
        Case {
            name: "an identity field without equality and hashing is refused",
            rows: &[],
            codes: &["UNSUPPORTED_CONSTRUCT"],
            build: || {
                with(orders(), |ir| {
                    set(
                        ir,
                        "/types/6/fields/0/typeRef",
                        json!("ix://filament/native/Float64"),
                    );
                })
            },
            expect: Expect::Refuses("UNSUPPORTED_CONSTRUCT", "/ir/types/6"),
        },
        Case {
            name: "the schema keeps a rational scalar out of the scalar kind",
            rows: &[],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    let node = scalar_type(ir, "Ratio", "rational");
                    push(ir, "/types", node);
                })
            },
            expect: Expect::Refuses("SCHEMA_VIOLATION", "/ir/types/10/kind"),
        },
        Case {
            name: "a scalar the table does not map is refused by the backend",
            rows: &[],
            codes: &["UNSUPPORTED_SCALAR"],
            build: || Input {
                direct: true,
                ..with(core(), |ir| {
                    let node = scalar_type(ir, "Ratio", "rational");
                    push(ir, "/types", node);
                })
            },
            expect: Expect::Refuses("UNSUPPORTED_SCALAR", "/ir/types/10"),
        },
        Case {
            name: "an enum variant with a payload is refused",
            rows: &[],
            codes: &["PAYLOAD_ON_ENUM_VARIANT"],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/3/variants/0/payloadType", json!(id("Text")));
                })
            },
            expect: Expect::Refuses("PAYLOAD_ON_ENUM_VARIANT", "/ir/types/3/variants/0"),
        },
        Case {
            name: "a bound on a duration is unordered",
            rows: &[],
            codes: &["UNORDERED_SUBJECT"],
            build: || {
                with(core(), |ir| {
                    let mut node = scalar_type(ir, "Span", "duration");
                    node["constraints"] =
                        json!([constraint("Span", "min", json!({"value": "PT1S"}))]);
                    push(ir, "/types", node);
                })
            },
            expect: Expect::Refuses("UNORDERED_SUBJECT", "/ir/types/10/constraints/0"),
        },
        Case {
            name: "an unknown format is refused",
            rows: &[],
            codes: &["UNKNOWN_FORMAT"],
            build: || {
                with(core(), |ir| {
                    let mut node = scalar_type(ir, "Shaped", "string");
                    node["constraints"] = json!([constraint(
                        "Shaped",
                        "format",
                        json!({"name": "acme:nothing"})
                    )]);
                    push(ir, "/types", node);
                })
            },
            expect: Expect::Refuses("UNKNOWN_FORMAT", "/ir/types/10/constraints/0"),
        },
        Case {
            name: "a pattern outside the declared subset is refused",
            rows: &[],
            codes: &["UNSUPPORTED_PATTERN"],
            build: || {
                with(core(), |ir| {
                    let mut node = scalar_type(ir, "Matched", "string");
                    node["constraints"] = json!([constraint(
                        "Matched",
                        "pattern",
                        json!({"regex": "(?<=a)b", "dialect": "ecma-262"})
                    )]);
                    push(ir, "/types", node);
                })
            },
            expect: Expect::Refuses("UNSUPPORTED_PATTERN", "/ir/types/10/constraints/0"),
        },
        Case {
            name: "a keyword that does not apply to its subject is refused",
            rows: &[],
            codes: &["CONSTRAINT_NOT_APPLICABLE"],
            build: || {
                with(core(), |ir| {
                    let mut node = scalar_type(ir, "Whole", "integer");
                    node["constraints"] =
                        json!([constraint("Whole", "minLength", json!({"value": 1}))]);
                    push(ir, "/types", node);
                })
            },
            expect: Expect::Refuses("CONSTRAINT_NOT_APPLICABLE", "/ir/types/10/constraints/0"),
        },
        Case {
            name: "an operand of the wrong JSON type is refused",
            rows: &[],
            codes: &["INVALID_OPERAND"],
            build: || {
                with(core(), |ir| {
                    let mut node = scalar_type(ir, "Bounded", "integer");
                    node["constraints"] =
                        json!([constraint("Bounded", "min", json!({"value": "x"}))]);
                    push(ir, "/types", node);
                })
            },
            expect: Expect::Refuses(
                "INVALID_OPERAND",
                "/ir/types/10/constraints/0/operands/value",
            ),
        },
        Case {
            name: "a reference to nothing is refused",
            rows: &[],
            codes: &["UNRESOLVED_TYPE_REF"],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/8/fields/0/typeRef", json!(id("Missing")));
                })
            },
            expect: Expect::Refuses("UNRESOLVED_TYPE_REF", "/ir/types/8/fields/0/typeRef"),
        },
        Case {
            name: "a dropped type that a retained type uses is a loss",
            rows: &[],
            codes: &["UNDECLARED_LOSS", "DECLARED_LOSS"],
            build: || Input {
                omissions: vec![id("Text")],
                ..input(core())
            },
            expect: Expect::Refuses("UNDECLARED_LOSS", "/ir/types/8"),
        },
        Case {
            name: "a dropped type nothing uses is a declared loss",
            rows: &[],
            codes: &["DECLARED_LOSS"],
            build: || {
                let mut ir = core();
                let node = scalar_type(&ir, "Spare", "string");
                push(&mut ir, "/types", node);
                Input {
                    omissions: vec![id("Spare")],
                    ..input(ir)
                }
            },
            expect: Expect::Warns(
                "DECLARED_LOSS",
                "/ir/types/10",
                &[("src/types/text.rs", "pub struct Text(String);")],
            ),
        },
        Case {
            name: "a name that derives nothing is refused",
            rows: &[],
            codes: &["UNRENDERABLE_NAME"],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/0/displayName", json!("---"));
                })
            },
            expect: Expect::Refuses("UNRENDERABLE_NAME", "/ir/types/0"),
        },
        Case {
            name: "two identities deriving one name collide",
            rows: &[],
            codes: &["NAME_COLLISION"],
            build: || {
                with(core(), |ir| {
                    let mut node = scalar_type(ir, "Text", "string");
                    node["identity"] = json!(id("Other/Text"));
                    push(ir, "/types", node);
                })
            },
            expect: Expect::Refuses("NAME_COLLISION", "/ir/types/10"),
        },
        Case {
            name: "the diagnostic limit truncates and says so",
            rows: &[],
            codes: &["DIAGNOSTIC_LIMIT_REACHED", "NAME_COLLISION"],
            build: || Input {
                limits: vec![("maxDiagnostics", 1)],
                ..with(core(), |ir| {
                    for (name, other) in [("Text", "A/Text"), ("Count", "B/Count")] {
                        let mut node = scalar_type(ir, name, "string");
                        node["identity"] = json!(id(other));
                        push(ir, "/types", node);
                    }
                })
            },
            expect: Expect::Refuses("NAME_COLLISION", "/ir/types/11"),
        },
    ]);
}

fn reserved(name: &'static str) -> Input {
    with(core(), |ir| {
        let mut node = scalar_type(ir, name, "string");
        node["identity"] = json!(id(name));
        push(ir, "/types", node);
    })
}

/// Seam refusals, name resolution and unknown-policy variants around the rows.
fn boundaries(table: &mut Vec<Case>) {
    table.extend([
        Case {
            name: "the seam refuses a document past maxNodes",
            rows: &[],
            codes: &[],
            build: || Input {
                limits: vec![("maxNodes", 5)],
                ..input(core())
            },
            expect: Expect::Refuses("LIMIT_MAX_NODES", "/ir"),
        },
        Case {
            name: "the seam refuses a document past maxDepth",
            rows: &[],
            codes: &[],
            build: || Input {
                limits: vec![("maxDepth", 2)],
                ..input(core())
            },
            expect: Expect::Refuses("LIMIT_MAX_DEPTH", "/ir"),
        },
        Case {
            name: "the seam refuses a collection past maxCollectionItems",
            rows: &[],
            codes: &[],
            build: || Input {
                limits: vec![("maxCollectionItems", 2)],
                ..input(core())
            },
            expect: Expect::Refuses("LIMIT_MAX_COLLECTION_ITEMS", "/ir/types/8/fields"),
        },
        Case {
            name: "the seam refuses a document past maxInputBytes",
            rows: &[],
            codes: &[],
            build: || Input {
                limits: vec![("maxInputBytes", 100)],
                ..input(core())
            },
            expect: Expect::Refuses("LIMIT_MAX_INPUT_BYTES", "/ir"),
        },
        Case {
            name: "the seam refuses an output root that escapes",
            rows: &[],
            codes: &[],
            build: || Input {
                output_root: Some("../escape"),
                ..input(core())
            },
            expect: Expect::Refuses("INVALID_REQUEST", "/outputRoot"),
        },
        Case {
            name: "the seam refuses an absolute output root",
            rows: &[],
            codes: &[],
            build: || Input {
                output_root: Some("/absolute"),
                ..input(core())
            },
            expect: Expect::Refuses("INVALID_REQUEST", "/outputRoot"),
        },
        Case {
            name: "a surfacing enum keeps the catch-all variant",
            rows: &["unknownPolicy:variants/surface"],
            codes: &["UNKNOWN_MEMBER_SURFACED"],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/3/unknownPolicy", json!("surface"))
                })
            },
            expect: Expect::Emits(&[
                ("src/types/status.rs", "Unknown(String),"),
                (
                    "src/types/status.rs",
                    "agent-ix.rust-backend.UNKNOWN_MEMBER_SURFACED",
                ),
            ]),
        },
        Case {
            name: "a preserving union keeps the unrecognised tag and payload",
            rows: &["unknownPolicy:variants/preserve"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/6/unknownPolicy", json!("preserve"))
                })
            },
            expect: Expect::Emits(&[(
                "src/types/payload.rs",
                "Unknown(crate::support::UnknownVariant),",
            )]),
        },
        Case {
            name: "a variant already spelled as its identifier needs no rename",
            rows: &["kind:enum"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/3/variants/0/name", json!("Draft"));
                    set(ir, "/types/8/fields/3/defaultValue", json!("Draft"));
                })
            },
            expect: Expect::Emits(&[("src/types/status.rs", "    Draft,\n")]),
        },
        Case {
            name: "two variants deriving one identifier collide",
            rows: &[],
            codes: &["NAME_COLLISION"],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/3/variants/1/name", json!("DRAFT"))
                })
            },
            expect: Expect::Refuses("NAME_COLLISION", "/ir/types/3"),
        },
        Case {
            name: "a type named Box yields to its package prefix",
            rows: &["name:reserved-resolution"],
            codes: &[],
            build: || reserved("Box"),
            expect: Expect::Emits(&[("src/types/box.rs", "pub struct ConformanceBox(String);")]),
        },
        Case {
            name: "a type named Option yields to its package prefix",
            rows: &["name:reserved-resolution"],
            codes: &[],
            build: || reserved("Option"),
            expect: Expect::Emits(&[(
                "src/types/option.rs",
                "pub struct ConformanceOption(String);",
            )]),
        },
        Case {
            name: "a type named Result yields to its package prefix",
            rows: &["name:reserved-resolution"],
            codes: &[],
            build: || reserved("Result"),
            expect: Expect::Emits(&[(
                "src/types/result.rs",
                "pub struct ConformanceResult(String);",
            )]),
        },
        Case {
            name: "a prefixed name that is itself taken collides",
            rows: &["name:reserved-resolution"],
            codes: &["NAME_COLLISION"],
            build: || {
                with(reserved("Vec").ir, |ir| {
                    let mut node = scalar_type(ir, "ConformanceVec", "string");
                    node["identity"] = json!(id("Other/ConformanceVec"));
                    push(ir, "/types", node);
                })
            },
            expect: Expect::Refuses("NAME_COLLISION", "/ir/types/11"),
        },
        Case {
            name: "a nullable identity field is refused",
            rows: &[],
            codes: &["UNSUPPORTED_CONSTRUCT"],
            build: || {
                with(orders(), |ir| {
                    set(ir, "/types/6/fields/0/nullable", json!(true))
                })
            },
            expect: Expect::Refuses("UNSUPPORTED_CONSTRUCT", "/ir/types/6"),
        },
        Case {
            name: "an integer default is a serde default",
            rows: &["defaultKind:semantic"],
            codes: &[],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/8/fields/2/typeRef", json!(id("Count")));
                    set(ir, "/types/8/fields/2/defaultKind", json!("semantic"));
                    set(ir, "/types/8/fields/2/defaultValue", json!("7"));
                })
            },
            expect: Expect::Emits(&[(NODE, "default_elapsed")]),
        },
        Case {
            name: "an integer default outside the bound is refused",
            rows: &["defaultKind:semantic"],
            codes: &["UNREPRESENTABLE_DEFAULT_VALUE"],
            build: || {
                with(core(), |ir| {
                    set(ir, "/types/8/fields/2/typeRef", json!(id("Count")));
                    set(ir, "/types/8/fields/2/defaultKind", json!("semantic"));
                    set(ir, "/types/8/fields/2/defaultValue", json!("-1"));
                })
            },
            expect: Expect::Refuses(
                "UNREPRESENTABLE_DEFAULT_VALUE",
                "/ir/types/8/fields/2/defaultValue",
            ),
        },
    ]);
}
