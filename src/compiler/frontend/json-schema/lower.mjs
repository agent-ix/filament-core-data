/**
 * JSON Schema to semantic IR lowering (FR-082).
 *
 * Pure: takes the documents and returns either an IR document or diagnostics,
 * and reads nothing.
 *
 * Two diagnostics rather than one, and the distinction is the point.
 * `UNSUPPORTED_SCHEMA_KEYWORD` says *this keyword is outside the recognised
 * set*; `UNSUPPORTED_SCHEMA_SHAPE` says *this keyword is recognised, but this
 * arrangement of it has never been seen here*. They send a reader to different
 * files — the first to the keyword set, the second to the kind-assignment
 * table — and collapsing them into one code would send every reader to the
 * wrong one half the time.
 */

import { DIAGNOSTIC_CODES } from "../../diagnostics.mjs";
import { unrecognisedKeywords } from "./keywords.mjs";
import { mintName, segment } from "./mint.mjs";

const IDENTITY_PREFIX = "ix://agent-ix/semantic-core";
const UNTAGGED_UNION_EXTENSION =
	"ix://agent-ix/semantic-core/extension/untagged-union-wire-form";

/**
 * A type definition mints no slot segment of its own (FR-095 "Node
 * identities"; FCD #199/#200 review finding 6) — only `<package>/<name>`,
 * nested by `/`, the same rule `src/compiler/frontend/typespec/identity.mjs`
 * applies for the `type` slot.
 *
 * @param {string} name
 */
export function identityOf(name) {
	return `${IDENTITY_PREFIX}/${name}`;
}

/** The declared type name a `$ref` or `$id` URL names. */
export function nameFromUrl(url) {
	const last = String(url).split("/").pop() ?? "";
	return last.replace(/\.json$/, "");
}

/**
 * The IR scalar a bare `{"type": X}` names.
 *
 * A property carrying only `type` is the same scalar row of the kind table with
 * zero constraints. Treating it as uncovered would make the committed bundle
 * unlowerable, which FR-082 says it is not.
 */
const SCALAR_OF = Object.freeze({
	string: "string",
	number: "float64",
	integer: "integer",
	boolean: "boolean",
});

/** Whether a subschema is a bare primitive: `{"type": X}` and nothing else. */
function barePrimitive(schema) {
	return (
		schema !== null &&
		typeof schema === "object" &&
		Object.keys(schema).every(
			(key) => key === "type" || key === "x-agent-ix-semantic-id",
		) &&
		typeof schema.type === "string" &&
		schema.type in SCALAR_OF
	);
}

/** Strict closed adjacent branch: `{kind: const, value: required payload}`. */
function adjacentBranch(branch) {
	if (!branch || typeof branch !== "object" || branch.type !== "object")
		return null;
	const properties = branch.properties;
	if (!properties || typeof properties !== "object") return null;
	const keys = Object.keys(properties);
	if (
		!keys.includes("kind") ||
		keys.some((key) => key !== "kind" && key !== "value")
	)
		return null;
	const tag = properties.kind;
	if (
		!tag ||
		typeof tag !== "object" ||
		typeof tag.const !== "string" ||
		Object.keys(tag).some((key) => key !== "const" && key !== "type")
	)
		return null;
	if (tag.type !== undefined && tag.type !== "string") return null;
	const required = branch.required;
	if (
		!Array.isArray(required) ||
		required.length !== keys.length ||
		keys.some((key) => !required.includes(key))
	)
		return null;
	if (
		JSON.stringify(branch.unevaluatedProperties) !== JSON.stringify({ not: {} })
	)
		return null;
	if (
		Object.keys(branch).some(
			(key) =>
				![
					"type",
					"properties",
					"required",
					"unevaluatedProperties",
					"description",
				].includes(key),
		)
	)
		return null;
	const payload = properties.value;
	if (
		payload !== undefined &&
		(!payload ||
			typeof payload !== "object" ||
			!(
				(typeof payload.$ref === "string" &&
					Object.keys(payload).every(
						(key) => key === "$ref" || key === "x-agent-ix-semantic-id",
					)) ||
				barePrimitive(payload)
			))
	)
		return null;
	return { name: tag.const, payload };
}

