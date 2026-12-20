use ix_trace_rs::implements;
use quire_rs::parser::{extract_frontmatter, parse_document};
use quire_rs::semantic::scan::{blocks_in, split_row, Block, Table};
use quire_rs::{sections, QuireSection};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub struct Source<'a> {
    pub scope: &'a str,
    pub path: &'a str,
    pub text: &'a str,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Loss {
    pub locus: String,
    pub line: usize,
    pub reason: &'static str,
}

#[derive(Debug)]
pub struct Projection<'a> {
    pub source: &'a str,
    pub record: Value,
    pub losses: Vec<Loss>,
}

pub fn sha256(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

pub struct Mapping<'a> {
    fields: &'a Map<String, Value>,
    verbs: BTreeSet<&'a str>,
    targets: &'a BTreeMap<String, String>,
}

#[implements("FR-181-AC-1", "FR-181-AC-2", "FR-182-AC-1")]
impl<'a> Mapping<'a> {
    pub fn new(
        mapping: &'a Value,
        manifest: &'a Value,
        schema: &Value,
        targets: &'a BTreeMap<String, String>,
    ) -> Result<Self, String> {
        let fr = &mapping["models"]["FR"];
        let fields = fr["properties"]
            .as_object()
            .ok_or("missing ISO FR mapping")?;
        let properties = schema["properties"]
            .as_object()
            .ok_or("missing ISO FR schema properties")?;
        let entry = manifest["artifact_types"]
            .as_array()
            .and_then(|entries| entries.iter().find(|entry| entry["name"] == "FR"))
            .ok_or("missing ISO FR manifest entry")?;
        if mapping["version"] != 1
            || fr["authority"] != "markdown"
            || fr["round_trip"] != "derived"
            || fr["schema"] != entry["data_schema"]["schema"]
            || fields.len() != properties.len()
            || fields.keys().any(|key| !properties.contains_key(key))
        {
            return Err("ISO FR mapping and release schema disagree".into());
        }
        let mut source_names = BTreeSet::new();
        let mut headings = BTreeSet::new();
        for (key, field) in fields {
            let source = &field["source"];
            let as_text = |value: &'a Value| {
                value
                    .as_str()
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| format!("missing locator for {key}"))
            };
            match (key.as_str(), field["kind"].as_str()) {
                ("relationships", Some("frontmatter")) => {
                    if source
                        != &json!({"key":"relationships", "item_keys":["target","type","cardinality"],"default":[]})
                    {
                        return Err("unsupported relationship mapping".into());
                    }
                    source_names.insert("relationships");
                }
                (_, Some("frontmatter")) if key != "relationships" => {
                    if !source_names.insert(as_text(&source["key"])?) {
                        return Err(format!("duplicate frontmatter alias for {key}"));
                    }
                }
                (_, Some("section")) => {
                    if source["level"] != 2
                        || field["yield"] != "Section"
                        || !headings.insert(as_text(&source["heading"])?)
                    {
                        return Err(format!("unsupported section mapping for {key}"));
                    }
                }
                ("acceptanceCriteria", Some("typed-table")) => {
                    if source["columns"] != json!(["ID", "Criteria", "Verification"])
                        || field["row_id"] != json!({"column":"ID","pattern":r"^{id}-AC-\d+$"})
                        || field["cells"]
                            != json!({
                                "ID":{"property":"id","parse":"row-id"},
                                "Criteria":{"property":"criteria"},
                                "Verification":{"property":"verification","parse":"verification"},
                            })
                        || !headings.insert(as_text(&source["section"])?)
                    {
                        return Err("unsupported criterion mapping".into());
                    }
                }
                ("provenance", Some("provenance"))
                    if source
                        == &json!({
                            "path":"corpus-relative","digest":"sha256-of-bytes-as-read",
                            "source_identity":"caller",
                        }) => {}
                ("constraints", Some("typed-table")) | ("invariants", Some("ocl-clause")) => {}
                _ => return Err(format!("unsupported ISO FR mapping for {key}")),
            }
        }
        let registered = manifest["edge_types"]
            .as_object()
            .ok_or("missing ISO relationship registry")?;
        let allowed = entry["allowed_links"]
            .as_array()
            .ok_or("missing ISO FR allowed links")?
            .iter()
            .map(|verb| verb.as_str().ok_or("invalid ISO FR relationship verb"))
            .collect::<Result<Vec<_>, _>>()?;
        let verbs = allowed
            .into_iter()
            .filter(|verb| registered.contains_key(*verb))
            .collect();
        Ok(Self {
            fields,
            verbs,
            targets,
        })
    }

    pub fn project<'source>(
        &self,
        source: &Source<'source>,
        source_identity: Option<&str>,
    ) -> Result<Projection<'source>, String> {
        let doc = parse_document(source.text);
        let frontmatter = doc.frontmatter.as_ref().ok_or("invalid FR frontmatter")?;
        let id = frontmatter
            .get("id")
            .and_then(Value::as_str)
            .ok_or("missing FR id")?;
        let parsed = extract_frontmatter(source.text);
        let body_at = source.text[..source.text.len() - parsed.body.len()]
            .lines()
            .count();
        let last_line = source.text.lines().count();
        let level_two = sections(&doc, Some(2));
        let all_lines: Vec<_> = source.text.split('\n').collect();
        let mut losses = Vec::new();
        let mut used_keys = BTreeSet::new();
        let mut used_headings = BTreeSet::new();
        let mut record = Map::new();
        for (key, field) in self.fields {
            let locator = &field["source"];
            match field["kind"].as_str() {
                Some("frontmatter") => {
                    let alias = locator["key"].as_str().unwrap();
                    used_keys.insert(alias);
                    if key != alias && frontmatter.contains_key(key) {
                        return Err(format!("frontmatter alias collision for {key} ({alias})"));
                    }
                    if key == "relationships" {
                        let relationships =
                            self.relationships(source, frontmatter.get(alias), &mut losses)?;
                        record.insert(key.clone(), Value::Array(relationships));
                    } else if let Some(value) = frontmatter.get(alias) {
                        record.insert(key.clone(), value.clone());
                    }
                }
                Some("section") => {
                    let heading = locator["heading"].as_str().unwrap();
                    if let Some(section) = unique_section(&level_two, heading)? {
                        used_headings.insert(heading);
                        record.insert(
                            key.clone(),
                            json!({
                                "text": section.content,
                                "startLine": body_at + section.start_line + 1,
                                "endLine": (body_at + section.end_line + 1).min(last_line),
                            }),
                        );
                    }
                }
                Some("typed-table") if key == "acceptanceCriteria" => {
                    let heading = locator["section"].as_str().unwrap();
                    let section = unique_section(&level_two, heading)?
                        .ok_or("missing acceptance criteria")?;
                    let line = body_at + section.start_line + 1;
                    let rows = criteria(id, &all_lines, line, body_at + section.end_line + 2)?;
                    record.insert(key.clone(), Value::Array(rows));
                    used_headings.insert(heading);
                    for detail in &section.children {
                        losses.push(Loss {
                            locus: detail.heading.clone(),
                            line: body_at + detail.start_line + 1,
                            reason: "criterion detail outside qualified row mapping",
                        });
                    }
                }
                Some("provenance") => {
                    let mut provenance =
                        json!({"path":source.path,"digest":sha256(source.text.as_bytes())});
                    if let Some(identity) = source_identity {
                        provenance["sourceIdentity"] = json!(identity);
                    }
                    record.insert(key.clone(), provenance);
                }
                _ => {}
            }
        }
        for key in frontmatter
            .keys()
            .filter(|key| !used_keys.contains(key.as_str()))
        {
            losses.push(Loss {
                locus: key.clone(),
                line: key_line(source.text, key),
                reason: "unmapped frontmatter",
            });
        }
        for section in level_two
            .iter()
            .filter(|section| !used_headings.contains(section.heading.as_str()))
        {
            let reason = match section.heading.as_str() {
                "Constraints" => "constraints outside qualified typed-table mapping",
                "Invariants" => "formal clauses outside qualified FR mapping",
                _ => "unmapped Markdown section",
            };
            losses.push(Loss {
                locus: section.heading.clone(),
                line: body_at + section.start_line + 1,
                reason,
            });
        }
        losses.sort_by_key(|loss| loss.line);
        Ok(Projection {
            source: source.text,
            record: Value::Object(record),
            losses,
        })
    }

    fn relationships(
        &self,
        source: &Source<'_>,
        input: Option<&Value>,
        losses: &mut Vec<Loss>,
    ) -> Result<Vec<Value>, String> {
        let Some(input) = input else {
            return Ok(Vec::new());
        };
        let relationships = input.as_array().ok_or("relationships must be an array")?;
        relationships
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                let label = format!("{} relationships[{index}]", source.path);
                let entry = entry
                    .as_object()
                    .ok_or_else(|| format!("{label}: expected mapping"))?;
                let target = entry
                    .get("target")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("{label}: missing target"))?;
                let verb = entry
                    .get("type")
                    .and_then(Value::as_str)
                    .filter(|verb| self.verbs.contains(verb))
                    .ok_or_else(|| format!("{label}: unknown or missing relationship verb"))?;
                if !self.targets.contains_key(target) {
                    return Err(format!("{label}: unresolved scoped relationship {target}"));
                }
                let mut projected = json!({"target":target,"type":verb});
                if let Some(cardinality) = entry.get("cardinality") {
                    projected["cardinality"] = cardinality.clone();
                }
                for key in entry
                    .keys()
                    .filter(|key| !matches!(key.as_str(), "target" | "type" | "cardinality"))
                {
                    losses.push(Loss {
                        locus: format!("relationships[{index}].{key}"),
                        line: key_line(source.text, "relationships"),
                        reason: "relationship annotation outside ISO record",
                    });
                }
                Ok(projected)
            })
            .collect()
    }
}

