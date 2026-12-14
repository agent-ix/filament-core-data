//! Deterministic Rust literals under the generated crate's formatting rules.

use ix_trace_rs::implements;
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

/// The opening of `{head} for {name}`, which rustfmt moves the `for` clause and
/// the brace of onto their own lines once it passes 100 columns.
pub(super) fn impl_header(head: &str, name: &str) -> Vec<String> {
    let line = format!("{head} for {name} {{");
    if width(&line) <= 100 {
        return vec![line];
    }
    vec![head.to_owned(), format!("    for {name}"), "{".to_owned()]
}

/// The opening of `impl {name} {`, which rustfmt breaks into `impl`, the name
/// indented, and the brace once the line passes 100 columns while the indented
/// name still fits, and leaves alone when it does not.
#[implements("FR-060-AC-3")]
pub(super) fn inherent_header(name: &str) -> Vec<String> {
    let line = format!("impl {name} {{");
    if width(&line) <= 100 || width(name) + 4 > 100 {
        return vec![line];
    }
    vec!["impl".to_owned(), format!("    {name}"), "{".to_owned()]
}

/// The opening of `pub struct {name} {` or `struct {name} {`, whose brace
/// rustfmt moves onto its own line once the line passes 100 columns.
#[implements("FR-060-AC-3")]
pub(super) fn struct_header(head: &str, name: &str, open: &str) -> Vec<String> {
    let line = format!("{head} {name} {open}");
    if open != "{" || width(&line) <= 100 {
        return vec![line];
    }
    vec![format!("{head} {name}"), open.to_owned()]
}

/// The opening of `impl<'de> {path}<'de> for {name}`.
pub(super) fn deserialize_header(path: &str, name: &str) -> Vec<String> {
    impl_header(&format!("impl<'de> {path}<'de>"), name)
}

/// A tuple struct over one type, split as rustfmt splits it past 100 columns.
pub(super) fn tuple_struct(name: &str, inner: &str) -> Vec<String> {
    let line = format!("pub struct {name}({inner});");
    if width(&line) <= 100 {
        return vec![line];
    }
    vec![
        format!("pub struct {name}("),
        format!("    {inner},"),
        ");".to_owned(),
    ]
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
    broken_call(indent, head, arguments, suffix)
}

