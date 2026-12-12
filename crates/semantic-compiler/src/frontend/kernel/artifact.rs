use serde::{
    ser::{SerializeMap, SerializeSeq},
    Serialize, Serializer,
};
use serde_json::Value;

// The published kernel artifact predates canonical transport. Keep its
// existing field order and tab indentation for the kernel staleness check.
fn field_order(member: &str, object: &serde_json::Map<String, Value>) -> &'static [&'static str] {
    match member {
        "" => &[
            "contractVersion",
            "canonicalization",
            "source",
            "package",
            "occurrences",
            "extensions",
            "constructs",
            "types",
        ],
        "source" if object.contains_key("sourceIdentity") => {
            &["sourceIdentity", "path", "startLine", "startColumn"]
        }
        "source" => &["identity", "version", "dialect"],
        "package" => &["identity", "version", "mappingVersions", "profileVersions"],
        "types" => &[
            "identity",
            "displayName",
            "kind",
            "roles",
            "origin",
            "constraints",
            "extensions",
            "unknownPolicy",
            "fields",
            "variants",
            "scalar",
        ],
        "fields" => &[
            "identity",
            "name",
            "typeRef",
            "presence",
            "nullable",
            "defaultKind",
            "origin",
            "multiplicity",
        ],
        "multiplicity" => &["lower", "upper", "ordered", "unique"],
        "variants" => &["identity", "name", "payloadType", "origin"],
        "constraints" => &[
            "identity",
            "appliesTo",
            "keyword",
            "operands",
            "diagnosticCode",
            "origin",
        ],
        "operands" => &["regex", "dialect", "value"],
        "extensions" => &["identity", "version", "required", "payload"],
        _ => &[],
    }
}

struct ArtifactValue<'a> {
    member: &'a str,
    value: &'a Value,
}

impl Serialize for ArtifactValue<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.value {
            Value::Object(object) => {
                let mut map = serializer.serialize_map(Some(object.len()))?;
                let ordered = field_order(self.member, object);
                let known = ordered
                    .iter()
                    .filter_map(|key| object.get(*key).map(|value| (*key, value)));
                let rest = object
                    .iter()
                    .filter(|(key, _)| !ordered.contains(&key.as_str()))
                    .map(|(key, value)| (key.as_str(), value));
                for (member, value) in known.chain(rest) {
                    map.serialize_entry(member, &ArtifactValue { member, value })?;
                }
                map.end()
            }
            Value::Array(items) => {
                let mut sequence = serializer.serialize_seq(Some(items.len()))?;
                for value in items {
                    sequence.serialize_element(&ArtifactValue {
                        member: self.member,
                        value,
                    })?;
                }
                sequence.end()
            }
            value => value.serialize(serializer),
        }
    }
}

/// Write the lowered kernel IR using its committed file layout.
pub fn artifact_json(document: &Value) -> Result<String, serde_json::Error> {
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, formatter);
    ArtifactValue {
        member: "",
        value: document,
    }
    .serialize(&mut serializer)?;
    bytes.push(b'\n');
    Ok(String::from_utf8(bytes).expect("JSON serialization emits UTF-8"))
}
