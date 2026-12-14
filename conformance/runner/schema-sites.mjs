/**
 * The schema-site sweep (FR-037-AC-12).
 *
 * Traces: TC-2115; FR-037-AC-12.
 *
 * It enumerates schema-invalid bundles, states each one's sites with the
 * oracle's walk, runs every pointer-compatible adapter over the same bundles
 * through its registered command, and reports each bundle on which an adapter's
 * `SCHEMA_VIOLATION` pointers differ. Values come from the published schemas
 * (the neighbours of each enum and const, a string that breaks each pattern,
 * the bounds, an invalid date-time) beside a fixed pool of generic values.
 *
 * Seeds are the corpus bases, the reader-contract documents and the authored
 * schema seeds, never a corpus case, so adding or removing a case cannot change
 * the list. The list is one bundle for each (location pattern, value kind), from the first
 * seed and position that reach it,
 * then the pairs of sites inside one object, then pairs of sites under one
 * parent's other children, in a fixed order up to a declared count. A coverage
 * gate fails when a `$def` reachable from the bundle schema or a
 * `anyOf`/`oneOf` branch of it has no valid instance in the seeds, so a
 * construct the seeds never build cannot go untested.
 *
 * There is no random source: the order is the order of the seeds, the pointers
 * and the derived values.
 */

