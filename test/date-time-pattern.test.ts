import { describe, expect, it } from "vitest";
import { validators } from "../conformance/oracle/schema-layer.mjs";
import {
	adapterPattern,
	dateTimePattern,
} from "../conformance/tools/date-time-pattern.mjs";

// The pattern is Python `re` syntax; `\A` and `\Z` are the only constructs
// ECMAScript spells differently.
const pattern = new RegExp(
	dateTimePattern().replace("\\A", "^").replace(/\\Z$/, "$"),
);
const oracle = validators().compile({ type: "string", format: "date-time" });

const TABLE: [string, boolean][] = [
	["2026-12-31T23:59:59Z", true],
	["2026-12-31T23:59:60Z", true],
	["2026-12-31T23:59:60z", true],
	["2026-12-31t23:59:60Z", true],
	["2026-12-31T23:59:60+00:00", true],
	["2026-12-31T23:59:60-00:00", true],
	["2026-12-31T23:59:60.5Z", true],
	["2026-12-31T23:59:60.123456789+00:00", true],
	["2026-12-31T15:59:60-08:00", true],
	["2026-12-31T18:59:60-05:00", true],
	["2027-01-01T05:29:60+05:30", true],
	["2027-01-01T00:59:60+01:00", true],
	["2026-12-31T22:59:60-00:59", false],
	["2026-12-31T23:00:60-00:59", true],
	["2026-12-31T23:59:60+23:59", false],
	["2026-12-30T23:59:60+23:59", false],
	["2026-12-31T23:00:60+23:59", false],
	["2026-12-31T23:58:60+23:59", true],
	["2026-12-31T23:59:60-23:59", false],
	["2026-12-31T00:00:60-23:59", true],
	["2026-12-31T00:00:60+00:01", true],
	["2026-12-31T23:58:60+00:01", false],
	["2026-12-31T22:59:60+00:00", false],
	["2026-12-31T12:00:60Z", false],
	["2026-12-31T00:00:60Z", false],
	["2026-12-31T23:59:60+05:30", false],
	["2026-12-31T15:59:60-07:00", false],
	["2027-01-01T05:29:60+05:30x", false],
	["2026-12-31T23:59:61Z", false],
	["2026-12-31T23:59:70Z", false],
	["2026-12-31T24:00:00Z", false],
	["2026-12-31T23:60:00Z", false],
	["2026-12-31T23:59:60+24:00", false],
	["2026-12-31T00:00:00+24:00", false],
	["2026-12-31T00:00:00+23:59", true],
	["2026-12-31T00:00:00-23:59", true],
	["2026-12-31T00:00:00+00:60", false],
	["2026-12-31T00:00:00-00:00", true],
	["2026-12-31T00:00:00.1+01:00", true],
	["2026-12-31T00:00:00.Z", false],
	["2026-12-31T00:00:00.0000000000000001Z", true],
	["2026-12-31T00:00:00", false],
	["2026-12-31T00:00Z", false],
	["2026-12-31T00:00:00+0100", false],
	["2026-12-31T00:00:00+01", false],
	["2026-12-31 00:00:00Z", false],
	["2026-12-31T00:00:00Z\n", false],
	["\n2026-12-31T00:00:00Z", false],
	[" 2026-12-31T00:00:00Z", false],
	["2026-12-31T00:00:00Z ", false],
	["2026-12-31", false],
	["", false],
	["0000-01-01T00:00:00Z", true],
	["0000-02-29T00:00:00Z", true],
	["0000-12-31T23:59:60Z", true],
	["1900-02-29T00:00:00Z", false],
	["1900-02-28T00:00:00Z", true],
	["2000-02-29T00:00:00Z", true],
	["2100-02-29T00:00:00Z", false],
	["2024-02-29T00:00:00Z", true],
	["2023-02-29T00:00:00Z", false],
	["2023-02-28T00:00:00Z", true],
	["2026-02-30T00:00:00Z", false],
	["2026-01-31T00:00:00Z", true],
	["2026-01-32T00:00:00Z", false],
	["2026-04-30T00:00:00Z", true],
	["2026-04-31T00:00:00Z", false],
	["2026-06-31T00:00:00Z", false],
	["2026-09-31T00:00:00Z", false],
	["2026-11-31T00:00:00Z", false],
	["2026-11-30T00:00:00Z", true],
	["2026-12-00T00:00:00Z", false],
	["2026-00-10T00:00:00Z", false],
	["2026-13-10T00:00:00Z", false],
	["2026-1-10T00:00:00Z", false],
	["26-12-10T00:00:00Z", false],
	["12026-12-10T00:00:00Z", false],
	["2026-12-10T0:00:00Z", false],
	["2026-12-10T00:00:00Zz", false],
	["2026-12-10T00:00:00٠Z", false],
	["٢٠٢٦-12-10T00:00:00Z", false],
];

const holds = (text: string) => pattern.test(text);

describe("date-time pattern the python-backend adapter holds", () => {
	/** Traces: TC-2295; FR-132-AC-8. */
	it("decides every table string as the oracle and the contract do", () => {
		expect(TABLE.length).toBeGreaterThanOrEqual(60);
		for (const [text, expected] of TABLE) {
			expect({ text, pattern: holds(text) }).toEqual({
				text,
				pattern: expected,
			});
			expect({ text, oracle: oracle(text) }).toEqual({
				text,
				oracle: expected,
			});
		}
	});

	/** Traces: TC-2295; FR-132-AC-8. */
	it("decides February 29 of every year 0000 to 9999 by the leap-year rule", () => {
		for (let year = 0; year <= 9999; year++) {
			const text = `${String(year).padStart(4, "0")}-02-29T00:00:00Z`;
			const leap = year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
			expect({ text, pattern: holds(text) }).toEqual({ text, pattern: leap });
			expect(oracle(text)).toBe(leap);
		}
	});

	/** Traces: TC-2295; FR-132-AC-8. */
	it("admits a leap second only at 23:59:60 UTC under every offset", () => {
		const two = (n: number) => String(n).padStart(2, "0");
		for (const sign of [1, -1]) {
			for (let offset = 0; offset < 24 * 60; offset++) {
				const shown = `${sign < 0 ? "-" : "+"}${two(Math.floor(offset / 60))}:${two(offset % 60)}`;
				const utc = 23 * 60 + 59;
				for (const delta of [0, 1, -1, 60]) {
					const local = (((utc + sign * offset + delta) % 1440) + 1440) % 1440;
					const text = `2026-12-31T${two(Math.floor(local / 60))}:${two(local % 60)}:60${shown}`;
					expect({ text, pattern: holds(text) }).toEqual({
						text,
						pattern: delta === 0,
					});
					expect(oracle(text)).toBe(delta === 0);
				}
			}
		}
	});

	/** Traces: TC-2295; FR-132-AC-8. */
	it("is the constant the adapter holds", () => {
		expect(adapterPattern()).toBe(dateTimePattern());
	});
});
