import { checkUnitGraph, rationalOperand } from "./unit-graph.mjs";
/**
 * The compiler's IR reader: the cross-field rules a JSON Schema cannot express
 * (FR-050).
 *
 * This is deliberately a *third* implementation. Issue #34 published a
 * test-scoped TypeScript reader and an independent Python one, and TC-514
 * compares all three on every published negative case. If this module imported
 * either of them the agreement would be a tautology; written separately from the
 * requirement text, it is evidence. The schema and FR-027..FR-029 remain the
 * authority — three readers agreeing on a wrong rule is still wrong — so the
 * agreement is a drift guard, not a correctness proof.
 *
 * Every rule below carries the `agent-ix.semantic-ir.*` code the issue #34
 * readers already emit, which is what makes the comparison possible at all.
 */
import {
	bindConstructs,
	declarationOf,
	CONSTRUCT_VOCABULARY,
	constructOnlyMembers,
	isAliasShaped,
	isConstructKind,
	isValueType,
	kindLabel,
	VALUE_TYPE_MEANING,
	presenceOf,
	readDeclaration,
	ruleOf,
} from "../constructs.mjs";
import {
	DEFAULT_LIMITS,
	DIAGNOSTIC_CODES,
	diagnostic,
	fragment,
} from "../diagnostics.mjs";
import {
	applies,
	CORE_CLAUSE_LANGUAGES,
	EDGE_CATEGORIES,
	isKeyword,
	NAMESPACED_LANGUAGE,
} from "./applicability.mjs";

/** Nesting depth, stopping as soon as `bound` is exceeded. */
function depthOf(value, bound, depth = 0) {
	if (depth > bound) return depth;
	if (Array.isArray(value)) {
		let deepest = depth;
		for (const item of value) {
			deepest = Math.max(deepest, depthOf(item, bound, depth + 1));
			if (deepest > bound) return deepest;
		}
		return deepest;
	}
	if (value !== null && typeof value === "object") {
		let deepest = depth;
		for (const item of Object.values(value)) {
			deepest = Math.max(deepest, depthOf(item, bound, depth + 1));
			if (deepest > bound) return deepest;
		}
		return deepest;
	}
	return depth;
}

function isObject(value) {
	return value !== null && typeof value === "object" && !Array.isArray(value);
}

function asArray(value) {
	return Array.isArray(value) ? value.filter(isObject) : [];
}

const RATIONAL_BOUND_KEYWORDS = new Set([
	"minNumerator",
	"maxNumerator",
	"minDenominator",
	"maxDenominator",
]);

/**
 * The contract 2.0.0 `constructs` table and each type's conformance to its
 * construct declaration (FR-142): the checks the published JSON Schema cannot
 * state because they read a second node of the document. Each defect is an
 * `INVALID_IR` at the pointer the Rust reader's schema layer names, the same
 * layer that refuses it there.
 */
function checkConstructs(document, definitions, raise, locusOf) {
	const invalid = (pointer, message, node) =>
		raise(DIAGNOSTIC_CODES.INVALID_IR, `${pointer}: ${message}`, locusOf(node));
	const entries = [];
	const constructs = Array.isArray(document.constructs)
		? document.constructs
		: [];
	constructs.forEach((entry, position) => {
		if (!isObject(entry)) return;
		const entryAt = `/ir/constructs/${position}`;
		let declaration;
		if (entry.construct !== undefined) {
			const read = readDeclaration(entry.construct);
			if (read.declaration === undefined)
				invalid(`${entryAt}/construct${read.pointer}`, read.message);
			else declaration = read.declaration;
		}
		const kind = entry.kind;
		if (
			!isObject(kind) ||
			typeof kind.module !== "string" ||
			typeof kind.name !== "string"
		)
			return;
		const label = kindLabel(kind);
		if (entries.some((one) => one.label === label)) {
			invalid(`${entryAt}/kind`, `constructs declares the kind ${label} once`);
			return;
		}
		entries.push({
			label,
			declaration,
			at: `${entryAt}/kind`,
			used: false,
			meaning: entry.construct?.meaning,
		});
	});

	const construct = constructOnlyMembers();
	const rationalValueTypes = new Set();
	definitions.forEach((definition, position) => {
		const at = `/ir/types/${position}`;
		const label = isConstructKind(definition.kind)
			? kindLabel(definition.kind)
			: undefined;
		const entry = entries.find((one) => one.label === label);
		const declaration = entry?.declaration;
		const rational = definition.scalar === "rational";
		const rationalValueType =
			rational && declaration?.meaning === VALUE_TYPE_MEANING;
		if (rationalValueType) rationalValueTypes.add(definition);
		else {
			if (rational)
				invalid(
					`${at}/scalar`,
					"the Rational scalar requires the value-type construct meaning",
					definition,
				);
			if (Object.hasOwn(definition, "unit"))
				invalid(
					`${at}/unit`,
					"a type-level unit is carried by a Rational value type only",
					definition,
				);
		}
		if (label === undefined) {
			for (const member of construct)
				if (Object.hasOwn(definition, member))
					invalid(
						`${at}/${member}`,
						`${member} is carried by a construct kind only`,
						definition,
					);
			return;
		}
		if (entry === undefined) {
			invalid(
				`${at}/kind`,
				`the kind ${label} names no constructs entry`,
				definition,
			);
			return;
		}
		entry.used = true;
		if (declaration === undefined) return;
		const name = definition.kind.name;
		for (const { name: member } of CONSTRUCT_VOCABULARY.members) {
			const presence = presenceOf(declaration, member);
			const present = Object.hasOwn(definition, member);
			// A non-alias value-type construct's type may carry target whatever
			// its declaration lists, as the Rust reader admits it (FR-142-AC-17).
			if (
				member === "target" &&
				declaration.shape !== "alias" &&
				declaration.meaning === VALUE_TYPE_MEANING
			)
				continue;
			if (presence === "required" && !present)
				invalid(at, `a ${name} construct requires ${member}`, definition);
			if (presence === "forbidden" && present)
				invalid(
					`${at}/${member}`,
					`a ${name} construct carries no ${member}`,
					definition,
				);
		}
		for (const rule of declaration.rules) {
			// A rule the vocabulary marks `nonEmpty` asks its member for at
			// least one entry; no rule name is written here.
			const stated = ruleOf(rule);
			if (stated?.nonEmpty !== true) continue;
			const member = stated.member;
			if (Array.isArray(definition[member]) && definition[member].length === 0)
				invalid(
					`${at}/${member}`,
					`a ${name} construct declares at least one of ${member}`,
					definition,
				);
		}
	});

	// Every population kind resolves against the document's constructs table.
	asArray(document.populations).forEach((population, position) => {
		const at = `/ir/populations/${position}/kind`;
		const kind = population.kind;
		if (
			!isObject(kind) ||
			typeof kind.module !== "string" ||
			typeof kind.name !== "string"
		)
			return;
		const label = kindLabel(kind);
		const entry = entries.find((one) => one.label === label);
		if (entry === undefined) {
			invalid(at, `the kind ${label} names no constructs entry`, population);
			return;
		}
		entry.used = true;
	});
	for (const entry of entries)
		if (!entry.used && entry.meaning !== "filament.meaning.model.population/v1")
			invalid(
				entry.at,
				`constructs declares ${entry.label}, and no type definition or population is of that kind`,
			);
	return rationalValueTypes;
}

