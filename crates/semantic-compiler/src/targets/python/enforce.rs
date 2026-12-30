//! Structural checks in a generated Python package.
//!
//! The qualified producer renders every model, state enumeration and construct
//! table from the JSON Schema bundle, and the bundle cannot state a subset, a
//! transition relation or a frame. This pass reads the same IR and adds the
//! checks as text: a `model_validator` in each model class that carries a
//! subsets declaration, the effective states in each state enumeration, and, in
//! the construct module, the transition and frame checks. It returns the
//! package unchanged when the document declares none of them.

use std::collections::{BTreeMap, BTreeSet};

use agent_ix_semantic_ir::json::Json;
use ix_trace_rs::implements;

use super::failures::{export, FRESH_MODULE, FUTURE, MODULE, RUNNER_MARKER};
use super::naming;
use crate::enforcement::{
    self, Generated, FRAME_VIOLATION, SUBSET_VIOLATION, TRANSITION_NOT_DECLARED,
};
use crate::json_schema::is_bound;
use crate::record_presence::RecordPresence;
use crate::rust_serde::constraints::instant;
use crate::rust_serde::model::{Subject, Types};
use crate::rust_serde::rows::integer_storage;
use agent_ix_semantic_ir::rules::NATIVE_PREFIX;

const REFUSAL: &str = "InstanceRefusal";
const VALIDATOR_IMPORT: &str = "from pydantic import model_validator as _semantic_model_validator";
const ERROR_IMPORT: &str = "from pydantic_core import PydanticCustomError as _SemanticCustomError";
const MAPPING_IMPORT: &str = "from collections.abc import Mapping as _SemanticMapping";
const COLLECTION_IMPORT: &str = "from collections.abc import Collection as _SemanticCollection";
const ARGS_KWARGS_IMPORT: &str = "from pydantic_core import ArgsKwargs as _SemanticArgsKwargs";
const CALLABLE_IMPORT: &str = "from collections.abc import Callable";
const ENUM_IMPORT: &str = "from enum import StrEnum";
const BEFORE_IMPORT: &str = "from pydantic import BeforeValidator as _SemanticBefore";
const ANNOTATED_IMPORT: &str = "from typing import Annotated as _SemanticAnnotated";
const DAY_BRANCH: &str = "_SemanticDay";
const VALIDATOR: &str = "_semantic_subsets";
const NULL_VALIDATOR: &str = "_semantic_nulls";
const NULL_REFUSED: &str = "null_not_permitted";
const UNIQUE_VALIDATOR: &str = "_semantic_unique";
const UNIQUE_REFUSED: &str = "unique_items_violated";
const WIRE_VALIDATOR: &str = "_semantic_wire";
const WIRE_REFUSED: &str = "wire_malformed";
const BOUND_REFUSED: &str = "bound_violated";
const RESTATED_VALIDATOR: &str = "_semantic_restated";
const RESTATED_REFUSED: &str = "restated_constraint_violated";
const DEFAULT_VALIDATOR: &str = "_semantic_defaults";

fn get<'a>(node: &'a Json, key: &str) -> &'a Json {
    static NULL: Json = Json::Null;
    node.get(key).unwrap_or(&NULL)
}

fn text<'a>(node: &'a Json, key: &str) -> &'a str {
    get(node, key).as_str().unwrap_or_default()
}

fn list<'a>(node: &'a Json, key: &str) -> &'a [Json] {
    get(node, key).as_array().unwrap_or_default()
}

/// A Python string literal for `value`.
fn string(value: &str) -> String {
    super::failures::string(value)
}

/// The snake-case spelling of a class or operation name.
fn snake(name: &str) -> String {
    let mut output = String::new();
    let mut previous: Option<char> = None;
    for character in name.chars() {
        if !character.is_ascii_alphanumeric() {
            if !output.ends_with('_') && !output.is_empty() {
                output.push('_');
            }
        } else {
            if character.is_ascii_uppercase()
                && previous
                    .is_some_and(|before| before.is_ascii_lowercase() || before.is_ascii_digit())
                && !output.ends_with('_')
            {
                output.push('_');
            }
            output.push(character.to_ascii_lowercase());
        }
        previous = Some(character);
    }
    output.trim_matches('_').to_owned()
}

/// A Python enumeration member name for a wire value.
fn member(wire: &str) -> String {
    let mut name: String = wire
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect();
    if name.is_empty() || name.starts_with(|first: char| first.is_ascii_digit()) {
        name.insert(0, '_');
    }
    if [
        "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
        "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
        "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return",
        "try", "while", "with", "yield",
    ]
    .contains(&name.as_str())
    {
        name.push('_');
    }
    name
}

/// The package files a pass reads and writes, with the schema bundle that
/// names each type's document.
struct Package<'a> {
    request: &'a Json,
    files: &'a mut BTreeMap<String, String>,
}

/// Where the generated model of a type lives.
struct Model {
    /// The module file.
    module: String,
    /// The class the module declares for the type.
    class: String,
    /// The class name the type's own Python name derives from.
    base: String,
}

impl Package<'_> {
    /// The model of a type, in the module of its document, or in the module the
    /// producer moves the types of a reference cycle to, which that module
    /// re-exports it from.
    #[implements("FR-156-AC-53")]
    fn model(&self, identity: &str) -> Result<Model, String> {
        let (path, document) = self
            .request
            .get("documents")
            .and_then(Json::as_object)
            .unwrap_or_default()
            .iter()
            .find(|(_, document)| text(document, "x-agent-ix-semantic-id") == identity)
            .map(|(path, document)| (path.as_str(), document))
            .ok_or_else(|| format!("no schema document projects {identity}"))?;
        let title = document
            .get("title")
            .and_then(Json::as_str)
            .ok_or("missing schema title")?;
        let base = naming::class_name(title);
        let module = naming::module_file(path);
        let source = self
            .files
            .get(&module)
            .ok_or_else(|| format!("missing model module {module} for {identity}"))?;
        if let Some(class) = naming::model_name(source, &base) {
            return Ok(Model {
                module,
                class,
                base,
            });
        }
        naming::moved(source, &base)
            .and_then(|(module, name)| {
                let class = naming::model_name(self.files.get(&module)?, &name)?;
                Some(Model {
                    module,
                    class,
                    base,
                })
            })
            .ok_or_else(|| format!("missing model class for {identity}"))
    }
}

/// Applies the shared nullability checks to the separately qualified kernel models.
#[implements("FR-087-AC-20")]
pub(super) fn bind_nullability(
    ir: &Json,
    request: &Json,
    files: &mut BTreeMap<String, String>,
) -> Result<(), String> {
    let types = Types::new(ir);
    let mut package = Package { request, files };
    for node in list(ir, "types") {
        let optional = not_nullable(&types, node);
        if !optional.is_empty() {
            let model = package.model(text(node, "identity"))?;
            null_validator(&mut package, &model, &optional, false)?;
        }
    }
    Ok(())
}

/// Adds the structural checks of the document to the generated files and
/// returns the occurrences they cover.
#[implements(
    "FR-155-AC-16",
    "FR-156-AC-1",
    "FR-156-AC-8",
    "FR-156-AC-17",
    "FR-156-AC-25"
)]
pub(super) fn apply(
    ir: &Json,
    request: &Json,
    files: &mut BTreeMap<String, String>,
) -> Result<Generated, String> {
    let types = Types::new(ir);
    let nodes = list(ir, "types");
    let wants = nodes.iter().any(|node| {
        !not_nullable(&types, node).is_empty()
            || !enforcement::subset_checks(&types, node).is_empty()
            || enforcement::machine(&types, node).is_some()
            || !enforcement::frames(&types, node).is_empty()
            || [Mode::Unique, Mode::Wire].iter().any(|mode| {
                !unique_members(&types, node, *mode).is_empty()
                    || unique_root(&types, node, *mode).is_some()
            })
            || !omitted_defaults(&types, node, request).is_empty()
            || !restated_members(&types, node, request).is_empty()
            || enum_root_restrictions(&types, node, request).is_some()
            || union_of_days(&types, node).is_some()
            || matches!(RecordPresence::from_type(node), Ok(Some(_)))
            || !enforcement::effective_states(&types, node).is_empty()
                && enforcement::machine(&types, node).is_some()
    });
    let mut generated = Generated::default();
    if !wants {
        return Ok(generated);
    }
    let mut package = Package { request, files };
    // Direct module declarations are authored by the package itself. A spec
    // bundle's Markdown root has a separate source identity.
    let source = get(ir, "source");
    let module_dataclass = text(request, "profileId") == "pydantic_v2_dataclass"
        && text(source, "dialect") == "spec-bundle"
        && text(source, "identity").strip_prefix("ix://")
            == Some(text(get(ir, "package"), "identity"));
    let mut covered = BTreeSet::new();
    let mut constructs = String::new();
    let mut imports: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut names = BTreeSet::new();
    let mut helpers = false;
    for (index, node) in nodes.iter().enumerate() {
        let identity = text(node, "identity");
        let subsets = enforcement::subset_checks(&types, node);
        let machine = enforcement::machine(&types, node);
        let frames = enforcement::frames(&types, node);
        let optional = not_nullable(&types, node);
        let unique = unique_members(&types, node, Mode::Unique);
        let wire = unique_members(&types, node, Mode::Wire);
        let defaults = omitted_defaults(&types, node, request);
        let restated = restated_members(&types, node, request);
        let record_presence = RecordPresence::from_type(node)
            .map_err(|detail| format!("record-presence extension on {identity}: {detail}"))?;
        if let Some(presence) = &record_presence {
            let model = package.model(identity)?;
            record_presence_validator(
                &mut package,
                &model,
                presence,
                text(request, "profileId") == "pydantic_v2_dataclass",
            )?;
        }
        for mode in [Mode::Unique, Mode::Wire] {
            if let Some(path) = unique_root(&types, node, mode) {
                let model = package.model(identity)?;
                let days = mode == Mode::Wire && holds_days(&types, identity, 0);
                unique_root_validator(&mut package, &model, &path, mode, days)?;
            }
        }
        if let Some(union) = union_of_days(&types, node) {
            let model = package.model(identity)?;
            let alias = text(union, "identity") != identity;
            union_day_validator(&mut package, &model, union, alias)?;
        }
        if let Some(literal) = enum_root_restrictions(&types, node, request) {
            let model = package.model(identity)?;
            enum_root_validator(&mut package, &model, &literal)?;
        }
        if subsets.is_empty()
            && machine.is_none()
            && frames.is_empty()
            && optional.is_empty()
            && unique.is_empty()
            && wire.is_empty()
            && restated.is_empty()
            && defaults.is_empty()
            && record_presence.is_none()
        {
            continue;
        }
        let model = package.model(identity)?;
        if !optional.is_empty() {
            null_validator(&mut package, &model, &optional, module_dataclass)?;
        }
        if !unique.is_empty() {
            unique_validator(&mut package, &model, &unique, Mode::Unique, false)?;
        }
        if !wire.is_empty() {
            unique_validator(
                &mut package,
                &model,
                &wire,
                Mode::Wire,
                any_day(&types, &wire),
            )?;
        }
        if !restated.is_empty() {
            let days = any_day(&types, &restated);
            unique_validator(&mut package, &model, &restated, Mode::Restated, days)?;
        }
        if !defaults.is_empty() {
            default_validator(&mut package, &model, &defaults)?;
        }
        if !subsets.is_empty() {
            subset_validator(&mut package, &model, &subsets)?;
            covered.insert(identity);
        }
        let stem = model.module.trim_end_matches(".py").to_owned();
        let snake_class = snake(&model.base);
        if let Some(machine) = &machine {
            states(&mut package, &model, &types, node)?;
            let state = format!("{}State", model.base);
            let imported = imports.entry(stem.clone()).or_default();
            imported.insert(model.class.clone());
            imported.insert(state.clone());
            let check = format!("check_{snake_class}_transition");
            constructs.push_str(&transitions(
                &model.base,
                &snake_class,
                &state,
                machine,
                &mut names,
            )?);
            generated.transitions(ir, index, &check);
        }
        if !frames.is_empty() {
            imports
                .entry(stem.clone())
                .or_default()
                .insert(model.class.clone());
        }
        for frame in &frames {
            let operation = text(frame.operation, "name");
            let function = format!("check_{snake_class}_{}_frame", snake(operation));
            if !names.insert(function.clone()) {
                return Err(format!(
                    "two operations generate the frame check {function}"
                ));
            }
            let attributes = attributes(&package, &model, &frame.checked)?;
            if !frame.checked.is_empty() {
                if !helpers {
                    helpers = true;
                    constructs.push_str(FRAME_HELPERS);
                }
                presence_validator(
                    &mut package,
                    &model,
                    &defaults.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
                )?;
            }
            let decimals: Vec<bool> = frame
                .checked
                .iter()
                .map(|field| is_decimal(&types, text(field, "typeRef")))
                .collect();
            constructs.push_str(&frame_check(
                &function,
                &model.class,
                operation,
                frame,
                &attributes,
                &decimals,
            ));
            let position = list(node, "operations")
                .iter()
                .position(|candidate| std::ptr::eq(candidate, frame.operation));
            if let Some(position) = position {
                generated.frame(index, position, &function);
            }
        }
    }
    generated
        .admitted
        .extend(enforcement::subset_pointers(ir, &|identity| {
            covered.contains(identity)
        }));
    if constructs.is_empty() {
        return Ok(generated);
    }
    names.insert(REFUSAL.to_owned());
    append_construct_checks(&mut package, &constructs, &imports, &names)?;
    Ok(generated)
}

