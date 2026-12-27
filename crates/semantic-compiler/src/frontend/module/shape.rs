//! Reachable schema documents become helper types. Only registry entries
//! become bindings. Always resolve before naming so versions cannot alias.
use super::{json, BTreeMap, BTreeSet, Value};
use ix_trace_rs::implements;
use std::borrow::Cow;

#[implements("FR-155-AC-3", "FR-155-AC-9")]
fn annotation(key: &str) -> bool {
    matches!(
        key,
        "$schema" | "$id" | "$comment" | "description" | "title" | "examples"
    ) || key.starts_with("x-")
}

const RECORD_VALIDATION_EXTENSION: &str =
    "ix://agent-ix/semantic-core/extension/json-schema-record-validation";

fn record_presence_choice(schema: &Value) -> bool {
    if schema["type"] != "object" || !schema["properties"].is_object() {
        return false;
    }
    let branches = schema
        .get("anyOf")
        .or_else(|| schema.get("oneOf"))
        .and_then(Value::as_array);
    if let Some(branches) = branches {
        return branches.len() >= 2
            && branches.iter().all(|branch| {
                branch.as_object().is_some_and(|branch| {
                    branch
                        .get("required")
                        .and_then(Value::as_array)
                        .is_some_and(|required| {
                            !required.is_empty() && required.iter().all(Value::is_string)
                        })
                        && branch.keys().all(|key| key == "required" || key == "not")
                })
            });
    }
    schema["not"]["required"]
        .as_array()
        .is_some_and(|required| !required.is_empty() && required.iter().all(Value::is_string))
}

// Normalize only complete property shapes. In particular, a nullable
// array element cannot be represented by the collection's nullable flag.
#[implements("FR-155-AC-9", "FR-155-AC-14")]
fn property_shape(schema: &Value) -> Result<(Cow<'_, Value>, bool), &'static str> {
    if schema["$ref"].is_string()
        && schema.as_object().is_some_and(|object| {
            object.keys().all(|key| {
                key == "$ref"
                    || annotation(key)
                    || matches!(key.as_str(), "pattern" | "minLength" | "maxLength")
            })
        })
    {
        return Ok((Cow::Borrowed(schema), false));
    }
    let Some(alternatives) = schema.get("anyOf") else {
        return Ok((Cow::Borrowed(schema), false));
    };
    let unsupported = "unsupported anyOf schema";
    let branches = alternatives.as_array().ok_or(unsupported)?;
    if branches.is_empty()
        || schema
            .as_object()
            .ok_or(unsupported)?
            .keys()
            .any(|key| key != "anyOf" && !annotation(key))
    {
        return Err(unsupported);
    }
    if let [a, b] = branches.as_slice() {
        for (reference, null) in [(a, b), (b, a)] {
            if reference["$ref"].is_string()
                && reference.as_object().is_some_and(|o| o.len() == 1)
                && null == &json!({"type":"null"})
            {
                return Ok((Cow::Borrowed(reference), true));
            }
        }
    }
    if branches.iter().all(|branch| {
        branch.as_object().is_some_and(|object| {
            object.len() == 1 && object.get("$ref").and_then(Value::as_str).is_some()
        })
    }) {
        let mut references = BTreeSet::new();
        if branches
            .iter()
            .all(|branch| references.insert(branch["$ref"].as_str().expect("checked reference")))
        {
            return Ok((Cow::Borrowed(schema), false));
        }
    }
    if branches.iter().all(|branch| {
        branch.as_object().is_some_and(|object| {
            object.len() == 1 && object.get("$ref").and_then(Value::as_str).is_some()
                || object.get("type").and_then(Value::as_str) == Some("array")
                    && object
                        .get("items")
                        .and_then(Value::as_object)
                        .is_some_and(|items| {
                            items.len() == 1 && items.get("$ref").and_then(Value::as_str).is_some()
                        })
                    && object.keys().all(|key| {
                        matches!(key.as_str(), "type" | "items" | "minItems" | "uniqueItems")
                            || annotation(key)
                    })
        })
    }) {
        return Ok((Cow::Borrowed(schema), false));
    }
    let mut seen = BTreeSet::new();
    let mut values = Vec::new();
    for branch in branches {
        let label = branch["const"].as_str().ok_or(unsupported)?;
        if branch["type"] != "string"
            || branch.as_object().ok_or(unsupported)?.len() != 2
            || !seen.insert(label)
        {
            return Err(unsupported);
        }
        values.push(label);
    }
    Ok((Cow::Owned(json!({"enum":values})), false))
}

pub(super) struct Graph<'a> {
    source: &'a str,
    schemas: BTreeMap<&'a str, &'a Value>,
    names: BTreeMap<String, String>,
    types: BTreeMap<String, Value>,
    depth: usize,
}

