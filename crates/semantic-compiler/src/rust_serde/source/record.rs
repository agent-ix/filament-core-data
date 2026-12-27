//! Source renderer for record-shaped Rust and Serde declarations.

mod structural;
mod validation;

pub(crate) use structural::FrameCheck;

use super::checks::{self, Constraint, Subject};
use crate::record_presence::RecordPresence;
use crate::rust_serde::envelope::{doc_comments, escape_doc};
use crate::rust_serde::identity;
use crate::rust_serde::literals::{
    const_item, deserialize_header, impl_header, inherent_header, rust_string, struct_header,
    width, Literal,
};
use crate::rust_serde::names::serde_rename;
use crate::rust_serde::rows::FieldMapping;
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

const UNKNOWN_TYPE: &str = "crate::support::UnknownMembers";
const RETURN: &str = "Result<Self, crate::support::ValidationError>";

/// A record field whose Rust form and source checks are resolved.
pub struct RecordField<'a> {
    /// Authored field including origin, multiplicity and default metadata.
    pub declaration: &'a Json,
    /// Rust identifier in the record and its deserialization shape.
    pub identifier: &'a str,
    /// Public documentation derived from the authored field.
    pub docs: &'a [String],
    /// Selected field mapping including the Serde wire attributes.
    pub mapping: &'a FieldMapping,
    /// The final Rust expression for a representable semantic default.
    pub default: Option<&'a str>,
    /// Whether the member may be absent.
    pub optional: bool,
    /// Whether the member's values admit the JSON null value.
    pub nullable: bool,
    /// Whether the member stores a sequence of values.
    pub collection: bool,
    /// The element type underneath all three field-axis wrappers.
    pub element: &'a str,
    /// The scalar, where one can be reached through the referenced wrappers.
    pub scalar: Option<&'a str>,
    /// The primitive reached by the constraint checks, where known.
    pub primitive: Option<&'a str>,
    /// Precision and scale for a directly represented Decimal.
    pub decimal: Option<(u64, u64)>,
    /// Number of accessors needed to reach the constrained element.
    pub wrapper_depth: usize,
    /// Per-element constraints inherited from the declaration or authored here.
    pub constraints: &'a [Constraint<'a>],
}

impl RecordField<'_> {
    fn text(&self, key: &str) -> &str {
        self.declaration
            .get(key)
            .and_then(Json::as_str)
            .unwrap_or_default()
    }

    fn subject<'b>(&'b self, constant: &'b str, value: &'b str) -> Subject<'b> {
        Subject {
            constant,
            scalar: self.scalar,
            inner: self.primitive.unwrap_or(self.element),
            value,
            item_type: Some(self.element),
            item_scalar: self.scalar,
            wrapper_depth: self.wrapper_depth,
        }
    }

    #[implements("FR-055-AC-2")]
    fn field_constant(&self, record_constant: &str) -> String {
        // Raw identifier syntax belongs only at the start of an identifier.
        let field = self
            .identifier
            .strip_prefix("r#")
            .unwrap_or(self.identifier);
        format!("{record_constant}_{}", field.to_uppercase())
    }
}

/// Model data used in the source of one admitted Rust record.
pub struct Record<'a> {
    /// Semantic identity described by the generated module.
    pub identity: &'a str,
    /// Authored name shown in module documentation.
    pub display_name: &'a str,
    /// Resolved Rust type name.
    pub name: &'a str,
    /// Resolved Rust module name.
    pub module_name: &'a str,
    /// Prefix for private constants belonging to the record.
    pub constant: &'a str,
    /// Declared unknown-member policy.
    pub unknown_policy: &'a str,
    /// Derived parts of the public type documentation.
    pub docs: &'a [String],
    /// Fields in the document's effective field order.
    pub fields: &'a [RecordField<'a>],
    /// Rust member identifiers used for identity equality.
    pub identity_members: &'a [&'a str],
    /// Authored wire names of identity fields, when the kind carries them.
    pub identity_fields: Option<&'a [&'a str]>,
    /// Required record-level member-presence clauses that construction enforces.
    pub(crate) record_presence: Option<RecordPresence>,
}

#[derive(Default)]
pub(crate) struct ConstructRecord<'a> {
    pub(crate) members: &'a [String],
    pub(crate) immutable: bool,
    pub(crate) abstract_record: bool,
    pub(crate) implementations: &'a [String],
    /// The subsetting and subsetted field identities `try_new` checks.
    pub(crate) subsets: &'a [(String, String)],
    /// The receiver frame checks of the record.
    pub(crate) frames: &'a [FrameCheck],
    /// Further associated functions, already rendered.
    pub(crate) methods: &'a [String],
    pub(crate) state_field: Option<&'a str>,
    pub(crate) mutation: Option<&'a StateMutation>,
}