/// Declares the names of the structural checks beside the construct tables.
fn append_construct_checks(
    package: &mut Package<'_>,
    constructs: &str,
    imports: &BTreeMap<String, BTreeSet<String>>,
    names: &BTreeSet<String>,
) -> Result<(), String> {
    let root_names: Vec<String> = package
        .files
        .get("__init__.py")
        .map(|root| naming::bound_names(root))
        .unwrap_or_default();
    let source = package
        .files
        .entry(MODULE.to_owned())
        .or_insert_with(|| FRESH_MODULE.to_owned());
    if !source.starts_with(FRESH_MODULE) && !source.contains(RUNNER_MARKER) {
        return Err(format!(
            "a generated module is named {MODULE}, the module that carries the structural checks; rename the type it is generated from"
        ));
    }
    let bound: BTreeSet<String> = naming::bound_names(source)
        .into_iter()
        .chain(root_names)
        .collect();
    if let Some(name) = names.iter().find(|name| bound.contains(*name)) {
        return Err(format!(
            "the generated structural check name {name} is already bound by the package; rename the type that binds it"
        ));
    }
    let mut needed: BTreeSet<String> = imports
        .iter()
        .map(|(stem, names)| {
            let listed: Vec<&str> = names.iter().map(String::as_str).collect();
            format!("from .{stem} import {}", listed.join(", "))
        })
        .collect();
    needed.insert(ENUM_IMPORT.to_owned());
    needed.insert(CALLABLE_IMPORT.to_owned());
    if constructs.contains("_semantic_same(") {
        needed.insert("from decimal import Decimal as _SemanticDecimal".to_owned());
        needed.insert("from typing import Any as _SemanticAny".to_owned());
    }
    add_imports(source, &needed)?;
    source.push_str(&refusal_class());
    source.push_str(constructs);
    export(package.files, names)
}

fn add_imports(source: &mut String, needed: &BTreeSet<String>) -> Result<(), String> {
    let missing: Vec<&str> = needed
        .iter()
        .map(String::as_str)
        .filter(|statement| !source.lines().any(|line| line == *statement))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let at = source
        .find(FUTURE)
        .map(|start| start + FUTURE.len())
        .ok_or("missing annotations import")?;
    source.insert_str(at, &format!("\n\n{}", missing.join("\n")));
    Ok(())
}

fn refusal_class() -> String {
    format!(
        "\n\nclass {REFUSAL}(ValueError):\n    \"\"\"Raised by a generated check that refuses a value; `code` is the registered code.\"\"\"\n\n    def __init__(self, code: str, message: str) -> None:\n        super().__init__(f'{{code}}: {{message}}')\n        self.code = code\n"
    )
}

/// The index of the line that ends a class header, which wraps over several
/// lines when the class has a long name.
fn header_end(lines: &[String], header: usize) -> usize {
    (header..lines.len())
        .find(|at| lines[*at].ends_with(':') && !lines[*at].starts_with(' '))
        .unwrap_or(header)
}

/// Whether the class at `header` is an enumeration of the producer.
fn is_enumeration(lines: &[String], header: usize) -> bool {
    lines[header..=header_end(lines, header)]
        .iter()
        .any(|line| line.contains("Enum)") || line.trim() == "Enum")
}

/// The index of the line after a class body, before the blank lines that
/// separate it from the next declaration.
fn body_end(lines: &[String], header: usize) -> usize {
    let header = header_end(lines, header);
    let mut end = header + 1;
    for (offset, line) in lines[header + 1..].iter().enumerate() {
        if line.is_empty() || line.starts_with(' ') {
            if !line.is_empty() {
                end = header + 2 + offset;
            }
        } else {
            break;
        }
    }
    end
}

fn class_header(lines: &[String], class: &str) -> Result<usize, String> {
    let header = lines.iter().position(|line| {
        line.strip_prefix("class ")
            .and_then(|rest| rest.split(['(', ':']).next())
            == Some(class)
    });
    header.ok_or_else(|| {
        let declared = lines
            .iter()
            .filter_map(|line| {
                line.strip_prefix("class ")
                    .and_then(|rest| rest.split(['(', ':']).next())
            })
            .collect::<Vec<_>>();
        format!(
            "missing model class {class}; generated classes: {}",
            declared.join(", ")
        )
    })
}

/// The attribute the producer declared in a class body for the field named
/// `name` in the document: the name itself, or the renamed attribute whose
/// `Field(alias=...)` carries it, wherever the producer wrapped the
/// declaration.
fn attribute(lines: &[String], header: usize, end: usize, name: &str) -> Option<String> {
    let aliased = [format!("alias='{name}'"), format!("alias=\"{name}\"")];
    let body = &lines[header + 1..end];
    body.iter().enumerate().find_map(|(index, line)| {
        let declaration = line.strip_prefix("    ")?;
        if declaration.starts_with(' ') {
            return None;
        }
        let (attribute, first) = declaration.split_once(':')?;
        let mut rest = first.to_owned();
        for more in body[index + 1..]
            .iter()
            .take_while(|next| next.starts_with("     "))
        {
            rest.push_str(more);
        }
        let named = attribute == name && !rest.contains("alias=");
        let renamed = aliased.iter().any(|alias| rest.contains(alias.as_str()));
        (named || renamed).then(|| attribute.to_owned())
    })
}

