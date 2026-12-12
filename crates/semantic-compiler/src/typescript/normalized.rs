use agent_ix_semantic_ir::json::{try_to_canonical_string, Json};
use ix_trace_rs::implements;

#[implements("FR-069-AC-27")]
pub(super) fn comparison_bytes(authored: &Json) -> Result<String, String> {
    try_to_canonical_string(&materialize(authored)).map_err(|error| error.to_string())
}

pub(super) fn materialize(authored: &Json) -> Json {
    let mut document = authored.clone();
    let Json::Object(document_members) = &mut document else {
        return document;
    };
    insert(
        document_members,
        "canonicalization",
        Json::Object(vec![(
            "algorithm".to_owned(),
            Json::Str("rfc8785-v1".to_owned()),
        )]),
    );
    let Some(Json::Array(types)) = member_mut(&mut document, "types") else {
        return document;
    };
    for declaration in types {
        if let Some(Json::Array(fields)) = member_mut(declaration, "fields") {
            for field in fields {
                materialize_nullable(field);
            }
        }
        if let Some(Json::Array(operations)) = member_mut(declaration, "operations") {
            for operation in operations {
                if let Some(Json::Array(params)) = member_mut(operation, "params") {
                    for param in params {
                        materialize_nullable(param);
                    }
                }
            }
        }
    }
    document
}

fn materialize_nullable(member: &mut Json) {
    let nullable = member.get("nullable").and_then(Json::as_bool) == Some(true);
    if let Json::Object(attributes) = member {
        insert(attributes, "nullable", Json::Bool(nullable));
    }
}

fn member_mut<'a>(node: &'a mut Json, name: &str) -> Option<&'a mut Json> {
    let Json::Object(attributes) = node else {
        return None;
    };
    attributes
        .iter_mut()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

fn insert(object: &mut Vec<(String, Json)>, name: &str, value: Json) {
    if let Some((_, current)) = object.iter_mut().find(|(key, _)| key == name) {
        *current = value;
    } else {
        object.push((name.to_owned(), value));
    }
}

#[cfg(test)]
mod tests {
    use agent_ix_semantic_ir::json::{parse, to_document_string};
    use ix_trace_rs::trace;

    use super::comparison_bytes;

    #[test]
    #[trace("FR-069-AC-21", "FR-069-AC-27")]
    fn comparison_form_is_independent_and_preserves_array_order() {
        let input = parse(r#"{"types":[{"fields":[{"name":"z","nullable":"true"},{"name":"a","nullable":true}],"operations":[{"params":[{"name":"p"}]}]}],"canonicalization":{"algorithm":"old"},"someNumber":-0}"#).unwrap();
        let before = to_document_string(&input);
        let bytes = comparison_bytes(&input).unwrap();
        assert_eq!(
            bytes,
            r#"{"canonicalization":{"algorithm":"rfc8785-v1"},"someNumber":0,"types":[{"fields":[{"name":"z","nullable":false},{"name":"a","nullable":true}],"operations":[{"params":[{"name":"p","nullable":false}]}]}]}"#
        );
        assert_eq!(to_document_string(&input), before);
        assert_eq!(comparison_bytes(&parse(&bytes).unwrap()).unwrap(), bytes);
    }
}
