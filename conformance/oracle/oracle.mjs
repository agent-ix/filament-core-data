/**
 * The independent semantic oracle (issue #20, FR-036).
 *
 * It decides, for an input bundle, the result state and the ordered diagnostic
 * list the published v1 contract requires. Every rule below was written from
 * `schema/semantic/v2/*.json` and `docs/semantic-data-system/contracts-v1.md`.
 * It imports nothing from `spikes/`, `src/`, `test/`, `tests/`, or
 * `conformance/adapters/`; it reads no clock, no network, and no environment.
 */

import { canonical, compareCodeUnits, isObject, pointer } from "./json.mjs";
import { validatePublished } from "./schema-layer.mjs";

/** Maximum reference-expansion depth (FR-036). Cycles are caught before this. */
export const DEPTH_LIMIT = 256;

const CODE = (name) => `agent-ix.semantic-ir.${name}`;

/**
 * Compatibility classifications, most restrictive first (FR-036).
 * `unknown` outranks `conditional` because an unclassifiable change prevents a
 * compatible promotion (`contracts-v1.md`, "Compatibility").
 */
export const CLASSIFICATION_ORDER = [
	"invalid",
	"breaking",
	"unknown",
	"conditional",
	"additive",
	"patch",
];

/** Keyword → the resolved scalar names or structural kinds it may apply to. */
const KEYWORD_APPLICABILITY = {
	min: [
		"date",
		"datetime",
		"duration",
		"integer",
		"decimal",
		"float32",
		"float64",
	],
	max: [
		"date",
		"datetime",
		"duration",
		"integer",
		"decimal",
		"float32",
		"float64",
	],
	exclusiveMin: [
		"date",
		"datetime",
		"duration",
		"integer",
		"decimal",
		"float32",
		"float64",
	],
	exclusiveMax: [
		"date",
		"datetime",
		"duration",
		"integer",
		"decimal",
		"float32",
		"float64",
	],
	minLength: ["bytes", "string"],
	maxLength: ["bytes", "string"],
	pattern: ["string"],
	enumValues: [
		"boolean",
		"bytes",
		"date",
		"datetime",
		"duration",
		"integer",
		"decimal",
		"float32",
		"float64",
		"string",
		"uuid",
	],
	nonEmpty: ["bytes", "map", "sequence", "string"],
	unique: ["sequence"],
	format: ["string"],
};

const CLOCK = "ix://filament/native/Clock";

const ORACLE_OWNER = "ix://agent-ix/filament-core-data/conformance/oracle";

function diagnostic(code, pointerText, message, severity = "error") {
	return { code: CODE(code), severity, message, pointer: pointerText };
}

function compareDiagnostics(left, right) {
	return (
		compareCodeUnits(left.pointer, right.pointer) ||
		compareCodeUnits(left.code, right.code) ||
		compareCodeUnits(left.message, right.message) ||
		compareCodeUnits(canonical(left), canonical(right))
	);
}

/* --------------------------------------------------------------- loci ---- */

/**
 * A locus is valid exactly when it satisfies the whole published
 * `common.schema.json#/$defs/sourceLocus`: its identity, its relative path, its
 * positions, and no other member. An invalid locus is never attached: a
 * diagnostic that carried one would not itself validate.
 * Implements: FR-057-AC-7, FR-068-AC-42.
 */
function validLocus(value) {
	return (
		isObject(value) &&
		validatePublished("common.schema.json#/$defs/sourceLocus", value).length ===
			0
	);
}

/** Whether a node is a clause: the only node whose `sourceSpan` locates. */
function isClause(node) {
	return (
		isObject(node) &&
		typeof node.language === "string" &&
		typeof node.text === "string"
	);
}

function ancestry(bundle, pointerText) {
	const segments = pointerText === "" ? [] : pointerText.slice(1).split("/");
	let node = bundle;
	const chain = [node];
	for (const raw of segments) {
		const token = raw.replace(/~1/g, "/").replace(/~0/g, "~");
		if (Array.isArray(node)) node = node[Number(token)];
		else if (isObject(node)) node = node[token];
		else node = undefined;
		chain.push(node);
	}
	return chain;
}

/**
 * The locus of the node `pointerText` addresses: the first valid candidate,
 * verbatim, of the addressed node's `origin.source`, the nearest ancestor's
 * valid `origin.source`, and the `sourceSpan` of the nearest enclosing clause,
 * the addressed node included. Undefined when no candidate is valid.
 * Implements: FR-068-AC-33, FR-068-AC-34, FR-068-AC-35, FR-068-AC-36,
 * FR-068-AC-37, FR-068-AC-38, FR-068-AC-39, FR-068-AC-40, FR-068-AC-41.
 */
export function locusAt(bundle, pointerText) {
	const chain = ancestry(bundle, pointerText);
	for (let index = chain.length - 1; index >= 0; index -= 1) {
		const node = chain[index];
		if (
			isObject(node) &&
			isObject(node.origin) &&
			validLocus(node.origin.source)
		) {
			return structuredClone(node.origin.source);
		}
	}
	for (let index = chain.length - 1; index >= 0; index -= 1) {
		const node = chain[index];
		if (isClause(node)) {
			return validLocus(node.sourceSpan)
				? structuredClone(node.sourceSpan)
				: undefined;
		}
	}
	return undefined;
}

/**
 * Renders the internal rows as `common.schema.json#/$defs/diagnostic`
 * documents, each with the RFC 6901 pointer beside it as corpus metadata.
 *
 * `locus` follows `locusAt`; `owner` is the identity of the nearest owning
 * declaration.
 */
function render(bundle, rows) {
	return rows.map((row) => {
		const chain = ancestry(bundle, row.pointer);
		const locus = locusAt(bundle, row.pointer);
		let owner = row.owner;
		for (let index = chain.length - 1; index >= 0; index -= 1) {
			const node = chain[index];
			if (
				owner === undefined &&
				isObject(node) &&
				typeof node.identity === "string" &&
				node.identity.startsWith("ix://")
			) {
				owner = node.identity;
				break;
			}
		}
		const diagnostic = {
			code: row.code,
			severity: row.severity,
			message: row.message,
			owner: owner ?? ORACLE_OWNER,
			blocking: row.severity === "error",
			causes: [],
			related: [],
		};
		if (locus !== undefined) diagnostic.locus = locus;
		return { pointer: row.pointer, diagnostic };
	});
}

/* ------------------------------------------------------------ resolver ---- */

/** The reader's closed set of native scalar references, with no IR definition. */
const NATIVE_SCALARS = new Map([
	["UUID", "uuid"],
	["Boolean", "boolean"],
	["Integer", "integer"],
	["Decimal", "decimal"],
	["Float32", "float32"],
	["Float64", "float64"],
	["String", "string"],
	["Timestamp", "datetime"],
	["Date", "date"],
	["Duration", "duration"],
	["Bytes", "bytes"],
	["JsonObject", "any"],
]);

/** The native names of the kernel library, the model document's text and rational names included. */
const LIBRARY_NATIVES = new Set([...NATIVE_SCALARS.keys(), "Text", "Rational"]);

/** A well-formed unit reference: package segments, then a name. */
const UNIT_REFERENCE =
	/^ix:\/\/filament\/unit\/(?:(?:[A-Za-z][A-Za-z0-9_]*|[a-z0-9][a-z0-9._-]*)\/)*[A-Za-z][A-Za-z0-9_]*$/;

/** Indexes `types[]` by identity, keeping the first declaration of each. */
function indexTypes(ir) {
	const byIdentity = new Map();
	const indexOf = new Map();
	const types = Array.isArray(ir.types) ? ir.types : [];
	for (const [index, definition] of types.entries()) {
		if (!isObject(definition) || typeof definition.identity !== "string")
			continue;
		if (!byIdentity.has(definition.identity)) {
			byIdentity.set(definition.identity, definition);
			indexOf.set(definition.identity, index);
		}
	}
	return { byIdentity, indexOf };
}

/**
 * Resolves an identity through alias definitions.
 *
 * Returns `{ status, kind?, scalar?, chain }` where `status` is `resolved`,
 * `unresolved`, `cycle`, or `depth`. With `allowClock`, the native clock
 * resolves to the kind `clock`, with no definition and no scalar; a position
 * that holds no clock leaves it unresolved.
 */
export function resolve(
	types,
	identity,
	limit = DEPTH_LIMIT,
	allowClock = false,
) {
	const chain = [];
	const seen = new Set();
	let current = identity;
	for (let step = 0; step <= limit; step += 1) {
		if (typeof current !== "string") return { status: "unresolved", chain };
		if (seen.has(current)) return { status: "cycle", chain };
		seen.add(current);
		chain.push(current);
		if (allowClock && current === CLOCK)
			return { status: "resolved", kind: "clock", chain };
		if (current.startsWith("ix://filament/native/")) {
			const scalar = NATIVE_SCALARS.get(
				current.slice("ix://filament/native/".length),
			);
			if (scalar !== undefined)
				return { status: "resolved", kind: "scalar", scalar, chain };
		}
		const definition = types.get(current);
		if (!definition) return { status: "unresolved", chain };
		if (definition.kind !== "alias") {
			return {
				status: "resolved",
				kind: String(definition.kind),
				scalar:
					typeof definition.scalar === "string" ? definition.scalar : undefined,
				definition,
				chain,
			};
		}
		current = definition.target;
	}
	return { status: "depth", chain };
}

/**
 * Whether a position whose reference names a declared alias has already had
 * its defect reported at the alias: the chain ends at nothing or closes on
 * itself, and the finding sits at the alias `target` that is at fault
 * (contracts-v1, "Structural model detail"). A chain that ends at a
 * well-formed unit reference has no defect to report: a unit is admitted at a
 * field, parameter, result, alias `target`, sequence `items`, map `values`,
 * variant `payloadType` and constraint `appliesTo` (FR-146-AC-6).
 */
function reportedAtAlias(resolved) {
	return (
		resolved.status === "cycle" ||
		(resolved.status === "unresolved" &&
			(resolved.chain.length > 1 ||
				UNIT_REFERENCE.test(String(resolved.chain.at(-1)))))
	);
}

/* ---------------------------------------------------------- identities ---- */

function* identityNodes(ir) {
	const types = Array.isArray(ir.types) ? ir.types : [];
	for (const [t, definition] of types.entries()) {
		if (!isObject(definition)) continue;
		yield [definition.identity, pointer("ir", "types", t, "identity")];
		for (const key of [
			"fields",
			"variants",
			"constraints",
			"relationships",
			"clauses",
		]) {
			const list = Array.isArray(definition[key]) ? definition[key] : [];
			for (const [i, node] of list.entries()) {
				if (isObject(node)) {
					yield [node.identity, pointer("ir", "types", t, key, i, "identity")];
				}
			}
		}
		const operations = Array.isArray(definition.operations)
			? definition.operations
			: [];
		for (const [o, operation] of operations.entries()) {
			if (!isObject(operation)) continue;
			yield [
				operation.identity,
				pointer("ir", "types", t, "operations", o, "identity"),
			];
			const params = Array.isArray(operation.params) ? operation.params : [];
			for (const [p, param] of params.entries()) {
				if (isObject(param)) {
					yield [
						param.identity,
						pointer("ir", "types", t, "operations", o, "params", p, "identity"),
					];
				}
			}
		}
	}
	const occurrences = Array.isArray(ir.occurrences) ? ir.occurrences : [];
	for (const [i, occurrence] of occurrences.entries()) {
		if (isObject(occurrence)) {
			yield [occurrence.identity, pointer("ir", "occurrences", i, "identity")];
		}
	}
}

