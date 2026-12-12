/** JSON Schema 2020-12 generation backend (FR-100). */
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import {
	constructFeatures,
	constructOf,
	inheritedNameCollisions,
	isAliasShaped,
	isEnumerationShaped,
	isInstanceless,
	isRecordShaped,
	populationsOf,
	renderingView,
	typeIndex,
	unenforcedMemberAdvisories,
} from "../../constructs.mjs";
import { DIAGNOSTIC_CODES, diagnostic } from "../../diagnostics.mjs";
import { admissionDiagnostics } from "../admission-diagnostics.mjs";
import {
	admitIr,
	checkAdmissionResourceLimit,
	SCHEMA_FILES,
} from "../typescript-v1/admit.mjs";

export const identity = "ix://agent-ix/filament-core-data/backend/json-schema";
const DRAFT = "https://json-schema.org/draft/2020-12/schema";
const REPO_ROOT = resolve(
	dirname(fileURLToPath(import.meta.url)),
	"..",
	"..",
	"..",
	"..",
);
const FLOAT32_MAX = 3.4028234663852886e38;
const FLOAT32_MIN_SUBNORMAL = 2 ** -149;

// JSON Schema compares binary64 values directly, while FR-144 compares a
// float32 subject after rounding the instance to binary32. Use the midpoint
// between adjacent binary32 values as the schema boundary.
function nextFloat32(value, direction) {
	if (value === 0)
		return direction < 0 ? -FLOAT32_MIN_SUBNORMAL : FLOAT32_MIN_SUBNORMAL;
	const view = new DataView(new ArrayBuffer(4));
	view.setFloat32(0, value);
	let bits = view.getUint32(0);
	if (direction < 0 === value > 0) bits -= 1;
	else bits += 1;
	view.setUint32(0, bits);
	return view.getFloat32(0);
}

function float32Boundary(value, side) {
	const rounded = Math.fround(value);
	const previous = nextFloat32(rounded, -1);
	const next = nextFloat32(rounded, 1);
	if (side === "min") {
		if (Number.isFinite(previous)) return (previous + rounded) / 2;
		const towardFinite = next;
		return rounded - (towardFinite - rounded) / 2;
	}
	if (Number.isFinite(next)) return (rounded + next) / 2;
	// The next value after binary32 MAX is infinity; use the overflow midpoint.
	return rounded + (rounded - previous) / 2;
}

function sameFloat32(left, right) {
	return left === right || (Object.is(left, -0) && Object.is(right, 0));
}

/** The exact binary64 preimage boundary for one Float32 comparison. */
function float32Preimage(value, keyword) {
	const rounded = Math.fround(Number(value));
	const lower = keyword === "min" || keyword === "exclusiveMin";
	const accepted = lower
		? keyword === "min"
			? rounded
			: nextFloat32(rounded, 1)
		: keyword === "max"
			? rounded
			: nextFloat32(rounded, -1);
	if (!Number.isFinite(accepted)) return undefined;
	const boundary = float32Boundary(
		lower
			? keyword === "min"
				? rounded
				: accepted
			: keyword === "max"
				? rounded
				: accepted,
		lower ? "min" : "max",
	);
	return {
		keyword: lower
			? sameFloat32(Math.fround(boundary), accepted)
				? "minimum"
				: "exclusiveMinimum"
			: sameFloat32(Math.fround(boundary), accepted)
				? "maximum"
				: "exclusiveMaximum",
		value: boundary,
	};
}

function applyFloat32Constraint(schema, keyword, value) {
	const boundary = float32Preimage(value, keyword);
	if (boundary === undefined) {
		schema.not = {};
		return;
	}
	const lower =
		boundary.keyword === "minimum" || boundary.keyword === "exclusiveMinimum";
	const inclusiveKey = lower ? "minimum" : "maximum";
	const exclusiveKey = lower ? "exclusiveMinimum" : "exclusiveMaximum";
	const currentInclusive = schema[inclusiveKey];
	const currentExclusive = schema[exclusiveKey];
	const current =
		currentInclusive !== undefined
			? { value: currentInclusive, exclusive: false }
			: currentExclusive !== undefined
				? { value: currentExclusive, exclusive: true }
				: undefined;
	const stronger =
		current === undefined ||
		(lower
			? boundary.value > current.value ||
				(boundary.value === current.value &&
					boundary.keyword === exclusiveKey &&
					!current.exclusive)
			: boundary.value < current.value ||
				(boundary.value === current.value &&
					boundary.keyword === exclusiveKey &&
					!current.exclusive));
	if (!stronger) return;
	delete schema[inclusiveKey];
	delete schema[exclusiveKey];
	schema[boundary.keyword] = boundary.value;
}

