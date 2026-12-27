//! Source renderer for Rust enums and adjacently tagged unions.

use crate::rust_serde::envelope::{doc_comments, escape_doc};
use crate::rust_serde::literals::{
    call, const_item, deserialize_header, inherent_header, rust_string, struct_header, width,
    Literal,
};
use crate::rust_serde::names::serde_rename;
use ix_trace_rs::implements;

const SERDE_SERIALIZE: &str =
    "    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>";
const SERDE_DESERIALIZE: &str = "    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>";
const SERIALIZER: &str = "        S: serde::Serializer,";
const DESERIALIZER: &str = "        D: serde::Deserializer<'de>,";

/// One member of a generated enum or union.
pub struct Variant<'a> {
    /// The variant's Rust identifier.
    pub identifier: &'a str,
    /// The tag or wire value written by Serde.
    pub wire: &'a str,
    /// The Rust payload type of a data-bearing variant.
    pub payload: Option<&'a str>,
    /// Derived documentation for this variant.
    pub docs: &'a [String],
}

/// A planned enum or union with its mapped variant declarations.
pub struct Enumeration<'a> {
    /// Semantic identity used in public documentation and diagnostics.
    pub identity: &'a str,
    /// Display name declared by the source.
    pub display_name: &'a str,
    /// The chosen Rust type name.
    pub name: &'a str,
    /// Documentation parts derived from the declaration.
    pub docs: &'a [String],
    /// Whether the wire shape is adjacent tag and optional payload.
    pub union: bool,
    /// Whether this union serializes as its payload without an adjacent tag.
    pub untagged: bool,
    /// Unknown variant policy declared in the Semantic IR.
    pub unknown_policy: &'a str,
    /// Variants in document order.
    pub variants: &'a [Variant<'a>],
}

fn lines(output: &mut Vec<String>, values: &[&str]) {
    output.extend(values.iter().map(|line| (*line).to_owned()));
}

fn docs(output: &mut Vec<String>, parts: &[String], indentation: &str) {
    let mut rendered = String::new();
    doc_comments(&mut rendered, parts, indentation);
    output.extend(rendered.lines().map(str::to_owned));
}

fn arm(output: &mut Vec<String>, pattern: &str, body: &str) {
    let inline = format!("            {pattern} => {body},");
    if width(&inline) <= 100 || width(body) > 84 {
        output.push(inline);
    } else {
        output.push(format!("            {pattern} => {{"));
        output.push(format!("                {body}"));
        output.push("            }".to_owned());
    }
}

fn serialization(output: &mut Vec<String>, name: &str, begin: &str) {
    output.push(format!("impl Serialize for {name} {{"));
    lines(
        output,
        &[SERDE_SERIALIZE, "    where", SERIALIZER, "    {", begin],
    );
}

fn deserialization(output: &mut Vec<String>, name: &str) {
    output.extend(deserialize_header("Deserialize", name));
    lines(
        output,
        &[SERDE_DESERIALIZE, "    where", DESERIALIZER, "    {"],
    );
}

fn string_serde(model: &Enumeration<'_>, output: &mut Vec<String>) {
    let name = model.name;
    serialization(
        output,
        name,
        "        serializer.serialize_str(match self {",
    );
    for variant in model.variants {
        arm(
            output,
            &format!("{name}::{}", variant.identifier),
            &rust_string(variant.wire),
        );
    }
    arm(output, &format!("{name}::Unknown(tag)"), "tag.as_str()");
    lines(output, &["        })", "    }", "}", ""]);

    deserialization(output, name);
    lines(
        output,
        &[
            "        let tag = String::deserialize(deserializer)?;",
            "        Ok(match tag.as_str() {",
        ],
    );
    for variant in model.variants {
        arm(
            output,
            &rust_string(variant.wire),
            &format!("{name}::{}", variant.identifier),
        );
    }
    arm(output, "_", &format!("{name}::Unknown(tag)"));
    lines(output, &["        })", "    }", "}"]);
}

fn union_serializer(model: &Enumeration<'_>, output: &mut Vec<String>) {
    let name = model.name;
    serialization(output, name, "        match self {");
    for variant in model.variants {
        let member = variant.identifier;
        let mut arguments = vec!["serializer".to_owned(), rust_string(variant.wire)];
        let (pattern, function) = if variant.payload.is_some() {
            arguments.push("payload".to_owned());
            (
                format!("{name}::{member}(payload)"),
                "crate::support::serialize_adjacent_payload",
            )
        } else {
            (
                format!("{name}::{member}"),
                "crate::support::serialize_adjacent_unit",
            )
        };
        let inline = call(
            "            ",
            &format!("{pattern} => {function}"),
            &arguments,
            ",",
        );
        if inline.len() == 1 {
            output.extend(inline);
            continue;
        }
        let body = call("                ", function, &arguments, "");
        if body.len() == 1 || variant.payload.is_none() {
            output.push(format!("            {pattern} => {{"));
            output.extend(body);
            output.push("            }".to_owned());
        } else {
            output.extend(inline);
        }
    }
    arm(
        output,
        &format!("{name}::Unknown(unknown)"),
        "unknown.serialize(serializer)",
    );
    lines(output, &["        }", "    }", "}", ""]);
}

