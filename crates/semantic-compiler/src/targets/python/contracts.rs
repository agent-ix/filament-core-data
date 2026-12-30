//! Renders checked companion modules around the qualified Python producer output.

use super::{failures::document_of, naming};
use crate::{array, targets::contracts};
use agent_ix_semantic_ir::{diag::Located, json::Json};
use checked_contracts::{host, Phase};
use ix_trace_rs::implements;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
};

const MODULE: &str = "checked_contracts.py";

fn text<'a>(node: &'a Json, name: &str) -> &'a str {
    node.get(name).and_then(Json::as_str).unwrap_or_default()
}

fn literal(value: &str) -> String {
    serde_json::to_string(value).expect("serializing a string succeeds")
}

struct Models<'a> {
    bundle: &'a Json,
    files: &'a BTreeMap<String, String>,
    imports: BTreeMap<String, String>,
}

impl Models<'_> {
    fn import(&mut self, identity: &str) -> Result<String, String> {
        if let Some(primitive) = identity.strip_prefix("ix://filament/native/") {
            return match primitive {
                "Boolean" => Ok("bool".to_owned()),
                "Integer" => Ok("int".to_owned()),
                "Float32" | "Float64" => Ok("float".to_owned()),
                "String" => Ok("str".to_owned()),
                "Decimal" => Ok("Decimal".to_owned()),
                "UUID" => Ok("UUID".to_owned()),
                "Timestamp" => Ok("datetime".to_owned()),
                "Date" => Ok("date".to_owned()),
                "Duration" => Ok("timedelta".to_owned()),
                "Bytes" => Ok("bytes".to_owned()),
                "JsonObject" => Ok("dict[str, Any]".to_owned()),
                _ => Err(format!("no Python annotation for {identity}")),
            };
        }
        let (path, document) = document_of(self.bundle, identity)
            .ok_or_else(|| format!("no Python schema for {identity}"))?;
        let module = naming::module_file(path);
        let class = naming::class_name(text(document, "title"));
        let name = self
            .files
            .get(&module)
            .and_then(|source| naming::model_name(source, &class))
            .ok_or_else(|| format!("no emitted Python model for {identity}"))?;
        let stem = module
            .strip_suffix(".py")
            .ok_or("invalid Python module path")?;
        let import = format!("from .{stem} import {name}");
        let next = format!("_Native{}", self.imports.len());
        Ok(self.imports.entry(import).or_insert(next).clone())
    }

    fn annotation(&mut self, member: &Json) -> Result<String, String> {
        let mut name = self.import(text(member, "typeRef"))?;
        if member
            .get("multiplicity")
            .and_then(|m| m.get("upper"))
            .and_then(Json::as_i64)
            .is_none_or(|upper| upper > 1)
        {
            name = format!("list[{name}]");
        }
        if member.get("nullable").and_then(Json::as_bool) == Some(true) {
            name.push_str(" | None");
        }
        Ok(name)
    }
}

fn safe_name(source: &str) -> Result<String, String> {
    let mut output = String::new();
    for ch in source.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            output.push(ch);
        } else {
            output.push('_');
        }
    }
    if output.is_empty() {
        return Err("empty checked Python operation name".to_owned());
    }
    Ok(output)
}

