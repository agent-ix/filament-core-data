//! The one reader through which input text becomes a `serde_json` value.
//!
//! The compiler builds `serde_json` with `arbitrary_precision` and
//! `raw_value`, under which a member named `$serde_json::private::Number` or
//! `$serde_json::private::RawValue` silently becomes a number or other JSON.
//! Input that carries such a member is refused with its location instead.

use agent_ix_semantic_ir::json::reserved_member;
use ix_trace_rs::implements;
use serde::de::{Deserialize, Error as _};

/// The refusal text for a reserved member at `pointer`.
fn refusal(pointer: &str, name: &str) -> String {
    format!(
        "member `{name}` at `{pointer}` has a name `serde_json` reserves, so the input cannot be read"
    )
}

/// `serde_json::from_str`, refusing a reserved member name.
#[implements("FR-063-AC-24")]
pub fn from_str<'a, T: Deserialize<'a>>(text: &'a str) -> Result<T, serde_json::Error> {
    if let Some((pointer, name)) = reserved_member(text) {
        return Err(serde_json::Error::custom(refusal(&pointer, name)));
    }
    serde_json::from_str(text)
}

/// `serde_json::from_slice`, refusing a reserved member name.
pub fn from_slice<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, serde_json::Error> {
    match std::str::from_utf8(bytes) {
        Ok(text) => from_str(text),
        Err(_) => serde_json::from_slice(bytes),
    }
}

/// The refusal for a reserved member name in the YAML frontmatter of
/// `document`, which the extraction engine reads into a `serde_json` value.
///
/// The frontmatter is delimited as the engine delimits it; YAML that does not
/// parse is left for the engine to report.
#[implements("FR-063-AC-24")]
pub fn reserved_frontmatter_member(document: &str) -> Option<String> {
    let text = document.strip_prefix('\u{FEFF}').unwrap_or(document);
    let rest = text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))?;
    let yaml = &rest[..rest.find("\n---")?];
    let value = yaml_serde::from_str::<yaml_serde::Value>(yaml).ok()?;
    let mut stack = vec![(String::new(), &value)];
    while let Some((pointer, node)) = stack.pop() {
        match node {
            yaml_serde::Value::Sequence(items) => {
                for (index, item) in items.iter().enumerate() {
                    stack.push((format!("{pointer}/{index}"), item));
                }
            }
            yaml_serde::Value::Mapping(members) => {
                for (key, value) in members {
                    let name = key.as_str().unwrap_or_default();
                    let at = format!("{pointer}/{}", name.replace('~', "~0").replace('/', "~1"));
                    if matches!(
                        name,
                        "$serde_json::private::Number" | "$serde_json::private::RawValue"
                    ) {
                        return Some(refusal(&at, name));
                    }
                    stack.push((at, value));
                }
            }
            yaml_serde::Value::Tagged(tagged) => stack.push((pointer, &tagged.value)),
            yaml_serde::Value::Null
            | yaml_serde::Value::Bool(_)
            | yaml_serde::Value::Number(_)
            | yaml_serde::Value::String(_) => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;
    use serde_json::Value;

    #[trace("TC-2657", "FR-063-AC-24")]
    #[test]
    fn tc_2657_a_reserved_member_name_is_refused_with_its_pointer() {
        for name in ["Number", "RawValue"] {
            let text = format!(r#"{{"a":[0,{{"$serde_json::private::{name}":"1"}}]}}"#);
            let error = from_str::<Value>(&text).unwrap_err().to_string();
            assert!(
                error.contains(&format!("at `/a/1/$serde_json::private::{name}`")),
                "{error}"
            );
            let escaped = format!(r#"{{"\u0024serde_json::private::{name}":"1"}}"#);
            assert!(from_slice::<Value>(escaped.as_bytes()).is_err());
            let document = format!("---\nid: A\nx:\n  - $serde_json::private::{name}: '1'\n---\n");
            let refused = reserved_frontmatter_member(&document).unwrap();
            assert!(
                refused.contains(&format!("at `/x/0/$serde_json::private::{name}`")),
                "{refused}"
            );
        }
        let kept = r#"{"a":"$serde_json::private::Number","b":1.5}"#;
        assert_eq!(from_str::<Value>(kept).unwrap()["b"].to_string(), "1.5");
        assert!(from_str::<Value>("{").is_err());
        assert_eq!(
            reserved_frontmatter_member("---\nid: $serde_json::private::Number\n---\n"),
            None
        );
    }
}
