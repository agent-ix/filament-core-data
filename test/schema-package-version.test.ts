import { createHash } from "node:crypto";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import Ajv2020 from "ajv/dist/2020.js";
import { describe, expect, it } from "vitest";

/** FR-192: the version and the `$id` of the published schema package. */
const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const read = (path: string) => readFileSync(resolve(root, path), "utf8");

const RANK = { patch: 0, additive: 1, breaking: 2 } as const;
type Change = keyof typeof RANK;

/** The version after `previous` that a highest change class requires. */
function next(previous: string, highest: Change): string {
	const [major = 0, minor = 0, patch = 0] = previous.split(".").map(Number);
	if (highest === "patch") return `${major}.${minor}.${patch + 1}`;
	if (highest === "breaking" && major > 0) return `${major + 1}.0.0`;
	return `${major}.${minor + 1}.0`;
}

describe("@agent-ix/semantic-schema", () => {
	/// Trace: FR-192-AC-1, TC-2655
	it("takes its version from the previous one and the highest change class", () => {
		const [, ...sections] = read("schema/CHANGELOG.md").split(/^## /m);
		const [current, previous] = sections.map((text) => text.split("\n"));
		const { version } = JSON.parse(read("schema/package.json"));
		expect(current?.[0]).toBe(version);

		const changes = (current ?? []).filter((line) => line.startsWith("- "));
		expect(changes.length).toBeGreaterThan(0);
		const classes = changes.map((line) => {
			const name = /^- (breaking|additive|patch): \S/.exec(line)?.[1];
			expect(name, line).toBeDefined();
			return name as Change;
		});
		const highest = classes.reduce((a, b) => (RANK[b] > RANK[a] ? b : a));
		expect(version).toBe(next(previous?.[0] ?? "", highest));
	});

	/// Trace: FR-192-AC-2, TC-2656
	it("uses each bundle's contract address and preserves the published v1 bytes", () => {
		for (const segment of ["v1", "v2"]) {
			const dir = `schema/semantic/${segment}`;
			const documents = readdirSync(resolve(root, dir)).filter((name) =>
				name.endsWith(".schema.json"),
			);
			expect(documents.length).toBeGreaterThan(0);
			for (const name of documents) {
				expect(JSON.parse(read(`${dir}/${name}`)).$id).toBe(
					`https://schemas.agent-ix.org/filament-core-data/${segment}/${name}`,
				);
			}
		}

		const baseline = "schema/semantic/v1";
		const digest = createHash("sha256");
		for (const name of readdirSync(resolve(root, baseline)).sort()) {
			digest.update(`${name}\0`);
			digest.update(readFileSync(resolve(root, baseline, name)));
			digest.update("\0");
		}
		expect(digest.digest("hex")).toBe(
			"9c9eae69a61b49e80c6fe16fc45c3f6823d65e05f036b013ed05e300f011c7bc",
		);
	});

	/// Trace: FR-192-AC-2, TC-2656
	it("resolves both clause schemas in one validator", () => {
		const ajv = new Ajv2020({ strict: false, validateFormats: false });
		const validators = ["v1", "v2"].map((segment) => {
			const dir = `schema/semantic/${segment}`;
			for (const name of ["common.schema.json", "semantic-ir.schema.json"]) {
				ajv.addSchema(JSON.parse(read(`${dir}/${name}`)));
			}
			return ajv.compile({
				$ref: `https://schemas.agent-ix.org/filament-core-data/${segment}/semantic-ir.schema.json#/$defs/clause`,
			});
		});
		const clause = {
			identity: "ix://example/spec/requirement",
			clauseId: "FR-001",
			text: "The reader preserves the reference value.",
			origin: {
				generated: {
					generatorIdentity: "ix://example/spec/fixture",
					generatorVersion: "1.0.0",
					inputIdentities: ["ix://example/spec/source"],
				},
			},
		};
		expect(
			validators.map((validate) => validate({ ...clause, language: "quire" })),
		).toEqual([true, false]);
		expect(
			validators.map((validate) =>
				validate({ ...clause, language: "filament" }),
			),
		).toEqual([false, true]);
	});
});
