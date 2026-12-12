use super::{
    adjacent_variants, child, constraint, elements, enum_variants, has_only, identity, mint,
    name_from_url, origin, primitive, reference_variants, scalar, shape, string_constraints, text,
    typed_def, union, variant, Diagnostic, ANNOTATION,
};
use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;
use serde_json::{json, Value};

pub(super) struct Property<'a> {
    file: &'a str,
    owner: &'a str,
    authored: &'a str,
    generated: String,
    pointer: String,
}

impl<'a> Property<'a> {
    pub(super) fn new(file: &'a str, owner: &'a str, authored: &'a str) -> Self {
        Self {
            file,
            owner,
            authored,
            generated: mint(owner, authored),
            pointer: child("/properties", authored),
        }
    }

    #[implements(
        "FR-082-AC-5",
        "FR-082-AC-8",
        "FR-082-AC-10",
        "FR-082-AC-11",
        "FR-082-AC-25"
    )]
    pub(super) fn lower(
        &self,
        schema: &Json,
        required: bool,
        minted: &mut Vec<Value>,
    ) -> Result<Value, Diagnostic> {
        let array = text(schema, "type") == Some("array");
        let mut bounds = json!({"lower":u8::from(required),"ordered":false,"unique":false});
        if array {
            bounds["lower"] = json!(schema.get("minItems").and_then(Json::as_i64).unwrap_or(0));
        } else {
            bounds["upper"] = json!(1);
        }
        let unconstrained = schema.as_object().is_some_and(<[_]>::is_empty);
        let reference =
            if let Some(url) = text(schema, "$ref").filter(|_| schema.get("oneOf").is_none()) {
                identity(name_from_url(url))
            } else if array {
                self.array_reference(schema, minted)?
            } else {
                let definition = self.definition(schema, unconstrained, minted)?;
                minted.push(definition);
                identity(&self.generated)
            };
        Ok(json!({
            "identity":format!("{}/{}",identity(self.owner),self.authored),
            "name":self.authored,"typeRef":reference,
            "presence":if required {"required"} else {"optional"},
            "nullable":unconstrained,"defaultKind":"none",
            "origin":origin(self.file),"multiplicity":bounds
        }))
    }

    fn definition(
        &self,
        schema: &Json,
        unconstrained: bool,
        minted: &mut Vec<Value>,
    ) -> Result<Value, Diagnostic> {
        let name = self.generated.as_str();
        if schema.get("oneOf").is_some() {
            return self.closed_union(schema, minted, "");
        }
        if let Some(branches) = elements(schema, "anyOf") {
            return self.open_union(branches, minted);
        }
        match text(schema, "type") {
            Some("string") => {
                let variants =
                    if let Some(tag) = text(schema, "const") {
                        Some(vec![variant(self.file, name, tag, None)])
                    } else if let Some(tags) = elements(schema, "enum") {
                        Some(enum_variants(self.file, name, tags).ok_or_else(|| {
                            self.refuse("/enum", "enum names are not all strings")
                        })?)
                    } else {
                        None
                    };
                if let Some(variants) = variants {
                    return Ok(typed_def(
                        self.file,
                        name,
                        "enum",
                        "variants",
                        Value::Array(variants),
                    ));
                }
                Ok(scalar(
                    self.file,
                    name,
                    "string",
                    string_constraints(self.file, name, schema),
                ))
            }
            Some("integer") => {
                let constraints = [("minimum", "min"), ("maximum", "max")]
                    .into_iter()
                    .filter_map(|(facet, keyword)| match schema.get(facet) {
                        Some(Json::Number(number)) => Some(constraint(
                            self.file,
                            name,
                            keyword,
                            json!({"value":number}),
                        )),
                        _ => None,
                    })
                    .collect();
                Ok(scalar(self.file, name, "integer", constraints))
            }
            _ if unconstrained => Ok(scalar(self.file, name, "any", Vec::new())),
            _ => primitive(schema)
                .map(|(_, kind)| scalar(self.file, name, kind, Vec::new()))
                .ok_or_else(|| self.refuse("", "no kind-assignment row covers the shape")),
        }
    }

    fn array_reference(
        &self,
        schema: &Json,
        minted: &mut Vec<Value>,
    ) -> Result<String, Diagnostic> {
        let items = schema
            .get("items")
            .ok_or_else(|| self.refuse("/items", "array items have no covered type"))?;
        if let Some(url) = text(items, "$ref").filter(|_| items.get("oneOf").is_none()) {
            return Ok(identity(name_from_url(url)));
        }
        let definition = if items.get("oneOf").is_some() {
            self.closed_union(items, minted, "/items")?
        } else if let Some(branches) = elements(items, "anyOf") {
            self.primitive_union(branches, minted).ok_or_else(|| {
                self.refuse("/items", "array union branches are not all bare primitives")
            })?
        } else if let Some((_, kind)) = primitive(items) {
            scalar(self.file, &self.generated, kind, Vec::new())
        } else {
            return Err(self.refuse("/items", "array items have no covered type"));
        };
        minted.push(definition);
        Ok(identity(&self.generated))
    }

    fn closed_union(
        &self,
        schema: &Json,
        minted: &mut Vec<Value>,
        position: &str,
    ) -> Result<Value, Diagnostic> {
        let branches = elements(schema, "oneOf")
            .filter(|_| has_only(schema, &["oneOf", ANNOTATION]))
            .and_then(|branches| adjacent_variants(self.file, &self.generated, branches, minted))
            .ok_or_else(|| {
                self.refuse(
                    &format!("{position}/oneOf"),
                    "oneOf branches are not closed adjacent variants",
                )
            })?;
        Ok(union(self.file, &self.generated, branches, false))
    }

    fn open_union(&self, branches: &[Json], minted: &mut Vec<Value>) -> Result<Value, Diagnostic> {
        if let Some(variants) = reference_variants(self.file, &self.generated, branches) {
            return Ok(union(self.file, &self.generated, variants, true));
        }
        self.primitive_union(branches, minted).ok_or_else(|| {
            self.refuse(
                "/anyOf",
                "anyOf branches are neither all references nor all bare primitives",
            )
        })
    }

    fn primitive_union(&self, branches: &[Json], minted: &mut Vec<Value>) -> Option<Value> {
        let variants: Option<Vec<_>> = branches
            .iter()
            .map(|branch| {
                let (tag, kind) = primitive(branch)?;
                let leaf = mint(&self.generated, tag);
                minted.push(scalar(self.file, &leaf, kind, Vec::new()));
                Some(variant(
                    self.file,
                    &self.generated,
                    tag,
                    Some(identity(&leaf)),
                ))
            })
            .collect();
        variants.map(|variants| union(self.file, &self.generated, variants, true))
    }

    fn refuse(&self, suffix: &str, reason: &str) -> Diagnostic {
        let pointer = format!("{}{suffix}", self.pointer);
        shape(
            format!("{}{pointer}", self.file),
            format!("{reason} at {pointer}"),
        )
    }
}
