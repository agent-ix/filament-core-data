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

const rationalFixture = JSON.parse(
	readFileSync(
		new URL(
			"../fixtures/semantic/v1/reader-contract/rational-value-type.json",
			import.meta.url,
		),
		"utf8",
	),
) as Json;

describe("FR-142-AC-18 Rational value type parity", () => {
	/** Traces: TC-1910; FR-142-AC-18. */
	it("carries bounded and unbounded Rational declarations without interpreting their bounds", () => {
		expect(refusals(structuredClone(rationalFixture))).toEqual([]);
		const unbounded = structuredClone(rationalFixture);
		unbounded.types[0].constraints = [];
		delete unbounded.types[0].unit;
		expect(refusals(unbounded)).toEqual([]);

		const deferred = structuredClone(rationalFixture);
		deferred.types[0].constraints[0].operands = null;
		deferred.types[0].constraints[0].appliesTo = "ix://acme/numeric/Absent";
		deferred.types[0].unit = 0;
		expect(refusals(deferred)).toEqual([]);

		const foreignKeyword = structuredClone(rationalFixture);
		foreignKeyword.types[0].constraints[0].keyword = "minLength";
		foreignKeyword.types[0].constraints[0].operands = { value: 1 };
		foreignKeyword.types[0].constraints[0].appliesTo =
			"ix://acme/numeric/Absent";
		expect(refusals(foreignKeyword)).toEqual([]);
	});

	/** Traces: TC-1910; FR-142-AC-18. */
	it("refuses unrecognized meaning, a core kind, unknown keywords and malformed envelopes", () => {
		const wrongMeaning = structuredClone(rationalFixture);
		wrongMeaning.constructs[0].construct.meaning =
			"filament.meaning.model.record-value-type/v1";
		expect(refusals(wrongMeaning)).toEqual(
			expect.arrayContaining([
				expect.stringContaining("/types/0/scalar"),
				expect.stringContaining("/types/0/unit"),
			]),
		);

		const core = structuredClone(rationalFixture);
		core.constructs = [];
		core.types[0].kind = "scalar";
		expect(validateIrDocument(core)).not.toEqual([]);

		const unknown = structuredClone(rationalFixture);
		unknown.types[0].constraints[0].keyword = "maxQuotient";
		expect(validateIrDocument(unknown)).not.toEqual([]);
		expect([...readContractIr(unknown)]).not.toEqual([]);

		for (const setBadEnvelope of [
			(entry: Json) => {
				entry.diagnosticCode = "";
			},
			(entry: Json) => {
				entry.extra = 1;
			},
			(entry: Json) => {
				delete entry.operands;
			},
		]) {
			const bad = structuredClone(rationalFixture);
			setBadEnvelope(bad.types[0].constraints[0]);
			expect(validateIrDocument(bad)).not.toEqual([]);
		}

		const foreignScalar = structuredClone(rationalFixture);
		foreignScalar.types[0].scalar = "integer";
		delete foreignScalar.types[0].unit;
		expect(validateIrDocument(foreignScalar)).not.toEqual([]);

		const collision = structuredClone(rationalFixture);
		collision.types[0].constraints[1].identity =
			collision.types[0].constraints[0].identity;
		expect(readContractIr(collision)).toEqual(
			expect.arrayContaining([
				expect.objectContaining({
					code: "agent-ix.semantic-ir.DUPLICATE_IDENTITY",
				}),
			]),
		);
	});

	/** Traces: TC-1910; FR-142-AC-18. */
	it("refuses a Rational bound identity reused by another Rational value type", () => {
		const doc = structuredClone(rationalFixture);
		const ratio = doc.types[0];
		const other = structuredClone(ratio);
		other.identity = "ix://acme/numeric/OtherRatio";
		other.constraints = other.constraints.map((bound: Json) => ({
			...bound,
			identity: `${other.identity}/${bound.keyword}`,
			appliesTo: other.identity,
		}));
		doc.types.push(other);
		expect(refusals(doc)).toEqual([]);

		other.constraints[0].identity = ratio.constraints[0].identity;
		expect(validateIrDocument(doc)).toEqual([]);
		expect([...readContractIr(doc)]).toEqual([
			expect.objectContaining({
				code: "agent-ix.semantic-ir.DUPLICATE_IDENTITY",
			}),
		]);
	});

	/** Traces: TC-1910; FR-142-AC-18. */
	it("refuses Rational bound identity collisions with other types and their members in either order", () => {
		const doc = structuredClone(rationalFixture);
		const ratio = doc.types[0];
		const boundIdentity = ratio.constraints[0].identity;
		const record = {
			identity: "ix://acme/numeric/Record",
			displayName: "Record",
			kind: "record",
			roles: [],
			origin,
			constraints: [],
			extensions: [],
			unknownPolicy: "reject",
			fields: [],
		};
		const field = {
			identity: boundIdentity,
			name: "value",
			typeRef: "ix://filament/native/Integer",
			presence: "required",
			nullable: false,
			defaultKind: "none",
			multiplicity: { lower: 1, upper: 1, ordered: false, unique: false },
			origin,
		};
		for (const other of [
			{ ...record, identity: boundIdentity },
			{ ...record, fields: [field] },
		]) {
			for (const types of [
				[ratio, other],
				[other, ratio],
			]) {
				const candidate = { ...doc, types };
				expect(validateIrDocument(candidate)).toEqual([]);
				expect([...readContractIr(candidate)]).toEqual([
					expect.objectContaining({
						code: "agent-ix.semantic-ir.DUPLICATE_IDENTITY",
					}),
				]);
			}
		}

		const unchanged = { ...field, identity: "ix://acme/numeric/sharedMember" };
		doc.types.push(
			{ ...record, fields: [unchanged] },
			{
				...record,
				identity: "ix://acme/numeric/OtherRecord",
				fields: [structuredClone(unchanged)],
			},
		);
		expect(refusals(doc)).toEqual([]);
	});
});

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
				refusals(document([declaration(VALUE_TYPE, members)], [construct()])),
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
			atTarget(
				[...readContractIr(doc)].map((one: Json) => String(one.message)),
			),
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
		expect(
			read("acme.meaning.alias/v1", "required", "alias").declaration,
		).toBeDefined();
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