/// Emits the reader of a union, which takes `kind` and `value` in either order.
///
/// serde's own adjacent reader holds an early `value` in a buffer that keeps
/// neither 128-bit integers nor the number form of `serde_json`, so a closed
/// union uses this reader too.
fn union_visitor(model: &Enumeration<'_>, output: &mut Vec<String>, catch_all: bool) {
    let name = model.name;
    if !catch_all {
        let tags = model
            .variants
            .iter()
            .map(|variant| Literal::atom(rust_string(variant.wire)))
            .collect();
        output.extend(const_item("", "VARIANTS", "&[&str]", &Literal::Slice(tags)));
        output.push(String::new());
    }
    let taken = catch_all
        || model
            .variants
            .iter()
            .any(|variant| variant.payload.is_some());
    deserialization(output, name);
    output.push(format!(
        "        deserializer.deserialize_map({name}Visitor)"
    ));
    lines(output, &["    }", "}", ""]);
    output.push(format!("struct {name}Visitor;"));
    output.push(String::new());
    output.push(format!(
        "impl<'de> serde::de::Visitor<'de> for {name}Visitor {{"
    ));
    output.push(format!("    type Value = {name};"));
    lines(output, &["", "    fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {"]);
    output.push(format!(
        "        formatter.write_str({})",
        rust_string(&format!("an adjacently tagged {name}"))
    ));
    lines(
        output,
        &[
            "    }",
            "",
            "    fn visit_map<A>(self, mut access: A) -> Result<Self::Value, A::Error>",
            "    where",
            "        A: serde::de::MapAccess<'de>,",
            "    {",
            "        let Some(member) = access.next_key::<String>()? else {",
        ],
    );
    output.extend(call(
        "            ",
        "return Err(serde::de::Error::custom",
        &[rust_string(&format!(
            "an adjacently tagged {name} requires kind"
        ))],
        ");",
    ));
    lines(output, &[
        "        };",
        if taken {
            "        let (tag, mut buffered) = match member.as_str() {"
        } else {
            "        let (tag, buffered) = match member.as_str() {"
        },
        "            \"kind\" => (access.next_value::<String>()?, None),",
        "            \"value\" => {",
        "                let value = access.next_value::<crate::support::BufferedPayload>()?;",
        "                let Some(member) = access.next_key::<String>()? else {",
        "                    return Err(serde::de::Error::missing_field(\"kind\"));",
        "                };",
        "                if member != \"kind\" {",
        "                    return Err(serde::de::Error::unknown_field(&member, &[\"kind\"]));",
        "                }",
        "                (access.next_value::<String>()?, Some(value))",
        "            }",
        "            _ => return Err(serde::de::Error::unknown_field(&member, &[\"kind\", \"value\"])),",
        "        };",
        "        let value = match tag.as_str() {",
    ]);
    for variant in model.variants {
        output.push(format!("            {} => {{", rust_string(variant.wire)));
        if variant.payload.is_some() {
            lines(output, &[
                "                let payload = match buffered.take() {",
                "                    Some(value) => value.read().map_err(serde::de::Error::custom)?,",
                "                    None => crate::support::read_adjacent_payload(&mut access)?,",
                "                };",
            ]);
            output.push(format!(
                "                {name}::{}(payload)",
                variant.identifier
            ));
        } else {
            output.push("                if buffered.is_some() {".to_owned());
            output.extend(call(
                "                    ",
                "return Err(serde::de::Error::custom",
                &[rust_string(
                    "a payload-free variant must omit its value member",
                )],
                ");",
            ));
            output.push("                }".to_owned());
            output.push(format!("                {name}::{}", variant.identifier));
        }
        output.push("            }".to_owned());
    }
    if catch_all {
        lines(output, &[
        "            _ => {",
        "                let unknown = match buffered.take() {",
        "                    Some(value) => crate::support::UnknownVariant::Tagged(tag, value.into()),",
        "                    None => match access.next_key::<String>()? {",
        "                        None => crate::support::UnknownVariant::Tag(tag),",
        "                        Some(member) if member == \"value\" => {",
        "                            crate::support::UnknownVariant::Tagged(tag, access.next_value()?)",
        "                        }",
        "                        Some(member) => {",
        "                            return Err(serde::de::Error::unknown_field(&member, &[\"value\"]));",
        "                        }",
        "                    },",
        "                };",
    ]);
        output.push(format!("                {name}::Unknown(unknown)"));
        output.push("            }".to_owned());
    } else {
        output.push(
            "            _ => return Err(serde::de::Error::unknown_variant(&tag, VARIANTS)),"
                .to_owned(),
        );
    }
    lines(
        output,
        &[
            "        };",
            "        if let Some(member) = access.next_key::<String>()? {",
            "            return Err(serde::de::Error::unknown_field(&member, &[]));",
            "        }",
            "        Ok(value)",
            "    }",
            "}",
        ],
    );
}