/// A call with each argument on its own line, whatever its width.
pub(super) fn broken_call(
    indent: &str,
    head: &str,
    arguments: &[String],
    suffix: &str,
) -> Vec<String> {
    let mut lines = vec![format!("{indent}{head}(")];
    let column = width(indent) + INDENT.len();
    for argument in arguments {
        let laid = if argument.starts_with('"') {
            vec![argument.clone()]
        } else {
            lay(argument, column, column, 1, false)
        };
        let count = laid.len();
        for (at, line) in laid.into_iter().enumerate() {
            let line = if at == 0 {
                format!("{indent}{INDENT}{line}")
            } else {
                line
            };
            let end = if at + 1 == count { "," } else { "" };
            lines.push(format!("{line}{end}"));
        }
    }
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

/// A Rust string literal for `text`. A control, zero-width, direction or
/// bidirectional character is written as its `\u{..}` escape: rustc refuses the
/// raw ones in a literal, and the value is the same.
#[implements("FR-055-AC-19")]
pub(super) fn rust_string(text: &str) -> String {
    let mut output = String::from("\"");
    for character in text.chars() {
        match character {
            '"' => output.push_str("\\\""),
            '\\' => output.push_str("\\\\"),
            '\n' => output.push_str("\\n"),
            '\r' => output.push_str("\\r"),
            '\t' => output.push_str("\\t"),
            character
                if character < '\u{20}'
                    || character == '\u{7f}'
                    || super::names::is_hidden(character) =>
            {
                let _ = write!(output, "\\u{{{:x}}}", u32::from(character));
            }
            _ => output.push(character),
        }
    }
    output.push('"');
    output
}

/// The width past which rustfmt puts each call of a method chain on its own
/// line.
const CHAIN_WIDTH: usize = 60;

/// The width past which rustfmt puts each argument of a call on its own line.
const CALL_WIDTH: usize = 60;

/// The lines of an `if` header over `test` as rustfmt lays them out when the
/// statement starts `column` columns in. Each line begins with `indent`, which
/// is where the caller's text is written. A condition that spans lines puts
/// the opening brace on a line of its own, unless the condition is a single
/// call or macro, whose closing bracket carries it. A method chain that spans
/// lines puts the brace on its own line.
pub(super) fn if_header(indent: &str, column: usize, test: &str) -> Vec<String> {
    let laid = lay(test, column, column + 3, 2, false);
    let mut lines: Vec<String> = laid
        .iter()
        .enumerate()
        .map(|(at, line)| {
            if at == 0 {
                format!("{indent}if {line}")
            } else {
                format!("{indent}{}", &line[column..])
            }
        })
        .collect();
    let chained = laid
        .iter()
        .skip(1)
        .any(|line| line[column..].starts_with("    ."));
    let compound =
        split_top_level(test, " || ").len() > 1 || split_operator(test).is_some() || chained;
    if laid.len() == 1 {
        lines[0].push_str(" {");
    } else if compound {
        lines.push(format!("{indent}{{"));
    } else if let Some(last) = lines.last_mut() {
        last.push_str(" {");
    }
    lines
}

fn spaces(count: usize) -> String {
    " ".repeat(count)
}

/// A call or macro invocation cut into its name and arguments.
fn split_call(expression: &str) -> Option<(&str, Vec<&str>)> {
    let open = expression.find('(')?;
    let name = &expression[..open];
    if name.contains(['.', ' ', '(', '[']) || !expression.ends_with(')') {
        return None;
    }
    let mut depth = 0usize;
    for (at, character) in expression.char_indices().skip(open) {
        match character {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 && at + 1 != expression.len() {
                    return None;
                }
            }
            _ => {}
        }
    }
    let inner = &expression[open + 1..expression.len() - 1];
    Some((
        name,
        split_top_level(inner, ",")
            .into_iter()
            .map(str::trim)
            .collect(),
    ))
}

/// Whether rustfmt breaks `expression` for a chain or an argument list that
/// is too wide, wherever the line that holds it ends.
fn too_wide(expression: &str) -> bool {
    let operands = split_top_level(expression, " || ");
    if operands.len() > 1 {
        return operands.iter().any(|operand| too_wide(operand));
    }
    if let Some((left, _, right)) = split_operator(expression) {
        return too_wide(left) || too_wide(right);
    }
    let bare = expression.strip_prefix('!').unwrap_or(expression);
    if let Some((_, arguments)) = split_call(bare) {
        return width(&arguments.join(", ")) > CALL_WIDTH
            || arguments.iter().any(|argument| too_wide(argument));
    }
    split_chain(expression).len() > 2 && width(expression) > CHAIN_WIDTH
}

