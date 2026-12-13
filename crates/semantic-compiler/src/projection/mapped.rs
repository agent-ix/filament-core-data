use super::{invalid, text, Output, Request, Result};
use serde_json::{json, Value};

pub(super) fn markdown(req: &Request<'_>) -> Result<Output> {
    let doc = quire_rs::parser::parse_document(text(req.fixture, "document")?);
    let sections = quire_rs::query::sections(&doc, None);
    let mut rows = vec![];
    for (id, locus) in &req.fields {
        let value = if let Some(key) = locus.strip_prefix("frontmatter.") {
            doc.frontmatter
                .as_ref()
                .and_then(|map| map.get(key))
                .cloned()
        } else if let Some(relation) = locus.strip_prefix("relationship:") {
            let matches = doc
                .frontmatter
                .as_ref()
                .and_then(|map| map.get("relationships"))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|r| r["type"] == relation)
                .collect::<Vec<_>>();
            match matches.as_slice() {
                [entry] => entry.get("target").cloned(),
                _ => None,
            }
        } else if let Some(path) = locus.strip_prefix("heading:") {
            let (title, part) = path.split_once('/').unwrap_or((path, "heading"));
            let matches = sections
                .iter()
                .filter(|s| s.heading == title)
                .collect::<Vec<_>>();
            match matches.as_slice() {
                [section] => match part {
                    "heading" => Some(json!(section.heading)),
                    "body" if !section.content.trim().is_empty() => {
                        Some(json!(section.content.trim()))
                    }
                    _ => {
                        let column = part
                            .strip_prefix("column:")
                            .ok_or_else(|| invalid(format!("unknown locus {locus}")))?;
                        let mut columns = vec![];
                        for table in quire_rs::query::parse_tables(&section.content) {
                            for (index, header) in table.headers.iter().enumerate() {
                                if header == column {
                                    let cells = table
                                        .rows
                                        .iter()
                                        .map(|r| r.get(index))
                                        .collect::<Option<Vec<_>>>()
                                        .ok_or_else(|| invalid("incomplete table column"))?;
                                    columns.push(json!(cells));
                                }
                            }
                        }
                        if columns.len() == 1 {
                            columns.pop()
                        } else {
                            None
                        }
                    }
                },
                _ => None,
            }
        } else {
            None
        };
        let value = value
            .filter(|v| !v.is_null())
            .ok_or_else(|| invalid(format!("missing or ambiguous locus {locus}")))?;
        rows.push(json!({"identity":id,"locus":locus,"value":value}));
    }
    Ok(Output::new(
        "loci.json",
        serde_json::to_vec_pretty(&rows)?,
        json!({"quire-rs":"0.67.1"}),
    ))
}
