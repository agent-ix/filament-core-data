//! The class and module names the qualified Python generator derives from a
//! JSON Schema document, which every pass over its output must reproduce.

/// The class the generator derives from a document title: its alphanumeric
/// words with their first letters capitalised.
pub fn class_name(title: &str) -> String {
    title
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| format!("{}{}", word[..1].to_ascii_uppercase(), &word[1..]))
        .collect()
}

/// The module file the generator derives from a document path.
pub fn module_file(path: &str) -> String {
    let stem = path
        .trim_end_matches(".json")
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    format!("{stem}.py")
}

/// The class names a generated module declares at its top level.
pub fn declared_classes(source: &str) -> Vec<(&str, usize)> {
    source
        .match_indices("\nclass ")
        .filter_map(|(at, _)| {
            let header = source[at + 1..].lines().next()?;
            let name = header.strip_prefix("class ")?.split(['(', ':']).next()?;
            Some((name, at + 1 + header.len()))
        })
        .collect()
}

/// The class a module declares for `class`: the generator renames one that
/// would shadow a name its module imports, to `<class>Model`.
pub fn model_class(source: &str, class: &str) -> Option<String> {
    let declared = declared_classes(source);
    [class.to_owned(), format!("{class}Model")]
        .into_iter()
        .find(|candidate| declared.iter().any(|(name, _)| name == candidate))
}
