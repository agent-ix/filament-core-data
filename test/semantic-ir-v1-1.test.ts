import { execFileSync } from "node:child_process";
import {
	existsSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { homedir, tmpdir } from "node:os";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import { describe, expect, it } from "vitest";
import {
	canonical,
	normalize,
	readSemanticIr,
} from "./semantic-ir-v1-1-reader";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const schemaRoot = resolve(root, "schema/semantic/v1");
const fixtureRoot = resolve(root, "fixtures/semantic/v1");
const schemaBase = "https://schemas.agent-ix.org/filament-core-data/v1/";
/**
 * Issue #34 (semantic IR v1.1) matrix trace inventory:
 * TC-203, TC-204, TC-206, TC-207, TC-208, TC-209, TC-210, TC-211,
 * TC-212, TC-213, TC-214, TC-215, TC-216, TC-217, TC-218, TC-219, TC-220,
 * TC-221, TC-222, TC-223, TC-224, TC-225, TC-226, TC-227, TC-228, TC-229,
 * TC-230, TC-232, TC-233, TC-237, TC-238,
 * TC-239, TC-240, TC-241, TC-242, TC-243, TC-244, TC-245, TC-246.
 * Acceptance criteria: FR-020-AC-7..8, FR-027-AC-1..2, FR-027-AC-4..9, FR-028-AC-1..13,
 * FR-029-AC-1..8, FR-030-AC-1..6.
 * Constraints: FR-027-CON-2, FR-028-CON-1..2, FR-029-CON-1..2, FR-030-CON-2.
 * fcd#179 deleted TC-231, TC-234, TC-235, TC-236 (NFR-013 and FR-030-CON-1,
 * whose subjects were the deleted 1.0.0/1.1.0 contracts, no longer exist).
 * fcd#179 also deleted TC-205 and FR-027-AC-3: PRESENCE_MULTIPLICITY_MISMATCH
 * was enforced only outside contract 2.0.0 (FR-106-AC-4 exempts 2.0.0 itself),
 * and 2.0.0 is now the only contract, so the enforced side is unreachable —
 * the reader case it probed (field-presence-contradicts-multiplicity) was
 * removed from negative/reader-cases.json by R1, leaving no case to assert on.
 */

type JsonObject = Record<string, unknown>;

function readJson(path: string): unknown {
	return JSON.parse(readFileSync(resolve(fixtureRoot, path), "utf8"));
}

function object(value: unknown, label: string): JsonObject {
	expect(
		value !== null && typeof value === "object" && !Array.isArray(value),
		label,
	).toBe(true);
	return value as JsonObject;
}

function array(value: unknown, label: string): unknown[] {
	expect(Array.isArray(value), label).toBe(true);
	return value as unknown[];
}

const schemas = readdirSync(schemaRoot)
	.filter((name) => name.endsWith(".schema.json"))
	.sort()
	.map((name) => ({
		name,
		value: JSON.parse(
			readFileSync(resolve(schemaRoot, name), "utf8"),
		) as JsonObject,
	}));

const ajv = new Ajv2020({
	allErrors: true,
	strict: true,
	strictRequired: false,
});
addFormats(ajv);
for (const schema of schemas) ajv.addSchema(schema.value);

function validates(schemaName: string, value: unknown): boolean {
	const validate = ajv.getSchema(`${schemaBase}${schemaName}`);
	if (!validate) throw new Error(`schema was not registered: ${schemaName}`);
	return validate(value) as boolean;
}

function clone<T>(value: T): T {
	return structuredClone(value);
}

function parentAt(
	value: unknown,
	path: string,
): [JsonObject | unknown[], string] {
	const parts = path.split(".");
	const last = parts.pop();
	if (!last) throw new Error(`invalid mutation path: ${path}`);
	let cursor = value as JsonObject | unknown[];
	for (const part of parts) {
		const index = Array.isArray(cursor) ? Number(part) : part;
		cursor = cursor[index as never] as JsonObject | unknown[];
	}
	return [cursor, last];
}

function setAt(value: unknown, path: string, replacement: unknown): void {
	const [parent, key] = parentAt(value, path);
	if (Array.isArray(parent)) parent[Number(key)] = replacement;
	else parent[key] = replacement;
}

function removeAt(value: unknown, path: string): void {
	const [parent, key] = parentAt(value, path);
	if (Array.isArray(parent)) parent.splice(Number(key), 1);
	else delete parent[key];
}

type NegativeCase = {
	id: string;
	schema: string;
	base: string;
	set?: { path: string; value: unknown };
	remove?: string;
	code: string;
	note?: string;
};

function negativeCase(id: string): NegativeCase {
	const entry = array(readJson("negative/cases.json"), "negative cases")
		.map((value) => object(value, "case"))
		.find((value) => value.id === id);
	if (!entry) throw new Error(`negative case is not recorded: ${id}`);
	return entry as unknown as NegativeCase;
}

/** Applies a recorded negative case and returns whether the mutated document validates. */
function negativeValidates(id: string): {
	valid: boolean;
	entry: NegativeCase;
} {
	const entry = negativeCase(id);
	const value = clone(readJson(entry.base));
	if (entry.set) setAt(value, entry.set.path, entry.set.value);
	if (entry.remove) removeAt(value, entry.remove);
	return { valid: validates(entry.schema, value), entry };
}

function schemaNamed(name: string): JsonObject {
	return object(schemas.find((schema) => schema.name === name)?.value, name);
}

describe("semantic IR v1.1 baseline and non-disruption", () => {
	/**
	 * Traces: TC-208; FR-027-AC-6.
	 * fcd#179 deleted contracts 1.0.0 and 1.1.0; 2.0.0 is the only one, and
	 * deleted the two fixtures that used to be frozen at them
	 * (`semantic-ir.json`, `config-version-v1-1.json`) rather than keeping
	 * them on disk as refused negative evidence — their refusal is asserted
	 * over an inline document instead (`TestContract20`'s Rust and Python
	 * mirrors, `crates/extraction-frontend/tests/constructs.rs`'s `tc_1756`).
	 */
	it("validates the v1 positive package manifest", () => {
		const manifest = object(
			readJson("positive/package-manifest.json"),
			"v1 manifest",
		);
		expect(
			validates("package-manifest.schema.json", manifest),
			JSON.stringify(ajv.errors),
		).toBe(true);
	});
});

describe("semantic IR v1.1 schema inventory (red until Tasks 035..038 land)", () => {
	/** Traces: TC-223, TC-230; FR-029-AC-5, FR-030-AC-4. */
	it("declares the v1.1 discriminator, node families, and closed vocabularies", () => {
		const ir = object(
			schemas.find(({ name }) => name === "semantic-ir.schema.json")?.value,
			"semantic-ir schema",
		);
		const defs = object(ir.$defs, "$defs");
		const properties = object(ir.properties, "properties");
		const version = object(properties.contractVersion, "contractVersion");
		// fcd#179: 2.0.0 is the only contract version this schema admits.
		expect(version.enum, "contractVersion enum").toEqual(["2.0.0"]);
		for (const def of [
			"multiplicity",
			"relationship",
			"operation",
			"clause",
			"constraint",
		])
			expect(defs, def).toHaveProperty(def);
		const field = object(defs.field, "field");
		const fieldProperties = object(field.properties, "field properties");
		expect(fieldProperties).toHaveProperty("multiplicity");
		expect(fieldProperties).toHaveProperty("unit");
		const constraint = JSON.stringify(defs.constraint);
		expect(constraint).not.toContain('"keyword":{"type":"string"');
		expect(constraint).not.toContain('"operands":{}');
		const common = object(
			schemas.find(({ name }) => name === "common.schema.json")?.value,
			"common schema",
		);
		expect(object(common.$defs, "common $defs")).toHaveProperty("target");
	});
});

describe("FR-030 version discriminator, source dialect, and manifest targets", () => {
	/** Traces: TC-227; FR-030-AC-1. */
	it("accepts documents whose dialect names a frontend", () => {
		for (const fixture of [
			"positive/semantic-ir-v1-1.json",
			"positive/semantic-ir-v1-1-spec-bundle.json",
		]) {
			const ir = object(readJson(fixture), fixture);
			expect(ir.contractVersion, fixture).toBe("2.0.0");
			expect(
				validates("semantic-ir.schema.json", ir),
				`${fixture}: ${JSON.stringify(ajv.errors)}`,
			).toBe(true);
		}
		const dialects = new Set(
			[
				"positive/semantic-ir-v1-1.json",
				"positive/semantic-ir-v1-1-spec-bundle.json",
			].map(
				(fixture) =>
					object(object(readJson(fixture), fixture).source, "source").dialect,
			),
		);
		expect(dialects).toEqual(new Set(["typespec", "spec-bundle"]));
	});

	/** Traces: TC-228; FR-030-AC-2. */
	it("rejects the retired JSON Schema dialect constant on a 1.1.0 document and cites ADR-0005", () => {
		const { valid, entry } = negativeValidates(
			"ir-v1-1-retired-json-schema-dialect",
		);
		expect(valid).toBe(false);
		expect(entry.code).toBe("agent-ix.semantic-ir.RETIRED_SOURCE_DIALECT");
		expect(entry.note ?? "").toContain("ADR-0005");
		// fcd#179 deleted contract 1.0.0 and the fixture once frozen at it
		// (`ir-v1-0-frontend-dialect`, dropped from negative/cases.json); a
		// document still declaring 1.0.0 is refused outright (NFR-044-AC-1),
		// regardless of its dialect, so the check moves to an inline document.
		const stillDeclares1_0_0 = clone(
			readJson("positive/semantic-ir-v1-1.json"),
		);
		setAt(stillDeclares1_0_0, "contractVersion", "1.0.0");
		expect(
			validates("semantic-ir.schema.json", stillDeclares1_0_0),
			"a document still declaring the deleted 1.0.0 contract",
		).toBe(false);
	});

	/** Traces: TC-229; FR-030-AC-3. */
	it("binds manifest targets to the declared registry", () => {
		const manifest = object(
			readJson("positive/package-manifest.json"),
			"manifest",
		);
		expect(manifest.targets).toEqual(["rust", "markdown"]);
		expect(validates("package-manifest.schema.json", manifest)).toBe(true);
		const { valid, entry } = negativeValidates("manifest-unknown-target");
		expect(valid).toBe(false);
		expect(entry.set?.value).toBe("go");
		const profileTarget = clone(manifest);
		setAt(profileTarget, "profiles.0.targets.0", "go");
		expect(validates("package-manifest.schema.json", profileTarget)).toBe(
			false,
		);
	});

	/** Traces: TC-230; FR-030-AC-4, FR-030-CON-2. */
	it("defines the target and representation registries once in the common schema", () => {
		const common = object(
			schemaNamed("common.schema.json").$defs,
			"common $defs",
		);
		const target = object(common.target, "target");
		expect(target.enum).toEqual([
			"json-schema",
			"rust",
			"typescript",
			"python-pydantic-v2",
			"python-dataclass",
			"sysml-v2-textual",
		]);
		expect(
			object(common.representationFormat, "representationFormat").enum,
		).toEqual([
			"markdown",
			"json",
			"postgresql",
			"protobuf",
			"avro",
			"arrow",
			"parquet",
			"csv",
			"tsv",
		]);
		const manifest = JSON.stringify(
			schemaNamed("package-manifest.schema.json"),
		);
		const contract = JSON.stringify(schemaNamed("target-contract.schema.json"));
		const representation = JSON.stringify(
			schemaNamed("representation.schema.json"),
		);
		expect(
			manifest.split("common.schema.json#/$defs/manifestTarget").length,
		).toBe(3);
		expect(contract).toContain(
			'"target":{"$ref":"common.schema.json#/$defs/target"}',
		);
		expect(representation).toContain(
			'"format":{"$ref":"common.schema.json#/$defs/representationFormat"}',
		);
		for (const text of [manifest, contract, representation])
			expect(
				text.includes('"json-schema","rust","typescript"'),
				"inline copy of the generated-target registry",
			).toBe(false);
	});

	/** Traces: TC-246; FR-030-AC-5, FR-030-AC-6. */
	it("rejects unknown contract versions and unknown dialects before emission", () => {
		expect(negativeValidates("ir-v1-1-unsupported-version").valid).toBe(false);
		// fcd#179 deleted contract 1.0.0 and the fixture once frozen at it
		// (`ir-unknown-version`, dropped from negative/cases.json); a document
		// still declaring 1.0.0 is refused outright (NFR-044-AC-1), so the
		// check moves to an inline document.
		const stillDeclares1_0_0 = clone(
			readJson("positive/semantic-ir-v1-1.json"),
		);
		setAt(stillDeclares1_0_0, "contractVersion", "1.0.0");
		expect(
			validates("semantic-ir.schema.json", stillDeclares1_0_0),
			"a document still declaring the deleted 1.0.0 contract",
		).toBe(false);
		const dialect = negativeValidates("ir-v1-1-unknown-dialect");
		expect(dialect.valid).toBe(false);
		expect(dialect.entry.set?.value).toBe("avro");
		const version = object(
			schemaNamed("semantic-ir.schema.json").properties,
			"properties",
		);
		// fcd#179: 2.0.0 is the only contract version this schema admits.
		expect(object(version.contractVersion, "contractVersion").enum).toEqual([
			"2.0.0",
		]);
	});
});

type ReaderCase = {
	id: string;
	base: string;
	set: { path: string; value: unknown };
	also?: { path: string; value: unknown };
	code: string;
	path: string;
};

function readerCase(id: string): { entry: ReaderCase; document: unknown } {
	const entry = array(readJson("negative/reader-cases.json"), "reader cases")
		.map((value) => object(value, "reader case"))
		.find((value) => value.id === id) as unknown as ReaderCase | undefined;
	if (!entry) throw new Error(`reader case is not recorded: ${id}`);
	const document = clone(readJson(entry.base));
	setAt(document, entry.set.path, entry.set.value);
	if (entry.also) setAt(document, entry.also.path, entry.also.value);
	return { entry, document };
}

function expectReaderFailure(id: string): void {
	const { entry, document } = readerCase(id);
	const diagnostics = readSemanticIr(document);
	const hit = diagnostics.find((diagnostic) => diagnostic.code === entry.code);
	expect(hit, `${id}: ${JSON.stringify(diagnostics)}`).toBeDefined();
	expect(hit?.path, `${id} locus`).toBe(entry.path);
}

function goldenV11(): JsonObject {
	const document = object(
		readJson("positive/semantic-ir-v1-1.json"),
		"1.1.0 golden",
	);
	expect(
		validates("semantic-ir.schema.json", document),
		JSON.stringify(ajv.errors),
	).toBe(true);
	expect(readSemanticIr(document), "golden reader diagnostics").toEqual([]);
	return document;
}

function fieldNamed(
	document: JsonObject,
	typeName: string,
	name: string,
): JsonObject {
	const definition = array(document.types, "types")
		.map((value) => object(value, "type"))
		.find((value) => value.displayName === typeName);
	const field = array(object(definition, typeName).fields, "fields")
		.map((value) => object(value, "field"))
		.find((value) => value.name === name);
	return object(field, `${typeName}.${name}`);
}

/** Small seeded generator so the property cases need no external library. */
function seededRandom(seed: number): () => number {
	let state = seed >>> 0;
	return () => {
		state = (state * 1664525 + 1013904223) >>> 0;
		return state / 0x100000000;
	};
}

/** Traces: TC-1830; FR-145-CON-3. */
it("TC-1830 second TypeScript reader refuses malformed UTF-16 names and values", () => {
	for (const malformed of ["\ud800", "\udc00", "a\ud800b"]) {
		expect(() => canonical({ displayName: malformed })).toThrow(
			/unpaired UTF-16 surrogate/,
		);
		expect(() => canonical({ [malformed]: "name" })).toThrow(
			/unpaired UTF-16 surrogate/,
		);
	}
	expect(canonical({ "\ud83d\ude00": "\ud83d\ude00" })).toBe('{"😀":"😀"}');
});

/** Traces: TC-1836; FR-145-CON-3. */
it("TC-1836 second TypeScript reader refuses non-finite numbers", () => {
	for (const value of [
		Number.NaN,
		Number.POSITIVE_INFINITY,
		Number.NEGATIVE_INFINITY,
	]) {
		expect(() => canonical({ value })).toThrow(/non-finite number/);
	}
	expect(canonical({ value: 1e-7 })).toBe('{"value":1e-7}');
});

describe("FR-027 field multiplicity and units", () => {
	/** Traces: TC-203; FR-027-AC-1, FR-020-AC-7, US-006-EX-1. */
	it("validates a 0..1 field with presence authored explicitly and rejects one with presence omitted", () => {
		const document = goldenV11();
		const summary = fieldNamed(document, "Artifact", "summary");
		expect(summary.multiplicity).toEqual({
			lower: 0,
			upper: 1,
			ordered: false,
			unique: false,
		});
		expect(summary.presence).toBe("optional");
		expect(
			negativeValidates("ir-v2-field-without-presence").valid,
			"presence is schema-required and never derived from multiplicity",
		).toBe(false);
		const first = normalize(document);
		const second = normalize(JSON.parse(first));
		expect(second).toBe(first);
		const random = seededRandom(203);
		for (let iteration = 0; iteration < 64; iteration += 1) {
			const mutated = clone(document);
			const lower = random() < 0.5 ? 0 : 1;
			const upper =
				random() < 0.3 ? undefined : lower + Math.floor(random() * 3);
			const multiplicity: Record<string, unknown> = { lower };
			if (upper !== undefined) multiplicity.upper = upper;
			// Owner ruling 2026-09-19T15:39:32Z on FCD #199: every emitted
			// multiplicity carries both flags as required booleans, on a
			// single-valued field exactly as on a collection.
			multiplicity.ordered = random() < 0.5;
			multiplicity.unique = random() < 0.5;
			setAt(mutated, "types.3.fields.1.multiplicity", multiplicity);
			setAt(
				mutated,
				"types.3.fields.1.presence",
				lower >= 1 ? "required" : "optional",
			);
			expect(readSemanticIr(mutated), JSON.stringify(multiplicity)).toEqual([]);
			const bytes = normalize(mutated);
			expect(normalize(JSON.parse(bytes))).toBe(bytes);
		}
	});

	/** Traces: TC-204; FR-027-AC-2. */
	it("preserves ordered and unique flags on a 1..* field", () => {
		const tags = fieldNamed(goldenV11(), "Artifact", "tags");
		expect(tags.multiplicity).toEqual({
			lower: 1,
			ordered: true,
			unique: true,
		});
		expect(tags.presence).toBe("required");
		const bytes = normalize(readJson("positive/semantic-ir-v1-1.json"));
		expect(bytes).toContain('"ordered":true');
		expect(bytes).toContain('"unique":true');
	});

	// fcd#179 deleted TC-205 and FR-027-AC-3 (this test's whole subject):
	// PRESENCE_MULTIPLICITY_MISMATCH was enforced only outside contract 2.0.0
	// (FR-106-AC-4 exempts 2.0.0 itself, fcd#182 is the open question on
	// whether that should change), and 2.0.0 is now the only contract, so
	// the enforced side is unreachable. R1 deleted the diagnostic, the
	// reader case (field-presence-contradicts-multiplicity), and the
	// version-conditional gate in checkField/_check_field; this test would
	// otherwise just throw "reader case is not recorded".

	/** Traces: TC-206; FR-027-AC-4. */
	it("fails inverted and negative bounds and accepts 0..0", () => {
		expectReaderFailure("field-upper-below-lower");
		expect(negativeValidates("ir-v1-1-negative-lower").valid).toBe(false);
		const document = clone(goldenV11());
		setAt(document, "types.3.fields.1.multiplicity", {
			lower: 0,
			upper: 0,
			ordered: false,
			unique: false,
		});
		expect(validates("semantic-ir.schema.json", document)).toBe(true);
		expect(readSemanticIr(document)).toEqual([]);
	});

	/** Traces: TC-207; FR-027-AC-5, FR-027-CON-2. */
	it("accepts a unit on a scalar field and rejects it on a record field", () => {
		const duration = fieldNamed(goldenV11(), "Artifact", "duration");
		expect(duration.unit).toBe("s");
		expectReaderFailure("field-unit-on-record");
		expect(negativeValidates("ir-v1-1-empty-unit").valid).toBe(false);
		const aliased = clone(goldenV11());
		setAt(aliased, "types.3.fields.0.unit", "kg");
		expect(readSemanticIr(aliased), "alias of scalar accepts a unit").toEqual(
			[],
		);
		expectReaderFailure("field-unresolved-type-ref");
	});

	/**
	 * Traces: TC-208; FR-027-AC-6.
	 *
	 * `multiplicity` is schema-required under contract `2.0.0`; a field that
	 * omits it is a named refusal, never a value derived from `presence`.
	 */
	it("refuses a field without multiplicity rather than deriving it from presence", () => {
		expect(
			negativeValidates("ir-v2-field-without-multiplicity").valid,
			"2.0.0 requires it",
		).toBe(false);
	});

	/**
	 * Traces: TC-237; FR-027-AC-8.
	 *
	 * FSpec model-complete.md: every multiplicity carries `ordered` and
	 * `unique`. Owner ruling (2026-09-19T15:39:32Z) on FCD #199, superseding
	 * R2 of the #199/#200 review round: `FLAGS_ON_NON_COLLECTION` is
	 * deleted, not corrected — every producer clamps both flags to `false`
	 * when `upper` is at most one, and the reader no longer checks the
	 * combination at all.
	 */
	it("does not refuse ordered or unique flags on a single-valued field", () => {
		const document = clone(goldenV11());
		setAt(document, "types.3.fields.0.multiplicity", {
			lower: 1,
			upper: 1,
			ordered: true,
			unique: false,
		});
		expect(readSemanticIr(document)).toEqual([]);
	});

	/** Traces: TC-238; FR-027-AC-9. */
	it("classifies multiplicity narrowing as breaking and widening as additive", () => {
		const cases = array(readJson("compatibility/cases.json"), "cases").map(
			(value) => object(value, "case"),
		);
		const byId = new Map(cases.map((entry) => [String(entry.id), entry]));
		expect(byId.get("multiplicity-widening")?.expected).toBe("additive");
		expect(byId.get("multiplicity-narrowing")?.expected).toBe("breaking");
		expect(byId.get("unit-change")?.expected).toBe("breaking");
		expect(byId.get("ordered-flag-change")?.expected).toBe("breaking");
		expect(byId.get("unique-flag-change")?.expected).toBe("breaking");
	});
});

const CLOSED_KEYWORDS = [
	"min",
	"max",
	"exclusiveMin",
	"exclusiveMax",
	"pattern",
	"minLength",
	"maxLength",
	"enumValues",
	"nonEmpty",
	"unique",
	"format",
];

function allConstraints(document: JsonObject): JsonObject[] {
	return array(document.types, "types").flatMap((type) =>
		array(object(type, "type").constraints, "constraints").map((value) =>
			object(value, "constraint"),
		),
	);
}

describe("FR-029 closed constraint vocabulary", () => {
	/** Traces: TC-219; FR-029-AC-1. */
	it("has one validating positive fixture per closed keyword", () => {
		const keywords = new Set(
			allConstraints(goldenV11()).map((constraint) =>
				String(constraint.keyword),
			),
		);
		for (const keyword of CLOSED_KEYWORDS)
			expect(keywords, keyword).toContain(keyword);
	});

	/** Traces: TC-220; FR-029-AC-2, US-006-EX-4. */
	it("fails an unknown keyword at the constraint locus", () => {
		const { valid, entry } = negativeValidates("constraint-unknown-keyword");
		expect(valid).toBe(false);
		expect(entry.set?.value).toBe("mnimum");
		const { document } = readerCase("constraint-string-operand-on-number");
		setAt(document, "types.1.constraints.0.keyword", "mnimum");
		const hit = readSemanticIr(document).find(
			(diagnostic) =>
				diagnostic.code === "agent-ix.semantic-ir.UNKNOWN_CONSTRAINT_KEYWORD",
		);
		expect(hit?.path).toBe("types.1.constraints.0.keyword");
	});

	/** Traces: TC-221; FR-029-AC-3. */
	it("fails a string operand on a numeric bound and a negative length", () => {
		expectReaderFailure("constraint-string-operand-on-number");
		expect(negativeValidates("constraint-negative-min-length").valid).toBe(
			false,
		);
		expect(negativeValidates("constraint-empty-enum-values").valid).toBe(false);
	});

	/** Traces: TC-222; FR-029-AC-4. */
	it("fails a pattern constraint without a dialect", () => {
		expect(negativeValidates("constraint-pattern-without-dialect").valid).toBe(
			false,
		);
	});

	/** Traces: TC-223; FR-029-AC-5. */
	it("declares no free keyword and no untyped operands path", () => {
		const constraint = object(
			object(schemaNamed("semantic-ir.schema.json").$defs, "$defs").constraint,
			"constraint",
		);
		const variants = array(constraint.oneOf, "constraint variants").map(
			(value) => object(value, "variant"),
		);
		const declared = new Set<string>();
		for (const variant of variants) {
			const properties = object(variant.properties, "properties");
			const keyword = object(properties.keyword, "keyword");
			for (const value of array(keyword.enum, "keyword enum"))
				declared.add(String(value));
			const operands = object(properties.operands, "operands");
			expect(operands.additionalProperties, "typed operands").toBe(false);
			expect(operands.type).toBe("object");
		}
		expect([...declared].sort()).toEqual([...CLOSED_KEYWORDS].sort());
		const text = JSON.stringify(constraint);
		expect(text).not.toContain('"keyword":{"type":"string"');
		expect(text).not.toContain('"operands":{}');
		expect(text).not.toContain('"items":{}');
		expect(negativeValidates("constraint-untyped-operand").valid).toBe(false);
		expect(negativeValidates("constraint-unnamespaced-format").valid).toBe(
			false,
		);
	});

	/**
	 * Traces: TC-224; FR-029-CON-1.
	 * fcd#179 deleted `positive/semantic-ir.json`; it carried no constraints,
	 * so this now checks only the golden `2.0.0` fixture.
	 */
	it("finds every v1 fixture constraint inside the closed vocabulary", () => {
		for (const constraint of allConstraints(goldenV11()))
			expect(CLOSED_KEYWORDS).toContain(String(constraint.keyword));
	});

	/**
	 * Traces: TC-225; FR-029-CON-2.
	 *
	 * The `compatibility/cases.json` entry `v1-to-v1-1-additive-revision`
	 * described the 1.0.0 -> 1.1.0 migration; both contracts are gone
	 * (fcd#179), and the entry is deleted from the corpus.
	 * FR-029-CON-2's trailing clause about that migration is deleted with it,
	 * and NFR-013 (an entire requirement about that one now-nonexistent
	 * revision) is deleted outright; TC-235, its sole trace, is deleted too.
	 * This test keeps only the vocabulary-change assertions that remain live.
	 */
	it("classifies vocabulary changes", () => {
		const byId = new Map(
			array(readJson("compatibility/cases.json"), "cases")
				.map((value) => object(value, "case"))
				.map((entry) => [String(entry.id), entry]),
		);
		expect(byId.get("constraint-keyword-added-to-vocabulary")?.expected).toBe(
			"additive",
		);
		expect(
			byId.get("constraint-keyword-removed-from-vocabulary")?.expected,
		).toBe("breaking");
		expect(byId.get("constraint-keyword-operands-retyped")?.expected).toBe(
			"breaking",
		);
	});

	/** Traces: TC-244; FR-029-AC-7. */
	it("fails a keyword applied outside its applicability", () => {
		expectReaderFailure("constraint-min-length-on-number");
	});

	/** Traces: TC-245; FR-029-AC-8. */
	it("fails a regex that does not compile under ecma-262", () => {
		expectReaderFailure("constraint-regex-does-not-compile");
	});
});

function typeNamed(document: JsonObject, name: string): JsonObject {
	const definition = array(document.types, "types")
		.map((value) => object(value, "type"))
		.find((value) => value.displayName === name);
	return object(definition, name);
}

describe("FR-028 relationships, operations, and clauses", () => {
	/** Traces: TC-210; FR-028-AC-1, FR-020-AC-7, US-006-EX-2. */
	it("carries a contained_by structural relationship as a two-end node and round-trips it", () => {
		const document = goldenV11();
		const artifact = typeNamed(document, "Artifact");
		const relationship = object(
			array(artifact.relationships, "relationships")[0],
			"relationship",
		);
		expect(relationship).toMatchObject({
			category: "structural",
			composite: false,
			direction: "source-to-target",
			sourceEnd: {
				multiplicity: { lower: 0, ordered: false, unique: false },
				role: "contained_by",
				type: "ix://agent-ix/assurance/Artifact",
			},
			targetEnd: {
				multiplicity: { lower: 0, upper: 1, ordered: false, unique: false },
				type: "ix://agent-ix/assurance/Project",
			},
		});
		expect(relationship.origin).toBeDefined();
		const bytes = normalize(document);
		expect(normalize(JSON.parse(bytes))).toBe(bytes);
		expect(bytes).toContain(
			'"identity":"ix://agent-ix/assurance/relationship/artifact-project"',
		);
	});

	/** Traces: TC-211; FR-028-AC-2. */
	it("fails an unknown relationship category at the relationship locus", () => {
		const { valid, entry } = negativeValidates("relationship-unknown-category");
		expect(valid).toBe(false);
		expect(entry.set?.path).toBe("types.3.relationships.0.category");
		const { document } = readerCase("relationship-unresolved-target");
		setAt(document, "types.3.relationships.0.category", "ownership");
		const hit = readSemanticIr(document).find(
			(diagnostic) =>
				diagnostic.code === "agent-ix.semantic-ir.UNKNOWN_EDGE_CATEGORY",
		);
		expect(hit?.path).toBe("types.3.relationships.0.category");
	});

	/** Traces: TC-212; FR-028-AC-3. */
	it("validates an operation with params, a bounded return, and present pre/post clauses", () => {
		const operation = object(
			array(typeNamed(goldenV11(), "Artifact").operations, "operations")[0],
			"operation",
		);
		expect(array(operation.params, "params").length).toBe(2);
		expect(operation.returns).toEqual({
			typeRef: "ix://agent-ix/assurance/Artifact",
			multiplicity: { lower: 1, upper: 1, ordered: false, unique: false },
			nullable: false,
		});
		expect(operation.pre).toEqual(["not-archived"]);
		expect(operation.post).toEqual(["archived"]);
	});

	/** Traces: TC-213; FR-028-AC-4. */
	it("fails an operation whose post names an absent clauseId", () => {
		expectReaderFailure("operation-dangling-post-clause");
	});

	/** Traces: TC-214; FR-028-AC-5, FR-028-CON-2, US-006-EX-3. */
	it("carries clause text and span opaquely and declares no parsed-content property", () => {
		const clauses = array(
			typeNamed(goldenV11(), "Artifact").clauses,
			"clauses",
		).map((value) => object(value, "clause"));
		const invariant = clauses.find(
			(clause) => clause.clauseId === "not-archived",
		);
		expect(invariant).toMatchObject({ language: "ocl" });
		expect(typeof object(invariant, "invariant").text).toBe("string");
		expect(object(invariant, "invariant").sourceSpan).toMatchObject({
			startLine: 30,
			endLine: 31,
		});
		const clause = object(
			object(schemaNamed("semantic-ir.schema.json").$defs, "$defs").clause,
			"clause",
		);
		expect(Object.keys(object(clause.properties, "properties")).sort()).toEqual(
			["clauseId", "identity", "language", "origin", "sourceSpan", "text"],
		);
		expect(negativeValidates("clause-parsed-content").valid).toBe(false);
		expectReaderFailure("clause-source-without-span");
		const generated = clauses.find(
			(clause) => clause.clauseId === "generated-invariant",
		);
		expect(
			object(generated, "generated clause").sourceSpan,
			"generated origin needs no span",
		).toBeUndefined();
		const filament = clone(goldenV11());
		const filamentText =
			"Pre: self.status <> Status::Archived ∧ count(self.tags) ≥ 1\n";
		setAt(filament, "types.3.clauses.0.language", "filament");
		setAt(filament, "types.3.clauses.0.text", filamentText);
		expect(validates("semantic-ir.schema.json", filament)).toBe(true);
		expect(
			readSemanticIr(filament).filter(
				(diagnostic) =>
					diagnostic.code === "agent-ix.semantic-ir.UNKNOWN_CLAUSE_LANGUAGE",
			),
		).toEqual([]);
		// FCD carries a Filament clause; Filament intake checks it. The text survives a
		// serialize/parse round trip byte-identical and gains no parsed content.
		const roundTripped = object(
			array(
				typeNamed(JSON.parse(JSON.stringify(filament)), "Artifact").clauses,
				"round-tripped clauses",
			)[0],
			"round-tripped Filament clause",
		);
		expect(roundTripped.language).toBe("filament");
		expect(Buffer.from(String(roundTripped.text), "utf8")).toEqual(
			Buffer.from(filamentText, "utf8"),
		);
		expect(
			Object.keys(roundTripped).filter(
				(key) =>
					![
						"clauseId",
						"identity",
						"language",
						"origin",
						"sourceSpan",
						"text",
					].includes(key),
			),
		).toEqual([]);
	});

	/** Traces: TC-215; FR-028-AC-6. */
	it("accepts a namespaced clause language and rejects a bare unknown one", () => {
		const clauses = array(
			typeNamed(goldenV11(), "Artifact").clauses,
			"clauses",
		).map((value) => object(value, "clause"));
		expect(clauses.map((clause) => clause.language)).toContain("acme:tla");
		expect(negativeValidates("clause-bare-unknown-language").valid).toBe(false);
		for (const language of ["quire", "fsl", "Filament", "QUIRE", "", "tla"]) {
			const document = clone(goldenV11());
			setAt(document, "types.3.clauses.0.language", language);
			expect(validates("semantic-ir.schema.json", document)).toBe(false);
			const hit = readSemanticIr(document).find(
				(diagnostic) =>
					diagnostic.code === "agent-ix.semantic-ir.UNKNOWN_CLAUSE_LANGUAGE",
			);
			expect(hit?.path).toBe("types.3.clauses.0.language");
		}
	});

	/** Traces: TC-216; FR-028-AC-7. */
	it("fails relationships or operations on a non-record type definition", () => {
		expect(negativeValidates("relationship-on-scalar").valid).toBe(false);
		expect(negativeValidates("operations-on-sequence").valid).toBe(false);
		const document = clone(goldenV11());
		setAt(document, "types.1.relationships", []);
		const hit = readSemanticIr(document).find(
			(diagnostic) =>
				diagnostic.code === "agent-ix.semantic-ir.NODES_ON_NON_RECORD",
		);
		expect(hit?.path).toBe("types.1");
		const seconds = typeNamed(goldenV11(), "Seconds");
		expect(
			array(seconds.clauses, "scalar clauses").length,
			"clauses on any kind",
		).toBe(1);
	});

	/**
	 * Traces: TC-217; FR-028-CON-1.
	 *
	 * `relationships[]`/`operations[]`/`clauses[]` stay optional on a type
	 * definition in the 2.0.0 schema (they are absent from `Text`, `Seconds`,
	 * `ArtifactId`, and `Artifacts` in the golden fixture itself), so reading
	 * an absent array as empty is still live, current behaviour, not a
	 * fcd#179 acceptance shim for the deleted 1.0.0 contract.
	 */
	it("reads absent node arrays as empty", () => {
		const document = goldenV11();
		for (const name of ["Text", "ArtifactId", "Artifacts"]) {
			const definition = typeNamed(document, name);
			expect(definition.relationships, name).toBeUndefined();
			expect(definition.operations, name).toBeUndefined();
			expect(definition.clauses, name).toBeUndefined();
		}
		expect(readSemanticIr(document)).toEqual([]);
	});

	/** Traces: TC-239; FR-028-AC-9. */
	it("fails a relationship target that resolves to nothing in the document or lock", () => {
		expectReaderFailure("relationship-unresolved-target");
		expect(negativeValidates("relationship-display-name-target").valid).toBe(
			false,
		);
		const { document } = readerCase("relationship-unresolved-target");
		expect(
			readSemanticIr(document, ["ix://agent-ix/assurance/type/Missing"]),
			"lock export resolves the target",
		).toEqual([]);
	});

	/** Traces: TC-240; FR-028-AC-10. */
	it("fails composite cycles and composite self-references but accepts a plain self-reference", () => {
		expectReaderFailure("relationship-composite-self-reference");
		expectReaderFailure("relationship-composite-cycle");
		const parent = object(
			array(
				typeNamed(goldenV11(), "Artifact").relationships,
				"relationships",
			)[1],
			"parent",
		);
		expect(object(parent.targetEnd, "targetEnd").type).toBe(
			"ix://agent-ix/assurance/Artifact",
		);
		expect(parent.composite).toBe(false);
	});

	/** Traces: TC-241; FR-028-AC-11. */
	it("fails two clauses sharing a clauseId in one type definition", () => {
		expectReaderFailure("clause-duplicate-clause-id");
		expectReaderFailure("operation-duplicate-param");
		expectReaderFailure("relationship-duplicate-identity");
	});

	/** Traces: TC-242; FR-028-AC-12. */
	it("matches the IR category enumeration to the installed FR-040 EdgeCategory registry", () => {
		const relationship = object(
			object(schemaNamed("semantic-ir.schema.json").$defs, "$defs")
				.relationship,
			"relationship",
		);
		const categories = array(
			object(object(relationship.properties, "properties").category, "category")
				.enum,
			"category enum",
		).map(String);
		const manifest = resolve(
			homedir(),
			".ix/filament/modules/spec-artifacts-iso/manifest.yaml",
		);
		if (!existsSync(manifest)) {
			throw new Error(
				`FR-040 registry is not installed at ${manifest}; install spec-artifacts-iso`,
			);
		}
		const text = readFileSync(manifest, "utf8");
		const registry = new Set(
			[...text.matchAll(/\bcategory:\s*([a-z]+)/g)].map((match) => match[1]),
		);
		expect([...registry].sort()).toEqual([...categories].sort());
	});

	/** Traces: TC-243; FR-028-AC-13. */
	it("classifies an added relationship as conditional, other node-family additions as additive and removals or retargeting as breaking", () => {
		const byId = new Map(
			array(readJson("compatibility/cases.json"), "cases")
				.map((value) => object(value, "case"))
				.map((entry) => [String(entry.id), String(entry.expected)]),
		);
		expect(byId.get("relationship-added")).toBe("conditional");
		for (const additive of ["operation-added", "clause-added"])
			expect(byId.get(additive), additive).toBe("additive");
		for (const breaking of [
			"relationship-removed",
			"relationship-retargeted",
			"relationship-composite-flipped",
			"operation-returns-changed",
			"clause-language-changed",
			"clause-removed",
		])
			expect(byId.get(breaking), breaking).toBe("breaking");
	});
});

describe("FR-006 ConfigVersion worked example (Task-039)", () => {
	function configVersion(): JsonObject {
		// fcd#179 deleted `config-version-v1-1.json` (it declared the deleted
		// contract 1.1.0), so this worked example reads its structurally
		// identical 2.0.0 sibling instead.
		const document = object(
			readJson("positive/config-version-v2.json"),
			"ConfigVersion",
		);
		expect(
			validates("semantic-ir.schema.json", document),
			JSON.stringify(ajv.errors),
		).toBe(true);
		expect(readSemanticIr(document)).toEqual([]);
		expect(object(document.source, "source").dialect).toBe("spec-bundle");
		return document;
	}

	/** Traces: TC-209; FR-027-AC-7. */
	it("expresses the FR-006 fields with multiplicity and zero declared loss", () => {
		const entity = typeNamed(configVersion(), "ConfigVersion");
		const fields = array(entity.fields, "fields").map((value) =>
			object(value, "field"),
		);
		expect(fields.map((field) => field.name)).toEqual([
			"id",
			"versionNumber",
			"data",
			"hash",
			"createdAt",
			"createdBy",
		]);
		for (const field of fields)
			expect(field.multiplicity).toEqual({
				lower: 1,
				upper: 1,
				ordered: false,
				unique: false,
			});
		const loss = object(
			readJson("positive/config-version-v2-loss.json"),
			"loss table",
		);
		expect(loss.fixture).toBe("positive/config-version-v2.json");
		expect(loss.declaredLoss).toEqual([]);
		const rows = array(loss.rows, "rows").map((value) => object(value, "row"));
		expect(rows.length).toBeGreaterThanOrEqual(8);
		for (const row of rows) expect(row.loss, String(row.row)).toBe("none");
	});

	/** Traces: TC-218; FR-028-AC-8. */
	it("expresses the overlay and parent relationships and the immutability invariant", () => {
		const entity = typeNamed(configVersion(), "ConfigVersion");
		const relationships = array(entity.relationships, "relationships").map(
			(value) => object(value, "relationship"),
		);
		expect(
			relationships.map((relationship) => [
				relationship.category,
				object(relationship.targetEnd, "targetEnd").type,
			]),
		).toEqual([
			["structural", "ix://agent-ix/config-service/ConfigOverlay"],
			["traceability", "ix://agent-ix/config-service/ConfigVersion"],
		]);
		expect(
			object(relationships[1]?.targetEnd, "targetEnd").multiplicity,
		).toEqual({ lower: 0, upper: 1, ordered: false, unique: false });
		const clauses = array(entity.clauses, "clauses").map((value) =>
			object(value, "clause"),
		);
		expect(clauses).toHaveLength(1);
		expect(clauses[0]).toMatchObject({
			language: "ocl",
			clauseId: "immutable",
		});
		expect(String(clauses[0]?.text)).toContain("@pre");
	});

	/** Traces: TC-226; FR-029-AC-6. */
	it("expresses versionNumber min: 1 as a typed constraint", () => {
		const versionNumber = typeNamed(configVersion(), "VersionNumber");
		expect(versionNumber.kind).toBe("alias");
		const constraint = object(
			array(versionNumber.constraints, "constraints")[0],
			"constraint",
		);
		expect(constraint).toMatchObject({
			keyword: "min",
			operands: { value: "1" },
		});
	});
});

type Verdict = {
	id: string;
	schemaValid?: boolean;
	diagnostics?: string[];
	normalized?: string;
	code?: string;
	hit?: boolean;
	path?: string | null;
};

/** Mirrors `tests/semantic_ir_reader.py --verdicts` from the TypeScript side. */
function typescriptVerdicts(): Verdict[] {
	const results: Verdict[] = [];
	const positives = readdirSync(resolve(fixtureRoot, "positive"))
		.filter((name) => name.startsWith("semantic-ir") && name.endsWith(".json"))
		.sort();
	for (const name of positives) {
		const document = readJson(`positive/${name}`);
		results.push({
			id: `positive/${name}`,
			schemaValid: validates("semantic-ir.schema.json", document),
			diagnostics: readSemanticIr(document)
				.map((d) => d.code)
				.sort(),
			normalized: normalize(document),
		});
	}
	for (const raw of array(readJson("negative/cases.json"), "cases")) {
		const entry = object(raw, "case") as unknown as NegativeCase;
		if (entry.schema !== "semantic-ir.schema.json") continue;
		results.push({
			id: `negative/${entry.id}`,
			schemaValid: negativeValidates(entry.id).valid,
		});
	}
	for (const raw of array(
		readJson("negative/reader-cases.json"),
		"reader cases",
	)) {
		const entry = object(raw, "reader case") as unknown as ReaderCase;
		const { document } = readerCase(entry.id);
		const hits = readSemanticIr(document).filter((d) => d.code === entry.code);
		results.push({
			id: `reader/${entry.id}`,
			code: entry.code,
			hit: hits.length > 0,
			path: hits[0]?.path ?? null,
		});
	}
	return results;
}

function seededDocument(seed: number): JsonObject {
	const random = seededRandom(seed);
	const pick = <T>(items: T[]): T =>
		items[Math.floor(random() * items.length)] as T;
	const document = clone(goldenV11());
	const artifact = typeNamed(document, "Artifact");
	for (const field of array(artifact.fields, "fields").map((value) =>
		object(value, "field"),
	)) {
		const lower = pick([0, 1]);
		const upper = pick([undefined, lower, lower + 1, lower + 5]);
		const multiplicity: JsonObject = { lower };
		if (upper !== undefined) multiplicity.upper = upper;
		// fcd#199/#200's multiplicity ruling: every multiplicity carries
		// `ordered` and `unique`, on every field regardless of its bound — but
		// R2 refuses either as `true` where the upper bound is at most one, so
		// this generator only randomizes them where the field is actually a
		// collection (an absent or >1 upper bound); a single-valued field
		// always gets the mandatory `false`/`false` pair.
		const isCollection = upper === undefined || upper > 1;
		multiplicity.ordered = isCollection && random() < 0.5;
		multiplicity.unique = isCollection && random() < 0.5;
		field.multiplicity = multiplicity;
		field.presence = lower >= 1 ? "required" : "optional";
		field.nullable = random() < 0.3;
		if (field.name === "duration") field.unit = pick(["s", "ms", "min", "kg"]);
	}
	const relationship = object(
		array(artifact.relationships, "relationships")[0],
		"relationship",
	);
	relationship.category = pick([
		"structural",
		"dependency",
		"traceability",
		"governance",
	]);
	const targetEnd = object(relationship.targetEnd, "targetEnd");
	targetEnd.multiplicity = pick([
		{ lower: 0, upper: 1, ordered: false, unique: false },
		{ lower: 1, upper: 1, ordered: false, unique: false },
		{ lower: 0, ordered: false, unique: false },
	]);
	const clause = object(array(artifact.clauses, "clauses")[0], "clause");
	clause.language = pick(["filament", "ocl", "sysml", "fretish", "acme:tla"]);
	clause.text = `context Artifact inv seed${seed}: self.summary <> '${seed}'`;
	const operation = object(
		array(artifact.operations, "operations")[0],
		"operation",
	);
	object(operation.returns, "returns").nullable = random() < 0.5;
	const seconds = typeNamed(document, "Seconds");
	const bound = object(
		array(seconds.constraints, "constraints")[0],
		"constraint",
	);
	object(bound.operands, "operands").value = Math.floor(random() * 1000);
	return document;
}

describe("FR-020 closing gate: two readers, round trip, fixture inventory (Task-040)", () => {
	/** Traces: TC-232; FR-020-AC-8. */
	it("agrees with the independent Python reader on every fixture and recorded case", () => {
		const python = execFileSync(
			"poetry",
			["run", "python", "tests/semantic_ir_reader.py", "--verdicts"],
			{ cwd: root, encoding: "utf8" },
		);
		const theirs = new Map(
			(JSON.parse(python) as Verdict[]).map((v) => [v.id, v]),
		);
		const ours = typescriptVerdicts();
		// fcd#179 deleted `semantic-ir.json` and two cases that mutated it
		// (`ir-unknown-version`, `ir-v1-0-frontend-dialect`); their refusal
		// coverage moved to inline-document assertions elsewhere in this
		// file, outside this corpus sweep, so the floor drops by three.
		expect(ours.length).toBeGreaterThanOrEqual(37);
		expect(new Set(theirs.keys())).toEqual(new Set(ours.map((v) => v.id)));
		for (const verdict of ours) {
			const other = theirs.get(verdict.id);
			expect(other, verdict.id).toBeDefined();
			if (verdict.schemaValid !== undefined)
				expect(other?.schemaValid, `${verdict.id} schema`).toBe(
					verdict.schemaValid,
				);
			if (verdict.diagnostics)
				expect(other?.diagnostics, `${verdict.id} diagnostics`).toEqual(
					verdict.diagnostics,
				);
			if (verdict.normalized)
				expect(other?.normalized, `${verdict.id} normalized bytes`).toBe(
					verdict.normalized,
				);
			if (verdict.hit !== undefined) {
				expect(other?.hit, `${verdict.id} hit`).toBe(verdict.hit);
				expect(other?.path, `${verdict.id} locus`).toBe(verdict.path);
			}
		}
	});

	/** Traces: TC-233; FR-020-AC-7. */
	it("round-trips generated 1.1.0 documents with all five node kinds byte-identically", () => {
		for (let seed = 1; seed <= 48; seed += 1) {
			const document = seededDocument(seed);
			expect(
				validates("semantic-ir.schema.json", document),
				`seed ${seed}: ${JSON.stringify(ajv.errors)}`,
			).toBe(true);
			expect(readSemanticIr(document), `seed ${seed}`).toEqual([]);
			const bytes = normalize(document);
			expect(normalize(JSON.parse(bytes)), `seed ${seed}`).toBe(bytes);
			expect(JSON.parse(bytes)).toEqual(
				JSON.parse(normalize(JSON.parse(bytes))),
			);
		}
	});

	/** Traces: TC-1812; FR-032-AC-3. */
	it("TC-1812: this reader's NATIVE_SCALARS agrees with kernel-scalars.json (R3, FR-032-AC-3)", () => {
		// R3 of the FCD #199/#200 review: this reader's `NATIVE_SCALARS` is one
		// of six independent copies of the FR-032 kernel scalar library (the
		// others are the Rust reader, the Node IR reader, the Python reader,
		// the JSON-Schema backend, and the rust-serde backend); each is
		// checked against the canonical `packages/semantic-core/kernel-scalars.json`
		// rather than against each other, and none is refactored into a shared
		// module.
		const canonical = JSON.parse(
			readFileSync(
				resolve(root, "packages/semantic-core/kernel-scalars.json"),
				"utf8",
			),
		) as { scalars: Record<string, { irScalar: string }> };
		const source = readFileSync(
			resolve(root, "test/semantic-ir-v1-1-reader.ts"),
			"utf8",
		);
		const match = source.match(
			/const NATIVE_SCALARS: Record<string, string> = \{([\s\S]*?)\};/,
		);
		expect(match).not.toBeNull();
		const pairs = Object.fromEntries(
			Array.from(
				(match as RegExpMatchArray)[1].matchAll(/(\w+):\s*"([^"]+)"/g),
			).map((entry) => [entry[1], entry[2]]),
		);
		const names = Object.keys(canonical.scalars);
		// `Rational` is FR-146's native, not a kernel scalar.
		expect(canonical.scalars.Rational).toBeUndefined();
		expect(Object.keys(pairs).sort()).toEqual([...names, "Rational"].sort());
		expect(pairs.Rational).toBe("string");
		for (const name of names) {
			expect(pairs[name]).toBe(canonical.scalars[name].irScalar);
		}
	});

	/** Traces: TC-1842; FR-146-AC-1. */
	it("TC-1842: the TypeScript and Python readers resolve bare Rational as the string row (FR-146-AC-1)", () => {
		const org = {
			generated: {
				generatorIdentity: "ix://a/g",
				generatorVersion: "1",
				inputIdentities: ["ix://a/s"],
			},
		};
		const mult = { lower: 1, upper: 1, ordered: false, unique: false };
		const ref = "ix://filament/native/Rational";
		const member = (identity: string, name: string, extra = {}) => ({
			identity,
			name,
			typeRef: ref,
			multiplicity: mult,
			presence: "required",
			nullable: false,
			defaultKind: "none",
			origin: org,
			...extra,
		});
		const constraint = (keyword: string, operands: object) => ({
			identity: "ix://a/T/c",
			keyword,
			operands,
			appliesTo: ref,
			diagnosticCode: "ix://a/C",
			origin: org,
		});
		const documentOf = (fieldExtra = {}, constraints: object[] = []) => ({
			contractVersion: "2.0.0",
			types: [
				{
					identity: "ix://a/T",
					kind: "record",
					constraints,
					fields: [member("ix://a/T/f", "f", fieldExtra)],
					operations: [
						{
							identity: "ix://a/T/op",
							name: "op",
							params: [member("ix://a/T/op/by", "by")],
							returns: { typeRef: ref, multiplicity: mult, nullable: false },
							pre: [],
							post: [],
							origin: org,
						},
					],
				},
			],
		});
		const cases = [
			["field, parameter and result", documentOf(), []],
			[
				"min bound",
				documentOf({}, [constraint("min", { value: "1/2" })]),
				["agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE"],
			],
			[
				"minLength bound",
				documentOf({}, [constraint("minLength", { value: 1 })]),
				[],
			],
			[
				"decimal policy",
				documentOf({ decimal: { precision: 4, scale: 2 } }),
				["agent-ix.semantic-ir.DECIMAL_POLICY_CONFLICT"],
			],
		] as const;
		const scratch = mkdtempSync(resolve(tmpdir(), "fcd-rational-reader-"));
		const path = resolve(scratch, "document.json");
		try {
			for (const [label, document, expected] of cases) {
				const typescript = readSemanticIr(document as never);
				expect(
					typescript.map((diagnostic) => diagnostic.code),
					label,
				).toEqual(expected);
				writeFileSync(path, JSON.stringify(document));
				const python = JSON.parse(
					execFileSync(
						resolve(root, ".venv/bin/python"),
						["tests/semantic_ir_reader.py", "--read", path],
						{ cwd: root, encoding: "utf8" },
					),
				) as { diagnostics: { code: string }[] };
				expect(
					python.diagnostics.map((diagnostic) => diagnostic.code),
					`Python: ${label}`,
				).toEqual(expected);
			}
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	});

	/** Traces: TC-1815; FR-093-AC-6, FR-093-CON-4. */
	it("TC-1815: an inline field constraint is checked for applicability (finding 2)", () => {
		// Finding 2 of the FCD #199/#200 review: this reader's field loop
		// runs each of a field's inline `constraints` through the same
		// `checkConstraint` a type-level constraint goes through, with the
		// field itself as the resolved subject (gap 1's field-as-subject
		// shape). A `min` constraint inline on a `String` field is the same
		// (kind, keyword) pair FR-093-AC-6 already covers for a type-scoped
		// subject; deleting the loop at this reader's
		// `field.constraints` branch must fail this test.
		const document = {
			contractVersion: "2.0.0",
			types: [
				{
					identity: "ix://acme/pkg/T",
					kind: "record",
					fields: [
						{
							identity: "ix://acme/pkg/T/f",
							name: "f",
							typeRef: "ix://filament/native/String",
							presence: "required",
							nullable: false,
							multiplicity: {
								lower: 1,
								upper: 1,
								ordered: false,
								unique: false,
							},
							constraints: [
								{
									identity: "ix://acme/pkg/constraint/T-f-min",
									keyword: "min",
									appliesTo: "ix://acme/pkg/T/f",
									operands: { value: 0 },
									diagnosticCode: "agent-ix.acme.T_F_MIN",
								},
							],
						},
					],
				},
			],
		};
		const diagnostics = readSemanticIr(document);
		expect(
			diagnostics.some(
				(d) => d.code === "agent-ix.semantic-ir.CONSTRAINT_NOT_APPLICABLE",
			),
			JSON.stringify(diagnostics),
		).toBe(true);
	});

	/** Traces: TC-2091; FR-050-AC-24. */
	it("TC-2091: a decimal bound is a canonical decimal string within the policy", () => {
		const documentOf = (operand: unknown) => ({
			contractVersion: "2.0.0",
			types: [
				{
					identity: "ix://acme/pkg/T",
					kind: "record",
					fields: [
						{
							identity: "ix://acme/pkg/T/f",
							name: "f",
							typeRef: "ix://filament/native/Decimal",
							decimal: { precision: 10, scale: 2 },
							presence: "required",
							nullable: false,
							multiplicity: {
								lower: 1,
								upper: 1,
								ordered: false,
								unique: false,
							},
							constraints: [
								{
									identity: "ix://acme/pkg/constraint/T-f-min",
									keyword: "min",
									appliesTo: "ix://acme/pkg/T/f",
									operands: { value: operand },
									diagnosticCode: "agent-ix.acme.T_F_MIN",
								},
							],
						},
					],
				},
			],
		});
		const refused = "agent-ix.semantic-ir.INVALID_OPERAND";
		const table: [string, unknown, string[]][] = [
			["a canonical decimal string", "1.5", []],
			["a whole decimal string", "0", []],
			["the JSON number 1.5", 1.5, [refused]],
			["a trailing zero", "1.50", [refused]],
			["more fraction digits than the scale", "1.255", [refused]],
			["more integer digits than the policy", "123456789", [refused]],
			["exactly the precision", "12345678.12", []],
			["one integer digit over", "123456789.1", [refused]],
			["a negative value", "-1.5", []],
			["a negative zero", "-0", [refused]],
			["a fraction below one", "0.05", []],
			["a leading zero", "00.5", [refused]],
			["a bare fraction point", "1.", [refused]],
		];
		for (const [label, operand, expected] of table) {
			expect(
				readSemanticIr(documentOf(operand)).map((d) => d.code),
				label,
			).toEqual(expected);
		}
	});

	/** Traces: TC-2145; FR-144-AC-30. */
	it("TC-2145: each enumerated value is spelled for the subject's scalar and policy", () => {
		const documentOf = (typeRef: string, values: unknown[]) => ({
			contractVersion: "2.0.0",
			types: [
				{
					identity: "ix://acme/pkg/T",
					kind: "record",
					fields: [
						{
							identity: "ix://acme/pkg/T/f",
							name: "f",
							typeRef,
							...(typeRef.endsWith("/Decimal")
								? { decimal: { precision: 10, scale: 2 } }
								: {}),
							presence: "required",
							nullable: false,
							multiplicity: {
								lower: 1,
								upper: 1,
								ordered: false,
								unique: false,
							},
							constraints: [
								{
									identity: "ix://acme/pkg/constraint/T-f-values",
									keyword: "enumValues",
									appliesTo: "ix://acme/pkg/T/f",
									operands: { values },
									diagnosticCode: "agent-ix.acme.T_F_VALUES",
								},
							],
						},
					],
				},
			],
		});
		const refused = "agent-ix.semantic-ir.INVALID_OPERAND";
		const outside = "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128";
		const decimal = "ix://filament/native/Decimal";
		const integer = "ix://filament/native/Integer";
		const float32 = "ix://filament/native/Float32";
		const float64 = "ix://filament/native/Float64";
		const table: [string, string, unknown[], [string, string][]][] = [
			["decimals within the policy", decimal, ["1.5", "-2"], []],
			[
				"a decimal with too many fraction digits",
				decimal,
				["1.5", "1.255"],
				[[refused, "types.0.fields.0.constraints.0.operands.values.1"]],
			],
			[
				"a decimal with too many integer digits",
				decimal,
				["123456789"],
				[[refused, "types.0.fields.0.constraints.0.operands.values.0"]],
			],
			[
				"a decimal that is a JSON number",
				decimal,
				[1.5],
				[[refused, "types.0.fields.0.constraints.0.operands.values.0"]],
			],
			["canonical integers", integer, ["0", "-7"], []],
			[
				"a non-canonical integer",
				integer,
				["1", "01"],
				[[refused, "types.0.fields.0.constraints.0.operands.values.1"]],
			],
			[
				"an integer that is a JSON number",
				integer,
				[3],
				[[refused, "types.0.fields.0.constraints.0.operands.values.0"]],
			],
			[
				"an integer past i128",
				integer,
				["170141183460469231731687303715884105728"],
				[[outside, "types.0.fields.0.constraints.0.operands.values.0"]],
			],
			["exact float32 values", float32, [0.5, 2], []],
			[
				"a float32 that is not a binary32 value",
				float32,
				[0.5, 0.1],
				[[refused, "types.0.fields.0.constraints.0.operands.values.1"]],
			],
			[
				"a float64 that is a string",
				float64,
				["1"],
				[[refused, "types.0.fields.0.constraints.0.operands.values.0"]],
			],
			["finite float64 values", float64, [0.1, 1e300], []],
		];
		for (const [label, typeRef, values, expected] of table) {
			expect(
				readSemanticIr(documentOf(typeRef, values)).map((d) => [
					d.code,
					d.path,
				]),
				label,
			).toEqual(expected);
		}
	});

	/** Traces: TC-2061; FR-050-AC-20, FR-050-AC-21. */
	it("TC-2061: a constraint naming a field or parameter belongs in that member's own list", () => {
		const org = {
			generated: {
				generatorIdentity: "ix://a/gen",
				generatorVersion: "1.0.0",
				inputIdentities: [],
			},
		};
		const mult = { lower: 1, upper: 1, ordered: false, unique: false };
		const string = "ix://filament/native/String";
		const unit = "ix://filament/unit/ms";
		const constraint = (appliesTo: string) => ({
			identity: `ix://a/c/${appliesTo.replace(/[:/]/g, "-")}`,
			keyword: appliesTo === unit ? "min" : "maxLength",
			operands: { value: appliesTo === unit ? "1" : 5 },
			appliesTo,
			diagnosticCode: "ix://a/C",
			origin: org,
		});
		const member = (identity: string, name: string, applies: string[]) => ({
			identity,
			name,
			typeRef: string,
			presence: "required",
			nullable: false,
			multiplicity: mult,
			defaultKind: "none",
			origin: org,
			constraints: applies.map(constraint),
		});
		const F = "ix://a/T/f";
		const G = "ix://a/T/g";
		const P = "ix://a/T/op/p";
		const U = "ix://a/U";
		const A = "ix://a/A";
		const documentOf = (
			type: string[],
			f: string[],
			g: string[],
			p: string[],
		) => ({
			contractVersion: "2.0.0",
			types: [
				{
					identity: "ix://a/T",
					kind: "record",
					constraints: type.map(constraint),
					fields: [member(F, "f", f), member(G, "g", g)],
					operations: [
						{
							identity: "ix://a/T/op",
							name: "op",
							params: [member(P, "p", p)],
							returns: { typeRef: string, multiplicity: mult, nullable: false },
							pre: [],
							post: [],
							origin: org,
						},
					],
				},
				{
					identity: U,
					kind: "scalar",
					scalar: "string",
					origin: org,
					constraints: [],
				},
				{
					identity: A,
					kind: "alias",
					target: U,
					origin: org,
					constraints: [],
				},
			],
		});
		const withKeyword = (
			document: ReturnType<typeof documentOf>,
			keyword: string,
		) => {
			(
				document.types[0] as { constraints: { keyword: string }[] }
			).constraints[0].keyword = keyword;
			return document;
		};
		const refused = "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF";
		const cases: [string, ReturnType<typeof documentOf>, [string, string][]][] =
			[
				["a field's own list naming it", documentOf([], [F], [], []), []],
				[
					"the type list naming its field",
					documentOf([F], [], [], []),
					[[refused, "types.0.constraints.0.appliesTo"]],
				],
				[
					"a sibling field's list",
					documentOf([], [G], [], []),
					[[refused, "types.0.fields.0.constraints.0.appliesTo"]],
				],
				["a parameter's own list naming it", documentOf([], [], [], [P]), []],
				[
					"the type list naming a parameter",
					documentOf([P], [], [], []),
					[[refused, "types.0.constraints.0.appliesTo"]],
				],
				[
					"a field's list naming a parameter",
					documentOf([], [P], [], []),
					[[refused, "types.0.fields.0.constraints.0.appliesTo"]],
				],
				["the type list naming another type", documentOf([U], [], [], []), []],
				["a field's list naming a type", documentOf([], [U], [], []), []],
				["the type list naming an alias", documentOf([A], [], [], []), []],
				["the type list naming a unit", documentOf([unit], [], [], []), []],
				[
					"an unknown keyword is refused before the owner is",
					withKeyword(documentOf([F], [], [], []), "bogus"),
					[
						[
							"agent-ix.semantic-ir.UNKNOWN_CONSTRAINT_KEYWORD",
							"types.0.constraints.0.keyword",
						],
					],
				],
			];
		const scratch = mkdtempSync(resolve(tmpdir(), "fcd-constraint-owner-"));
		const path = resolve(scratch, "document.json");
		try {
			for (const [label, document, expected] of cases) {
				const typescript = readSemanticIr(document as never);
				expect(
					typescript.map((d) => [d.code, d.path]),
					`TypeScript: ${label}`,
				).toEqual(expected);
				// The Python reader resolves no unit reference at all, with or without
				// the owner rule, so a constraint naming a unit is not asked of it.
				if (label.endsWith("naming a unit")) continue;
				writeFileSync(path, JSON.stringify(document));
				const python = JSON.parse(
					execFileSync(
						resolve(root, ".venv/bin/python"),
						["tests/semantic_ir_reader.py", "--read", path],
						{ cwd: root, encoding: "utf8" },
					),
				) as { diagnostics: { code: string; path: string }[] };
				expect(
					python.diagnostics.map((d) => [d.code, d.path]),
					`Python: ${label}`,
				).toEqual(expected);
			}
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	});

	/**
	 * fcd#179 deleted NFR-013 (TC-247's sole owner); kept as a regression
	 * guard, not a traced criterion (see the note above TC-234's test).
	 */
	it("has at least one golden and one negative fixture per new node kind", () => {
		const golden = JSON.stringify([readJson("positive/semantic-ir-v1-1.json")]);
		const negatives = JSON.stringify([
			readJson("negative/cases.json"),
			readJson("negative/reader-cases.json"),
		]);
		// Plain substrings, not regex literals: Quire's coverage scanner counts
		// braces inside regex literals and would report this file unbalanced.
		const nodeKinds: [string, string, string][] = [
			["multiplicity", '"multiplicity"', "multiplicity"],
			["unit", '"unit":"s"', "unit"],
			["relationship", '"relationships":[{', "relationship"],
			["operation", '"operations":[{', "operation"],
			["clause", '"clauses":[{', "clause"],
			["constraint", '"keyword":"min"', "constraint"],
			["dialect", '"dialect":"typespec"', "dialect"],
		];
		for (const [kind, goldenNeedle, negativeNeedle] of nodeKinds) {
			expect(golden.includes(goldenNeedle), `${kind} golden`).toBe(true);
			expect(
				negatives.toLowerCase().includes(negativeNeedle),
				`${kind} negative`,
			).toBe(true);
		}
	});
});
