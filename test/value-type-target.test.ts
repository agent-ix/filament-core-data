// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent IX

import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { readDeclaration } from "../src/compiler/constructs.mjs";
import { readContractIr } from "../src/compiler/ir/reader.mjs";
import { validateIrDocument } from "../src/compiler/ir/schema.mjs";

// FR-142-AC-17 over the Node reader and the published schema: the same matrix
// the Rust reader's `only_the_value_type_meaning_admits_an_optional_native_target`
// test states, run against the reader-contract fixture's document header.

type Json = Record<string, any>;

const header = JSON.parse(
	readFileSync(
		new URL(
			"../fixtures/semantic/v1/reader-contract/k2-boundary.json",
			import.meta.url,
		),
		"utf8",
	),
) as Json;

const VALUE_TYPE = "filament.meaning.model.value-type/v1";
const TARGET = "ix://filament/native/Integer";
const origin = {
	generated: {
		generatorIdentity: "ix://test/orders/reader-fixture",
		generatorVersion: "1.0.0",
		inputIdentities: ["ix://test/orders/source"],
	},
};

const declaration = (meaning: string, members: Json = {}) => ({
	kind: { module: "acme/pkg", name: "kind" },
	moduleVersion: "1.0.0",
	construct: { identity: "value", shape: "record", meaning, members },
});

const constraint = {
	identity: "ix://acme/pkg/constraint/min",
	keyword: "min",
	operands: { value: "0" },
	appliesTo: "ix://acme/pkg/V",
	diagnosticCode: "acme.pkg.min",
	origin,
};

const construct = (extra: Json = {}, constraints: Json[] = []) => ({
	identity: "ix://acme/pkg/V",
	displayName: "V",
	kind: { module: "acme/pkg", name: "kind" },
	roles: [],
	origin,
	constraints,
	extensions: [],
	unknownPolicy: "reject",
	scalar: "integer",
	...extra,
});

function document(constructs: Json[], types: Json[]): Json {
	return { ...structuredClone(header), constructs, types };
}

/** Every diagnostic message the schema and the reader report for `doc`. */
function refusals(doc: Json): string[] {
	return [
		...validateIrDocument(doc).map((one: Json) => String(one.message)),
		...[...readContractIr(doc)].map((one: Json) => String(one.message)),
	];
}

const atTarget = (messages: string[]) =>
	messages.filter((message) => message.includes("/types/0/target"));

describe("FR-142-AC-17 value-type target parity", () => {
	/** Traces: TC-1909; FR-142-AC-17. */
	it("TC-1909 admits a value type with a native target, with and without constraints", () => {
		const declared = declaration(VALUE_TYPE, { target: "optional" });
		for (const constraints of [[], [constraint]])
			expect(
				refusals(
					document([declared], [construct({ target: TARGET }, constraints)]),
				),
			).toEqual([]);
	});

	/** Traces: TC-1909; FR-142-AC-17. */
	it("TC-1909 keeps a value type without target admitted", () => {
		for (const members of [{}, { target: "optional" }])
			expect(
				refusals(
					document([declaration(VALUE_TYPE, members)], [construct()]),
				),
			).toEqual([]);
	});

	/** Traces: TC-1909; FR-142-AC-17. */
	it("TC-1909 admits a value type with target whatever its declaration lists, as Rust does", () => {
		for (const members of [{}, { target: "forbidden" }]) {
			const doc = document(
				[declaration(VALUE_TYPE, members)],
				[construct({ target: TARGET })],
			);
			expect(validateIrDocument(doc)).toEqual([]);
			expect([...readContractIr(doc)]).toEqual([]);
		}
	});

	/** Traces: TC-1909; FR-142-AC-17. */
	it("TC-1909 leaves the type-to-declaration refusal to the readers, not the schema", () => {
		const doc = document(
			[declaration("filament.meaning.model.record-value-type/v1")],
			[construct({ target: TARGET })],
		);
		expect(validateIrDocument(doc)).toEqual([]);
		expect(
			atTarget([...readContractIr(doc)].map((one: Json) => String(one.message))),
		).not.toEqual([]);
	});

	/** Traces: TC-1909; FR-142-AC-17. */
	it("TC-1909 refuses a target on a record value type and any other non-core construct at /types/0/target", () => {
		for (const meaning of [
			"filament.meaning.model.record-value-type/v1",
			"acme.meaning.other/v1",
		]) {
			const messages = refusals(
				document([declaration(meaning)], [construct({ target: TARGET })]),
			);
			expect(atTarget(messages), meaning).not.toEqual([]);
		}
	});

	/** Traces: TC-1909; FR-142-AC-17. */
	it("TC-1909 refuses a declaration that makes target required or optional outside the value-type meaning", () => {
		for (const [meaning, presence] of [
			[VALUE_TYPE, "required"],
			["filament.meaning.model.record-value-type/v1", "optional"],
			["acme.meaning.other/v1", "required"],
		] as const) {
			const messages = refusals(
				document([declaration(meaning, { target: presence })], [construct()]),
			);
			expect(messages.length, `${meaning} ${presence}`).toBeGreaterThan(0);
		}
	});

	/** Traces: TC-1909; FR-142-AC-17. */
	it("TC-1909 reads a declaration as the Rust reader does at /members/target", () => {
		const read = (meaning: string, presence: string, shape = "record") =>
			readDeclaration({
				identity: "value",
				shape,
				meaning,
				members: { target: presence },
			}) as Json;
		expect(read(VALUE_TYPE, "optional").declaration).toBeDefined();
		expect(read("acme.meaning.alias/v1", "required", "alias").declaration)
			.toBeDefined();
		for (const [meaning, presence] of [
			[VALUE_TYPE, "required"],
			["filament.meaning.model.record-value-type/v1", "optional"],
			["acme.meaning.other/v1", "required"],
		])
			expect(read(meaning, presence).pointer, `${meaning} ${presence}`).toBe(
				"/members/target",
			);
	});

	/** Traces: TC-1909; FR-142-AC-17. */
	it("TC-1909 keeps a core alias with target admitted", () => {
		const alias = {
			identity: "ix://acme/pkg/A",
			displayName: "A",
			kind: "alias",
			roles: [],
			origin,
			constraints: [],
			extensions: [],
			unknownPolicy: "reject",
			target: TARGET,
		};
		expect(refusals(document([], [alias]))).toEqual([]);
	});
});