function float32EnumSchema(values) {
	const anyOf = [];
	for (const value of values ?? []) {
		if (typeof value !== "number" || !Number.isFinite(value)) continue;
		const branch = { type: "number" };
		applyFloat32Constraint(branch, "min", value);
		applyFloat32Constraint(branch, "max", value);
		anyOf.push(branch);
	}
	return anyOf;
}

// A binary32 scalar accepts exactly the finite binary64 values whose rounded
// value is finite.  The two overflow midpoints are therefore strict bounds;
// inclusive minimum/maximum would admit the midpoint that rounds to infinity.
const FLOAT32_MINIMUM = float32Boundary(-FLOAT32_MAX, "min");
const FLOAT32_MAXIMUM = float32Boundary(FLOAT32_MAX, "max");

const scalarSchema = Object.freeze({
	boolean: { type: "boolean" },
	integer: {
		type: "integer",
		minimum: -(2 ** 53 - 1),
		maximum: 2 ** 53 - 1,
	},
	number: { type: "number" },
	float32: {
		type: "number",
		exclusiveMinimum: FLOAT32_MINIMUM,
		exclusiveMaximum: FLOAT32_MAXIMUM,
	},
	float64: { type: "number" },
	decimal: { type: "string", pattern: "^-?(0|[1-9][0-9]*)(\\.[0-9]+)?$" },
	string: { type: "string" },
	bytes: { type: "string", contentEncoding: "base64" },
	date: { type: "string", format: "date" },
	datetime: { type: "string", format: "date-time" },
	duration: { type: "string", format: "duration" },
	uuid: { type: "string", format: "uuid" },
});
const FORMAT_MAP = Object.freeze({
	"agent-ix:uuid": "uuid",
	"agent-ix:date": "date",
	"agent-ix:date-time": "date-time",
	"agent-ix:duration": "duration",
	"agent-ix:email": "email",
	"agent-ix:uri": "uri",
	"iana:email": "email",
	"iana:uri": "uri",
	date: "date",
	"date-time": "date-time",
	duration: "duration",
	uuid: "uuid",
	email: "email",
	uri: "uri",
});

/**
 * A schema's file name: the definition's declared `displayName`, else the last
 * segment of its identity. The identity's last segment is an artifact id for a
 * lifted document, so the declared name is what a consumer looks the file up by.
 */
function nameOf(type) {
	const declared =
		typeof type.displayName === "string" && type.displayName.length > 0
			? type.displayName
			: String(type.identity).split("/").at(-1);
	return declared.replace(/[^A-Za-z0-9._-]/g, "-");
}
/**
 * Every emitted file name two sources claim, compared case-insensitively
 * because a case-insensitive file system holds `Status.json` and
 * `status.json` as one file: two definitions deriving one name, or a
 * definition deriving the `index.json` the backend writes itself.
 */
function fileNameCollisions(definitions) {
	const claims = new Map();
	for (const type of [...definitions].sort(byIdentity)) {
		const path = `${nameOf(type)}.json`;
		const key = path.toLowerCase();
		const claim = claims.get(key) ?? { paths: [], identities: [] };
		if (!claim.paths.includes(path)) claim.paths.push(path);
		claim.identities.push(String(type.identity));
		claims.set(key, claim);
	}
	return [...claims.entries()]
		.filter(
			([key, claim]) => key === "index.json" || claim.identities.length > 1,
		)
		.map(([key, claim]) => ({
			key,
			paths: claim.paths.sort(),
			identities: claim.identities,
			reserved: key === "index.json",
		}))
		.sort((left, right) =>
			left.key < right.key ? -1 : left.key > right.key ? 1 : 0,
		);
}
/** The refusal message for one file-name collision. */
function collisionMessage({ paths, identities, reserved }) {
	const named = paths.join(" and ");
	return reserved
		? `${named}: JSON Schema backend derives a file name for ${identities.join(" and ")} that collides with the backend's index.json`
		: `${named}: JSON Schema backend derives one file name, compared case-insensitively, for ${identities.join(" and ")}`;
}
function byIdentity(left, right) {
	const a = String(left.identity);
	const b = String(right.identity);
	return a < b ? -1 : a > b ? 1 : 0;
}
function byName(left, right) {
	const a = String(left.name ?? left.identity);
	const b = String(right.name ?? right.identity);
	return a < b ? -1 : a > b ? 1 : 0;
}
function schemaId(ir, type) {
	return `https://agent-ix.dev/schema/${ir.package.identity}/${nameOf(type)}.json`;
}
/**
 * A native value type reference (gap 1 of FCD #199/#200): `ix://filament/native/<Name>`
 * names a kernel scalar and declares no node, over the closed set below.
 */