/// Names of the generated trigger and optional guard used by checked mutation.
pub(crate) struct StateMutation {
    pub(crate) trigger: String,
    pub(crate) guard: Option<String>,
}

const MAX_WIDTH: usize = 100;

/// The lines of `name: ty,` at `indent`, laid out as rustfmt lays them out.
///
/// A line within the maximum width stays whole. Past it a struct field
/// (`own_line`) moves its type to the next line while the type fits there; a
/// type that does not, and a parameter, keep the head of the type on the line
/// of the name and break its generic arguments, one nesting level to a line.
#[implements("FR-060-AC-3")]
fn declaration(indent: usize, name: &str, ty: &str, own_line: bool) -> Vec<String> {
    let pad = " ".repeat(indent);
    let whole = format!("{pad}{name}: {ty},");
    if width(&whole) <= MAX_WIDTH {
        return vec![whole];
    }
    if !own_line {
        return broken(indent, &format!("{name}: "), ty);
    }
    let moved = format!("{}{ty},", " ".repeat(indent + 4));
    if width(&moved) > MAX_WIDTH {
        let head = ty.split_once('<').map_or(ty, |(head, _)| head);
        if width(&format!("{pad}{name}: {head}<")) > MAX_WIDTH {
            let mut lines = vec![format!("{pad}{name}:")];
            lines.extend(broken(indent + 4, "", ty));
            return lines;
        }
        return broken(indent, &format!("{name}: "), ty);
    }
    vec![format!("{pad}{name}:"), moved]
}

/// `prefix` and `ty` as one trailing-comma item at `indent`, with the generic
/// arguments of `ty` broken out for as long as a line stays past the width.
fn broken(indent: usize, prefix: &str, ty: &str) -> Vec<String> {
    let pad = " ".repeat(indent);
    let whole = format!("{pad}{prefix}{ty},");
    let Some((head, arguments)) = ty
        .split_once('<')
        .and_then(|(head, rest)| Some((head, rest.strip_suffix('>')?)))
    else {
        return vec![whole];
    };
    if width(&whole) <= MAX_WIDTH {
        return vec![whole];
    }
    let mut lines = vec![format!("{pad}{prefix}{head}<")];
    lines.extend(broken(indent + 4, "", arguments));
    lines.push(format!("{pad}>,"));
    lines
}

fn lines(output: &mut Vec<String>, lines: &[&str]) {
    output.extend(lines.iter().map(|line| (*line).to_owned()));
}

fn comments(output: &mut Vec<String>, parts: &[String], indentation: &str) {
    let mut docs = String::new();
    doc_comments(&mut docs, parts, indentation);
    output.extend(docs.lines().map(str::to_owned));
}

fn field_attributes(output: &mut Vec<String>, field: &RecordField<'_>, wire_module: Option<&str>) {
    let mut attributes = Vec::new();
    if let Some(wire) = serde_rename(field.identifier, field.text("name")) {
        attributes.push(format!("rename = {}", rust_string(wire)));
    }
    match wire_module {
        Some(module) if field.default.is_some() => {
            let field = field
                .identifier
                .strip_prefix("r#")
                .unwrap_or(field.identifier);
            attributes.push(format!(
                "default = \"crate::types::{module}::default_{field}\""
            ));
        }
        Some(_) if field.optional => attributes.push("default".to_owned()),
        None if field.optional => {
            attributes.push("skip_serializing_if = \"Option::is_none\"".to_owned())
        }
        _ => {}
    }
    attributes.extend(
        field
            .mapping
            .serde_attributes
            .iter()
            .filter(|attribute| {
                attribute.starts_with("with =")
                    || (wire_module.is_some() && attribute.starts_with("deserialize_with ="))
            })
            .cloned(),
    );
    if !attributes.is_empty() {
        let arguments = attributes.join(", ");
        let line = format!("    #[serde({arguments})]");
        let single = attributes.len() == 1 && width(&line) < 100;
        if single || (attributes.len() > 1 && width(&arguments) <= 70 && width(&line) <= 100) {
            output.push(line);
        } else {
            output.push("    #[serde(".to_owned());
            let mut attributes = attributes.iter().peekable();
            while let Some(attribute) = attributes.next() {
                let comma = if attributes.peek().is_some() { "," } else { "" };
                output.push(format!("        {attribute}{comma}"));
            }
            output.push("    )]".to_owned());
        }
    }
}

