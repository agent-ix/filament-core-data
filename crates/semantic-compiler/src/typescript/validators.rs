use std::collections::HashMap;
use std::fmt::Write;

use agent_ix_semantic_ir::json::{to_document_string, Json};
use agent_ix_semantic_ir::number::ecma_number_to_string;
use agent_ix_semantic_ir::vocabulary::Identity;
use ix_trace_rs::implements;

use super::model::{text, Entry, Form, IntegerBounds, Model};

mod aggregates;
mod native;

const HELPERS: &[&str] = &[
    "VALIDATION_CODES as CODES",
    "MAX_VALIDATION_DEPTH",
    "base64OctetLength",
    "codePointLength",
    "compareDecimal",
    "copyAccessor",
    "decimalWithinPolicy",
    "fail",
    "isBase64",
    "isCanonicalDecimal",
    "isCanonicalUuid",
    "compareInstant",
    "isIsoDuration",
    "isRfc3339Date",
    "isRfc3339DateTime",
    "isPlainObject",
    "isUniqueCollection",
    "isUniqueFloat32Collection",
    "uniqueBy",
    "join",
    "ownKeys",
    "ownMember",
    "sortErrors",
];

#[derive(Debug)]
pub(super) struct Unsupported<'a> {
    pub(super) identity: &'a str,
    pub(super) feature: &'a str,
}

#[implements("FR-066-AC-33", "FR-066-AC-34", "FR-066-AC-35", "FR-066-AC-36")]
pub(super) fn render<'a>(model: &Model<'a>) -> Result<String, Unsupported<'a>> {
    let mut body = String::new();
    let mut names: Vec<String> = Vec::new();
    let entries = model.entries.iter().filter(|entry| {
        !matches!(entry.form, Form::Interface { .. } | Form::Namespace)
            && entry.authored.get("abstract").and_then(Json::as_bool) != Some(true)
    });
    let targets = Targets {
        model,
        named: entries
            .clone()
            .map(|entry| (text(entry.authored, "identity"), entry))
            .collect(),
    };
    for entry in entries {
        render_one(&mut body, entry, &targets)?;
        if let Some(identity) = model.equality(entry) {
            equality(&mut body, model, entry, identity);
        }
        super::structural::render(&mut body, model, entry);
        names.push(entry.name.clone());
        names.extend(
            super::structural::exports(model, entry)
                .into_iter()
                .filter_map(|(name, is_type)| is_type.then_some(name)),
        );
        if super::structural::has_machine(model, entry) {
            names.push(format!("{}State", entry.name));
        }
    }
    if body.contains("checkNative(") {
        body.insert_str(0, native::HELPER);
    }
    if body.contains("sameMember(") {
        body.insert_str(0, super::structural::FRAME_HELPER);
    }
    if body.contains("isUniqueDecimalCollection(") {
        body.insert_str(0, native::DECIMAL_UNIQUENESS);
    }
    let mut source = String::from(concat!(
        "/**\n * Runtime validators, one per exported type.\n *\n",
        " * Each validator is a pure function of its argument. It reads no clock, no\n",
        " * environment variable, no file and no socket; it imports nothing outside this\n",
        " * package; it never throws, whatever it is handed; and it reports every failure\n",
        " * it finds rather than stopping at the first.\n *\n",
        " * The narrowing from `unknown` to a generated type happens in exactly one\n",
        " * construct — a user-defined type predicate — because this package contains no\n",
        " * type assertion. A `prepare` pass builds the value the caller receives, with\n",
        " * semantic defaults applied and undeclared members separated; the predicate\n",
        " * then decides that value and narrows it.\n */\n\n",
    ));
    if !body.is_empty() {
        source.push_str("import {\n");
        for helper in HELPERS {
            let name = helper.rsplit(' ').next().expect("helper name");
            if body
                .split(|character: char| !character.is_ascii_alphanumeric() && character != '_')
                .any(|token| token == name)
            {
                writeln!(source, "\t{helper},").expect("write into String");
            }
        }
        source.push_str("} from \"./errors.js\";\nimport type { ValidationError, ValidationResult } from \"./errors.js\";\n");
        let imports = format!(
            "import type {{ {} }} from \"./types.js\";",
            names.join(", ")
        );
        if imports.len() <= 79 {
            writeln!(source, "{imports}").expect("write into String");
        } else {
            source.push_str("import type {\n");
            for name in names {
                writeln!(source, "\t{name},").expect("write into String");
            }
            source.push_str("} from \"./types.js\";\n");
        }
        source.push('\n');
        source.push_str(body.trim_end());
        source.push('\n');
    }
    Ok(source)
}