fn key_line(text: &str, key: &str) -> usize {
    text.lines()
        .position(|line| line.split_once(':').is_some_and(|(name, _)| name == key))
        .map_or(1, |index| index + 1)
}

fn unique_section<'a>(
    sections: &[&'a QuireSection],
    heading: &str,
) -> Result<Option<&'a QuireSection>, String> {
    let mut matches = sections
        .iter()
        .copied()
        .filter(|section| section.heading == heading);
    let first = matches.next();
    if matches.next().is_some() {
        return Err(format!("ambiguous section {heading}"));
    }
    Ok(first)
}

fn criteria(id: &str, lines: &[&str], start: usize, end: usize) -> Result<Vec<Value>, String> {
    let tables: Vec<Table> = blocks_in(lines, start + 1, end)
        .into_iter()
        .filter_map(|block| {
            if let Block::Table(table) = block {
                Some(table)
            } else {
                None
            }
        })
        .collect();
    let [table] = tables.as_slice() else {
        return Err(format!("line {start}: expected one acceptance table"));
    };
    if table.headers != ["ID", "Criteria", "Verification"] || table.rows.is_empty() {
        return Err(format!("line {}: malformed acceptance table", table.line));
    }
    let delimiter = lines.get(table.line).map(|line| split_row(line));
    if delimiter.as_ref().is_none_or(|cells| {
        cells.len() != table.headers.len()
            || cells.iter().any(|cell| {
                let unprefixed = cell.strip_prefix(':').unwrap_or(cell);
                let dashes = unprefixed.strip_suffix(':').unwrap_or(unprefixed);
                dashes.len() < 3 || !dashes.bytes().all(|byte| byte == b'-')
            })
    }) {
        return Err(format!(
            "line {}: malformed acceptance separator",
            table.line + 1
        ));
    }
    let prefix = format!("{id}-AC-");
    let mut ids = BTreeSet::new();
    table.rows.iter().map(|(line, row)| {
        let [criterion_id, criterion, method] = row.as_slice() else {
            return Err(format!("line {line}: malformed acceptance row"));
        };
        if !criterion_id.strip_prefix(&prefix).is_some_and(|suffix| {
            !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit())
        }) || !ids.insert(criterion_id) || criterion.is_empty() {
            return Err(format!("line {line}: invalid or repeated criterion {criterion_id}"));
        }
        let verification = verification(method).ok_or_else(|| format!("line {line}: malformed verification"))?;
        Ok(json!({"id":criterion_id,"criteria":criterion,"line":line,"verification":verification}))
    }).collect()
}

fn verification(cell: &str) -> Option<Value> {
    let (method, annotation) = if let Some((method, (annotation, _))) = cell
        .split_once('(')
        .and_then(|(method, tail)| Some((method, tail.rsplit_once(')')?)))
    {
        (method.trim(), Some(annotation))
    } else {
        (cell.trim(), None)
    };
    if method.is_empty() {
        return None;
    }
    let mut result = json!({"method":method,"testRefs":[]});
    if let Some(annotation) = annotation {
        let refs: Vec<&str> = annotation
            .match_indices("TC-")
            .filter_map(|(index, _)| {
                let suffix = &annotation[index + 3..];
                let count = suffix.bytes().take_while(u8::is_ascii_digit).count();
                (count != 0).then(|| &annotation[index..index + 3 + count])
            })
            .collect();
        result["testRefs"] = json!(refs);
        result["annotation"] = json!(annotation);
    }
    Some(result)
}