/// The attribute of every field `fields` names in the class `class` of the
/// module `module`.
fn attributes(
    package: &Package<'_>,
    model: &Model,
    fields: &[&Json],
) -> Result<Vec<String>, String> {
    let source = package
        .files
        .get(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let header = class_header(&lines, &model.class)?;
    let end = body_end(&lines, header);
    fields
        .iter()
        .map(|field| {
            attribute(&lines, header, end, text(field, "name")).ok_or_else(|| {
                format!(
                    "the model {} declares no field {}",
                    model.class,
                    text(field, "name")
                )
            })
        })
        .collect()
}

fn items(name: &str, collection: bool) -> String {
    if collection {
        format!("(self.{name} or ())")
    } else {
        format!("((self.{name},) if self.{name} is not None else ())")
    }
}

fn is_collection(field: &Json) -> bool {
    get(get(field, "multiplicity"), "upper")
        .as_i64()
        .is_none_or(|upper| upper > 1)
}

/// Inserts the model validator that refuses a value breaking a subsets
/// declaration.
#[implements(
    "FR-156-AC-1",
    "FR-156-AC-2",
    "FR-156-AC-5",
    "FR-156-AC-6",
    "FR-156-AC-23"
)]
fn subset_validator(
    package: &mut Package<'_>,
    model: &Model,
    subsets: &[enforcement::Subset<'_>],
) -> Result<(), String> {
    let source = package
        .files
        .get_mut(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let header = class_header(&lines, &model.class)?;
    let end = body_end(&lines, header);
    if lines[header + 1..end]
        .iter()
        .any(|line| line.starts_with(&format!("    def {VALIDATOR}(")))
    {
        return Err(format!(
            "the model {} already declares {VALIDATOR}",
            model.class
        ));
    }
    let mut body = vec![
        String::new(),
        "    @_semantic_model_validator(mode='after')".to_owned(),
        format!("    def {VALIDATOR}(self):"),
    ];
    for subset in subsets {
        let names = [subset.subsetting, subset.subsetted]
            .map(|field| attribute(&lines, header, end, text(field, "name")));
        let [Some(subsetting), Some(subsetted)] = names else {
            let missing = if names[0].is_none() {
                subset.subsetting
            } else {
                subset.subsetted
            };
            return Err(format!(
                "the model {} declares no field {}",
                model.class,
                text(missing, "name")
            ));
        };
        let names = [subsetting, subsetted];
        let message = format!(
            "{} is not a subset of {}",
            text(subset.subsetting, "name"),
            text(subset.subsetted, "name")
        );
        body.push(format!(
            "        for item in {}:",
            items(&names[0], is_collection(subset.subsetting))
        ));
        body.push(format!(
            "            if item is not None and item not in {}:",
            items(&names[1], is_collection(subset.subsetted))
        ));
        body.push("                raise _SemanticCustomError(".to_owned());
        body.push(format!("                    {},", string(SUBSET_VIOLATION)));
        body.push(format!("                    {},", string(&message)));
        body.push("                )".to_owned());
    }
    body.push("        return self".to_owned());
    lines.splice(end..end, body);
    let mut rewritten = lines.join("\n");
    rewritten.push('\n');
    add_imports(
        &mut rewritten,
        &BTreeSet::from([VALIDATOR_IMPORT.to_owned(), ERROR_IMPORT.to_owned()]),
    )?;
    *source = rewritten;
    Ok(())
}

#[implements("FR-155-AC-16")]
fn record_presence_validator(
    package: &mut Package<'_>,
    model: &Model,
    presence: &RecordPresence,
    module_dataclass: bool,
) -> Result<(), String> {
    let source = package
        .files
        .get_mut(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let header = class_header(&lines, &model.class)?;
    let end = body_end(&lines, header);
    if lines[header + 1..end]
        .iter()
        .any(|line| line.starts_with("    def _semantic_record_presence("))
    {
        return Err(format!(
            "the model {} already declares _semantic_record_presence",
            model.class
        ));
    }
    let expression =
        presence.python_expression(|name| Some(format!("{} in supplied", string(name))));
    let mut body = vec![
        String::new(),
        "    @_semantic_model_validator(mode='before')".to_owned(),
        "    @classmethod".to_owned(),
        "    def _semantic_record_presence(cls, value):".to_owned(),
    ];
    if module_dataclass {
        body.extend([
            "        supplied = value".to_owned(),
            "        if isinstance(value, _SemanticArgsKwargs):".to_owned(),
            "            supplied = dict(value.kwargs or {})".to_owned(),
            "            fields = cls.__pydantic_fields__".to_owned(),
            "            positional = ((name, field) for name, field in fields.items() if field.init is not False and not field.kw_only)".to_owned(),
            "            for (name, field), item in zip(positional, value.args):".to_owned(),
            "                supplied.setdefault(field.alias or name, item)".to_owned(),
            "            for name, field in fields.items():".to_owned(),
            "                if field.alias and name in supplied:".to_owned(),
            "                    supplied.setdefault(field.alias, supplied[name])".to_owned(),
        ]);
    } else {
        body.push("        supplied = value".to_owned());
    }
    body.extend([
        "        if isinstance(supplied, _SemanticMapping) and not (".to_owned(),
        format!("            {expression}"),
        "        ):".to_owned(),
        "            raise _SemanticCustomError(".to_owned(),
        "                'record_presence_violated',".to_owned(),
        "                'the record-level member-presence clauses are not satisfied',".to_owned(),
        "            )".to_owned(),
        "        return value".to_owned(),
    ]);
    lines.splice(end..end, body);
    let mut rewritten = lines.join("\n");
    rewritten.push('\n');
    let mut imports = BTreeSet::from([
        VALIDATOR_IMPORT.to_owned(),
        ERROR_IMPORT.to_owned(),
        MAPPING_IMPORT.to_owned(),
    ]);
    if module_dataclass {
        imports.insert(ARGS_KWARGS_IMPORT.to_owned());
    }
    add_imports(&mut rewritten, &imports)?;
    *source = rewritten;
    Ok(())
}

/// Rewrites the state enumeration of a machine to its effective states.
#[implements("FR-156-AC-13", "FR-156-AC-15")]
fn states(
    package: &mut Package<'_>,
    model: &Model,
    types: &Types<'_>,
    node: &Json,
) -> Result<(), String> {
    let effective = enforcement::effective_states(types, node);
    let source = package
        .files
        .get_mut(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let name = format!("{}State", model.base);
    let header = class_header(&lines, &name)?;
    let end = body_end(&lines, header);
    let existing: Vec<(String, String)> = lines[header + 1..end]
        .iter()
        .filter_map(|line| {
            let (member, wire) = line.trim().split_once(" = ")?;
            Some((member.to_owned(), wire.trim_matches(['\'', '"']).to_owned()))
        })
        .collect();
    let wanted: Vec<&str> = effective.iter().map(|state| text(state, "name")).collect();
    if existing
        .iter()
        .map(|(_, wire)| wire.as_str())
        .eq(wanted.iter().copied())
    {
        return Ok(());
    }
    let mut used = BTreeSet::new();
    let mut body = Vec::new();
    for wire in &wanted {
        let known = existing
            .iter()
            .find(|(_, candidate)| candidate == wire)
            .map(|(member, _)| member.clone());
        let name = known.unwrap_or_else(|| member(wire));
        if !used.insert(name.clone()) {
            return Err(format!(
                "two states of {} generate the member {name}",
                model.base
            ));
        }
        body.push(format!("    {name} = {}", string(wire)));
    }
    lines.splice(header + 1..end, body);
    let mut rewritten = lines.join("\n");
    rewritten.push('\n');
    *source = rewritten;
    Ok(())
}

/// The trigger and guard enumerations, the transition table and the two
/// transition functions of one machine.
#[implements(
    "FR-156-AC-8",
    "FR-156-AC-9",
    "FR-156-AC-10",
    "FR-156-AC-11",
    "FR-156-AC-12",
    "FR-156-AC-14",
    "FR-156-AC-16"
)]
fn transitions(
    class: &str,
    snake_class: &str,
    state: &str,
    machine: &enforcement::Machine<'_>,
    names: &mut BTreeSet<String>,
) -> Result<String, String> {
    let trigger = format!("{class}Trigger");
    let guard = format!("{class}Guard");
    let table = format!("_{snake_class}_transitions");
    let from_function = format!("{snake_class}_transitions_from");
    let check = format!("check_{snake_class}_transition");
    let guarded = !machine.guards.is_empty();
    let mut claimed = vec![trigger.clone(), from_function.clone(), check.clone()];
    if guarded {
        claimed.push(guard.clone());
    }
    for name in claimed {
        if !names.insert(name.clone()) {
            return Err(format!(
                "two types generate the structural check name {name}"
            ));
        }
    }
    let mut output = String::new();
    let mut used = BTreeSet::new();
    output.push_str(&format!(
        "\n\nclass {trigger}(StrEnum):\n    \"\"\"The operations that trigger a transition of `{class}`.\"\"\"\n\n"
    ));
    for wire in &machine.triggers {
        let name = member(wire);
        if !used.insert(name.clone()) {
            return Err(format!(
                "two triggers of {class} generate the member {name}"
            ));
        }
        output.push_str(&format!("    {name} = {}\n", string(wire)));
    }
    let key = |at: usize| {
        let guard = &machine.guards[at];
        if guard.shared_clause_id {
            format!(
                "{}.{}",
                text(guard.declaring, "displayName"),
                guard.clause_id
            )
        } else {
            guard.clause_id.to_owned()
        }
    };
    if guarded {
        used.clear();
        output.push_str(&format!(
            "\n\nclass {guard}(StrEnum):\n    \"\"\"The guards of the transitions of `{class}`, keyed by declaring type and clause.\"\"\"\n\n"
        ));
        for at in 0..machine.guards.len() {
            let wire = key(at);
            let name = member(&wire);
            if !used.insert(name.clone()) {
                return Err(format!("two guards of {class} generate the member {name}"));
            }
            output.push_str(&format!("    {name} = {}\n", string(&wire)));
        }
    }
    let target = if guarded {
        format!("tuple[{state}, {guard} | None]")
    } else {
        state.to_owned()
    };
    output.push_str(&format!(
        "\n\n{table}: dict[tuple[{state}, {trigger}], tuple[{target}, ...]] = {{\n"
    ));
    let mut pairs: Vec<(&str, &str)> = Vec::new();
    for step in &machine.moves {
        let pair = (text(step.from, "name"), step.trigger);
        if !pairs.contains(&pair) {
            pairs.push(pair);
        }
    }
    for (from, wire) in pairs {
        let targets: Vec<String> = machine
            .moves
            .iter()
            .filter(|step| text(step.from, "name") == from && step.trigger == wire)
            .map(|step| {
                let to = format!("{state}({})", string(text(step.to, "name")));
                match step.guard {
                    Some(at) => format!("({to}, {guard}({}))", string(&key(at))),
                    None if guarded => format!("({to}, None)"),
                    None => to,
                }
            })
            .collect();
        output.push_str(&format!(
            "    ({state}({}), {trigger}({})): ({}{}),\n",
            string(from),
            string(wire),
            targets.join(", "),
            if targets.len() == 1 { "," } else { "" },
        ));
    }
    output.push_str("}\n");
    output.push_str(&format!(
        "\n\ndef {from_function}(\n    from_state: {state}, trigger: {trigger}\n) -> tuple[{target}, ...]:\n    \"\"\"The declared targets of a state on a trigger, in effective order.\"\"\"\n    return {table}.get((from_state, trigger), ())\n"
    ));
    let hook = if guarded {
        format!(",\n    guard: Callable[[{guard}], bool]")
    } else {
        String::new()
    };
    let accepted = if guarded {
        "        if target == to and (key is None or guard(key)):\n            return\n"
    } else {
        "        if target == to:\n            return\n"
    };
    let loop_head = if guarded {
        format!("    for target, key in {from_function}(from_state, trigger):\n")
    } else {
        format!("    for target in {from_function}(from_state, trigger):\n")
    };
    output.push_str(&format!(
        "\n\ndef {check}(\n    from_state: {state}, trigger: {trigger}, to: {state}{hook}\n) -> None:\n    \"\"\"Refuses a change of state that no declared transition makes.\"\"\"\n{loop_head}{accepted}    raise {REFUSAL}(\n        {},\n        f'{{from_state}} -{{trigger}}-> {{to}}',\n    )\n",
        string(TRANSITION_NOT_DECLARED)
    ));
    Ok(output)
}

/// The frame check of one operation over a model class.
#[implements(
    "FR-156-AC-17",
    "FR-156-AC-18",
    "FR-156-AC-32",
    "FR-156-AC-33",
    "FR-156-AC-34",
    "FR-156-AC-35",
    "FR-156-AC-36",
    "FR-156-AC-38"
)]
fn frame_check(
    function: &str,
    class: &str,
    operation: &str,
    frame: &enforcement::Frame<'_>,
    attributes: &[String],
    decimals: &[bool],
) -> String {
    let (before, after) = if frame.checked.is_empty() {
        ("_before", "_after")
    } else {
        ("before", "after")
    };
    let mut output = format!(
        "\n\ndef {function}({before}: {class}, {after}: {class}) -> None:\n    \"\"\"Refuses a change to a field the frame of `{operation}` does not grant.\"\"\"\n"
    );
    for ((field, attribute), decimal) in frame.checked.iter().zip(attributes).zip(decimals) {
        let name = text(field, "name");
        let message =
            format!("the field {name} changed and the frame of {operation} does not grant it");
        output.push_str(&format!(
            "    if not _semantic_same(before, after, {}, {}, {}):\n        raise {REFUSAL}(\n            {},\n            {},\n        )\n",
            string(attribute),
            string(name),
            if *decimal { "True" } else { "False" },
            string(FRAME_VIOLATION),
            string(&message)
        ));
    }
    if frame.checked.is_empty() {
        output.push_str("    return None\n");
    }
    output
}

/// The effective fields of a record that are optional and not nullable, by
/// the name they carry in a document.
fn not_nullable<'a>(types: &Types<'a>, node: &'a Json) -> Vec<&'a str> {
    if enforcement::instance_shape(types, node).is_none() {
        return Vec::new();
    }
    types
        .fields(node)
        .into_iter()
        .filter(|field| {
            text(field, "presence") == "optional" && get(field, "nullable").as_bool() != Some(true)
        })
        .map(|field| text(field, "name"))
        .collect()
}

/// Inserts the model validator that refuses a written `null` for an optional
/// field that is not nullable, which the producer types as `T | None`.
#[implements("FR-066-AC-38", "FR-066-AC-39", "FR-087-AC-20", "FR-183-AC-2")]
fn null_validator(
    package: &mut Package<'_>,
    model: &Model,
    names: &[&str],
    module_dataclass: bool,
) -> Result<(), String> {
    let source = package
        .files
        .get_mut(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let header = class_header(&lines, &model.class)?;
    let end = body_end(&lines, header);
    if lines[header + 1..end]
        .iter()
        .any(|line| line.starts_with(&format!("    def {NULL_VALIDATOR}(")))
    {
        return Err(format!(
            "the model {} already declares {NULL_VALIDATOR}",
            model.class
        ));
    }
    let listed: Vec<String> = names.iter().map(|name| string(name)).collect();
    let mut body = vec![
        String::new(),
        "    @_semantic_model_validator(mode='before')".to_owned(),
        "    @classmethod".to_owned(),
        format!("    def {NULL_VALIDATOR}(cls, value: object) -> object:"),
    ];
    let input = if module_dataclass {
        body.extend([
            "        supplied = value",
            "        if isinstance(value, _SemanticArgsKwargs):",
            "            supplied = dict(value.kwargs or {})",
            "            fields = cls.__pydantic_fields__",
            "            positional = ((name, field) for name, field in fields.items() if field.init is not False and not field.kw_only)",
            "            for (name, field), item in zip(positional, value.args):",
            "                supplied.setdefault(field.alias or name, item)",
            "            for name, field in fields.items():",
            "                if field.alias and name in supplied and supplied[name] is None:",
            "                    supplied.setdefault(field.alias, None)",
        ].map(str::to_owned));
        "supplied"
    } else {
        "value"
    };
    body.extend([
        format!("        if isinstance({input}, _SemanticMapping):"),
        format!("            for name in ({},):", listed.join(", ")),
        format!("                if name in {input} and {input}[name] is None:"),
        "                    raise _SemanticCustomError(".to_owned(),
        format!("                        {},", string(NULL_REFUSED)),
        "                        'an optional field that is not nullable is written null',"
            .to_owned(),
        "                    )".to_owned(),
        "        return value".to_owned(),
    ]);
    lines.splice(end..end, body);
    let mut rewritten = lines.join("\n");
    rewritten.push('\n');
    let mut imports = BTreeSet::from([
        MAPPING_IMPORT.to_owned(),
        VALIDATOR_IMPORT.to_owned(),
        ERROR_IMPORT.to_owned(),
    ]);
    if module_dataclass {
        imports.insert(ARGS_KWARGS_IMPORT.to_owned());
    }
    add_imports(&mut rewritten, &imports)?;
    *source = rewritten;
    Ok(())
}
/// What a generated walk decides along a path through a member's value.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    /// A sequence that states `unique` repeats no item.
    Unique,
    /// A UUID, date or date-time is spelled as the contract states, on the
    /// text a document wrote and before the library reads it.
    Wire,
    /// A member that states a restriction over a type whose chain states one
    /// the producer's model cannot hold beside it keeps what the member states:
    /// the schema the document writes for the member beside its type is held
    /// on the text a document wrote.
    Restated,
}