/**
 * A native value type reference (gap 1 of FCD #199/#200): `ix://filament/native/<Name>`
 * declares no node, over the closed set of kernel scalars below.
 */
const NATIVE_PREFIX = "ix://filament/native/";
const NATIVE_SCALARS = new Map([
	["UUID", "uuid"],
	["Boolean", "boolean"],
	["Integer", "integer"],
	["Decimal", "decimal"],
	["Float32", "float32"],
	["Float64", "float64"],
	["String", "string"],
	["Timestamp", "datetime"],
	["Duration", "duration"],
	["Bytes", "bytes"],
	["JsonObject", "any"],
	// FR-146 "The native set": not a kernel scalar; wire form is the canonical
	// rational string.
	["Rational", "string"],
]);

function nativeScalar(identity) {
	if (typeof identity !== "string" || !identity.startsWith(NATIVE_PREFIX)) {
		return undefined;
	}
	return NATIVE_SCALARS.get(identity.slice(NATIVE_PREFIX.length));
}

/**
 * Resolves a `typeRef`: a native type reference; a document type, through
 * alias definitions, terminating on a cycle; or, only when `allowField` is
 * set, a field or param through its own `typeRef`. `fields` indexes every
 * field and operation param by its own identity (gap 1: a constrained field
 * keeps its constraints inline, with no alias node between them, so
 * `appliesTo` may name a field directly). A field or param's own `typeRef`
 * must resolve against type nodes or native names only — a field identity
 * used as a value's typeRef is not a definition and is refused (finding 8 of
 * FCD #199/#200), so `checkField` and the operation-return check call this
 * with `allowField: false`.
 */
export function resolveKind(
	types,
	fields,
	typeRef,
	seen = new Set(),
	allowField = true,
) {
	if (typeof typeRef !== "string" || seen.has(typeRef)) return undefined;
	const scalar = nativeScalar(typeRef);
	if (scalar !== undefined) return { kind: "scalar", scalar };
	seen.add(typeRef);
	if (allowField) {
		const field = fields?.get(typeRef);
		if (field)
			return resolveKind(types, fields, field.typeRef, seen, allowField);
	}
	const definition = types.get(typeRef);
	if (!definition) return undefined;
	if (isAliasShaped(definition))
		return resolveKind(types, fields, definition.target, seen, allowField);
	// A value type resolves to the scalar it is over, constrained or not and
	// with or without a `target` (FR-142-AC-17).
	if (isValueType(definition) && typeof definition.scalar === "string")
		return { kind: "scalar", scalar: definition.scalar };
	return {
		kind: String(definition.kind),
		scalar:
			typeof definition.scalar === "string" ? definition.scalar : undefined,
	};
}

/** The terminal type/identity of a type-only alias walk; cycles terminate. */
function optionTarget(types, reference) {
	const seen = new Set();
	while (typeof reference === "string" && !seen.has(reference)) {
		seen.add(reference);
		const node = types.get(reference);
		if (!node || !isAliasShaped(node)) return { reference, node };
		reference = node.target;
	}
	return undefined;
}

/**
 * Reads an IR document and returns its cross-field diagnostics.
 *
 * `importedExports` is the set of type identities the resolution exports from
 * imported packages, or the string `"unknown"` when no resolution is available.
 * The distinction matters: with no resolution the reader cannot tell a valid
 * cross-package edge from a dangling one, so it suppresses that one rule and
 * reports the suppression rather than inventing a verdict either way.
 */