/// The head and the single argument of a generic type, as rustfmt breaks them.
fn generic(ty: &str) -> Option<(&str, &str)> {
    let open = ty.find('<')?;
    let inner = ty[open + 1..].strip_suffix('>')?;
    Some((&ty[..open], inner))
}

/// The lines of a return type that does not fit on one line, each generic
/// argument on a line of its own one level deeper, as rustfmt lays it out.
#[implements("FR-060-AC-3")]
fn broken_type(ty: &str, indent: usize, tail: &str, lines: &mut Vec<String>) {
    let spaces = " ".repeat(indent);
    let line = format!("{spaces}{ty}{tail}");
    let Some((head, inner)) = generic(ty) else {
        lines.push(line);
        return;
    };
    if width(&line) <= 100 {
        lines.push(line);
        return;
    }
    lines.push(format!("{spaces}{head}<"));
    broken_type(inner, indent + 4, ",", lines);
    lines.push(format!("{spaces}>{tail}"));
}

/// A default function's signature as rustfmt lays it out: on one line, with
/// the brace on a line of its own, with the closing parenthesis on a line of its
/// own, or with the return type broken into its generic arguments.
#[implements("FR-060-AC-3")]
fn default_signature(identifier: &str, ret: &str) -> Vec<String> {
    let one = format!("fn default_{identifier}() -> {ret} {{");
    if width(&one) <= 100 {
        return vec![one];
    }
    let bare = format!("fn default_{identifier}() -> {ret}");
    if width(&bare) <= 101 {
        return vec![bare, "{".to_owned()];
    }
    let close = format!(") -> {ret}");
    if width(&close) <= 98 {
        return vec![format!("fn default_{identifier}("), format!("{close} {{")];
    }
    if width(&close) <= 102 {
        return vec![format!("fn default_{identifier}("), close, "{".to_owned()];
    }
    let Some((head, inner)) = generic(ret) else {
        return vec![format!("fn default_{identifier}("), close, "{".to_owned()];
    };
    let mut lines = vec![format!("fn default_{identifier}() -> {head}<")];
    broken_type(inner, 4, ",", &mut lines);
    // rustfmt cannot fit a type argument wider than the line and closes the
    // return type with the brace against the bracket.
    let overlong = lines.iter().any(|line| width(line) > 100);
    lines.push(if overlong { ">{" } else { "> {" }.to_owned());
    lines
}

fn default_functions(model: &Record<'_>, output: &mut Vec<String>) {
    for field in model.fields {
        if let Some(expression) = field.default {
            let identifier = field
                .identifier
                .strip_prefix("r#")
                .unwrap_or(field.identifier);
            output.extend(default_signature(identifier, &field.mapping.rust_type));
            output.push(expression.to_owned());
            lines(output, &["}", ""]);
        }
    }
}

fn metadata(model: &Record<'_>, output: &mut Vec<String>) {
    let name = model.name;
    let fields = model
        .fields
        .iter()
        .map(|field| {
            identity::field(
                field.declaration,
                field.identifier,
                &field.mapping.rust_type,
                field.mapping.row,
            )
        })
        .collect();
    output.push(format!(
        "/// The fields of \x60{name}\x60, in the order the contract declares them."
    ));
    output.extend(const_item(
        "pub ",
        "FIELDS",
        "&[crate::identity::FieldMeta]",
        &Literal::Slice(fields),
    ));
    output.push(String::new());
    if let Some(fields) = model.identity_fields {
        output.push(format!("/// The fields that tell instances of \x60{name}\x60 apart, in the order the contract declares them."));
        let fields = fields
            .iter()
            .map(|identity| Literal::atom(rust_string(identity)))
            .collect();
        output.extend(const_item(
            "pub ",
            "IDENTITY_FIELDS",
            "&[&str]",
            &Literal::Slice(fields),
        ));
        output.push(String::new());
    }
}

