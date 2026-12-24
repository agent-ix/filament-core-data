import { readdirSync, readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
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
	it("keeps the v1 address and the file name as each document's $id", () => {
		const documents = readdirSync(resolve(root, "schema/semantic/v1")).filter(
			(name) => name.endsWith(".schema.json"),
		);
		expect(documents.length).toBeGreaterThan(0);
		for (const name of documents) {
			expect(JSON.parse(read(`schema/semantic/v1/${name}`)).$id).toBe(
				`https://schemas.agent-ix.org/filament-core-data/v1/${name}`,
			);
		}
	});
});