const NATIVE_PREFIX = "ix://filament/native/";
const NATIVE_SCALARS = Object.freeze({
	UUID: "uuid",
	Boolean: "boolean",
	Integer: "integer",
	Decimal: "decimal",
	Float32: "float32",
	Float64: "float64",
	String: "string",
	Timestamp: "datetime",
	Duration: "duration",
	Bytes: "bytes",
	JsonObject: "any",
});

const SAFE_INTEGER = 2n ** 53n - 1n;

function unsignedAtMost(max) {
	if (max < 0n) return "(?!)";
	const text = max.toString();
	const parts = ["0"];
	for (let length = 1; length < text.length; length += 1)
		parts.push(`[1-9][0-9]{${length - 1}}`);
	for (let position = 0; position < text.length; position += 1) {
		const digit = Number(text[position]);
		if (digit === 0) continue;
		const range = position === 0 ? `[1-${digit - 1}]` : `[0-${digit - 1}]`;
		if (digit > 1 || position > 0)
			parts.push(
				`${text.slice(0, position)}${range}[0-9]{${text.length - position - 1}}`,
			);
	}
	parts.push(text);
	return `(?:${parts.join("|")})`;
}

function integerPattern(lower, upper) {
	const alternatives = [];
	if (lower < 0n) {
		const maxAbs = -lower;
		const minAbs = upper < 0n ? -upper : 1n;
		const bounded = unsignedAtMost(maxAbs);
		const excluded = unsignedAtMost(minAbs - 1n);
		alternatives.push(`-(?!${excluded}$)${bounded}`);
	}
	if (upper >= 0n) {
		const positive = unsignedAtMost(upper);
		const excluded = lower > 0n ? unsignedAtMost(lower - 1n) : undefined;
		alternatives.push(
			excluded === undefined ? positive : `(?!(?:${excluded})$)${positive}`,
		);
	}
	return `^(?:${alternatives.join("|")})$`;
}

function integerRange(constraints) {
	let lower = -SAFE_INTEGER;
	let upper = SAFE_INTEGER;
	let lowerExplicit = false;
	let upperExplicit = false;
	for (const one of constraints ?? []) {
		const value = one?.operands?.value;
		if (typeof value !== "string" || !/^(0|-?[1-9][0-9]*)$/.test(value))
			continue;
		const parsed = BigInt(value);
		if (one.keyword === "min") {
			lower = lowerExplicit && lower > parsed ? lower : parsed;
			lowerExplicit = true;
		}
		if (one.keyword === "exclusiveMin") {
			const effective = parsed + 1n;
			lower = lowerExplicit && lower > effective ? lower : effective;
			lowerExplicit = true;
		}
		if (one.keyword === "max") {
			upper = upperExplicit && upper < parsed ? upper : parsed;
			upperExplicit = true;
		}
		if (one.keyword === "exclusiveMax") {
			const effective = parsed - 1n;
			upper = upperExplicit && upper < effective ? upper : effective;
			upperExplicit = true;
		}
	}
	return { lower, upper };
}