impl Mode {
    fn validator(self) -> &'static str {
        match self {
            Mode::Unique => UNIQUE_VALIDATOR,
            Mode::Wire => WIRE_VALIDATOR,
            Mode::Restated => RESTATED_VALIDATOR,
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Mode::Unique => "unique",
            Mode::Wire => "wire",
            Mode::Restated => "restated",
        }
    }
}

/// The wire spelling a subject has to keep, by the scalar it resolves to or
/// the format its constraints name.
#[implements("FR-156-AC-44")]
fn wire_leaf(subject: &Subject<'_>, own: &[Json]) -> Option<&'static str> {
    for entry in &subject.constraints {
        if text(entry, "keyword") == "format" {
            match text(get(entry, "operands"), "name") {
                "agent-ix:uuid" => return Some("uuid"),
                "agent-ix:date" => return Some("date"),
                "agent-ix:date-time" => return Some("datetime"),
                _ => {}
            }
        }
    }
    let native = |name: &str| subject.reference == format!("{}{name}", NATIVE_PREFIX);
    match text(subject.terminal, "scalar") {
        "uuid" => Some("uuid"),
        "date" => Some("date"),
        "datetime" => Some("datetime"),
        _ if native("UUID") => Some("uuid"),
        _ if native("Timestamp") => Some("datetime"),
        _ if native("Date") => Some("date"),
        scalar => {
            let scalar = if scalar.is_empty() {
                [
                    ("Integer", "integer"),
                    ("Float32", "float32"),
                    ("Float64", "float64"),
                    ("Boolean", "boolean"),
                ]
                .into_iter()
                .find_map(|(name, scalar)| native(name).then_some(scalar))?
            } else {
                scalar
            };
            match scalar {
                "integer"
                    if !integer_storage(subject.constraints.iter().copied().chain(own)).wide =>
                {
                    Some("integer")
                }
                "float32" | "float64" | "number" => Some("float"),
                "boolean" => Some("boolean"),
                _ => None,
            }
        }
    }
}

/// Where a member's value holds what the walk of `mode` decides, as the Python
/// expression the generated check walks: `('unique', inner)` for a sequence
/// that states `unique`, `('items', inner)` for a sequence that only holds one
/// deeper, `('days', inner)` for one that holds days, `('values', inner)` for a
/// map's values, `('uuid' | 'date' | 'datetime' | 'integer' | 'float' |
/// 'boolean', None)` for a scalar whose wire form is decided, where a date holds
/// its bounds in place of `None`, and `None` where nothing is decided. `own` is
/// the member's own restrictions, which can give an integer its wide form and
/// bound a date.
fn unique_path(
    types: &Types<'_>,
    identity: &str,
    own: &[Json],
    depth: usize,
    mode: Mode,
) -> Option<String> {
    if depth > 8 {
        return None;
    }
    let subject = types.subject(identity)?;
    let identity = |reference: &str| unique_path(types, reference, &[], depth + 1, mode);
    match types.kind(subject.terminal) {
        "sequence" => {
            let inner = identity(text(subject.terminal, "items"));
            let unique = mode == Mode::Unique
                && subject
                    .constraints
                    .iter()
                    .any(|entry| text(entry, "keyword") == "unique");
            let days = || holds_days(types, text(subject.terminal, "items"), depth + 1);
            let kind = match mode {
                _ if unique => "unique",
                Mode::Wire if days() => "days",
                _ => "items",
            };
            (unique || inner.is_some())
                .then(|| format!("('{kind}', {})", inner.unwrap_or_else(|| "None".to_owned())))
        }
        "map" => {
            identity(text(subject.terminal, "values")).map(|inner| format!("('values', {inner})"))
        }
        _ if mode == Mode::Wire => wire_leaf(&subject, own).map(|kind| {
            let bounds: String = day_bounds(&subject, own)
                .map(|(keyword, day)| format!("('{keyword}', {}), ", string(day)))
                .collect();
            if kind == "date" && !bounds.is_empty() {
                format!("('date', ({}))", bounds.trim_end())
            } else {
                format!("('{kind}', None)")
            }
        }),
        _ => None,
    }
}

/// The bounds a subject and a member's own restrictions state, as the keyword
/// and the text of its operand.
fn day_bounds<'a>(
    subject: &'a Subject<'_>,
    own: &'a [Json],
) -> impl Iterator<Item = (&'a str, &'a str)> {
    subject
        .constraints
        .iter()
        .copied()
        .chain(own)
        .map(|entry| {
            (
                text(entry, "keyword"),
                text(get(entry, "operands"), "value"),
            )
        })
        .filter(|(keyword, _)| is_bound(keyword))
}

/// Whether a value of the type is a day, or a sequence or map that holds days
/// at any depth.
fn holds_days(types: &Types<'_>, identity: &str, depth: usize) -> bool {
    let Some(subject) = types.subject(identity).filter(|_| depth <= 8) else {
        return false;
    };
    match types.kind(subject.terminal) {
        "sequence" => holds_days(types, text(subject.terminal, "items"), depth + 1),
        "map" => holds_days(types, text(subject.terminal, "values"), depth + 1),
        _ => wire_leaf(&subject, &[]) == Some("date"),
    }
}

/// Whether one of the members holds days.
fn any_day(types: &Types<'_>, fields: &[(&Json, String)]) -> bool {
    fields
        .iter()
        .any(|(field, _)| holds_days(types, text(field, "typeRef"), 0))
}

/// The effective fields of a record whose value the walk of `mode` decides,
/// as the member, its elements, a map's values or a named sequence's items,
/// with the path to it.
#[implements("FR-156-AC-39", "FR-156-AC-44")]
fn unique_members<'a>(types: &Types<'a>, node: &'a Json, mode: Mode) -> Vec<(&'a Json, String)> {
    if enforcement::instance_shape(types, node).is_none() {
        return Vec::new();
    }
    types
        .fields(node)
        .into_iter()
        .filter_map(|field| {
            let inner = unique_path(
                types,
                text(field, "typeRef"),
                list(field, "constraints"),
                0,
                mode,
            );
            let repeats = mode == Mode::Unique
                && get(get(field, "multiplicity"), "unique").as_bool() == Some(true);
            let path = match (is_collection(field) && repeats, is_collection(field), inner) {
                (true, _, inner) => {
                    format!("('unique', {})", inner.unwrap_or_else(|| "None".to_owned()))
                }
                (false, true, Some(path)) => {
                    let days = mode == Mode::Wire && holds_days(types, text(field, "typeRef"), 0);
                    format!("('{}', {path})", if days { "days" } else { "items" })
                }
                (false, false, Some(path)) => path,
                (false, _, None) => return None,
            };
            Some((field, path))
        })
        .collect()
}

/// The Python that decides a value along `path`: the nested functions of the
/// walk, written at `indent`. `days` says whether a path the walk takes holds
/// days, whose part of the walk is written only then.
///
/// Items are compared as the JSON a document wrote, so `1` and `1.0` are one
/// number and an absent member differs from a null one. A built model
/// instance is compared by the members it was given.
fn walker(indent: &str, mode: Mode, days: bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    if mode == Mode::Unique {
        for line in [
            "def plain(item):",
            "    if isinstance(item, float) and item.is_integer():",
            "        return int(item)",
            "    if hasattr(item, 'model_dump'):",
            "        item = item.model_dump(mode='json', exclude_unset=True)",
            "    if isinstance(item, dict):",
            "        return {key: plain(one) for key, one in item.items()}",
            "    if isinstance(item, (list, tuple)):",
            "        return [plain(one) for one in item]",
            "    return item",
            "",
        ] {
            lines.push((line).to_owned());
        }
    } else {
        if mode == Mode::Restated {
            for line in HOLDS {
                lines.push((*line).to_owned());
            }
        }
        for line in [
            "def spelled(kind, text):",
            "    if kind == 'uuid':",
            "        return _semantic_re.fullmatch('[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}', text) is not None",
            "    if kind == 'date':",
            "        day = _semantic_re.fullmatch('([0-9]{4})-([0-9]{2})-([0-9]{2})', text)",
            "    else:",
            "        day = _semantic_re.fullmatch('([0-9]{4})-([0-9]{2})-([0-9]{2})[Tt]([0-9]{2}):([0-9]{2}):([0-9]{2})(?:[.][0-9]+)?(?:[Zz]|[+-]([0-9]{2}):([0-9]{2}))', text)",
            "    if day is None:",
            "        return False",
            "    try:",
            "        _semantic_datetime.date(int(day.group(1)), int(day.group(2)), int(day.group(3)))",
            "    except ValueError:",
            "        return False",
            "    if kind == 'date':",
            "        return True",
            "    if int(day.group(4)) > 23 or int(day.group(5)) > 59 or int(day.group(6)) > 60:",
            "        return False",
            "    return day.group(7) is None or (int(day.group(7)) <= 23 and int(day.group(8)) <= 59)",
            "",
        ] {
            lines.push((line).to_owned());
        }
    }
    for line in [
        "def walk(item, path, name):",
        "    item = getattr(item, 'root', item)",
        "    if path is None or item is None:",
        "        return",
        "    kind, inner = path",
    ] {
        lines.push((line).to_owned());
    }
    if mode == Mode::Restated {
        for line in [
            "    if kind == 'schema':",
            "        if not holds(inner, item):",
            "            raise _SemanticCustomError(",
        ] {
            lines.push((line).to_owned());
        }
        lines.push(format!("                {},", string(RESTATED_REFUSED)));
        lines.push(
            ("                name + ' breaks a restriction it states beside its type',")
                .to_owned(),
        );
        lines.push(("            )").to_owned());
        lines.push(("        return").to_owned());
    }
    let named = |line: &&str| {
        line.replace("@WIRE@", WIRE_REFUSED)
            .replace("@BOUND@", BOUND_REFUSED)
    };
    if mode == Mode::Wire {
        if days {
            lines.extend(DAY.iter().map(named));
        }
        for line in [
            if days {
                "    if kind in ('uuid', 'datetime'):"
            } else {
                "    if kind in ('uuid', 'date', 'datetime'):"
            },
            "        if isinstance(item, str) and not spelled(kind, item):",
            "            raise _SemanticCustomError(",
        ] {
            lines.push((line).to_owned());
        }
        lines.push(format!("                {},", string(WIRE_REFUSED)));
        lines.push(("                name + ' is not a well-formed ' + kind,").to_owned());
        lines.push(("            )").to_owned());
        lines.push(("        return").to_owned());
        for line in [
            "    if kind in ('integer', 'float'):",
            "        if isinstance(item, (str, bool)):",
            "            raise _SemanticCustomError(",
        ] {
            lines.push((line).to_owned());
        }
        lines.push(format!("                {},", string(WIRE_REFUSED)));
        lines.push(("                name + ' is not a JSON number',").to_owned());
        lines.push(("            )").to_owned());
        lines.push(("        return").to_owned());
        for line in [
            "    if kind == 'boolean':",
            "        if not isinstance(item, bool):",
            "            raise _SemanticCustomError(",
        ] {
            lines.push((line).to_owned());
        }
        lines.push(format!("                {},", string(WIRE_REFUSED)));
        lines.push(("                name + ' is not a JSON boolean',").to_owned());
        lines.push(("            )").to_owned());
        lines.push(("        return").to_owned());
    }
    if days {
        lines.extend(DAYS.iter().map(named));
    }
    for line in [
        "    if kind == 'values':",
        if days {
            "        for one in item.values() if isinstance(item, _SemanticMapping) else ():"
        } else {
            "        for one in item.values() if isinstance(item, dict) else ():"
        },
        "            walk(one, inner, name)",
        "        return",
        "    if not isinstance(item, (list, tuple)):",
        "        return",
    ] {
        lines.push((line).to_owned());
    }
    if mode == Mode::Unique {
        for line in [
            "    if kind == 'unique':",
            "        keys = [_semantic_json.dumps(plain(one), sort_keys=True, default=repr) for one in item]",
            "        if len(set(keys)) != len(keys):",
            "            raise _SemanticCustomError(",
        ] {
            lines.push((line).to_owned());
        }
        lines.push(format!("                {},", string(UNIQUE_REFUSED)));
        lines.push(("                name + ' repeats an item',").to_owned());
        lines.push(("            )").to_owned());
    }
    lines.push(("    for one in item:").to_owned());
    lines.push(("        walk(one, inner, name)").to_owned());
    lines
        .iter()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("{indent}{line}")
            }
        })
        .collect()
}