/* -------------------------------------------------------------- fields ---- */

function checkMultiplicity(multiplicity, at, out) {
	if (!isObject(multiplicity)) return undefined;
	const { lower, upper } = multiplicity;
	if (
		upper !== undefined &&
		Number.isInteger(upper) &&
		Number.isInteger(lower) &&
		upper < lower
	) {
		out.push(
			diagnostic(
				"INVALID_MULTIPLICITY",
				`${at}/upper`,
				`upper bound ${upper} is below lower bound ${lower}`,
			),
		);
		return multiplicity;
	}
	// Owner ruling (2026-09-19T15:39:32Z) on FCD #199: every multiplicity
	// carries both `ordered` and `unique` as required booleans.
	if (
		typeof multiplicity.ordered !== "boolean" ||
		typeof multiplicity.unique !== "boolean"
	) {
		out.push(
			diagnostic(
				"INVALID_MULTIPLICITY",
				at,
				"ordered and unique are required booleans on every multiplicity",
			),
		);
		return multiplicity;
	}
	return multiplicity;
}

function checkField(field, at, types, out) {
	const resolved = resolve(types, field.typeRef, DEPTH_LIMIT, true);
	if (resolved.status === "depth") {
		out.push(
			diagnostic(
				"DEPTH_LIMIT_EXCEEDED",
				`${at}/typeRef`,
				`alias expansion exceeded the declared depth limit of ${DEPTH_LIMIT}`,
			),
		);
	} else if (resolved.status === "unresolved" && !reportedAtAlias(resolved)) {
		out.push(
			diagnostic(
				"UNRESOLVED_TYPE_REF",
				`${at}/typeRef`,
				`typeRef does not resolve: ${String(field.typeRef)}`,
			),
		);
	}

	checkDecimalWalk(types, field.typeRef, field, at, at, out);
	if (resolved.kind !== "clock") checkStrayDecimal(resolved, field, at, out);

	// fcd#179: contract 2.0.0 is the only contract, and FR-106 makes `presence`
	// and `multiplicity` independent members for 2.0.0 — "SHALL NOT be derived
	// from one another at any layer" (FR-106-CON-2). `PRESENCE_MULTIPLICITY_MISMATCH`
	// applied only to `1.1.0` documents (FR-106-AC-4); with `1.1.0` deleted, no
	// document this oracle ever sees can trigger it, so the check is removed
	// rather than left calling out a condition no corpus case can reach.
	checkMultiplicity(field.multiplicity, `${at}/multiplicity`, out);
	if (
		resolved.status === "resolved" &&
		resolved.kind !== "clock" &&
		Object.hasOwn(field, "defaultValue")
	) {
		const code = defaultCode(
			field,
			resolved,
			decimalPolicyFor(types, field, resolved),
		);
		if (code !== undefined)
			out.push(
				diagnostic(
					code,
					`${at}/defaultValue`,
					"the default value is not a valid instance of its member",
				),
			);
	}

	if (
		field.unit !== undefined &&
		resolved.status === "resolved" &&
		resolved.kind !== "scalar" &&
		resolved.kind !== "clock"
	) {
		out.push(
			diagnostic(
				"UNIT_ON_NON_SCALAR",
				`${at}/unit`,
				`unit is only allowed where typeRef resolves to a scalar (resolved ${resolved.kind})`,
			),
		);
	}

	// A constrained field keeps its constraints inline, with no alias node
	// between them (gap 1 of FCD #199/#200, finding 2 of the FCD #199/#200
	// review): each one runs through `checkConstraint`, the same as a
	// type-level constraint. `appliesTo` may name a type, or the field itself,
	// which `checkConstraint` judges over the field's own type.
	const own = Array.isArray(field.constraints) ? field.constraints : [];
	if (resolved.status === "resolved" && resolved.kind === "clock") {
		// A clock member is nullable `false`, has no default, unit, decimal
		// policy or text profile, and holds no constraint of its own (FR-146,
		// "Clock members"): its one code is the member's, and no constraint rule
		// applies.
		const broken = [];
		if (field.nullable === true) broken.push("nullable");
		if (field.defaultKind !== undefined && field.defaultKind !== "none")
			broken.push("defaultKind");
		for (const member of ["defaultValue", "unit", "decimal", "textProfile"]) {
			if (Object.hasOwn(field, member)) broken.push(member);
		}
		for (const member of broken) {
			out.push(
				diagnostic(
					"INVALID_CLOCK_MEMBER",
					`${at}/${member}`,
					`a clock member does not carry ${member}`,
				),
			);
		}
		if (own.length > 0)
			out.push(
				diagnostic(
					"INVALID_CLOCK_MEMBER",
					`${at}/constraints`,
					"a clock member carries no constraints",
				),
			);
		return;
	}
	for (const [i, constraint] of own.entries()) {
		if (isObject(constraint))
			checkConstraint(constraint, `${at}/constraints/${i}`, types, out, field);
	}
}

/* ------------------------------------------------------------ document ---- */

/** The canonical integer strings, and those inside `i128`. */
const canonicalInteger = (text) => /^(0|-?[1-9][0-9]*)$/.test(text);
const insideI128 = (value) =>
	value >= -(2n ** 127n) && value <= 2n ** 127n - 1n;

const gcd = (left, right) => (right === 0n ? left : gcd(right, left % right));

/**
 * The verdict on a clock bound (FR-146, "Units" and "Clock members"): a
 * canonical non-negative rational string, `n` or `n/d` within `i128`, where
 * `n` is not `0` and `d` is at least `2` with no common factor.
 */
function clockBoundCode(value, signed = false) {
	if (typeof value !== "string") return "INVALID_OPERAND";
	const parts = value.split("/");
	if (parts.length > 2 || !parts.every(canonicalInteger))
		return "INVALID_OPERAND";
	const [numerator, denominator] = parts.map(BigInt);
	if (!parts.every((part) => insideI128(BigInt(part)))) {
		return "INTEGER_OUTSIDE_I128";
	}
	if (parts.length === 2) {
		if (numerator === 0n || denominator < 2n) return "INVALID_OPERAND";
		if (gcd(numerator < 0n ? -numerator : numerator, denominator) !== 1n)
			return "INVALID_OPERAND";
	}
	return numerator < 0n && !signed ? "INVALID_OPERAND" : undefined;
}

function checkConstraint(constraint, at, types, out, field = undefined) {
	const keyword = String(constraint.keyword);
	// The schema closes the keyword vocabulary, so an unlisted keyword never
	// reaches this layer; the applicability table is the only rule left.
	const allowed = KEYWORD_APPLICABILITY[keyword];
	if (!allowed) return;
	// The walk from the subject: a field or parameter that holds the constraint
	// in its own list starts the walk at itself.
	const holder =
		field !== undefined &&
		typeof field.identity === "string" &&
		constraint.appliesTo === field.identity;
	if (holder)
		checkDecimalWalk(
			types,
			field.typeRef,
			field,
			at.replace(/\/constraints\/\d+$/, ""),
			at,
			out,
		);
	else checkDecimalWalk(types, constraint.appliesTo, undefined, "", at, out);
	// The contract places a constraint that names a field or parameter in that
	// member's own `constraints` list, where it is judged over the member's
	// type. Anywhere else a field or parameter identity is no type, so it
	// resolves to nothing and is refused below.
	const own =
		field !== undefined &&
		typeof field.identity === "string" &&
		constraint.appliesTo === field.identity;
	const resolved = resolve(
		types,
		own ? field.typeRef : constraint.appliesTo,
		DEPTH_LIMIT,
		true,
	);
	if (own && resolved.status !== "resolved") return;
	// A subject that names a declared alias is not itself unresolved: the
	// alias `target` that ends the chain at nothing, or one of the aliases
	// that close a cycle, carries the finding, and the keyword is judged over
	// nothing (contracts-v1, "Structural model detail").
	// A unit subject is a quantity: it takes the clock's rule, with a bound of any sign.
	const quantity =
		resolved.status === "unresolved" &&
		UNIT_REFERENCE.test(String(resolved.chain.at(-1)));
	if (!quantity && reportedAtAlias(resolved)) return;
	if (resolved.status !== "resolved" && !quantity) {
		out.push(
			diagnostic(
				"UNRESOLVED_TYPE_REF",
				`${at}/appliesTo`,
				`appliesTo does not resolve: ${String(constraint.appliesTo)}`,
			),
		);
		return;
	}
	if (quantity || resolved.kind === "clock") {
		// A clock bounds only by `min` and `max`, with a canonical rational.
		if (keyword !== "min" && keyword !== "max") {
			out.push(
				diagnostic(
					"CONSTRAINT_NOT_APPLICABLE",
					`${at}/keyword`,
					`${keyword} does not apply to a clock`,
				),
			);
			return;
		}
		const operands = isObject(constraint.operands) ? constraint.operands : {};
		const code = clockBoundCode(operands.value, quantity);
		if (code !== undefined) {
			out.push(
				diagnostic(
					code,
					`${at}/operands/value`,
					"a clock bound is a canonical non-negative rational string",
				),
			);
		}
		return;
	}
	const subject =
		resolved.kind === "scalar" ? String(resolved.scalar) : resolved.kind;
	if (!allowed.includes(subject)) {
		out.push(
			diagnostic(
				"CONSTRAINT_NOT_APPLICABLE",
				at,
				`${keyword} does not apply to ${subject}`,
			),
		);
		return;
	}
	if (keyword === "pattern") {
		const operands = isObject(constraint.operands) ? constraint.operands : {};
		try {
			new RegExp(String(operands.regex), "u");
		} catch {
			out.push(
				diagnostic(
					"INVALID_PATTERN",
					`${at}/operands/regex`,
					"regex does not compile under ecma-262",
				),
			);
		}
	}
	if (
		["min", "max", "exclusiveMin", "exclusiveMax"].includes(keyword) &&
		resolved.kind === "scalar" &&
		allowed.includes(subject)
	) {
		const operands = isObject(constraint.operands) ? constraint.operands : {};
		const numeric = ["integer", "decimal", "float32", "float64"].includes(
			resolved.scalar,
		);
		const value = operands.value;
		if (
			!operandAdmitted(
				numeric,
				resolved.scalar,
				value,
				decimalPolicyFor(types, field, resolved),
			)
		) {
			const outsideI128 = integerOutsideI128(resolved.scalar, value);
			out.push(
				diagnostic(
					outsideI128 ? "INTEGER_OUTSIDE_I128" : "INVALID_OPERAND",
					`${at}/operands/value`,
					outsideI128
						? `${keyword} operand /operands/value ${value} is outside the exact i128 domain [-170141183460469231731687303715884105728, 170141183460469231731687303715884105727]`
						: `${keyword} on ${String(resolved.scalar)} takes a ${numeric ? "number" : "string"} operand`,
				),
			);
		}
	}
	if (keyword === "enumValues" && resolved.kind === "scalar") {
		const operands = isObject(constraint.operands) ? constraint.operands : {};
		const values = Array.isArray(operands.values) ? operands.values : [];
		for (const [index, value] of values.entries()) {
			if (
				!valueAdmitted(
					resolved.scalar,
					value,
					decimalPolicyFor(types, field, resolved),
				)
			) {
				out.push(
					diagnostic(
						integerOutsideI128(resolved.scalar, value)
							? "INTEGER_OUTSIDE_I128"
							: "INVALID_OPERAND",
						`${at}/operands/values/${index}`,
						"an enum value is outside the exact scalar wire domain",
					),
				);
			}
		}
	}
}

