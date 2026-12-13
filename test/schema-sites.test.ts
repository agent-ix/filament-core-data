/**
 * The oracle's schema-violation sites (PLAT-2291; FR-036-AC-10, AC-18..AC-27).
 *
 * The oracle walks the published schemas itself; the pinned validator only
 * decides validity. The shared table `schema-sites.json` states each row's
 * sites from the contracts-v1 rule.
 */

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";

type Loose = { [name: string]: (...args: unknown[]) => unknown };
const load = async (path: string): Promise<Loose> =>
	(await import(/* @vite-ignore */ path)) as unknown as Loose;

const HERE = dirname(new URL(import.meta.url).pathname);
const REPO = join(HERE, "..");
const corpus = await load(join(REPO, "conformance", "corpus.mjs"));
const layer = await load(
	join(REPO, "conformance", "oracle", "schema-layer.mjs"),
);
const generator = await load(
	join(REPO, "conformance", "runner", "schema-sites.mjs"),
);
const { applyPatch } = await load(
	join(REPO, "conformance", "oracle", "json.mjs"),
);

type Json = Record<string, unknown>;
type Row = {
	id: string;
	base: string;
	ops: Json[];
	sites: string[];
	criteria: string[];
};

const FIXTURES = join(REPO, "fixtures", "semantic", "v1", "reader-contract");
const readJson = (path: string): Json =>
	JSON.parse(readFileSync(path, "utf8")) as Json;
const table = readJson(join(FIXTURES, "schema-sites.json")) as unknown as {
	rows: Row[];
};

const bundleOf = (row: Row): Json => {
	const base =
		row.base === "rational-value-type"
			? { ir: readJson(join(FIXTURES, "rational-value-type.json")) }
			: (corpus.loadBase(row.base) as Json);
	return applyPatch(base, row.ops) as Json;
};
const pointers = (bundle: Json): string[] =>
	(layer.schemaDiagnostics(bundle) as { pointer: string }[]).map(
		(row) => row.pointer,
	);
const refuses = (bundle: Json): boolean =>
	(
		layer.validateAgainst(
			"https://schemas.agent-ix.org/filament-core-data/conformance/v1/input-bundle.schema.json",
			bundle,
		) as unknown[]
	).length > 0;