function adjacentVariants(branches, owner, file, minted) {
	if (!Array.isArray(branches) || branches.length < 2) return null;
	const parsed = branches.map(adjacentBranch);
	if (parsed.some((branch) => !branch)) return null;
	if (new Set(parsed.map((branch) => branch.name)).size !== parsed.length)
		return null;
	return parsed.map((branch) => {
		let payloadType;
		if (branch.payload) {
			if ("$ref" in branch.payload)
				payloadType = identityOf(nameFromUrl(branch.payload.$ref));
			else {
				const scalarName = `${owner}${segment(branch.name)}`;
				minted.push({
					name: scalarName,
					kind: "scalar",
					scalar: SCALAR_OF[branch.payload.type],
				});
				payloadType = identityOf(scalarName);
			}
		}
		return completeVariant(owner, { name: branch.name, payloadType }, file);
	});
}

/** Find `oneOf` keywords outside the three adjacent-union positions. */
function misplacedOneOf(schema) {
	const pointers = [];
	const walk = (node, at, position) => {
		if (!node || typeof node !== "object") return;
		if (Array.isArray(node)) {
			node.forEach((item, index) => {
				walk(item, `${at}/${index}`, "other");
			});
			return;
		}
		for (const [key, child] of Object.entries(node)) {
			const pointer = `${at}/${key}`;
			if (key === "oneOf") {
				if (!["top", "property", "item"].includes(position))
					pointers.push(pointer);
				walk(child, pointer, "other");
			} else if (
				key === "properties" &&
				position === "top" &&
				child &&
				typeof child === "object"
			) {
				for (const [name, property] of Object.entries(child))
					walk(property, `${pointer}/${name}`, "property");
			} else if (
				key === "items" &&
				position === "property" &&
				node.type === "array"
			) {
				walk(child, pointer, "item");
			} else {
				walk(child, pointer, "other");
			}
		}
	};
	walk(schema, "", "top");
	return pointers;
}

/**
 * A constraint in the shape `semantic-ir.schema.json` requires: an identity,
 * the subject it applies to, a diagnostic code and an origin — not a bare
 * keyword and value.
 *
 * The extra members are not ceremony. `appliesTo` is what lets a reader say
 * which type a violated constraint belongs to, and `diagnosticCode` is what a
 * generated package reports when it refuses a value. A constraint without them
 * can be checked but not explained.
 * Criterion references: FR-082-AC-1, FR-082-AC-5.
 */
function constraintOf(owner, keyword, operands, file) {
	return {
		identity: `${identityOf(owner)}/constraint/${keyword}`,
		appliesTo: identityOf(owner),
		keyword,
		operands,
		diagnosticCode: `agent-ix.semantic-core.${keyword.toUpperCase()}`,
		origin: {
			source: {
				sourceIdentity: "ix://agent-ix/semantic-core",
				path: `packages/semantic-core/generated/json-schema/${file}`,
				startLine: 1,
				startColumn: 1,
			},
		},
	};
}

/** Preserve the supported string facets at both named and minted scalar positions.
 * Criterion references: FR-082-AC-1, FR-082-AC-5.
 */
function stringConstraints(owner, schema, file) {
	const constraints = [];
	if (schema.minLength !== undefined)
		constraints.push(
			constraintOf(owner, "minLength", { value: schema.minLength }, file),
		);
	if (schema.pattern !== undefined)
		constraints.push(
			constraintOf(
				owner,
				"pattern",
				{ regex: schema.pattern, dialect: "ecma-262" },
				file,
			),
		);
	return constraints;
}

/** A source locus for a construct read out of `file`. */
function locus(file) {
	return {
		source: {
			sourceIdentity: "ix://agent-ix/semantic-core",
			path: `packages/semantic-core/generated/json-schema/${file}`,
			startLine: 1,
			startColumn: 1,
		},
	};
}

/**
 * A variant in the shape the schema requires.
 *
 * `nullable` and `defaultKind` are stated on every field rather than defaulted
 * by a reader, because "the schema said nothing" and "the schema said none"
 * are different facts and only one of them is a contract.
 */
function completeVariant(owner, variant, file) {
	return {
		identity: `${identityOf(owner)}/variant/${variant.name}`,
		name: variant.name,
		...(variant.payloadType ? { payloadType: variant.payloadType } : {}),
		origin: locus(file),
	};
}

/** The source wire form is carried through the IR's declared extension surface. */
function untaggedUnionExtension() {
	return {
		identity: UNTAGGED_UNION_EXTENSION,
		version: "1.0.0",
		required: false,
		payload: { wireForm: "untagged" },
	};
}

