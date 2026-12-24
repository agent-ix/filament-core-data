//! The passes over the JSON Schema bundle that run before a generator reads it.

use agent_ix_semantic_ir::json::Json;

/// The bundle as the Python producer reads it. A member written as an `allOf`
/// of its type's `$ref` and a branch of its own restrictions is read as its
/// type alone, except that the producer builds an empty model of its own when
/// the type is a union (a `float32` enumeration), so the member is given the
/// `$ref` alone; the checks of the Python target read the whole bundle.
pub(crate) fn without_member_unions(mut bundle: Json) -> Json {
    fn member(property: &mut Json) {
        let Json::Object(entries) = property else {
            return;
        };
        let reference = entries
            .iter()
            .find(|(key, _)| key == "allOf")
            .and_then(|(_, value)| match value.as_array()? {
                [reference, _] => reference.get("$ref").cloned(),
                _ => None,
            });
        if let Some(reference) = reference {
            entries.retain(|(key, _)| key != "allOf");
            entries.push(("$ref".to_owned(), reference));
        }
        for (key, value) in entries.iter_mut() {
            match (key.as_str(), value) {
                ("items", value) => member(value),
                ("anyOf", Json::Array(branches)) => branches.iter_mut().for_each(member),
                _ => {}
            }
        }
    }
    let Json::Object(members) = &mut bundle else {
        return bundle;
    };
    for (key, documents) in members.iter_mut() {
        let (true, Json::Object(documents)) = (key == "documents", documents) else {
            continue;
        };
        for (_, document) in documents.iter_mut() {
            let Json::Object(entries) = document else {
                continue;
            };
            for (key, properties) in entries.iter_mut() {
                let (true, Json::Object(properties)) = (key == "properties", properties) else {
                    continue;
                };
                properties
                    .iter_mut()
                    .for_each(|(_, property)| member(property));
            }
        }
    }
    bundle
}

/// The name of the document a `$ref` of the bundle names, when it is a sibling.
pub(crate) fn sibling(reference: &str) -> Option<&str> {
    reference
        .strip_prefix("./")?
        .strip_suffix(".json")
        .filter(|name| !name.contains('/'))
}

/// The first `$ref` of `schema` that names no document of the bundle. A
/// generator handed such a reference would try to fetch it.
pub(crate) fn outside_reference(schema: &Json, known: &dyn Fn(&str) -> bool) -> Option<String> {
    match schema {
        Json::Object(entries) => entries.iter().find_map(|(key, value)| {
            if key == "$ref" {
                let reference = value.as_str().unwrap_or_default();
                return (!sibling(reference).is_some_and(known)).then(|| reference.to_owned());
            }
            // Member names are data: a member may be called `$ref`.
            match (key.as_str(), value) {
                ("properties" | "$defs", Json::Object(members)) => members
                    .iter()
                    .find_map(|(_, member)| outside_reference(member, known)),
                ("default" | "const" | "enum", _) => None,
                _ => outside_reference(value, known),
            }
        }),
        Json::Array(items) => items.iter().find_map(|item| outside_reference(item, known)),
        _ => None,
    }
}
