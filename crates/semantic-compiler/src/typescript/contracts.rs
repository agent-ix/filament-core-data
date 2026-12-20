//! Renders the opt-in Node companion from the TypeScript native projection.

use super::{
    model::{text, Model},
    types::{literal, member_type_with, property},
};
use crate::{
    array,
    targets::{contracts, File},
};
use agent_ix_semantic_ir::diag::Located;
use checked_contracts::{host, Phase, ValueKind};
use ix_trace_rs::implements;
use std::fmt::Write;

#[implements("FR-185-AC-1", "FR-185-AC-2", "FR-187-AC-2")]
pub(super) fn render(model: &Model<'_>) -> Result<Vec<File>, Box<Located>> {
    let root = contracts::Site::root(model.document);
    let (descriptor, file, digest) =
        contracts::descriptor(model.document).map_err(|message| root.refuse(message))?;
    if descriptor.owners.is_empty() {
        return Ok(Vec::new());
    }
    let mut output = String::from(RUNTIME);
    let format = literal(host::FORMAT);
    let digest = literal(&digest);
    let _ = writeln!(output, "const format = {format};\nconst digest = {digest};");
    for owner in &descriptor.owners {
        let index = array(model.document, "types")
            .iter()
            .position(|node| text(node, "identity") == owner.identity)
            .ok_or_else(|| {
                root.child("/types").refuse(format!(
                    "no source for TypeScript receiver {}",
                    owner.identity
                ))
            })?;
        let site = root.child(&format!("/types/{index}"));
        let entry = model
            .entries
            .iter()
            .find(|entry| text(entry.authored, "identity") == owner.identity)
            .ok_or_else(|| site.refuse(format!("no TypeScript receiver for {}", owner.identity)))?;
        let receiver = &entry.name;
        let identity = literal(&owner.identity);
        let fields: Vec<_> = model
            .types
            .fields(entry.authored)
            .iter()
            .map(|field| text(field, "name"))
            .collect();
        let fields =
            serde_json::to_string(&fields).map_err(|error| site.refuse(error.to_string()))?;
        let integers = integer_names(owner.fields.as_deref());
        let invariant = contracts::checks(&descriptor, owner, None, Phase::Invariant)
            .map_err(|message| site.refuse(message))?;
        let _ = writeln!(output, "
export const {receiver}Contracts = {{
  invariants(runtime: Runtime, current: Observation<Models.{receiver}>): Decision[] {{
    return decisions(runtime, {identity}, null, {{phase: 'invariant', current: snapshot(current, {fields}, {integers})}}, {invariant});
  }},
  operations: {{");
        for operation in &owner.operations {
            let (index, raw_args) = array(entry.authored, "operations")
                .iter()
                .enumerate()
                .find(|(_, node)| text(node, "identity") == operation.identity)
                .ok_or_else(|| site.refuse(format!("missing operation {}", operation.identity)))?;
            let site = site.child(&format!("/operations/{index}"));
            let projected = model
                .operations
                .get(operation.identity.as_str())
                .ok_or_else(|| {
                    site.refuse(format!(
                        "no TypeScript operation for {}",
                        operation.identity
                    ))
                })?;
            let signature = |member: &super::model::Member<'_>, returns| {
                let element = if model
                    .entries
                    .iter()
                    .any(|entry| entry.name == member.element)
                {
                    format!("Models.{}", member.element)
                } else {
                    member.element.clone()
                };
                member_type_with(member, returns, &element)
            };
            let parameters = projected
                .params
                .iter()
                .map(|param| {
                    if param.element == "never" {
                        let at = array(raw_args, "params")
                            .iter()
                            .position(|node| std::ptr::eq(node, param.authored));
                        let param_site = at.map_or_else(
                            || site.child("/params"),
                            |at| site.child(&format!("/params/{at}")),
                        );
                        return Err(param_site.refuse(format!(
                            "no native TypeScript type for argument {}",
                            param.name
                        )));
                    }
                    Ok(format!(
                        "{}{}: {}",
                        property(param.name),
                        if param.optional { "?" } else { "" },
                        signature(param, false)
                    ))
                })
                .collect::<Result<Vec<_>, Box<Located>>>()?
                .join("; ");
            let parameters_names: Vec<_> = array(raw_args, "params")
                .iter()
                .map(|arg| text(arg, "name"))
                .collect();
            let parameters_names = serde_json::to_string(&parameters_names)
                .map_err(|error| site.refuse(error.to_string()))?;
            let argument_integers = integer_names(operation.arguments.as_deref());
            let result_integer = matches!(
                operation.result,
                host::ResultShape::Scalar(ValueKind::Integer)
            );
            if projected
                .returns
                .as_ref()
                .is_some_and(|result| result.element == "never")
            {
                return Err(site
                    .child("/returns")
                    .refuse("no native TypeScript type for the operation result"));
            }
            let result = projected
                .returns
                .as_ref()
                .map_or_else(|| "void".to_owned(), |member| signature(member, true));
            let name = property(&operation.name);
            let op = literal(&operation.identity);
            let before = contracts::checks(&descriptor, owner, Some(operation), Phase::Before)
                .map_err(|message| site.refuse(message))?;
            let after = contracts::checks(&descriptor, owner, Some(operation), Phase::After)
                .map_err(|message| site.refuse(message))?;
            let _ = writeln!(output, "
    {name}(runtime: Runtime, prior: Observation<Models.{receiver}>, args: {{ {parameters} }}): Prepared<Models.{receiver}, {result}> {{
      return prepare(runtime, {identity}, {op}, prior, {{
        fields: {fields}, integers: {integers}, arguments: pick(args, {parameters_names}, {argument_integers}),
        resultInteger: {result_integer}, before: {before}, after: {after},
      }});
    }},");
        }
        output.push_str("  },\n};\n");
    }
    Ok(vec![
        File {
            path: "contracts/checked.ts".to_owned(),
            media_type: "text/typescript",
            semantic_identities: file.semantic_identities.clone(),
            text: output,
        },
        file,
    ])
}

fn integer_names(fields: Option<&[(String, ValueKind)]>) -> String {
    let names: Vec<_> = fields
        .unwrap_or_default()
        .iter()
        .filter_map(|(name, kind)| matches!(kind, ValueKind::Integer).then_some(name))
        .collect();
    serde_json::to_string(&names).expect("serializing field names succeeds")
}

const RUNTIME: &str = r#"
// Generated by the Agent IX semantic compiler. Do not edit.
import { spawnSync } from "node:child_process";
import { isAbsolute } from "node:path";
import { isDeepStrictEqual } from "node:util";
import type * as Models from "../types.js";

export interface Runtime {
    readonly bridge: string;
    readonly driver: string;
    readonly handoff: string;
    readonly approval: string;
    readonly descriptor: string;
    readonly hostApproval: string;
}

export interface Observation<T> {
    readonly population: string;
    readonly complete: boolean;
    readonly value: T;
}

export function completeSingleton<T>(population: string, value: T): Observation<T> {
    return { population, complete: true, value };
}

export function partial<T>(population: string, value: T): Observation<T> {
    return { population, complete: false, value };
}

export type Completion<R> =
    | (R extends void ? { kind: "void" } : { kind: "returned"; value: R })
    | { kind: "missing" | "skipped" | "failed" };

type Check = {
    package: string; version: string; content_id: string; owner: string; clause: string;
    span: { source: string; path: string; start: readonly number[]; end: readonly number[] } | null;
    phase: "invariant" | "before" | "after";
    callable: { identity: string; name: string } | null;
    supported: boolean;
};

const codes = [
    "stale", "binding", "unsupported", "missing_input", "invalid_input", "skipped",
    "operation_failed", "unavailable", "incompatible_runtime", "refused", "incomplete",
    "indeterminate", "evaluation", "invalid_response",
] as const;
type Failure = { code: typeof codes[number]; cause: readonly [string, string] | null };
type Outcome = { Ok: "holds" | "violated" } | { Err: Failure };
export type Decision = { check: Check; outcome: Outcome };

export type Prepared<M, R> =
    | { ok: false; failure: Failure }
    | { ok: true; before(): Decision[]; after(state: Observation<M> | null, completion: Completion<R>): Decision[] };

const failure = (code: Failure["code"]): Failure => ({code, cause: null});
const failed = (code: Failure["code"]) => ({kind: "failure" as const, value: failure(code)});
type Reply =
    | { kind: "failure"; value: Failure }
    | { kind: "decisions" | "capture"; value: unknown };

function record(value: unknown): value is Record<string, unknown> {
    return value !== null && typeof value === "object" && !Array.isArray(value);
}

function hasFields(value: unknown, fields: readonly string[]): value is Record<string, unknown> {
    return record(value) && Object.keys(value).length === fields.length
        && fields.every(field => Object.hasOwn(value, field));
}

function isFailure(value: unknown): value is Failure {
    return hasFields(value, ["code", "cause"]) && typeof value.code === "string"
        && codes.some(code => code === value.code)
        && (value.cause === null || (Array.isArray(value.cause) && value.cause.length === 2
            && value.cause.every(part => typeof part === "string")));
}

function outcome(value: unknown, supported: boolean): value is Outcome {
    return record(value) && Object.keys(value).length === 1
        && ((supported && (value.Ok === "holds" || value.Ok === "violated")) || isFailure(value.Err));
}

const invalidInteger = Symbol("invalid integer");

function integer(value: unknown): unknown {
    return typeof value === "number" && !Number.isSafeInteger(value) ? invalidInteger : value;
}

function pick(value: object, fields: readonly string[], integers: readonly string[]): object | null {
    if (!record(value)) return null;
    return Object.fromEntries(fields.flatMap(field => Object.hasOwn(value, field)
        ? [[field, integers.includes(field) ? integer(value[field]) : value[field]]]
        : []));
}

function snapshot(value: Observation<object>, fields: readonly string[], integers: readonly string[]): Observation<object | null> {
    return { population: value.population, complete: value.complete, value: pick(value.value, fields, integers) };
}

function call(runtime: Runtime, owner: string, operation: string | null, payload: object): Reply {
    if (!isAbsolute(runtime.bridge)) return failed("unavailable");
    let input: string;
    try {
        input = JSON.stringify({format, digest, owner, operation, call: payload}, (_key, value: unknown) => {
            if (value === invalidInteger) {
                throw new TypeError("integer input exceeds the safe number representation");
            }
            return value;
        });
    } catch {
        return failed("invalid_input");
    }
    const result = spawnSync(runtime.bridge, [runtime.driver, runtime.handoff, runtime.approval,
        runtime.descriptor, runtime.hostApproval], {input, encoding: "utf8", maxBuffer: 16 * 1024 * 1024});
    if (result.error && "code" in result.error && typeof result.error.code === "string"
        && ["ENOENT", "EACCES", "ENOEXEC", "ENOTDIR"].includes(result.error.code)) {
        return failed("unavailable");
    }
    if (result.status !== 0 || result.error) {
        return failed("invalid_response");
    }
    try {
        const report: unknown = JSON.parse(result.stdout);
        if (!hasFields(report, ["format", "digest", "owner", "operation", "outcome"])
                || report.format !== format || report.digest !== digest || report.owner !== owner
                || report.operation !== operation || !hasFields(report.outcome, ["kind", "value"])) {
            return failed("invalid_response");
        }
        const { kind, value } = report.outcome;
        if (kind === "failure" && isFailure(value)) return {kind, value};
        if (kind === "decisions" || kind === "capture") return {kind, value};
        return failed("invalid_response");
    } catch {
        return failed("invalid_response");
    }
}

function decisions(runtime: Runtime, owner: string, operation: string | null, payload: object,
        checks: Check[]): Decision[] {
    const report = call(runtime, owner, operation, payload);
    if (report.kind === "decisions" && Array.isArray(report.value) && report.value.length === checks.length) {
        const items: unknown[] = report.value;
        if (items.every((item, index) => hasFields(item, ["check", "outcome"]) &&
            isDeepStrictEqual(item.check, checks[index]) && outcome(item.outcome, checks[index].supported))) {
            return items as Decision[];
        }
    }
    const err = report.kind === "failure" ? report.value : failure("invalid_response");
    return checks.map(check => ({check, outcome: {Err: err}}));
}

type OperationShape = {
    fields: readonly string[];
    integers: readonly string[];
    arguments: object | null;
    resultInteger: boolean;
    before: Check[];
    after: Check[];
};

function prepare<M extends object, R>(runtime: Runtime, owner: string, operation: string,
        prior: Observation<M>, shape: OperationShape): Prepared<M, R> {
    const report = call(runtime, owner, operation,
        {phase: "prepare", prior: snapshot(prior, shape.fields, shape.integers), arguments: shape.arguments});
    if (report.kind !== "capture" || !record(report.value) || report.value.format !== format
            || report.value.digest !== digest || report.value.owner !== owner || report.value.operation !== operation) {
        return {ok: false, failure: report.kind === "failure" ? report.value : failure("invalid_response")};
    }
    const archived = JSON.stringify(report.value);
    return {
        ok: true,
        before: () => decisions(runtime, owner, operation, {phase: "before", capture: JSON.parse(archived)}, shape.before),
        after: (state, completion) => decisions(runtime, owner, operation, {
            phase: "after", capture: JSON.parse(archived),
            final_state: state && snapshot(state, shape.fields, shape.integers),
            completion: shape.resultInteger && completion.kind === "returned"
              ? {kind: "returned", value: integer(completion.value)}
              : completion,
        }, shape.after),
    };
}
"#;