/**
 * The native value types a map key may be, as the contracts-v1 map-type rule
 * lists them; `Decimal`, `Rational` and the clock are not among them.
 */
const MAP_KEY_NATIVES = new Set([
	"Boolean",
	"Integer",
	"Float32",
	"Float64",
	"Text",
	"String",
	"UUID",
	"Timestamp",
	"Date",
	"Bytes",
	"Duration",
	"JsonObject",
]);

/**
 * A map's `keys` (contracts-v1, "Structural model detail"): a `keys` naming
 * no declared type raises `UNRESOLVED_MAP_KEY`, one that is no scalar key type
 * raises `INVALID_MAP_KEY`, and one that names a declared alias whose chain
 * ends at nothing or closes a cycle raises neither (the alias reports). The
 * scalar key types are the natives above, a unit, a declared scalar of
 * `integer` or `string`, an enumeration, a union none of whose variants carries
 * a payload, and an alias whose chain reaches one of those. A construct kind
 * is judged by its own construct, which this core-kind check does not read.
 */
function checkMapKey(types, keys, at, out) {
	const seen = new Set();
	let verdict;
	for (let current = keys; ; ) {
		if (seen.has(current)) return;
		seen.add(current);
		if (current.startsWith("ix://filament/unit/")) return;
		if (current.startsWith("ix://filament/native/")) {
			verdict = MAP_KEY_NATIVES.has(
				current.slice("ix://filament/native/".length),
			)
				? undefined
				: "INVALID_MAP_KEY";
			break;
		}
		const definition = types.get(current);
		if (!definition) {
			verdict = seen.size === 1 ? "UNRESOLVED_MAP_KEY" : undefined;
			break;
		}
		if (definition.kind === "alias") {
			if (typeof definition.target !== "string") return;
			current = definition.target;
			continue;
		}
		if (typeof definition.kind !== "string") return;
		const payloadFree =
			Array.isArray(definition.variants) &&
			definition.variants.every(
				(variant) => !isObject(variant) || variant.payloadType === undefined,
			);
		const scalarKey =
			definition.kind === "enum" ||
			(definition.kind === "scalar" &&
				(definition.scalar === "integer" || definition.scalar === "string")) ||
			(definition.kind === "union" && payloadFree);
		verdict = scalarKey ? undefined : "INVALID_MAP_KEY";
		break;
	}
	if (verdict === undefined) return;
	out.push(
		diagnostic(
			verdict,
			`${at}/keys`,
			verdict === "INVALID_MAP_KEY"
				? `a map key is a scalar key type: ${keys}`
				: `a map key resolves to no declared type: ${keys}`,
		),
	);
}

function checkTypeDefinition(definition, at, types, foreignExports, out) {
	const fields = Array.isArray(definition.fields) ? definition.fields : [];
	const seenFieldNames = new Set();
	for (const [i, field] of fields.entries()) {
		if (!isObject(field)) continue;
		if (seenFieldNames.has(field.name)) {
			out.push(
				diagnostic(
					"DUPLICATE_FIELD_NAME",
					`${at}/fields/${i}/name`,
					`field name ${String(field.name)} is declared twice`,
				),
			);
		}
		seenFieldNames.add(field.name);
		checkField(field, `${at}/fields/${i}`, types, out);
	}

	for (const [i, constraint] of (Array.isArray(definition.constraints)
		? definition.constraints
		: []
	).entries()) {
		if (isObject(constraint))
			checkConstraint(constraint, `${at}/constraints/${i}`, types, out);
	}

	for (const [key, property] of [
		["items", "sequence"],
		["values", "map"],
	]) {
		if (definition.kind === property && definition[key] !== undefined) {
			const resolved = resolve(types, definition[key], DEPTH_LIMIT, true);
			checkDecimalWalk(
				types,
				definition[key],
				undefined,
				"",
				`${at}/${key}`,
				out,
			);
			if (resolved.status !== "resolved" && !reportedAtAlias(resolved)) {
				out.push(
					diagnostic(
						"UNRESOLVED_ELEMENT_TYPE",
						`${at}/${key}`,
						`${property} element type does not resolve: ${String(definition[key])}`,
					),
				);
			}
		}
	}

	if (isObject(definition.decimal)) {
		if (definition.kind === "alias") {
			const walk = resolve(types, definition.target, DEPTH_LIMIT, true);
			const end = walk.chain.at(-1);
			// An alias over a unit is a type that is no decimal scalar.
			const overUnit =
				walk.status === "unresolved" &&
				typeof end === "string" &&
				UNIT_REFERENCE.test(end);
			checkStrayDecimal(
				overUnit ? { status: "resolved", kind: "quantity" } : walk,
				definition,
				at,
				out,
			);
		} else if (
			!(definition.kind === "scalar" && definition.scalar === "decimal")
		)
			checkStrayDecimal(
				{ status: "resolved", kind: "other" },
				definition,
				at,
				out,
			);
	}

	if (definition.kind === "map" && typeof definition.keys === "string")
		checkMapKey(types, definition.keys, at, out);

	if (definition.kind === "reference")
		checkDecimalWalk(
			types,
			definition.target,
			undefined,
			"",
			`${at}/target`,
			out,
		);
	if (definition.kind === "alias" || definition.kind === "reference") {
		const resolved =
			definition.kind === "alias"
				? resolve(types, definition.identity, DEPTH_LIMIT, true)
				: resolve(types, definition.target, DEPTH_LIMIT, true);
		// An alias is at fault only for its own `target`: the hop that names no
		// declared type, or an alias that closes the cycle. An alias that
		// merely leads into either, and a reference that names one, is not.
		const last = resolved.chain.at(-1);
		const inCycle =
			resolved.status === "cycle" &&
			(definition.kind !== "alias" ||
				types.get(last)?.target === definition.identity);
		const hopIsLast =
			definition.kind === "reference"
				? resolved.chain.length === 1
				: resolved.chain.length === 2;
		if (resolved.status === "cycle") {
			if (inCycle && definition.kind === "alias")
				out.push(
					diagnostic(
						"ALIAS_CYCLE",
						`${at}/target`,
						`alias chain closes on itself: ${resolved.chain.join(" -> ")}`,
					),
				);
		} else if (resolved.status === "depth") {
			out.push(
				diagnostic(
					"DEPTH_LIMIT_EXCEEDED",
					`${at}/target`,
					`alias expansion exceeded the declared depth limit of ${DEPTH_LIMIT}`,
				),
			);
		} else if (
			resolved.status === "unresolved" &&
			hopIsLast &&
			!(
				definition.kind === "alias" &&
				UNIT_REFERENCE.test(String(definition.target))
			) &&
			!(
				definition.kind === "reference" && foreignExports.has(definition.target)
			)
		) {
			out.push(
				diagnostic(
					"UNRESOLVED_TYPE_REF",
					`${at}/target`,
					`target does not resolve: ${String(definition.target)}`,
				),
			);
		} else if (
			definition.kind === "reference" &&
			resolved.status === "unresolved" &&
			UNIT_REFERENCE.test(String(last))
		) {
			// FR-146-AC-23: a quantity has no identity, so a reference to a unit,
			// directly or through an alias, names nothing.
			out.push(
				diagnostic(
					"UNRESOLVED_TYPE_REF",
					`${at}/target`,
					`a reference target names a quantity, which has no identity: ${String(definition.target)}`,
				),
			);
		}
	}

	// FR-148, "Inner resolution": an option's `inner` is never the native clock,
	// directly or through an alias, and never an option; a native name outside the
	// library is INVALID_OPTION_INNER, a package identity that names no declared
	// type is UNRESOLVED_OPTION_INNER, and a well-formed unit is admitted while a
	// malformed one is UNRESOLVED_TYPE_REF.
	if (definition.kind === "option") {
		const inner = resolve(types, definition.inner, DEPTH_LIMIT, true);
		if (inner.status === "resolved" && inner.kind === "clock") {
			out.push(
				diagnostic(
					"INVALID_OPTION_INNER",
					`${at}/inner`,
					"an option inner is no clock",
				),
			);
		} else if (inner.status === "resolved" && inner.kind === "option") {
			out.push(
				diagnostic(
					"INVALID_OPTION_INNER",
					`${at}/inner`,
					"an option inner is no option",
				),
			);
		} else if (
			inner.status === "unresolved" &&
			inner.chain.length === 1 &&
			typeof definition.inner === "string"
		) {
			const named = definition.inner;
			if (named.startsWith("ix://filament/native/")) {
				if (!LIBRARY_NATIVES.has(named.slice("ix://filament/native/".length)))
					out.push(
						diagnostic(
							"INVALID_OPTION_INNER",
							`${at}/inner`,
							`an option inner names a native name outside the library: ${named}`,
						),
					);
			} else if (named.startsWith("ix://filament/unit/")) {
				if (!UNIT_REFERENCE.test(named))
					out.push(
						diagnostic(
							"UNRESOLVED_TYPE_REF",
							`${at}/inner`,
							`a unit reference must be well formed: ${named}`,
						),
					);
			} else {
				out.push(
					diagnostic(
						"UNRESOLVED_OPTION_INNER",
						`${at}/inner`,
						`an option inner resolves to no declared type: ${named}`,
					),
				);
			}
		}
	}

	if (definition.kind === "union") {
		for (const [i, variant] of (Array.isArray(definition.variants)
			? definition.variants
			: []
		).entries()) {
			if (isObject(variant) && variant.payloadType !== undefined) {
				checkDecimalWalk(
					types,
					variant.payloadType,
					undefined,
					"",
					`${at}/variants/${i}/payloadType`,
					out,
				);
				const payload = resolve(types, variant.payloadType, DEPTH_LIMIT, true);
				if (payload.status !== "resolved" && !reportedAtAlias(payload)) {
					out.push(
						diagnostic(
							"UNRESOLVED_VARIANT_PAYLOAD",
							`${at}/variants/${i}/payloadType`,
							`variant payload type does not resolve: ${String(variant.payloadType)}`,
						),
					);
				}
			}
		}
	}

	// A tuple position is a decimal walk start like a sequence `items`.
	for (const [i, position] of (Array.isArray(definition.positions)
		? definition.positions
		: []
	).entries()) {
		if (isObject(position) && typeof position.typeRef === "string") {
			checkDecimalWalk(
				types,
				position.typeRef,
				undefined,
				"",
				`${at}/positions/${i}/typeRef`,
				out,
			);
		}
	}

	const clauses = Array.isArray(definition.clauses) ? definition.clauses : [];
	const clauseIds = new Set();
	for (const [i, clause] of clauses.entries()) {
		if (!isObject(clause)) continue;
		if (clauseIds.has(clause.clauseId)) {
			out.push(
				diagnostic(
					"DUPLICATE_CLAUSE_ID",
					`${at}/clauses/${i}/clauseId`,
					`clauseId ${String(clause.clauseId)} is declared twice on this type`,
				),
			);
		}
		clauseIds.add(clause.clauseId);
		if (
			isObject(clause.origin) &&
			"source" in clause.origin &&
			clause.sourceSpan === undefined
		) {
			out.push(
				diagnostic(
					"MISSING_SOURCE_SPAN",
					`${at}/clauses/${i}/sourceSpan`,
					"a source-originated clause carries a sourceSpan",
				),
			);
		}
	}

	for (const [i, relationship] of (Array.isArray(definition.relationships)
		? definition.relationships
		: []
	).entries()) {
		if (!isObject(relationship)) continue;
		const sourceEnd = isObject(relationship.sourceEnd)
			? relationship.sourceEnd
			: {};
		const targetEnd = isObject(relationship.targetEnd)
			? relationship.targetEnd
			: {};
		const target = String(targetEnd.type);
		if (!types.has(target) && !foreignExports.has(target)) {
			out.push(
				diagnostic(
					"UNRESOLVED_RELATIONSHIP_TARGET",
					`${at}/relationships/${i}/targetEnd/type`,
					`relationship target resolves to neither a document type nor a graph export: ${target}`,
				),
			);
		}
		if (
			sourceEnd.type !== undefined &&
			String(sourceEnd.type) !== String(definition.identity)
		) {
			out.push(
				diagnostic(
					"INVALID_RELATIONSHIP_SOURCE",
					`${at}/relationships/${i}/sourceEnd/type`,
					`a relationship's source end names the type declaring it, not ${String(sourceEnd.type)}`,
				),
			);
		}
		checkMultiplicity(
			sourceEnd.multiplicity,
			`${at}/relationships/${i}/sourceEnd/multiplicity`,
			out,
		);
		checkMultiplicity(
			targetEnd.multiplicity,
			`${at}/relationships/${i}/targetEnd/multiplicity`,
			out,
		);
	}

	for (const [o, operation] of (Array.isArray(definition.operations)
		? definition.operations
		: []
	).entries()) {
		if (!isObject(operation)) continue;
		const names = new Set();
		for (const [p, param] of (Array.isArray(operation.params)
			? operation.params
			: []
		).entries()) {
			if (!isObject(param)) continue;
			if (names.has(param.name)) {
				out.push(
					diagnostic(
						"DUPLICATE_PARAM",
						`${at}/operations/${o}/params/${p}/name`,
						`param ${String(param.name)} is declared twice`,
					),
				);
			}
			names.add(param.name);
			checkField(param, `${at}/operations/${o}/params/${p}`, types, out);
		}
		if (isObject(operation.returns)) {
			checkDecimalWalk(
				types,
				operation.returns.typeRef,
				operation.returns,
				`${at}/operations/${o}/returns`,
				`${at}/operations/${o}/returns`,
				out,
			);
			const result = resolve(
				types,
				operation.returns.typeRef,
				DEPTH_LIMIT,
				true,
			);
			checkStrayDecimal(
				result,
				operation.returns,
				`${at}/operations/${o}/returns`,
				out,
			);
			if (
				result.status === "resolved" &&
				result.kind === "clock" &&
				operation.returns.nullable === true
			) {
				out.push(
					diagnostic(
						"INVALID_CLOCK_MEMBER",
						`${at}/operations/${o}/returns/nullable`,
						"a clock member does not carry nullable",
					),
				);
			}
			if (result.status !== "resolved" && !reportedAtAlias(result)) {
				out.push(
					diagnostic(
						"UNRESOLVED_TYPE_REF",
						`${at}/operations/${o}/returns/typeRef`,
						`returns.typeRef does not resolve: ${String(operation.returns.typeRef)}`,
					),
				);
			}
			checkMultiplicity(
				operation.returns.multiplicity,
				`${at}/operations/${o}/returns/multiplicity`,
				out,
			);
		}
		if (isObject(operation.fails)) {
			if (resolve(types, operation.fails.typeRef).status !== "resolved") {
				out.push(
					diagnostic(
						"UNRESOLVED_TYPE_REF",
						`${at}/operations/${o}/fails/typeRef`,
						`fails.typeRef does not resolve: ${String(operation.fails.typeRef)}`,
					),
				);
			}
		}
		for (const side of ["pre", "post"]) {
			const refs = Array.isArray(operation[side]) ? operation[side] : [];
			for (const [r, ref] of refs.entries()) {
				if (!clauseIds.has(ref)) {
					out.push(
						diagnostic(
							"DANGLING_CLAUSE_REF",
							`${at}/operations/${o}/${side}/${r}`,
							`${side} references clauseId ${String(ref)}, which this type does not declare`,
						),
					);
				}
			}
		}
	}
}