fn equality(output: &mut String, model: &Model<'_>, entry: &Entry<'_>, identity: Identity) {
    let name = &entry.name;
    let description = if identity == Identity::Value {
        "one value: every field equal"
    } else {
        "one instance: every identity field equal"
    };
    writeln!(output, "/** Whether two `{name}` values are {description}. */\nexport function {name}Equals(left: {name}, right: {name}): boolean {{").expect("write into String");
    if identity == Identity::Value {
        output.push_str("\treturn !isUniqueCollection([left, right]);\n");
    } else {
        let mut fields = crate::array(entry.authored, "identityFields")
            .iter()
            .filter_map(Json::as_str)
            .filter_map(|identity| model.field_names.get(identity))
            .map(|field| {
                let field = literal(field);
                format!("isUniqueCollection([left[{field}], right[{field}]])")
            })
            .peekable();
        while let Some(differs) = fields.next() {
            if fields.peek().is_some() {
                writeln!(output, "\tif ({differs}) return false;").expect("write into String");
            } else {
                writeln!(output, "\treturn !{differs};").expect("write into String");
            }
        }
    }
    output.push_str("}\n\n");
}

struct Targets<'model, 'source> {
    model: &'model Model<'source>,
    named: HashMap<&'source str, &'model Entry<'source>>,
}

enum Subject<'model, 'source> {
    Named(&'model Entry<'source>, Option<String>),
    Native {
        scalar: &'static str,
        decimal: Option<(i64, i64)>,
    },
}

impl<'model, 'source> Targets<'model, 'source> {
    /// The shape of the decimals and float32 numbers a value of `identity`
    /// holds, as the object `uniqueBy` reads, or none when it holds neither.
    fn by_value(&self, identity: &'source str, seen: &mut Vec<&'source str>) -> Option<String> {
        let value_scalar = |scalar: &str| match scalar {
            "decimal" => Some("\"d\"".to_owned()),
            "float32" => Some("\"f\"".to_owned()),
            _ => None,
        };
        if let Some(scalar) = self.model.native_scalar(identity) {
            return value_scalar(scalar);
        }
        let entry = self.named.get(identity)?;
        if seen.contains(&identity) {
            return None;
        }
        seen.push(identity);
        let spec = match &entry.form {
            Form::Scalar { scalar, .. } => value_scalar(scalar),
            Form::Alias(_) | Form::Reference(_) => {
                self.by_value(text(entry.authored, "target"), seen)
            }
            Form::Sequence(_) => self
                .by_value(text(entry.authored, "items"), seen)
                .map(|spec| format!("{{\"s\":{spec}}}")),
            Form::Map(_) => self
                .by_value(text(entry.authored, "values"), seen)
                .map(|spec| format!("{{\"m\":{spec}}}")),
            Form::Record { fields, .. } => {
                let members: Vec<String> = fields
                    .iter()
                    .filter_map(|field| {
                        let mut spec = self.by_value(text(field.authored, "typeRef"), seen)?;
                        if field.collection {
                            spec = format!("{{\"s\":{spec}}}");
                        }
                        Some(format!("{}:{spec}", literal(field.name)))
                    })
                    .collect();
                (!members.is_empty()).then(|| format!("{{\"r\":{{{}}}}}", members.join(",")))
            }
            Form::Union { variants, .. } => {
                let specs: Vec<String> = variants
                    .iter()
                    .filter_map(|variant| self.by_value(variant.type_ref?, seen))
                    .collect();
                (!specs.is_empty()).then(|| format!("{{\"u\":[{}]}}", specs.join(",")))
            }
            _ => None,
        };
        seen.pop();
        spec
    }

