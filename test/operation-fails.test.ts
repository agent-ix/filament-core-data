// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent IX

import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { classify, verdict } from "../conformance/oracle/oracle.mjs";
import { readSemanticIr } from "./semantic-ir-v1-1-reader";

type Document = {
	types: { operations?: { fails?: { typeRef: string } }[] }[];
};

const base = (): Document =>
	JSON.parse(
		readFileSync(
			new URL(
				"../fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json",
				import.meta.url,
			),
			"utf8",
		),
	);
const REPOSITORY = 15;
const SAVE = 1;
const failing = (typeRef: string): Document => {
	const document = base();
	document.types[REPOSITORY].operations![SAVE].fails = { typeRef };
	return document;
};
const reader = (document: Document) =>
	readSemanticIr(document).map(({ code, path }) => [
		code.replace("agent-ix.semantic-ir.", ""),
		path,
	]);
// The oracle reads inline clauses by id only, so a document carrying them
// reports on those clauses; only the failure type is asserted here.
const oracle = (document: Document) =>
	verdict({ ir: document }, [])
		.diagnostics.filter((entry: { pointer: string }) =>
			entry.pointer.includes("/fails/"),
		)
		.map((entry: { diagnostic: { code: string }; pointer: string }) => [
			entry.diagnostic.code.replace("agent-ix.semantic-ir.", ""),
			entry.pointer,
		]);

describe("operation failures in the independent readers", () => {
	/** Trace: FR-157-AC-3 */
	it("refuses an unresolved failure type in the TypeScript reader and the oracle", () => {
		const document = failing("ix://agent-ix/orders/Missing");
		expect(reader(document)).toEqual([
			["UNRESOLVED_TYPE_REF", "types.15.operations.1.fails.typeRef"],
		]);
		expect(oracle(document)).toEqual([
			["UNRESOLVED_TYPE_REF", "/ir/types/15/operations/1/fails/typeRef"],
		]);
	});

	/** Trace: FR-157-AC-4 */
	it("refuses a failure type of shape interface or namespace in the TypeScript reader", () => {
		for (const typeRef of [
			"ix://agent-ix/orders/RP-001",
			"ix://agent-ix/orders/DM-001",
		]) {
			expect(reader(failing(typeRef))).toEqual([
				["INVALID_FAILURE_TYPE", "types.15.operations.1.fails.typeRef"],
			]);
		}
	});

	/** Trace: FR-157-AC-26 */
	it("refuses the clock and a unit as a failure type in the TypeScript reader and the oracle", () => {
		for (const typeRef of [
			"ix://filament/native/Clock",
			"ix://filament/unit/si/m",
		]) {
			expect(reader(failing(typeRef))).toEqual([
				["UNRESOLVED_TYPE_REF", "types.15.operations.1.fails.typeRef"],
			]);
			expect(oracle(failing(typeRef))).toEqual([
				["UNRESOLVED_TYPE_REF", "/ir/types/15/operations/1/fails/typeRef"],
			]);
		}
	});

	/** Trace: FR-157-AC-4 */
	it("admits a record, an enumeration and a native failure type", () => {
		for (const typeRef of [
			"ix://agent-ix/orders/FR-000",
			"ix://agent-ix/orders/EN-001",
			"ix://filament/native/String",
		]) {
			expect(reader(failing(typeRef))).toEqual([]);
			expect(oracle(failing(typeRef))).toEqual([]);
		}
	});
});

describe("operation failures in the oracle compatibility classifier", () => {
	const classified = (before: Document, after: Document): string =>
		classify({ ir: before }, { ir: after }).classification;

	/** Trace: FR-157-AC-19 */
	it("reports breaking when fails is added, removed or changed", () => {
		const plain = base();
		const first = failing("ix://agent-ix/orders/EV-001");
		const second = failing("ix://agent-ix/orders/FR-000");
		expect(classified(plain, plain)).toBe("patch");
		expect(classified(first, first)).toBe("patch");
		expect(classified(plain, first)).toBe("breaking");
		expect(classified(first, plain)).toBe("breaking");
		expect(classified(first, second)).toBe("breaking");
	});
});