function checkCompositeCycles(ir, out) {
	const edges = new Map();
	const definitions = Array.isArray(ir.types) ? ir.types : [];
	for (const [t, definition] of definitions.entries()) {
		if (!isObject(definition)) continue;
		const list = [];
		for (const [i, relationship] of (Array.isArray(definition.relationships)
			? definition.relationships
			: []
		).entries()) {
			if (isObject(relationship) && relationship.composite === true) {
				list.push({
					target: String(
						isObject(relationship.targetEnd)
							? relationship.targetEnd.type
							: undefined,
					),
					pointer: pointer("ir", "types", t, "relationships", i),
				});
			}
		}
		edges.set(String(definition.identity), list);
	}
	const state = new Map();
	const visit = (node, depth) => {
		if (depth > DEPTH_LIMIT) {
			out.push(
				diagnostic(
					"DEPTH_LIMIT_EXCEEDED",
					pointer("ir", "types"),
					`composite relationship expansion exceeded the declared depth limit of ${DEPTH_LIMIT}`,
				),
			);
			return;
		}
		state.set(node, "open");
		for (const edge of edges.get(node) ?? []) {
			const status = state.get(edge.target);
			if (status === "open") {
				out.push(
					diagnostic(
						"COMPOSITE_CYCLE",
						`${edge.pointer}/targetEnd/type`,
						`composite relationship closes a cycle at ${edge.target}`,
					),
				);
			} else if (status === undefined && edges.has(edge.target)) {
				visit(edge.target, depth + 1);
			}
		}
		state.set(node, "done");
	};
	for (const node of edges.keys()) if (!state.has(node)) visit(node, 0);
}

/* ---------------------------------------------------- package graph ---- */

function checkPackageContext(bundle, ir, types, out) {
	const manifest = bundle.manifest;
	const selectedGraph = bundle.packageGraph;
	const profile = bundle.profile;
	const mappings = Array.isArray(bundle.mappings) ? bundle.mappings : [];
	const policy = bundle.consumerPolicy;

	if (isObject(selectedGraph)) {
		const resolved = new Set(
			(Array.isArray(selectedGraph.packages) ? selectedGraph.packages : [])
				.filter(isObject)
				.map((entry) => entry.identity),
		);
		if (isObject(manifest)) {
			for (const [i, entry] of (Array.isArray(manifest.imports)
				? manifest.imports
				: []
			).entries()) {
				if (isObject(entry) && !resolved.has(entry.packageIdentity)) {
					out.push(
						diagnostic(
							"UNRESOLVED_IMPORT",
							pointer("manifest", "imports", i, "packageIdentity"),
							`import ${String(entry.packageIdentity)} is not resolved by the package graph`,
						),
					);
				}
			}
		}
		const graph = new Map();
		for (const entry of (Array.isArray(selectedGraph.packages)
			? selectedGraph.packages
			: []
		).filter(isObject)) {
			graph.set(
				entry.identity,
				Array.isArray(entry.imports) ? entry.imports : [],
			);
		}
		const state = new Map();
		const indexOf = new Map(
			(Array.isArray(selectedGraph.packages) ? selectedGraph.packages : [])
				.filter(isObject)
				.map((entry, index) => [entry.identity, index]),
		);
		const visit = (node, depth) => {
			if (depth > DEPTH_LIMIT) {
				out.push(
					diagnostic(
						"DEPTH_LIMIT_EXCEEDED",
						pointer(
							"packageGraph",
							"packages",
							indexOf.get(node) ?? 0,
							"imports",
						),
						`package graph expansion exceeded the declared depth limit of ${DEPTH_LIMIT}`,
					),
				);
				return;
			}
			state.set(node, "open");
			for (const dependency of graph.get(node) ?? []) {
				const status = state.get(dependency);
				if (status === "open") {
					out.push(
						diagnostic(
							"PACKAGE_CYCLE",
							pointer(
								"packageGraph",
								"packages",
								indexOf.get(node) ?? 0,
								"imports",
							),
							`the package graph closes a cycle at ${dependency}`,
						),
					);
				} else if (status === undefined && graph.has(dependency)) {
					visit(dependency, depth + 1);
				}
			}
			state.set(node, "done");
		};
		for (const node of graph.keys()) if (!state.has(node)) visit(node, 0);
	}

	const declaredIdentities = mappings.length > 0 ? identitySet(ir) : undefined;
	for (const [m, mapping] of mappings.entries()) {
		if (!isObject(mapping)) continue;
		for (const key of ["sourceType", "targetType"]) {
			if (mapping[key] !== undefined && !types.has(mapping[key])) {
				out.push(
					diagnostic(
						"UNKNOWN_MAPPING_TARGET",
						pointer("mappings", m, key),
						`mapping ${key} names ${String(mapping[key])}, which no type declares`,
					),
				);
			}
		}
		for (const [c, correspondence] of (Array.isArray(mapping.correspondences)
			? mapping.correspondences
			: []
		).entries()) {
			if (
				isObject(correspondence) &&
				!declaredIdentities.has(correspondence.sourceIdentity)
			) {
				out.push(
					diagnostic(
						"UNKNOWN_MAPPING_TARGET",
						pointer("mappings", m, "correspondences", c, "sourceIdentity"),
						`correspondence names ${String(correspondence.sourceIdentity)}, which no declaration owns`,
					),
				);
			}
		}
	}

	if (isObject(profile) && isObject(manifest)) {
		const exported = new Set(
			(Array.isArray(manifest.exports) ? manifest.exports : [])
				.filter(isObject)
				.map((entry) => entry.typeIdentity),
		);
		const allowed = new Set(
			Array.isArray(profile.allowedOmissions) ? profile.allowedOmissions : [],
		);
		const definitions = Array.isArray(ir.types) ? ir.types : [];
		for (const [t, definition] of definitions.entries()) {
			if (!isObject(definition)) continue;
			const roles = Array.isArray(definition.roles) ? definition.roles : [];
			if (!roles.includes("agent-ix:entity")) continue;
			if (
				!exported.has(definition.identity) &&
				!allowed.has(definition.identity)
			) {
				out.push(
					diagnostic(
						"UNDECLARED_LOSS",
						pointer("ir", "types", t, "identity"),
						`${String(definition.identity)} is neither exported nor declared as an allowed omission`,
					),
				);
			}
		}
	}

	if (isObject(policy) && policy.unknownExtensions === "reject") {
		const listed = new Set(Array.isArray(policy.exports) ? policy.exports : []);
		const extensions = Array.isArray(ir.extensions) ? ir.extensions : [];
		for (const [i, extension] of extensions.entries()) {
			if (!isObject(extension) || extension.required !== true) continue;
			if (!listed.has(extension.identity)) {
				out.push(
					diagnostic(
						"UNKNOWN_REQUIRED_EXTENSION",
						pointer("ir", "extensions", i, "identity"),
						`required extension ${String(extension.identity)} is not listed by the consumer policy, which rejects unknown extensions`,
					),
				);
			}
		}
	}
}

