//! The complete set of declarations, their samples and their public types.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use ix_trace_rs::implements;
use serde_json::Value;

use super::case::{Case, Restored};
use super::source::{sample, Declared};
use super::{refuse, Check, Language, Refusal, Result, Sample};
use crate::frontend::module::Declarations;

type Samples = BTreeMap<String, BTreeMap<String, Sample>>;

const TARGETS: [&str; 4] = [
    "rust",
    "typescript",
    "python-pydantic-v2",
    "python-dataclass",
];

/// Require one sample and one uniquely named, typed record for each
/// declaration in one target.
#[implements("FR-155-AC-7", "FR-191-AC-1")]
fn coverage(
    declarations: &Declarations,
    samples: &Samples,
    target: &str,
) -> std::result::Result<(), String> {
    let module = declarations.ir["package"]["identity"]
        .as_str()
        .unwrap_or_default();
    let types = declarations.ir["types"].as_array();
    let mut exports = BTreeSet::new();
    for (registry, bindings) in &declarations.bindings {
        for (entry, name) in bindings {
            let refused =
                |reason: &str| Err(format!("{module} {registry} {entry} {target} {reason}"));
            if samples
                .get(registry)
                .is_none_or(|entries| !entries.contains_key(entry))
            {
                return refused("has no sample");
            }
            let typed = types.into_iter().flatten().filter(|declared| {
                declared["displayName"] == *name
                    && declared["kind"] == "record"
                    && declared["fields"]
                        .as_array()
                        .is_some_and(|fields| !fields.is_empty())
            });
            if typed.count() != 1 {
                return refused("has no single typed record");
            }
            let export = if target == "rust" {
                declarations.rust_names.get(name)
            } else {
                Some(name)
            };
            if export.is_none_or(|export| export.trim().is_empty() || !exports.insert(export)) {
                return refused("has no unique public name");
            }
        }
    }
    for (registry, entries) in samples {
        for entry in entries.keys() {
            if declarations
                .bindings
                .get(registry)
                .is_none_or(|bindings| !bindings.contains_key(entry))
            {
                return Err(format!(
                    "{module} {registry} {entry} {target} has a sample and no declaration"
                ));
            }
        }
    }
    Ok(())
}

/// Collect the records that every installed type is tested with.
#[implements("FR-191-AC-1", "FR-191-AC-4")]
pub(super) fn cases(module: &Declared, repository: &Path, samples: &Samples) -> Result<Vec<Case>> {
    for target in TARGETS {
        coverage(&module.declarations, samples, target)
            .map_err(|detail| Refusal::new(Check::Inventory, detail))?;
    }
    let mut cases = Vec::new();
    for (registry, bindings) in &module.declarations.bindings {
        for (entry, name) in bindings {
            let supplied = &samples[registry][entry];
            let subject = format!("{registry} {entry}");
            let record = sample(repository, &supplied.record)?;
            let (schema, validator) = module.schema(registry, entry)?;
            validator
                .validate(&record)
                .map_err(refuse(Check::Sample, &subject))?;
            let mut refused = Vec::new();
            for reference in &supplied.refused {
                let record = sample(repository, reference)?;
                if validator.is_valid(&record) {
                    return Err(Refusal::new(
                        Check::Sample,
                        format!("{subject}: the schema accepts the refused record {reference}"),
                    ));
                }
                refused.push(record);
            }
            if let Some(required) = schema["required"][0].as_str() {
                let mut incomplete = record.clone();
                if let Some(members) = incomplete.as_object_mut() {
                    members.remove(required);
                }
                refused.push(incomplete);
            }
            let mut case = Case {
                name: name.clone(),
                rust: module.declarations.rust_names[name].clone(),
                accepted: Vec::new(),
                refused,
                restored: Vec::new(),
            };
            vary(&record, |changed, object, member| {
                if validator.is_valid(&changed) {
                    case.restored.push(Restored {
                        record: case.accepted.len() + 1,
                        object: object.to_owned(),
                        member: member.to_owned(),
                    });
                    case.accepted.push(changed);
                }
            });
            case.accepted.insert(0, record);
            cases.push(case);
        }
    }
    Ok(cases)
}

/// Visit every copy of a record in which one member is absent or null.
#[implements("FR-191-AC-4")]
fn vary(record: &Value, mut visit: impl FnMut(Value, &str, &str)) {
    let mut pending = vec![(String::new(), record)];
    while let Some((pointer, value)) = pending.pop() {
        match value {
            Value::Object(members) => {
                for (name, member) in members {
                    let mut absent = record.clone();
                    if let Some(Value::Object(members)) = absent.pointer_mut(&pointer) {
                        members.remove(name);
                    }
                    visit(absent, &pointer, name);
                    if !member.is_null() {
                        let mut null = record.clone();
                        if let Some(Value::Object(members)) = null.pointer_mut(&pointer) {
                            members.insert(name.clone(), Value::Null);
                        }
                        visit(null, &pointer, name);
                    }
                    let step = name.replace('~', "~0").replace('/', "~1");
                    pending.push((format!("{pointer}/{step}"), member));
                }
            }
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    pending.push((format!("{pointer}/{index}"), item));
                }
            }
            _ => {}
        }
    }
}