    fn subject(
        &self,
        identity: &'source str,
        constraint_owner: &'source Json,
    ) -> Result<Subject<'model, 'source>, Unsupported<'source>> {
        if let Some(entry) = self.named.get(identity) {
            let by_value = if entry.validation.scalar.is_none() {
                self.by_value(identity, &mut Vec::new())
                    .map(|spec| format!("uniqueBy({spec})"))
            } else {
                None
            };
            return Ok(Subject::Named(entry, by_value));
        }
        let Some(scalar) = self.model.native_scalar(identity) else {
            return Err(Unsupported {
                identity,
                feature: "referenced validator target",
            });
        };
        if identity.ends_with("/Rational") {
            return Err(Unsupported {
                identity,
                feature: "native rational wire",
            });
        }
        let decimal = if scalar == "decimal" {
            let policy = constraint_owner
                .get("decimal")
                .and_then(|policy| {
                    Some((
                        policy.get("precision")?.as_i64()?,
                        policy.get("scale")?.as_i64()?,
                    ))
                })
                .ok_or(Unsupported {
                    identity,
                    feature: "native decimal operand policy",
                })?;
            Some(policy)
        } else {
            None
        };
        Ok(Subject::Native { scalar, decimal })
    }
}

impl Subject<'_, '_> {
    fn scalar(&self) -> Option<&str> {
        match self {
            Self::Named(entry, _) => entry.validation.scalar,
            Self::Native { scalar, .. } => Some(scalar),
        }
    }

    /// The scale of a decimal subject, at which a substituted default is written.
    fn decimal_scale(&self) -> Option<usize> {
        let scale = match self {
            Self::Named(entry, _) => entry.validation.decimal?.get("scale")?.as_i64()?,
            Self::Native { decimal, .. } => (*decimal)?.1,
        };
        usize::try_from(scale).ok()
    }

    fn prepare(&self, value: &str) -> String {
        match self {
            Self::Named(entry, _) => format!("prepare{}({value}, depth + 1)", entry.name),
            Self::Native { .. } => value.to_owned(),
        }
    }

    fn check(&self, value: &str, pointer: &str, errors: &str, surfaced: &str) -> String {
        match self {
            Self::Named(entry, _) => format!(
                "check{}({value}, {pointer}, {errors}, {surfaced}, depth + 1)",
                entry.name
            ),
            Self::Native { scalar, decimal } => {
                let policy = decimal.map_or_else(String::new, |(precision, scale)| {
                    format!(", {precision}, {scale}")
                });
                format!("checkNative({value}, {pointer}, {errors}, \"{scalar}\"{policy})")
            }
        }
    }
}