function identitySet(ir) {
	const set = new Set();
	for (const [identity] of identityNodes(ir)) set.add(identity);
	return set;
}

/* ---------------------------------------------------------- normalize ----- */

/**
 * Materializes `nullable` as a literal boolean on every field and operation
 * parameter of one type definition, mutating it in place.
 *
 * `nullable` is `true` only where the authored member is the JSON literal
 * `true` (fcd#187): absent, `null`, `false`, a non-zero number, a non-empty
 * string, an array, or an object all materialize `false`. This is the same
 * `=== true` rule the Rust reader (`crates/semantic-ir/src/normalize.rs`),
 * the compiler frontend's `normalizeIr`, the TypeScript backend's
 * `normalizeIrForTarget` apply. A schema-valid `2.0.0`
 * document already requires `nullable` to be a JSON boolean, so this only has
 * visible effect on a document the schema layer has already rejected; `verdict`
 * still calls `normalize` on such a document because the harness compares
 * `normalized` unconditionally. `multiplicity` and `presence` are untouched
 * here: both are schema-required and independently authored (FR-106), and a
 * field missing either is a reader-level refusal in every adapter, not
 * something this function defaults.
 */
function materializeNullable(definition) {
	for (const field of Array.isArray(definition.fields)
		? definition.fields
		: []) {
		if (isObject(field)) field.nullable = field.nullable === true;
	}
	for (const operation of Array.isArray(definition.operations)
		? definition.operations
		: []) {
		if (!isObject(operation)) continue;
		for (const param of Array.isArray(operation.params)
			? operation.params
			: []) {
			if (isObject(param)) param.nullable = param.nullable === true;
		}
	}
}

/**
 * The FR-027 normalized serialization of one IR document.
 *
 * fcd#179: contract 2.0.0 requires `multiplicity`, `presence`, and `nullable`
 * on every field, so a schema-valid document that reaches here already
 * carries all three explicitly, and canonicalization alone reproduces it
 * unchanged. `normalize` still calls `materializeNullable` (fcd#187) because
 * `verdict` computes `normalized` for a schema-invalid document too, where
 * `nullable` may be present but not a boolean, or absent outright; deriving
 * `presence` from `multiplicity` would contradict FR-106 (presence is
 * authored and independent), so neither is touched here.
 */
export function normalize(ir) {
	if (!isObject(ir)) return canonical(ir);
	const cloned = structuredClone(ir);
	cloned.canonicalization = { algorithm: "rfc8785-v1" };
	for (const definition of Array.isArray(cloned.types) ? cloned.types : []) {
		if (isObject(definition)) materializeNullable(definition);
	}
	return canonical(cloned);
}

/* ------------------------------------------------------------- verdict ---- */

/**
 * Decides one input bundle.
 *
 * `schemaDiagnostics` is supplied by the caller (the schema layer lives in
 * `schema-layer.mjs` so that this module stays dependency-free); when it is
 * non-empty the schema layer decided the case and the cross-field rules are
 * not consulted.
 */
export function verdict(bundle, schemaRows = []) {
	if (!isObject(bundle) || !isObject(bundle.ir)) {
		return {
			contractVersion: null,
			resultState: "invalid",
			diagnostics: render(isObject(bundle) ? bundle : {}, [
				diagnostic(
					"INVALID_DOCUMENT",
					"",
					"the input bundle carries no IR document",
				),
			]),
			normalized: canonical(null),
		};
	}
	const ir = bundle.ir;
	if (schemaRows.length > 0) {
		const rows = schemaRows
			.map((row) => diagnostic("SCHEMA_VIOLATION", row.pointer, row.message))
			.sort(compareDiagnostics);
		return {
			contractVersion: ir.contractVersion ?? null,
			resultState: "invalid",
			diagnostics: render(bundle, rows),
			normalized: normalize(ir),
		};
	}

	const out = [];
	const { byIdentity } = indexTypes(ir);
	// The root package is the document's own package: its exports provide no
	// target, as the compiler's resolver collects the provided set from the
	// imported packages alone.
	const foreignExports = new Set([
		...(isObject(bundle.packageGraph) &&
		Array.isArray(bundle.packageGraph.packages)
			? bundle.packageGraph.packages
					.filter(isObject)
					.filter((entry) => entry.identity !== bundle.packageGraph.rootPackage)
					.flatMap((entry) =>
						Array.isArray(entry.exports) ? entry.exports : [],
					)
			: []),
	]);

	const seen = new Map();
	for (const [identity, at] of identityNodes(ir)) {
		if (typeof identity !== "string") continue;
		if (seen.has(identity)) {
			out.push(
				diagnostic(
					"DUPLICATE_IDENTITY",
					at,
					`identity ${identity} is already declared at ${seen.get(identity)}`,
				),
			);
		} else {
			seen.set(identity, at);
		}
	}

	for (const [t, definition] of (Array.isArray(ir.types)
		? ir.types
		: []
	).entries()) {
		if (isObject(definition))
			TYPE_AT.set(definition, pointer("ir", "types", t));
	}
	for (const [t, definition] of (Array.isArray(ir.types)
		? ir.types
		: []
	).entries()) {
		if (isObject(definition)) {
			checkTypeDefinition(
				definition,
				pointer("ir", "types", t),
				byIdentity,
				foreignExports,
				out,
			);
		}
	}
	checkCompositeCycles(ir, out);

	for (const [i, occurrence] of (Array.isArray(ir.occurrences)
		? ir.occurrences
		: []
	).entries()) {
		if (isObject(occurrence) && !byIdentity.has(occurrence.definition)) {
			out.push(
				diagnostic(
					"UNRESOLVED_OCCURRENCE_DEFINITION",
					pointer("ir", "occurrences", i, "definition"),
					`occurrence definition does not resolve: ${String(occurrence.definition)}`,
				),
			);
		}
	}

	checkPackageContext(bundle, ir, byIdentity, out);

	const sorted = out.sort(compareDiagnostics);
	const errors = sorted.filter((entry) => entry.severity === "error");
	const resultState =
		sorted.length === 0 ? "success" : errors.length > 0 ? "invalid" : "lossy";
	return {
		contractVersion: ir.contractVersion ?? null,
		resultState,
		diagnostics: render(bundle, sorted),
		normalized: normalize(ir),
	};
}

/** Compare canonical decimal wire values using integer coefficients. */
function compareDecimalWire(leftWire, rightWire) {
	const parts = (wire) => {
		const negative = wire.startsWith("-");
		const [whole, fraction = ""] = (negative ? wire.slice(1) : wire).split(".");
		return {
			coefficient: BigInt(`${negative ? "-" : ""}${whole}${fraction}`),
			scale: fraction.length,
		};
	};
	const left = parts(leftWire);
	const right = parts(rightWire);
	const a = left.coefficient * 10n ** BigInt(right.scale);
	const b = right.coefficient * 10n ** BigInt(left.scale);
	return a < b ? -1 : a > b ? 1 : 0;
}

/**
 * Decides one generated numeric instance against the IR type graph. This is
 * deliberately separate from `verdict`: the latter validates an IR document,
 * while this small instance seam applies the declared scalar constraints to a
 * record value so backend probes can be compared with an independent oracle.
 */
function enumMemberEquals(scalar, member, value) {
	if (scalar === "integer") {
		if (typeof value === "string" && /^(0|-?[1-9][0-9]*)$/.test(value))
			return BigInt(member) === BigInt(value);
		return (
			typeof value === "number" &&
			Number.isSafeInteger(value) &&
			BigInt(member) === BigInt(value)
		);
	}
	if (scalar === "float32")
		return (
			typeof value === "number" &&
			Number.isFinite(Math.fround(value)) &&
			Math.fround(member) === Math.fround(value)
		);
	if (scalar === "float64")
		return (
			typeof value === "number" && Number.isFinite(value) && member === value
		);
	if (scalar === "decimal") {
		if (typeof value !== "string") return false;
		return compareDecimalWire(member, value) === 0;
	}
	return typeof member === typeof value && member === value;
}