function integerSchema(constraints) {
	const { lower, upper } = integerRange(constraints);
	if (lower >= -SAFE_INTEGER && upper <= SAFE_INTEGER)
		return { type: "integer", minimum: Number(lower), maximum: Number(upper) };
	return { type: "string", pattern: integerPattern(lower, upper) };
}
function decimalSchema(policy) {
	const precision = Number(policy?.precision);
	const scale = Number(policy?.scale);
	if (!Number.isInteger(precision) || !Number.isInteger(scale))
		return { type: "string" };
	const integerDigits = precision - scale;
	if (integerDigits < 0 || scale < 0) return { type: "string" };
	const integer =
		integerDigits === 0 ? "0" : `(?:0|[1-9][0-9]{0,${integerDigits - 1}})`;
	const fraction = scale > 0 ? `(?:\\.[0-9]{1,${scale}})?` : "";
	const negativeInteger =
		integerDigits === 0 ? "" : `[1-9][0-9]{0,${integerDigits - 1}}`;
	const negativeFraction =
		scale > 0 ? `0\\.(?=[0-9]*[1-9])[0-9]{1,${scale}}` : "";
	const negative = [
		negativeInteger && `${negativeInteger}${fraction}`,
		negativeFraction,
	].filter(Boolean);
	return {
		type: "string",
		pattern: `^(?:${integer}${fraction}|-(?:${negative.join("|")}))$`,
	};
}
function nativeScalar(id) {
	if (typeof id !== "string" || !id.startsWith(NATIVE_PREFIX)) return undefined;
	return NATIVE_SCALARS[id.slice(NATIVE_PREFIX.length)];
}
function ref(types, id) {
	const native = nativeScalar(id);
	if (native !== undefined) return { ...(scalarSchema[native] ?? {}) };
	const target = types.get(id);
	return target ? { $ref: `./${nameOf(target)}.json` } : {};
}
function decimalEnumPattern(values, policy) {
	const scale = Number.isInteger(Number(policy?.scale))
		? Number(policy.scale)
		: 38;
	const patterns = [];
	for (const value of values ?? []) {
		if (typeof value !== "string") continue;
		const match = value.match(/^(-?)(0|[1-9][0-9]*)(?:\.([0-9]+))?$/);
		if (!match) continue;
		const [, sign, whole, rawFraction = ""] = match;
		const fraction = rawFraction.replace(/0+$/, "");
		if (sign === "-" && whole === "0" && fraction.length === 0) continue;
		if (fraction.length > scale) continue;
		const trailing = scale - fraction.length;
		const fractionPattern = fraction
			? `\\.${fraction}0{0,${trailing}}`
			: trailing > 0
				? `(?:\\.0{1,${trailing}})?`
				: "";
		patterns.push(`${sign === "-" ? "-" : ""}${whole}${fractionPattern}`);
	}
	return patterns.length > 0 ? `^(?:${patterns.join("|")})$` : undefined;
}
function constraint(schema, one, subject, decimalPolicy) {
	const value = one?.operands?.value;
	const key = one?.keyword;
	const table = {
		min: "minimum",
		max: "maximum",
		exclusiveMin: "exclusiveMinimum",
		exclusiveMax: "exclusiveMaximum",
		minLength: "minLength",
		maxLength: "maxLength",
	};
	if (key === "nonEmpty") {
		if (subject?.kind === "sequence") schema.minItems ??= 1;
		else if (subject?.kind === "map") schema.minProperties ??= 1;
		else schema.minLength ??= 1;
	} else if (key === "unique") schema.uniqueItems = true;
	else if (key === "enumValues") {
		if (subject?.scalar === "float32") {
			const branches = float32EnumSchema(one.operands.values);
			if (branches.length > 0) {
				schema.anyOf = branches;
				delete schema.enum;
			}
		}
		const pattern =
			subject?.scalar === "decimal"
				? decimalEnumPattern(one.operands.values, decimalPolicy)
				: undefined;
		if (subject?.scalar === "float32") return schema;
		if (pattern !== undefined) schema.pattern = pattern;
		else if (subject?.scalar === "integer")
			schema.enum =
				schema.type === "integer"
					? one.operands.values.map((entry) => Number(entry))
					: one.operands.values;
		else schema.enum = one.operands.values;
	} else if (key === "pattern") schema.pattern = one.operands.regex;
	else if (key === "format") schema.format = FORMAT_MAP[one.operands.name];
	else if (
		table[key] &&
		value !== undefined &&
		!(
			subject?.scalar === "integer" &&
			["min", "max", "exclusiveMin", "exclusiveMax"].includes(key)
		)
	) {
		if (subject?.scalar === "float32") {
			applyFloat32Constraint(schema, key, value);
			return schema;
		}
		schema[table[key]] =
			key === "minLength" || key === "maxLength"
				? value
				: subject?.scalar === "float32"
					? float32Boundary(
							Number(value),
							key === "min" || key === "exclusiveMax" ? "min" : "max",
						)
					: Number(value);
	}
	return schema;
}

function decimalScalar(types, identity, seen = new Set()) {
	if (identity === "ix://filament/native/Decimal") return "decimal";
	if (typeof identity !== "string" || seen.has(identity)) return undefined;
	seen.add(identity);
	const type = types.get(identity);
	if (type?.kind === "scalar") return type.scalar;
	if (isAliasShaped(type) || type?.kind === "reference")
		return decimalScalar(types, type.target, seen);
	return undefined;
}

/**
 * The schema of an alias: the scalar it resolves to, stated inline with the
 * constraints of every alias and scalar on the way, so a consumer that reads
 * one document sees a value of that scalar and not an empty object. An alias
 * of anything else is the reference to its target.
 */
function aliasOfScalarSchema(types, type) {
	const scalar = decimalScalar(types, type.identity);
	// The exact numeric scalars carry policies of their own (FR-144) and keep
	// their reference.
	if (
		scalar === undefined ||
		scalar === "decimal" ||
		scalarSchema[scalar] === undefined
	)
		return { allOf: [ref(types, type.target)] };
	const schema = { ...scalarSchema[scalar] };
	const seen = new Set([type.identity]);
	let ancestor = types.get(type.target);
	while (ancestor !== undefined && !seen.has(ancestor.identity)) {
		seen.add(ancestor.identity);
		for (const one of ancestor.constraints ?? [])
			constraint(schema, one, { ...ancestor, scalar });
		ancestor = isAliasShaped(ancestor) ? types.get(ancestor.target) : undefined;
	}
	return schema;
}

