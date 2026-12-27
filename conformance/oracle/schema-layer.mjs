/**
 * The pinned JSON Schema 2020-12 layer of the oracle (issue #20, FR-036).
 *
 * A pinned validator decides whether a bundle satisfies the published schemas.
 * The sites a refusal reports come from this module's own walk of the schemas,
 * written from the contracts-v1 "Schema-violation sites" rule and not from the
 * validator's error list: every failing assertion fails at the location it
 * applies to, a failing combinator passes on its one selected branch, and a
 * location that is a strict prefix of another is dropped.
 */

import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import Ajv from "ajv/dist/2020.js";
import addFormats from "ajv-formats";

import {
	canonical,
	compareCodeUnits,
	escapeToken,
	isObject,
	resolvePointer,
} from "./json.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const PUBLISHED = join(HERE, "..", "..", "schema", "semantic", "v2");
const CONFORMANCE = join(HERE, "..", "schema");
const BASE = "https://schemas.agent-ix.org/filament-core-data/v2/";
const BUNDLE_SCHEMA =
	"https://schemas.agent-ix.org/filament-core-data/conformance/v1/input-bundle.schema.json";

/** The bundle member → published schema file the contract binds it to. */
export const MEMBER_SCHEMAS = {
	ir: "semantic-ir.schema.json",
	manifest: "package-manifest.schema.json",
	packageGraph: "package-graph.schema.json",
	profile: "profile.schema.json",
	consumerPolicy: "consumer-policy.schema.json",
};

/** Each entry of `mappings[]` is validated against the mapping schema. */
export const MAPPING_SCHEMA = "mapping.schema.json";

let cached;

/** Builds the validator once, from the published schemas and nothing else. */
export function validators() {
	if (cached) return cached;
	const ajv = new Ajv({ strict: false, allErrors: true });
	addFormats(ajv);
	// One grammar decides `date-time` for the validator and for the site walk.
	ajv.addFormat("date-time", isDateTime);
	for (const file of schemaFiles()) ajv.addSchema(readSchema(file));
	cached = ajv;
	return ajv;
}

function schemaFiles() {
	const files = [];
	for (const dir of [PUBLISHED, CONFORMANCE]) {
		for (const file of readdirSync(dir).sort(compareCodeUnits)) {
			if (file.endsWith(".schema.json")) files.push(join(dir, file));
		}
	}
	return files;
}

function readSchema(path) {
	return JSON.parse(readFileSync(path, "utf8"));
}

/** Validates one value against a schema `$id`, returning ajv errors or `[]`. */
export function validateAgainst(id, value) {
	const validate = validators().getSchema(id);
	if (!validate) throw new Error(`schema not registered: ${id}`);
	return validate(value) ? [] : [...(validate.errors ?? [])];
}

/** Validates against a current published schema by file name. */
export function validatePublished(file, value) {
	return validateAgainst(`${BASE}${file}`, value);
}

/** Validates against a conformance schema by file name. */
export function validateConformance(file, value) {
	return validateAgainst(
		`https://schemas.agent-ix.org/filament-core-data/conformance/v1/${file}`,
		value,
	);
}

/* ------------------------------------------------------- the site walk ---- */

const ANNOTATIONS = new Set([
	"$schema",
	"$id",
	"$comment",
	"$defs",
	"title",
	"description",
	"default",
	"examples",
	"deprecated",
]);
const ASSERTIONS = new Set([
	"type",
	"const",
	"enum",
	"minimum",
	"maximum",
	"minLength",
	"maxLength",
	"pattern",
	"format",
	"minItems",
	"maxItems",
	"uniqueItems",
	"required",
	"dependentRequired",
	"additionalProperties",
	"propertyNames",
	"properties",
	"items",
	"$ref",
	"allOf",
	"anyOf",
	"oneOf",
	"not",
	"if",
	"then",
	"else",
]);

let registry;

/** The published and conformance schemas, by `$id`. */
export function schemaRegistry() {
	if (registry) return registry;
	registry = new Map();
	for (const path of schemaFiles()) {
		const document = readSchema(path);
		registry.set(document.$id, document);
	}
	return registry;
}

/** A schema together with the `$id` its relative references resolve against. */
function scoped(schema, base) {
	return { schema, base };
}

let documents;
let observer;

