//! Consumer programs emitted by the Rust qualification harness.

pub(super) const TYPESCRIPT: &str = r#"
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { validateWorkflow, validateOther, validateForeign, validatePresence, validateProbeValue,
    validateMeasurement } from "./ts/index.js";
import { WorkflowContracts as W, OtherContracts as O, ForeignContracts as F, PresenceContracts as P,
    MeasurementContracts as M,
    completeSingleton, partial, type Prepared, type Runtime, type Decision } from "./ts/contracts/checked.js";

const config = JSON.parse(readFileSync("config.json", "utf8")) as Runtime & {
    samples: number; wrong: string; wrongKind: string; stale: string; malformed: string;
    falseHolds: string; falseViolated: string;
    reorderedHolds: string; reorderedUnsupported: string; invalidReplies: string[];
};
if (process.env.FCD_HOST_STARTUP) process.exit(0);
const population = "ix://agent-ix/checked-contract-demo/workflows";
function admitted<T>(result: {ok: true; value: T} | {ok: false}): T {
    if (!result.ok) throw Error(JSON.stringify(result));
    return result.value;
}
function captured<M, R>(result: Prepared<M, R>) {
    if (!result.ok) throw Error(JSON.stringify(result.failure));
    return result;
}
const yes = admitted(validateWorkflow({class: true, id: 1}));
const no = admitted(validateWorkflow({class: false, id: 1}));
const second = admitted(validateWorkflow({class: true, id: 2}));
const exact = admitted(validateProbeValue("9007199254740992"));
const next = admitted(validateProbeValue("9007199254740993"));
const negative = admitted(validateProbeValue("-1"));
const current = completeSingleton(population, yes);
const previous = completeSingleton(population, no);
const prepareTimes = timing(() => W.operations.probe(config, current, {n: exact}));
const prepared = captured(W.operations.probe(config, current, {n: exact}));
const times = {
    invariant: timing(() => W.invariants(config, current)),
    prepare: prepareTimes,
    before: timing(() => prepared.before()),
    after: timing(() => prepared.after(current, {kind: "returned", value: exact})),
};
const refusing = captured(W.operations.probe(config, current, {n: negative}));
if (false) {
    // @ts-expect-error The generated declaration requires the wide-integer alias.
    W.operations.probe(config, current, {n: 42});
    // @ts-expect-error An aliased return also uses the wide-integer representation.
    prepared.after(current, {kind: "returned", value: 42});
}
const mutable = {...no};
const transition = captured(W.operations.set(config, completeSingleton(population, mutable), {flag: true}));
mutable.class = true;
const timestamp = "2025-01-01T00:00:00Z";
const rawMeasurement = admitted(validateMeasurement({id: 1, sample: 1.5, observedAt: timestamp}));
const sampled = W.operations.sample(config, current, {value: 1.5});
assert(!sampled.ok && sampled.failure.code === "unsupported");
const unsafeInteger = W.operations.probe(config, current, {n: 9007199254740992 as unknown as typeof exact});
assert(!unsafeInteger.ok && unsafeInteger.failure.code === "invalid_input");
const timestampCapture = captured(W.operations.observedAt(config, current, {}));
const wrongKind = captured(W.operations.probe({...config, driver: config.wrongKind}, current, {n: exact}));
const foreign = completeSingleton(population, admitted(validateForeign({class: true})));
const cases: Record<string, Decision[]> = {
    invariant_holds: W.invariants(config, current),
    invariant_violated: W.invariants(config, previous),
    invariant_partial: W.invariants(config, partial(population, yes)),
    before_holds: prepared.before(),
    before_violated: refusing.before(),
    after_holds: prepared.after(current, {kind: "returned", value: exact}),
    after_violated: prepared.after(current, {kind: "returned", value: next}),
    after_skipped: prepared.after(current, {kind: "skipped"}),
    after_failed: prepared.after(current, {kind: "failed"}),
    after_missing: prepared.after(current, {kind: "missing"}),
    after_partial: prepared.after(partial(population, yes), {kind: "returned", value: exact}),
    after_foreign_receiver: prepared.after(completeSingleton(population, second), {kind: "returned", value: exact}),
    after_void: transition.after(current, {kind: "void"}),
    foreign_owner: O.invariants(config, completeSingleton(population, admitted(validateOther({class: true, id: 1})))),
    foreign_language: F.invariants({...config, driver: config.wrong}, foreign),
    wrong_kind: wrongKind.after(current, {kind: "returned", value: exact}),
    unsupported_receiver: M.invariants(config, completeSingleton(population, rawMeasurement)),
    unsupported_result: timestampCapture.after(current, {kind: "returned", value: timestamp}),
    missing_driver: W.invariants({...config, driver: "/missing/fsl"}, current),
    wrong_driver: W.invariants({...config, driver: config.wrong}, current),
    stale: W.invariants({...config, approval: config.stale}, current),
};
for (const [name, source] of [["absent", {id: 1}], ["null", {id: 1, note: null}], ["value", {id: 1, note: "x"}]] as const) {
    const native = admitted(validatePresence(source));
    assert.equal(Object.hasOwn(native, "note"), name !== "absent");
    assert.equal(native.note, name === "value" ? "x" : name === "null" ? null : undefined);
    cases[`presence_${name}`] = P.invariants(config, completeSingleton(population, native));
}
const missing = W.invariants({...config, bridge: "/missing/checked-host"}, current)[0].outcome;
assert.equal("Err" in missing ? missing.Err.code : null, "unavailable");
const malformed = W.invariants({...config, bridge: config.malformed}, current)[0].outcome;
assert.equal("Err" in malformed ? malformed.Err.code : null, "invalid_response");
assert.deepEqual(W.invariants({...config, bridge: config.reorderedHolds}, current), cases.invariant_holds);
assert.deepEqual(F.invariants({...config, bridge: config.reorderedUnsupported}, foreign), cases.foreign_language);
for (const bridge of config.invalidReplies) {
    const invalid = W.invariants({...config, bridge}, current)[0].outcome;
    assert.equal("Err" in invalid ? invalid.Err.code : null, "invalid_response", bridge);
}
for (const bridge of [config.falseHolds, config.falseViolated]) {
    const contradictory = F.invariants({...config, bridge}, foreign)[0].outcome;
    assert.equal("Err" in contradictory ? contradictory.Err.code : null, "invalid_response");
}
function timing(call: () => unknown) {
    const times = [];
    for (let sample = 0; sample < config.samples; sample++) {
        const start = process.hrtime.bigint();
        call();
        times.push(Number(process.hrtime.bigint() - start));
    }
    return times;
}
console.log(JSON.stringify({cases, times}));
"#;