function integerScalar(types, identity, seen = new Set()) {
	if (identity === "ix://filament/native/Integer") return "integer";
	if (typeof identity !== "string" || seen.has(identity)) return undefined;
	seen.add(identity);
	const type = types.get(identity);
	if (type?.kind === "scalar")
		return type.scalar === "integer" ? "integer" : undefined;
	if (isAliasShaped(type) || type?.kind === "reference")
		return integerScalar(types, type.target, seen);
	return undefined;
}

function integerConstraints(types, identity, seen = new Set()) {
	if (typeof identity !== "string" || seen.has(identity)) return [];
	seen.add(identity);
	const type = types.get(identity);
	if (!type) return [];
	const own = [...(type.constraints ?? [])];
	return isAliasShaped(type) || type.kind === "reference"
		? [...integerConstraints(types, type.target, seen), ...own]
		: own;
}
function decimalPolicy(types, identity, seen = new Set()) {
	if (typeof identity !== "string" || seen.has(identity)) return undefined;
	seen.add(identity);
	const type = types.get(identity);
	if (
		type?.decimal !== undefined &&
		decimalScalar(types, identity) === "decimal"
	)
		return type.decimal;
	if (type?.kind === "scalar")
		return type.scalar === "decimal" ? type.decimal : undefined;
	if (isAliasShaped(type) || type?.kind === "reference")
		return decimalPolicy(types, type.target, seen);
	return undefined;
}

function decimalLosses(ir, types) {
	const losses = [];
	const boundKeywords = new Set(["min", "max", "exclusiveMin", "exclusiveMax"]);
	const lossFor = (identity, keyword) => {
		if (boundKeywords.has(keyword))
			losses.push({
				code: DIAGNOSTIC_CODES.UNDECLARED_LOSS,
				blocking: true,
				message: `JSON Schema cannot enforce decimal ${keyword} on ${identity}`,
			});
	};
	for (const type of ir.types ?? []) {
		if (
			type.kind === "sequence" &&
			decimalScalar(types, type.items) === "decimal" &&
			(type.multiplicity?.unique === true ||
				(type.constraints ?? []).some((one) => one.keyword === "unique"))
		)
			losses.push({
				code: DIAGNOSTIC_CODES.UNDECLARED_LOSS,
				blocking: true,
				message: `JSON Schema cannot enforce decimal uniqueness on ${type.identity}`,
			});
		if (decimalScalar(types, type.identity) === "decimal")
			for (const one of type.constraints ?? [])
				lossFor(type.identity, one.keyword);
		for (const field of type.fields ?? []) {
			if (
				field.multiplicity?.unique &&
				decimalScalar(types, field.typeRef) === "decimal"
			)
				losses.push({
					code: DIAGNOSTIC_CODES.UNDECLARED_LOSS,
					blocking: true,
					message: `JSON Schema cannot enforce decimal uniqueness on ${field.identity}`,
				});
			if (decimalScalar(types, field.typeRef) === "decimal")
				for (const one of field.constraints ?? [])
					lossFor(field.identity, one.keyword);
		}
	}
	return losses;
}
function annotated(schema, node) {
	schema["x-agent-ix-semantic-id"] = node.identity;
	if (node.unknownPolicy)
		schema["x-agent-ix-unknown-policy"] = node.unknownPolicy;
	if (node.roles?.length) schema["x-agent-ix-roles"] = node.roles;
	if (node.origin) schema["x-agent-ix-origin"] = node.origin;
	if (node.unit) schema["x-agent-ix-unit"] = node.unit;
	if (node.relationships?.length)
		schema["x-agent-ix-relationships"] = node.relationships;
	if (node.operations?.length)
		schema["x-agent-ix-operations"] = node.operations;
	if (node.clauses?.length) schema["x-agent-ix-clauses"] = node.clauses;
	if (node.occurrences?.length)
		schema["x-agent-ix-occurrences"] = node.occurrences;
	if (node.extensions?.length)
		schema["x-agent-ix-extensions"] = node.extensions;
	if (node.subsets?.length) schema["x-agent-ix-subsets"] = node.subsets;
	if (typeof node.redefines === "string")
		schema["x-agent-ix-redefines"] = node.redefines;
	if (node.constraints?.length)
		schema["x-agent-ix-constraints"] = node.constraints;
	return schema;
}
function fieldSchema(field, types) {
	let schema = ref(types, field.typeRef);
	if (field.decimal) schema = decimalSchema(field.decimal);
	const inheritedIntegerConstraints =
		integerScalar(types, field.typeRef) === "integer"
			? integerConstraints(types, field.typeRef)
			: [];
	// An authored alias a field references may itself declare constraints
	// (gap 1 of FCD #199/#200: a field's own constraints are now inline on the
	// field, below, with no synthetic alias minted for them, but an authored
	// alias is still its own node and may carry constraints of its own). Keep
	// those beside the reference: a bare sibling reference would erase the
	// constraint at the API boundary this backend exists to enforce.
	let target = types.get(field.typeRef);
	if (isAliasShaped(target) && (target.constraints ?? []).length > 0)
		schema = { allOf: [schema] };
	const effectiveDecimalPolicy =
		field.decimal ?? decimalPolicy(types, field.typeRef);
	const seen = new Set();
	while (isAliasShaped(target) && !seen.has(target.identity)) {
		seen.add(target.identity);
		for (const one of target.constraints ?? [])
			constraint(
				schema,
				one,
				decimalScalar(types, field.typeRef)
					? { ...target, scalar: decimalScalar(types, field.typeRef) }
					: target,
				effectiveDecimalPolicy,
			);
		target = types.get(target.target);
	}
	const fieldSubject =
		integerScalar(types, field.typeRef) === "integer"
			? { ...(target ?? {}), scalar: "integer" }
			: decimalScalar(types, field.typeRef) === "decimal"
				? { ...(target ?? {}), scalar: "decimal" }
				: nativeScalar(field.typeRef) !== undefined
					? { ...(target ?? {}), scalar: nativeScalar(field.typeRef) }
					: target;
	if (
		integerScalar(types, field.typeRef) === "integer" &&
		(inheritedIntegerConstraints.length > 0 ||
			(field.constraints ?? []).some((one) =>
				["min", "max", "exclusiveMin", "exclusiveMax"].includes(one.keyword),
			))
	) {
		const integer = integerSchema([
			...inheritedIntegerConstraints,
			...(field.constraints ?? []),
		]);
		schema = schema.enum
			? {
					...integer,
					enum:
						integer.type === "integer"
							? schema.enum.map((entry) => Number(entry))
							: schema.enum,
				}
			: integer;
	}
	for (const one of field.constraints ?? [])
		constraint(schema, one, fieldSubject, effectiveDecimalPolicy);
	if (
		field.multiplicity &&
		(field.multiplicity.upper === undefined || field.multiplicity.upper > 1)
	) {
		schema = { type: "array", items: schema };
		if (field.multiplicity.lower > 0)
			schema.minItems = field.multiplicity.lower;
		if (field.multiplicity.upper !== undefined)
			schema.maxItems = field.multiplicity.upper;
		if (field.multiplicity.unique) schema.uniqueItems = true;
	}
	if (field.nullable) schema = { anyOf: [schema, { type: "null" }] };
	return annotated(schema, field);
}
/**
 * The construct members a schema carries beside its instance shape (FR-100,
 * FR-142), one `x-agent-ix-*` annotation per member. Names where the member
 * names a field, state, operation or clause; identities where it names a type.
 */