function diag(entry, message, locus_) {
	return { code: entry.code, message, locus: locus_ };
}

/**
 * `multiplicity` and the `presence` derived from it.
 *
 * `presence` is never stated independently: it is `required` exactly when
 * `lower >= 1`. fcd#179 deleted `PRESENCE_MULTIPLICITY_MISMATCH`, the FR-050
 * reader rule that used to re-derive the same relation and report a
 * disagreement; contract `2.0.0` authors `presence` independently (FR-106)
 * and this lowerer, having no authored presence to read from its JSON Schema
 * source, still derives one so the emitted document carries a value.
 */
export function multiplicityOf(schema, isRequired) {
	if (schema && schema.type === "array") {
		// Whether or not the property is named in `required`: an array-typed
		// member's lower bound is its `minItems`, and IR v1.1 has no way to say
		// "must be present and may be empty".
		const lower = typeof schema.minItems === "number" ? schema.minItems : 0;
		return {
			multiplicity: { lower, ordered: false, unique: false },
			presence: lower >= 1 ? "required" : "optional",
		};
	}
	const lower = isRequired ? 1 : 0;
	return {
		multiplicity: { lower, upper: 1, ordered: false, unique: false },
		presence: lower >= 1 ? "required" : "optional",
	};
}

/**
 * Lowers one property to a field, minting a named type for any anonymous
 * construct in the position.
 *
 * `field.typeRef` is a single identity, so no field may carry an inline shape:
 * an anonymous construct has to become its own named type or it cannot be
 * referenced at all.
 * Criterion references: FR-082-AC-1, FR-082-AC-5.
 */