/// The part of the walk that decides a date: its text names a day that exists,
/// a value in no other form than text, a day or a member of an enumeration is
/// one, and the day lies within the bounds the path carries.
const DAY: &[&str] = &[
    "    if kind == 'date':",
    "        day = item.value if isinstance(item, _semantic_enum.Enum) else item",
    "        if isinstance(day, str) and spelled(kind, day):",
    "            day = _semantic_datetime.date.fromisoformat(day)",
    "        if not isinstance(day, _semantic_datetime.date):",
    "            raise _SemanticCustomError(",
    "                '@WIRE@',",
    "                name + ' is not a well-formed ' + kind,",
    "            )",
    "        if isinstance(day, _semantic_datetime.datetime):",
    "            day = day.date()",
    "        for keyword, text in inner or ():",
    "            limit = _semantic_datetime.date.fromisoformat(text)",
    "            if not (",
    "                day >= limit if keyword == 'min'",
    "                else day <= limit if keyword == 'max'",
    "                else day > limit if keyword == 'exclusiveMin'",
    "                else day < limit",
    "            ):",
    "                raise _SemanticCustomError(",
    "                    '@BOUND@',",
    "                    name + ' is outside the bounds of its type',",
    "                )",
    "        return",
];

/// The part of the walk that takes a sequence of days. The producer's model
/// reads one from any iterable but a text, bytes or a mapping, which it
/// refuses, so the walk takes every collection and refuses what could yield its
/// items only once, such as a generator, before the model reads them unchecked.
#[implements("FR-156-AC-52")]
const DAYS: &[&str] = &[
    "    if kind == 'days':",
    "        if isinstance(item, (str, bytes, bytearray, _SemanticMapping)):",
    "            return",
    "        if isinstance(item, _SemanticCollection):",
    "            for one in item:",
    "                walk(one, inner, name)",
    "        elif hasattr(item, '__iter__') or hasattr(item, '__getitem__'):",
    "            raise _SemanticCustomError(",
    "                '@WIRE@',",
    "                name + ' is not a collection, whose days can be read twice',",
    "            )",
    "        return",
];

/// The nested function that decides whether a text or number holds every
/// restriction a member's schema writes beside its type's.
const HOLDS: &[&str] = &[
    "def holds(schema, item):",
    "    if 'enum' in schema and not any(item == one and isinstance(item, bool) == isinstance(one, bool) for one in schema['enum']):",
    "        return False",
    "    if isinstance(item, str):",
    "        if 'pattern' in schema:",
    "            try:",
    "                found = _semantic_re.search(schema['pattern'], item)",
    "            except _semantic_re.error:",
    "                return False",
    "            if found is None:",
    "                return False",
    "        if len(item) < schema.get('minLength', 0) or len(item) > schema.get('maxLength', len(item)):",
    "            return False",
    "        if 'format' in schema and not spelled('date' if schema['format'] == 'date' else 'datetime', item):",
    "            return False",
    "    if isinstance(item, (int, float)) and not isinstance(item, bool):",
    "        if 'minimum' in schema and item < schema['minimum']:",
    "            return False",
    "        if 'maximum' in schema and item > schema['maximum']:",
    "            return False",
    "        if 'exclusiveMinimum' in schema and item <= schema['exclusiveMinimum']:",
    "            return False",
    "        if 'exclusiveMaximum' in schema and item >= schema['exclusiveMaximum']:",
    "            return False",
    "    if 'allOf' in schema and not all(holds(one, item) for one in schema['allOf']):",
    "        return False",
    "    if 'anyOf' in schema and not any(holds(one, item) for one in schema['anyOf']):",
    "        return False",
    "    if 'not' in schema and holds(schema['not'], item):",
    "        return False",
    "    return True",
    "",
];

/// A pattern as Python's `re` reads it with the end of the text its `$` names:
/// the producer's models match with an engine whose `$` ends only the text,
/// and `re` also lets it precede a final line feed.
#[implements("FR-156-AC-40", "FR-156-AC-42")]
fn end_anchored(pattern: &str) -> String {
    let mut output = String::new();
    let mut characters = pattern.chars();
    let mut class = false;
    while let Some(character) = characters.next() {
        match character {
            '\\' => match characters.next() {
                Some('c') => match characters.next() {
                    Some(letter) if letter.is_ascii_alphabetic() => {
                        output.push_str(&format!("\\x{:02x}", u32::from(letter) % 32));
                    }
                    other => {
                        output.push_str("\\c");
                        output.extend(other);
                    }
                },
                other => {
                    output.push(character);
                    output.extend(other);
                }
            },
            '[' if !class => {
                class = true;
                output.push(character);
            }
            ']' if class => {
                class = false;
                output.push(character);
            }
            '$' if !class => output.push_str("\\Z"),
            _ => output.push(character),
        }
    }
    output
}

/// A Python spelling of a schema the document writes for a member's own
/// restrictions: an object, array, string, number, boolean or null, with a
/// pattern ended at the end of the text.
fn schema_literal(schema: &Json, key: &str) -> String {
    match schema {
        Json::Null => "None".to_owned(),
        Json::Bool(true) => "True".to_owned(),
        Json::Bool(false) => "False".to_owned(),
        Json::Number(lexeme) => lexeme.clone(),
        Json::Str(value) if key == "pattern" => string(&end_anchored(value)),
        Json::Str(value) => string(value),
        Json::Array(items) => {
            let items: Vec<String> = items.iter().map(|item| schema_literal(item, key)).collect();
            format!("[{}]", items.join(", "))
        }
        Json::Object(entries) => {
            let entries: Vec<String> = entries
                .iter()
                .map(|(name, value)| format!("{}: {}", string(name), schema_literal(value, name)))
                .collect();
            format!("{{{}}}", entries.join(", "))
        }
    }
}

/// The restrictions of a type's document that the producer's enumeration does
/// not carry: a type that lists its values and states another restriction in
/// the same document (a length, a pattern, a bound) is an enumeration of the
/// producer that drops the restriction.
#[implements("FR-156-AC-43")]
fn enumerated_restrictions(document: Option<&Json>) -> Option<Json> {
    const RESTRICTIONS: [&str; 10] = [
        "pattern",
        "minLength",
        "maxLength",
        "minimum",
        "maximum",
        "exclusiveMinimum",
        "exclusiveMaximum",
        "format",
        "anyOf",
        "not",
    ];
    let entries = document?.as_object()?;
    let held: Vec<_> = entries
        .iter()
        .filter(|(key, _)| key == "enum" || RESTRICTIONS.contains(&key.as_str()))
        .cloned()
        .collect();
    (held.iter().any(|(key, _)| key == "enum") && held.len() > 1).then(|| Json::Object(held))
}

/// The restrictions an enumeration alias states beside its values in its own
/// document, as a Python schema literal, when the document is a root: the
/// producer's enumeration holds the members and drops the rest.
///
/// A bound on a day is written as the values outside it, which are refused.
#[implements("FR-156-AC-45", "FR-032-AC-12")]
fn enum_root_restrictions(types: &Types<'_>, node: &Json, request: &Json) -> Option<String> {
    if !matches!(text(node, "kind"), "alias" | "scalar") {
        return None;
    }
    let identity = text(node, "identity");
    let document = request
        .get("documents")
        .and_then(Json::as_object)
        .unwrap_or_default()
        .iter()
        .map(|(_, document)| document)
        .find(|document| text(document, "x-agent-ix-semantic-id") == identity)?;
    let held = enumerated_restrictions(Some(document))
        .filter(|_| text(node, "kind") == "alias")
        .unwrap_or(Json::Null);
    let mut beside: Vec<_> = held
        .as_object()
        .unwrap_or_default()
        .iter()
        .filter(|(key, value)| match (key.as_str(), value) {
            ("enum", _) => false,
            ("minimum", Json::Number(lexeme)) => lexeme != "-9007199254740991",
            ("maximum", Json::Number(lexeme)) => lexeme != "9007199254740991",
            _ => true,
        })
        .cloned()
        .collect();
    let outside = types
        .subject(identity)
        .filter(|subject| wire_leaf(subject, &[]) == Some("date"))
        .map(|subject| days_outside(&subject, list(document, "enum")))
        .unwrap_or_default();
    if !outside.is_empty() {
        let values = Json::Object(vec![("enum".to_owned(), Json::Array(outside))]);
        let refused = Json::Object(vec![("not".to_owned(), values)]);
        beside.push(("allOf".to_owned(), Json::Array(vec![refused])));
    }
    (!beside.is_empty()).then(|| schema_literal(&Json::Object(beside), ""))
}

/// The days of `values` that lie outside the bounds the subject states.
fn days_outside(subject: &Subject<'_>, values: &[Json]) -> Vec<Json> {
    let within = |value: &Json| {
        let day = instant(value.as_str().unwrap_or_default(), false);
        day_bounds(subject, &[]).all(|(keyword, bound)| {
            let limit = instant(bound, false);
            match keyword {
                "min" => day >= limit,
                "max" => day <= limit,
                "exclusiveMin" => day > limit,
                _ => day < limit,
            }
        })
    };
    values
        .iter()
        .filter(|value| !within(value))
        .cloned()
        .collect()
}