fn render_one<'a>(
    output: &mut String,
    entry: &Entry<'a>,
    targets: &Targets<'_, 'a>,
) -> Result<(), Unsupported<'a>> {
    let name = &entry.name;
    let identity = text(entry.authored, "identity");
    let mut check = String::new();
    let mut prepare = String::new();
    let mut finish = true;
    match &entry.form {
        Form::Scalar { scalar, .. } => scalar_check(&mut check, entry, scalar, false)?,
        Form::Alias(_) => match entry.validation.scalar {
            Some(scalar) => scalar_check(&mut check, entry, scalar, true)?,
            None => aggregates::alias(entry, targets, &mut prepare, &mut check)?,
        },
        Form::Enum(variants) => {
            guard(
                &mut check,
                "typeof candidate === \"string\"",
                "NOT_A_STRING",
                "the value is of the wrong type",
            );
            let names = variants
                .iter()
                .map(|name| literal(name))
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(check, "\tconst variants: readonly string[] = [{names}];")
                .expect("write into String");
            guard(
                &mut check,
                "variants.includes(candidate)",
                "NOT_A_DECLARED_VARIANT",
                "the value names no declared variant",
            );
            constraints(&mut check, entry)?;
        }
        Form::Reference(_) => {
            guard(
                &mut check,
                "typeof candidate === \"string\"",
                "NOT_A_STRING",
                "a reference is carried as a string",
            );
            constraints(&mut check, entry)?;
        }
        Form::Sequence(_) => aggregates::sequence(entry, targets, &mut prepare, &mut check)?,
        Form::Map(_) => aggregates::map(entry, targets, &mut prepare, &mut check)?,
        Form::Record { fields, .. } => {
            aggregates::record(entry, fields, targets, &mut prepare, &mut check)?
        }
        Form::Union { variants, untagged } => {
            aggregates::union(
                entry,
                variants,
                *untagged,
                targets,
                &mut prepare,
                &mut check,
            )?;
            finish = !untagged;
        }
        _ => unreachable!("no validation entry for instanceless type"),
    }

    let candidate = if check.contains("candidate") {
        "candidate"
    } else {
        "_candidate"
    };
    let before = finish
        && !check.is_empty()
        && !entry
            .validation
            .bounds
            .as_ref()
            .is_some_and(IntegerBounds::empty);
    let surfaced = if check.contains("surfaced") {
        "surfaced"
    } else {
        "_surfaced"
    };
    if prepare.is_empty() {
        prepare.push_str("\treturn value;\n");
    }
    writeln!(output, "function prepare{name}(value: unknown, depth: number): unknown {{\n\tif (depth > MAX_VALIDATION_DEPTH) return value;\n{prepare}}}\n").expect("write into String");
    writeln!(output, "function check{name}(\n\t{candidate}: unknown,\n\tpointer: string,\n\terrors: ValidationError[],\n\t{surfaced}: ValidationError[],\n\tdepth: number,\n): {candidate} is {name} {{").expect("write into String");
    if before {
        output.push_str("\tconst before = errors.length;\n");
    }
    output.push_str("\tif (depth > MAX_VALIDATION_DEPTH) {\n\t\tfail(errors, pointer, CODES.DEPTH_LIMIT_EXCEEDED, \"the value nests past the declared bound\");\n\t\treturn false;\n\t}\n");
    output.push_str(&check);
    if before {
        output.push_str("\treturn errors.length === before;\n");
    } else if finish && !check.contains("return false;") {
        output.push_str("\treturn true;\n");
    }
    output.push_str("}\n\n");
    writeln!(output, "/** Decide an untrusted value against `{identity}`. */\nexport function validate{name}(input: unknown): ValidationResult<{name}> {{\n\tconst errors: ValidationError[] = [];\n\tconst surfaced: ValidationError[] = [];\n\tconst value = prepare{name}(input, 0);\n\tif (check{name}(value, \"\", errors, surfaced, 0)) {{\n\t\treturn {{ ok: true, value, surfaced: sortErrors(surfaced) }};\n\t}}\n\treturn {{ ok: false, errors: sortErrors(errors) }};\n}}\n").expect("write into String");
    Ok(())
}