/// Require the public type of every declaration in one unpacked package.
/// `root` holds the package's own files and `import` is the Python package.
#[implements("FR-191-AC-6")]
pub(super) fn exports(language: Language, root: &Path, import: &str, cases: &[Case]) -> Result<()> {
    let surface = |file: &str| {
        let path = root.join(file);
        fs::read_to_string(&path).map_err(refuse(Check::Inventory, path.display()))
    };
    let absent = |name: &str| {
        Err(Refusal::new(
            Check::Inventory,
            format!("the {language} package has no public type {name}"),
        ))
    };
    match language {
        Language::Rust => {
            let library = surface("src/lib.rs")?;
            for case in cases {
                let export = format!("::{};", case.rust);
                if !library
                    .lines()
                    .any(|line| line.starts_with("pub use ") && line.ends_with(&export))
                {
                    return absent(&case.rust);
                }
            }
        }
        Language::TypeScript => {
            let index = surface("index.d.ts")?;
            let names: BTreeSet<&str> = index
                .split(|character: char| {
                    !character.is_ascii_alphanumeric() && !matches!(character, '_' | '$')
                })
                .collect();
            for case in cases {
                let validator = format!("validate{}", case.name);
                if !names.contains(case.name.as_str()) || !names.contains(validator.as_str()) {
                    return absent(&case.name);
                }
            }
        }
        Language::Python => {
            for profile in ["pydantic", "dataclass"] {
                for case in cases {
                    let file = format!("{import}/{profile}/{}.py", case.name);
                    if !root.join(&file).is_file() {
                        return absent(&format!("{profile}.{}", case.name));
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ix_trace_rs::trace;
    use serde_json::json;

    fn item(ir: Value, names: [(&str, &str); 1]) -> Declarations {
        let owned = |(left, right): (&str, &str)| (left.to_owned(), right.to_owned());
        Declarations {
            ir,
            bindings: BTreeMap::from([(
                "object_types".to_owned(),
                BTreeMap::from([owned(("item", "Item"))]),
            )]),
            rust_names: names.into_iter().map(owned).collect(),
            providers: BTreeMap::new(),
        }
    }

    fn samples(entries: &[&str]) -> Samples {
        let sample = Sample {
            record: "item.json".into(),
            refused: Vec::new(),
        };
        BTreeMap::from([(
            "object_types".to_owned(),
            entries
                .iter()
                .map(|entry| ((*entry).to_owned(), sample.clone()))
                .collect(),
        )])
    }

    #[trace("TC-1964", "FR-155-AC-7")]
    #[test]
    fn incomplete_coverage_names_the_affected_declaration_and_target() {
        let record = json!({"kind":"record","displayName":"Item","fields":[{"name":"x"}]});
        let ir = |types: Value| json!({"package":{"identity":"a/sample"},"types":types});
        let named = [("Item", "Item")];
        let complete = item(ir(json!([record])), named);
        for target in TARGETS {
            let label = format!("a/sample object_types item {target}");
            coverage(&complete, &samples(&["item"]), target).unwrap();
            let refused = |declarations: &Declarations, samples: &Samples| {
                coverage(declarations, samples, target).unwrap_err()
            };
            assert_eq!(
                refused(&complete, &samples(&[])),
                format!("{label} has no sample")
            );
            let untyped = json!({"kind":"any","displayName":"Item"});
            for types in [json!([]), json!([untyped]), json!([record, record])] {
                assert_eq!(
                    refused(&item(ir(types), named), &samples(&["item"])),
                    format!("{label} has no single typed record")
                );
            }
            let mut unmapped = item(ir(json!([record])), named);
            unmapped.bindings.clear();
            assert_eq!(
                refused(&unmapped, &samples(&["item"])),
                format!("{label} has a sample and no declaration")
            );
            let mut repeated = item(ir(json!([record])), named);
            let bindings = repeated.bindings.get_mut("object_types").unwrap();
            bindings.insert("twin".into(), "Item".into());
            assert_eq!(
                refused(&repeated, &samples(&["item", "twin"])),
                format!("a/sample object_types twin {target} has no unique public name")
            );
        }
        // Rust derives its own public names, so it can repeat or lack one
        // that the other targets have.
        let other = json!({"kind":"record","displayName":"Other","fields":[{"name":"x"}]});
        let mut collision = item(ir(json!([record, other])), named);
        let bindings = collision.bindings.get_mut("object_types").unwrap();
        bindings.insert("twin".into(), "Other".into());
        collision.rust_names.insert("Other".into(), "Item".into());
        coverage(&collision, &samples(&["item", "twin"]), "typescript").unwrap();
        assert_eq!(
            coverage(&collision, &samples(&["item", "twin"]), "rust").unwrap_err(),
            "a/sample object_types twin rust has no unique public name"
        );
        for names in [[("Other", "Item")], [("Item", " ")]] {
            assert_eq!(
                coverage(
                    &item(ir(json!([record])), names),
                    &samples(&["item"]),
                    "rust"
                )
                .unwrap_err(),
                "a/sample object_types item rust has no unique public name"
            );
        }
    }

    #[trace("TC-2614", "FR-191-AC-4")]
    #[test]
    fn records_vary_by_one_absent_or_null_member_at_every_depth() {
        let record = json!({"a":null,"b":[{"c/d":1}]});
        let mut seen = Vec::new();
        vary(&record, |changed, object, member| {
            seen.push((changed, object.to_owned(), member.to_owned()));
        });
        let expected = [
            (json!({"b":[{"c/d":1}]}), "", "a"),
            (json!({"a":null}), "", "b"),
            (json!({"a":null,"b":null}), "", "b"),
            (json!({"a":null,"b":[{}]}), "/b/0", "c/d"),
            (json!({"a":null,"b":[{"c/d":null}]}), "/b/0", "c/d"),
        ];
        assert_eq!(seen.len(), expected.len());
        for (changed, object, member) in expected {
            assert!(
                seen.contains(&(changed.clone(), object.into(), member.into())),
                "{changed}"
            );
        }
    }
}
