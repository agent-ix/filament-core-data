use jsonschema::{Draft, Registry, Validator};
use serde_json::Value;

pub(crate) fn validator(schema: &str, dependencies: &[&str]) -> Result<Validator, String> {
    let mut registry = Registry::new();
    for document in dependencies {
        let data: Value = serde_json::from_str(document).map_err(|error| error.to_string())?;
        let identity = data["$id"]
            .as_str()
            .ok_or("published schema has no identifier")?
            .to_owned();
        registry = registry
            .add(identity, Draft::Draft202012.create_resource(data))
            .map_err(|error| error.to_string())?;
    }
    let registry = registry.prepare().map_err(|error| error.to_string())?;
    let root: Value = serde_json::from_str(schema).map_err(|error| error.to_string())?;
    jsonschema::draft202012::options()
        .with_registry(&registry)
        .should_validate_formats(true)
        .build(&root)
        .map_err(|error| error.to_string())
}