fn scalar_check<'a>(
    output: &mut String,
    entry: &Entry<'a>,
    scalar: &str,
    alias: bool,
) -> Result<(), Unsupported<'a>> {
    if let Some(bounds) = entry.validation.bounds.as_ref() {
        if bounds.empty() {
            if let Some(constraint) = entry
                .validation
                .constraints
                .iter()
                .find(|constraint| order(text(constraint, "keyword")).is_some())
            {
                let code = literal(text(constraint, "diagnosticCode"));
                writeln!(output, "\tfail(errors, pointer, {code}, \"the integer constraints admit no value\");\n\treturn false;").expect("write into String");
                return Ok(());
            }
        }
        if bounds.wide() {
            guard(
                output,
                "typeof candidate === \"string\"",
                "NOT_AN_INTEGER",
                "the value is of the wrong type",
            );
            guard(
                output,
                "/^(0|-?[1-9][0-9]*)$/.test(candidate)",
                "NOT_AN_INTEGER",
                "the value is not a canonical integer string",
            );
            for (implicit, condition, bound) in [
                (bounds.lower.is_none(), ">=", -IntegerBounds::SAFE),
                (bounds.upper.is_none(), "<=", IntegerBounds::SAFE),
            ] {
                if implicit {
                    guard(
                        output,
                        &format!("BigInt(candidate) {condition} BigInt(\"{bound}\")"),
                        "INTEGER_OUT_OF_SAFE_RANGE",
                        "the integer is outside its effective range",
                    );
                }
            }
            return constraints(output, entry);
        }
    }
    let (primitive, code, message) = match scalar {
        "any" => return constraints(output, entry),
        "boolean" => ("boolean", "NOT_A_BOOLEAN", "the value is of the wrong type"),
        "integer" if alias => (
            "number",
            "NOT_AN_INTEGER",
            "the value is not a safe integer number",
        ),
        "integer" | "float32" | "float64" => {
            ("number", "NOT_A_NUMBER", "the value is of the wrong type")
        }
        "string" | "bytes" | "date" | "datetime" | "duration" | "uuid" | "decimal" => {
            ("string", "NOT_A_STRING", "the value is of the wrong type")
        }
        _ => {
            return Err(Unsupported {
                identity: text(entry.authored, "identity"),
                feature: "scalar kind",
            })
        }
    };
    guard(
        output,
        &format!("typeof candidate === \"{primitive}\""),
        code,
        message,
    );
    if primitive == "number" {
        reject(
            output,
            "Number.isNaN(candidate)",
            "NOT_A_NUMBER_VALUE",
            "the value is NaN",
        );
        guard(
            output,
            "Number.isFinite(candidate)",
            "NOT_FINITE",
            "the value is not finite",
        );
    }
    match scalar {
        "integer" => {
            guard(
                output,
                "Number.isInteger(candidate)",
                "NOT_AN_INTEGER",
                "the value is not an integer",
            );
            guard(
                output,
                "Number.isSafeInteger(candidate)",
                "INTEGER_OUT_OF_SAFE_RANGE",
                "the magnitude exceeds Number.MAX_SAFE_INTEGER",
            );
        }
        "float32" => guard(
            output,
            "Number.isFinite(Math.fround(candidate))",
            "NOT_A_NUMBER_VALUE",
            "the value is outside the binary32 range",
        ),
        "bytes" => guard(
            output,
            "isBase64(candidate)",
            "NOT_BASE64",
            "the value is not well-formed base64",
        ),
        "datetime" => reject(
            output,
            "!isRfc3339DateTime(candidate)",
            "SHAPE_MISMATCH",
            "the value is not an RFC 3339 date-time",
        ),
        "date" => reject(
            output,
            "!isRfc3339Date(candidate)",
            "SHAPE_MISMATCH",
            "the value is not an RFC 3339 full-date",
        ),
        "duration" => reject(
            output,
            "!isIsoDuration(candidate)",
            "SHAPE_MISMATCH",
            "the value is not an ISO 8601 duration",
        ),
        "uuid" => reject(
            output,
            "!isCanonicalUuid(candidate)",
            "SHAPE_MISMATCH",
            "the value is not an 8-4-4-4-12 UUID",
        ),
        "decimal" => {
            if let Some(decimal) = entry.validation.decimal {
                let precision = decimal
                    .get("precision")
                    .and_then(Json::as_i64)
                    .unwrap_or_default();
                let scale = decimal
                    .get("scale")
                    .and_then(Json::as_i64)
                    .unwrap_or_default();
                reject(output, &format!("!isCanonicalDecimal(candidate) || !decimalWithinPolicy(candidate, {precision}, {scale})"), "SHAPE_MISMATCH", "the decimal value is not canonical or is outside its policy");
            }
        }
        _ => {}
    }
    constraints(output, entry)
}