export function readContractIr(document, options = {}) {
	const limits = options.limits ?? DEFAULT_LIMITS;
	const exports = options.importedExports;
	const exportsUnknown = exports === "unknown" || exports === undefined;
	const known = exportsUnknown ? new Set() : new Set(exports);
	const diagnostics = [];
	const suppressions = [];

	const raise = (entry, message, locus) =>
		diagnostics.push(
			diagnostic(entry, { message, ...(locus ? { locus } : {}) }),
		);
	const locusOf = (node) => node?.origin?.source;

	if (!isObject(document)) {
		raise(
			DIAGNOSTIC_CODES.INVALID_DOCUMENT,
			"the IR document is not an object",
		);
		return Object.assign(diagnostics, { suppressions });
	}

	// FR-050's own Inputs section assumes this function's input is already "a
	// semantic IR document at contractVersion 2.0.0", schema-validated by the
	// caller first (the same two-layer composition `crates/semantic-ir` uses:
	// schema, then cross-field rules, only when the schema layer is silent).
	// A caller that skips that layer — `conformance/adapters/compiler-frontend/
	// adapter.mjs:109` calls this function with no preceding schema check —
	// would otherwise silently run every rule below against a document
	// declaring a contract fcd#179 deleted. This is that precondition enforced
	// defensively, so a document naming any other contractVersion is refused
	// here too, wholesale, before any other member is read.
	if (document.contractVersion !== "2.0.0") {
		raise(
			DIAGNOSTIC_CODES.UNKNOWN_CONTRACT_VERSION,
			`the IR document declares contract version ${fragment(String(document.contractVersion))}; this compiler supports 2.0.0`,
		);
		return Object.assign(diagnostics, { suppressions });
	}

	const documentPackage =
		typeof document.package?.identity === "string"
			? document.package.identity
			: undefined;
	const definitions = asArray(document.types);
	if (definitions.length > limits.maxNodes) {
		raise(
			DIAGNOSTIC_CODES.LIMIT_MAX_NODES,
			`the document declares ${definitions.length} types, over the maxNodes limit of ${limits.maxNodes}`,
		);
		return Object.assign(diagnostics, { suppressions });
	}

	const unitNodes =
		(Array.isArray(document.dimensions) ? document.dimensions.length : 0) +
		(Array.isArray(document.units) ? document.units.length : 0);
	if (unitNodes > limits.maxNodes - definitions.length) {
		raise(
			DIAGNOSTIC_CODES.LIMIT_MAX_NODES,
			"dimension and unit graph exceeds the maxNodes limit",
		);
		return Object.assign(diagnostics, { suppressions });
	}
	if (
		asArray(document.dimensions).some(
			(dimension) =>
				Array.isArray(dimension.terms) &&
				dimension.terms.length > limits.maxCollectionItems,
		)
	) {
		raise(
			DIAGNOSTIC_CODES.LIMIT_MAX_COLLECTION_ITEMS,
			"dimension terms exceed the maxCollectionItems limit",
		);
		return Object.assign(diagnostics, { suppressions });
	}
	checkUnitGraph(document, raise);

	// Bind each construct-kind type to its declaration, so a type of the alias
	// shape resolves through its target as a core alias does.
	bindConstructs(document);
	const types = new Map();
	for (const definition of definitions) {
		types.set(String(definition.identity), definition);
	}

	// Every field or operation param in the document, by its own identity
	// (gap 1 of FCD #199/#200): a constraint's `appliesTo` may name a field
	// directly, and a field's own `typeRef` may name none of `types`.
	const fields = new Map();
	for (const definition of definitions) {
		for (const field of asArray(definition.fields)) {
			if (typeof field.identity === "string") fields.set(field.identity, field);
		}
		for (const operation of asArray(definition.operations)) {
			for (const parameter of asArray(operation.params)) {
				if (typeof parameter.identity === "string") {
					fields.set(parameter.identity, parameter);
				}
			}
		}
	}

	// Keep the policy walk separate from resolveKind.  resolveKind intentionally
	// returns only the terminal kind, while decimal policy ownership depends on
	// every node traversed from a field or alias to that terminal scalar.
	const walkDecimal = (typeRef, initialNode) => {
		const policies = [];
		const policyNodes = new Set();
		const seen = new Set();
		let ref = typeRef;
		let node = initialNode;
		while (typeof ref === "string" && !seen.has(ref)) {
			seen.add(ref);
			if (node && Object.hasOwn(node, "decimal") && !policyNodes.has(node)) {
				policyNodes.add(node);
				policies.push(node);
			}
			const native = nativeScalar(ref);
			if (native !== undefined) return { scalar: native, policies };
			node = undefined;
			const field = fields.get(ref);
			if (field) {
				node = field;
				ref = field.typeRef;
				continue;
			}
			const definition = types.get(ref);
			if (!definition) return undefined;
			node = definition;
			if (isAliasShaped(definition)) {
				ref = definition.target;
				continue;
			}
			if (
				Object.hasOwn(definition, "decimal") &&
				!policyNodes.has(definition)
			) {
				policyNodes.add(definition);
				policies.push(definition);
			}
			return {
				scalar:
					typeof definition.scalar === "string" ? definition.scalar : undefined,
				policies,
			};
		}
		return undefined;
	};

	// Composite definitions carry type references outside fields. A native
	// Decimal has no definition of its own to reach checkDefinition, so inspect
	// these edges here. Named Decimal aliases and scalar definitions are checked
	// by their own definition pass; limiting this edge check to native Decimal
	// avoids reporting the same missing policy twice through an alias route.
	const checkCompositeDecimalRef = (typeRef, owner) => {
		if (nativeScalar(typeRef) !== "decimal") return;
		const walked = walkDecimal(typeRef, owner);
		if (walked?.scalar !== "decimal" || walked.policies.length > 0) return;
		raise(
			DIAGNOSTIC_CODES.DECIMAL_POLICY_MISSING,
			"a decimal subject carries a decimal policy",
			locusOf(owner),
		);
	};

	const checkMultiplicity = (value, owner) => {
		if (!isObject(value)) return undefined;
		const { lower, upper } = value;
		if (!Number.isInteger(lower) || lower < 0) {
			raise(
				DIAGNOSTIC_CODES.INVALID_MULTIPLICITY,
				"the lower bound must be a non-negative integer",
				locusOf(owner),
			);
			return undefined;
		}
		if (upper !== undefined && (!Number.isInteger(upper) || upper < lower)) {
			raise(
				DIAGNOSTIC_CODES.INVALID_MULTIPLICITY,
				"the upper bound must be an integer not less than the lower bound",
				locusOf(owner),
			);
			return undefined;
		}
		// Owner ruling (2026-09-19T15:39:32Z) on FCD #199: every multiplicity
		// carries both `ordered` and `unique` as required booleans. This check
		// runs whether or not a schema pass preceded it — `readContractIr` is
		// called directly, with no schema layer, by
		// `conformance/adapters/compiler-frontend/adapter.mjs`.
		if (
			typeof value.ordered !== "boolean" ||
			typeof value.unique !== "boolean"
		) {
			raise(
				DIAGNOSTIC_CODES.INVALID_MULTIPLICITY,
				"ordered and unique are required booleans on every multiplicity",
				locusOf(owner),
			);
			return undefined;
		}
		return value;
	};

	const clockRef = "ix://filament/native/Clock";
	const quantityPrefix = "ix://filament/unit/";
	const quantityName = (ref) => {
		if (typeof ref !== "string" || !ref.startsWith(quantityPrefix))
			return false;
		const parts = ref.slice(quantityPrefix.length).split("/");
		return (
			/^[A-Za-z][A-Za-z0-9_]*(?![\s\S])/.test(parts.at(-1)) &&
			parts
				.slice(0, -1)
				.every(
					(part) =>
						/^[A-Za-z][A-Za-z0-9_]*(?![\s\S])/.test(part) ||
						/^[a-z0-9][a-z0-9._-]*(?![\s\S])/.test(part),
				)
		);
	};
	// What a type reference makes of the member or constraint subject that
	// holds it: a clock or a well-formed quantity, directly or through aliases
	// and a field's own `typeRef`; or "malformed", a quantity reference that is
	// not well formed. Aliases are core or construct-shaped.
	const specialMemo = new Map();
	const specialOf = (typeRef) => {
		const walked = [];
		const seen = new Set();
		let ref = typeRef;
		let found;
		while (typeof ref === "string" && !seen.has(ref)) {
			if (ref === clockRef) {
				found = "clock";
				break;
			}
			if (quantityName(ref)) {
				found = "quantity";
				break;
			}
			if (ref.startsWith(quantityPrefix)) {
				found = "malformed";
				break;
			}
			if (specialMemo.has(ref)) {
				found = specialMemo.get(ref);
				break;
			}
			seen.add(ref);
			walked.push(ref);
			if (nativeScalar(ref) !== undefined) break;
			const field = fields.get(ref);
			if (field) {
				ref = field.typeRef;
				continue;
			}
			const definition = types.get(ref);
			if (!definition || !isAliasShaped(definition)) break;
			ref = definition.target;
		}
		for (const step of walked) specialMemo.set(step, found);
		return found;
	};
	const specialMember = (member, pointer) => {
		const special = specialOf(member.typeRef);
		if (special === undefined) return false;
		const clock = special === "clock";
		const emit = (code, name) =>
			raise(
				code,
				`/ir${pointer}/${name}: invalid ${clock ? "Clock" : "quantity"} member`,
				locusOf(member),
			);
		if (special === "malformed") {
			// An alias that reaches a malformed reference is refused at the
			// alias target; only a direct malformed reference is refused here.
			if (member.typeRef.startsWith(quantityPrefix))
				emit(DIAGNOSTIC_CODES.UNRESOLVED_TYPE_REF, "typeRef");
			return true;
		}
		const code = clock
			? DIAGNOSTIC_CODES.INVALID_CLOCK_MEMBER
			: DIAGNOSTIC_CODES.INVALID_QUANTITY_MEMBER;
		for (const name of ["unit", "decimal", "textProfile", "defaultValue"])
			if (Object.hasOwn(member, name)) emit(code, name);
		if (Object.hasOwn(member, "defaultKind") && member.defaultKind !== "none")
			emit(code, "defaultKind");
		if (Array.isArray(member.constraints) && member.constraints.length)
			emit(code, "constraints");
		if (clock && member.nullable !== false) emit(code, "nullable");
		return true;
	};

	const checkField = (field, fieldPointer = undefined) => {
		if (specialMember(field, fieldPointer)) {
			if (field.multiplicity === undefined)
				raise(
					DIAGNOSTIC_CODES.MISSING_MULTIPLICITY,
					"a field declares its multiplicity",
					locusOf(field),
				);
			else checkMultiplicity(field.multiplicity, field);
			return;
		}
		if (
			field.presence === "optional" &&
			field.multiplicity?.lower === 1 &&
			field.multiplicity?.upper === 1 &&
			optionTarget(types, field.typeRef)?.node?.kind === "option"
		)
			raise(
				DIAGNOSTIC_CODES.INVALID_OPTION_PRESENCE,
				`/ir${fieldPointer}/presence: an optional single-valued field of option type would nest options`,
				locusOf(field),
			);
		const resolved = resolveKind(
			types,
			fields,
			field.typeRef,
			undefined,
			false,
		);
		if (!resolved && !known.has(String(field.typeRef))) {
			// Suppression is only for a reference that could plausibly belong to an
			// imported package — one whose identity names a *different* package. A
			// reference into this document's own package cannot be resolved by any
			// resolution, so it is a defect whether or not one was supplied, and the
			// reserved native namespace is never a foreign package either: a
			// misspelled native reference (`ix://filament/native/Strng`) is a defect
			// in this document, not an absent import.
			const foreign =
				exportsUnknown &&
				typeof field.typeRef === "string" &&
				documentPackage !== undefined &&
				!field.typeRef.startsWith(`ix://${documentPackage}/`) &&
				!field.typeRef.startsWith(NATIVE_PREFIX);
			if (foreign) {
				suppressions.push({
					rule: DIAGNOSTIC_CODES.UNRESOLVED_TYPE_REF.code,
					identity: String(field.identity),
				});
			} else {
				raise(
					DIAGNOSTIC_CODES.UNRESOLVED_TYPE_REF,
					`the type reference ${fragment(field.typeRef)} resolves to no definition`,
					locusOf(field),
				);
			}
		}
		if (field.multiplicity === undefined) {
			raise(
				DIAGNOSTIC_CODES.MISSING_MULTIPLICITY,
				"a field declares its multiplicity",
				locusOf(field),
			);
		} else {
			checkMultiplicity(field.multiplicity, field);
		}
		if (field.unit !== undefined) {
			if (typeof field.unit !== "string" || field.unit.length === 0) {
				raise(
					DIAGNOSTIC_CODES.INVALID_UNIT,
					"a unit is a non-empty symbol",
					locusOf(field),
				);
			} else if (resolved && resolved.kind !== "scalar") {
				raise(
					DIAGNOSTIC_CODES.UNIT_ON_NON_SCALAR,
					`a unit applies only to a scalar field (resolved ${fragment(resolved.kind)})`,
					locusOf(field),
				);
			}
		}
		if (resolved?.kind === "scalar") {
			const walked = walkDecimal(field.typeRef, field);
			const policies = walked?.policies ?? [];
			if (resolved.scalar === "decimal" && policies.length === 0) {
				raise(
					DIAGNOSTIC_CODES.DECIMAL_POLICY_MISSING,
					"a decimal field carries a decimal policy",
					locusOf(field),
				);
			} else if (resolved.scalar === "decimal" && policies.length > 1) {
				raise(
					DIAGNOSTIC_CODES.DECIMAL_POLICY_CONFLICT,
					"a decimal resolution walk carries more than one policy",
					locusOf(policies[0]),
				);
			} else if (resolved.scalar !== "decimal" && policies.length > 0) {
				raise(
					DIAGNOSTIC_CODES.DECIMAL_POLICY_CONFLICT,
					"a decimal policy applies only to a decimal field",
					locusOf(field),
				);
			}
			if (
				Object.hasOwn(field, "defaultValue") &&
				!defaultValueAdmitted(field, resolved.scalar, policies[0]?.decimal)
			) {
				raise(
					DIAGNOSTIC_CODES.INVALID_DEFAULT_VALUE,
					"the default value is outside the exact scalar wire domain",
					locusOf(field),
				);
			}
		}
		// Gap 1 of FCD #199/#200: a constrained field keeps its constraints
		// inline rather than on a synthetic alias, so the field's own
		// `constraints[]` needs the same check a type's does.
		for (const [constraintIndex, constraint] of asArray(
			field.constraints,
		).entries()) {
			checkConstraint(
				constraint,
				field,
				fieldPointer === undefined
					? undefined
					: `${fieldPointer}/constraints/${constraintIndex}`,
			);
		}
	};

	// A bound on a clock or a quantity: `min` or `max` with an exact rational
	// (non-negative for a clock); every other keyword does not apply.
	const checkSpecialConstraint = (
		constraint,
		owner,
		constraintPointer,
		special,
	) => {
		const keyword = String(constraint.keyword);
		const locus = locusOf(constraint) ?? locusOf(owner);
		if (keyword !== "min" && keyword !== "max") {
			raise(
				DIAGNOSTIC_CODES.CONSTRAINT_NOT_APPLICABLE,
				`/ir${constraintPointer}/keyword: ${fragment(keyword)} does not bound a ${special}`,
				locus,
			);
			return;
		}
		const operand = rationalOperand(constraint.operands?.value);
		const at = `/ir${constraintPointer}/operands/value`;
		if ("outside" in operand)
			raise(
				DIAGNOSTIC_CODES.INTEGER_OUTSIDE_I128,
				`${at}: the bound is outside the exact i128 domain`,
				locus,
			);
		else if (
			"invalid" in operand ||
			(special === "clock" && operand.value < 0n)
		)
			raise(
				DIAGNOSTIC_CODES.INVALID_OPERAND,
				`${at}: a ${special} bound is a ${special === "clock" ? "non-negative " : ""}canonical rational`,
				locus,
			);
	};

	const checkConstraint = (
		constraint,
		owner,
		constraintPointer = undefined,
	) => {
		const special = specialOf(constraint.appliesTo);
		if (special === "malformed") {
			// Through an alias the malformed reference is refused at the alias.
			if (constraint.appliesTo.startsWith(quantityPrefix))
				raise(
					DIAGNOSTIC_CODES.UNRESOLVED_TYPE_REF,
					`/ir${constraintPointer}/appliesTo: a quantity type reference must be well formed`,
					locusOf(constraint) ?? locusOf(owner),
				);
			return;
		}
		const keyword = String(constraint.keyword);
		if (!isKeyword(keyword)) {
			raise(
				DIAGNOSTIC_CODES.UNKNOWN_CONSTRAINT_KEYWORD,
				`${fragment(keyword)} is outside the closed constraint vocabulary`,
				locusOf(constraint) ?? locusOf(owner),
			);
			return;
		}
		if (special !== undefined) {
			checkSpecialConstraint(constraint, owner, constraintPointer, special);
			return;
		}
		const resolved = resolveKind(types, fields, constraint.appliesTo);
		if (!resolved) {
			raise(
				DIAGNOSTIC_CODES.UNRESOLVED_TYPE_REF,
				`appliesTo ${fragment(constraint.appliesTo)} resolves to no definition`,
				locusOf(constraint) ?? locusOf(owner),
			);
			return;
		}
		const walked = walkDecimal(
			constraint.appliesTo,
			fields.get(constraint.appliesTo) ?? types.get(constraint.appliesTo),
		);
		if (walked?.scalar === "decimal" && walked.policies.length === 0) {
			raise(
				DIAGNOSTIC_CODES.DECIMAL_POLICY_MISSING,
				"a decimal constraint carries a decimal policy",
				locusOf(constraint) ?? locusOf(owner),
			);
		} else if (walked?.scalar === "decimal" && walked.policies.length > 1) {
			raise(
				DIAGNOSTIC_CODES.DECIMAL_POLICY_CONFLICT,
				"a decimal resolution walk carries more than one policy",
				locusOf(walked.policies[0]),
			);
		}
		if (!applies(keyword, resolved.kind, resolved.scalar)) {
			raise(
				DIAGNOSTIC_CODES.CONSTRAINT_NOT_APPLICABLE,
				`${fragment(keyword)} does not apply to ${fragment(resolved.kind === "scalar" ? String(resolved.scalar) : resolved.kind)}`,
				locusOf(constraint) ?? locusOf(owner),
			);
		}
		const operands = isObject(constraint.operands) ? constraint.operands : {};
		if (keyword === "pattern") {
			try {
				// ECMA-262 without the `u` flag: the operand's dialect is `ecma-262`,
				// and compiling it in Unicode mode rejects patterns a plain ECMA-262
				// engine accepts, so the check would refuse valid documents.
				new RegExp(String(operands.regex));
			} catch (error) {
				raise(
					DIAGNOSTIC_CODES.INVALID_PATTERN,
					`the regex does not compile under ECMA-262: ${fragment(error.message)}`,
					locusOf(constraint) ?? locusOf(owner),
				);
			}
		}
		if (
			["min", "max", "exclusiveMin", "exclusiveMax"].includes(keyword) &&
			resolved.kind === "scalar"
		) {
			const numeric = [
				"integer",
				"number",
				"decimal",
				"float32",
				"float64",
			].includes(resolved.scalar);
			const value = operands.value;
			const outsideI128 =
				resolved.scalar === "integer" &&
				typeof value === "string" &&
				/^(0|-?[1-9][0-9]*)$/.test(value) &&
				!withinI128(value);
			if (
				!operandAdmitted(
					numeric,
					resolved.scalar,
					value,
					walked?.policies[0]?.decimal,
				)
			) {
				const operandPointer =
					constraintPointer === undefined
						? "/operands/value"
						: `${constraintPointer}/operands/value`;
				raise(
					outsideI128
						? DIAGNOSTIC_CODES.INTEGER_OUTSIDE_I128
						: DIAGNOSTIC_CODES.INVALID_OPERAND,
					outsideI128
						? `${fragment(keyword)} operand ${operandPointer} ${fragment(String(value))} is outside the exact i128 domain [-170141183460469231731687303715884105728, 170141183460469231731687303715884105727]`
						: `${fragment(keyword)} operand ${operandPointer} on ${fragment(String(resolved.scalar))} takes an exact numeric operand`,
					locusOf(constraint) ?? locusOf(owner),
				);
			}
		}
		if (keyword === "enumValues" && resolved.kind === "scalar") {
			const values = Array.isArray(operands.values) ? operands.values : [];
			for (const [index, value] of values.entries()) {
				if (
					!valueAdmitted(resolved.scalar, value, walked?.policies[0]?.decimal)
				) {
					raise(
						(() => {
							const outsideI128 =
								typeof value === "string" &&
								resolved.scalar === "integer" &&
								/^(0|-?[1-9][0-9]*)$/.test(value) &&
								!withinI128(value);
							return outsideI128
								? DIAGNOSTIC_CODES.INTEGER_OUTSIDE_I128
								: DIAGNOSTIC_CODES.INVALID_OPERAND;
						})(),
						(() => {
							const outsideI128 =
								typeof value === "string" &&
								resolved.scalar === "integer" &&
								/^(0|-?[1-9][0-9]*)$/.test(value) &&
								!withinI128(value);
							return outsideI128
								? `enum operand /operands/values/${index} ${fragment(String(value))} is outside the exact i128 domain [-170141183460469231731687303715884105728, 170141183460469231731687303715884105727]`
								: `enum operand /operands/values/${index} on ${fragment(String(resolved.scalar))} is outside the exact scalar wire domain`;
						})(),
						locusOf(constraint) ?? locusOf(owner),
					);
				}
			}
		}
	};

	const checkDefinition = (definition, definitionIndex) => {
		const definitionPointer = `/types/${definitionIndex}`;
		if (definition.kind === "option" && typeof definition.inner === "string") {
			const inner = definition.inner;
			const target = optionTarget(types, inner);
			let code;
			if (
				(inner.startsWith(NATIVE_PREFIX) &&
					nativeScalar(inner) === undefined) ||
				specialOf(inner) === "clock"
			)
				code = DIAGNOSTIC_CODES.INVALID_OPTION_INNER;
			else if (
				nativeScalar(inner) !== undefined ||
				inner.startsWith(quantityPrefix)
			) {
				// Malformed unit references are refused by the type-position pass.
			} else if (!types.has(inner))
				code = DIAGNOSTIC_CODES.UNRESOLVED_OPTION_INNER;
			else if (
				target?.node?.kind === "option" ||
				["namespace", "state_machine", "interface", "sequence"].includes(
					declarationOf(target?.node)?.shape,
				)
			)
				code = DIAGNOSTIC_CODES.INVALID_OPTION_INNER;
			if (code)
				raise(
					code,
					`/ir${definitionPointer}/inner: an option inner names a non-option value type`,
					locusOf(definition),
				);
		}
		if (
			definition.kind === "reference" &&
			optionTarget(types, definition.target)?.node?.kind === "option"
		)
			raise(
				DIAGNOSTIC_CODES.UNRESOLVED_TYPE_REF,
				`/ir${definitionPointer}/target: a reference cannot target an option value type`,
				locusOf(definition),
			);
		const resolvedSelf = resolveKind(
			types,
			fields,
			definition.identity,
			undefined,
			false,
		);
		if (resolvedSelf?.kind === "scalar" && resolvedSelf.scalar === "number") {
			raise(
				DIAGNOSTIC_CODES.SCHEMA_VIOLATION,
				"the legacy number scalar is not admitted; use float32 or float64",
				locusOf(definition),
			);
		}
		const walkedSelf = walkDecimal(definition.identity, definition);
		if (resolvedSelf?.kind === "scalar") {
			const policies = walkedSelf?.policies ?? [];
			if (resolvedSelf.scalar === "decimal" && policies.length > 1) {
				raise(
					DIAGNOSTIC_CODES.DECIMAL_POLICY_CONFLICT,
					"a decimal resolution walk carries more than one policy",
					locusOf(policies[0]),
				);
			} else if (resolvedSelf.scalar !== "decimal" && policies.length > 0) {
				raise(
					DIAGNOSTIC_CODES.DECIMAL_POLICY_CONFLICT,
					"a decimal policy applies only to a decimal subject",
					locusOf(definition),
				);
			}
		}
		const quantityRefused = (ref, pointer, owner) => {
			if (
				typeof ref === "string" &&
				ref.startsWith(quantityPrefix) &&
				!quantityName(ref)
			)
				raise(
					DIAGNOSTIC_CODES.UNRESOLVED_TYPE_REF,
					`${pointer}: a quantity type reference must be well formed`,
					locusOf(owner),
				);
		};
		for (const member of ["target", "items", "values", "inner"])
			quantityRefused(
				definition[member],
				`/ir${definitionPointer}/${member}`,
				definition,
			);
		if (
			definition.kind === "reference" &&
			specialOf(definition.target) === "quantity"
		)
			raise(
				DIAGNOSTIC_CODES.UNRESOLVED_TYPE_REF,
				`/ir${definitionPointer}/target: a reference names an object and a quantity has no identity`,
				locusOf(definition),
			);
		asArray(definition.variants).forEach((variant, index) => {
			quantityRefused(
				variant.payloadType,
				`/ir${definitionPointer}/variants/${index}/payloadType`,
				variant,
			);
		});
		asArray(definition.positions).forEach((position, index) =>
			quantityRefused(
				position.typeRef,
				`/ir${definitionPointer}/positions/${index}/typeRef`,
				position,
			),
		);
		if (definition.kind === "sequence")
			checkCompositeDecimalRef(definition.items, definition);
		if (definition.kind === "map")
			checkCompositeDecimalRef(definition.values, definition);
		if (definition.kind === "reference")
			checkCompositeDecimalRef(definition.target, definition);
		for (const variant of asArray(definition.variants))
			checkCompositeDecimalRef(variant.payloadType, variant);
		for (const position of asArray(definition.positions))
			checkCompositeDecimalRef(position.typeRef, position);
		// Relationships and operations belong to a record among the core kinds;
		// a construct kind's declaration decides their presence (FR-142).
		const isRecord =
			isConstructKind(definition.kind) || definition.kind === "record";
		const ownFields = asArray(definition.fields);
		// Every list, not only the fields: a document with a hundred thousand
		// clauses is as unbounded as one with a hundred thousand fields.
		for (const key of [
			"fields",
			"variants",
			"positions",
			"constraints",
			"relationships",
			"operations",
			"clauses",
			"extensions",
		]) {
			const list = definition[key];
			if (!Array.isArray(list) || list.length <= limits.maxCollectionItems) {
				continue;
			}
			raise(
				DIAGNOSTIC_CODES.LIMIT_MAX_COLLECTION_ITEMS,
				`a ${key} list of ${list.length} exceeds the maxCollectionItems limit of ${limits.maxCollectionItems}`,
				locusOf(definition),
			);
			return;
		}
		for (const [fieldIndex, field] of ownFields.entries()) {
			checkField(field, `${definitionPointer}/fields/${fieldIndex}`);
		}
		for (const [constraintIndex, constraint] of asArray(
			definition.constraints,
		).entries()) {
			if (rationalValueTypes.has(definition)) {
				// The schema checks the envelope. Filament interprets its bounds.
				const keyword = String(constraint.keyword);
				if (isKeyword(keyword) || RATIONAL_BOUND_KEYWORDS.has(keyword))
					continue;
				raise(
					DIAGNOSTIC_CODES.UNKNOWN_CONSTRAINT_KEYWORD,
					`${fragment(keyword)} is outside the closed constraint vocabulary`,
					locusOf(constraint) ?? locusOf(definition),
				);
				continue;
			}
			checkConstraint(
				constraint,
				definition,
				`${definitionPointer}/constraints/${constraintIndex}`,
			);
		}

		const relationships = asArray(definition.relationships);
		const operations = asArray(definition.operations);
		const clauses = asArray(definition.clauses);
		if (
			!isRecord &&
			(definition.relationships !== undefined ||
				definition.operations !== undefined)
		) {
			raise(
				DIAGNOSTIC_CODES.NODES_ON_NON_RECORD,
				`relationships and operations require a record (got ${fragment(definition.kind)})`,
				locusOf(definition),
			);
		}

		const clauseIds = new Set();
		for (const clause of clauses) {
			const clauseId = String(clause.clauseId);
			if (clauseIds.has(clauseId)) {
				raise(
					DIAGNOSTIC_CODES.DUPLICATE_CLAUSE_ID,
					`the clause id ${fragment(clauseId)} is declared twice`,
					locusOf(clause) ?? locusOf(definition),
				);
			}
			clauseIds.add(clauseId);
			const language = String(clause.language);
			if (
				!CORE_CLAUSE_LANGUAGES.includes(language) &&
				!NAMESPACED_LANGUAGE.test(language)
			) {
				raise(
					DIAGNOSTIC_CODES.UNKNOWN_CLAUSE_LANGUAGE,
					`the clause language ${fragment(language)} is neither core nor namespaced`,
					locusOf(clause) ?? locusOf(definition),
				);
			}
			if (
				isObject(clause.origin) &&
				"source" in clause.origin &&
				clause.sourceSpan == null
			) {
				raise(
					DIAGNOSTIC_CODES.MISSING_SOURCE_SPAN,
					"a source-originated clause carries a sourceSpan",
					locusOf(clause) ?? locusOf(definition),
				);
			}
		}

		for (const relationship of relationships) {
			// The target end's `type` is the resolved target (gap 3 of FCD
			// #199/#200); the source end always names this artifact's own type
			// (FCD #199/#200 review finding 9), which is checked directly below
			// rather than assumed.
			const target = String(relationship.targetEnd?.type);
			if (!types.has(target) && !known.has(target)) {
				const foreign =
					exportsUnknown &&
					documentPackage !== undefined &&
					!target.startsWith(`ix://${documentPackage}/`) &&
					!target.startsWith(NATIVE_PREFIX);
				if (foreign) {
					suppressions.push({
						rule: DIAGNOSTIC_CODES.UNRESOLVED_RELATIONSHIP_TARGET.code,
						identity: String(relationship.identity),
					});
				} else {
					raise(
						DIAGNOSTIC_CODES.UNRESOLVED_RELATIONSHIP_TARGET,
						`the relationship target ${fragment(target)} resolves to no definition and no imported export`,
						locusOf(relationship) ?? locusOf(definition),
					);
				}
			}
			const source = relationship.sourceEnd?.type;
			if (
				typeof source === "string" &&
				source !== String(definition.identity)
			) {
				raise(
					DIAGNOSTIC_CODES.INVALID_RELATIONSHIP_SOURCE,
					"a relationship's source end names the type declaring it",
					locusOf(relationship) ?? locusOf(definition),
				);
			}
			if (!EDGE_CATEGORIES.includes(String(relationship.category))) {
				raise(
					DIAGNOSTIC_CODES.UNKNOWN_EDGE_CATEGORY,
					`the edge category ${fragment(relationship.category)} is outside the closed set`,
					locusOf(relationship) ?? locusOf(definition),
				);
			}
			checkMultiplicity(relationship.sourceEnd?.multiplicity, relationship);
			checkMultiplicity(relationship.targetEnd?.multiplicity, relationship);
		}

		for (const [operationIndex, operation] of operations.entries()) {
			const names = new Set();
			for (const [parameterIndex, parameter] of asArray(
				operation.params,
			).entries()) {
				const name = String(parameter.name);
				if (names.has(name)) {
					raise(
						DIAGNOSTIC_CODES.DUPLICATE_PARAM,
						`the parameter ${fragment(name)} is declared twice`,
						locusOf(parameter) ?? locusOf(operation),
					);
				}
				names.add(name);
				checkField(
					parameter,
					`${definitionPointer}/operations/${operationIndex}/params/${parameterIndex}`,
				);
			}
			if (isObject(operation.returns)) {
				const special = specialMember(
					operation.returns,
					`${definitionPointer}/operations/${operationIndex}/returns`,
				);
				if (
					!special &&
					!resolveKind(
						types,
						fields,
						operation.returns.typeRef,
						undefined,
						false,
					)
				) {
					raise(
						DIAGNOSTIC_CODES.UNRESOLVED_TYPE_REF,
						"the return type reference resolves to no definition",
						locusOf(operation),
					);
				}
				checkCompositeDecimalRef(operation.returns.typeRef, operation.returns);
				checkMultiplicity(operation.returns.multiplicity, operation);
			}
			// FR-141: `filament` is the one checked clause language; an inline
			// clause in any other admitted language is carried unchecked.
			for (const side of ["pre", "post"]) {
				for (const clause of asArray(operation[side])) {
					if (!isObject(clause) || clause.language === "filament") continue;
					raise(
						DIAGNOSTIC_CODES.CLAUSE_LANGUAGE_UNCHECKED,
						`${side} clause language ${fragment(clause.language)} is carried unchecked`,
						locusOf(clause) ?? locusOf(operation),
					);
				}
			}
			for (const side of ["pre", "post"]) {
				for (const clauseId of Array.isArray(operation[side])
					? operation[side]
					: []) {
					// An inline clause binds no clause id.
					if (isObject(clauseId) || clauseIds.has(String(clauseId))) continue;
					raise(
						DIAGNOSTIC_CODES.DANGLING_CLAUSE_REF,
						`${side} names the clause id ${fragment(clauseId)}, which this type does not declare`,
						locusOf(operation),
					);
				}
			}
		}

		// One identity space across every member category (FCD #199/#200 review
		// finding 12): a field and an operation sharing an identity are as much
		// a collision as two fields sharing one, so the set is not reset per
		// label.
		const memberIdentities = new Set();
		for (const [label, entries] of [
			["fields", ownFields],
			["variants", asArray(definition.variants)],
			["positions", asArray(definition.positions)],
			["constraints", asArray(definition.constraints)],
			["relationships", relationships],
			["operations", operations],
			["clauses", clauses],
		]) {
			for (const entry of entries) {
				const identity = String(entry.identity);
				const duplicate = memberIdentities.has(identity);
				if (duplicate) {
					raise(
						DIAGNOSTIC_CODES.DUPLICATE_IDENTITY,
						`the ${label} identity ${fragment(identity)} is declared twice`,
						locusOf(entry) ?? locusOf(definition),
					);
				}
				memberIdentities.add(identity);
				checkRationalIdentity(entry, definition, duplicate);
			}
		}
		if (rationalBoundIdentities.size > 0) {
			for (const operation of operations)
				for (const parameter of asArray(operation.params))
					checkRationalIdentity(parameter, operation);
			for (const group of ["states", "transitions", "steps"])
				for (const entry of asArray(definition[group]))
					checkRationalIdentity(entry, definition);
		}
	};

	const rationalValueTypes = checkConstructs(
		document,
		definitions,
		raise,
		locusOf,
	);
	// FR-142-AC-18 keeps bound identities in the shared document namespace.
	// Track these identities only, so other declarations retain their existing
	// duplicate checks.
	const rationalBoundIdentities = new Set();
	for (const definition of rationalValueTypes) {
		for (const constraint of asArray(definition.constraints))
			if (
				typeof constraint.identity === "string" &&
				RATIONAL_BOUND_KEYWORDS.has(constraint.keyword)
			)
				rationalBoundIdentities.add(constraint.identity);
	}
	const seenRationalIdentities = new Set();
	const checkRationalIdentity = (node, owner, alreadyReported = false) => {
		const { identity } = node;
		if (!rationalBoundIdentities.has(identity)) return;
		if (seenRationalIdentities.has(identity) && !alreadyReported)
			raise(
				DIAGNOSTIC_CODES.DUPLICATE_IDENTITY,
				`the Rational bound identity ${fragment(identity)} is declared twice`,
				locusOf(node) ?? locusOf(owner),
			);
		seenRationalIdentities.add(identity);
	};

	const identities = new Set();
	for (const [definitionIndex, definition] of definitions.entries()) {
		const identity = String(definition.identity);
		const duplicate = identities.has(identity);
		if (duplicate) {
			raise(
				DIAGNOSTIC_CODES.DUPLICATE_IDENTITY,
				`the type identity ${fragment(identity)} is declared twice`,
				locusOf(definition),
			);
		}
		identities.add(identity);
		checkRationalIdentity(definition, definition, duplicate);
		checkDefinition(definition, definitionIndex);
	}
	if (rationalBoundIdentities.size > 0) {
		for (const group of ["populations", "occurrences"])
			for (const entry of asArray(document[group]))
				checkRationalIdentity(entry, entry);
	}

	// A document too deep to canonicalise cannot be normalized, so the bound
	// is checked here, where it is a diagnostic rather than an exception. The
	// depth is measured directly rather than by calling the canonicaliser, which
	// would make the reader and the normalizer import each other.
	if (depthOf(document, limits.maxDepth) > limits.maxDepth) {
		raise(
			DIAGNOSTIC_CODES.LIMIT_MAX_DEPTH,
			`the document nests past the maxDepth limit of ${limits.maxDepth}`,
		);
		return Object.assign(diagnostics, { suppressions });
	}

	// Composite relationship graphs are acyclic. The traversal marks nodes, so a
	// cyclic graph terminates instead of recursing until the stack is exhausted.
	const state = new Map();
	const visit = (identity) => {
		state.set(identity, "open");
		for (const relationship of asArray(types.get(identity)?.relationships)) {
			if (relationship.composite !== true) continue;
			const target = String(relationship.targetEnd?.type);
			const status = state.get(target);
			if (status === "open") {
				raise(
					DIAGNOSTIC_CODES.COMPOSITE_CYCLE,
					`a composite relationship closes a cycle at ${fragment(target)}`,
					locusOf(relationship),
				);
			} else if (status === undefined && types.has(target)) {
				visit(target);
			}
		}
		state.set(identity, "done");
	};
	for (const identity of types.keys())
		if (!state.has(identity)) visit(identity);

	return Object.assign(diagnostics, { suppressions });
}

