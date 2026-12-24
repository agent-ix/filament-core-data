import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import { generateFiles, inspectIr } from "./native-compiler-cli";

/**
 * FR-144 (TC-1825): an integer bound is a canonical decimal string. The native
 * reader and the oracle accept canonical strings, distinguish i128 overflow, and refuse malformed operands; the TypeScript and JSON Schema
 * backends preserve a bound past 2^53 without a representability refusal.
 */

type Loose = { [name: string]: (...args: unknown[]) => unknown };
const root = resolve(import.meta.dirname, "..");
const oracle = (await import(
	/* @vite-ignore */ resolve(root, "conformance/oracle/oracle.mjs")
)) as unknown as Loose;

type Ir = { types: { constraints?: { operands: { value: unknown } }[] }[] };
const document = JSON.parse(
	readFileSync(
		resolve(root, "fixtures/semantic/v1/positive/config-version-v2.json"),
		"utf8",
	),
) as Ir;

/** The positive document with its integer `VersionNumber` `min` set to `value`. */
function withBound(value: unknown): Ir {
	const copy = structuredClone(document);
	const constraint = copy.types[5]?.constraints?.[0];
	if (!constraint) throw new Error("the fixture's VersionNumber constraint");
	constraint.operands.value = value;
	return copy;
}

const readerCodes = (ir: Ir) =>
	inspectIr(ir).diagnostics.map((one) => one.code);

const oracleCodes = (ir: Ir) =>
	(
		oracle.verdict({ ir }, []) as {
			diagnostics: { diagnostic: { code: string } }[];
		}
	).diagnostics.map((one) => one.diagnostic.code);

const operand = "agent-ix.semantic-ir.INVALID_OPERAND";
const outsideI128 = "agent-ix.semantic-ir.INTEGER_OUTSIDE_I128";
const ACCEPTED = ["18446744073709551615", "-9223372036854775809", "0"];
const REFUSED = ["01", "+1", " 1", "1 ", "-0", "1.0", "007", "zero", 7];
const REFUSED_STRINGS = REFUSED.filter((value) => typeof value === "string");
const OUTSIDE_I128 = [
	"170141183460469231731687303715884105728",
	"-170141183460469231731687303715884105729",
];

describe("FR-050-AC-14 integer bounds as canonical decimal strings", () => {
	/** Trace: FR-144-AC-2. */
	it("the reader accepts canonical strings and refuses the rest (TC-1825)", () => {
		for (const value of ACCEPTED) {
			expect(readerCodes(withBound(value)), String(value)).toEqual([]);
		}
		for (const value of REFUSED) {
			expect(readerCodes(withBound(value)), String(value)).toContain(operand);
		}
		for (const value of OUTSIDE_I128) {
			expect(readerCodes(withBound(value)), value).toContain(outsideI128);
		}
	});

	/** Trace: FR-144-AC-2. */
	it("the oracle accepts canonical strings and refuses the rest (TC-1825)", () => {
		for (const value of ACCEPTED) {
			expect(oracleCodes(withBound(value)), String(value)).toEqual([]);
		}
		for (const value of REFUSED_STRINGS) {
			expect(oracleCodes(withBound(value)), String(value)).toContain(operand);
		}
	});

	/** Trace: FR-144-AC-2, FR-144-CON-1. */
	it("keeps the reader and oracle diagnoses aligned at integer boundaries", () => {
		for (const value of [
			"01",
			"18446744073709551615",
			"170141183460469231731687303715884105728",
		]) {
			expect(readerCodes(withBound(value)), `reader boundary ${value}`).toEqual(
				oracleCodes(withBound(value)),
			);
		}
	});

	/** Trace: FR-144-AC-14, FR-144-AC-15. */
	it.each(["typescript", "json-schema"])(
		"the %s target preserves safe and wide bounds through the public CLI",
		(target) => {
			for (const value of ["9007199254740991", "9007199254740993"]) {
				expect(
					[...generateFiles(target, withBound(value)).values()].join("\n"),
				).toContain(value);
			}
		},
	);

	it("the Rust target keeps i64::MAX exact through the public CLI (TC-1825)", () => {
		const value = "9223372036854775807";
		const source = [...generateFiles("rust", withBound(value)).values()].join(
			"\n",
		);
		expect(source).toContain(value + "i64");
	});
});