fn validate(model: &Enumeration<'_>, output: &mut Vec<String>) {
    output.extend(inherent_header(model.name));
    lines(
        output,
        &[
            "    /// The non-blocking diagnostics this value carries.",
            "    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {",
        ],
    );
    if model.unknown_policy == "surface" {
        output.push(format!(
            "        if let {}::Unknown(unknown) = self {{",
            model.name
        ));
        output.push("            return vec![crate::support::Diagnostic::new(".to_owned());
        output.extend(super::unknown_member_diagnostic("                "));
        let identity = escape_doc(model.identity);
        let tag = if model.union { "{}" } else { "{unknown}" };
        let message = rust_string(&format!("the variant {tag} is not declared by {identity}"));
        let arguments = if model.union {
            format!("{message}, unknown.tag()")
        } else {
            message.clone()
        };
        let inline = format!("                format!({arguments}),");
        if width(&inline) <= 100 {
            output.push(inline);
        } else {
            output.push("                format!(".to_owned());
            if model.union {
                output.push(format!("                    {message},"));
                output.push("                    unknown.tag()".to_owned());
            } else {
                output.push(format!("                    {message}"));
            }
            output.push("                ),".to_owned());
        }
        lines(output, &["            )];", "        }"]);
    }
    lines(output, &["        Vec::new()", "    }", "}"]);
}

/// Renders the closed or unknown-preserving wire representation of a variant set.
#[implements("FR-054-AC-5", "FR-054-AC-6")]
pub fn render_enum(model: &Enumeration<'_>) -> String {
    let catch_all = matches!(model.unknown_policy, "preserve" | "surface");
    let mut output = vec![
        format!("//! {}", escape_doc(model.display_name)),
        "//!".to_owned(),
        format!("//! Semantic identity: {}.", escape_doc(model.identity)),
        String::new(),
        "use serde::{Deserialize, Serialize};".to_owned(),
        String::new(),
    ];
    docs(&mut output, model.docs, "");
    output.push(
        if catch_all {
            "#[derive(Clone, Debug, PartialEq)]"
        } else if model.union && !model.untagged {
            "#[derive(Clone, Debug, PartialEq, Serialize)]"
        } else {
            "#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]"
        }
        .to_owned(),
    );
    if model.union && !catch_all {
        output.push(if model.untagged {
            "#[serde(untagged)]".to_owned()
        } else {
            "#[serde(tag = \"kind\", content = \"value\")]".to_owned()
        });
    }
    output.extend(struct_header("pub enum", model.name, "{"));
    for variant in model.variants {
        docs(&mut output, variant.docs, "    ");
        if let Some(wire) = serde_rename(variant.identifier, variant.wire).filter(|_| !catch_all) {
            output.push(format!("    #[serde(rename = {})]", rust_string(wire)));
        }
        output.push(match variant.payload {
            Some(payload) => format!("    {}({payload}),", variant.identifier),
            None => format!("    {},", variant.identifier),
        });
    }
    if catch_all {
        output.push(
            "    /// A variant the contract does not declare, retained under this".to_owned(),
        );
        let policy = model.unknown_policy;
        output.push(format!("    /// type's \x60{policy}\x60 unknown policy."));
        output.push(
            if model.union {
                "    Unknown(crate::support::UnknownVariant),"
            } else {
                "    Unknown(String),"
            }
            .to_owned(),
        );
    }
    lines(&mut output, &["}", ""]);
    if catch_all {
        if model.union {
            union_serializer(model, &mut output);
            union_visitor(model, &mut output, true);
        } else {
            string_serde(model, &mut output);
        }
        output.push(String::new());
    } else if model.union && !model.untagged {
        union_visitor(model, &mut output, false);
        output.push(String::new());
    }
    validate(model, &mut output);
    output.push(String::new());
    output.join("\n")
}

#[cfg(test)]
mod tests {
    use super::{render_enum, Enumeration, Variant};
    use crate::rust_serde::envelope::docs;
    use crate::rust_serde::names::{derive, NameCase};
    use agent_ix_semantic_ir::json::{parse, Json};
    use ix_trace_rs::trace;
    use std::path::Path;

