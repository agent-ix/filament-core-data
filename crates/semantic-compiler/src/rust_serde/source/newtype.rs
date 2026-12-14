//! Source renderer for checked transparent Rust newtypes.

use super::checks::{self, BoundDisposition, Constraint, Subject};
use crate::rust_serde::constraints::{Bound, Check};
use crate::rust_serde::envelope::doc_comments;
use crate::rust_serde::literals::{
    call, deserialize_header, impl_header, inherent_header, rust_string, tuple_struct, width,
};
use agent_ix_semantic_ir::schema::MAX_SAFE_INTEGER;
use ix_trace_rs::implements;

const RETURN: &str = "Result<Self, crate::support::ValidationError>";

/// A scalar, alias, sequence, map or reference rendered as a Rust newtype.
pub struct Newtype<'a> {
    /// Source identity used for generated documentation and implicit constraints.
    pub identity: &'a str,
    /// Type name as the document declares it.
    pub display_name: &'a str,
    /// Declared IR kind.
    pub kind: &'a str,
    /// The declared unknown-member policy retained as metadata.
    pub unknown_policy: &'a str,
    /// The resolved Rust type name.
    pub name: &'a str,
    /// The Rust name used in generated private constants.
    pub constant: &'a str,
    /// Documentation parts derived from the declaration.
    pub docs: &'a [String],
    /// Rust representation inside the newtype boundary.
    pub inner: &'a str,
    /// Kernel scalar name for the declaration's own scalar.
    pub scalar: Option<&'a str>,
    /// Kernel scalar name after resolving alias wrappers.
    pub subject_scalar: Option<&'a str>,
    /// Expression that reaches the checked subject from the constructor value.
    pub subject: &'a str,
    /// Collection item representation used to render equality checks.
    pub item_type: Option<&'a str>,
    /// Kernel scalar for collection item equality.
    pub item_scalar: Option<&'a str>,
    /// Precision and scale for a policy-bound Decimal wrapper.
    pub decimal: Option<(u64, u64)>,
    /// Whether deserialization expects the canonical integer string form.
    pub wide_integer: bool,
    /// Whether the declaration contributes to an identity key.
    pub derives_hash: bool,
}

fn parts(lines: &mut Vec<String>, parts: &[&str]) {
    lines.extend(parts.iter().map(|part| (*part).to_owned()));
}

/// A method signature, with its parameter on its own line when the signature
/// is wider than the line limit.
fn accessor(name: &str, receiver: &str, returned: &str) -> Vec<String> {
    let line = format!("    pub fn {name}({receiver}) -> {returned} {{");
    if width(&line) <= 100 {
        return vec![line];
    }
    let close = format!("    ) -> {returned}");
    let mut lines = vec![
        format!("    pub fn {name}("),
        format!("        {receiver},"),
    ];
    if width(&close) < 95 {
        lines.push(format!("{close} {{"));
    } else {
        // A return type wider than the line leaves rustfmt no room to indent the brace.
        let brace = if width(&close) > 102 { "{" } else { "    {" };
        lines.extend([close, brace.to_owned()]);
    }
    lines
}

fn signature(inner: &str) -> Vec<String> {
    let line = format!("    pub fn try_new(value: {inner}) -> {RETURN} {{");
    if width(&line) <= 100 {
        vec![line]
    } else {
        vec![
            "    pub fn try_new(".to_owned(),
            format!("        value: {inner},"),
            format!("    ) -> {RETURN} {{"),
        ]
    }
}