/// Attaches the check of `enum_root_restrictions` to the enumeration class of a
/// document root: a before-validator in the schema the model gives pydantic,
/// which refuses a value that breaks a restriction with
/// `restated_constraint_violated` before the members are looked up.
#[implements("FR-156-AC-45")]
fn enum_root_validator(
    package: &mut Package<'_>,
    model: &Model,
    literal: &str,
) -> Result<(), String> {
    let source = package
        .files
        .get_mut(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let header = class_header(&lines, &model.class)?;
    if !is_enumeration(&lines, header) {
        return Err(format!(
            "the model {} states restrictions beside its values and is not an enumeration",
            model.class
        ));
    }
    let function = format!("_semantic_restated_{}", snake(&model.class));
    let end = body_end(&lines, header);
    lines.splice(
        end..end,
        [
            String::new(),
            "    @classmethod".to_owned(),
            "    def __get_pydantic_core_schema__(cls, source, handler):".to_owned(),
            format!(
                "        return _SemanticCoreSchema.no_info_before_validator_function({function}, handler(source))"
            ),
        ],
    );
    let mut text = vec![format!("def {function}(value):")];
    text.extend(walker("    ", Mode::Restated, false));
    text.push(format!(
        "    walk(value, ('schema', {literal}), {})",
        string(&model.base)
    ));
    text.push("    return value".to_owned());
    text.extend([String::new(), String::new()]);
    lines.splice(header..header, text);
    let mut rewritten = lines.join("\n");
    rewritten.push('\n');
    let mut needed = walk_imports(Mode::Restated, false);
    needed.insert("from pydantic_core import core_schema as _SemanticCoreSchema".to_owned());
    add_imports(&mut rewritten, &needed)?;
    *source = rewritten;
    Ok(())
}

/// The effective fields of a record whose document writes the member's own
/// restrictions beside a `$ref` to its type in an `allOf`, or whose type is
/// an enumeration that states another restriction, which the producer's model
/// does not carry: the member, its elements or its nullable value, with the
/// path to the schema to hold.
#[implements("FR-156-AC-40", "FR-156-AC-43")]
fn restated_members<'a>(
    types: &Types<'a>,
    node: &'a Json,
    request: &Json,
) -> Vec<(&'a Json, String)> {
    if enforcement::instance_shape(types, node).is_none() {
        return Vec::new();
    }
    let identity = text(node, "identity");
    let Some(document) = request
        .get("documents")
        .and_then(Json::as_object)
        .unwrap_or_default()
        .iter()
        .map(|(_, document)| document)
        .find(|document| text(document, "x-agent-ix-semantic-id") == identity)
    else {
        return Vec::new();
    };
    types
        .fields(node)
        .into_iter()
        .filter_map(|field| {
            let mut property = get(get(document, "properties"), text(field, "name"));
            if let Some([value, null]) = property.get("anyOf").and_then(Json::as_array) {
                if text(null, "type") == "null" {
                    property = value;
                }
            }
            let collection = text(property, "type") == "array";
            if collection {
                property = get(property, "items");
            }
            let (reference, member) = match property.get("allOf").and_then(Json::as_array) {
                Some([reference, member]) => (Some(reference), Some(member)),
                Some(_) => return None,
                None if property.has("$ref") => (Some(property), None),
                None => (None, None),
            };
            let held = match reference {
                Some(reference) => {
                    reference.has("$ref").then_some(())?;
                    let named = text(reference, "$ref").trim_start_matches("./");
                    enumerated_restrictions(
                        request
                            .get("documents")
                            .and_then(Json::as_object)
                            .unwrap_or_default()
                            .iter()
                            .find(|(path, _)| path == named)
                            .map(|(_, document)| document),
                    )
                }
                None => enumerated_restrictions(Some(property)),
            };
            let literal = match (held, member) {
                (Some(held), Some(member)) => format!(
                    "{{'allOf': [{}, {}]}}",
                    schema_literal(&held, ""),
                    schema_literal(member, "")
                ),
                (Some(held), None) => schema_literal(&held, ""),
                (None, Some(member)) => schema_literal(member, ""),
                (None, None) => return None,
            };
            Some((
                field,
                if collection {
                    let days = holds_days(types, text(field, "typeRef"), 0);
                    let kind = if days { "days" } else { "items" };
                    format!("('{kind}', ('schema', {literal}))")
                } else {
                    format!("('schema', {literal})")
                },
            ))
        })
        .collect()
}

/// The path a document holds as its root, when it is a named sequence, or an
/// alias of one, that the walk of `mode` decides, or when it is a day or a map
/// that holds days.
#[implements("FR-156-AC-39", "FR-156-AC-51")]
fn unique_root<'a>(types: &Types<'a>, node: &'a Json, mode: Mode) -> Option<String> {
    let identity = text(node, "identity");
    let subject = types.subject(identity)?;
    let walked = types.kind(subject.terminal) == "sequence"
        || mode == Mode::Wire && holds_days(types, identity, 0);
    walked
        .then(|| unique_path(types, identity, &[], 0, mode))
        .flatten()
}

/// The union a type is, or is an alias of, when it has a case whose payload is
/// the native `Date`. A payload of a declared type is held by the check of that
/// type.
fn union_of_days<'a>(types: &Types<'a>, node: &'a Json) -> Option<&'a Json> {
    types
        .subject(text(node, "identity"))
        .map(|subject| subject.terminal)
        .filter(|union| text(union, "kind") == "union")
        .filter(|union| list(union, "variants").iter().any(is_native_day))
}

fn is_native_day(variant: &Json) -> bool {
    text(variant, "payloadType").strip_prefix(NATIVE_PREFIX) == Some("Date")
}

