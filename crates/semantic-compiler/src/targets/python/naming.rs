//! The class and module names the qualified Python generator derives from a
//! JSON Schema document, which every pass over its output must reproduce.

/// The class the generator derives from a document title: its alphanumeric
/// words with their first letters capitalised.
pub(super) fn class_name(title: &str) -> String {
    title
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| format!("{}{}", word[..1].to_ascii_uppercase(), &word[1..]))
        .collect()
}

/// The module file the generator derives from a document path.
pub(super) fn module_file(path: &str) -> String {
    let stem = path
        .trim_end_matches(".json")
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    format!("{stem}.py")
}

/// The class names a generated module declares at its top level, each with the
/// offset just past its header line.
pub(super) fn declared_classes(source: &str) -> Vec<(&str, usize)> {
    source
        .match_indices("\nclass ")
        .filter_map(|(at, _)| {
            let header = source[at + 1..].lines().next()?;
            let name = header.strip_prefix("class ")?.split(['(', ':']).next()?;
            Some((name, at + 1 + header.len()))
        })
        .collect()
}

/// The model a module declares for `class`, as a class or, for an alias or a
/// union, a `type` statement. The generator renames a model that would shadow
/// a name its module imports to `<class>Model`.
pub(super) fn model_name(source: &str, class: &str) -> Option<String> {
    let declared: Vec<&str> = source
        .lines()
        .filter_map(|line| {
            let rest = line
                .strip_prefix("class ")
                .or_else(|| line.strip_prefix("type "))?;
            rest.split(['(', ':', ' ', '=', '[']).next()
        })
        .collect();
    [class.to_owned(), format!("{class}Model")]
        .into_iter()
        .find(|candidate| declared.contains(&candidate.as_str()))
}

/// The module the producer moves the types of a reference cycle to, and the
/// name it declares the model of `class` under there, when `source` is the
/// module of the type's own document, which then only re-exports the model. The
/// first cycle of a package is in `_internal.py`, the next in `_internal_1.py`.
pub(super) fn moved(source: &str, class: &str) -> Option<(String, String)> {
    let renamed = format!("{class}Model");
    source
        .match_indices("\nfrom ._internal")
        .find_map(|(at, _)| {
            let (stem, rest) = source[at + "\nfrom .".len()..].split_once(" import ")?;
            let number = stem.strip_prefix("_internal")?;
            let digits = number.strip_prefix('_').unwrap_or(number);
            if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let names = match rest.strip_prefix('(') {
                Some(wrapped) => wrapped.split(')').next()?,
                None => rest.lines().next()?,
            };
            names.split(',').find_map(|item| {
                let mut words = item.split_whitespace();
                let declared = words.next()?;
                let bound = words.nth(1).unwrap_or(declared);
                (bound == class || bound == renamed)
                    .then(|| (format!("{stem}.py"), declared.to_owned()))
            })
        })
}

/// The names a module binds at its top level: what it declares and what it
/// imports.
pub(super) fn bound_names(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in source.lines() {
        if let Some(rest) = line.strip_prefix("from ") {
            if let Some((_, imported)) = rest.split_once(" import ") {
                names.extend(imported_names(imported));
            }
        } else if let Some(rest) = line.strip_prefix("import ") {
            names.extend(
                rest.split(',')
                    .filter_map(|item| binding(item).map(|name| name.split('.').next()))
                    .flatten()
                    .map(str::to_owned),
            );
        } else if let Some(rest) = ["class ", "def ", "type "]
            .iter()
            .find_map(|keyword| line.strip_prefix(keyword))
        {
            names.extend(
                rest.split(['(', ':', ' ', '=', '['])
                    .next()
                    .map(str::to_owned),
            );
        } else if let Some(name) = line.split([':', '=', ' ']).next() {
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                names.push(name.to_owned());
            }
        }
    }
    names
}

/// The names one `from m import ...` statement binds.
pub(super) fn imported_names(imported: &str) -> Vec<String> {
    imported
        .trim()
        .trim_matches(['(', ')'])
        .split(',')
        .filter_map(binding)
        .map(str::to_owned)
        .collect()
}

fn binding(item: &str) -> Option<&str> {
    let item = item.trim();
    let name = item.rsplit_once(" as ").map_or(item, |(_, alias)| alias);
    (!name.is_empty()).then_some(name)
}