fn implicit_checks(lines: &mut Vec<String>, model: &Newtype<'_>, constraints: &[Constraint<'_>]) {
    let (lower, upper) = integer_bounds(constraints);
    if model.scalar != Some("integer") && lower.is_none() && upper.is_none() {
        return;
    }
    let identity = lower
        .or(upper)
        .map_or(model.identity, |endpoint| endpoint.constraint.identity);
    let ty = match model.inner {
        "i128" | "u64" => model.inner,
        _ => "i64",
    };
    for (needs_guard, word, operator, bound) in [
        (
            lower.is_none() && ty != "u64",
            "min",
            "<",
            -MAX_SAFE_INTEGER,
        ),
        (upper.is_none(), "max", ">", MAX_SAFE_INTEGER),
    ] {
        if needs_guard {
            lines.push(format!("        if value {operator} {bound}{ty} {{"));
            lines.extend(checks::failure(
                "            ",
                identity,
                word,
                &bound.to_string(),
                None,
            ));
            lines.push("        }".to_owned());
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Endpoint<'a, 'b> {
    value: i128,
    constraint: &'a Constraint<'b>,
    text: &'b str,
}

pub(super) fn integer_bounds<'a, 'b>(
    constraints: &'a [Constraint<'b>],
) -> (Option<Endpoint<'a, 'b>>, Option<Endpoint<'a, 'b>>) {
    let mut lower: Option<Endpoint<'_, '_>> = None;
    let mut upper: Option<Endpoint<'_, '_>> = None;
    for constraint in constraints {
        let Check::Integer(bound, text) = constraint.check else {
            continue;
        };
        let value = text.parse::<i128>().expect("admitted integer bound");
        if matches!(bound, Bound::Min | Bound::ExclusiveMin) {
            let value = value.saturating_add(i128::from(bound == Bound::ExclusiveMin));
            if lower.is_none_or(|previous| value > previous.value) {
                lower = Some(Endpoint {
                    value,
                    constraint,
                    text,
                });
            }
        } else {
            let value = value.saturating_sub(i128::from(bound == Bound::ExclusiveMax));
            if upper.is_none_or(|previous| value < previous.value) {
                upper = Some(Endpoint {
                    value,
                    constraint,
                    text,
                });
            }
        }
    }
    (lower, upper)
}

pub(super) fn impossible<'a, 'b>(
    subject: &Subject<'_>,
    constraints: &'a [Constraint<'b>],
) -> Option<(&'a Constraint<'b>, &'b str)> {
    for constraint in constraints {
        let Check::Integer(bound, text) = constraint.check else {
            continue;
        };
        let value = text.parse::<i128>().expect("admitted integer bound");
        if matches!(
            checks::integer_disposition(subject, bound, value),
            BoundDisposition::Outside
        ) {
            return Some((constraint, text));
        }
    }
    match integer_bounds(constraints) {
        (Some(min), Some(max)) if min.value > max.value => Some((min.constraint, min.text)),
        _ => None,
    }
}

#[implements("FR-057-AC-1", "FR-060-AC-16")]
fn constructor<'a>(
    lines: &mut Vec<String>,
    model: &Newtype<'a>,
    subject: &Subject<'a>,
    constraints: &[Constraint<'a>],
) {
    lines.extend(signature(model.inner));
    if let Some((precision, scale)) = model
        .decimal
        .filter(|_| model.scalar == Some("decimal") && model.inner == "crate::support::Decimal")
    {
        let args = [
            rust_string(model.identity),
            rust_string("decimal"),
            rust_string(""),
            rust_string("the declared decimal policy"),
            "&value".to_owned(),
        ];
        lines.push(format!(
            "        let value = crate::support::decimal_normalize(&value, {precision}, {scale}).ok_or_else(|| {{"
        ));
        lines.extend(call(
            "            ",
            "crate::support::ValidationError::with_input",
            &args,
            "",
        ));
        lines.push("        })?;".to_owned());
    }
    if matches!(model.scalar, Some("number" | "float32" | "float64"))
        && matches!(model.inner, "f32" | "f64")
    {
        lines.push("        if !value.is_finite() {".to_owned());
        lines.extend(checks::failure(
            "            ",
            model.identity,
            "finite",
            "a finite number",
            None,
        ));
        lines.push("        }".to_owned());
    }
    if let Some((constraint, text)) = impossible(subject, constraints) {
        lines.push("        let _ = value;".to_owned());
        lines.extend(checks::failure(
            "        ",
            constraint.identity,
            constraint.keyword,
            text,
            None,
        ));
        return;
    }
    implicit_checks(lines, model, constraints);
    let rendered: Vec<_> = constraints
        .iter()
        .enumerate()
        .flat_map(|(index, constraint)| checks::render(subject, constraint, index, 12))
        .collect();
    if !rendered.is_empty() {
        lines.push("        {".to_owned());
        lines.extend(rendered);
        lines.push("        }".to_owned());
    }
    lines.push("        Ok(Self(value))".to_owned());
}

fn deserialize(lines: &mut Vec<String>, model: &Newtype<'_>) {
    let name = model.name;
    let inner = model.inner;
    if model.wide_integer {
        lines.extend(impl_header("impl serde::Serialize", name));
        parts(
            lines,
            &[
                "    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>",
                "    where",
                "        S: serde::Serializer,",
                "    {",
                "        serializer.serialize_str(&self.0.to_string())",
                "    }",
                "}",
                "",
            ],
        );
    }
    let path = if model.wide_integer {
        "serde::Deserialize"
    } else {
        "Deserialize"
    };
    lines.extend(deserialize_header(path, name));
    parts(
        lines,
        &[
            "    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>",
            "    where",
            "        D: serde::Deserializer<'de>,",
            "    {",
        ],
    );
    if model.wide_integer {
        lines.push(
            "        let wire = <String as serde::Deserialize>::deserialize(deserializer)?;"
                .to_owned(),
        );
        lines.push(format!(
            "        let inner = crate::support::parse_canonical_integer::<{inner}>(&wire)"
        ));
        lines.push("            .map_err(serde::de::Error::custom)?;".to_owned());
    } else if model.scalar == Some("float32") && inner == "f32" {
        parts(lines, &[
            "        let wire = <f64 as serde::Deserialize>::deserialize(deserializer)?;",
            "        if !wire.is_finite() || !(wire as f32).is_finite() {",
            "            return Err(serde::de::Error::custom(\"float32 is outside its finite range\"));",
            "        }",
            "        let inner = wire as f32;",
        ]);
    } else {
        let call_text = format!("<{inner} as Deserialize>::deserialize(deserializer)?;");
        let inline = format!("        let inner = {call_text}");
        if width(&inline) <= 100 {
            lines.push(inline);
        } else if width(&call_text) + 12 <= 100 {
            lines.push("        let inner =".to_owned());
            lines.push(format!("            {call_text}"));
        } else if width(&format!(
            "        let inner = <{inner} as Deserialize>::deserialize("
        )) < 100
        {
            lines.push(format!(
                "        let inner = <{inner} as Deserialize>::deserialize("
            ));
            lines.push("            deserializer,".to_owned());
            lines.push("        )?;".to_owned());
        } else {
            lines.push("        let inner =".to_owned());
            lines.extend(call(
                "            ",
                &format!("<{inner} as Deserialize>::deserialize"),
                &["deserializer".to_owned()],
                "?;",
            ));
        }
    }
    parts(
        lines,
        &[
            "        Self::try_new(inner).map_err(serde::de::Error::custom)",
            "    }",
            "}",
        ],
    );
}

/// Renders a checked Rust newtype. Deserialization always uses its constructor.
#[implements("FR-054-AC-2", "FR-054-AC-21")]
pub fn render_newtype<'a>(model: &Newtype<'a>, constraints: &[Constraint<'a>]) -> String {
    let subject = Subject {
        constant: model.constant,
        scalar: model.subject_scalar,
        inner: model.inner,
        value: model.subject,
        item_type: model.item_type,
        item_scalar: model.item_scalar,
        wrapper_depth: 0,
    };
    let mut lines = super::inert_header(
        model.display_name,
        model.identity,
        model.kind,
        model.unknown_policy,
    );
    if !model.wide_integer {
        lines.push("use serde::{Deserialize, Serialize};".to_owned());
        lines.push(String::new());
    }
    lines.extend(checks::constants(&subject, constraints));
    let mut comments = String::new();
    doc_comments(&mut comments, model.docs, "");
    lines.extend(comments.lines().map(str::to_owned));
    let derive = match (model.derives_hash, model.wide_integer) {
        (true, true) => "#[derive(Clone, Debug, PartialEq, Eq, Hash)]",
        (true, false) => "#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize)]",
        (false, true) => "#[derive(Clone, Debug, PartialEq)]",
        (false, false) => "#[derive(Clone, Debug, PartialEq, Serialize)]",
    };
    lines.push(derive.to_owned());
    if !model.wide_integer {
        lines.push("#[serde(transparent)]".to_owned());
    }
    let name = model.name;
    let inner = model.inner;
    lines.extend(tuple_struct(name, inner));
    lines.push(String::new());
    lines.extend(inherent_header(name));
    parts(
        &mut lines,
        &[
            "    /// Builds the value, enforcing every constraint the contract declares",
            "    /// on it. Deserialization routes through this constructor, so a value",
            "    /// that violates a constraint cannot arrive from the wire either.",
        ],
    );
    constructor(&mut lines, model, &subject, constraints);
    parts(&mut lines, &["    }", "", "    /// The wrapped value."]);
    lines.extend(accessor("get", "&self", &format!("&{inner}")));
    parts(
        &mut lines,
        &[
            "        &self.0",
            "    }",
            "",
            "    /// The wrapped value, consuming the newtype.",
        ],
    );
    lines.extend(accessor("into_inner", "self", inner));
    parts(
        &mut lines,
        &[
            "        self.0",
            "    }",
            "",
            "    /// The non-blocking diagnostics this value carries.",
            "    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {",
            "        Vec::new()",
            "    }",
            "}",
            "",
        ],
    );
    deserialize(&mut lines, model);
    lines.push(String::new());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::{render_newtype, Newtype};
    use crate::rust_serde::constraints::lower;
    use crate::rust_serde::envelope::docs;
    use crate::rust_serde::names::{derive, NameCase};
    use crate::rust_serde::source::Constraint;
    use agent_ix_semantic_ir::json::{parse, Json};
    use ix_trace_rs::trace;
    use std::path::Path;

    fn text<'a>(node: &'a Json, key: &str) -> &'a str {
        node.get(key).and_then(Json::as_str).unwrap()
    }

    #[trace("FR-054-AC-1", "FR-054-AC-2", "FR-060-AC-4")]
    #[test]
    fn native_newtypes_match_the_existing_generated_crate_modules() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for base in ["minimal-2-0", "core-2-0", "package-2-0"] {
            let ir = std::fs::read_to_string(root.join(format!("conformance/bases/{base}.json")))
                .unwrap();
            let ir = parse(&ir).unwrap();
            let authored = ir
                .get("ir")
                .unwrap()
                .get("types")
                .and_then(Json::as_array)
                .unwrap();
            let definition = |name| {
                authored
                    .iter()
                    .find(|node| text(node, "displayName") == name)
            };
            for (name, inner, target, subject_scalar) in [
                ("Text", "String", "Text", Some("string")),
                ("Count", "i64", "Count", Some("integer")),
                ("Millis", "i64", "Count", Some("integer")),
                ("TextList", "Vec<crate::Text>", "TextList", None),
                (
                    "TextMap",
                    "::std::collections::BTreeMap<String, crate::Text>",
                    "TextMap",
                    None,
                ),
                (
                    "NodeRef",
                    "crate::support::SemanticIdentity",
                    "NodeRef",
                    None,
                ),
            ] {
                let Some(node) = definition(name) else {
                    continue;
                };
                let target = definition(target).unwrap();
                let constraints = target
                    .get("constraints")
                    .and_then(Json::as_array)
                    .unwrap_or_default()
                    .iter()
                    .map(|node| Constraint {
                        identity: text(node, "identity"),
                        keyword: text(node, "keyword"),
                        check: lower(node, text(target, "kind"), subject_scalar).unwrap(),
                    })
                    .collect::<Vec<_>>();
                let identity = text(node, "identity");
                let roles: Vec<_> = node
                    .get("roles")
                    .and_then(Json::as_array)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(Json::as_str)
                    .collect();
                let doc = docs(identity, name, Some(name), &roles, None);
                let expected_name = derive(name, identity, NameCase::Snake).unwrap();
                let actual = render_newtype(
                    &Newtype {
                        identity,
                        display_name: name,
                        kind: text(node, "kind"),
                        unknown_policy: text(node, "unknownPolicy"),
                        name,
                        constant: &derive(name, identity, NameCase::Constant).unwrap(),
                        docs: &doc,
                        inner,
                        scalar: node.get("scalar").and_then(Json::as_str),
                        subject_scalar,
                        subject: "value",
                        item_type: None,
                        item_scalar: None,
                        decimal: None,
                        wide_integer: false,
                        derives_hash: false,
                    },
                    &constraints,
                );
                let expected = std::fs::read_to_string(root.join(format!(
                    "test/fixtures/rust-serde/goldens/{base}/src/types/{expected_name}.rs"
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
}