export function admitInstance(bundle, typeIdentity, record, options = {}) {
	const structural = (code) => `agent-ix.typescript-backend.${code}`;
	if (!isObject(bundle) || !isObject(bundle.ir))
		return { ok: false, code: structural("INVALID_DOCUMENT") };
	const { byIdentity } = indexTypes(bundle.ir);
	const root = byIdentity.get(typeIdentity);
	const field = Array.isArray(root?.fields)
		? root.fields.find((one) => one?.name === "value")
		: undefined;
	if (!isObject(field))
		return { ok: false, code: structural("UNRESOLVED_FIELD") };
	const raw = isObject(record) ? record.value : undefined;
	if (raw === undefined)
		return { ok: false, code: structural("MISSING_VALUE") };
	const values = options.nesting === "collection" ? raw : [raw];
	if (options.nesting === "collection" && !Array.isArray(values))
		return { ok: false, code: structural("INVALID_COLLECTION") };
	const resolved = resolve(byIdentity, field.typeRef);
	if (resolved.status !== "resolved")
		return { ok: false, code: structural("UNRESOLVED_TYPE_REF") };
	const scalar = resolved.scalar;
	const definitions = resolved.chain
		.map((identity) => byIdentity.get(identity))
		.filter((one) => isObject(one));
	const safeInteger = 2n ** 53n - 1n;
	let effectiveLower;
	let effectiveUpper;
	let lowerConstraint;
	let upperConstraint;
	if (scalar === "integer") {
		for (const definition of [field, ...definitions]) {
			for (const constraint of Array.isArray(definition.constraints)
				? definition.constraints
				: []) {
				if (
					!isObject(constraint) ||
					!["min", "max", "exclusiveMin", "exclusiveMax"].includes(
						String(constraint.keyword),
					)
				)
					continue;
				const operand = BigInt(constraint.operands?.value);
				if (
					constraint.keyword === "min" &&
					(effectiveLower === undefined || operand > effectiveLower)
				) {
					effectiveLower = operand;
					lowerConstraint = constraint;
				}
				if (
					constraint.keyword === "exclusiveMin" &&
					(effectiveLower === undefined || operand + 1n > effectiveLower)
				) {
					effectiveLower = operand + 1n;
					lowerConstraint = constraint;
				}
				if (
					constraint.keyword === "max" &&
					(effectiveUpper === undefined || operand < effectiveUpper)
				) {
					effectiveUpper = operand;
					upperConstraint = constraint;
				}
				if (
					constraint.keyword === "exclusiveMax" &&
					(effectiveUpper === undefined || operand - 1n < effectiveUpper)
				) {
					effectiveUpper = operand - 1n;
					upperConstraint = constraint;
				}
			}
		}
	}
	if (effectiveLower === undefined) effectiveLower = -safeInteger;
	if (effectiveUpper === undefined) effectiveUpper = safeInteger;
	const hasExplicitLower = lowerConstraint !== undefined;
	const hasExplicitUpper = upperConstraint !== undefined;
	const effectiveRangeFailure =
		effectiveLower > effectiveUpper
			? (lowerConstraint ?? upperConstraint)
			: undefined;
	const integerWireIsString =
		scalar === "integer" &&
		(effectiveLower < -safeInteger ||
			effectiveLower > safeInteger ||
			effectiveUpper < -safeInteger ||
			effectiveUpper > safeInteger);
	for (const value of values) {
		if (value === null) {
			if (options.nullable === true) continue;
			return { ok: false, code: structural("NULL_NOT_PERMITTED") };
		}
		let numeric = value;
		if (scalar === "integer") {
			if (integerWireIsString) {
				if (typeof value !== "string" || !/^(0|-?[1-9][0-9]*)$/.test(value))
					return { ok: false, code: structural("NOT_AN_INTEGER") };
				try {
					numeric = BigInt(value);
				} catch {
					return { ok: false, code: structural("NOT_AN_INTEGER") };
				}
			} else if (typeof value !== "number") {
				return { ok: false, code: structural("NOT_A_NUMBER") };
			} else if (!Number.isSafeInteger(value)) {
				return { ok: false, code: structural("INTEGER_OUT_OF_SAFE_RANGE") };
			} else {
				numeric = BigInt(value);
			}
		} else if (scalar === "float32" || scalar === "float64") {
			if (typeof value !== "number" || Number.isNaN(value))
				return { ok: false, code: structural("NOT_A_NUMBER_VALUE") };
			if (!Number.isFinite(value))
				return { ok: false, code: structural("NOT_FINITE") };
			numeric = scalar === "float32" ? Math.fround(value) : value;
			if (!Number.isFinite(numeric))
				return { ok: false, code: structural("NOT_A_NUMBER_VALUE") };
		} else if (scalar === "decimal") {
			const policy = decimalPolicyFor(byIdentity, field, resolved);
			const canonical =
				typeof value === "string" &&
				/^-?(0|[1-9][0-9]*)(\.[0-9]+)?$/.test(value) &&
				!/^-0(?:\.0+)?$/.test(value);
			const unsigned = canonical ? value.replace(/^-/, "") : "";
			const [whole, fraction = ""] = unsigned.split(".");
			if (
				!canonical ||
				!policy ||
				(whole === "0" ? 0 : whole.length) > policy.precision - policy.scale ||
				fraction.length > policy.scale
			)
				return { ok: false, code: structural("SHAPE_MISMATCH") };
		} else if (scalar === "boolean" || scalar === "string") {
			if (typeof value !== scalar)
				return { ok: false, code: structural("SHAPE_MISMATCH") };
		}
		let length = 0;
		if (scalar === "string") {
			for (const _ of value) length += 1;
		}
		for (const definition of [field, ...definitions]) {
			const constraints = Array.isArray(definition.constraints)
				? definition.constraints
				: [];
			let firstFailure;
			for (const constraint of constraints) {
				if (scalar === "string") {
					const minimum =
						constraint?.keyword === "nonEmpty"
							? 1
							: constraint?.keyword === "minLength"
								? constraint.operands?.value
								: 0;
					const maximum =
						constraint?.keyword === "maxLength"
							? constraint.operands?.value
							: Infinity;
					if (length < minimum || length > maximum)
						return { ok: false, code: constraint.diagnosticCode };
				}
				if (
					!isObject(constraint) ||
					!["min", "max", "exclusiveMin", "exclusiveMax"].includes(
						String(constraint.keyword),
					)
				)
					continue;
				const operand =
					scalar === "integer"
						? BigInt(constraint.operands?.value)
						: Number(constraint.operands?.value);
				const ordering =
					scalar === "decimal"
						? compareDecimalWire(value, constraint.operands?.value)
						: numeric < operand
							? -1
							: numeric > operand
								? 1
								: 0;
				const violated =
					constraint.keyword === "min"
						? ordering < 0
						: constraint.keyword === "max"
							? ordering > 0
							: constraint.keyword === "exclusiveMin"
								? ordering <= 0
								: ordering >= 0;
				if (violated) {
					const failure = { ok: false, code: constraint.diagnosticCode };
					if (
						(constraint.keyword === "exclusiveMin" ||
							constraint.keyword === "exclusiveMax") &&
						ordering === 0
					)
						return failure;
					firstFailure ??= failure;
				}
			}
			if (firstFailure) return firstFailure;
		}
		if (effectiveRangeFailure)
			return { ok: false, code: effectiveRangeFailure.diagnosticCode };
		if (scalar === "integer") {
			if (!hasExplicitLower && numeric < effectiveLower)
				return {
					ok: false,
					code: "agent-ix.typescript-backend.INTEGER_OUT_OF_SAFE_RANGE",
				};
			if (!hasExplicitUpper && numeric > effectiveUpper)
				return {
					ok: false,
					code: "agent-ix.typescript-backend.INTEGER_OUT_OF_SAFE_RANGE",
				};
		}
		for (const constraint of [
			...(Array.isArray(field.constraints) ? field.constraints : []),
			...definitions.flatMap((definition) =>
				Array.isArray(definition.constraints) ? definition.constraints : [],
			),
		]) {
			if (constraint?.keyword !== "enumValues") continue;
			const members = Array.isArray(constraint.operands?.values)
				? constraint.operands.values
				: [];
			if (!members.some((member) => enumMemberEquals(scalar, member, value)))
				return { ok: false, code: constraint.diagnosticCode };
		}
	}
	return { ok: true, code: "OK" };
}

/* ------------------------------------------------------ compatibility ----- */

function fieldIndex(ir) {
	const index = new Map();
	for (const definition of Array.isArray(ir.types) ? ir.types : []) {
		if (!isObject(definition)) continue;
		for (const field of Array.isArray(definition.fields)
			? definition.fields
			: []) {
			if (isObject(field)) index.set(field.identity, { definition, field });
		}
	}
	return index;
}

/** Members of a type definition the classifier models change-by-change. */
const MODELLED_TYPE_MEMBERS = [
	"constraints",
	"displayName",
	"fields",
	"identity",
	"items",
	"kind",
	"operations",
	"origin",
	"positions",
	"relationships",
	"scalar",
	"target",
	"unknownPolicy",
	"values",
	"variants",
];

/** Members of a field the classifier models change-by-change. */
const MODELLED_FIELD_MEMBERS = [
	"constraints",
	"defaultKind",
	"defaultValue",
	"identity",
	"multiplicity",
	"name",
	"nullable",
	"origin",
	"presence",
	"typeRef",
	"unit",
];

/**
 * The part of a node no classification rule reads.
 *
 * A difference here is a real change the classifier cannot name, so it is
 * `unknown` rather than silence: the contract keeps an unclassifiable change
 * visible because it prevents a compatible promotion.
 */
function residue(node, modelled) {
	if (!isObject(node)) return canonical(node);
	const copy = { ...node };
	for (const member of modelled) delete copy[member];
	return canonical(copy);
}

function moreRestrictive(left, right) {
	return CLASSIFICATION_ORDER.indexOf(left) <=
		CLASSIFICATION_ORDER.indexOf(right)
		? left
		: right;
}

function constraintSubject(types, identity, local) {
	const shape = resolve(types, identity);
	if (shape.status !== "resolved" || shape.kind === "reference") return;
	const chain = shape.chain.map((name) => types.get(name)).filter(isObject);
	const terminal = shape.chain.at(-1);
	return {
		terminal,
		scalar:
			terminal === "ix://filament/native/Rational" ? undefined : shape.scalar,
		decimal: [local, ...chain].find((node) => node?.decimal)?.decimal,
		unit: [local, ...chain].find((node) => node?.unit)?.unit,
		constraints: [local, ...chain].flatMap((node) =>
			Array.isArray(node?.constraints) ? node.constraints : [],
		),
	};
}

function constraintInterval(subject) {
	const safe = BigInt(Number.MAX_SAFE_INTEGER);
	const scalar = subject.scalar;
	const policy = subject.decimal;
	if (
		scalar !== "string" &&
		scalar !== "integer" &&
		!(
			scalar === "decimal" &&
			Number.isInteger(policy?.precision) &&
			Number.isInteger(policy?.scale) &&
			policy.precision >= 1 &&
			policy.precision <= 38 &&
			policy.scale >= 0 &&
			policy.scale <= policy.precision
		)
	)
		return;
	let lower;
	let upper;
	for (const constraint of subject.constraints) {
		const keyword = constraint.keyword;
		if (
			!isObject(constraint.operands) ||
			Object.keys(constraint.operands).length !==
				(keyword === "nonEmpty" ? 0 : 1)
		)
			return;
		const operand = constraint.operands?.value;
		let value;
		if (scalar === "string") {
			if (keyword === "nonEmpty") value = 1n;
			else if (
				(keyword === "minLength" || keyword === "maxLength") &&
				Number.isSafeInteger(operand) &&
				operand >= 0
			)
				value = BigInt(operand);
			else return;
		} else {
			if (
				!["min", "max", "exclusiveMin", "exclusiveMax"].includes(keyword) ||
				typeof operand !== "string"
			)
				return;
			const [whole, fraction = ""] = operand.split(".");
			const scale = scalar === "decimal" ? policy.scale : 0;
			if (
				!/^-?(0|[1-9][0-9]*)$/.test(whole) ||
				!/^\d*$/.test(fraction) ||
				fraction.length > scale
			)
				return;
			value = BigInt(whole) * 10n ** BigInt(scale);
			const tail = BigInt(fraction.padEnd(scale, "0") || "0");
			value += operand.startsWith("-") ? -tail : tail;
		}
		if (["min", "exclusiveMin", "minLength", "nonEmpty"].includes(keyword)) {
			if (keyword === "exclusiveMin") value += 1n;
			if (lower === undefined || value > lower) lower = value;
		} else {
			if (keyword === "exclusiveMax") value -= 1n;
			if (upper === undefined || value < upper) upper = value;
		}
	}
	const wide =
		scalar === "integer" &&
		[lower, upper].some(
			(value) => value !== undefined && (value < -safe || value > safe),
		);
	const max =
		scalar === "decimal" ? 10n ** BigInt(policy.precision) - 1n : safe;
	const min = scalar === "string" ? 0n : -max;
	if (scalar === "decimal") {
		if (lower === undefined || lower < min) lower = min;
		if (upper === undefined || upper > max) upper = max;
	}
	if (scalar === "string")
		return { lower: lower ?? 0n, upper: upper ?? 2n ** 127n - 1n, wide };
	return { lower: lower ?? min, upper: upper ?? max, wide };
}

function boundedChange(before, after) {
	if (
		!before ||
		!after ||
		before.scalar !== after.scalar ||
		canonical(before.decimal ?? null) !== canonical(after.decimal ?? null)
	)
		return;
	const old = constraintInterval(before);
	const next = constraintInterval(after);
	if (!old || !next) return;
	const oldEmpty = old.lower > old.upper;
	const nextEmpty = next.lower > next.upper;
	if (oldEmpty) return nextEmpty ? "patch" : "additive";
	if (
		nextEmpty ||
		old.wide !== next.wide ||
		next.lower > old.lower ||
		next.upper < old.upper
	)
		return "breaking";
	return next.lower < old.lower || next.upper > old.upper
		? "additive"
		: "patch";
}

