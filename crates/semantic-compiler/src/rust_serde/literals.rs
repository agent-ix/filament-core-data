//! Deterministic Rust literals under the generated crate's formatting rules.

use std::fmt::Write;

const MAX_WIDTH: usize = 100;
const STRUCT_WIDTH: usize = 18;
const ARRAY_WIDTH: usize = 60;
const INDENT: &str = "    ";

pub(super) enum Literal {
    Atom(String),
    Some(Box<Literal>),
    Struct(String, Vec<(&'static str, Literal)>),
    Slice(Vec<Literal>),
    Tuple(Vec<Literal>),
}

impl Literal {
    pub(super) fn atom(value: impl Into<String>) -> Self {
        Self::Atom(value.into())
    }

    pub(super) fn option(value: Option<Literal>) -> Self {
        value.map_or_else(|| Self::atom("None"), |value| Self::Some(Box::new(value)))
    }

    fn inline(&self) -> String {
        match self {
            Self::Atom(value) => value.clone(),
            Self::Some(value) => format!("Some({})", value.inline()),
            Self::Struct(path, fields) if fields.is_empty() => format!("{path} {{}}"),
            Self::Struct(path, fields) => format!("{path} {{ {} }}", field_body(fields)),
            Self::Slice(values) => {
                let body = values
                    .iter()
                    .map(Self::inline)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("&[{body}]")
            }
            Self::Tuple(values) => {
                let body = values
                    .iter()
                    .map(Self::inline)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("({body})")
            }
        }
    }

    fn fits_nested(&self) -> bool {
        match self {
            Self::Atom(_) => true,
            Self::Some(value) => value.fits_nested(),
            Self::Struct(_, fields) => {
                width(&field_body(fields)) <= STRUCT_WIDTH
                    && width(&self.inline()) <= MAX_WIDTH
                    && fields.iter().all(|(_, value)| value.fits_nested())
            }
            Self::Slice(values) => values.iter().all(Self::fits_nested),
            Self::Tuple(values) => {
                width(&self.inline()) <= MAX_WIDTH && values.iter().all(Self::fits_nested)
            }
        }
    }

    fn lines(&self, depth: usize, column: usize, trail: usize) -> Vec<String> {
        let pad = INDENT.repeat(depth);
        match self {
            Self::Atom(value) => vec![value.clone()],
            Self::Some(value) => {
                let mut rendered = value.lines(depth, column + 5, trail + 1);
                if matches!(value.as_ref(), Self::Slice(_))
                    && column + width(&self.inline()) + trail <= MAX_WIDTH
                    && value.fits_nested()
                {
                    return vec![self.inline()];
                }
                rendered[0].insert_str(0, "Some(");
                if let Some(last) = rendered.last_mut() {
                    last.push(')');
                }
                rendered
            }
            Self::Struct(path, fields) => {
                let inline = self.inline();
                if column + width(&inline) + trail <= MAX_WIDTH && self.fits_nested() {
                    return vec![inline];
                }
                let mut rendered = vec![format!("{path} {{")];
                for (name, literal) in fields {
                    let field_column = pad.len() + INDENT.len() + width(name) + 2;
                    let mut inner = match literal {
                        Self::Atom(text) if field_column + width(text) + 1 > MAX_WIDTH => {
                            vec![String::new(), format!("{pad}{INDENT}{INDENT}{text}")]
                        }
                        _ => literal.lines(depth + 1, field_column, 1),
                    };
                    let first = &mut inner[0];
                    let separator = if first.is_empty() { "" } else { " " };
                    first.insert_str(0, &format!("{pad}{INDENT}{name}:{separator}"));
                    if let Some(last) = inner.last_mut() {
                        last.push(',');
                    }
                    rendered.extend(inner);
                }
                rendered.push(format!("{pad}}}"));
                rendered
            }
            Self::Slice(values) => {
                let inline = self.inline();
                let len = width(&inline);
                if column + len + trail <= MAX_WIDTH
                    && self.fits_nested()
                    && (values.len() < 2 || len - 3 <= ARRAY_WIDTH)
                {
                    return vec![inline];
                }
                if let [only] = values.as_slice() {
                    let mut inner = only.lines(depth, column + 2, trail + 1);
                    inner[0].insert_str(0, "&[");
                    if let Some(last) = inner.last_mut() {
                        last.push(']');
                    }
                    return inner;
                }
                let mut rendered = vec!["&[".to_owned()];
                for value in values {
                    let mut inner = value.lines(depth + 1, pad.len() + INDENT.len(), 1);
                    inner[0].insert_str(0, &format!("{pad}{INDENT}"));
                    if let Some(last) = inner.last_mut() {
                        last.push(',');
                    }
                    rendered.extend(inner);
                }
                rendered.push(format!("{pad}]"));
                rendered
            }
            Self::Tuple(values) => {
                let inline = self.inline();
                if column + width(&inline) + trail <= MAX_WIDTH && self.fits_nested() {
                    return vec![inline];
                }
                let mut rendered = vec!["(".to_owned()];
                for value in values {
                    let mut inner = value.lines(depth + 1, pad.len() + INDENT.len(), 1);
                    inner[0].insert_str(0, &format!("{pad}{INDENT}"));
                    if let Some(last) = inner.last_mut() {
                        last.push(',');
                    }
                    rendered.extend(inner);
                }
                rendered.push(format!("{pad})"));
                rendered
            }
        }
    }
}

pub(super) fn width(value: &str) -> usize {
    value.encode_utf16().count()
}

pub(super) fn call(indent: &str, head: &str, arguments: &[String], suffix: &str) -> Vec<String> {
    let joined = arguments.join(", ");
    let inline = format!("{indent}{head}({joined}){suffix}");
    let nested = head.rsplit_once('(');
    let enclosing = nested.map_or(0, |(_, inner)| width(inner) + 2 + width(&joined));
    if width(&joined) <= 60 && enclosing <= 60 && width(&inline) <= MAX_WIDTH {
        return vec![inline];
    }
    if let Some((outer, inner)) = nested {
        let item = format!("{indent}{INDENT}{inner}({joined}),");
        if width(&joined) <= 60
            && width(indent) + width(head) + 1 > MAX_WIDTH
            && width(&item) <= MAX_WIDTH
        {
            let suffix = suffix.strip_prefix(')').unwrap_or(suffix);
            return vec![
                format!("{indent}{outer}("),
                item,
                format!("{indent}){suffix}"),
            ];
        }
    }
    let mut lines = vec![format!("{indent}{head}(")];
    lines.extend(
        arguments
            .iter()
            .map(|arg| format!("{indent}{INDENT}{arg},")),
    );
    lines.push(format!("{indent}){suffix}"));
    lines
}

fn field_body(fields: &[(&str, Literal)]) -> String {
    fields
        .iter()
        .map(|(name, value)| format!("{name}: {}", value.inline()))
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn const_item(visibility: &str, name: &str, ty: &str, literal: &Literal) -> Vec<String> {
    let prefix = format!("{visibility}const {name}: {ty} = ");
    let mut lines = literal.lines(0, width(&prefix), 0);
    if lines.len() == 1 && width(&prefix) + width(&lines[0]) < MAX_WIDTH {
        return vec![format!("{prefix}{};", lines[0])];
    }
    if lines.len() == 1 || width(&prefix) + width(&lines[0]) > MAX_WIDTH {
        for line in &mut lines {
            line.insert_str(0, INDENT);
        }
        lines.insert(0, prefix.trim_end().to_owned());
    } else {
        lines[0].insert_str(0, &prefix);
    }
    if let Some(last) = lines.last_mut() {
        last.push(';');
    }
    lines
}

pub(super) fn rust_string(text: &str) -> String {
    let mut output = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character if character < '\u{20}' || character == '\u{7f}' => {
                let _ = write!(output, "\\u{{{:x}}}", u32::from(character));
            }
            _ => output.push(character),
        }
    }
    output.push('"');
    output
}
