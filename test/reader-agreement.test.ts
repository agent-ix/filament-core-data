/**
 * The TypeScript v1-1 reader and the standalone Python reader answer the corpus
 * cases that the Rust readers, the Python adapter and the oracle answer through
 * the differential. Neither reader decides the alias `target` rule, so an alias
 * that ends at nothing is silent here; every other site is the one the case
 * states.
 */

import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { readSemanticIr } from "./semantic-ir-v1-1-reader";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
type Loose = { [name: string]: (...args: unknown[]) => unknown };
const corpus = (await import(
	/* @vite-ignore */ join(root, "conformance", "corpus.mjs")
)) as unknown as Loose;

type Sites = [string, string][];
const short = (code: string) => code.replace("agent-ix.semantic-ir.", "");
const pointerOf = (path: string) =>
	`/ir/${path.replace(/\./g, "/").replace(/\[(\d+)\]/g, "/$1")}`;

/** The sites the TypeScript v1-1 reader and the Python reader report for a case. */
function readers(id: string): { typescript: Sites; python: Sites } {
	return readersOf(corpus.loadCase(id));
}

/** The sites the two readers report for a case entry, committed or built here. */
function readersOf(entry: unknown): { typescript: Sites; python: Sites } {
	const ir = (corpus.buildInput(entry) as { ir: unknown }).ir;
	const typescript = readSemanticIr(ir as never).map((d): [string, string] => [
		short(d.code),
		pointerOf(d.path),
	]);
	const scratch = mkdtempSync(join(tmpdir(), "fcd-reader-agreement-"));
	try {
		const path = join(scratch, "ir.json");
		writeFileSync(path, JSON.stringify(ir));
		const out = JSON.parse(
			execFileSync(
				join(root, ".venv/bin/python"),
				["tests/semantic_ir_reader.py", "--read", path],
				{ cwd: root, encoding: "utf8" },
			),
		) as { diagnostics: { code: string; path: string }[] };
		const python = out.diagnostics.map((d): [string, string] => [
			short(d.code),
			pointerOf(d.path),
		]);
		return { typescript, python };
	} finally {
		rmSync(scratch, { recursive: true, force: true });
	}
}
/** The sites a case's authored expectation states. */
function authored(id: string): Sites {
	const entry = corpus.loadCase(id) as {
		expected: {
			diagnostics: { pointer: string; diagnostic: { code: string } }[];
		};
	};
	return entry.expected.diagnostics.map((d): [string, string] => [
		short(d.diagnostic.code),
		d.pointer,
	]);
}
const sorted = (sites: Sites) => [...sites].sort().map((s) => s.join("@"));