const CONSTRUCT_ANNOTATIONS = Object.freeze([
	["kind", "x-agent-ix-kind"],
	["supertypes", "x-agent-ix-supertypes"],
	["abstract", "x-agent-ix-abstract"],
	["identityFields", "x-agent-ix-identity-fields"],
	["owner", "x-agent-ix-owner"],
	["members", "x-agent-ix-members"],
	["occurrenceField", "x-agent-ix-occurrence-field"],
	["equality", "x-agent-ix-equality"],
	["states", "x-agent-ix-states"],
	["transitions", "x-agent-ix-transitions"],
	["steps", "x-agent-ix-steps"],
	["persists", "x-agent-ix-persists"],
	["vocabulary", "x-agent-ix-vocabulary"],
]);

function constructAnnotations(schema, facts) {
	for (const [member, keyword] of CONSTRUCT_ANNOTATIONS)
		if (facts?.[member] !== undefined) schema[keyword] = facts[member];
	return schema;
}

function recordSchema(type, types) {
	const properties = Object.fromEntries(
		[...(type.fields ?? [])]
			.sort(byName)
			.map((field) => [field.name, fieldSchema(field, types)]),
	);
	const schema = { type: "object", properties };
	const required = [...(type.fields ?? [])]
		.sort(byName)
		.filter((field) => field.presence === "required")
		.map((field) => field.name);
	if (required.length) schema.required = required;
	if (type.unknownPolicy === "reject") schema.additionalProperties = false;
	return schema;
}