fn reject(output: &mut String, condition: &str, code: &str, message: &str) {
    let message = literal(message);
    writeln!(output, "\tif ({condition}) {{\n\t\tfail(errors, pointer, CODES.{code}, {message});\n\t\treturn false;\n\t}}").expect("write into String");
}

fn guard(output: &mut String, condition: &str, code: &str, message: &str) {
    reject(output, &negated(condition), code, message);
}

fn negated(condition: &str) -> String {
    if [
        " && ", " || ", " === ", " !== ", " >= ", " <= ", " > ", " < ",
    ]
    .iter()
    .any(|symbol| condition.contains(symbol))
    {
        format!("!({condition})")
    } else {
        format!("!{condition}")
    }
}

fn constraints<'a>(output: &mut String, entry: &Entry<'a>) -> Result<(), Unsupported<'a>> {
    constraints_with_unique(output, entry, "isUniqueCollection")
}

fn constraints_with_unique<'a>(
    output: &mut String,
    entry: &Entry<'a>,
    uniqueness: &str,
) -> Result<(), Unsupported<'a>> {
    let kind = match entry.form {
        Form::Sequence(_) => "sequence",
        Form::Map(_) => "map",
        _ => "",
    };
    emit_constraints(
        output,
        &entry.validation.constraints,
        ConstraintDomain {
            kind,
            scalar: entry.validation.scalar.unwrap_or_default(),
            wide: entry.validation.wide(),
            uniqueness,
            native_field: false,
        },
        "\t",
        "pointer",
    )
}

struct ConstraintDomain<'a> {
    kind: &'a str,
    scalar: &'a str,
    wide: bool,
    uniqueness: &'a str,
    native_field: bool,
}

fn emit_constraints<'a>(
    output: &mut String,
    constraints: &[&'a Json],
    domain: ConstraintDomain<'_>,
    indent: &str,
    pointer: &str,
) -> Result<(), Unsupported<'a>> {
    for constraint in constraints {
        let keyword = text(constraint, "keyword");
        let Some(condition) = condition(&domain, keyword, constraint) else {
            return Err(Unsupported {
                identity: text(constraint, "identity"),
                feature: keyword,
            });
        };
        let condition = negated(&condition);
        let code = literal(text(constraint, "diagnosticCode"));
        let message = if domain.native_field {
            format!("the {keyword} constraint is not satisfied")
        } else {
            format!(
                "the {keyword} constraint {} is not satisfied",
                text(constraint, "identity")
            )
        };
        let message = literal(&message);
        writeln!(
            output,
            "{indent}if ({condition}) {{\n{indent}\tfail(errors, {pointer}, {code}, {message});\n{indent}}}"
        )
        .expect("write into String");
    }
    Ok(())
}

fn condition(domain: &ConstraintDomain<'_>, keyword: &str, constraint: &Json) -> Option<String> {
    let operands = constraint.get("operands")?;
    let scalar = domain.scalar;
    let wide = domain.wide;
    if let Some(operator) = order(keyword) {
        let value = operands.get("value")?;
        let literal = js_value(value);
        return Some(match scalar {
            "duration" => return None,
            "date" | "datetime" => {
                format!("compareInstant(candidate, {literal}) {operator} 0")
            }
            "decimal" => format!("compareDecimal(candidate, {literal}) {operator} 0"),
            "integer" if wide => format!("BigInt(candidate) {operator} BigInt({literal})"),
            "integer" => format!("candidate {operator} {}", number_operand(value)?),
            "float32" => format!("Math.fround(candidate) {operator} Math.fround({literal})"),
            _ => format!("candidate {operator} {literal}"),
        });
    }
    let length = match domain.kind {
        "sequence" => "candidate.length",
        "map" => "ownKeys(candidate).length",
        _ if scalar == "bytes" => "base64OctetLength(candidate)",
        _ => "codePointLength(candidate)",
    };
    Some(match keyword {
        "minLength" => format!("{length} >= {}", js_value(operands.get("value")?)),
        "maxLength" => format!("{length} <= {}", js_value(operands.get("value")?)),
        "nonEmpty" => format!("{length} > 0"),
        "pattern" => format!(
            "new RegExp({}).test(candidate)",
            js_value(operands.get("regex")?)
        ),
        "format" => {
            let name = text(operands, "name");
            match crate::enforcement::grammar(name) {
                Some(grammar) => format!("new RegExp({}).test(candidate)", literal(grammar)),
                None => format_check(name)?.to_owned(),
            }
        }
        "enumValues" => enum_condition(scalar, wide, operands.get("values")?.as_array()?)?,
        "notEnumValues" => format!(
            "!({})",
            enum_condition(scalar, wide, operands.get("values")?.as_array()?)?
        ),
        "unique" => format!("{}(candidate)", domain.uniqueness),
        _ => return None,
    })
}