#[implements("FR-185-AC-1", "FR-185-AC-2", "FR-187-AC-2")]
pub(super) fn apply(
    ir: &Json,
    bundle: &Json,
    files: &mut BTreeMap<String, String>,
) -> Result<(), Box<Located>> {
    let root = contracts::Site::root(ir);
    let (descriptor, file, digest) =
        contracts::descriptor(ir).map_err(|message| root.refuse(message))?;
    if descriptor.owners.is_empty() {
        return Ok(());
    }
    if files.contains_key(MODULE) || files.contains_key(&file.path) {
        let site = array(ir, "types")
            .iter()
            .position(|node| {
                document_of(bundle, text(node, "identity"))
                    .is_some_and(|(path, _)| naming::module_file(path) == MODULE)
            })
            .map_or_else(
                || root.child("/types"),
                |index| root.child(&format!("/types/{index}")),
            );
        return Err(site.refuse("generated Python checked contract module collides with a model"));
    }
    let mut models = Models {
        bundle,
        files,
        imports: BTreeMap::new(),
    };
    let types = crate::rust_serde::model::Types::new(ir);
    let mut declarations = String::new();
    let mut functions = String::new();
    let mut export_names = BTreeSet::new();
    for owner in &descriptor.owners {
        let (index, node) = array(ir, "types")
            .iter()
            .enumerate()
            .find(|(_, node)| text(node, "identity") == owner.identity)
            .ok_or_else(|| {
                root.child("/types")
                    .refuse(format!("no source for Python receiver {}", owner.identity))
            })?;
        let site = root.child(&format!("/types/{index}"));
        let receiver = models
            .import(&owner.identity)
            .map_err(|message| site.refuse(message))?;
        let class = naming::class_name(text(node, "displayName"));
        let export = format!("{class}Contracts");
        if !export_names.insert(export.clone()) {
            return Err(site.refuse(format!("duplicate checked Python companion {export}")));
        }
        let identity = literal(&owner.identity);
        let names: Vec<_> = types
            .fields(node)
            .iter()
            .map(|field| text(field, "name"))
            .collect();
        let names =
            serde_json::to_string(&names).map_err(|error| site.refuse(error.to_string()))?;
        let invariant = literal(
            &contracts::checks(&descriptor, owner, None, Phase::Invariant)
                .map_err(|message| site.refuse(message))?,
        );
        let _ = writeln!(functions, "
class {export}:
    @staticmethod
    def invariants(runtime: Runtime, current: Observation[{receiver}]) -> list[Decision]:
        return _decisions(runtime, {identity}, None,
            {{\"phase\": \"invariant\", \"current\": _snapshot(current, {receiver}, {names})}}, _json.loads({invariant}))");
        let mut used = BTreeSet::new();
        for operation in &owner.operations {
            let (index, raw) = array(node, "operations")
                .iter()
                .enumerate()
                .find(|(_, raw)| text(raw, "identity") == operation.identity)
                .ok_or_else(|| {
                    site.refuse(format!("missing Python operation {}", operation.identity))
                })?;
            let site = site.child(&format!("/operations/{index}"));
            let stem = safe_name(&operation.name).map_err(|message| site.refuse(message))?;
            if !used.insert(stem.clone()) {
                return Err(site.refuse(format!("duplicate checked Python operation {stem}")));
            }
            let op = literal(&operation.identity);
            let arguments = format!("_{class}_{stem}_Arguments");
            let params = array(raw, "params");
            let entries = params
                .iter()
                .enumerate()
                .map(|(at, param)| {
                    let name = literal(text(param, "name"));
                    let annotation = models
                        .annotation(param)
                        .map_err(|message| site.child(&format!("/params/{at}")).refuse(message))?;
                    let annotation = if text(param, "presence") == "optional" {
                        format!("NotRequired[{annotation}]")
                    } else {
                        annotation
                    };
                    Ok(format!("{name}: {annotation}"))
                })
                .collect::<Result<Vec<_>, Box<Located>>>()?
                .join(", ");
            let _ = writeln!(
                declarations,
                "{arguments} = TypedDict(\"{arguments}\", {{{entries}}})"
            );
            let result = match raw.get("returns") {
                None | Some(Json::Null) => "None".to_owned(),
                Some(value) => models
                    .annotation(value)
                    .map_err(|message| site.child("/returns").refuse(message))?,
            };
            let before = literal(
                &contracts::checks(&descriptor, owner, Some(operation), Phase::Before)
                    .map_err(|message| site.refuse(message))?,
            );
            let after = literal(
                &contracts::checks(&descriptor, owner, Some(operation), Phase::After)
                    .map_err(|message| site.refuse(message))?,
            );
            let _ = writeln!(functions, "
    @staticmethod
    def prepare_{stem}(runtime: Runtime, prior: Observation[{receiver}], args: {arguments}) -> Invocation[{receiver}, {result}] | Failure:
        return _prepare(runtime, {identity}, {op}, prior, {receiver}, {names}, args, _json.loads({before}), _json.loads({after}))");
        }
    }
    let mut source = String::from(RUNTIME);
    for (import, name) in &models.imports {
        let _ = writeln!(source, "{import} as {name}");
    }
    let _ = writeln!(
        source,
        "_FORMAT = {}\n_DIGEST = {}\n",
        literal(host::FORMAT),
        literal(&digest)
    );
    source.push_str(&declarations);
    source.push_str(&functions);
    files.insert(MODULE.to_owned(), source);
    files.insert(file.path, file.text);
    Ok(())
}

const RUNTIME: &str = r#""""Generated by the Agent IX semantic compiler. Do not edit."""

from __future__ import annotations

from dataclasses import dataclass
from datetime import date, datetime, timedelta
from decimal import Decimal
import json as _json
from math import isfinite as _finite
from pathlib import Path
import subprocess as _subprocess
from typing import Any, Literal, NotRequired, TypedDict
from uuid import UUID
from pydantic_core import MISSING as _MISSING


@dataclass(frozen=True)
class Runtime:
    bridge: str
    driver: str
    handoff: str
    approval: str
    descriptor: str
    host_approval: str


@dataclass(frozen=True)
class Observation[T]:
    population: str
    complete: bool
    value: T


def complete_singleton[T](population: str, value: T) -> Observation[T]:
    return Observation(population, True, value)


def partial[T](population: str, value: T) -> Observation[T]:
    return Observation(population, False, value)


class Failure(TypedDict):
    code: str
    cause: list[str] | None


class Decision(TypedDict):
    check: dict[str, Any]
    outcome: dict[str, Literal["holds", "violated"] | Failure]


class _Returned[R](TypedDict):
    kind: Literal["returned"]
    value: R


class _OtherCompletion(TypedDict):
    kind: Literal["void", "missing", "skipped", "failed"]


type Completion[R] = _Returned[R] | _OtherCompletion

_CODES = frozenset((
    "stale", "binding", "unsupported", "missing_input", "invalid_input", "skipped",
    "operation_failed", "unavailable", "incompatible_runtime", "refused", "incomplete",
    "indeterminate", "evaluation", "invalid_response",
))


def _failed(code: str):
    return "failure", Failure(code=code, cause=None)


def _is_failure(value: object) -> bool:
    if not isinstance(value, dict) or value.keys() != {"code", "cause"} or not isinstance(value["code"], str):
        return False
    cause = value["cause"]
    return value["code"] in _CODES and (
        cause is None or isinstance(cause, list) and len(cause) == 2
        and all(isinstance(part, str) for part in cause)
    )


def _outcome(value: object, supported: bool) -> bool:
    return isinstance(value, dict) and len(value) == 1 and (
        (supported and value.get("Ok") in ("holds", "violated")) or _is_failure(value.get("Err"))
    )


def _same_json(value: object, expected: object) -> bool:
    if type(value) is not type(expected):
        return False
    if isinstance(expected, dict):
        return value.keys() == expected.keys() and all(
            _same_json(value[key], item) for key, item in expected.items()
        )
    if isinstance(expected, list):
        return len(value) == len(expected) and all(_same_json(left, right) for left, right in zip(value, expected))
    return value == expected


def _wire(value: Any):
    value = getattr(value, "root", value)
    if isinstance(value, dict):
        return {name: _wire(member) for name, member in value.items()}
    if isinstance(value, list):
        return [_wire(member) for member in value]
    if value is None or isinstance(value, (str, int)) or isinstance(value, float) and _finite(value):
        return value
    return {"unsupported_native_value": True}


def _snapshot(observation: Observation, receiver: type, names: list[str] | tuple[str, ...]) -> dict:
    model = observation.value
    if type(model) is not receiver:
        return {"population": observation.population, "complete": observation.complete, "value": None}
    fields = receiver.__pydantic_fields__
    written = getattr(model, "__pydantic_fields_set__", None)
    recorded = getattr(model, "_semantic_present", None)
    result = {}
    unknown = False
    for attribute, field in fields.items():
        wire = field.alias if field.alias is not None else attribute
        if wire not in names:
            continue
        value = getattr(model, attribute, _MISSING)
        if value is _MISSING:
            continue
        if value is None:
            if written is not None and attribute not in written:
                continue
            if written is None:
                if recorded is None:
                    unknown = True
                    continue
                if wire not in recorded:
                    continue
        result[wire] = _wire(value)
    return {"population": observation.population, "complete": observation.complete,
        "value": result, "unknown_presence": unknown}


def _call(runtime: Runtime, owner: str, operation: str | None, payload: dict):
    if not Path(runtime.bridge).is_absolute():
        return _failed("unavailable")
    commands = [runtime.bridge, runtime.driver, runtime.handoff, runtime.approval,
        runtime.descriptor, runtime.host_approval]
    try:
        data = _json.dumps(dict(format=_FORMAT, digest=_DIGEST, owner=owner,
            operation=operation, call=payload), allow_nan=False).encode()
    except (TypeError, ValueError, OverflowError):
        return _failed("invalid_input")
    try:
        response = _subprocess.run(commands, input=data, capture_output=True, check=False)
    except OSError:
        return _failed("unavailable")
    if response.returncode != 0 or len(response.stdout) > 16 * 1024 * 1024:
        return _failed("invalid_response")
    try:
        report = _json.loads(response.stdout)
    except (ValueError, UnicodeError):
        return _failed("invalid_response")
    if not isinstance(report, dict) or report.keys() != {"format", "digest", "owner", "operation", "outcome"} \
            or report["format"] != _FORMAT or report["digest"] != _DIGEST or report["owner"] != owner \
            or report["operation"] != operation:
        return _failed("invalid_response")
    outcome = report["outcome"]
    if isinstance(outcome, dict) and outcome.keys() == {"kind", "value"}:
        kind, value = outcome["kind"], outcome["value"]
        if kind in ("decisions", "capture") or kind == "failure" and _is_failure(value):
            return kind, value
    return _failed("invalid_response")


def _decisions(runtime: Runtime, owner: str, operation: str | None, payload: dict,
        checks: list[dict]) -> list[Decision]:
    kind, value = _call(runtime, owner, operation, payload)
    if kind == "decisions" and isinstance(value, list) and len(value) == len(checks) and all(
        isinstance(item, dict) and item.keys() == {"check", "outcome"}
        and _same_json(item["check"], check) and _outcome(item["outcome"], check["supported"])
        for item, check in zip(value, checks)
    ):
        return value
    failure = value if kind == "failure" else Failure(code="invalid_response", cause=None)
    return [Decision(check=check, outcome={"Err": failure}) for check in checks]


@dataclass(frozen=True)
class Invocation[M, R]:
    _runtime: Runtime
    _owner: str
    _operation: str
    _archive: str
    _receiver: type[M]
    _fields: tuple[str, ...]
    _before: str
    _after: str

    def before(self) -> list[Decision]:
        return _decisions(self._runtime, self._owner, self._operation,
            {"phase": "before", "capture": _json.loads(self._archive)}, _json.loads(self._before))

    def after(self, state: Observation[M] | None, completion: Completion[R]) -> list[Decision]:
        final = _snapshot(state, self._receiver, self._fields) if state is not None else None
        return _decisions(self._runtime, self._owner, self._operation,
            {"phase": "after", "capture": _json.loads(self._archive),
                "final_state": final, "completion": _wire(completion)}, _json.loads(self._after))


def _prepare(runtime, owner, operation, prior, receiver, fields, arguments, before, after):
    kind, value = _call(runtime, owner, operation,
        {"phase": "prepare", "prior": _snapshot(prior, receiver, fields), "arguments": _wire(arguments)})
    if kind == "failure":
        return value
    if kind != "capture" or not isinstance(value, dict) or value.get("format") != _FORMAT \
            or value.get("digest") != _DIGEST or value.get("owner") != owner or value.get("operation") != operation:
        return Failure(code="invalid_response", cause=None)
    return Invocation(runtime, owner, operation, _json.dumps(value), receiver, tuple(fields),
        _json.dumps(before), _json.dumps(after))
"#;