function lowerProperty(owner, property, schema, isRequired, out, minted, file) {
	const at = `/properties/${property}`;
	const { multiplicity, presence } = multiplicityOf(schema, isRequired);
	const mint = (definition) => {
		const name = mintName(owner, property);
		minted.push({ name, ...definition });
		return identityOf(name);
	};
	/**
	 * JSON Schema's primitive `anyOf` branches carry their value directly.  A
	 * semantic-IR union can express that only through payload-bearing variants,
	 * so give each scalar branch a stable, position-derived declaration rather
	 * than dropping its payload or inventing the tagged `{ kind, value }` form.
	 *
	 * @param {readonly { type: keyof typeof SCALAR_OF }[]} branches
	 */
	const mintPrimitiveUnion = (branches) => {
		const name = mintName(owner, property);
		const variants = branches.map((branch) => {
			const scalarName = `${name}${segment(branch.type)}`;
			minted.push({
				name: scalarName,
				kind: "scalar",
				scalar: SCALAR_OF[branch.type],
			});
			return completeVariant(
				name,
				{ name: branch.type, payloadType: identityOf(scalarName) },
				file,
			);
		});
		minted.push({
			name,
			kind: "union",
			extensions: [untaggedUnionExtension()],
			variants,
		});
		return identityOf(name);
	};

	/** @type {string | null} */
	let typeRef = null;
	if (
		schema &&
		Object.hasOwn(schema, "oneOf") &&
		(!Array.isArray(schema.oneOf) ||
			Object.keys(schema).some(
				(key) => key !== "oneOf" && key !== "x-agent-ix-semantic-id",
			))
	) {
		out.push(
			diag(
				DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
				`oneOf at ${at} is not an adjacent union position`,
				`${at}/oneOf`,
			),
		);
		return null;
	}

	if (schema && typeof schema === "object" && "$ref" in schema) {
		typeRef = identityOf(nameFromUrl(schema.$ref));
	} else if (schema && Array.isArray(schema.oneOf)) {
		const name = mintName(owner, property);
		const variants = adjacentVariants(schema.oneOf, name, file, minted);
		if (!variants) {
			out.push(
				diag(
					DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
					`oneOf branches at ${at} are not closed adjacent variants`,
					`${at}/oneOf`,
				),
			);
			return null;
		}
		typeRef = mint({ kind: "union", extensions: [], variants });
	} else if (schema && Array.isArray(schema.anyOf)) {
		// Branches are all `$ref`s, or all recognised property-position forms.
		// A mixture is the case the table does not cover.
		const allRefs = schema.anyOf.every(
			(b) => b && typeof b === "object" && "$ref" in b,
		);
		const allPrimitive = schema.anyOf.every(barePrimitive);
		if (!allRefs && !allPrimitive) {
			out.push(
				diag(
					DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
					`anyOf branches at ${at} are neither all $refs nor all recognised property-position forms`,
					at,
				),
			);
			return null;
		}
		typeRef = allPrimitive
			? mintPrimitiveUnion(schema.anyOf)
			: mint({
					kind: "union",
					// JSON Schema `anyOf` selects a branch from the value itself.  It
					// does not add the TypeScript backend's `{ kind, value }` envelope.
					// Preserve that fact for the emitters rather than inventing a tag.
					extensions: [untaggedUnionExtension()],
					variants: schema.anyOf
						.map((b) => {
							const target = nameFromUrl(b.$ref);
							return { name: target, payloadType: identityOf(target) };
						})
						.map((v) => completeVariant(mintName(owner, property), v, file)),
				});
	} else if (
		schema &&
		schema.type === "string" &&
		typeof schema.const === "string"
	) {
		typeRef = mint({
			kind: "enum",
			variants: [
				completeVariant(
					mintName(owner, property),
					{ name: schema.const },
					file,
				),
			],
		});
	} else if (schema && schema.type === "string" && Array.isArray(schema.enum)) {
		typeRef = mint({
			kind: "enum",
			variants: schema.enum.map((v) =>
				completeVariant(mintName(owner, property), { name: String(v) }, file),
			),
		});
	} else if (schema && schema.type === "integer") {
		const name = mintName(owner, property);
		const constraints = [];
		if (typeof schema.minimum === "number")
			constraints.push(
				constraintOf(name, "min", { value: String(schema.minimum) }, file),
			);
		if (typeof schema.maximum === "number")
			constraints.push(
				constraintOf(name, "max", { value: String(schema.maximum) }, file),
			);
		typeRef = mint({ kind: "scalar", scalar: "integer", constraints });
	} else if (schema && schema.type === "array") {
		const items = schema.items;
		if (
			items &&
			Object.hasOwn(items, "oneOf") &&
			(!Array.isArray(items.oneOf) ||
				Object.keys(items).some(
					(key) => key !== "oneOf" && key !== "x-agent-ix-semantic-id",
				))
		) {
			out.push(
				diag(
					DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
					`oneOf at ${at}/items is not an adjacent array item`,
					`${at}/items/oneOf`,
				),
			);
			return null;
		}
		if (items && typeof items === "object" && "$ref" in items) {
			typeRef = identityOf(nameFromUrl(items.$ref));
		} else if (items && Array.isArray(items.oneOf)) {
			const name = mintName(owner, property);
			const variants = adjacentVariants(items.oneOf, name, file, minted);
			if (!variants) {
				out.push(
					diag(
						DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
						`array items at ${at} are not closed adjacent oneOf variants`,
						`${at}/items/oneOf`,
					),
				);
				return null;
			}
			typeRef = mint({ kind: "union", extensions: [], variants });
		} else if (
			items &&
			Array.isArray(items.anyOf) &&
			items.anyOf.every(barePrimitive)
		) {
			typeRef = mintPrimitiveUnion(items.anyOf);
		} else if (barePrimitive(items)) {
			typeRef = mint({ kind: "scalar", scalar: SCALAR_OF[items.type] });
		} else {
			out.push(
				diag(
					DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
					`array items at ${at} is not a $ref`,
					at,
				),
			);
			return null;
		}
	} else if (
		schema &&
		typeof schema === "object" &&
		Object.keys(schema).length === 0
	) {
		// The unconstrained property. `JsonObject` narrows "any JSON value" to
		// "any JSON object": IR v1.1 has no any-type, so this is a declared
		// representability loss rather than a faithful lowering, and it is
		// recorded as one instead of being repaired by editing a published
		// schema.
		typeRef = mint({ kind: "record", fields: [], unknownPolicy: "preserve" });
	} else if (barePrimitive(schema) && schema.type !== "string") {
		typeRef = mint({ kind: "scalar", scalar: SCALAR_OF[schema.type] });
	} else if (schema && schema.type === "string") {
		typeRef = mint({
			kind: "scalar",
			scalar: "string",
			constraints: stringConstraints(mintName(owner, property), schema, file),
		});
	} else {
		out.push(
			diag(
				DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
				`no kind-assignment row covers the shape at ${at}`,
				at,
			),
		);
		return null;
	}

	return {
		// A field mints no slot segment of its own either (same finding 6
		// fix as `identityOf` above): it nests directly under its owner.
		identity: `${identityOf(owner)}/${property}`,
		name: property,
		typeRef,
		presence,
		// Stated, never defaulted: the JSON Schema carries no nullability or
		// default-kind, and recording "none" says the contract has none rather
		// than that the lowering did not look.
		nullable: false,
		defaultKind: "none",
		origin: locus(file),
		multiplicity,
	};
}