function renderType(ir, type, types, authored) {
	let schema;
	// Construct members are read from the authored document: in the rendering
	// view a subtype also holds its inherited fields (FR-141).
	const facts = constructOf(authored.get(type.identity) ?? type, authored);
	switch (true) {
		case type.kind === "scalar":
			schema =
				type.scalar === "integer"
					? integerSchema(type.constraints)
					: type.scalar === "decimal" && type.decimal
						? decimalSchema(type.decimal)
						: { ...(scalarSchema[type.scalar] ?? {}) };
			break;
		case isRecordShaped(type): {
			// A record-shaped construct is the record schema over its effective
			// fields. The instance of a construct admitting an occurrence field is
			// immutable, which JSON Schema states as `readOnly`; declared states
			// are a string enum under `$defs` (FR-100).
			schema = recordSchema(type, types);
			if (facts?.immutable) schema.readOnly = true;
			if (facts?.states?.length)
				schema.$defs = {
					[`${nameOf(type)}State`]: {
						type: "string",
						enum: [...facts.states],
					},
				};
			break;
		}
		case isEnumerationShaped(type):
			schema = {
				type: "string",
				enum: [...(type.variants ?? [])].sort(byName).map((one) => one.name),
			};
			break;
		case isInstanceless(type):
			// An interface holds no state and a namespace is not a data type:
			// neither has an instance, so no JSON value validates against its
			// schema, and the schema carries its members as annotations (FR-100).
			schema = { not: {} };
			break;
		case type.kind === "union":
			schema = {
				oneOf: [...(type.variants ?? [])].sort(byName).map((one) => {
					const branch = one.payloadType
						? {
								type: "object",
								properties: {
									tag: { const: one.name },
									payload: ref(types, one.payloadType),
								},
								required: ["tag", "payload"],
								additionalProperties: false,
							}
						: {
								type: "object",
								properties: { tag: { const: one.name } },
								required: ["tag"],
								additionalProperties: false,
							};
					return annotated(branch, one);
				}),
			};
			break;
		case isAliasShaped(type):
			schema =
				integerScalar(types, type.identity) === "integer"
					? integerSchema(integerConstraints(types, type.identity))
					: type.decimal
						? decimalSchema(type.decimal)
						: aliasOfScalarSchema(types, type);
			break;
		case type.kind === "sequence":
			schema = { type: "array", items: ref(types, type.items) };
			break;
		case type.kind === "map":
			schema = {
				type: "object",
				additionalProperties: ref(types, type.values),
			};
			break;
		case type.kind === "reference":
			schema = { type: "string", "x-agent-ix-reference-target": type.target };
			break;
		default:
			schema = {};
	}
	const scalar = decimalScalar(types, type.identity);
	for (const one of type.constraints ?? [])
		constraint(
			schema,
			one,
			scalar ? { ...type, scalar } : type,
			decimalPolicy(types, type.identity),
		);
	return {
		$schema: DRAFT,
		$id: schemaId(ir, type),
		title: type.displayName,
		...constructAnnotations(annotated(schema, type), facts),
	};
}
function text(value) {
	return `${JSON.stringify(value, null, "\t")}\n`;
}
function requiredExtension(ir) {
	const nodes = [ir, ...(ir.types ?? []), ...(ir.occurrences ?? [])];
	for (const type of ir.types ?? []) {
		nodes.push(
			...(type.fields ?? []),
			...(type.variants ?? []),
			...(type.constraints ?? []),
			...(type.relationships ?? []),
			...(type.operations ?? []),
			...(type.clauses ?? []),
		);
		for (const operation of type.operations ?? [])
			nodes.push(...(operation.params ?? []));
	}
	for (const node of nodes) {
		const extension = (node?.extensions ?? []).find((one) => one.required);
		if (extension) return extension;
	}
	return undefined;
}
function unsupportedFormat(ir) {
	for (const type of ir.types ?? []) {
		for (const node of [type, ...(type.fields ?? [])]) {
			const constraint = (node.constraints ?? []).find(
				(one) =>
					one.keyword === "format" &&
					!Object.hasOwn(FORMAT_MAP, one.operands?.name),
			);
			if (constraint) return constraint;
		}
	}
	return undefined;
}
function admit(request, host) {
	if (typeof host?.readText !== "function") {
		const resourceLimit = checkAdmissionResourceLimit(
			request.ir,
			request.limits,
		);
		if (resourceLimit === undefined) return undefined;
		return { resultState: "unavailable", resourceLimit, diagnostics: [] };
	}
	const schemas = SCHEMA_FILES.map((relativePath) =>
		JSON.parse(host.readText(join(REPO_ROOT, relativePath))),
	);
	return admitIr({ ir: request.ir }, { schemas, limits: request.limits });
}