import { execFileSync } from "node:child_process";
import {
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { loadBase, REPO_ROOT, ROOT } from "../corpus.mjs";
import {
	applyPatch,
	canonical,
	compareCodeUnits,
	escapeToken,
	isObject,
} from "../oracle/json.mjs";
import {
	observe,
	schemaRegistry,
	schemaSites,
} from "../oracle/schema-layer.mjs";

/** The pair classes: how many are taken and how many value kinds of each site. */
export const PAIRS = {
	siblings: { cap: 550, width: 1 },
	cousins: { cap: 150, width: 2 },
};
/** The declared size of the whole sweep: the tables, the dates, the singles and the pairs. */
export const BUNDLE_COUNT = 3984;

/**
 * Adapters whose registered command does not read the staged directory. The
 * `rust-backend` command answers the corpus manifest it finds in its working
 * directory; the same reader answers the staged bundles through
 * `compiler-frontend`, and `crates/semantic-ir/tests/schema_sites.rs` runs it
 * over the shared table.
 */
const NOT_STAGED = new Set(["rust-backend"]);

/**
 * Valid `date-time` values every reader admits.
 */
const VALID_DATES = [
	"2026-12-31T23:59:60Z",
	"2026-12-31T18:59:60-05:00",
	"2026-12-31T23:59:60.5Z",
	"0000-01-01T00:00:00Z",
	"2026-01-01T00:00:00.25+01:00",
	"2026-01-01t00:00:00z",
];

const BUNDLE_SCHEMA =
	"https://schemas.agent-ix.org/filament-core-data/conformance/v1/input-bundle.schema.json";
const FIXTURES = join(
	REPO_ROOT,
	"fixtures",
	"semantic",
	"v1",
	"reader-contract",
);

const sites = (bundle) => schemaSites(bundle).map((site) => site.pointer);

/** Valid date-time values as bundles with no site. */
export function dateBundles() {
	return VALID_DATES.map((value, position) => {
		const op = { op: "replace", path: "/ir/occurrences/0/observedAt", value };
		return {
			id: `date-${position}`,
			tag: "valid-date",
			seed: "core-2-0",
			ops: [op],
			bundle: applyPatch(loadBase("core-2-0"), [op]),
		};
	});
}

/**
 * The rows of the shared tables as bundles with the sites the tables state:
 * `schema-sites.json` (refused by the schema) and `rule-sites.json` (schema
 * valid, decided by the rules outside the schema).
 */
export function tableBundles() {
	const rows = ["schema-sites.json", "rule-sites.json"].flatMap(
		(name) => JSON.parse(readFileSync(join(FIXTURES, name), "utf8")).rows,
	);
	return rows.map((row) => {
		const base =
			row.base === "rational-value-type"
				? {
						ir: JSON.parse(
							readFileSync(join(FIXTURES, "rational-value-type.json"), "utf8"),
						),
					}
				: loadBase(row.base);
		return {
			id: `table-${row.id}`,
			tag: "table",
			seed: row.base,
			ops: row.ops,
			bundle: applyPatch(base, row.ops),
			sites: row.sites,
		};
	});
}
const valid = (bundle) => sites(bundle).length === 0;

/**
 * Every schema-valid bundle the bases, the reader-contract fixtures and the
 * authored seeds hold. No corpus case is read.
 */
export function seeds() {
	const found = new Map();
	const take = (name, bundle) => {
		if (isObject(bundle) && valid(bundle))
			found.set(canonical(bundle), { name, bundle });
	};
	for (const id of ["core-2-0", "package-2-0", "minimal-2-0"]) {
		take(`base:${id}`, loadBase(id));
	}
	for (const file of readdirSync(FIXTURES).sort(compareCodeUnits)) {
		if (!file.endsWith(".json")) continue;
		const document = JSON.parse(readFileSync(join(FIXTURES, file), "utf8"));
		if (isObject(document) && "contractVersion" in document) {
			take(`fixture:${file}`, { ir: document });
		} else if (isObject(document) && isObject(document.ir)) {
			take(`fixture:${file}`, document);
		}
	}
	const authored = readSeedFile();
	for (const [i, bundle] of authored.bundles.entries()) {
		take(`seeds:${i}`, bundle);
	}
	for (const [i, row] of authored.patched.entries()) {
		take(`patched:${i}`, applyPatch(loadBase(row.base), row.ops));
	}
	return [...found.values()];
}

/** Valid bundles authored to reach constructs no base or fixture builds. */
function readSeedFile() {
	const path = join(FIXTURES, "schema-seeds.json");
	return JSON.parse(readFileSync(path, "utf8"));
}

/** Every `$def` reachable from the bundle schema, and every combinator branch. */
function constructs() {
	const registry = schemaRegistry();
	const reachable = new Set();
	const queue = [{ id: BUNDLE_SCHEMA, fragment: "" }];
	const branches = new Map();
	const visit = (node, id, location) => {
		if (Array.isArray(node)) {
			for (const [index, item] of node.entries()) {
				visit(item, id, `${location}/${index}`);
			}
			return;
		}
		if (!isObject(node)) return;
		for (const key of ["anyOf", "oneOf"]) {
			for (const [index, branch] of (node[key] ?? []).entries()) {
				branches.set(branch, `${id}#${location}/${key}/${index}`);
			}
		}
		if (typeof node.$ref === "string") {
			const target = new URL(node.$ref, id);
			const fragment = decodeURIComponent(target.hash.replace(/^#/, ""));
			target.hash = "";
			const key = `${target.href}#${fragment}`;
			if (!reachable.has(key)) {
				reachable.add(key);
				queue.push({ id: target.href, fragment });
			}
		}
		for (const [key, child] of Object.entries(node)) {
			if (key === "enum" || key === "const" || key === "$defs") continue;
			visit(child, id, `${location}/${escapeToken(key)}`);
		}
	};
	for (let at = 0; at < queue.length; at += 1) {
		const { id, fragment } = queue[at];
		const document = registry.get(id);
		const node = fragment === "" ? document : resolve(document, fragment);
		visit(node, id, fragment);
	}
	return { defs: [...reachable].sort(compareCodeUnits), branches };
}

/** Runs the walk over each seed, recording what it reached and what it applied. */
function survey(seedList) {
	const { defs, branches } = constructs();
	const heldDefs = new Set();
	const heldBranches = new Set();
	const nodes = [];
	for (const [seedIndex, seed] of seedList.entries()) {
		const here = new Map();
		const previous = observe({
			enter(at, schema, value) {
				if (!here.has(at)) here.set(at, { schemas: [], keys: new Set() });
				here.get(at).schemas.push(schema);
				void value;
			},
			ref(key, at, holds) {
				if (holds) {
					heldDefs.add(key);
					if (!here.has(at)) here.set(at, { schemas: [], keys: new Set() });
					here.get(at).keys.add(key);
				}
			},
			branch(schema, holds) {
				if (holds && branches.has(schema))
					heldBranches.add(branches.get(schema));
			},
		});
		try {
			schemaSites(seed.bundle);
		} finally {
			observe(previous);
		}
		for (const [at, info] of here) {
			nodes.push({
				seedIndex,
				at,
				schemas: info.schemas,
				keys: [...info.keys],
			});
		}
	}
	const allBranches = [...new Set(branches.values())].sort(compareCodeUnits);
	return {
		defs,
		allBranches,
		missingDefs: defs.filter((key) => !heldDefs.has(key)),
		missingBranches: allBranches.filter((key) => !heldBranches.has(key)),
		nodes,
	};
}

/** The coverage the seeds give: how many constructs are reached, and which are not. */
export function coverage(seedList = seeds()) {
	const found = survey(seedList);
	return {
		defs: found.defs.length,
		defsReached: found.defs.length - found.missingDefs.length,
		missingDefs: found.missingDefs,
		branches: found.allBranches.length,
		branchesReached: found.allBranches.length - found.missingBranches.length,
		missingBranches: found.missingBranches,
	};
}

/* ------------------------------------------------------------ values ---- */

const GENERIC = [null, 1.5, "x", [], {}];
const BAD_STRINGS = [
	"",
	" ",
	"!",
	"A",
	"a/b",
	"ix://",
	"ix://a",
	"1.0",
	"x y",
	"\u0000",
];
const BAD_DATES = [
	"not-a-date",
	"2026-13-01T00:00:00Z",
	"2026-01-01T12:00:60Z",
	"2026-01-01T00:00:00",
	"2026-02-30T00:00:00Z",
	"2026-01-01 00:00:00Z",
	"2026-01-01T00:00:00+0100",
	"2026-01-01T00:00:00+01",
];
const typeOf = (value) =>
	value === null
		? "null"
		: Array.isArray(value)
			? "array"
			: Number.isInteger(value)
				? "integer"
				: typeof value;

/** Values the published schema at one node distinguishes from the seed value. */
function derived(schema, value) {
	const out = [];
	if (Array.isArray(schema.enum)) {
		out.push(
			...schema.enum
				.filter((entry) => canonical(entry) !== canonical(value))
				.slice(0, 2),
		);
		out.push("not-in-the-enumeration");
	}
	if ("const" in schema) {
		out.push(typeof schema.const === "string" ? `${schema.const}-other` : null);
	}
	if (typeof schema.minimum === "number") out.push(schema.minimum - 1);
	if (typeof schema.maximum === "number") out.push(schema.maximum + 1);
	if (typeof schema.minLength === "number" && schema.minLength > 0)
		out.push("");
	if (typeof schema.pattern === "string") {
		const pattern = new RegExp(schema.pattern, "u");
		out.push(...BAD_STRINGS.filter((text) => !pattern.test(text)).slice(0, 3));
	}
	if (schema.format === "date-time") out.push(...BAD_DATES);
	if (schema.minItems > 0) out.push([]);
	if (schema.uniqueItems === true && Array.isArray(value) && value.length > 0) {
		out.push([...value, structuredClone(value[0])]);
	}
	if (typeof schema.maxItems === "number" && Array.isArray(value)) {
		out.push([...value, ...Array(schema.maxItems + 1).fill(value[0] ?? "x")]);
	}
	const types = Array.isArray(schema.type)
		? schema.type
		: schema.type
			? [schema.type]
			: [];
	for (const candidate of [null, "x", 1.5, [], {}]) {
		if (
			types.length > 0 &&
			!types.includes(typeOf(candidate)) &&
			!(types.includes("number") && typeof candidate === "number")
		) {
			out.push(candidate);
		}
	}
	return out.filter(
		(entry) => !(typeof entry === "string" && entry.endsWith("\n")),
	);
}

function resolve(document, pointer) {
	let node = document;
	for (const token of pointer === "" ? [] : pointer.slice(1).split("/")) {
		node = node[token.replace(/~1/g, "/").replace(/~0/g, "~")];
	}
	return node;
}

/** The mutations of one node: replace it, drop it, or add a member to it. */
function mutationsOf(seed, node) {
	const value = resolve(seed.bundle, node.at);
	const choices = [];
	const seen = new Set();
	const push = (op) => {
		const key = canonical(op);
		if (!seen.has(key)) {
			seen.add(key);
			choices.push(op);
		}
	};
	for (const schema of node.schemas) {
		for (const entry of derived(schema, value)) {
			push({ op: "replace", path: node.at, value: entry });
		}
	}
	for (const entry of GENERIC) {
		if (canonical(entry) !== canonical(value))
			push({ op: "replace", path: node.at, value: entry });
	}
	if (isObject(value)) {
		push({ op: "add", path: `${node.at}/x-extra`, value: 1 });
		for (const key of Object.keys(value)) {
			push({ op: "remove", path: `${node.at}/${escapeToken(key)}` });
		}
	}
	if (Array.isArray(value) && value.length > 0) {
		push({ op: "remove", path: `${node.at}/${value.length - 1}` });
	}
	return choices.filter((op) => op.path !== "" || op.op !== "remove");
}

function patched(bundle, ops) {
	const result = structuredClone(bundle);
	let parent = result;
	for (const op of ops) {
		const tokens =
			op.path === ""
				? []
				: op.path
						.slice(1)
						.split("/")
						.map((token) => token.replace(/~1/g, "/").replace(/~0/g, "~"));
		if (tokens.length === 0) return op.value;
		parent = result;
		for (const token of tokens.slice(0, -1)) parent = parent[token];
		const last = tokens[tokens.length - 1];
		if (op.op === "remove") {
			if (Array.isArray(parent)) parent.splice(Number(last), 1);
			else delete parent[last];
		} else {
			parent[last] = structuredClone(op.value);
		}
	}
	return result;
}

const generalized = (pointer) => pointer.replace(/\/\d+(?=\/|$)/g, "/*");
const parentOf = (pointer) => pointer.slice(0, pointer.lastIndexOf("/"));

/** The bundles the seeds enumerate, each refused by the oracle. */
export function generate(seedList = seeds()) {
	const found = survey(seedList);
	const bundles = new Map();
	const add = (seedIndex, ops, tag) => {
		let bundle;
		try {
			bundle = patched(seedList[seedIndex].bundle, ops);
		} catch (error) {
			// A pair whose paths no longer resolve is skipped.
			if (error instanceof TypeError) return;
			throw error;
		}
		const key = canonical(bundle);
		// A bundle without an `ir` object is an INVALID_DOCUMENT, not a schema case.
		if (
			bundles.has(key) ||
			!isObject(bundle) ||
			!isObject(bundle.ir) ||
			valid(bundle)
		)
			return;
		bundles.set(key, {
			id: `S${String(bundles.size + 1).padStart(5, "0")}`,
			tag,
			seed: seedList[seedIndex].name,
			ops,
			bundle,
		});
	};
	const nodes = found.nodes
		.map((node) => ({
			...node,
			options: mutationsOf(seedList[node.seedIndex], node),
		}))
		.filter((node) => node.options.length > 0);
	// One instance of each (location pattern with array positions generalized,
	// value kind); the first seed and position to reach it.
	const kinds = new Set();
	for (const node of nodes) {
		for (const op of node.options) {
			const kind = canonical({ ...op, path: generalized(op.path) });
			if (kinds.has(kind)) continue;
			kinds.add(kind);
			add(node.seedIndex, [op], "single");
		}
	}
	// Pairs: two sites under one parent (an object's members), then two sites
	// under one grandparent. One instance of each shape of pair is a candidate;
	// a fixed stride over the candidates, in order, takes the declared count.
	const bySeed = Map.groupBy(
		nodes.filter((node) => node.at !== ""),
		(node) => node.seedIndex,
	);
	for (const [relation, { cap, width }] of Object.entries(PAIRS)) {
		const shapes = new Set();
		const candidates = [];
		for (const members of bySeed.values()) {
			for (const [i, first] of members.entries()) {
				for (const second of members.slice(i + 1)) {
					if (
						first.at.startsWith(`${second.at}/`) ||
						second.at.startsWith(`${first.at}/`)
					)
						continue;
					const near = parentOf(first.at) === parentOf(second.at);
					const far =
						!near &&
						parentOf(parentOf(first.at)) === parentOf(parentOf(second.at));
					if (relation === "siblings" ? !near : !far) continue;
					for (const a of first.options.slice(0, width)) {
						for (const b of second.options.slice(0, width)) {
							const shape = canonical([
								{ ...a, path: generalized(a.path) },
								{ ...b, path: generalized(b.path) },
							]);
							if (shapes.has(shape)) continue;
							shapes.add(shape);
							candidates.push({ seedIndex: first.seedIndex, ops: [a, b] });
						}
					}
				}
			}
		}
		for (let n = 0; n < Math.min(cap, candidates.length); n += 1) {
			const pick = candidates[Math.floor((n * candidates.length) / cap)];
			add(pick.seedIndex, pick.ops, relation);
		}
	}
	return [...bundles.values()];
}

/* ------------------------------------------------------------- run ---- */

/** Stages bundles the way the harness stages cases and runs one adapter. */
function runAdapter(adapter, generated) {
	const directory = mkdtempSync(join(tmpdir(), "schema-sites-"));
	try {
		mkdirSync(directory, { recursive: true });
		const index = [];
		for (const row of generated) {
			writeFileSync(
				join(directory, `${row.id}.json`),
				JSON.stringify({
					caseId: row.id,
					kind: "negative",
					contractVersion: "2.0.0",
					input: row.bundle,
				}),
			);
			index.push({ caseId: row.id, kind: "negative", path: `${row.id}.json` });
		}
		writeFileSync(
			join(directory, "index.json"),
			JSON.stringify({
				corpusVersion: "generated",
				depthLimit: 256,
				cases: index,
			}),
		);
		const stdout = execFileSync(
			adapter.command[0],
			[...adapter.command.slice(1), directory],
			{ cwd: ROOT, encoding: "utf8", maxBuffer: 1024 * 1024 * 1024 },
		);
		return new Map(JSON.parse(stdout).map((result) => [result.caseId, result]));
	} finally {
		rmSync(directory, { recursive: true, force: true });
	}
}

/**
 * Generates the bundles, asks each pointer-compatible adapter, and returns the
 * coverage, the counts and every bundle on which an adapter's pointers differ.
 */
export function run(options = {}) {
	const registry = JSON.parse(
		readFileSync(join(ROOT, "adapters", "registry.json"), "utf8"),
	);
	const seedList = seeds();
	const reached = coverage(seedList);
	const generated = [
		...tableBundles(),
		...dateBundles(),
		...generate(seedList),
	];
	const adapters = registry.adapters.filter(
		(adapter) =>
			adapter.pointerCompatible === true &&
			adapter.command &&
			!NOT_STAGED.has(adapter.id) &&
			(options.adapters === undefined || options.adapters.includes(adapter.id)),
	);
	const report = {
		seeds: seedList.length,
		coverage: reached,
		bundles: generated.length,
		adapters: {},
	};
	for (const adapter of adapters) {
		const results = runAdapter(adapter, generated);
		let agree = 0;
		const differ = [];
		for (const row of generated) {
			const result = results.get(row.id);
			const got = (result?.diagnostics ?? [])
				.filter((entry) => entry.diagnostic.code.endsWith(".SCHEMA_VIOLATION"))
				.map((entry) => entry.pointer)
				.sort(compareCodeUnits);
			const want = row.sites ?? sites(row.bundle);
			if (canonical(got) === canonical(want)) agree += 1;
			else
				differ.push({
					id: row.id,
					tag: row.tag,
					seed: row.seed,
					ops: row.ops,
					want,
					got,
				});
		}
		report.adapters[adapter.id] = { agree, differ };
	}
	return report;
}

if (import.meta.url === `file://${process.argv[1]}`) {
	const report = run({
		adapters: process.argv.slice(2).length ? process.argv.slice(2) : undefined,
	});
	const summary = {
		seeds: report.seeds,
		coverage: {
			defs: `${report.coverage.defsReached}/${report.coverage.defs}`,
			branches: `${report.coverage.branchesReached}/${report.coverage.branches}`,
			missingDefs: report.coverage.missingDefs,
			missingBranches: report.coverage.missingBranches,
		},
		bundles: report.bundles,
		adapters: Object.fromEntries(
			Object.entries(report.adapters).map(([id, row]) => [
				id,
				{ agree: row.agree, differ: row.differ.length },
			]),
		),
	};
	process.stdout.write(`${JSON.stringify(summary, null, "\t")}\n`);
	const failed =
		Object.values(report.adapters).some((row) => row.differ.length > 0) ||
		report.coverage.missingDefs.length > 0 ||
		report.coverage.missingBranches.length > 0;
	process.exitCode = failed ? 1 : 0;
}