impl<'a> Graph<'a> {
    #[implements("FR-155-AC-3")]
    pub(super) fn new(
        source: &'a str,
        documents: &'a BTreeMap<String, Value>,
        imports: &'a [Value],
    ) -> Result<Self, String> {
        let mut schemas = BTreeMap::new();
        let mut locations = BTreeMap::new();
        let local = documents.iter().map(|(path, doc)| (path.clone(), doc));
        let imported = imports
            .iter()
            .enumerate()
            .map(|(index, doc)| (format!("imports/{index}"), doc));
        for (path, document) in local.chain(imported) {
            if let Some(id) = document["$id"].as_str() {
                if let Some(previous) = locations.insert(id, path.clone()) {
                    return Err(format!("{path}/$id: duplicate schema identifier {id}, first defined at {previous}/$id"));
                }
                schemas.insert(id, document);
            }
        }
        Ok(Self {
            source,
            schemas,
            names: BTreeMap::new(),
            types: BTreeMap::new(),
            depth: 0,
        })
    }

    #[implements("FR-155-AC-2")]
    pub(super) fn finish(self) -> (Vec<Value>, BTreeMap<String, String>) {
        (
            self.types.into_values().collect(),
            self.names
                .into_iter()
                .map(|(url, name)| (name, url))
                .collect(),
        )
    }