/// `expression` laid out where its first line starts at column `first` and
/// its continuation lines are indented from `column`, leaving `reserve`
/// columns after the last line for what follows it. The first line carries no
/// indentation; the others carry their own.
fn lay(
    expression: &str,
    column: usize,
    first: usize,
    reserve: usize,
    in_macro: bool,
) -> Vec<String> {
    if first + width(expression) + reserve <= MAX_WIDTH && !too_wide(expression) {
        return vec![expression.to_owned()];
    }
    let deeper = column + INDENT.len();
    let operands = split_top_level(expression, " || ");
    if operands.len() > 1 {
        let mut lines = lay(operands[0], column, first, 0, in_macro);
        for (at, operand) in operands.iter().enumerate().skip(1) {
            let after = if at + 1 == operands.len() { reserve } else { 0 };
            let inner = lay(operand, deeper, deeper + 3, after, in_macro);
            lines.push(format!("{}|| {}", spaces(deeper), inner[0]));
            lines.extend(inner.into_iter().skip(1));
        }
        return lines;
    }
    if let Some((left, operator, right)) = split_operator(expression) {
        let mut lines = lay(left, column, first, 0, in_macro);
        let inner = lay(
            right,
            deeper,
            deeper + width(operator) + 1,
            reserve,
            in_macro,
        );
        lines.push(format!("{}{operator} {}", spaces(deeper), inner[0]));
        lines.extend(inner.into_iter().skip(1));
        return lines;
    }
    let (negation, bare) = expression
        .strip_prefix('!')
        .map_or(("", expression), |rest| ("!", rest));
    if let Some((name, arguments)) = split_call(bare) {
        let macro_call = name.ends_with('!');
        let mut lines = vec![format!("{negation}{name}(")];
        for (at, argument) in arguments.iter().enumerate() {
            let last = at + 1 == arguments.len();
            let comma = if last && (macro_call || in_macro) {
                ""
            } else {
                ","
            };
            let inner = lay(
                argument,
                deeper,
                deeper,
                comma.len(),
                macro_call || in_macro,
            );
            let count = inner.len();
            for (index, line) in inner.into_iter().enumerate() {
                let line = if index == 0 {
                    format!("{}{line}", spaces(deeper))
                } else {
                    line
                };
                let end = if index + 1 == count { comma } else { "" };
                lines.push(format!("{line}{end}"));
            }
        }
        lines.push(format!("{})", spaces(column)));
        return lines;
    }
    let links = split_chain(expression);
    if links.len() > 1 {
        let mut links = links.into_iter();
        let mut root = links.next().unwrap_or_default();
        if width(&root) <= INDENT.len() {
            root.push_str(&links.next().unwrap_or_default());
        }
        if first + width(&root) + reserve > MAX_WIDTH
            && root.starts_with('(')
            && root.ends_with(')')
        {
            let inner = split_chain(&root[1..root.len() - 1]);
            if inner.len() > 1 {
                let mut lines = vec![format!("({}", inner[0])];
                lines.extend(
                    inner[1..]
                        .iter()
                        .map(|link| format!("{}{link}", spaces(deeper))),
                );
                if let Some(last) = lines.last_mut() {
                    last.push(')');
                }
                lines.extend(links.map(|link| format!("{}{link}", spaces(column))));
                return lines;
            }
        }
        let mut lines = vec![root];
        lines.extend(links.map(|link| format!("{}{link}", spaces(deeper))));
        return lines;
    }
    vec![expression.to_owned()]
}

/// `text` cut at each `separator` outside every bracket.
fn split_top_level<'a>(text: &'a str, separator: &str) -> Vec<&'a str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (at, character) in text.char_indices() {
        match character {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth == 0 && text[at..].starts_with(separator) {
            parts.push(&text[start..at]);
            start = at + separator.len();
        }
    }
    parts.push(&text[start..]);
    parts
}

/// A comparison cut at its first operator outside every bracket.
fn split_operator(test: &str) -> Option<(&str, &str, &str)> {
    ["<=", ">=", "==", "!=", "<", ">"]
        .iter()
        .find_map(|operator| {
            let pattern = format!(" {operator} ");
            let parts = split_top_level(test, &pattern);
            (parts.len() == 2).then(|| (parts[0], *operator, parts[1]))
        })
}

/// A method chain cut into its root and one link per call.
fn split_chain(expression: &str) -> Vec<String> {
    let mut depth = 0usize;
    let mut links = Vec::new();
    let mut start = 0;
    for (at, character) in expression.char_indices() {
        match character {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            '.' if depth == 0 && at > 0 => {
                links.push(expression[start..at].to_owned());
                start = at;
            }
            _ => {}
        }
    }
    links.push(expression[start..].to_owned());
    links
}
