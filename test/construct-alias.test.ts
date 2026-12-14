/**
 * A type of the alias construct shape renders as the core alias kind in every
 * backend: a named type that is transparent over its target (FR-142).
 */
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { generateFiles } from "./native-compiler-cli";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const document = () =>
	JSON.parse(
		readFileSync(
			resolve(root, "fixtures/semantic/v1/reader-contract/k2-boundary.json"),
			"utf8",
		),
	);
describe("construct-shaped aliases in native targets", () => {
	/** Trace: FR-142-AC-15 */
	it("renders an alias construct as an alias in the TypeScript backend", () => {
		const types = generateFiles("typescript", document()).get("types.ts");
		expect(types).toMatch(/export type Instant = /);
		expect(types).toMatch(/export type InstantAlias = /);
	});

	/** Trace: FR-142-AC-15, FR-100-AC-49 */
	it("renders an alias construct over an alias of a native scalar inline in the JSON Schema backend", () => {
		const alias = JSON.parse(
			generateFiles("json-schema", document()).get("InstantAlias.json") ?? "{}",
		);
		expect(alias.allOf).toBeUndefined();
		expect(alias.type).toBe("string");
		expect(alias.format).toBe("date-time");
	});

	/** Trace: FR-100-AC-15 */
	it("renders an alias of a document scalar inline, carrying the constraints of the chain", () => {
		const ir = JSON.parse(
			readFileSync(
				resolve(
					root,
					"fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json",
				),
				"utf8",
			),
		);
		const byName = (name: string) =>
			ir.types.find((one: { displayName: string }) => one.displayName === name);
		// OrderNote (maxLength) becomes an alias of OrderLineKind (enumValues).
		byName("OrderNote").target = byName("OrderLineKind").identity;
		const files = generateFiles("json-schema", ir);
		const schema = (name: string) =>
			JSON.parse(files.get(name + ".json") ?? "{}");
		const kind = schema("OrderLineKind");
		expect(kind.type).toBe("string");
		expect(kind.enum).toEqual(["physical", "digital"]);
		expect(kind.allOf).toBeUndefined();
		const note = schema("OrderNote");
		expect(note.type).toBe("string");
		expect(note.enum).toEqual(["physical", "digital"]);
		expect(note.maxLength).toBeDefined();
		expect(note.allOf).toBeUndefined();
	});
});