/**
 * The disposition of an edited constraint list, from the change of its domain.
 *
 * Widening is `conditional`, except that a string length bound which was only
 * removed is `additive` (FR-051-AC-47).
 */
function editedBounds(before, after, prior, next) {
	const bounds = boundedChange(before, after);
	if (bounds !== "additive") return bounds;
	const content = (constraint) =>
		canonical([constraint.identity, constraint.keyword, constraint.operands]);
	const kept = new Set((prior ?? []).filter(isObject).map(content));
	return after.scalar === "string" &&
		(next ?? []).filter(isObject).every((entry) => kept.has(content(entry)))
		? "additive"
		: "conditional";
}

function aliasChange(before, after) {
	if (
		!before ||
		!after ||
		before.terminal !== after.terminal ||
		before.scalar !== after.scalar ||
		canonical(before.decimal ?? null) !== canonical(after.decimal ?? null) ||
		canonical(before.unit ?? null) !== canonical(after.unit ?? null)
	)
		return "breaking";
	const keys = (subject) =>
		new Set(
			subject.constraints.map((constraint) =>
				canonical([constraint.keyword, constraint.operands]),
			),
		);
	const old = keys(before);
	const next = keys(after);
	const onlyDropped = [...next].every((key) => old.has(key));
	if (onlyDropped && old.size === next.size) return "patch";
	const bounded = boundedChange(before, after);
	if (bounded === "breaking" || bounded === "additive") return bounded;
	return onlyDropped ? "additive" : "conditional";
}

function keywordChanged(before, after) {
	const byIdentity = new Map(
		(Array.isArray(before) ? before : [])
			.filter(isObject)
			.map((constraint) => [constraint.identity, constraint.keyword]),
	);
	return (Array.isArray(after) ? after : [])
		.filter(isObject)
		.some(
			(constraint) =>
				byIdentity.has(constraint.identity) &&
				byIdentity.get(constraint.identity) !== constraint.keyword,
		);
}

/**
 * Classifies the IR-visible change between two documents (FR-036).
 *
 * The IR surface only: `compatibility-report.schema.json` and FR-025 remain the
 * authority for profile, mapping, representation, target, and consumer
 * evidence, and this classification never overrides one.
 */
export function classify(beforeBundle, afterBundle) {
	const before = isObject(beforeBundle?.ir) ? beforeBundle.ir : {};
	const after = isObject(afterBundle?.ir) ? afterBundle.ir : {};
	const policy = isObject(afterBundle?.consumerPolicy)
		? afterBundle.consumerPolicy
		: undefined;
	const preservesUnknown =
		isObject(policy) &&
		(policy.unknownExtensions === "preserve" ||
			policy.unknownExtensions === "surface");
	const changes = [];
	const record = (classification, at, message) =>
		changes.push({ classification, pointer: at, message });

	const beforeTypes = indexTypes(before).byIdentity;
	const afterIndexed = indexTypes(after);
	const afterTypes = afterIndexed.byIdentity;
	const afterIndex = afterIndexed.indexOf;
	const referenceChange = (old, next, member) =>
		old[member] === next[member]
			? "patch"
			: aliasChange(
					constraintSubject(beforeTypes, old[member], old),
					constraintSubject(afterTypes, next[member], next),
				);

	for (const identity of beforeTypes.keys()) {
		if (!afterTypes.has(identity)) {
			record(
				"breaking",
				pointer("ir", "types"),
				`type ${identity} was removed`,
			);
		}
	}
	for (const [identity, definition] of afterTypes) {
		const at = pointer("ir", "types", afterIndex.get(identity) ?? 0);
		const prior = beforeTypes.get(identity);
		if (!prior) {
			record("additive", at, `type ${identity} was added`);
			continue;
		}
		if (canonical(prior.kind ?? null) !== canonical(definition.kind ?? null)) {
			record("breaking", `${at}/kind`, `type ${identity} changed kind`);
		}
		if (prior.scalar !== definition.scalar) {
			record(
				"breaking",
				`${at}/scalar`,
				`type ${identity} changed scalar from ${String(prior.scalar)} to ${String(definition.scalar)}`,
			);
		}
		for (const member of ["target", "items", "values"]) {
			if (prior[member] !== definition[member]) {
				record(
					member === "target" && prior.kind === "reference"
						? "breaking"
						: referenceChange(prior, definition, member),
					`${at}/${member}`,
					`type ${identity} changed ${member} from ${String(prior[member])} to ${String(definition[member])}`,
				);
			}
		}
		const oldPositions = Array.isArray(prior.positions) ? prior.positions : [];
		const newPositions = Array.isArray(definition.positions)
			? definition.positions
			: [];
		if (oldPositions.length !== newPositions.length) {
			record(
				"breaking",
				`${at}/positions`,
				`type ${identity} changed position count`,
			);
		} else {
			for (const [p, position] of newPositions.entries()) {
				const previous = oldPositions[p];
				if (
					previous.identity !== position.identity ||
					previous.typeRef !== position.typeRef
				) {
					record(
						previous.identity === position.identity
							? referenceChange(previous, position, "typeRef")
							: "breaking",
						`${at}/positions/${p}`,
						`type ${identity} changed position ${position.identity}`,
					);
				}
			}
		}
		const priorRelationships = new Map(
			(Array.isArray(prior.relationships) ? prior.relationships : [])
				.filter(isObject)
				.map((entry) => [entry.identity, entry]),
		);
		for (const [r, relationship] of (Array.isArray(definition.relationships)
			? definition.relationships
			: []
		).entries()) {
			if (!isObject(relationship)) continue;
			if (!priorRelationships.has(relationship.identity)) {
				record(
					"conditional",
					`${at}/relationships/${r}`,
					`relationship ${relationship.identity} was added`,
				);
			}
			priorRelationships.delete(relationship.identity);
		}
		for (const gone of priorRelationships.keys()) {
			record(
				"breaking",
				`${at}/relationships`,
				`relationship ${gone} was removed`,
			);
		}
		const priorOperations = new Map(
			(Array.isArray(prior.operations) ? prior.operations : [])
				.filter(isObject)
				.map((entry) => [entry.identity, entry]),
		);
		for (const [o, operation] of (Array.isArray(definition.operations)
			? definition.operations
			: []
		).entries()) {
			if (!isObject(operation)) continue;
			const priorOperation = priorOperations.get(operation.identity);
			if (!priorOperation) {
				record(
					"additive",
					`${at}/operations/${o}`,
					`operation ${operation.identity} was added`,
				);
			} else if (
				canonical(
					(Array.isArray(priorOperation.params)
						? priorOperation.params
						: []
					).map((param) => [param.name, param.typeRef]),
				) !==
				canonical(
					(Array.isArray(operation.params) ? operation.params : []).map(
						(param) => [param.name, param.typeRef],
					),
				)
			) {
				record(
					"breaking",
					`${at}/operations/${o}/params`,
					`operation ${operation.identity} changed its parameter list`,
				);
			}
			if (
				priorOperation &&
				canonical(priorOperation.fails ?? null) !==
					canonical(operation.fails ?? null)
			) {
				record(
					"breaking",
					`${at}/operations/${o}/fails`,
					`operation ${operation.identity} changed its declared failure type`,
				);
			}
			priorOperations.delete(operation.identity);
		}
		for (const gone of priorOperations.keys()) {
			record("breaking", `${at}/operations`, `operation ${gone} was removed`);
		}
		if (prior.unknownPolicy !== definition.unknownPolicy) {
			const tightened =
				definition.unknownPolicy === "reject" &&
				prior.unknownPolicy !== "reject";
			record(
				tightened ? "breaking" : "conditional",
				`${at}/unknownPolicy`,
				`type ${identity} changed unknown policy from ${prior.unknownPolicy} to ${definition.unknownPolicy}`,
			);
		}
		if (prior.displayName !== definition.displayName) {
			record(
				"patch",
				`${at}/displayName`,
				`type ${identity} was renamed for display`,
			);
		}
		const priorVariants = new Map(
			(Array.isArray(prior.variants) ? prior.variants : [])
				.filter(isObject)
				.map((variant) => [variant.identity, variant]),
		);
		for (const [v, variant] of (Array.isArray(definition.variants)
			? definition.variants
			: []
		).entries()) {
			if (!isObject(variant)) continue;
			const previous = priorVariants.get(variant.identity);
			if (!previous) {
				record(
					preservesUnknown ? "additive" : "breaking",
					`${at}/variants/${v}`,
					`variant ${variant.identity} was added`,
				);
			} else if (
				previous.name !== variant.name ||
				previous.payloadType !== variant.payloadType
			) {
				record(
					previous.name === variant.name
						? referenceChange(previous, variant, "payloadType")
						: "breaking",
					`${at}/variants/${v}`,
					`variant ${variant.identity} changed`,
				);
			}
		}
		const priorConstraints = new Map(
			(Array.isArray(prior.constraints) ? prior.constraints : [])
				.filter(isObject)
				.map((entry) => [entry.identity, entry]),
		);
		const bounds = editedBounds(
			constraintSubject(beforeTypes, identity),
			constraintSubject(afterTypes, identity),
			prior.constraints,
			definition.constraints,
		);
		for (const [c, constraint] of (Array.isArray(definition.constraints)
			? definition.constraints
			: []
		).entries()) {
			if (!isObject(constraint)) continue;
			const priorConstraint = priorConstraints.get(constraint.identity);
			if (!priorConstraint) {
				record(
					bounds ?? "conditional",
					`${at}/constraints/${c}`,
					`constraint ${constraint.identity} was added`,
				);
			} else if (priorConstraint.keyword !== constraint.keyword) {
				record(
					"breaking",
					`${at}/constraints/${c}/keyword`,
					`constraint ${constraint.identity} changed its keyword`,
				);
			} else if (
				canonical(priorConstraint.operands) !== canonical(constraint.operands)
			) {
				record(
					bounds ?? "conditional",
					`${at}/constraints/${c}/operands`,
					`constraint ${constraint.identity} changed its operands`,
				);
			}
		}
		if (
			residue(prior, MODELLED_TYPE_MEMBERS) !==
			residue(definition, MODELLED_TYPE_MEMBERS)
		) {
			record(
				"unknown",
				at,
				`type ${identity} changed a member no compatibility rule classifies`,
			);
		}
		for (const identityOfConstraint of priorConstraints.keys()) {
			const still = (
				Array.isArray(definition.constraints) ? definition.constraints : []
			)
				.filter(isObject)
				.some((entry) => entry.identity === identityOfConstraint);
			if (!still) {
				record(
					bounds ?? "additive",
					`${at}/constraints`,
					`constraint ${identityOfConstraint} was relaxed away`,
				);
			}
		}
	}

	const beforeFields = fieldIndex(before);
	const afterFields = fieldIndex(after);
	for (const [identity, { definition }] of beforeFields) {
		if (!afterFields.has(identity)) {
			record(
				"breaking",
				pointer(
					"ir",
					"types",
					afterIndex.get(definition.identity) ?? 0,
					"fields",
				),
				`field ${identity} was removed`,
			);
		}
	}
	for (const [identity, { definition, field }] of afterFields) {
		const typeAt = pointer(
			"ir",
			"types",
			afterIndex.get(definition.identity) ?? 0,
		);
		const at = `${typeAt}/fields`;
		const prior = beforeFields.get(identity);
		if (!prior) {
			const required = field.presence === "required";
			record(
				required ? "breaking" : "conditional",
				at,
				required
					? `required field ${identity} was added`
					: `optional field ${identity} was added without payload acceptance evidence`,
			);
			continue;
		}
		if (prior.field.typeRef !== field.typeRef) {
			const disposition = aliasChange(
				constraintSubject(beforeTypes, prior.field.typeRef, prior.field),
				constraintSubject(afterTypes, field.typeRef, field),
			);
			record(
				disposition,
				at,
				`field ${identity} moved from ${prior.field.typeRef} to ${field.typeRef}`,
			);
		}
		if (
			canonical(prior.field.constraints ?? []) !==
			canonical(field.constraints ?? [])
		) {
			record(
				keywordChanged(prior.field.constraints, field.constraints)
					? "breaking"
					: (editedBounds(
							constraintSubject(beforeTypes, prior.field.typeRef, prior.field),
							constraintSubject(afterTypes, field.typeRef, field),
							prior.field.constraints,
							field.constraints,
						) ?? "conditional"),
				at,
				`field ${identity} changed its constraints`,
			);
		}
		if (prior.field.unit !== field.unit) {
			record(
				"breaking",
				at,
				`field ${identity} changed unit from ${String(prior.field.unit)} to ${String(field.unit)}`,
			);
		}
		if (
			prior.field.defaultKind !== field.defaultKind ||
			canonical(prior.field.defaultValue) !== canonical(field.defaultValue)
		) {
			record("conditional", at, `field ${identity} changed its default`);
		}
		if (prior.field.nullable !== field.nullable) {
			record("breaking", at, `field ${identity} changed nullability`);
		}
		const priorLower = isObject(prior.field.multiplicity)
			? Number(prior.field.multiplicity.lower)
			: prior.field.presence === "optional"
				? 0
				: 1;
		const nowLower = isObject(field.multiplicity)
			? Number(field.multiplicity.lower)
			: field.presence === "optional"
				? 0
				: 1;
		if (nowLower > priorLower) {
			record("breaking", at, `field ${identity} became required`);
		} else if (nowLower < priorLower) {
			record("additive", at, `field ${identity} became optional`);
		}
		if (
			residue(prior.field, MODELLED_FIELD_MEMBERS) !==
			residue(field, MODELLED_FIELD_MEMBERS)
		) {
			record(
				"unknown",
				at,
				`field ${identity} changed a member no compatibility rule classifies`,
			);
		}
	}

	const priorExtensions = new Map(
		(Array.isArray(before.extensions) ? before.extensions : [])
			.filter(isObject)
			.map((entry) => [entry.identity, entry]),
	);
	for (const [e, extension] of (Array.isArray(after.extensions)
		? after.extensions
		: []
	).entries()) {
		if (!isObject(extension)) continue;
		if (!priorExtensions.has(extension.identity)) {
			record(
				extension.required === true ? "breaking" : "additive",
				pointer("ir", "extensions", e),
				`${extension.required === true ? "required" : "optional"} extension ${extension.identity} was added`,
			);
		}
		priorExtensions.delete(extension.identity);
	}
	for (const gone of priorExtensions.keys()) {
		record(
			"breaking",
			pointer("ir", "extensions"),
			`extension ${gone} was removed`,
		);
	}

	if (before.package?.identity !== after.package?.identity) {
		record(
			"breaking",
			pointer("ir", "package", "identity"),
			"package identity changed",
		);
	}
	if (before.contractVersion !== after.contractVersion) {
		record(
			"conditional",
			pointer("ir", "contractVersion"),
			`contract version moved from ${before.contractVersion} to ${after.contractVersion}`,
		);
	}

	changes.sort(
		(left, right) =>
			compareCodeUnits(left.pointer, right.pointer) ||
			compareCodeUnits(left.message, right.message),
	);
	const classification = changes.reduce(
		(worst, change) => moreRestrictive(worst, change.classification),
		"patch",
	);
	return { classification, changes };
}

