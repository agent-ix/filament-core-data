/**
 * The seeded schema-site test (FR-037-AC-12).
 *
 * Traces: TC-2115; FR-037-AC-12.
 *
 * It mutates schema-valid bundles, states each refused bundle's sites with the
 * oracle's walk, runs every pointer-compatible adapter over the same bundles
 * through its registered command, and reports each bundle on which an adapter's
 * `SCHEMA_VIOLATION` pointers differ. Values come from the published schemas
 * (the neighbours of each enum and const, a string that breaks each pattern,
 * the bounds, an invalid date-time) beside a fixed pool of generic values.
 *
 * Seeds are the corpus bases, every schema-valid corpus input and the
 * reader-contract documents. A coverage gate fails when a `$def` reachable from
 * the bundle schema or a `anyOf`/`oneOf` branch of it has no valid instance in
 * the seeds, so a construct the seeds never build cannot go untested.
 *
 * The generator is deterministic: one PRNG, one seed, a fixed bound.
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

import {
	buildBefore,
	buildInput,
	listCases,
	loadBase,
	REPO_ROOT,
	ROOT,
} from "../corpus.mjs";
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

/** The seed of the one PRNG. */
export const SEED = 0x2291;

/** Bundles generated per schema construct, and bundles combining mutations. */
export const PER_CONSTRUCT = 10;
export const COMBINED = 300;

/**
 * Shapes the generator leaves out, each owned by a ticket that decides the
 * contract question first.
 */
export const EXCLUSIONS = [
	{
		ticket: "PLAT-2293",
		shape:
			"an integer of 2^53 or more, which the Rust IR reader refuses and the published schema admits",
	},
	{
		ticket: "PLAT-2294",
		shape:
			"a string that ends in a line feed, where the Python `$` also matches before the final line feed",
	},
];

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

/**
 * The date-time shapes an adapter's library refuses although they are valid.
 * `rfc3339-validator`, which `python-backend` uses, has no leap second and no
 * year 0000, so it refuses exactly those two shapes.
 */
const LIBRARY_REFUSES = {
	"python-backend": (text) =>
		/^0000-/u.test(text) ||
		/:60(?:\.\d+)?(?:[Zz]|[+-]\d{2}:\d{2})$/u.test(text),
};

const BUNDLE_SCHEMA =
	"https://schemas.agent-ix.org/filament-core-data/conformance/v1/input-bundle.schema.json";
const FIXTURES = join(
	REPO_ROOT,
	"fixtures",
	"semantic",
	"v1",
	"reader-contract",
);

/** A small deterministic PRNG (mulberry32). */
export function prng(seed) {
	let state = seed >>> 0;
	return () => {
		state = (state + 0x6d2b79f5) >>> 0;
		let t = state;
		t = Math.imul(t ^ (t >>> 15), t | 1);
		t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
		return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
	};
}

const sites = (bundle) => schemaSites(bundle).map((site) => site.pointer);

/**
 * The sites an adapter states for one generated bundle: the oracle's, plus each
 * `observedAt` the adapter's library refuses although it is valid.
 */
function sitesFor(adapterId, row) {
	const found = sites(row.bundle);
	const refuses = LIBRARY_REFUSES[adapterId];
	const occurrences = row.bundle?.ir?.occurrences;
	if (refuses === undefined || !Array.isArray(occurrences)) return found;
	const added = occurrences.flatMap((occurrence, position) =>
		typeof occurrence?.observedAt === "string" && refuses(occurrence.observedAt)
			? [`/ir/occurrences/${position}/observedAt`]
			: [],
	);
	const all = [...new Set([...found, ...added])];
	return all
		.filter(
			(path) =>
				!all.some((other) => other !== path && other.startsWith(`${path}/`)),
		)
		.sort(compareCodeUnits);
}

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