/**
 * Lowers the whole document set.
 *
 * Returns `{ document }` or `{ diagnostics }`, never a partial document: a
 * lowering that emitted what it managed would produce IR quietly less
 * constrained than its source, which every downstream package would then
 * accept.
 */
/**
 * The members `semantic-ir.schema.json` requires of every type definition.
 *
 * `origin` is a source locus rather than a generated origin: these types come
 * from a committed schema document, and saying "generated" would lose the one
 * fact a reader needs, which is *which document* to open.
 */
function complete(definition, file) {
	return {
		identity: definition.identity,
		displayName: definition.name,
		kind: definition.kind,
		roles: [],
		origin: {
			source: {
				sourceIdentity: "ix://agent-ix/semantic-core",
				path: `packages/semantic-core/generated/json-schema/${file}`,
				startLine: 1,
				startColumn: 1,
			},
		},
		constraints: definition.constraints ?? [],
		extensions: definition.extensions ?? [],
		unknownPolicy: definition.unknownPolicy ?? "reject",
		...(definition.fields ? { fields: definition.fields } : {}),
		...(definition.variants ? { variants: definition.variants } : {}),
		...(definition.scalar ? { scalar: definition.scalar } : {}),
	};
}

/**
 * The `source` block a bundle names itself by: the version segment of its own
 * documents' `$id` (`<base>/<version>/<Name>.json`). `undefined` when the
 * first document's `$id` carries none.
 */
function bundleSource(documents) {
	const id = documents[0]?.[1]?.$id;
	const version =
		typeof id === "string"
			? /\/(\d+\.\d+\.\d+[^/]*)\/[^/]+$/.exec(id)?.[1]
			: undefined;
	if (!version) return undefined;
	return {
		identity: "ix://agent-ix/semantic-core",
		version,
		dialect: "spec-bundle",
	};
}