#[implements("FR-156-AC-48")]
fn rust_struct(
    model: &Record<'_>,
    output: &mut Vec<String>,
    retained: bool,
    empty: bool,
    immutable: bool,
    state_field: Option<&str>,
) {
    comments(output, model.docs, "");
    if model.identity_members.is_empty() {
        lines(output, &["#[derive(Clone, Debug, PartialEq, Serialize)]"]);
    } else {
        lines(output, &["#[derive(Clone, Debug, Serialize)]"]);
    }
    let open = if empty { "{}" } else { "{" };
    let visibility = if immutable { "" } else { "pub " };
    output.extend(struct_header("pub struct", model.name, open));
    for field in model.fields {
        let visibility = if state_field == Some(field.identifier) {
            ""
        } else {
            visibility
        };
        comments(output, field.docs, "    ");
        field_attributes(output, field, None);
        output.extend(declaration(
            4,
            &format!("{visibility}{}", field.identifier),
            &field.mapping.rust_type,
            true,
        ));
    }
    if retained {
        output.push(
            "    /// The members the contract did not declare, retained under this".to_owned(),
        );
        output.push(format!(
            "    /// record's \x60{}\x60 unknown policy.",
            model.unknown_policy
        ));
        output.push("    #[serde(flatten)]".to_owned());
        output.push(format!("    {visibility}unknown_members: {UNKNOWN_TYPE},"));
    }
    if !empty {
        output.push("}".to_owned());
    }
    output.push(String::new());
}

#[implements("FR-156-AC-48")]
fn render_state_field(
    model: &Record<'_>,
    field: &RecordField<'_>,
    mutation: Option<&StateMutation>,
    retained: bool,
    output: &mut Vec<String>,
) {
    let name = field.identifier;
    let ty = &field.mapping.rust_type;
    output.extend([
        String::new(),
        "    /// The receiver's current state.".to_owned(),
        format!("    pub fn {name}(&self) -> &{ty} {{"),
        format!("        &self.{name}"),
        "    }".to_owned(),
    ]);
    let Some(mutation) = mutation else {
        return;
    };
    output.extend([
        String::new(),
        "    /// Checks the declared edge and validates the candidate before changing state."
            .to_owned(),
    ]);
    let mut parameters = vec![
        "&mut self".to_owned(),
        format!("trigger: {}", mutation.trigger),
        format!("to: {ty}"),
    ];
    let mut checks = vec![
        format!("&self.{name}"),
        "trigger".to_owned(),
        "&to".to_owned(),
    ];
    if let Some(guard) = &mutation.guard {
        parameters.push(format!("guard: impl Fn({guard}) -> bool"));
        checks.push("guard".to_owned());
    }
    output.extend(super::super::literals::call(
        "    ",
        "pub fn try_transition",
        &parameters,
        " -> Result<(), crate::support::ValidationError> {",
    ));
    output.extend(super::super::literals::call(
        "        ",
        "Self::check_transition",
        &checks,
        "?;",
    ));
    let candidates = model
        .fields
        .iter()
        .map(|field| {
            if field.identifier == name {
                "to".to_owned()
            } else {
                format!("Clone::clone(&self.{})", field.identifier)
            }
        })
        .chain(retained.then(|| "Clone::clone(&self.unknown_members)".to_owned()))
        .collect::<Vec<_>>();
    output.extend(super::super::literals::call(
        "        ",
        "let candidate = Self::try_new",
        &candidates,
        "?;",
    ));
    output.extend([
        format!("        self.{name} = candidate.{name};"),
        "        Ok(())".to_owned(),
        "    }".to_owned(),
    ]);
}

fn wire_struct(model: &Record<'_>, output: &mut Vec<String>) {
    let empty = model.fields.is_empty();
    let name = model.name;
    output.push(format!("/// The deserialization shape of \x60{name}\x60."));
    lines(output, &[
        "///",
        "/// It exists so that \x60Deserialize\x60 can route through \x60try_new\x60: serde has",
        "/// no post-deserialization hook, and a value that skipped the constructor",
        "/// would be a value the contract's constraints never saw.",
        "#[derive(Deserialize)]",
    ]);
    output.push("#[serde(deny_unknown_fields)]".to_owned());
    let open = if empty { "{}" } else { "{" };
    output.extend(struct_header("struct", &format!("{name}Wire"), open));
    for field in model.fields {
        field_attributes(output, field, Some(model.module_name));
        output.extend(declaration(
            4,
            field.identifier,
            &field.mapping.rust_type,
            true,
        ));
    }
    if !empty {
        output.push("}".to_owned());
    }
    output.push(String::new());
}