/**
 * Installs a walk observer and returns the previous one. An observer may
 * define `enter(at, schema, value)`, called for every schema object applied to
 * a value; `ref(key, holds)`, called for every `$ref` followed, keyed by the
 * target's `$id` and fragment; and `branch(schema, holds)`, called for every
 * `anyOf` and `oneOf` branch. The test generator reads coverage through it.
 */
export function observe(next) {
	const previous = observer;
	observer = next;
	return previous;
}

function follow(ref, base) {
	const target = new URL(ref, base);
	const fragment = decodeURIComponent(target.hash.replace(/^#/, ""));
	target.hash = "";
	const id = target.href;
	const document = documents.get(id);
	if (document === undefined) throw new Error(`schema not registered: ${id}`);
	const schema =
		fragment === "" ? document : resolvePointer(document, fragment);
	if (schema === undefined) throw new Error(`unresolved reference: ${ref}`);
	return { ...scoped(schema, id), key: `${id}#${fragment}` };
}

const isNumber = (value) => typeof value === "number";

function typeHolds(name, value) {
	switch (name) {
		case "object":
			return isObject(value);
		case "array":
			return Array.isArray(value);
		case "string":
			return typeof value === "string";
		case "number":
			return isNumber(value);
		case "integer":
			return isNumber(value) && Number.isInteger(value);
		case "boolean":
			return typeof value === "boolean";
		case "null":
			return value === null;
		default:
			throw new Error(`unknown type: ${name}`);
	}
}

const DATE_TIME =
	/^(\d{4})-(\d{2})-(\d{2})[Tt](\d{2}):(\d{2}):(\d{2})(?:\.\d+)?(?:[Zz]|([+-])(\d{2}):(\d{2}))$/u;

/** RFC 3339 section 5.6 `date-time`. */
function isDateTime(text) {
	const match = DATE_TIME.exec(text);
	if (match === null) return false;
	const [year, month, day, hour, minute, second] = match
		.slice(1, 7)
		.map(Number);
	const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
	const days = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
	if (month < 1 || month > 12 || day < 1 || day > days[month - 1]) return false;
	if (hour > 23 || minute > 59 || second > 60) return false;
	let offset = 0;
	if (match[7] !== undefined) {
		const offsetHour = Number(match[8]);
		const offsetMinute = Number(match[9]);
		if (offsetHour > 23 || offsetMinute > 59) return false;
		offset = (match[7] === "-" ? -1 : 1) * (offsetHour * 60 + offsetMinute);
	}
	if (second === 60) {
		const utc = (((hour * 60 + minute - offset) % 1440) + 1440) % 1440;
		return utc === 23 * 60 + 59;
	}
	return true;
}

function formatHolds(name, value) {
	if (typeof value !== "string") return true;
	if (name === "date-time") return isDateTime(value);
	throw new Error(`unknown format: ${name}`);
}

const sameValue = (left, right) => canonical(left) === canonical(right);

/** True when the value breaks the assertion `keyword` of `schema`. */
function assertionFails(keyword, schema, value) {
	const argument = schema[keyword];
	switch (keyword) {
		case "type":
			return !(Array.isArray(argument) ? argument : [argument]).some((name) =>
				typeHolds(name, value),
			);
		case "const":
			return !sameValue(argument, value);
		case "enum":
			return !argument.some((entry) => sameValue(entry, value));
		case "minimum":
			return isNumber(value) && value < argument;
		case "maximum":
			return isNumber(value) && value > argument;
		case "minLength":
			return typeof value === "string" && [...value].length < argument;
		case "maxLength":
			return typeof value === "string" && [...value].length > argument;
		case "pattern":
			return (
				typeof value === "string" && !new RegExp(argument, "u").test(value)
			);
		case "format":
			return !formatHolds(argument, value);
		case "minItems":
			return Array.isArray(value) && value.length < argument;
		case "maxItems":
			return Array.isArray(value) && value.length > argument;
		case "uniqueItems":
			return (
				argument === true &&
				Array.isArray(value) &&
				new Set(value.map(canonical)).size !== value.length
			);
		case "required":
			return isObject(value) && argument.some((name) => !(name in value));
		case "dependentRequired":
			return (
				isObject(value) &&
				Object.entries(argument).some(
					([name, needs]) =>
						name in value && needs.some((need) => !(need in value)),
				)
			);
		default:
			throw new Error(`not an assertion: ${keyword}`);
	}
}

const LEAF_ASSERTIONS = [
	"type",
	"const",
	"enum",
	"minimum",
	"maximum",
	"minLength",
	"maxLength",
	"pattern",
	"format",
	"minItems",
	"maxItems",
	"uniqueItems",
	"required",
	"dependentRequired",
];

/**
 * True when a discriminating assertion of the branch fails: a `type`, `const`,
 * `enum` or `required` on the value, a `const` or `enum` on a member that is
 * present, or a nested `anyOf` or `oneOf` whose branches all have one failing.
 * Only assertions reached through `$ref` and `allOf` count.
 */
function discriminatorFails(entry, value, onMember = false) {
	const { schema, base } = entry;
	if (typeof schema === "boolean") return false;
	const direct = onMember
		? ["const", "enum"]
		: ["type", "const", "enum", "required"];
	for (const keyword of direct) {
		if (keyword in schema && assertionFails(keyword, schema, value))
			return true;
	}
	if (
		"$ref" in schema &&
		discriminatorFails(follow(schema.$ref, base), value, onMember)
	) {
		return true;
	}
	for (const part of schema.allOf ?? []) {
		if (discriminatorFails(scoped(part, base), value, onMember)) return true;
	}
	if (!onMember) {
		for (const keyword of ["anyOf", "oneOf"]) {
			const branches = schema[keyword];
			if (
				branches?.every((branch) =>
					discriminatorFails(scoped(branch, base), value),
				)
			) {
				return true;
			}
		}
		if (isObject(value) && isObject(schema.properties)) {
			for (const [name, member] of Object.entries(schema.properties)) {
				if (
					name in value &&
					discriminatorFails(scoped(member, base), value[name], true)
				) {
					return true;
				}
			}
		}
	}
	return false;
}

/**
 * Evaluates a schema on a value at `at`, returning the failure locations as a
 * map from location to the first failing keyword's text.
 */
function evaluate(entry, value, at, out) {
	const { schema, base } = entry;
	if (schema === true) return;
	if (schema === false) {
		note(out, at, "false schema");
		return;
	}
	observer?.enter?.(at, schema, value);
	for (const key of Object.keys(schema)) {
		if (
			!ANNOTATIONS.has(key) &&
			!ASSERTIONS.has(key) &&
			!key.startsWith("x-")
		) {
			throw new Error(`unsupported schema keyword: ${key}`);
		}
	}
	for (const keyword of LEAF_ASSERTIONS) {
		if (keyword in schema && assertionFails(keyword, schema, value)) {
			note(out, at, keyword);
		}
	}
	if (schema.additionalProperties === false && isObject(value)) {
		const known = schema.properties ?? {};
		if (Object.keys(value).some((name) => !(name in known))) {
			note(out, at, "additionalProperties");
		}
	}
	if ("propertyNames" in schema && isObject(value)) {
		for (const name of Object.keys(value)) {
			const inner = new Map();
			evaluate(scoped(schema.propertyNames, base), name, at, inner);
			if (inner.size > 0) note(out, at, "propertyNames");
		}
	}
	if (isObject(value)) {
		for (const [name, member] of Object.entries(schema.properties ?? {})) {
			if (name in value) {
				evaluate(
					scoped(member, base),
					value[name],
					`${at}/${escapeToken(name)}`,
					out,
				);
			}
		}
		const extra = schema.additionalProperties;
		if (isObject(extra) || extra === true) {
			for (const name of Object.keys(value)) {
				if (!(name in (schema.properties ?? {}))) {
					evaluate(
						scoped(extra, base),
						value[name],
						`${at}/${escapeToken(name)}`,
						out,
					);
				}
			}
		}
	}
	if (Array.isArray(value) && "items" in schema) {
		for (const [index, item] of value.entries()) {
			evaluate(scoped(schema.items, base), item, `${at}/${index}`, out);
		}
	}
	if ("$ref" in schema) {
		const target = follow(schema.$ref, base);
		if (observer?.ref) {
			const probe = new Map();
			evaluate(target, value, at, probe);
			observer.ref(target.key, at, probe.size === 0);
			for (const [location, text] of probe) note(out, location, text);
		} else {
			evaluate(target, value, at, out);
		}
	}
	for (const part of schema.allOf ?? []) {
		evaluate(scoped(part, base), value, at, out);
	}
	if ("if" in schema) {
		const probe = new Map();
		evaluate(scoped(schema.if, base), value, at, probe);
		const chosen = probe.size === 0 ? schema.then : schema.else;
		if (chosen !== undefined) evaluate(scoped(chosen, base), value, at, out);
	}
	if ("not" in schema) {
		const probe = new Map();
		evaluate(scoped(schema.not, base), value, at, probe);
		if (probe.size === 0) note(out, at, "not");
	}
	for (const keyword of ["anyOf", "oneOf"]) {
		if (keyword in schema)
			combinator(keyword, schema[keyword], entry, value, at, out);
	}
}

function note(out, at, keyword) {
	if (!out.has(at) || compareCodeUnits(keyword, out.get(at)) < 0)
		out.set(at, keyword);
}

function combinator(keyword, branches, entry, value, at, out) {
	const results = branches.map((branch) => {
		const found = new Map();
		evaluate(scoped(branch, entry.base), value, at, found);
		return found;
	});
	for (const [index, found] of results.entries()) {
		observer?.branch?.(branches[index], found.size === 0);
	}
	const holding = results.filter((found) => found.size === 0).length;
	if (keyword === "anyOf" ? holding > 0 : holding === 1) return;
	if (keyword === "oneOf" && holding > 1) {
		note(out, at, keyword);
		return;
	}
	const selected = branches
		.map((branch, index) => ({ branch, index }))
		.filter(
			({ branch }) => !discriminatorFails(scoped(branch, entry.base), value),
		);
	if (selected.length !== 1) {
		note(out, at, keyword);
		return;
	}
	for (const [location, text] of results[selected[0].index])
		note(out, location, text);
}

/**
 * The sites of a bundle against the bundle schema: the failure locations, less
 * every location that is a strict prefix of another, in code-unit order.
 */
export function schemaSites(bundle, schemas = schemaRegistry()) {
	documents = schemas;
	const found = new Map();
	evaluate(follow(BUNDLE_SCHEMA, BUNDLE_SCHEMA), bundle, "", found);
	const locations = [...found.keys()];
	return locations
		.filter(
			(path) =>
				!locations.some(
					(other) => other !== path && other.startsWith(`${path}/`),
				),
		)
		.sort(compareCodeUnits)
		.map((pointer) => ({
			pointer,
			message: `${found.get(pointer)}: schema violation`,
		}));
}

/** The construct meaning a Rational value type declares (FR-142). */
const VALUE_TYPE_MEANING = "filament.meaning.model.value-type/v1";

/** The construct meaning a population declares before any type uses it. */
const POPULATION_MEANING = "filament.meaning.model.population/v1";

/**
 * The construct rows (FR-142): a type or population whose `kind` names no
 * `constructs` entry is refused at its `kind`; a Rational scalar, and a
 * type-level `unit`, on a type whose entry has another meaning than the
 * value-type meaning is refused at the scalar and at the unit. A kind with no
 * entry has no meaning to check, so its kind row stands alone. A kind declared
 * twice is refused at the later entry's `kind`, and so is an entry no type or
 * population is of, unless it carries the population meaning.
 */
function constructRows(bundle) {
	const ir = isObject(bundle) ? bundle.ir : undefined;
	if (!isObject(ir)) return [];
	const meanings = new Map();
	const firstEntry = new Map();
	const rows = [];
	for (const [position, entry] of (Array.isArray(ir.constructs)
		? ir.constructs
		: []
	).entries()) {
		if (!isObject(entry) || !isObject(entry.kind)) continue;
		const key = canonical([entry.kind.module, entry.kind.name]);
		if (meanings.has(key)) {
			rows.push({
				pointer: `/ir/constructs/${position}/kind`,
				message: "construct: a kind is declared once",
			});
			continue;
		}
		meanings.set(
			key,
			isObject(entry.construct) ? entry.construct.meaning : undefined,
		);
		firstEntry.set(key, position);
	}
	const used = new Set();
	for (const list of ["types", "populations"]) {
		for (const [position, node] of (Array.isArray(ir[list])
			? ir[list]
			: []
		).entries()) {
			if (!isObject(node) || !isObject(node.kind)) continue;
			const at = `/ir/${list}/${position}`;
			const key = canonical([node.kind.module, node.kind.name]);
			used.add(key);
			if (!meanings.has(key)) {
				rows.push({
					pointer: `${at}/kind`,
					message: "construct: a kind names a constructs entry",
				});
			} else if (
				list === "types" &&
				node.scalar === "rational" &&
				meanings.get(key) !== VALUE_TYPE_MEANING
			) {
				rows.push({
					pointer: `${at}/scalar`,
					message:
						"construct: a Rational scalar requires a value-type construct",
				});
				if ("unit" in node) {
					rows.push({
						pointer: `${at}/unit`,
						message:
							"construct: a type-level unit requires a Rational value type",
					});
				}
			}
		}
	}
	for (const [key, position] of firstEntry) {
		if (!used.has(key) && meanings.get(key) !== POPULATION_MEANING) {
			rows.push({
				pointer: `/ir/constructs/${position}/kind`,
				message: "construct: no type or population is of that kind",
			});
		}
	}
	return rows;
}

/** The largest counter a reader holds exactly as a binary double: 2^53 - 1. */
const COUNTER_LIMIT = 2 ** 53 - 1;

/**
 * Where the contract places a counter (FR-144): a multiplicity's `lower` and
 * `upper`, a map bound's `lower` and `upper`, a source span's four positions,
 * and the operand of `minLength` and `maxLength`.
 */
const COUNTER_MEMBERS = [
	["semantic-ir.schema.json", "multiplicity", ["lower", "upper"]],
	["semantic-ir.schema.json", "mapBound", ["lower", "upper"]],
	[
		"common.schema.json",
		"sourceLocus",
		["startLine", "startColumn", "endLine", "endColumn"],
	],
];

/**
 * The schemas with an upper limit added at every counter. A counter above the
 * limit then fails the schema at that counter and nowhere else, because the
 * unpatched schemas hold; those locations are the counter rows.
 */
function counterSchemas() {
	const patched = new Map();
	for (const [id, document] of schemaRegistry()) {
		patched.set(id, structuredClone(document));
	}
	for (const [file, name, members] of COUNTER_MEMBERS) {
		const properties = patched.get(`${BASE}${file}`).$defs[name].properties;
		for (const member of members) properties[member].maximum = COUNTER_LIMIT;
	}
	const lengths = patched
		.get(`${BASE}semantic-ir.schema.json`)
		.$defs.constraint.oneOf.find((branch) =>
			branch.properties.keyword.enum?.includes("minLength"),
		);
	lengths.properties.operands.properties.value.maximum = COUNTER_LIMIT;
	return patched;
}

/** Cross-entry constraints that JSON Schema cannot express by itself. */
function packageGraphOrderErrors(graph) {
	const rows = [];
	const emit = (pointer, message) =>
		rows.push({ pointer, message: `order: ${message}` });
	const packages = graph.packages;
	if (
		packages.filter((entry) => entry.identity === graph.rootPackage).length !==
		1
	) {
		emit("/packageGraph/rootPackage", "root package must appear exactly once");
	}
	for (let i = 1; i < packages.length; i += 1) {
		if (compareCodeUnits(packages[i - 1].identity, packages[i].identity) >= 0) {
			emit(
				`/packageGraph/packages/${i}/identity`,
				"package identities must increase",
			);
		}
	}
	for (const [i, entry] of packages.entries()) {
		for (const name of ["imports", "exports"]) {
			for (let j = 1; j < entry[name].length; j += 1) {
				if (compareCodeUnits(entry[name][j - 1], entry[name][j]) >= 0) {
					emit(
						`/packageGraph/packages/${i}/${name}/${j}`,
						`${name} must increase by identity`,
					);
				}
			}
		}
	}
	return rows;
}

/**
 * Runs the schema layer over an input bundle.
 *
 * The pinned validator decides validity once, over the whole bundle. A refused
 * bundle yields its sites alone; the counter, construct and package graph `order` rows,
 * which JSON Schema cannot express, apply only to a bundle with no site. Returns
 * `[{ pointer, message }]` ordered by pointer.
 */
export function schemaDiagnostics(bundle) {
	const refused = validateAgainst(BUNDLE_SCHEMA, bundle).length > 0;
	const sites = schemaSites(bundle);
	if (refused !== sites.length > 0) {
		throw new Error(
			`the site walk and the pinned validator disagree: validator ${
				refused ? "refuses" : "admits"
			} the bundle, the walk finds ${sites.length} site(s)`,
		);
	}
	if (refused) return sites;
	const counters = schemaSites(bundle, counterSchemas()).map((row) => ({
		pointer: row.pointer,
		message: "counter: a counter is at most 9007199254740991",
	}));
	const order =
		isObject(bundle) && isObject(bundle.packageGraph)
			? packageGraphOrderErrors(bundle.packageGraph)
			: [];
	return [...counters, ...order, ...constructRows(bundle)].sort((left, right) =>
		compareCodeUnits(left.pointer, right.pointer),
	);
}