pub(super) const PYTHON: &str = r#"
import json
from os import environ
from datetime import datetime, timezone
from pathlib import Path
from sys import argv
from time import perf_counter_ns
from importlib import import_module
from dataclasses import replace
from pydantic import ConfigDict, TypeAdapter

profile = argv[1]
module = import_module(f"{profile}.checked_contracts")
models = import_module(profile)
W = module.WorkflowContracts
O = module.OtherContracts
F = module.ForeignContracts
P = module.PresenceContracts
M = module.MeasurementContracts
singleton = module.complete_singleton
partial = module.partial
config = json.loads(Path("config.json").read_text())
runtime = module.Runtime(
    config["bridge"], config["driver"], config["handoff"],
    config["approval"], config["descriptor"], config["hostApproval"],
)
if environ.get("FCD_HOST_STARTUP"):
    raise SystemExit(0)

def native(name, value):
    if profile == "dc" and name == "ProbeValue":
        return TypeAdapter(models.ProbeValue, config=ConfigDict(regex_engine="python-re")).validate_python(value)
    return TypeAdapter(getattr(models, name)).validate_python(value)

def captured(invocation):
    assert isinstance(invocation, module.Invocation), invocation
    return invocation

def timing(call):
    times = []
    for _ in range(config["samples"]):
        start = perf_counter_ns()
        call()
        times.append(perf_counter_ns() - start)
    return times

