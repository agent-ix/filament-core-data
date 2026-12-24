/**
 * The oracle's schema-violation sites (PLAT-2291; FR-036-AC-10, AC-18..AC-27).
 *
 * The oracle walks the published schemas itself; the pinned validator only
 * decides validity. The shared table `schema-sites.json` states each row's
 * sites from the contracts-v1 rule.
 */

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it, vi } from "vitest";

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

const rules = readJson(join(FIXTURES, "rule-sites.json")) as unknown as {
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
			const rows = pointers(corpus.buildInput(entry) as Json);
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
	it("TC-2115 the swept bundles reach every def and branch and every adapter agrees with the oracle", () => {
		const first = generator.generate() as unknown[];
		expect(JSON.stringify(first)).toBe(JSON.stringify(generator.generate()));
		const started = Date.now();
		const report = generator.run() as {
			coverage: { missingDefs: string[]; missingBranches: string[] };
			bundles: number;
			adapters: Record<string, { agree: number; differ: unknown[] }>;
		};
		const seconds = (Date.now() - started) / 1000;
		expect(report.bundles).toBe(generator.BUNDLE_COUNT);
		expect(report.bundles).toBeLessThanOrEqual(4000);
		expect(seconds).toBeLessThan(300);
		expect(report.coverage.missingDefs).toEqual([]);
		expect(report.coverage.missingBranches).toEqual([]);
		expect(Object.keys(report.adapters).sort()).toEqual([
			"compiler-frontend",
			"typescript-backend",
		]);
		for (const [id, row] of Object.entries(report.adapters)) {
			expect(row.differ, id).toEqual([]);
			expect(row.agree, id).toBe(report.bundles);
		}
	}, 900_000);

	/** Traces: TC-2116; FR-037-AC-12. */
	it("TC-2116 adding a corpus case does not change the swept bundles", async () => {
		const before = JSON.stringify(generator.generate());
		vi.resetModules();
		const reads = vi.fn();
		vi.doMock(join(REPO, "conformance", "corpus.mjs"), async (original) => {
			const actual = (await original()) as Loose;
			const dummy = {
				id: "ZZZ-001",
				base: "core-2-0",
				ops: [],
				kind: "document",
			};
			return {
				...actual,
				listCases: (...args: unknown[]) => {
					reads();
					return [...(actual.listCases(...args) as unknown[]), dummy];
				},
				buildInput: (...args: unknown[]) => {
					reads();
					return actual.buildInput(...args);
				},
			};
		});
		const mocked = await load(join(REPO, "conformance", "corpus.mjs"));
		expect(
			(mocked.listCases() as { id: string }[]).some((c) => c.id === "ZZZ-001"),
		).toBe(true);
		reads.mockClear();
		const again = await load(
			join(REPO, "conformance", "runner", "schema-sites.mjs"),
		);
		const after = JSON.stringify(again.generate());
		vi.doUnmock(join(REPO, "conformance", "corpus.mjs"));
		expect(after).toBe(before);
		expect(reads).not.toHaveBeenCalled();
	});
});

describe("the oracle's decisions beyond the schema", () => {
	/** Traces: TC-2140, TC-2141, TC-2142, TC-2146, TC-2147; FR-144-AC-27, FR-144-AC-28, FR-068-AC-52, FR-068-AC-53, FR-068-AC-54, FR-142-AC-21, FR-142-AC-22, FR-142-AC-23. */
	it("TC-2140 reports each row of the rule table at its stated sites and admits a schema-valid bundle with none", () => {
		expect(rules.rows.length).toBeGreaterThanOrEqual(31);
		for (const row of rules.rows) {
			const bundle = bundleOf(row);
			expect(refuses(bundle), `${row.id} is schema valid`).toBe(false);
			expect(pointers(bundle), row.id).toEqual(row.sites);
		}
	});

	const decide = (id: string): string[] => {
		const verdict = corpus.oracleVerdict(corpus.loadCase(id)) as {
			diagnostics: { pointer: string; diagnostic: { code: string } }[];
		};
		return verdict.diagnostics.map(
			(row) => `${row.diagnostic.code.split(".").pop()}@${row.pointer}`,
		);
	};
	const CONSTRAINT = "/ir/types/8/constraints/0";
	const OWN = "/ir/types/8/fields/1/constraints/0";

	/** Traces: TC-2143; FR-146-AC-26, FR-146-AC-28. */
	it("TC-2143 admits a min or max bound on the native clock and refuses any other keyword or operand where it lies", () => {
		expect(decide("CONS-024")).toEqual([]);
		expect(decide("CONS-025")).toEqual([
			`CONSTRAINT_NOT_APPLICABLE@${CONSTRAINT}/keyword`,
		]);
		expect(decide("CONS-026")).toEqual([
			`INVALID_OPERAND@${CONSTRAINT}/operands/value`,
		]);
		expect(decide("CONS-027")).toEqual([
			`INVALID_OPERAND@${CONSTRAINT}/operands/value`,
		]);
		// a constraint on an alias that reaches the clock is decided the same way
		expect(decide("CONS-035")).toEqual([]);
		expect(decide("CONS-036")).toEqual([
			`CONSTRAINT_NOT_APPLICABLE@${CONSTRAINT}/keyword`,
		]);
		for (const id of ["CONS-037", "CONS-038", "CONS-040"]) {
			expect(decide(id), id).toEqual([
				`INVALID_OPERAND@${CONSTRAINT}/operands/value`,
			]);
		}
		expect(decide("CONS-039")).toEqual([
			`INTEGER_OUTSIDE_I128@${CONSTRAINT}/operands/value`,
		]);
		expect(decide("CONS-041")).toEqual([
			`CONSTRAINT_NOT_APPLICABLE@${CONSTRAINT}/keyword`,
		]);
		// the clock is admitted as an alias target, a reference target and a field type
		for (const id of ["ALIAS-006", "REF-008", "PRES-019"]) {
			expect(decide(id), id).toEqual([]);
		}
		// a clock member's own list is refused at the list, whatever it holds
		for (const id of ["PRES-020", "PRES-021"]) {
			expect(decide(id), id).toEqual([
				"INVALID_CLOCK_MEMBER@/ir/types/8/fields/1/constraints",
			]);
		}
	});

	/** Traces: TC-2144, TC-2145; FR-144-AC-29, FR-144-AC-30. */
	it("TC-2144 decides a decimal bound and each enumerated value against the subject's policy and scalar", () => {
		expect(decide("CONS-028")).toEqual([
			`INVALID_OPERAND@${OWN}/operands/value`,
		]);
		expect(decide("CONS-029")).toEqual([
			`INVALID_OPERAND@${OWN}/operands/value`,
		]);
		expect(decide("CONS-030")).toEqual([]);
		for (const id of ["CONS-031", "CONS-032", "CONS-033"]) {
			expect(decide(id), id).toEqual([
				`INVALID_OPERAND@${OWN}/operands/values/1`,
			]);
		}
		expect(decide("CONS-034")).toEqual([]);
		expect(decide("CONS-042")).toEqual([
			`INTEGER_OUTSIDE_I128@${OWN}/operands/value`,
		]);
		expect(decide("CONS-043")).toEqual([
			`INTEGER_OUTSIDE_I128@${OWN}/operands/values/0`,
		]);
	});
});