/**
 * Whether a bound operand fits its scalar: a `number` or `integer` bound is a
 * JSON number, and an `integer` bound may instead be a canonical decimal
 * string (`0`, or an optional `-` and digits with no leading zero), so a value
 * past 2^53 is exact; every other scalar's bound is a string.
 */
function valueAdmitted(scalar, value, policy) {
	if (scalar === "boolean") return typeof value === "boolean";
	if (scalar === "integer") {
		return (
			typeof value === "string" &&
			/^(0|-?[1-9][0-9]*)$/.test(value) &&
			withinI128(value)
		);
	}
	if (scalar === "decimal") return decimalAdmitted(value, policy);
	if (scalar === "float32" || scalar === "float64")
		return (
			typeof value === "number" &&
			Number.isFinite(value) &&
			(scalar !== "float32" || Math.fround(value) === value)
		);

	return true;
}

/**
 * Validate a field default after applying the field's value wrappers. A
 * nullable field may default to null, and a collection field defaults to an
 * array whose members are checked against the element scalar. Keeping those
 * wrappers at this boundary prevents a valid null or array from being handed
 * to the scalar validator as though it were an element.
 */
function defaultValueAdmitted(field, scalar, policy) {
	const value = field.defaultValue;
	if (value === null && field.nullable === true) return true;
	const upper = field.multiplicity?.upper;
	const collection = upper === undefined || upper > 1;
	if (collection) {
		return (
			Array.isArray(value) &&
			value.every((item) => valueAdmitted(scalar, item, policy))
		);
	}
	return valueAdmitted(scalar, value, policy);
}

function operandAdmitted(numeric, scalar, value, policy) {
	if (!numeric) return typeof value === "string";
	if (scalar === "integer") {
		return (
			typeof value === "string" &&
			/^(0|-?[1-9][0-9]*)$/.test(value) &&
			withinI128(value)
		);
	}
	if (scalar === "decimal") return decimalAdmitted(value, policy);
	if (scalar === "float32")
		return (
			typeof value === "number" &&
			Number.isFinite(value) &&
			Math.fround(value) === value
		);
	return typeof value === "number" && Number.isFinite(value);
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

function withinI128(value) {
	try {
		const parsed = BigInt(value);
		return parsed >= -(2n ** 127n) && parsed <= 2n ** 127n - 1n;
	} catch {
		return false;
	}
}