export const jsonSchemaBackend = Object.freeze({
	identity,
	version: "0.1.0",
	target: "json-schema",
	owningIssue: "agent-ix/filament-core-data#85",
	// Only the 2.0.0 contract (fcd#179); 1.1.0 no longer exists to accept.
	supportedIrVersions: Object.freeze(["2.0.0"]),
	supportedFeatures: Object.freeze([
		"scalar",
		"record",
		...constructFeatures(),
		"supertypes",
		"feature-redefinition",
		"operation-contract",
		"populations",
		"enum",
		"union",
		"alias",
		"sequence",
		"map",
		"reference",
		"multiplicity",
		"nullability",
		"constraint",
		"unknown-policy",
		"extension",
		"identity-metadata",
	]),
	generate(request, options = {}) {
		let admission;
		try {
			admission = admit(request, options.host);
		} catch (error) {
			return {
				state: "invalid",
				files: [],
				diagnostics: [
					diagnostic(DIAGNOSTIC_CODES.BACKEND_CONTRACT_VIOLATION, {
						message: `the JSON Schema admissibility reader could not run: ${error.message}`,
					}),
				],
			};
		}
		if (
			admission?.resultState === "invalid" ||
			admission?.resultState === "unavailable"
		)
			return {
				state: admission.resultState,
				files: [],
				diagnostics: admissionDiagnostics(admission),
			};
		// The rendering view adds inherited fields after admission.
		const ir = renderingView(request.ir);
		// Two effective fields of one name would render one property and drop
		// the other; each is refused by name (FR-141).
		const inherited = inheritedNameCollisions(request.ir);
		if (inherited.length > 0)
			return {
				state: "unsupported",
				files: [],
				diagnostics: inherited.map((one) =>
					diagnostic(DIAGNOSTIC_CODES.UNDECLARED_LOSS, {
						message: `/ir${one.pointer}: two effective fields are named ${one.name}; one would be dropped, since neither redefines the other`,
					}),
				),
			};
		const required = requiredExtension(ir);
		if (required)
			return {
				state: "unsupported",
				files: [],
				diagnostics: [
					diagnostic(DIAGNOSTIC_CODES.UNDECLARED_LOSS, {
						message: `JSON Schema backend has no mapping for required extension ${required.identity}`,
					}),
				],
			};
		const format = unsupportedFormat(ir);
		if (format)
			return {
				state: "unsupported",
				files: [],
				diagnostics: [
					diagnostic(DIAGNOSTIC_CODES.UNDECLARED_LOSS, {
						message: `JSON Schema backend has no enforcing mapping for format ${format.operands?.name}`,
					}),
				],
			};
		const types = new Map(
			(ir.types ?? []).map((type) => [type.identity, type]),
		);
		const decimalLoss = decimalLosses(ir, types);
		if (decimalLoss.length > 0)
			return {
				state: "unsupported",
				files: [],
				diagnostics: decimalLoss.map((one) =>
					diagnostic(DIAGNOSTIC_CODES.UNDECLARED_LOSS, {
						message: one.message,
					}),
				),
			};
		const authored = typeIndex(request.ir);
		// Two definitions whose names derive one file name, or a definition whose
		// name derives `index.json`, would overwrite one another. Each is refused
		// with both identities named, and no file is written (FR-100-AC-9).
		const collisions = fileNameCollisions([...types.values()]);
		if (collisions.length > 0)
			return {
				state: "unsupported",
				files: [],
				diagnostics: collisions.map((collision) =>
					diagnostic(DIAGNOSTIC_CODES.UNDECLARED_LOSS, {
						message: collisionMessage(collision),
					}),
				),
			};
		const files = [...types.values()].sort(byName).map((type) => ({
			path: `${nameOf(type)}.json`,
			text: text(renderType(ir, type, types, authored)),
			identities: [type.identity],
			mediaType: "application/schema+json",
		}));
		const index = files.map((file) => ({
			path: file.path,
			identity: file.identities[0],
			$id: schemaId(ir, types.get(file.identities[0])),
		}));
		files.push({
			path: "index.json",
			text: text({
				$schema: DRAFT,
				"x-agent-ix-package": ir.package.identity,
				...(ir.extensions?.length
					? { "x-agent-ix-extensions": ir.extensions }
					: {}),
				...(ir.occurrences?.length
					? { "x-agent-ix-occurrences": ir.occurrences }
					: {}),
				...(ir.populations?.length
					? { "x-agent-ix-populations": populationsOf(ir) }
					: {}),
				schemas: index,
			}),
			identities: [`ix://${ir.package.identity}`],
			mediaType: "application/json",
		});
		return {
			state: "success",
			files,
			diagnostics: [
				...(admission?.diagnosticsOmitted === undefined
					? []
					: admissionDiagnostics(admission)),
				...unenforcedMemberAdvisories(request.ir, "JSON Schema"),
			],
		};
	},
});