    // Also resolve references that only participate in validation (for
    // example Entity's contains constraint). Never ask a URL retriever.
    #[implements("FR-155-AC-3", "FR-155-AC-9")]
    pub(super) fn check_links(&self, doc: &Value) -> Result<(), String> {
        let mut pending = vec![doc];
        let mut visited = BTreeSet::new();
        while let Some(node) = pending.pop() {
            match node {
                Value::Array(values) => pending.extend(values),
                Value::Object(object) => {
                    if let Some(reference) = object.get("$ref") {
                        let url = reference.as_str().ok_or("invalid schema reference")?;
                        if visited.insert(url) {
                            pending.push(
                                *self
                                    .schemas
                                    .get(url)
                                    .ok_or_else(|| format!("unresolved schema {url}"))?,
                            );
                        }
                    }
                    for (key, value) in object {
                        // A schema map's keys are user names. Even "title"
                        // or "x-custom" can name a schema in these maps.
                        match (key.as_str(), value) {
                            (
                                "properties" | "patternProperties" | "$defs" | "definitions"
                                | "dependentSchemas" | "dependencies",
                                Value::Object(map),
                            ) => {
                                pending.extend(map.values());
                            }
                            ("const" | "enum" | "default", _) => {}
                            _ if annotation(key) => {}
                            _ => pending.push(value),
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    #[implements("FR-155-AC-3")]
    fn origin(&self, path: &str) -> Value {
        json!({"source":{"sourceIdentity":self.source,"path":path,"startLine":1,"startColumn":1}})
    }

    #[implements("FR-155-AC-2")]
    fn identity(&self, name: &str) -> String {
        format!("{}/{name}", self.source)
    }

    #[implements("FR-155-AC-2", "FR-155-AC-3")]
    fn insert(
        &mut self,
        name: &str,
        path: &str,
        kind: &str,
        key: &str,
        payload: Value,
        constraints: Vec<Value>,
    ) -> Result<String, String> {
        let id = self.identity(name);
        let definition = json!({"identity":id,"displayName":name,"kind":kind,"roles":[],
            "origin":self.origin(path),"constraints":constraints,"extensions":[],"unknownPolicy":"reject",(key):payload});
        if self.types.insert(name.to_owned(), definition).is_some() {
            return Err(format!("{path}: ambiguous type {name}"));
        }
        Ok(id)
    }

    // A reference or adjacent union is a complete shape. Annotations
    // may accompany it, but a second shape would silently narrow the type.
    #[implements("FR-155-AC-3", "FR-155-AC-9", "FR-155-AC-14", "FR-155-AC-15")]
    fn check_shape(schema: &Value) -> Result<(), String> {
        let object = schema.as_object().ok_or("expected schema object")?;
        let record_choice = record_presence_choice(schema);
        for keyword in ["$ref", "oneOf", "enum", "const"] {
            if !object.contains_key(keyword) {
                continue;
            }
            for key in object.keys() {
                if key == keyword || annotation(key) {
                    continue;
                }
                if keyword == "oneOf" && record_choice {
                    continue;
                }
                if keyword == "$ref"
                    && matches!(key.as_str(), "pattern" | "minLength" | "maxLength")
                {
                    continue;
                }
                if matches!(keyword, "enum" | "const")
                    && key == "type"
                    && (schema["type"] == "string"
                        || (keyword == "const"
                            && schema["type"] == "boolean"
                            && schema["const"].is_boolean()))
                {
                    continue;
                }
                return Err(format!("ambiguous schema: {keyword} with {key}"));
            }
            if keyword == "oneOf" && !schema[keyword].is_array() {
                return Err("expected oneOf array".into());
            }
        }
        if object.contains_key("anyOf") && !record_choice {
            let branches = object["anyOf"]
                .as_array()
                .ok_or_else(|| "unsupported anyOf schema".to_owned())?;
            if branches.len() < 2
                || object.keys().any(|key| key != "anyOf" && !annotation(key))
                || !branches.iter().all(|branch| {
                    branch.as_object().is_some_and(|branch| {
                        branch.len() == 1 && branch.get("$ref").and_then(Value::as_str).is_some()
                            || branch.get("type").and_then(Value::as_str) == Some("array")
                                && branch.get("items").and_then(Value::as_object).is_some_and(
                                    |items| {
                                        items.len() == 1
                                            && items.get("$ref").and_then(Value::as_str).is_some()
                                    },
                                )
                                && branch.keys().all(|key| {
                                    matches!(
                                        key.as_str(),
                                        "type" | "items" | "minItems" | "uniqueItems"
                                    ) || annotation(key)
                                })
                    })
                })
            {
                return Err("unsupported anyOf schema".into());
            }
            let mut references = BTreeSet::new();
            if !branches
                .iter()
                .all(|branch| references.insert(branch.to_string()))
            {
                return Err("anyOf schema has duplicate references".into());
            }
        }
        Ok(())
    }

    #[implements("FR-155-AC-2", "FR-155-AC-3", "FR-155-AC-9", "FR-155-AC-15")]
    pub(super) fn record(&mut self, name: &str, path: &str, doc: &Value) -> Result<String, String> {
        Self::check_shape(doc).map_err(|error| format!("{path}: {error}"))?;
        if doc["type"] != "object" {
            return Err(format!("{path}: expected a record"));
        }
        let properties = doc["properties"]
            .as_object()
            .filter(|p| !p.is_empty())
            .ok_or_else(|| format!("{path}: empty or missing properties"))?;
        let mut required = BTreeSet::new();
        if let Some(list) = doc.get("required") {
            for key in list.as_array().ok_or("invalid required array")? {
                let key = key.as_str().ok_or("non-string required key")?;
                if !properties.contains_key(key) || !required.insert(key) {
                    return Err(format!("{path}: invalid required key {key}"));
                }
            }
        }
        let mut fields = Vec::new();
        for (key, schema) in properties {
            let (shape, nullable_ref) =
                property_shape(schema).map_err(|e| format!("{path}/properties/{key}: {e}"))?;
            let schema = shape.as_ref();
            let site = super::public_name(name, key)?;
            let is_required = required.contains(key.as_str());
            let array = schema["type"] == "array";
            let mut bounds = json!({"ordered":array,"unique":false});
            let item = if array {
                Self::check_shape(schema)
                    .map_err(|error| format!("{path}/properties/{key}: {error}"))?;
                bounds["lower"] = schema.get("minItems").cloned().unwrap_or(json!(0));
                schema
                    .get("items")
                    .ok_or_else(|| format!("{path}/properties/{key}: no item type"))?
            } else {
                bounds["lower"] = json!(u8::from(is_required));
                bounds["upper"] = json!(1);
                schema
            };
            let nullable =
                nullable_ref || (!array && item.as_object().is_some_and(|v| v.is_empty()));
            let (reference, constraints) = if item["$ref"].is_string() {
                let mut reference = item.clone();
                let mut constraints = Vec::new();
                for keyword in ["pattern", "minLength", "maxLength"] {
                    if let Some(value) = item.get(keyword) {
                        let field_id = format!("{}/{key}", self.identity(name));
                        let operands = if keyword == "pattern" {
                            json!({"regex":value,"dialect":"ecma-262"})
                        } else {
                            json!({"value":value})
                        };
                        constraints.push(json!({"identity":format!("{field_id}/constraint/{keyword}"),
                            "keyword":keyword,"appliesTo":field_id,"operands":operands,
                            "diagnosticCode":format!("agent-ix.compiler.{}", keyword.to_ascii_uppercase()),
                            "origin":self.origin(path)}));
                        reference
                            .as_object_mut()
                            .expect("schema object")
                            .remove(keyword);
                    }
                }
                (reference, constraints)
            } else {
                (item.clone(), Vec::new())
            };
            let target = self
                .reference(&site, path, &reference)
                .map_err(|e| format!("{path}/properties/{key}: {e}"))?;
            fields.push(
                json!({"identity":format!("{}/{key}",self.identity(name)), "name":key,
                "typeRef":target,"presence":if is_required {"required"} else {"optional"},
                "nullable":nullable,"defaultKind":"none","constraints":constraints,
                "origin":self.origin(path),"multiplicity":bounds}),
            );
        }
        let id = self.insert(
            name,
            path,
            "record",
            "fields",
            Value::Array(fields),
            Vec::new(),
        )?;
        if record_presence_choice(doc) {
            let mut validation = json!({});
            for key in ["anyOf", "oneOf", "not"] {
                if let Some(value) = doc.get(key) {
                    validation[key] = value.clone();
                }
            }
            self.types.get_mut(name).expect("inserted record type")["extensions"] = json!([{
                "identity":RECORD_VALIDATION_EXTENSION,
                "version":"1.0.0",
                "required":true,
                "payload":{"schema":validation}
            }]);
        }
        Ok(id)
    }

    #[implements("FR-155-AC-2", "FR-155-AC-3")]
    fn reference(&mut self, site: &str, path: &str, schema: &Value) -> Result<String, String> {
        Self::check_shape(schema)?;
        if let Some(url) = schema["$ref"].as_str() {
            if let Some(name) = self.names.get(url) {
                return Ok(self.identity(name));
            }
            let doc = *self
                .schemas
                .get(url)
                .ok_or_else(|| format!("unresolved schema {url}"))?;
            Self::check_shape(doc).map_err(|error| format!("{url}: {error}"))?;
            let (directory, file) = url
                .rsplit_once('/')
                .ok_or("schema identifier has no directory")?;
            let suffix = file.strip_suffix(".json").ok_or("invalid schema file")?;
            let label = if let Some(version) =
                directory.strip_prefix("https://schemas.agent-ix.org/semantic-core/")
            {
                format!("Core{}", version.replace('.', "V"))
            } else {
                "Schema".to_owned()
            };
            let name = super::public_name(&label, suffix)?;
            self.names.insert(url.to_owned(), name.clone());
            if self.names.len() > 4096 {
                return Err("module schema graph exceeds 4096 documents".into());
            }
            if self.depth >= 64 {
                return Err(format!("{url}: schema nesting limit exceeded"));
            }
            self.depth += 1;
            let result = self.definition(&name, &format!("schemas/{file}"), doc);
            self.depth -= 1;
            return result;
        }
        // Only bare primitives can skip declaration lowering. In
        // particular a bounded number must carry the same constraints
        // whether inline or pulled from a provider.
        if schema.as_object().is_some_and(|object| object.len() == 1) {
            match schema["type"].as_str() {
                Some("string") => return Ok("ix://filament/native/String".into()),
                Some("boolean") => return Ok("ix://filament/native/Boolean".into()),
                Some("number") => return Ok("ix://filament/native/Float64".into()),
                _ => {}
            }
        }
        self.definition(site, path, schema)
    }

    #[implements("FR-155-AC-2", "FR-155-AC-3", "FR-155-AC-15")]
    fn definition(&mut self, name: &str, path: &str, schema: &Value) -> Result<String, String> {
        let id = self.identity(name);
        if record_presence_choice(schema) {
            return self.record(name, path, schema);
        }
        if let Some(branches) = schema["anyOf"].as_array() {
            let mut variants = Vec::new();
            let mut names = BTreeSet::new();
            for branch in branches {
                let label = if let Some(url) = branch["$ref"].as_str() {
                    let suffix = url
                        .rsplit('/')
                        .next()
                        .and_then(|file| file.strip_suffix(".json"))
                        .ok_or("invalid union reference")?;
                    super::public_name(name, suffix)?
                } else if branch["type"] == "array" {
                    let url = branch
                        .pointer("/items/$ref")
                        .and_then(Value::as_str)
                        .ok_or("expected array item reference")?;
                    let suffix = url
                        .rsplit('/')
                        .next()
                        .and_then(|file| file.strip_suffix(".json"))
                        .ok_or("invalid array item reference")?;
                    super::public_name(name, &format!("{suffix}List"))?
                } else {
                    return Err(format!("{path}: expected reference or array union branch"));
                };
                if !names.insert(label.clone()) {
                    return Err(format!("{path}: duplicate union member {label}"));
                }
                let payload = self.reference(&label, path, branch)?;
                variants.push(json!({"identity":format!("{id}/variant/{label}"),
                    "name":label,"payloadType":payload,"origin":self.origin(path)}));
            }
            let id = self.insert(name, path, "union", "variants", json!(variants), Vec::new())?;
            self.types
                .get_mut(name)
                .expect("inserted union type")
                .as_object_mut()
                .expect("type definition is an object")
                .insert("representation".into(), json!("untagged"));
            self.types
                .get_mut(name)
                .expect("inserted union type")
                .as_object_mut()
                .expect("type definition is an object")
                .insert(
                    "extensions".into(),
                    json!([{
                        "identity":"ix://agent-ix/semantic-core/extension/untagged-union-wire-form",
                        "version":"1.0.0","required":false,"payload":{"wireForm":"untagged"}
                    }]),
                );
            return Ok(id);
        }
        if let Some(branches) = schema["oneOf"].as_array() {
            if branches.len() < 2 {
                return Err("adjacent union requires two or more branches".into());
            }
            let mut tags = BTreeSet::new();
            let mut variants = Vec::new();
            for branch in branches {
                let parsed = agent_ix_semantic_ir::json::parse(&branch.to_string())
                    .map_err(|_| "invalid branch")?;
                let (tag, _) = super::super::kernel::adjacent_branch(&parsed)
                    .ok_or("expected closed adjacent union")?;
                if !tags.insert(tag.to_owned()) {
                    return Err(format!("duplicated union variant {tag}"));
                }
                let mut variant = json!({"identity":format!("{id}/variant/{tag}"),"name":tag,"origin":self.origin(path)});
                if let Some(value) = branch.pointer("/properties/value") {
                    variant["payloadType"] =
                        json!(self.reference(&super::public_name(name, tag)?, path, value)?);
                }
                variants.push(variant);
            }
            return self.insert(name, path, "union", "variants", json!(variants), Vec::new());
        }
        if let Some(value) = schema.get("const").filter(|value| value.is_boolean()) {
            if schema["type"] != "boolean" {
                return Err(format!("{path}: boolean const requires boolean type"));
            }
            let constraint = json!({"identity":format!("{id}/constraint/enumValues"),
                "keyword":"enumValues","appliesTo":id,"operands":{"values":[value]},
                "diagnosticCode":"agent-ix.compiler.ENUM_VALUES","origin":self.origin(path)});
            return self.insert(
                name,
                path,
                "scalar",
                "scalar",
                json!("boolean"),
                vec![constraint],
            );
        }
        if schema.get("enum").is_some() || schema["const"].is_string() {
            let values = schema
                .get("enum")
                .cloned()
                .unwrap_or_else(|| json!([schema["const"]]));
            if !values
                .as_array()
                .is_some_and(|a| !a.is_empty() && a.iter().all(Value::is_string))
            {
                return Err(format!("{path}: expected a nonempty string enum"));
            }
            // Wire labels include comparison operators and emoji. They are
            // literal values, not source-language identifiers.
            let constraint = json!({"identity":format!("{id}/constraint/enumValues"),
                "keyword":"enumValues","appliesTo":id,"operands":{"values":values},
                "diagnosticCode":"agent-ix.compiler.ENUM_VALUES","origin":self.origin(path)});
            return self.insert(
                name,
                path,
                "scalar",
                "scalar",
                json!("string"),
                vec![constraint],
            );
        }
        if schema["type"] == "array" {
            let minimum = schema.get("minItems").and_then(Value::as_u64).unwrap_or(0);
            if minimum > 1 {
                return Err(format!("{path}: array minItems above one is unsupported"));
            }
            let target = self.reference(
                &super::public_name(name, "Item")?,
                path,
                schema
                    .get("items")
                    .ok_or_else(|| format!("{path}: array has no items"))?,
            )?;
            let mut constraints = Vec::new();
            let id = self.identity(name);
            if minimum == 1 {
                constraints.push(json!({"identity":format!("{id}/constraint/nonEmpty"),
                    "keyword":"nonEmpty","appliesTo":id,"operands":{},
                    "diagnosticCode":"agent-ix.compiler.NON_EMPTY","origin":self.origin(path)}));
            }
            if schema["uniqueItems"] == true {
                constraints.push(json!({"identity":format!("{id}/constraint/unique"),
                    "keyword":"unique","appliesTo":id,"operands":{},
                    "diagnosticCode":"agent-ix.compiler.UNIQUE","origin":self.origin(path)}));
            }
            return self.insert(name, path, "sequence", "items", json!(target), constraints);
        }
        let kind = match schema["type"].as_str() {
            Some("object")
                if schema["properties"]
                    .as_object()
                    .is_none_or(|p| p.is_empty())
                    && (schema["unevaluatedProperties"]["type"] == "string"
                        || schema
                            .get("additionalProperties")
                            .is_some_and(Value::is_object)) =>
            {
                let values = if schema["unevaluatedProperties"]["type"] == "string" {
                    "ix://filament/native/String".to_owned()
                } else {
                    self.reference(name, path, &schema["additionalProperties"])?
                };
                let id = self.insert(name, path, "map", "values", json!(values), Vec::new())?;
                if let Some(pattern) = schema["propertyNames"]["pattern"].as_str() {
                    let key_name = super::public_name(name, "Key")?;
                    let key_id = self.identity(&key_name);
                    let key_id = self.insert(
                        &key_name,
                        path,
                        "scalar",
                        "scalar",
                        json!("string"),
                        vec![json!({"identity":format!("{key_id}/constraint/pattern"),
                            "keyword":"pattern","appliesTo":key_id,
                            "operands":{"regex":pattern,"dialect":"ecma-262"},
                            "diagnosticCode":"agent-ix.compiler.PATTERN","origin":self.origin(path)})],
                    )?;
                    let map_type = self.types.get_mut(name).expect("inserted map type");
                    map_type["keys"] = json!(key_id);
                    map_type["bound"] = json!({"lower":0});
                }
                return Ok(id);
            }
            Some("object") => return self.record(name, path, schema),
            Some("string") => "string",
            Some("integer") => "integer",
            Some("boolean") => "boolean",
            Some("number") => "float64",
            _ if schema.as_object().is_some_and(|v| v.is_empty()) => "any",
            _ => return Err(format!("{path}: unsupported type for {name}")),
        };
        let mut constraints = Vec::new();
        for (facet, keyword) in [
            ("minimum", "min"),
            ("maximum", "max"),
            ("minLength", "minLength"),
        ] {
            if let Some(value) = schema.get(facet) {
                let value = if kind == "integer" {
                    Value::String(value.to_string())
                } else {
                    value.clone()
                };
                constraints.push(json!({"identity":format!("{id}/constraint/{keyword}"),
                    "keyword":keyword,"appliesTo":id,"operands":{"value":value},"diagnosticCode":format!("agent-ix.compiler.{}",keyword.to_ascii_uppercase()),"origin":self.origin(path)}));
            }
        }
        if let Some(values) = schema
            .get("not")
            .and_then(|excluded| excluded.get("enum"))
            .and_then(Value::as_array)
        {
            if values.is_empty() || !values.iter().all(Value::is_string) {
                return Err(format!("{path}: expected a nonempty string exclusion enum"));
            }
            constraints.push(json!({"identity":format!("{id}/constraint/notEnumValues"),
                "keyword":"notEnumValues","appliesTo":id,"operands":{"values":values},
                "diagnosticCode":"agent-ix.compiler.NOT_ENUM_VALUES","origin":self.origin(path)}));
        }
        self.insert(name, path, "scalar", "scalar", json!(kind), constraints)
    }
}