describe("reader agreement on alias subjects, decimal policy sites, Clock positions and boolean value lists", () => {
	/** Traces: TC-2180; FR-050-AC-26. */
	it("TC-2180 a constraint naming an alias that ends at nothing raises nothing at its appliesTo", () => {
		for (const id of ["ALIAS-007", "ALIAS-008", "ALIAS-009"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2183; FR-144-AC-36. */
	it("TC-2183 enumValues on a boolean field admits booleans and refuses another item, and a bound judges only its keyword", () => {
		for (const id of ["CONS-044", "CONS-045", "CONS-046", "CONS-047"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2184; FR-146-AC-29, FR-146-AC-30, FR-146-AC-31. */
	it("TC-2184 the native clock is admitted as sequence items, map values and a variant payload", () => {
		for (const id of ["SEQMAP-008", "SEQMAP-009", "SEQMAP-010", "UNION-005"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual([]);
			expect(sorted(answer.python), `${id} Python`).toEqual([]);
		}
	});

	/** Traces: TC-2185; FR-146-AC-32, FR-146-AC-33. */
	it("TC-2185 a clock member that is nullable or carries a default, unit, decimal policy or text profile is refused at that member", () => {
		for (const id of [
			"PRES-025",
			"PRES-026",
			"PRES-027",
			"PRES-028",
			"PRES-029",
			"UNIT-005",
			"OP-011",
			"OP-012",
			"OP-013",
		]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2181; FR-144-AC-31, FR-144-AC-32, FR-144-AC-33. */
	it("TC-2181 a decimal subject with no policy is refused at the member, the constraint and the items", () => {
		for (const id of [
			"SCAL-006",
			"SCAL-007",
			"SCAL-008",
			"OP-014",
			"CONS-048",
			"CONS-049",
		]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
		for (const id of ["SEQMAP-011", "SEQMAP-012"]) {
			expect(sorted(readers(id).typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2182; FR-144-AC-34, FR-144-AC-35. */
	it("TC-2182 a walk that passes two decimal policies is refused at the decimal of the nearer node", () => {
		for (const id of ["SCAL-009", "SCAL-010", "SCAL-011"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2186; FR-144-AC-37. */
	it("TC-2186 a map value, a variant payload, an operation result and a reference target that reach decimal with no policy are refused at that member", () => {
		for (const id of [
			"SEQMAP-013",
			"SEQMAP-015",
			"UNION-006",
			"UNION-008",
			"OP-015",
			"OP-017",
			"REF-009",
			"REF-011",
		]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2187; FR-144-AC-38. */
	it("TC-2187 a map value, a variant payload, an operation result and a reference target whose walk passes two policies are refused at the nearer decimal", () => {
		for (const id of ["SEQMAP-014", "UNION-007", "OP-016", "REF-010"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2188; FR-144-AC-39. */
	it("TC-2188 two walks that share the nearer policy node raise one conflict", () => {
		for (const id of ["SCAL-012", "SCAL-013"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2189; FR-144-AC-40. */
	it("TC-2189 the nearer policy judges a bound operand", () => {
		for (const id of ["SCAL-014"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2190; FR-029-AC-9. */
	it("TC-2190 a min bound on a string or uuid type raises only that the keyword does not apply", () => {
		for (const id of ["CONS-050", "CONS-051", "CONS-052"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2220; FR-029-AC-10. */
	it("TC-2220 enumValues on a JsonObject field raises only that the keyword does not apply", () => {
		for (const id of ["CONS-053"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2221; FR-029-AC-11. */
	it("TC-2221 enumValues on a field typed by an enumeration raises only that the keyword does not apply", () => {
		for (const id of ["CONS-054"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2222; FR-029-AC-12. */
	it("TC-2222 a bound holding a JSON number on a datetime or duration field raises INVALID_OPERAND", () => {
		for (const id of ["CONS-055", "CONS-056", "CONS-057", "CONS-061"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2225; FR-144-AC-41. */
	it("TC-2225 enumValues in a field's own list over an alias of a decimal scalar is judged by the policy the alias reaches", () => {
		for (const id of ["CONS-058", "CONS-059", "CONS-060"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2226; FR-144-AC-42. */
	it("TC-2226 a decimal default outside the policy raises INVALID_DEFAULT_VALUE at the default", () => {
		for (const id of ["DEF-005", "DEF-006", "DEF-007", "DEF-008"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2227; FR-144-AC-43. */
	it("TC-2227 an integer default that is a JSON number raises INVALID_DEFAULT_VALUE at the default", () => {
		for (const id of ["DEF-009", "DEF-010"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2228; FR-148-AC-10. */
	it("TC-2228 an option whose inner is the native Clock, directly or through an alias, raises INVALID_OPTION_INNER", () => {
		for (const id of ["UNION-010", "UNION-011", "UNION-012"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2230, TC-2231, TC-2232; FR-144-AC-44, FR-144-AC-45, FR-144-AC-46. */
	it("TC-2230 a returns carries its own decimal policy, which conflicts with the type's and is no walk start through an alias or option", () => {
		for (const id of ["OP-018", "OP-019", "SCAL-015", "SCAL-016"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2233, TC-2234, TC-2235, TC-2236; FR-050-AC-29, FR-050-AC-30, FR-050-AC-31, FR-050-AC-32. */
	it("TC-2233 an alias at fault reports at its own target alone, and a position or constraint that names it reports nothing", () => {
		for (const id of [
			"ALIAS-012",
			"ALIAS-013",
			"ALIAS-014",
			"ALIAS-015",
			"ALIAS-016",
			"ALIAS-019",
			"REC-007",
			"REC-008",
			"REC-009",
			"REC-010",
		]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2237; FR-050-AC-33. */
	it("TC-2237 an alias whose target names a field ends its chain: a constraint naming it is not judged and a decimal walk through it ends", () => {
		for (const id of ["ALIAS-017", "ALIAS-018"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2238, TC-2279; FR-144-AC-47. */
	it("TC-2238 a tuple position starts a decimal walk", () => {
		const answer = readers("UNION-013");
		expect(sorted(answer.typescript), "UNION-013 TypeScript").toEqual(
			sorted(authored("UNION-013")),
		);
		expect(sorted(answer.python), "UNION-013 Python").toEqual(
			sorted(authored("UNION-013")),
		);
		// The case at the tuple position, made a conflict: the position names an alias
		// that carries a policy over a decimal scalar that carries one. Both nodes
		// are new, so only the tuple position reaches them.
		const base = corpus.loadCase("UNION-013") as { ops: unknown[] };
		const conflict = {
			...base,
			ops: [
				...base.ops,
				{
					op: "add",
					path: "/ir/types/-",
					value: {
						displayName: "Dec",
						roles: [],
						origin: {
							source: {
								sourceIdentity:
									"ix://agent-ix/filament-core-data/source/typespec",
								path: "model/extra.tsp",
								startLine: 200,
								startColumn: 1,
							},
						},
						constraints: [],
						extensions: [],
						unknownPolicy: "reject",
						identity: "ix://agent-ix/conformance/Dec",
						kind: "scalar",
						scalar: "decimal",
						decimal: { precision: 5, scale: 0 },
					},
				},
				{
					op: "add",
					path: "/ir/types/-",
					value: {
						displayName: "DecAlias",
						roles: [],
						origin: {
							source: {
								sourceIdentity:
									"ix://agent-ix/filament-core-data/source/typespec",
								path: "model/extra.tsp",
								startLine: 210,
								startColumn: 1,
							},
						},
						constraints: [],
						extensions: [],
						unknownPolicy: "reject",
						identity: "ix://agent-ix/conformance/DecAlias",
						kind: "alias",
						target: "ix://agent-ix/conformance/Dec",
						decimal: { precision: 10, scale: 2 },
					},
				},
				{
					op: "add",
					path: "/ir/types/10/positions/0/typeRef",
					value: "ix://agent-ix/conformance/DecAlias",
				},
			],
		};
		const want = ["DECIMAL_POLICY_CONFLICT@/ir/types/12/decimal"];
		const verdict = corpus.oracleVerdict(conflict) as {
			diagnostics: { pointer: string; diagnostic: { code: string } }[];
		};
		expect(
			sorted(
				verdict.diagnostics.map((d): [string, string] => [
					short(d.diagnostic.code),
					d.pointer,
				]),
			),
			"oracle",
		).toEqual(want);
		const both = readersOf(conflict);
		expect(sorted(both.typescript), "TypeScript").toEqual(want);
		expect(sorted(both.python), "Python").toEqual(want);
	});

	/** Traces: TC-2260, TC-2261, TC-2262, TC-2263, TC-2264, TC-2265, TC-2266, TC-2267, TC-2268, TC-2269, TC-2270, TC-2271, TC-2272, TC-2273, TC-2274, TC-2275, TC-2276, TC-2277, TC-2278, TC-2280, TC-2281, TC-2282, TC-2283, TC-2284; FR-029-AC-14, FR-144-AC-48, FR-144-AC-49, FR-144-AC-50, FR-144-AC-51, FR-144-AC-52, FR-144-AC-53, FR-144-AC-54, FR-144-AC-55, FR-144-AC-56, FR-144-AC-57, FR-144-AC-58, FR-050-AC-34, FR-068-AC-58, FR-068-AC-59, FR-068-AC-60, FR-068-AC-61, FR-148-AC-11, FR-148-AC-12, FR-144-AC-59, FR-144-AC-60, FR-144-AC-61, FR-144-AC-62, FR-148-AC-13. */
	it("TC-2260 map unique, a stray decimal policy, a unit or map keys naming a broken alias, option inner, map keys, element and payload types and defaults give the authored verdict in both readers", () => {
		for (const id of [
			"CONS-062",
			"CONS-063",
			"CONS-064",
			"SCAL-017",
			"SCAL-018",
			"SCAL-019",
			"SCAL-020",
			"SCAL-021",
			"OP-020",
			"OP-021",
			"ALIAS-020",
			"ALIAS-021",
			"ALIAS-022",
			"SEQMAP-016",
			"SEQMAP-017",
			"SEQMAP-018",
			"SEQMAP-019",
			"SEQMAP-020",
			"SEQMAP-021",
			"SEQMAP-022",
			"SEQMAP-023",
			"UNION-014",
			"UNION-015",
			"DEF-011",
			"DEF-012",
			"DEF-013",
			"DEF-014",
			"DEF-015",
			"ALIAS-023",
			"SCAL-022",
			"SCAL-023",
			"SCAL-024",
			"UNION-016",
			"UNION-017",
			"UNION-018",
			"DEF-016",
			"DEF-017",
			"DEF-018",
			"DEF-019",
			"DEF-020",
			"DEF-021",
		]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});

	/** Traces: TC-2285; FR-146-AC-6. */
	it("TC-2285 a sequence items, a map values and a variant payloadType typed by a unit are admitted by both readers", () => {
		const unit = "ix://filament/unit/ms";
		for (const [path, test] of [
			["/ir/types/4/items", "ix://agent-ix/conformance/Text"],
			["/ir/types/5/values", "ix://agent-ix/conformance/Text"],
			["/ir/types/6/variants/1/payloadType", "ix://agent-ix/conformance/Count"],
		] as const) {
			const base = corpus.loadCase("SEQMAP-008") as { ops: unknown[] };
			const entry = {
				...base,
				ops: [
					{ op: "test", path, value: test },
					{ op: "replace", path, value: unit },
				],
			};
			const both = readersOf(entry);
			expect(sorted(both.typescript), `${path} TypeScript`).toEqual([]);
			expect(sorted(both.python), `${path} Python`).toEqual([]);
		}
	});

	/** Traces: TC-2191; FR-146-AC-2. */
	it("TC-2191 the native clock is admitted as a tuple position", () => {
		for (const id of ["UNION-009"]) {
			const answer = readers(id);
			expect(sorted(answer.typescript), `${id} TypeScript`).toEqual(
				sorted(authored(id)),
			);
			expect(sorted(answer.python), `${id} Python`).toEqual(
				sorted(authored(id)),
			);
		}
	});
});