pub(super) fn order(keyword: &str) -> Option<&'static str> {
    Some(match keyword {
        "min" => ">=",
        "max" => "<=",
        "exclusiveMin" => ">",
        "exclusiveMax" => "<",
        _ => return None,
    })
}

fn enum_condition(scalar: &str, wide: bool, values: &[Json]) -> Option<String> {
    let members = values
        .iter()
        .map(|value| {
            if scalar == "integer" && !wide {
                number_operand(value)
            } else {
                Some(js_value(value))
            }
        })
        .collect::<Option<Vec<_>>>()?
        .join(", ");
    let test = match scalar {
        "integer" if wide => format!("typeof candidate === \"string\" && /^(0|-?[1-9][0-9]*)$/.test(candidate) && [{members}].some((enumMember) => BigInt(enumMember) === BigInt(candidate))"),
        "integer" => format!("typeof candidate === \"number\" && Number.isSafeInteger(candidate) && [{members}].some((enumMember) => enumMember === candidate)"),
        "float32" => format!("typeof candidate === \"number\" && Number.isFinite(Math.fround(candidate)) && [{members}].some((enumMember) => Math.fround(enumMember) === Math.fround(candidate))"),
        "float64" => format!("typeof candidate === \"number\" && Number.isFinite(candidate) && [{members}].some((enumMember) => enumMember === candidate)"),
        "decimal" => format!("typeof candidate === \"string\" && isCanonicalDecimal(candidate) && [{members}].some((enumMember) => compareDecimal(enumMember, candidate) === 0)"),
        "boolean" | "string" => format!("typeof candidate === \"{scalar}\" && [{members}].some((enumMember) => enumMember === candidate)"),
        _ => format!("[{members}].some((enumMember) => Object.is(enumMember, candidate))"),
    };
    Some(test)
}

pub(super) fn format_check(name: &str) -> Option<&'static str> {
    Some(match name {
        "agent-ix:uuid" => "isCanonicalUuid(candidate)",
        "agent-ix:date" => "isRfc3339Date(candidate)",
        "agent-ix:date-time" => "isRfc3339DateTime(candidate)",
        "agent-ix:duration" => "isIsoDuration(candidate)",
        _ => return None,
    })
}

fn number_operand(value: &Json) -> Option<String> {
    let number = value.as_str()?.parse::<f64>().ok()?;
    Some(ecma_number_to_string(number))
}

/// A JavaScript string literal for `value`. The formatter does not keep a byte order mark
/// written inside a literal, and a zero-width or bidirectional control hides in source,
/// so each is written as its escape.
#[implements("FR-066-AC-45", "FR-066-AC-46")]
fn literal(value: &str) -> String {
    super::types::escape_hidden(serde_json::to_string(value).expect("encode JSON string"))
}

#[implements("FR-066-AC-45", "FR-066-AC-46")]
fn js_value(value: &Json) -> String {
    if let Some(number) = value.as_f64() {
        ecma_number_to_string(number)
    } else {
        super::types::escape_hidden(to_document_string(value))
    }
}