    fn text<'a>(node: &'a Json, key: &str) -> &'a str {
        node.get(key).and_then(Json::as_str).unwrap()
    }

    #[trace("FR-054-AC-5", "FR-054-AC-6", "FR-060-AC-4")]
    #[test]
    fn variants_match_the_frozen_enum_and_union_modules() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for base in ["core-2-0", "package-2-0"] {
            let ir = std::fs::read_to_string(root.join(format!("conformance/bases/{base}.json")))
                .unwrap();
            let ir = parse(&ir).unwrap();
            let types = ir
                .get("ir")
                .unwrap()
                .get("types")
                .and_then(Json::as_array)
                .unwrap();
            for node in types
                .iter()
                .filter(|node| matches!(text(node, "kind"), "enum" | "union"))
            {
                let union = text(node, "kind") == "union";
                let name = text(node, "displayName");
                let identity = text(node, "identity");
                let roles: Vec<_> = node
                    .get("roles")
                    .and_then(Json::as_array)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(Json::as_str)
                    .collect();
                let doc = docs(identity, name, Some(name), &roles, None);
                let mapped: Vec<_> =
                    node.get("variants")
                        .and_then(Json::as_array)
                        .unwrap()
                        .iter()
                        .map(|variant| {
                            let identity = text(variant, "identity");
                            let wire = text(variant, "name");
                            let fallback = identity.rsplit('/').next().unwrap();
                            let payload = variant.get("payloadType").and_then(Json::as_str).map(
                                |reference| {
                                    format!("crate::{}", reference.rsplit('/').next().unwrap())
                                },
                            );
                            (
                                derive(wire, identity, NameCase::Pascal).unwrap(),
                                wire,
                                docs(
                                    identity,
                                    fallback,
                                    variant.get("displayName").and_then(Json::as_str),
                                    &[],
                                    None,
                                ),
                                payload,
                            )
                        })
                        .collect();
                let variants: Vec<_> = mapped
                    .iter()
                    .map(|(identifier, wire, docs, payload)| Variant {
                        identifier,
                        wire,
                        docs,
                        payload: payload.as_deref(),
                    })
                    .collect();
                let actual = render_enum(&Enumeration {
                    identity,
                    display_name: name,
                    name,
                    docs: &doc,
                    union,
                    untagged: false,
                    unknown_policy: text(node, "unknownPolicy"),
                    variants: &variants,
                });
                let module = derive(name, identity, NameCase::Snake).unwrap();
                let expected = std::fs::read_to_string(root.join(format!(
                    "test/fixtures/rust-serde/goldens/{base}/src/types/{module}.rs"
                )))
                .unwrap();
                assert!(
                    actual == expected,
                    "{base}/{name} differs at {:?}",
                    actual
                        .lines()
                        .zip(expected.lines())
                        .enumerate()
                        .find(|(_, (a, b))| a != b)
                );
            }
        }
    }

    #[trace("FR-054-AC-5")]
    #[test]
    fn adjacent_unit_variants_keep_the_omission_guard_in_both_wire_modes() {
        let guard = "a payload-free variant must omit its value member";
        for unknown_policy in ["reject", "preserve"] {
            let actual = render_enum(&Enumeration {
                identity: "ix://example/UnitUnion",
                display_name: "UnitUnion",
                name: "UnitUnion",
                docs: &[],
                union: true,
                untagged: false,
                unknown_policy,
                variants: &[Variant {
                    identifier: "Chosen",
                    wire: "chosen",
                    payload: None,
                    docs: &[],
                }],
            });
            assert!(actual.contains(guard));
        }
    }

    #[trace("FR-054-AC-35", "FR-155-AC-11")]
    #[test]
    fn untagged_union_uses_serde_untagged_representation() {
        let actual = render_enum(&Enumeration {
            identity: "ix://example/Choice",
            display_name: "Choice",
            name: "Choice",
            docs: &[],
            union: true,
            untagged: true,
            unknown_policy: "reject",
            variants: &[Variant {
                identifier: "Text",
                wire: "text",
                payload: Some("String"),
                docs: &[],
            }],
        });
        assert!(actual.contains("#[serde(untagged)]"));
        assert!(!actual.contains("#[serde(tag = \"kind\""));
        assert!(actual.contains("#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]"));
        assert!(!actual.contains("impl<'de> Deserialize<'de> for Choice"));
    }

    #[trace("FR-054-AC-35", "FR-155-AC-11")]
    #[test]
    fn untagged_union_round_trips_the_payload_without_a_tag() {
        use serde::{Deserialize, Serialize};

        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        #[serde(untagged)]
        enum Choice {
            First { first: String },
            Second { second: i64 },
        }

        let wire = serde_json::json!({"second": 4});
        let parsed: Choice = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(parsed).unwrap(), wire);
    }
}