/// Holds the native `Date` payloads of a union to the wire form: in the class
/// of each tagged case, or, in an untagged union, in the branch of the root
/// that reads the day. The module of an `alias` of the union may write none of
/// them: it then names the union's own class, or reads no day at all.
#[implements("FR-156-AC-51")]
fn union_day_validator(
    package: &mut Package<'_>,
    model: &Model,
    node: &Json,
    alias: bool,
) -> Result<(), String> {
    if text(node, "representation") == "untagged" {
        return untagged_day_validator(package, model, alias);
    }
    let source = package
        .files
        .get(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let classes = case_classes(&lines, model)?;
    if alias && classes.is_empty() {
        return Ok(());
    }
    let payload = Json::Object(vec![("name".to_owned(), Json::Str("value".to_owned()))]);
    for variant in list(node, "variants")
        .iter()
        .filter(|one| is_native_day(one))
    {
        let name = text(variant, "name");
        let literal = string(name);
        let double = format!("\"{}\"", literal[1..literal.len() - 1].replace("\\'", "'"));
        let class = classes
            .iter()
            .find(|(_, kind)| *kind == literal || *kind == double)
            .map(|(class, _)| class.clone())
            .ok_or_else(|| {
                format!(
                    "the model {} declares no class for the case {name}",
                    model.class
                )
            })?;
        let case = Model {
            module: model.module.clone(),
            base: class.clone(),
            class,
        };
        let path = "('date', None)".to_owned();
        unique_validator(package, &case, &[(&payload, path)], Mode::Wire, true)?;
    }
    Ok(())
}

/// The first and past-the-last line of the class or `type` statement that
/// declares the model.
fn declaration(lines: &[String], model: &Model) -> Result<(usize, usize), String> {
    let alias = format!("type {} = ", model.class);
    if let Some(at) = lines.iter().position(|line| line.starts_with(&alias)) {
        let close = closing_line(lines, at)
            .ok_or_else(|| format!("the alias {} has no closing bracket", model.class))?;
        return Ok((at, close + 1));
    }
    let at = class_header(lines, &model.class)?;
    Ok((at, body_end(lines, at)))
}

/// The classes the producer wrote for the tagged cases of a union, each with
/// the Python literal its `kind` states: those the union's declaration names,
/// and their bases. A module that holds a reference cycle can declare the cases
/// of several unions, which may share their names.
fn case_classes(lines: &[String], model: &Model) -> Result<Vec<(String, String)>, String> {
    let names = |from: usize, to: usize| {
        let mut quoted = None;
        let mut code = String::new();
        for line in &lines[from..to] {
            for (character, plain) in code_characters(line, &mut quoted) {
                code.push(if plain { character } else { ' ' });
            }
            code.push(' ');
        }
        code.split(|one: char| !one.is_alphanumeric() && one != '_')
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let (from, to) = declaration(lines, model)?;
    let mut pending = names(from, to);
    let mut seen = BTreeSet::from([model.class.clone()]);
    let mut classes = Vec::new();
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let Ok(header) = class_header(lines, &name) else {
            continue;
        };
        let end = body_end(lines, header);
        let kind = lines[header..end].iter().find_map(|line| {
            line.strip_prefix("    kind: Literal[")
                .and_then(|rest| rest.strip_suffix(']'))
        });
        match kind {
            Some(kind) => classes.push((name, kind.to_owned())),
            None => pending.extend(names(header, header_end(lines, header) + 1)),
        }
    }
    Ok(classes)
}

/// Rewrites the native day among the branches of an untagged union's root as a
/// day that keeps the wire form, so that no other text or number reads as one.
fn untagged_day_validator(
    package: &mut Package<'_>,
    model: &Model,
    alias: bool,
) -> Result<(), String> {
    let source = package
        .files
        .get_mut(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let (at, end) = declaration(&lines, model)?;
    let branch = format!("{DAY_BRANCH}{}", model.class);
    let mut quoted = None;
    let mut found = false;
    for line in &mut lines[at..end] {
        let (rewritten, replaced) = with_day_branch(line, &branch, &mut quoted);
        *line = rewritten;
        found |= replaced;
    }
    if !found && alias {
        return Ok(());
    }
    if !found {
        return Err(format!("the model {} has no branch for a day", model.class));
    }
    let function = format!("_semantic_wire_{}", snake(&model.class));
    let mut text = vec![format!("def {function}(value):")];
    text.extend(walker("    ", Mode::Wire, true));
    text.push(format!(
        "    walk(value, ('date', None), {})",
        string(&model.base)
    ));
    text.push("    return value".to_owned());
    text.extend([String::new(), String::new()]);
    text.push(format!(
        "{branch} = _SemanticAnnotated[date, _SemanticBefore({function})]"
    ));
    text.extend([String::new(), String::new()]);
    lines.splice(at..at, text);
    let mut rewritten = lines.join("\n");
    rewritten.push('\n');
    let mut needed = walk_imports(Mode::Wire, true);
    needed.insert(BEFORE_IMPORT.to_owned());
    needed.insert(ANNOTATED_IMPORT.to_owned());
    add_imports(&mut rewritten, &needed)?;
    *source = rewritten;
    Ok(())
}

/// A line with every name `date` outside a string written as the checked
/// `branch`, and whether one was. `quoted` is the quote a string is open with.
fn with_day_branch(line: &str, branch: &str, quoted: &mut Option<char>) -> (String, bool) {
    let mut output = String::new();
    let mut word = String::new();
    let mut found = false;
    let mut flush = |word: &mut String, output: &mut String| {
        let day = word == "date";
        found |= day;
        output.push_str(if day { branch } else { word });
        word.clear();
    };
    for (character, code) in code_characters(line, quoted) {
        if code && (character.is_alphanumeric() || character == '_') {
            word.push(character);
        } else {
            flush(&mut word, &mut output);
            output.push(character);
        }
    }
    flush(&mut word, &mut output);
    (output, found)
}

/// The characters of a line of Python, each with whether it stands outside a
/// string. `quoted` is the quote a string is open with, carried over lines.
fn code_characters(line: &str, quoted: &mut Option<char>) -> Vec<(char, bool)> {
    let mut characters = Vec::new();
    let mut escaped = false;
    for character in line.chars() {
        let code = quoted.is_none();
        match *quoted {
            Some(_) if escaped => escaped = false,
            Some(_) if character == '\\' => escaped = true,
            Some(quote) if character == quote => *quoted = None,
            None if matches!(character, '\'' | '"') => *quoted = Some(character),
            _ => {}
        }
        characters.push((character, code && quoted.is_none()));
    }
    characters
}

/// Inserts the model validator of `mode` over the members that hold what it
/// decides. It reads the mapping a document wrote, or the keywords and
/// positional arguments of a constructor. `days` says whether a member holds
/// days, which a document may also write in a mapping that is no `dict`.
#[implements("FR-156-AC-39", "FR-156-AC-40", "FR-156-AC-41")]
fn unique_validator(
    package: &mut Package<'_>,
    model: &Model,
    fields: &[(&Json, String)],
    mode: Mode,
    days: bool,
) -> Result<(), String> {
    let source = package
        .files
        .get_mut(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let header = class_header(&lines, &model.class)?;
    let end = body_end(&lines, header);
    let validator = mode.validator();
    if lines[header + 1..end]
        .iter()
        .any(|line| line.starts_with(&format!("    def {validator}(")))
    {
        return Err(format!(
            "the model {} already declares {validator}",
            model.class
        ));
    }
    let mut body = vec![
        String::new(),
        "    @_semantic_model_validator(mode='before')".to_owned(),
        "    @classmethod".to_owned(),
        format!("    def {validator}(cls, value):"),
    ];
    body.extend(walker("        ", mode, days));
    let mapping = if days { "_SemanticMapping" } else { "dict" };
    body.extend(
        [
            "",
            "        seen = value",
            &format!("        if not isinstance(seen, {mapping}) and hasattr(seen, 'kwargs'):"),
            "            known = getattr(cls, '__pydantic_fields__', None) or {}",
            "            seen = {}",
            "            for (name, field), one in zip(known.items(), value.args or ()):",
            "                seen[getattr(field, 'alias', None) or name] = one",
            "            seen.update(value.kwargs or {})",
            &format!("        if isinstance(seen, {mapping}):"),
        ]
        .map(str::to_owned),
    );
    for (field, path) in fields {
        let wire = text(field, "name");
        let member = attribute(&lines, header, end, wire).unwrap_or_else(|| wire.to_owned());
        body.push(format!(
            "            walk(seen.get({}, seen.get({})), {path}, {})",
            string(wire),
            string(&member),
            string(wire)
        ));
    }
    body.push("        return value".to_owned());
    lines.splice(end..end, body);
    let mut rewritten = lines.join("\n");
    rewritten.push('\n');
    add_imports(&mut rewritten, &walk_imports(mode, days))?;
    *source = rewritten;
    Ok(())
}

fn walk_imports(mode: Mode, days: bool) -> BTreeSet<String> {
    let mut imports = BTreeSet::from([VALIDATOR_IMPORT.to_owned(), ERROR_IMPORT.to_owned()]);
    if days {
        imports.insert(MAPPING_IMPORT.to_owned());
        imports.insert(COLLECTION_IMPORT.to_owned());
    }
    if days && mode == Mode::Wire {
        imports.insert("import enum as _semantic_enum".to_owned());
    }
    match mode {
        Mode::Unique => imports.insert("import json as _semantic_json".to_owned()),
        Mode::Wire | Mode::Restated => {
            imports.insert("import datetime as _semantic_datetime".to_owned());
            imports.insert("import re as _semantic_re".to_owned())
        }
    };
    imports
}

/// The index of the line that closes the bracket opened on line `at`.
fn closing_line(lines: &[String], at: usize) -> Option<usize> {
    let mut depth = 0i64;
    let mut quoted = None;
    for (index, line) in lines.iter().enumerate().skip(at) {
        for (character, code) in code_characters(line, &mut quoted) {
            match character {
                '[' if code => depth += 1,
                ']' if code => depth -= 1,
                _ => {}
            }
        }
        if depth == 0 {
            return Some(index);
        }
    }
    None
}

/// Attaches the walk of `mode` to a named sequence, map or day a document holds
/// as its root: a validator on the class of a model that wraps the value, and a
/// validator in the annotation of the type alias the dataclass profile writes,
/// which may wrap over several lines. A day that lists its values is an
/// enumeration, which refuses every other value itself.
#[implements("FR-156-AC-39", "FR-156-AC-51")]
fn unique_root_validator(
    package: &mut Package<'_>,
    model: &Model,
    path: &str,
    mode: Mode,
    days: bool,
) -> Result<(), String> {
    let source = package
        .files
        .get_mut(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let name = string(&model.base);
    let alias = format!("type {} = ", model.class);
    if let Some(at) = lines.iter().position(|line| line.starts_with(&alias)) {
        if !lines[at][alias.len()..].starts_with("Annotated[") {
            let close = closing_line(&lines, at)
                .ok_or_else(|| format!("the alias {} has no closing bracket", model.class))?;
            lines[close].push(']');
            lines[at].insert_str(alias.len(), "_SemanticAnnotated[");
        }
        let function = format!("_semantic_{}_{}", mode.suffix(), snake(&model.class));
        let close = closing_line(&lines, at)
            .ok_or_else(|| format!("the alias {} has no closing bracket", model.class))?;
        let last = lines[close].trim_end().to_owned();
        if last.trim() == "]" {
            let indent = &last[..last.len() - 1];
            let previous = lines[close - 1].trim_end().to_owned();
            if !previous.ends_with(',') {
                lines[close - 1] = format!("{previous},");
            }
            lines.insert(close, format!("{indent}    _SemanticBefore({function}),"));
        } else {
            let before = last
                .strip_suffix(']')
                .ok_or_else(|| format!("the alias {} does not end in a bracket", model.class))?;
            lines[close] = format!("{before}, _SemanticBefore({function})]");
        }
        let mut text = vec![format!("def {function}(value):")];
        text.extend(walker("    ", mode, days));
        text.push(format!("    walk(value, {path}, {name})"));
        text.push("    return value".to_owned());
        text.extend([String::new(), String::new()]);
        lines.splice(at..at, text);
    } else {
        let header = class_header(&lines, &model.class)?;
        if is_enumeration(&lines, header) {
            return Ok(());
        }
        let end = body_end(&lines, header);
        let mut body = vec![
            String::new(),
            "    @_semantic_model_validator(mode='before')".to_owned(),
            "    @classmethod".to_owned(),
            format!("    def {}(cls, value):", mode.validator()),
        ];
        body.extend(walker("        ", mode, days));
        body.push(format!("        walk(value, {path}, {name})"));
        body.push("        return value".to_owned());
        lines.splice(end..end, body);
    }
    let mut rewritten = lines.join("\n");
    rewritten.push('\n');
    let mut needed = walk_imports(mode, days);
    needed.insert(BEFORE_IMPORT.to_owned());
    if rewritten.contains("_SemanticAnnotated[") {
        needed.insert(ANNOTATED_IMPORT.to_owned());
    }
    add_imports(&mut rewritten, &needed)?;
    *source = rewritten;
    Ok(())
}

/// A Python spelling of a declared default that is a string, boolean, number,
/// null or a list of them.
fn python_literal(value: &Json) -> Option<String> {
    Some(match value {
        Json::Null => "None".to_owned(),
        Json::Bool(true) => "True".to_owned(),
        Json::Bool(false) => "False".to_owned(),
        Json::Number(_) => value
            .as_f64()
            .filter(|number| number.is_finite())
            .map(|_| {
                agent_ix_semantic_ir::number::ecma_number_to_string(value.as_f64().unwrap())
            })?,
        Json::Str(text) => string(text),
        Json::Array(items) => {
            let items: Option<Vec<_>> = items.iter().map(python_literal).collect();
            format!("[{}]", items?.join(", "))
        }
        Json::Object(_) => return None,
    })
}

/// The members of a record that declare a semantic default which the JSON
/// Schema leaves out, because the producer would read the text of a member
/// with a `format` as a string, with the default spelled as Python.
#[implements("FR-156-AC-37")]
fn omitted_defaults<'a>(
    types: &Types<'a>,
    node: &'a Json,
    request: &Json,
) -> Vec<(&'a str, String)> {
    if enforcement::instance_shape(types, node).is_none() {
        return Vec::new();
    }
    let identity = text(node, "identity");
    let Some(document) = request
        .get("documents")
        .and_then(Json::as_object)
        .unwrap_or_default()
        .iter()
        .map(|(_, document)| document)
        .find(|document| text(document, "x-agent-ix-semantic-id") == identity)
    else {
        return Vec::new();
    };
    types
        .fields(node)
        .into_iter()
        .filter(|field| text(field, "defaultKind") == "semantic")
        .filter_map(|field| {
            let property = get(get(document, "properties"), text(field, "name"));
            (property.as_object().is_some() && !property.has("default")).then_some(())?;
            let value = python_literal(field.get("defaultValue")?)?;
            Some((text(field, "name"), value))
        })
        .collect()
}

/// Inserts the model validator that fills a member a document leaves out with
/// its declared default, which the producer cannot carry for a member read as
/// a richer type than its text.
#[implements("FR-156-AC-37")]
fn default_validator(
    package: &mut Package<'_>,
    model: &Model,
    defaults: &[(&str, String)],
) -> Result<(), String> {
    let source = package
        .files
        .get_mut(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let header = class_header(&lines, &model.class)?;
    let end = body_end(&lines, header);
    if lines[header + 1..end]
        .iter()
        .any(|line| line.starts_with(&format!("    def {DEFAULT_VALIDATOR}(")))
    {
        return Err(format!(
            "the model {} already declares {DEFAULT_VALIDATOR}",
            model.class
        ));
    }
    let listed: Vec<String> = defaults
        .iter()
        .map(|(name, value)| format!("{}: {value}", string(name)))
        .collect();
    let body = vec![
        String::new(),
        "    @_semantic_model_validator(mode='before')".to_owned(),
        "    @classmethod".to_owned(),
        format!("    def {DEFAULT_VALIDATOR}(cls, value):"),
        "        if isinstance(value, dict):".to_owned(),
        format!("            return {{{}, **value}}", listed.join(", ")),
        "        return value".to_owned(),
    ];
    lines.splice(end..end, body);
    let mut rewritten = lines.join("\n");
    rewritten.push('\n');
    add_imports(
        &mut rewritten,
        &BTreeSet::from([VALIDATOR_IMPORT.to_owned()]),
    )?;
    *source = rewritten;
    Ok(())
}

/// The helpers every frame check calls: a member is absent, null or a value,
/// and two values are the same when their elements are equal, a decimal by
/// numeric value.
const FRAME_HELPERS: &str = r#"

def _semantic_state(model: _SemanticAny, attribute: str, wire: str) -> tuple[str, _SemanticAny]:
    value = getattr(model, attribute)
    if value is not None:
        return 'value', value
    written = getattr(model, '__pydantic_fields_set__', None)
    if written is None:
        recorded = model.__dict__.get('_semantic_present')
        if recorded is None:
            return 'unobserved', None
        return ('null' if wire in recorded else 'absent'), None
    return ('null' if attribute in written else 'absent'), None


def _semantic_number(item: _SemanticAny) -> _SemanticDecimal:
    return _SemanticDecimal(str(getattr(item, 'root', item)))


def _semantic_same(
    before: _SemanticAny, after: _SemanticAny, attribute: str, wire: str, decimal: bool
) -> bool:
    left = _semantic_state(before, attribute, wire)
    right = _semantic_state(after, attribute, wire)
    kinds = (left[0], right[0])
    if 'unobserved' in kinds:
        kinds = tuple('absent' if kind != 'value' else kind for kind in kinds)
    if kinds[0] != kinds[1]:
        return False
    if kinds[0] != 'value' or not decimal:
        return left[1] == right[1]
    one = [left[1]] if not isinstance(left[1], list) else left[1]
    other = [right[1]] if not isinstance(right[1], list) else right[1]
    return len(one) == len(other) and all(
        _semantic_number(x) == _semantic_number(y) for x, y in zip(one, other)
    )
"#;

/// Whether a field typed `reference` holds decimal values.
fn is_decimal(types: &Types<'_>, reference: &str) -> bool {
    types.subject(reference).is_some_and(|subject| {
        text(subject.terminal, "scalar") == "decimal"
            || subject.reference == "ix://filament/native/Decimal"
    })
}

/// Records, for a model the producer renders as a validating dataclass, the
/// members a mapping wrote, which the dataclass cannot tell from a default
/// once it is built. An instance built by its constructor, or copied from
/// one, carries no record and reads an absent member and a null as the same.
/// A member the model fills with its declared default counts as written, as it
/// does in a model class, which sees the filled mapping.
/// A model class already tracks the members it was given.
#[implements("FR-156-AC-38")]
fn presence_validator(
    package: &mut Package<'_>,
    model: &Model,
    filled: &[&str],
) -> Result<(), String> {
    let source = package
        .files
        .get_mut(&model.module)
        .ok_or_else(|| format!("missing model module {}", model.module))?;
    let mut lines: Vec<String> = source.lines().map(str::to_owned).collect();
    let header = class_header(&lines, &model.class)?;
    let dataclass = header > 0 && lines[header - 1].starts_with("@dataclass");
    let end = body_end(&lines, header);
    if !dataclass
        || lines[header + 1..end]
            .iter()
            .any(|line| line.starts_with("    def _semantic_presence("))
    {
        return Ok(());
    }
    let written: Vec<String> = filled.iter().map(|name| string(name)).collect();
    let record = format!(
        "            object.__setattr__(result, '_semantic_present', frozenset(value) | frozenset([{}]))",
        written.join(", ")
    );
    let body = [
        "",
        "    @_semantic_model_validator(mode='wrap')",
        "    @classmethod",
        "    def _semantic_presence(cls, value, handler):",
        "        result = handler(value)",
        "        if isinstance(value, dict):",
        record.as_str(),
        "        return result",
    ];
    lines.splice(end..end, body.iter().map(|line| (*line).to_owned()));
    let mut rewritten = lines.join("\n");
    rewritten.push('\n');
    add_imports(
        &mut rewritten,
        &BTreeSet::from([VALIDATOR_IMPORT.to_owned()]),
    )?;
    *source = rewritten;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use agent_ix_semantic_ir::json::parse;
    use ix_trace_rs::trace;

    fn stub() -> BTreeMap<String, String> {
        BTreeMap::from([(
            "Plain.py".to_owned(),
            "from __future__ import annotations\n\nfrom pydantic import BaseModel\n\n\nclass Plain(BaseModel):\n    name: str\n".to_owned(),
        )])
    }

    fn ir(types: &str) -> Json {
        parse(&format!(r#"{{"types":[{types}]}}"#)).expect("document")
    }

    const PLAIN: &str = r#"{"identity":"ix://t/Plain","kind":"record","fields":[{"identity":"ix://t/Plain/name","name":"name","typeRef":"ix://filament/native/String"}]}"#;

    #[trace("TC-2006", "FR-156-AC-25")]
    #[test]
    fn a_document_declaring_none_leaves_the_package_unchanged() {
        let request = parse(r#"{"documents":{}}"#).expect("request");
        let mut files = stub();
        let before = files.clone();
        let generated = apply(&ir(PLAIN), &request, &mut files).expect("unchanged");
        assert_eq!(files, before);
        assert!(generated.admitted.is_empty() && generated.callable.is_empty());
    }

    #[trace("TC-2006", "FR-156-AC-29")]
    #[test]
    fn a_missing_model_class_is_a_contract_violation() {
        let declared = r#"{"identity":"ix://t/Tagged","kind":"record","fields":[{"identity":"ix://t/Tagged/a","name":"a","typeRef":"ix://t/Text","multiplicity":{"lower":0,"ordered":false,"unique":false}},{"identity":"ix://t/Tagged/b","name":"b","typeRef":"ix://t/Text","subsets":["ix://t/Tagged/a"],"multiplicity":{"lower":0,"ordered":false,"unique":false}}]}"#;
        let request = parse(
            r#"{"documents":{"Tagged.json":{"title":"Tagged","x-agent-ix-semantic-id":"ix://t/Tagged"}}}"#,
        )
        .expect("request");
        let mut files = stub();
        let error = apply(&ir(declared), &request, &mut files).expect_err("no Tagged module");
        assert!(error.contains("missing model module Tagged.py"), "{error}");
    }

    #[trace("TC-2003")]
    #[test]
    fn names_are_snake_cased_from_classes_and_operations() {
        assert_eq!(snake("OrderLifecycle"), "order_lifecycle");
        assert_eq!(snake("addLine"), "add_line");
        assert_eq!(snake("SM001"), "sm001");
    }

    #[trace("TC-2210", "FR-156-AC-40", "FR-156-AC-42")]
    #[test]
    fn a_pattern_ends_at_the_end_of_the_text_outside_a_class() {
        assert_eq!(end_anchored("^a$"), "^a\\Z");
        assert_eq!(end_anchored(r"[$]\$$"), r"[$]\$\Z");
        assert_eq!(end_anchored(r"\\$"), r"\\\Z");
        assert_eq!(end_anchored(r"^\cJ$"), r"^\x0a\Z");
        assert_eq!(end_anchored(r"\cj\c1"), r"\x0a\c1");
    }

    #[trace("TC-2307", "FR-155-AC-16")]
    #[test]
    fn record_presence_validator_checks_pydantic_dataclass_positional_and_keyword_inputs() {
        let definition = parse(
            r#"{"identity":"ix://t/Plain","kind":"record","fields":[{"name":"name","typeRef":"ix://filament/native/String"},{"name":"label","typeRef":"ix://filament/native/String"}],"extensions":[{"identity":"ix://agent-ix/semantic-core/extension/json-schema-record-validation","required":true,"payload":{"schema":{"anyOf":[{"required":["name"]},{"required":["label"]}]}}}]}"#,
        )
        .expect("record definition");
        let presence = RecordPresence::from_type(&definition)
            .expect("valid record presence")
            .expect("presence extension");
        let request = parse(
            r#"{"documents":{"Plain.json":{"title":"Plain","x-agent-ix-semantic-id":"ix://t/Plain"}}}"#,
        )
        .expect("request");
        let mut files = stub();
        let mut package = Package {
            request: &request,
            files: &mut files,
        };
        let model = package.model("ix://t/Plain").expect("model");
        record_presence_validator(&mut package, &model, &presence, true)
            .expect("dataclass validator");
        let source = &package.files["Plain.py"];
        assert!(source.contains("ArgsKwargs as _SemanticArgsKwargs"));
        assert!(source.contains("supplied = dict(value.kwargs or {})"));
        assert!(source.contains("zip(positional, value.args)"));
        assert!(source.contains("'name' in supplied"));
        assert!(source.contains("'label' in supplied"));
    }

    /// The module of an alias of an untagged union either writes the branches of
    /// the union, whose day is then checked there, or writes none of them.
    #[trace("TC-2686", "FR-156-AC-51")]
    #[test]
    fn an_alias_of_a_union_is_checked_where_its_module_reads_the_day() {
        let types = r#"{"identity":"ix://t/Either","kind":"union","representation":"untagged","variants":[{"name":"day","payloadType":"ix://filament/native/Date"},{"name":"flag","payloadType":"ix://filament/native/Boolean"}]},{"identity":"ix://t/Plain","kind":"alias","target":"ix://t/Either"}"#;
        let request = parse(
            r#"{"documents":{"Either.json":{"title":"Either","x-agent-ix-semantic-id":"ix://t/Either"},"Plain.json":{"title":"Plain","x-agent-ix-semantic-id":"ix://t/Plain"}}}"#,
        )
        .expect("request");
        let module = |body: &str| {
            format!("from __future__ import annotations\n\nfrom datetime import date\n\n\n{body}")
        };
        let union = module("class Either(RootModel[date | bool]):\n    root: date | bool\n");
        for (alias, checked) in [
            (
                "class Plain(RootModel[date | bool]):\n    root: date | bool\n",
                true,
            ),
            (
                "type Plain = Annotated[date | bool, Field(title='date')]\n",
                true,
            ),
            ("class Plain(Either):\n    pass\n", false),
        ] {
            let alias = module(alias);
            let mut files = BTreeMap::from([
                ("Either.py".to_owned(), union.clone()),
                ("Plain.py".to_owned(), alias.clone()),
            ]);
            apply(&ir(types), &request, &mut files).expect("both modules");
            assert!(files["Either.py"].contains("RootModel[_SemanticDayEither | bool]"));
            assert_eq!(files["Plain.py"] == alias, !checked);
            assert_eq!(
                files["Plain.py"].contains("_SemanticDayPlain | bool"),
                checked
            );
        }
        let mut files = BTreeMap::from([
            (
                "Either.py".to_owned(),
                module("class Either(RootModel[bool]):\n    root: bool\n"),
            ),
            (
                "Plain.py".to_owned(),
                module("class Plain(Either):\n    pass\n"),
            ),
        ]);
        let error = apply(&ir(types), &request, &mut files).expect_err("no branch");
        assert!(
            error.contains("the model Either has no branch for a day"),
            "{error}"
        );
    }

    #[trace("TC-2697", "FR-156-AC-53")]
    #[test]
    fn a_model_the_producer_moves_is_found_where_it_is_declared() {
        for (module, import, declared) in [
            (
                "_internal.py",
                "from ._internal import Other, Plain\n",
                "Plain",
            ),
            (
                "_internal_1.py",
                "from ._internal_1 import (\n    Other,\n    Plain_1 as Plain,\n)\n",
                "Plain_1",
            ),
            (
                "_internal.py",
                "from ._internal import PlainModel\n",
                "PlainModel",
            ),
        ] {
            let request = parse(
                r#"{"documents":{"Plain.json":{"title":"Plain","x-agent-ix-semantic-id":"ix://t/Plain"}}}"#,
            )
            .expect("request");
            let mut files = BTreeMap::from([
                ("Plain.py".to_owned(), format!("# generated\n\n{import}")),
                (
                    module.to_owned(),
                    format!("class Other(BaseModel):\n    pass\n\n\nclass {declared}(BaseModel):\n    pass\n"),
                ),
            ]);
            let package = Package {
                request: &request,
                files: &mut files,
            };
            let model = package.model("ix://t/Plain").expect("model");
            assert_eq!(model.module, module);
            assert_eq!(
                (model.class.as_str(), model.base.as_str()),
                (declared, "Plain")
            );
        }
    }

    #[trace("TC-2255", "FR-156-AC-42")]
    #[test]
    fn a_pattern_python_cannot_compile_refuses_the_value_in_the_emitted_validator() {
        let lines: Vec<&str> = HOLDS.to_vec();
        let search = lines
            .iter()
            .position(|line| line.contains("_semantic_re.search(schema['pattern'], item)"))
            .expect("the pattern search");
        assert_eq!(lines[search - 1].trim(), "try:");
        assert_eq!(lines[search + 1].trim(), "except _semantic_re.error:");
        assert_eq!(lines[search + 2].trim(), "return False");
        let walk = walker("", Mode::Restated, false);
        let check = walk
            .iter()
            .position(|line| line.trim() == "if not holds(inner, item):")
            .expect("the restated check");
        assert_eq!(walk[check + 1].trim(), "raise _SemanticCustomError(");
        assert!(walk[check + 2].contains(RESTATED_REFUSED));
    }
}