population = "ix://agent-ix/checked-contract-demo/workflows"
yes = native("Workflow", {"class": True, "id": 1})
no = native("Workflow", {"class": False, "id": 1})
second = native("Workflow", {"class": True, "id": 2})
assert yes.class_ is True and no.class_ is False
exact = native("ProbeValue", "9007199254740992")
next_value = native("ProbeValue", "9007199254740993")
negative = native("ProbeValue", "-1")
current = singleton(population, yes)
previous = singleton(population, no)
prepare_times = timing(lambda: W.prepare_probe(runtime, current, {"n": exact}))
prepared = captured(W.prepare_probe(runtime, current, {"n": exact}))
times = {
    "invariant": timing(lambda: W.invariants(runtime, current)),
    "prepare": prepare_times,
    "before": timing(prepared.before),
    "after": timing(lambda: prepared.after(current, {"kind": "returned", "value": exact})),
}
refusing = captured(W.prepare_probe(runtime, current, {"n": negative}))
mutable = native("Workflow", {"class": False, "id": 1})
transition = captured(W.prepare_set(runtime, singleton(population, mutable), {"flag": True}))
mutable.class_ = True
timestamp = datetime(2025, 1, 1, tzinfo=timezone.utc)
raw_measurement = native("Measurement", {"id": 1, "sample": 1.5, "observedAt": timestamp})
assert W.prepare_sample(runtime, current, {"value": 1.5})["code"] == "unsupported"
timestamp_capture = captured(W.prepare_observedAt(runtime, current, {}))
wrong_kind = captured(W.prepare_probe(replace(runtime, driver=config["wrongKind"]), current, {"n": exact}))
foreign = singleton(population, native("Foreign", {"class": True}))
other = singleton(population, native("Other", {"class": True, "id": 1}))
wrong_runtime = replace(runtime, driver=config["wrong"])
wrong_capture = captured(W.prepare_probe(wrong_runtime, current, {"n": exact}))
assert wrong_capture.after(other, {"kind": "returned", "value": exact})[0]["outcome"]["Err"]["code"] == "invalid_input"
assert W.invariants(wrong_runtime, other)[0]["outcome"]["Err"]["code"] == "invalid_input"
assert W.prepare_probe(wrong_runtime, other, {"n": exact})["code"] == "invalid_input"
cases = {
    "invariant_holds": W.invariants(runtime, current),
    "invariant_violated": W.invariants(runtime, previous),
    "invariant_partial": W.invariants(runtime, partial(population, yes)),
    "before_holds": prepared.before(),
    "before_violated": refusing.before(),
    "after_holds": prepared.after(current, {"kind": "returned", "value": exact}),
    "after_violated": prepared.after(current, {"kind": "returned", "value": next_value}),
    "after_skipped": prepared.after(current, {"kind": "skipped"}),
    "after_failed": prepared.after(current, {"kind": "failed"}),
    "after_missing": prepared.after(current, {"kind": "missing"}),
    "after_partial": prepared.after(partial(population, yes), {"kind": "returned", "value": exact}),
    "after_foreign_receiver": prepared.after(singleton(population, second), {"kind": "returned", "value": exact}),
    "after_void": transition.after(current, {"kind": "void"}),
    "foreign_owner": O.invariants(runtime, other),
    "foreign_language": F.invariants(wrong_runtime, foreign),
    "wrong_kind": wrong_kind.after(current, {"kind": "returned", "value": exact}),
    "unsupported_receiver": M.invariants(runtime, singleton(population, raw_measurement)),
    "unsupported_result": timestamp_capture.after(current, {"kind": "returned", "value": timestamp}),
    "missing_driver": W.invariants(replace(runtime, driver="/missing/fsl"), current),
    "wrong_driver": W.invariants(replace(runtime, driver=config["wrong"]), current),
    "stale": W.invariants(replace(runtime, approval=config["stale"]), current),
}
for label, fields in (("absent", {"id": 1}), ("null", {"id": 1, "note": None}), ("value", {"id": 1, "note": "x"})):
    record = native("Presence", fields)
    observation = singleton(population, record)
    projection = module._snapshot(observation, models.Presence, ["id", "note"])
    assert projection["value"] == fields and not projection["unknown_presence"], projection
    cases[f"presence_{label}"] = P.invariants(runtime, observation)
if profile == "dc":
    unknown = singleton(population, models.Presence(id=1, note=None))
    projection = module._snapshot(unknown, models.Presence, ["id", "note"])
    assert projection["unknown_presence"] and "note" not in projection["value"], projection
    assert P.invariants(runtime, unknown)[0]["outcome"]["Err"]["code"] == "missing_input"

missing = replace(runtime, bridge="/missing/checked-host")
assert W.invariants(missing, current)[0]["outcome"]["Err"]["code"] == "unavailable"
malformed = replace(runtime, bridge=config["malformed"])
assert W.invariants(malformed, current)[0]["outcome"]["Err"]["code"] == "invalid_response"
assert W.invariants(replace(runtime, bridge=config["reorderedHolds"]), current) == cases["invariant_holds"]
assert F.invariants(replace(runtime, bridge=config["reorderedUnsupported"]), foreign) == cases["foreign_language"]
for bridge in config["invalidReplies"]:
    invalid = W.invariants(replace(runtime, bridge=bridge), current)[0]["outcome"]
    assert invalid["Err"]["code"] == "invalid_response", (bridge, invalid)
for bridge in (config["falseHolds"], config["falseViolated"]):
    contradictory = F.invariants(replace(runtime, bridge=bridge), foreign)[0]["outcome"]
    assert contradictory["Err"]["code"] == "invalid_response", contradictory

print(json.dumps({"cases": cases, "times": times}))
"#;
