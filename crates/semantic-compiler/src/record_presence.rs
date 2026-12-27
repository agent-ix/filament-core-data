//! Required record-level JSON Schema clauses over direct member presence.

use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;
use std::collections::BTreeSet;

const IDENTITY: &str = "ix://agent-ix/semantic-core/extension/json-schema-record-validation";
const MAX_DEPTH: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RecordPresence {
    identity: String,
    expression: Expression,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Expression {
    Always(bool),
    Present(String),
    All(Vec<Expression>),
    Any(Vec<Expression>),
    ExactlyOne(Vec<Expression>),
    Not(Box<Expression>),
}

impl RecordPresence {
    #[implements("FR-155-AC-16")]
    pub(crate) fn from_type(definition: &Json) -> Result<Option<Self>, String> {
        let extensions = definition
            .get("extensions")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .filter(|extension| {
                extension.get("identity").and_then(Json::as_str) == Some(IDENTITY)
                    && extension.get("required").and_then(Json::as_bool) == Some(true)
            })
            .collect::<Vec<_>>();
        let [extension] = extensions.as_slice() else {
            return match extensions.len() {
                0 => Ok(None),
                _ => Err("multiple required record-validation extensions".to_owned()),
            };
        };
        if definition.get("kind").and_then(Json::as_str) != Some("record") {
            return Err(
                "required record-validation extension applies to a non-record type".to_owned(),
            );
        }
        let declarations = definition
            .get("fields")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .collect::<Vec<_>>();
        let fields = definition
            .get("fields")
            .and_then(Json::as_array)
            .into_iter()
            .flatten()
            .filter_map(|field| field.get("name").and_then(Json::as_str))
            .collect::<BTreeSet<_>>();
        let defaulted = declarations
            .iter()
            .filter(|field| {
                field.get("presence").and_then(Json::as_str) == Some("optional")
                    && field.get("defaultKind").and_then(Json::as_str) == Some("semantic")
            })
            .filter_map(|field| field.get("name").and_then(Json::as_str))
            .collect::<BTreeSet<_>>();
        let schema = extension
            .get("payload")
            .and_then(|payload| payload.get("schema"))
            .ok_or_else(|| "required record-validation extension has no schema".to_owned())?;
        let expression = parse_schema(schema, &fields, &defaulted, 0)?;
        Ok(Some(Self {
            identity: IDENTITY.to_owned(),
            expression,
        }))
    }

    #[implements("FR-155-AC-16")]
    pub(crate) fn rust_expression(
        &self,
        member: impl Fn(&str) -> Option<(String, bool)>,
    ) -> String {
        self.expression
            .render(
                &mut |name| {
                    let Some((identifier, optional)) = member(name) else {
                        return Ok("false".to_owned());
                    };
                    Ok(if optional {
                        format!("{identifier}.is_some()")
                    } else {
                        "true".to_owned()
                    })
                },
                &mut |values| {
                    format!(
                        "({}) == 1",
                        values
                            .iter()
                            .map(|value| format!("if {value} {{ 1usize }} else {{ 0usize }}"))
                            .collect::<Vec<_>>()
                            .join(" + ")
                    )
                },
                "&&",
                "||",
                "!",
                "true",
                "false",
            )
            .unwrap_or_else(|_| "false".to_owned())
    }

    #[implements("FR-155-AC-16")]
    pub(crate) fn typescript_expression(&self) -> String {
        self.expression
            .render(
                &mut |name| {
                    Ok(format!(
                        "ownMember(candidate, {}).state === \"value\"",
                        serde_json::Value::String(name.to_owned())
                    ))
                },
                &mut |values| {
                    format!(
                        "({}) === 1",
                        values
                            .iter()
                            .map(|value| format!("Number({value})"))
                            .collect::<Vec<_>>()
                            .join(" + ")
                    )
                },
                "&&",
                "||",
                "!",
                "true",
                "false",
            )
            .expect("the parsed expression has known member names")
    }

    #[implements("FR-155-AC-16")]
    pub(crate) fn python_expression(&self, member: impl Fn(&str) -> Option<String>) -> String {
        self.expression
            .render(
                &mut |name| Ok(member(name).unwrap_or_else(|| "False".to_owned())),
                &mut |values| format!("sum(({},)) == 1", values.join(", ")),
                "and",
                "or",
                "not ",
                "True",
                "False",
            )
            .unwrap_or_else(|_| "False".to_owned())
    }

    pub(crate) fn identity(&self) -> &str {
        &self.identity
    }
}

impl Expression {
    fn render(
        &self,
        member: &mut impl FnMut(&str) -> Result<String, String>,
        exactly_one: &mut impl FnMut(Vec<String>) -> String,
        all: &str,
        any: &str,
        negate: &str,
        true_literal: &str,
        false_literal: &str,
    ) -> Result<String, String> {
        match self {
            Self::Always(value) => Ok(if *value { true_literal } else { false_literal }.to_owned()),
            Self::Present(name) => member(name),
            Self::Not(expression) => Ok(format!(
                "{negate}({})",
                expression.render(
                    member,
                    exactly_one,
                    all,
                    any,
                    negate,
                    true_literal,
                    false_literal
                )?
            )),
            Self::All(expressions) => render_many(
                expressions,
                all,
                member,
                exactly_one,
                all,
                any,
                negate,
                true_literal,
                false_literal,
            ),
            Self::Any(expressions) => render_many(
                expressions,
                any,
                member,
                exactly_one,
                all,
                any,
                negate,
                true_literal,
                false_literal,
            ),
            Self::ExactlyOne(expressions) => {
                let values = expressions
                    .iter()
                    .map(|expression| {
                        expression.render(
                            member,
                            exactly_one,
                            all,
                            any,
                            negate,
                            true_literal,
                            false_literal,
                        )
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                Ok(exactly_one(values))
            }
        }
    }
}

fn render_many(
    expressions: &[Expression],
    operator: &str,
    member: &mut impl FnMut(&str) -> Result<String, String>,
    exactly_one: &mut impl FnMut(Vec<String>) -> String,
    all: &str,
    any: &str,
    negate: &str,
    true_literal: &str,
    false_literal: &str,
) -> Result<String, String> {
    if expressions.is_empty() {
        return Ok(if operator == all {
            true_literal
        } else {
            false_literal
        }
        .to_owned());
    }
    expressions
        .iter()
        .map(|expression| {
            expression
                .render(
                    member,
                    exactly_one,
                    all,
                    any,
                    negate,
                    true_literal,
                    false_literal,
                )
                .map(|value| format!("({value})"))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|values| values.join(&format!(" {operator} ")))
}

#[implements("FR-155-AC-16")]
fn parse_schema(
    schema: &Json,
    fields: &BTreeSet<&str>,
    defaulted: &BTreeSet<&str>,
    depth: usize,
) -> Result<Expression, String> {
    if depth > MAX_DEPTH {
        return Err("record-validation presence schema exceeds depth limit".to_owned());
    }
    let object = schema
        .as_object()
        .ok_or_else(|| "record-validation schema node must be an object".to_owned())?;
    if object
        .iter()
        .any(|(key, _)| !matches!(key.as_str(), "required" | "anyOf" | "oneOf" | "not"))
    {
        return Err("unsupported keyword in record-validation presence schema".to_owned());
    }
    let mut clauses = Vec::new();
    if let Some(required) = object
        .iter()
        .find_map(|(key, value)| (key == "required").then_some(value))
    {
        let names = required
            .as_array()
            .ok_or_else(|| "record-validation required must be an array".to_owned())?;
        let mut seen = BTreeSet::new();
        for name in names {
            let name = name
                .as_str()
                .ok_or_else(|| "record-validation required names must be strings".to_owned())?;
            if !fields.contains(name) {
                return Err(format!(
                    "record-validation required names unknown member {name}"
                ));
            }
            if defaulted.contains(name) {
                return Err(format!(
                    "record-validation cannot preserve input presence for defaulted optional member {name}"
                ));
            }
            if !seen.insert(name) {
                return Err(format!("record-validation required repeats member {name}"));
            }
            clauses.push(Expression::Present(name.to_owned()));
        }
    }
    for (keyword, expression) in [("anyOf", "any"), ("oneOf", "one")] {
        if let Some(alternatives) = object
            .iter()
            .find_map(|(key, value)| (key == keyword).then_some(value))
        {
            let alternatives = alternatives
                .as_array()
                .filter(|alternatives| alternatives.len() >= 2)
                .ok_or_else(|| format!("record-validation {keyword} needs at least two schemas"))?;
            let alternatives = alternatives
                .iter()
                .map(|schema| parse_schema(schema, fields, defaulted, depth + 1))
                .collect::<Result<Vec<_>, _>>()?;
            clauses.push(if expression == "any" {
                Expression::Any(alternatives)
            } else {
                Expression::ExactlyOne(alternatives)
            });
        }
    }
    if let Some(schema) = object
        .iter()
        .find_map(|(key, value)| (key == "not").then_some(value))
    {
        clauses.push(Expression::Not(Box::new(parse_schema(
            schema,
            fields,
            defaulted,
            depth + 1,
        )?)));
    }
    Ok(match clauses.len() {
        0 => Expression::Always(true),
        1 => clauses.pop().expect("one clause"),
        _ => Expression::All(clauses),
    })
}

#[cfg(test)]
mod tests {
    use super::RecordPresence;
    use agent_ix_semantic_ir::json::parse;
    use ix_trace_rs::trace;

    fn record(schema: &str) -> agent_ix_semantic_ir::json::Json {
        parse(&format!(
            r#"{{"kind":"record","fields":[{{"name":"left","presence":"optional"}},{{"name":"right","presence":"optional"}}],"extensions":[{{"identity":"ix://agent-ix/semantic-core/extension/json-schema-record-validation","required":true,"payload":{{"schema":{schema}}}}}]}}"#
        ))
        .unwrap()
    }

    #[trace("FR-155-AC-16")]
    #[test]
    fn renders_required_presence_logic_and_rejects_unrenderable_keywords() {
        let choice = record(
            r#"{"oneOf":[{"required":["left"],"not":{"required":["right"]}},{"required":["right"],"not":{"required":["left"]}}]}"#,
        );
        let presence = RecordPresence::from_type(&choice).unwrap().unwrap();
        let rust = presence.rust_expression(|name| Some((name.to_owned(), true)));
        assert!(rust.contains("left.is_some()"), "{rust}");
        assert!(rust.contains("right.is_some()"), "{rust}");
        assert!(rust.contains("== 1"), "{rust}");
        let typescript = presence.typescript_expression();
        assert!(
            typescript.contains("ownMember(candidate, \"left\")"),
            "{typescript}"
        );
        let python = presence.python_expression(|name| Some(format!("'{name}' in value")));
        assert!(python.contains("sum(("), "{python}");
        assert!(python.contains("not ("), "{python}");

        let unsupported = record(r#"{"anyOf":[{"required":["left"]},{"$ref":"elsewhere"}]}"#);
        assert!(RecordPresence::from_type(&unsupported)
            .unwrap_err()
            .contains("unsupported keyword"));
    }

    #[trace("FR-155-AC-16")]
    #[test]
    fn rejects_presence_names_outside_the_record() {
        let unsupported = record(r#"{"required":["missing"]}"#);
        assert!(RecordPresence::from_type(&unsupported)
            .unwrap_err()
            .contains("unknown member missing"));
    }

    #[trace("FR-155-AC-16")]
    #[test]
    fn refuses_presence_schemas_deeper_than_the_limit() {
        let mut schema = r#"{"required":["left"]}"#.to_owned();
        for _ in 0..33 {
            schema = format!(r#"{{"not":{schema}}}"#);
        }
        let record = record(&schema);
        assert!(RecordPresence::from_type(&record)
            .unwrap_err()
            .contains("exceeds depth limit"));
    }
}