/** Criterion references: FR-082-AC-1, FR-082-AC-5. */
export function lowerBundle(documents, options = {}) {
	/** @type {{ code: string, message: string, locus: string }[]} */
	const out = [];
	/** @type {Record<string, unknown>[]} */
	const types = [];

	for (const [file, schema] of [...documents].sort((a, b) =>
		a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0,
	)) {
		for (const { keyword, pointer } of unrecognisedKeywords(schema)) {
			out.push(
				diag(
					DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_KEYWORD,
					`unrecognised keyword \`${keyword}\` at ${file}${pointer}`,
					`${file}${pointer}`,
				),
			);
		}
		for (const pointer of misplacedOneOf(schema)) {
			out.push(
				diag(
					DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
					`oneOf at ${file}${pointer} is outside an adjacent union position`,
					`${file}${pointer}`,
				),
			);
		}
	}
	if (out.length > 0) return { diagnostics: Object.freeze(out) };

	for (const [file, schema] of [...documents].sort((a, b) =>
		a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0,
	)) {
		const name = nameFromUrl(schema.$id ?? file);
		if (schema["x-agent-ix-semantic-id"] !== identityOf(name)) {
			out.push(
				diag(
					DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
					`${file} carries no matching x-agent-ix-semantic-id`,
					`${file}/x-agent-ix-semantic-id`,
				),
			);
			continue;
		}
		/** @type {Record<string, unknown>[]} */
		const minted = [];
		if (
			Object.hasOwn(schema, "oneOf") &&
			(!Array.isArray(schema.oneOf) ||
				Object.keys(schema).some(
					(key) =>
						![
							"$schema",
							"$id",
							"description",
							"oneOf",
							"x-agent-ix-semantic-id",
						].includes(key),
				))
		) {
			out.push(
				diag(
					DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
					`${file} oneOf is not a top-level adjacent union`,
					`${file}/oneOf`,
				),
			);
			continue;
		}

		if (schema.type === "object") {
			// A sealed object admits no member it did not evaluate. Defaulting a
			// policy for an unsealed one would let a generated package accept a
			// document the schema refuses, so an absent seal is a shape error
			// rather than a default.
			const seal = schema.unevaluatedProperties;
			if (seal === undefined) {
				out.push(
					diag(
						DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
						`${file} is a type: "object" with no unevaluatedProperties; the committed bundle seals every object schema`,
						`${file}/unevaluatedProperties`,
					),
				);
				continue;
			}
			if (
				seal === null ||
				typeof seal !== "object" ||
				!("not" in seal) ||
				Object.keys(seal).length !== 1 ||
				Object.keys(seal.not ?? {}).length !== 0
			) {
				out.push(
					diag(
						DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
						`${file} carries an unevaluatedProperties other than {"not": {}}`,
						`${file}/unevaluatedProperties`,
					),
				);
				continue;
			}

			const required = new Set(schema.required ?? []);
			const fields = [];
			for (const [property, sub] of Object.entries(schema.properties ?? {})) {
				const field = lowerProperty(
					name,
					property,
					sub,
					required.has(property),
					out,
					minted,
					file,
				);
				if (field) fields.push(field);
			}
			types.push(
				complete(
					{
						name,
						identity: identityOf(name),
						kind: "record",
						fields,
						unknownPolicy: "reject",
					},
					file,
				),
			);
		} else if (schema.type === "string" && Array.isArray(schema.enum)) {
			types.push(
				complete(
					{
						name,
						identity: identityOf(name),
						kind: "enum",
						variants: schema.enum.map((v) =>
							completeVariant(name, { name: String(v) }, file),
						),
					},
					file,
				),
			);
		} else if (schema.type === "string") {
			types.push(
				complete(
					{
						name,
						identity: identityOf(name),
						kind: "scalar",
						scalar: "string",
						constraints: stringConstraints(name, schema, file),
					},
					file,
				),
			);
		} else if (Array.isArray(schema.oneOf)) {
			const variants = adjacentVariants(schema.oneOf, name, file, minted);
			if (!variants) {
				out.push(
					diag(
						DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
						`${file} oneOf branches are not closed adjacent variants`,
						`${file}/oneOf`,
					),
				);
				continue;
			}
			types.push(
				complete(
					{
						name,
						identity: identityOf(name),
						kind: "union",
						extensions: [],
						variants,
					},
					file,
				),
			);
		} else if (Array.isArray(schema.anyOf)) {
			if (
				!schema.anyOf.every((b) => b && typeof b === "object" && "$ref" in b)
			) {
				out.push(
					diag(
						DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
						`${file} top-level anyOf branches are not all $refs`,
						`${file}/anyOf`,
					),
				);
				continue;
			}
			types.push(
				complete(
					{
						name,
						identity: identityOf(name),
						kind: "union",
						extensions: [untaggedUnionExtension()],
						variants: schema.anyOf.map((b) => {
							const target = nameFromUrl(b.$ref);
							return completeVariant(
								name,
								{ name: target, payloadType: identityOf(target) },
								file,
							);
						}),
					},
					file,
				),
			);
		} else {
			out.push(
				diag(
					DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
					`no kind-assignment row covers ${file}`,
					file,
				),
			);
			continue;
		}

		for (const definition of minted) {
			types.push(
				complete(
					{ ...definition, identity: identityOf(definition.name) },
					file,
				),
			);
		}
	}

	if (out.length > 0) return { diagnostics: Object.freeze(out) };
	const source = options.source ?? bundleSource(documents);
	if (!source) {
		return {
			diagnostics: Object.freeze([
				diag(
					DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_SHAPE,
					"no source was supplied and the bundle's own `$id` carries no version segment to name it by",
					"/documents",
				),
			]),
		};
	}
	return {
		document: {
			contractVersion: "2.0.0",
			canonicalization: { algorithm: "rfc8785-v1" },
			source,
			package: options.package ?? {
				identity: "agent-ix/semantic-kernel",
				version: "0.3.1",
				mappingVersions: [],
				profileVersions: [],
			},
			occurrences: [],
			extensions: [],
			constructs: [],
			types: types.sort((a, b) =>
				String(a.name) < String(b.name)
					? -1
					: String(a.name) > String(b.name)
						? 1
						: 0,
			),
		},
	};
}