/** The rows of the shared table as bundles with the sites the table states. */
export function tableBundles() {
	const table = JSON.parse(
		readFileSync(join(FIXTURES, "schema-sites.json"), "utf8"),
	);
	return table.rows.map((row) => {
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

/** Every schema-valid bundle the corpus and the reader-contract fixtures hold. */
export function seeds() {
	const found = new Map();
	const take = (name, bundle) => {
		if (isObject(bundle) && valid(bundle))
			found.set(canonical(bundle), { name, bundle });
	};
	for (const id of ["core-2-0", "package-2-0", "minimal-2-0"]) {
		take(`base:${id}`, loadBase(id));
	}
	for (const entry of listCases()) {
		take(`case:${entry.id}`, buildInput(entry));
		if (entry.kind === "compatibility") {
			take(`case:${entry.id}:before`, buildBefore(entry));
		}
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
	for (const [i, bundle] of readSeedBundles().entries()) {
		take(`seeds:${i}`, bundle);
	}
	return [...found.values()];
}

/** Valid bundles authored to reach constructs no corpus input builds. */
function readSeedBundles() {
	const path = join(FIXTURES, "schema-seeds.json");
	return JSON.parse(readFileSync(path, "utf8")).bundles;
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

const GENERIC = [null, true, -1, 1.5, "", "x", [], {}];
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
const LIMIT = 2 ** 53;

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
		out.push(...BAD_STRINGS.filter((text) => !pattern.test(text)));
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
	for (const candidate of [null, true, "x", 1.5, [], {}]) {
		if (
			types.length > 0 &&
			!types.includes(typeOf(candidate)) &&
			!(types.includes("number") && typeof candidate === "number")
		) {
			out.push(candidate);
		}
	}
	return out.filter(
		(entry) =>
			!(typeof entry === "number" && Math.abs(entry) >= LIMIT) &&
			!(typeof entry === "string" && entry.endsWith("\n")),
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

/** The bundles the seeds produce under one PRNG seed, each refused by the oracle. */
export function generate(seedList = seeds(), seed = SEED) {
	const random = prng(seed);
	const shuffle = (list) => {
		const copy = [...list];
		for (let i = copy.length - 1; i > 0; i -= 1) {
			const j = Math.floor(random() * (i + 1));
			[copy[i], copy[j]] = [copy[j], copy[i]];
		}
		return copy;
	};
	const found = survey(seedList);
	const bundles = new Map();
	const add = (seedIndex, ops, tag) => {
		const bundle = patched(seedList[seedIndex].bundle, ops);
		const key = canonical(bundle);
		// A bundle without an `ir` object is an INVALID_DOCUMENT, not a schema case.
		if (bundles.has(key) || !isObject(bundle.ir) || valid(bundle)) return;
		bundles.set(key, {
			id: `S${String(bundles.size + 1).padStart(5, "0")}`,
			tag,
			seed: seedList[seedIndex].name,
			ops,
			bundle,
		});
	};
	const byKey = new Map();
	for (const node of found.nodes) {
		for (const key of node.keys) {
			if (!byKey.has(key)) byKey.set(key, []);
			byKey.get(key).push(node);
		}
	}
	for (const key of [...byKey.keys()].sort(compareCodeUnits)) {
		const nodes = shuffle(byKey.get(key));
		let taken = 0;
		for (const node of nodes) {
			if (taken >= PER_CONSTRUCT) break;
			const options = shuffle(mutationsOf(seedList[node.seedIndex], node));
			if (options.length === 0) continue;
			add(node.seedIndex, [options[0]], key);
			taken += 1;
		}
	}
	const pool = found.nodes.filter((node) => node.at !== "");
	for (let i = 0; i < COMBINED && pool.length > 0; i += 1) {
		const first = pool[Math.floor(random() * pool.length)];
		const mates = pool.filter(
			(node) =>
				node.seedIndex === first.seedIndex &&
				node.at !== first.at &&
				!node.at.startsWith(`${first.at}/`) &&
				!first.at.startsWith(`${node.at}/`),
		);
		const ops = [shuffle(mutationsOf(seedList[first.seedIndex], first))[0]];
		const count = 1 + Math.floor(random() * 2);
		for (const mate of shuffle(mates).slice(0, count)) {
			const options = shuffle(mutationsOf(seedList[mate.seedIndex], mate));
			if (options.length > 0) ops.push(options[0]);
		}
		if (ops.every((op) => op !== undefined)) {
			// Later paths may sit under a removed or replaced earlier one.
			try {
				add(first.seedIndex, ops, "combined");
			} catch (error) {
				// A combination whose paths no longer resolve is skipped.
				if (!(error instanceof TypeError)) throw error;
			}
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
		...generate(seedList, options.seed ?? SEED),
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
			const want = sitesFor(adapter.id, row);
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