/**
 * Whether a bound operand fits its scalar. Integer and decimal value sites use
 * canonical strings; float value sites use finite JSON numbers.
 */
function operandAdmitted(numeric, scalar, value, policy) {
	if (!numeric) return typeof value === "string";
	if (scalar === "float32")
		return (
			typeof value === "number" &&
			Number.isFinite(value) &&
			Math.fround(value) === value
		);
	if (scalar === "decimal") return decimalAdmitted(value, policy);
	if (scalar === "float64")
		return typeof value === "number" && Number.isFinite(value);
	return (
		typeof value === "string" &&
		/^(0|-?[1-9][0-9]*)$/.test(value) &&
		(() => {
			try {
				const parsed = BigInt(value);
				return parsed >= -(2n ** 127n) && parsed <= 2n ** 127n - 1n;
			} catch {
				return false;
			}
		})()
	);
}

function integerOutsideI128(scalar, value) {
	if (
		scalar !== "integer" ||
		typeof value !== "string" ||
		!/^(0|-?[1-9][0-9]*)$/.test(value)
	)
		return false;
	try {
		const parsed = BigInt(value);
		return parsed < -(2n ** 127n) || parsed > 2n ** 127n - 1n;
	} catch {
		return false;
	}
}

/** The pointer of each type definition, so a policy it carries can be named. */
const TYPE_AT = new WeakMap();

/**
 * Judges the resolution walk from `start` for a decimal policy (FR-144): a
 * walk that ends at a decimal scalar and passes no node carrying `decimal`
 * raises `DECIMAL_POLICY_MISSING` at `site`, and one that passes two raises
 * `DECIMAL_POLICY_CONFLICT` at the `decimal` of the nearer node. `owner` is
 * the field or parameter that starts the walk, with its own pointer `ownerAt`.
 */
function checkDecimalWalk(types, start, owner, ownerAt, site, out) {
	const policies = [];
	if (isObject(owner) && isObject(owner.decimal))
		policies.push(`${ownerAt}/decimal`);
	const seen = new Set();
	let ends = false;
	for (let current = start; typeof current === "string"; ) {
		if (seen.has(current)) break;
		seen.add(current);
		if (current.startsWith("ix://filament/native/")) {
			ends =
				NATIVE_SCALARS.get(current.slice("ix://filament/native/".length)) ===
				"decimal";
			break;
		}
		const definition = types.get(current);
		if (!definition) break;
		if (isObject(definition.decimal) && TYPE_AT.has(definition))
			policies.push(`${TYPE_AT.get(definition)}/decimal`);
		if (definition.kind === "alias") {
			current = definition.target;
			continue;
		}
		ends = definition.kind === "scalar" && definition.scalar === "decimal";
		break;
	}
	if (!ends) return;
	const [code, path, message] =
		policies.length === 0
			? [
					"DECIMAL_POLICY_MISSING",
					site,
					"a decimal subject carries a decimal policy",
				]
			: policies.length > 1
				? [
						"DECIMAL_POLICY_CONFLICT",
						policies[0],
						"a decimal resolution walk carries more than one policy",
					]
				: [];
	if (
		code &&
		!out.some(
			(d) => d.code === `agent-ix.semantic-ir.${code}` && d.pointer === path,
		)
	)
		out.push(diagnostic(code, path, message));
}

/**
 * A node that carries a decimal policy applies it only to a decimal subject
 * (contracts-v1, "Structural model detail"): when the node's own walk resolves
 * to anything but a decimal scalar, the policy raises `DECIMAL_POLICY_CONFLICT`
 * at its `decimal`. A walk that ends at nothing, in a cycle or past the depth
 * limit raises nothing here; the alias at fault reports. `resolved` is the
 * walk from the node's `typeRef` (a member) or from its `target` (an alias).
 */
function checkStrayDecimal(resolved, node, at, out) {
	if (!isObject(node.decimal) || resolved.status !== "resolved") return;
	if (resolved.kind === "scalar" && resolved.scalar === "decimal") return;
	out.push(
		diagnostic(
			"DECIMAL_POLICY_CONFLICT",
			`${at}/decimal`,
			"a decimal policy applies only to a decimal subject",
		),
	);
}

function decimalPolicyFor(types, field, resolved) {
	if (isObject(field?.decimal)) return field.decimal;
	for (const identity of resolved?.chain ?? []) {
		const definition = types.get(identity);
		if (isObject(definition?.decimal)) return definition.decimal;
	}
	return undefined;
}

function decimalAdmitted(value, policy) {
	if (
		typeof value !== "string" ||
		!/^(0|-?(0\.[0-9]*[1-9]|[1-9][0-9]*(\.[0-9]*[1-9])?))$/.test(value) ||
		!policy
	)
		return false;
	const unsigned = value.startsWith("-") ? value.slice(1) : value;
	const [whole, fraction = ""] = unsigned.split(".");
	const integerDigits = whole === "0" ? 0 : whole.length;
	return (
		integerDigits <= policy.precision - policy.scale &&
		fraction.length <= policy.scale
	);
}

/**
 * The code a field's `defaultValue` draws, once at the default, or undefined
 * (contracts-v1, "Numeric scalars"): a member whose `multiplicity.upper` is absent or above 1 holds an array whose
 * elements are each judged as one value and none is `null` unless the subject
 * is `any`; a member whose upper is 1 holds no array unless the subject is `any`; and the spelling rule judges only a numeric
 * subject. An integer outside `i128` is INTEGER_OUTSIDE_I128 whichever element
 * holds it.
 */
function defaultCode(field, resolved, policy) {
	const value = field.defaultValue;
	const invalid = "INVALID_DEFAULT_VALUE";
	// A default that is itself `null` is not judged.
	if (value === null) return undefined;
	const upper = field.multiplicity?.upper;
	const many = !Number.isInteger(upper) || upper > 1;
	const scalar = resolved.kind === "scalar" ? resolved.scalar : undefined;
	// The subject `any` carries any JSON value: an array on a single-valued
	// member and a `null` element are admitted there.
	const any = scalar === "any";
	if (!many) {
		// A member typed by a sequence or tuple holds an array as its one value.
		if (Array.isArray(value) && resolved.kind === "scalar" && !any)
			return invalid;
	} else if (!Array.isArray(value)) return invalid;
	const items = many ? value : [value];
	if (items.some((item) => integerOutsideI128(scalar, item)))
		return "INTEGER_OUTSIDE_I128";
	const broken = items.some(
		(item) =>
			(item === null && !any) || !spellingAdmitted(scalar, item, policy),
	);
	return broken ? invalid : undefined;
}

function spellingAdmitted(scalar, value, policy) {
	if (scalar === "integer") return operandAdmitted(true, scalar, value);
	if (scalar === "float32" || scalar === "float64")
		return operandAdmitted(true, scalar, value);
	if (scalar === "decimal") return decimalAdmitted(value, policy);
	return true;
}

function valueAdmitted(scalar, value, policy) {
	if (scalar === "integer") return operandAdmitted(true, scalar, value);
	if (scalar === "decimal") return decimalAdmitted(value, policy);
	if (scalar === "float32" || scalar === "float64")
		return operandAdmitted(true, scalar, value);
	if (scalar === "boolean") return typeof value === "boolean";
	return true;
}