#[implements("FR-060-AC-16")]
#[implements("FR-155-AC-16")]
fn constructor(
    model: &Record<'_>,
    output: &mut Vec<String>,
    retained: bool,
    subsets: &[(String, String)],
) {
    let mut parameters: Vec<(&str, &str)> = model
        .fields
        .iter()
        .map(|field| (field.identifier, field.mapping.rust_type.as_str()))
        .collect();
    let mut initializers: Vec<_> = model.fields.iter().map(|field| field.identifier).collect();
    if retained {
        parameters.push(("unknown_members", UNKNOWN_TYPE));
        initializers.push("unknown_members");
    }
    lines(
        output,
        &[
            "    /// Builds the record, enforcing every bound and uniqueness rule the",
            "    /// contract declares on its members. Deserialization routes through",
            "    /// this constructor.",
        ],
    );
    if parameters.len() > 7 {
        // Each parameter carries one authored member or the retained unknowns.
        // Keep construction atomic even when the record exceeds Clippy's threshold.
        output.push("    #[allow(clippy::too_many_arguments)]".to_owned());
    }
    let inline = format!(
        "    pub fn try_new({}) -> {RETURN} {{",
        parameters
            .iter()
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    if width(&inline) <= 100 {
        output.push(inline);
    } else {
        output.push("    pub fn try_new(".to_owned());
        for (name, ty) in &parameters {
            output.extend(declaration(8, name, ty, false));
        }
        output.push(format!("    ) -> {RETURN} {{"));
    }
    let mut impossible = false;
    for (index, field) in model.fields.iter().enumerate() {
        validation::normalize_decimal(field, index, output);
        impossible |= validation::render(model.constant, field, output);
    }
    if let Some(presence) = &model.record_presence {
        let expression = presence.rust_expression(|name| {
            model
                .fields
                .iter()
                .find(|field| field.text("name") == name)
                .map(|field| (field.identifier.to_owned(), field.optional))
        });
        output.push(format!("        if !({expression}) {{"));
        output.extend(crate::rust_serde::literals::call(
            "            ",
            "return Err(crate::support::ValidationError::new",
            &[
                rust_string(presence.identity()),
                rust_string("recordPresence"),
                rust_string(model.display_name),
                rust_string("required record-level presence clauses"),
            ],
            ");",
        ));
        output.push("        }".to_owned());
    }
    if !impossible {
        for (subsetting, subsetted) in subsets {
            let find = |identity: &str| {
                model
                    .fields
                    .iter()
                    .find(|field| field.text("identity") == identity)
            };
            if let (Some(subsetting), Some(subsetted)) = (find(subsetting), find(subsetted)) {
                structural::subset(subsetting, subsetted, output);
            }
        }
    }
    if !impossible {
        let body = initializers.join(", ");
        if body.is_empty() {
            output.push("        Ok(Self {})".to_owned());
        } else if width(&body) <= 18 {
            output.push(format!("        Ok(Self {{ {body} }})"));
        } else {
            output.push("        Ok(Self {".to_owned());
            output.extend(
                initializers
                    .iter()
                    .map(|field| format!("            {field},")),
            );
            output.push("        })".to_owned());
        }
    }
    lines(output, &["    }", ""]);
}

fn deserialization(model: &Record<'_>, output: &mut Vec<String>, retained: bool) {
    let name = model.name;
    output.extend(deserialize_header("Deserialize", name));
    lines(
        output,
        &[
            "    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>",
            "    where",
            "        D: serde::Deserializer<'de>,",
            "    {",
        ],
    );
    let wire = if model.fields.is_empty() {
        "_wire"
    } else {
        "wire"
    };
    let source = if retained { "record" } else { "deserializer" };
    if retained {
        output.push(format!(
            "        let mut unknown_members = {UNKNOWN_TYPE}::default();"
        ));
        lines(output, &[
            "        let record = crate::support::OpenRecord::new(deserializer, &mut unknown_members);",
        ]);
    }
    let inline = format!("        let {wire} = {name}Wire::deserialize({source})?;");
    if width(&inline) <= 100 {
        output.push(inline);
    } else if width(&format!("            {name}Wire::deserialize({source})?;")) <= 100 {
        output.push(format!("        let {wire} ="));
        output.push(format!("            {name}Wire::deserialize({source})?;"));
    } else if width(&format!("        let {wire} = {name}Wire::deserialize(")) < 100 {
        output.push(format!("        let {wire} = {name}Wire::deserialize("));
        output.push(format!("            {source},"));
        output.push("        )?;".to_owned());
    } else {
        output.push(format!("        let {wire} ="));
        output.push(format!("            {name}Wire::deserialize("));
        output.push(format!("                {source},"));
        output.push("            )?;".to_owned());
    }
    let mut arguments: Vec<_> = model
        .fields
        .iter()
        .map(|field| format!("wire.{}", field.identifier))
        .collect();
    if retained {
        arguments.push("unknown_members".to_owned());
    }
    let tail = ".map_err(serde::de::Error::custom)";
    let joined = arguments.join(", ");
    let inline = format!("        Self::try_new({joined}){tail}");
    if width(&inline) <= 100 {
        output.push(inline);
    } else if width(&joined) <= 60
        || (arguments.len() == 1 && width(&format!("        Self::try_new({joined})")) <= 100)
    {
        output.push(format!("        Self::try_new({joined})"));
        output.push(format!("            {tail}"));
    } else {
        output.push("        Self::try_new(".to_owned());
        if arguments.iter().all(|argument| width(argument) <= 10) {
            // rustfmt packs arguments of at most ten columns, as it packs short
            // array elements.
            let mut current = String::from("           ");
            for (at, argument) in arguments.iter().enumerate() {
                let piece = format!(" {argument},");
                // A packed item keeps the space that would follow it, which the
                // last item has no need of.
                let spare = usize::from(at + 1 < arguments.len());
                if width(&current) + width(&piece) + spare > 100 && !current.trim().is_empty() {
                    output.push(std::mem::replace(&mut current, String::from("           ")));
                }
                current.push_str(&piece);
            }
            output.push(current);
        } else {
            output.extend(
                arguments
                    .iter()
                    .map(|argument| format!("            {argument},")),
            );
        }
        output.push("        )".to_owned());
        output.push(format!("        {tail}"));
    }
    lines(output, &["    }", "}"]);
}

fn identity_equality(model: &Record<'_>, output: &mut Vec<String>) {
    if model.identity_members.is_empty() {
        return;
    }
    let name = model.name;
    output.push(format!(
        "/// Instances of \x60{name}\x60 are equal when their identity fields are equal."
    ));
    output.extend(impl_header("impl PartialEq", name));
    output.push("    fn eq(&self, other: &Self) -> bool {".to_owned());
    let comparisons: Vec<_> = model
        .identity_members
        .iter()
        .map(|member| format!("self.{member} == other.{member}"))
        .collect();
    let inline = format!("        {}", comparisons.join(" && "));
    if width(&inline) <= 100 {
        output.push(inline);
    } else {
        output.push(format!("        {}", comparisons[0]));
        output.extend(
            comparisons[1..]
                .iter()
                .map(|part| format!("            && {part}")),
        );
    }
    lines(output, &["    }", "}", ""]);
    output.push(format!("impl Eq for {name} {{}}"));
    output.push(String::new());
    output.push(format!(
        "/// Instances of \x60{name}\x60 hash by their identity fields."
    ));
    output.extend(impl_header("impl ::std::hash::Hash", name));
    output.push("    fn hash<H: ::std::hash::Hasher>(&self, state: &mut H) {".to_owned());
    for member in model.identity_members {
        let line = format!("        ::std::hash::Hash::hash(&self.{member}, state);");
        if width(&line) <= 100 {
            output.push(line);
        } else {
            output.push("        ::std::hash::Hash::hash(".to_owned());
            output.push(format!("            &self.{member},"));
            lines(output, &["            state,", "        );"]);
        }
    }
    lines(output, &["    }", "}", ""]);
}

fn validate(model: &Record<'_>, output: &mut Vec<String>) {
    lines(
        output,
        &[
            "    /// The non-blocking diagnostics this value carries.",
            "    pub fn validate(&self) -> Vec<crate::support::Diagnostic> {",
        ],
    );
    if model.unknown_policy == "surface" {
        lines(
            output,
            &[
                "        self.unknown_members",
                "            .members()",
                "            .keys()",
                "            .map(|name| {",
                "                crate::support::Diagnostic::new(",
            ],
        );
        output.extend(super::unknown_member_diagnostic("                    "));
        let message = rust_string(&format!(
            "the member {{name}} is not declared by {}",
            escape_doc(model.identity)
        ));
        let inline = format!("                    format!({message}),");
        if width(&inline) <= 100 {
            output.push(inline);
        } else {
            output.push("                    format!(".to_owned());
            output.push(format!("                        {message}"));
            output.push("                    ),".to_owned());
        }
        lines(
            output,
            &[
                "                )",
                "            })",
                "            .collect()",
            ],
        );
    } else {
        output.push("        Vec::new()".to_owned());
    }
    output.push("    }".to_owned());
}

/// Renders record fields, checked construction and both Serde directions.
#[implements("FR-054-AC-3", "FR-054-AC-4", "FR-054-AC-6", "FR-054-AC-16")]
pub fn render_record(model: &Record<'_>) -> String {
    render_construct_record(model, ConstructRecord::default())
}

pub(crate) fn render_construct_record(
    model: &Record<'_>,
    construct: ConstructRecord<'_>,
) -> String {
    let retained = model.unknown_policy != "reject";
    let empty = model.fields.is_empty() && !retained;
    let mut output = vec![
        format!("//! {}", escape_doc(model.display_name)),
        "//!".to_owned(),
        format!("//! Semantic identity: {}.", escape_doc(model.identity)),
        String::new(),
    ];
    let derives_serde = construct
        .members
        .iter()
        .any(|member| member.contains("Serialize"));
    if !construct.abstract_record || derives_serde {
        lines(&mut output, &["use serde::{Deserialize, Serialize};", ""]);
    }
    metadata(model, &mut output);
    output.extend_from_slice(construct.members);
    if construct.abstract_record {
        comments(&mut output, model.docs, "");
        let name = model.name;
        if model.fields.is_empty() {
            output.push(format!("pub trait {name} {{}}"));
        } else {
            output.push(format!("pub trait {name} {{"));
            for (index, field) in model.fields.iter().enumerate() {
                if index != 0 {
                    output.push(String::new());
                }
                comments(&mut output, field.docs, "    ");
                output.push(format!(
                    "    fn {}(&self) -> &{};",
                    field.identifier, field.mapping.rust_type
                ));
            }
            output.push("}".to_owned());
        }
        output.push(String::new());
        return output.join("\n");
    }
    for field in model.fields {
        let constant = field.field_constant(model.constant);
        output.extend(checks::constants(
            &field.subject(&constant, ""),
            field.constraints,
        ));
    }
    default_functions(model, &mut output);
    rust_struct(
        model,
        &mut output,
        retained,
        empty,
        construct.immutable,
        construct.state_field,
    );
    identity_equality(model, &mut output);
    output.extend_from_slice(construct.implementations);
    wire_struct(model, &mut output);
    output.extend(inherent_header(model.name));
    constructor(model, &mut output, retained, construct.subsets);
    validate(model, &mut output);
    for check in construct.frames {
        output.push(String::new());
        structural::frame(model.fields, check, &mut output);
    }
    if !construct.methods.is_empty() {
        output.push(String::new());
        output.extend(construct.methods.iter().cloned());
    }
    if let Some(field) = model
        .fields
        .iter()
        .find(|field| construct.state_field == Some(field.identifier))
    {
        render_state_field(model, field, construct.mutation, retained, &mut output);
    }
    lines(&mut output, &["}", ""]);
    if structural::needs_decimal_helper(model.fields, construct.frames) {
        structural::decimal_helper(&mut output);
    }
    if construct.immutable && (!model.fields.is_empty() || retained) {
        let names = model
            .fields
            .iter()
            .map(|field| {
                (
                    field.identifier,
                    field.mapping.rust_type.as_str(),
                    format!("The \x60{}\x60 member.", escape_doc(field.text("name"))),
                )
            })
            .chain(retained.then(|| {
                (
                    "unknown_members",
                    UNKNOWN_TYPE,
                    "The members the contract did not declare.".to_owned(),
                )
            }));
        output.extend(inherent_header(model.name));
        for (index, (identifier, ty, doc)) in names.enumerate() {
            if index != 0 {
                output.push(String::new());
            }
            output.push(format!("    /// {doc}"));
            output.push(format!("    pub fn {identifier}(&self) -> &{ty} {{"));
            output.push(format!("        &self.{identifier}"));
            output.push("    }".to_owned());
        }
        lines(&mut output, &["}", ""]);
    }
    deserialization(model, &mut output, retained);
    output.push(String::new());
    output.join("\n")
}

#[cfg(test)]
mod tests {
    use super::{render_record, Constraint, Record, RecordField};
    use crate::rust_serde::constraints::lower;
    use crate::rust_serde::envelope::docs;
    use crate::rust_serde::model::Types;
    use crate::rust_serde::names::{derive, NameCase};
    use crate::rust_serde::rows::field;
    use agent_ix_semantic_ir::json::{parse, Json};
    use ix_trace_rs::trace;
    use std::path::Path;

    fn text<'a>(node: &'a Json, key: &str) -> &'a str {
        node.get(key).and_then(Json::as_str).unwrap()
    }

    #[trace("FR-054-AC-3", "FR-054-AC-4", "FR-054-AC-6", "FR-060-AC-4")]
    #[test]
    fn record_fields_and_serde_match_all_existing_corpus_record_modules() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for base in ["minimal-2-0", "core-2-0", "package-2-0"] {
            let ir = std::fs::read_to_string(root.join(format!("conformance/bases/{base}.json")))
                .unwrap();
            let ir = parse(&ir).unwrap();
            let index = Types::new(ir.get("ir").unwrap());
            let types = ir
                .get("ir")
                .unwrap()
                .get("types")
                .and_then(Json::as_array)
                .unwrap();
            for node in types.iter().filter(|node| text(node, "kind") == "record") {
                let identity = text(node, "identity");
                let name = text(node, "displayName");
                let docs_for = |node: &Json, fallback: &str| {
                    let roles: Vec<_> = node
                        .get("roles")
                        .and_then(Json::as_array)
                        .unwrap_or_default()
                        .iter()
                        .filter_map(Json::as_str)
                        .collect();
                    docs(
                        text(node, "identity"),
                        fallback,
                        node.get("displayName").and_then(Json::as_str),
                        &roles,
                        node.get("unit").and_then(Json::as_str),
                    )
                };
                let type_docs = docs_for(node, name);
                let fields = node.get("fields").and_then(Json::as_array).unwrap();
                let mapped: Vec<_> = fields
                    .iter()
                    .map(|node| {
                        let wire = text(node, "name");
                        let type_ref = text(node, "typeRef");
                        let element = format!("crate::{}", type_ref.rsplit('/').next().unwrap());
                        let upper = node
                            .get("multiplicity")
                            .and_then(|value| value.get("upper"))
                            .and_then(Json::as_i64);
                        let nullable = node
                            .get("nullable")
                            .and_then(Json::as_bool)
                            .unwrap_or_default();
                        let optional = text(node, "presence") == "optional";
                        let collection = upper.is_none_or(|upper| upper > 1);
                        let mapping = field(&element, upper, nullable, optional, None).unwrap();
                        let default = (text(node, "defaultKind") == "semantic").then(|| {
                            let name = text(node, "defaultValue");
                            format!(
                                "    {element}::{}",
                                derive(name, type_ref, NameCase::Pascal).unwrap()
                            )
                        });
                        let resolved = index.subject(type_ref).unwrap();
                        let scalar = resolved.terminal.get("scalar").and_then(Json::as_str);
                        let wrapper_depth = if scalar == Some("integer") {
                            1
                        } else {
                            resolved.aliases + usize::from(scalar.is_some())
                        };
                        let constraints: Vec<_> = resolved
                            .constraints
                            .iter()
                            .map(|node| Constraint {
                                identity: text(node, "identity"),
                                keyword: text(node, "keyword"),
                                check: lower(node, text(resolved.terminal, "kind"), scalar)
                                    .unwrap(),
                            })
                            .collect();
                        (
                            derive(wire, text(node, "identity"), NameCase::Snake).unwrap(),
                            docs_for(node, text(node, "identity").rsplit('/').next().unwrap()),
                            mapping,
                            default,
                            optional,
                            nullable,
                            collection,
                            element,
                            scalar,
                            wrapper_depth,
                            constraints,
                        )
                    })
                    .collect();
                let fields: Vec<_> = fields
                    .iter()
                    .zip(&mapped)
                    .map(
                        |(
                            declaration,
                            (
                                identifier,
                                docs,
                                mapping,
                                default,
                                optional,
                                nullable,
                                collection,
                                element,
                                scalar,
                                wrapper_depth,
                                constraints,
                            ),
                        )| {
                            RecordField {
                                declaration,
                                identifier,
                                docs,
                                mapping,
                                default: default.as_deref(),
                                optional: *optional,
                                nullable: *nullable,
                                collection: *collection,
                                element,
                                scalar: *scalar,
                                primitive: None,
                                decimal: None,
                                wrapper_depth: *wrapper_depth,
                                constraints,
                            }
                        },
                    )
                    .collect();
                let module = derive(name, identity, NameCase::Snake).unwrap();
                let actual = render_record(&Record {
                    identity,
                    display_name: name,
                    name,
                    module_name: &module,
                    constant: &derive(name, identity, NameCase::Constant).unwrap(),
                    unknown_policy: text(node, "unknownPolicy"),
                    docs: &type_docs,
                    fields: &fields,
                    identity_members: &[],
                    identity_fields: None,
                    record_presence: None,
                });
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
}