describe("the oracle's schema-violation sites", () => {
	/** Traces: TC-2110; FR-036-AC-18. */
	it("TC-2110 reports each row of the shared table at its stated sites", () => {
		expect(table.rows.length).toBeGreaterThanOrEqual(40);
		for (const row of table.rows) {
			expect(pointers(bundleOf(row)), row.id).toEqual(row.sites);
		}
	});

	/** Traces: TC-2110; FR-036-AC-19. */
	it("TC-2110 finds a site exactly when the pinned validator refuses the bundle", () => {
		let refused = 0;
		for (const row of table.rows) {
			const bundle = bundleOf(row);
			expect(refuses(bundle), row.id).toBe(true);
			expect((layer.schemaSites(bundle) as unknown[]).length > 0, row.id).toBe(
				true,
			);
			refused += 1;
		}
		for (const entry of corpus.listCases() as Json[]) {
			for (const bundle of [
				corpus.buildInput(entry),
				...(entry.kind === "compatibility" ? [corpus.buildBefore(entry)] : []),
			] as Json[]) {
				expect(
					(layer.schemaSites(bundle) as unknown[]).length > 0,
					String(entry.id),
				).toBe(refuses(bundle));
			}
		}
		expect(refused).toBe(table.rows.length);
	});

	/** Traces: TC-2111; FR-036-AC-10. */
	it("TC-2111 every negative schema-decided corpus case states the sites of the rule", () => {
		let decided = 0;
		for (const entry of corpus.listCases() as Json[]) {
			const rows = pointers(corpus.buildInput(entry));
			const expected = (
				(entry.expected as Json).diagnostics as {
					pointer: string;
					diagnostic: { code: string };
				}[]
			)
				.filter((item) => item.diagnostic.code.endsWith(".SCHEMA_VIOLATION"))
				.map((item) => item.pointer);
			if (rows.length > 0) {
				decided += 1;
				expect(rows, String(entry.id)).toEqual(expected);
			}
		}
		expect(decided).toBeGreaterThanOrEqual(21);
	});

	/** Traces: TC-2111; FR-036-AC-25. */
	it("TC-2111 reports a rational bound's defect at the defect, flattened or nested", () => {
		const registry = new Map(
			layer.schemaRegistry() as Map<string, Json>,
		) as Map<string, Json>;
		const ir =
			"https://schemas.agent-ix.org/filament-core-data/v1/semantic-ir.schema.json";
		const flattened = structuredClone(registry.get(ir)) as Json;
		const defs = flattened.$defs as Record<string, Json>;
		const constraints = (defs.typeDefinition.properties as Record<string, Json>)
			.constraints;
		const items = constraints.items as { anyOf: Json[] };
		const members = (defs.constraint as { oneOf: Json[] }).oneOf;
		constraints.items = { anyOf: [items.anyOf[0], ...members] };
		registry.set(ir, flattened);
		const row = table.rows.find(
			(entry) => entry.id === "rational-bound-position",
		) as Row;
		const bundle = bundleOf(row);
		const sites = (documents?: unknown) =>
			(layer.schemaSites(bundle, documents) as { pointer: string }[]).map(
				(site) => site.pointer,
			);
		expect(sites(registry)).toEqual(row.sites);
		expect(sites()).toEqual(row.sites);
	});

	/** Traces: TC-2112; FR-036-AC-26; FR-036-AC-27; FR-036-AC-28. */
	it("TC-2112 gives a refused bundle its sites alone and refuses a non-array mappings", () => {
		for (const id of [
			"rational-bound-beside-undeclared-construct",
			"two-thousand-fifty-three-beside-a-site",
			"mappings-not-an-array",
			"mappings-a-string",
			"package-graph-order-beside-a-site",
			"date-time-space-separator",
			"date-time-offset-without-colon",
			"date-time-hour-only-offset",
		]) {
			const row = table.rows.find((entry) => entry.id === id) as Row;
			expect(pointers(bundleOf(row)), id).toEqual(row.sites);
		}
	});

	/** Traces: TC-2112; FR-036-AC-29. */
	it("TC-2112 admits the date-time shapes RFC 3339 allows", () => {
		const row = table.rows.find(
			(entry) => entry.id === "date-time-no-offset",
		) as Row;
		for (const value of [
			"2026-12-31T23:59:60Z",
			"2026-12-31T18:59:60-05:00",
			"2026-12-31T23:59:60.5Z",
			"0000-01-01T00:00:00Z",
			"2026-01-01t00:00:00z",
			"2026-01-01T00:00:00.25+01:00",
		]) {
			const bundle = bundleOf({
				...row,
				ops: [{ op: "replace", path: "/ir/occurrences/0/observedAt", value }],
			});
			expect(pointers(bundle), value).toEqual([]);
			expect(refuses(bundle), value).toBe(false);
		}
	});

	/** Traces: TC-2115; FR-037-AC-12. */
	it("TC-2115 the generated bundles reach every def and branch and every adapter agrees with the oracle", () => {
		const first = generator.generate() as unknown[];
		expect(JSON.stringify(first)).toBe(JSON.stringify(generator.generate()));
		const report = generator.run() as {
			coverage: { missingDefs: string[]; missingBranches: string[] };
			bundles: number;
			adapters: Record<string, { agree: number; differ: unknown[] }>;
		};
		expect(report.coverage.missingDefs).toEqual([]);
		expect(report.coverage.missingBranches).toEqual([]);
		expect(Object.keys(report.adapters).sort()).toEqual([
			"compiler-frontend",
			"python-backend",
			"typescript-backend",
		]);
		for (const [id, row] of Object.entries(report.adapters)) {
			expect(row.differ, id).toEqual([]);
			expect(row.agree, id).toBe(report.bundles);
		}
	}, 900_000);
});
