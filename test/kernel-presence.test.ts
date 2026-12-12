import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import {
	validateDefaultDecl,
	validateOperationDecl,
} from "../packages/semantic-kernel/typescript/validators.js";
import { DIAGNOSTIC_CODES } from "../src/compiler/diagnostics.mjs";
import { lowerBundle } from "../src/compiler/frontend/json-schema/lower.mjs";
import {
	checkLossBijection,
	decide,
	KERNEL_LOSSES,
} from "../src/compiler/frontend/json-schema/representability.mjs";
import { normalizeIr } from "../src/compiler/ir/normalize.mjs";
import { readContractIr } from "../src/compiler/ir/reader.mjs";
import { validateIrDocument } from "../src/compiler/ir/schema.mjs";

const read = (path: string) =>
	JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8")) as Record<
		string,
		unknown
	>;

describe("the closed loss register (FR-084)", () => {
	/** Trace: TC-1031, FR-084-AC-9. */
	it("TC-1031 keeps the kernel loss register frozen, empty and in bijection with its codes", () => {
		expect(Object.isFrozen(KERNEL_LOSSES)).toBe(true);
		expect(KERNEL_LOSSES).toEqual([]);
		expect(read("../packages/semantic-kernel/losses.json")).toEqual({
			losses: [],
		});
		expect(checkLossBijection()).toEqual({
			codesWithoutRow: [],
			rowsWithoutCode: [],
		});
	});

	/** Trace: TC-1032, FR-084-AC-9. */
	it("TC-1032 detects a code with no row", () => {
		const found = checkLossBijection({
			X: { code: "agent-ix.compiler.KERNEL_MADE_UP" },
		});
		expect(found.codesWithoutRow).toEqual(["agent-ix.compiler.KERNEL_MADE_UP"]);
	});

	/** Trace: TC-1033, FR-084-AC-14. */
	it("TC-1033 refuses an unrepresented construct outside the register", () => {
		const refused = decide("Something.undeclared");
		expect(refused.outcome).toBe("refused");
		expect(refused.diagnostic.code).toBe("agent-ix.compiler.UNSUPPORTED_LOSS");
		// "Proceed and mention it" is the outcome the closed register exists to
		// make unavailable.
		expect(refused.diagnostic.message).toContain(
			"refuses rather than degrading",
		);
	});

	/** Trace: TC-1034, FR-084-AC-12. */
	it("TC-1034 retires both former kernel loss diagnostic codes", () => {
		const codes = Object.values(DIAGNOSTIC_CODES).map((entry) => entry.code);
		expect(codes).not.toContain("agent-ix.compiler.KERNEL_UNCONSTRAINED_VALUE");
		expect(codes).not.toContain(
			"agent-ix.compiler.KERNEL_REQUIRED_COLLECTION_PRESENCE",
		);
	});
});

/** Trace: FR-082-AC-8, FR-082-AC-11, FR-084-AC-10, FR-084-AC-11. */
it("preserves open defaults and required empty params in the generated kernel", () => {
	const ir = read("../packages/semantic-kernel/semantic-ir.json");
	const types = ir.types as {
		displayName: string;
		fields?: { name: string; presence: string; typeRef: string }[];
	}[];
	const defaultValue = types.find(
		(type) => type.displayName === "DefaultDeclValue",
	);
	expect(defaultValue).toMatchObject({ kind: "scalar", scalar: "any" });
	const field = (owner: string, name: string) =>
		types
			.find((type) => type.displayName === owner)
			?.fields?.find((one) => one.name === name);
	expect(field("DefaultDecl", "value")).toMatchObject({
		typeRef: "ix://agent-ix/semantic-core/DefaultDeclValue",
		presence: "optional",
		nullable: true,
	});
	expect(field("OperationDecl", "params")).toMatchObject({
		presence: "required",
		multiplicity: { lower: 0, ordered: false, unique: false },
	});

	const absent = { kind: "semantic" };
	expect(validateDefaultDecl(absent)).toStrictEqual({
		ok: true,
		value: absent,
		surfaced: [],
	});
	for (const value of [3, "draft", true, null, [1, 2], { stage: "draft" }]) {
		const input = { kind: "semantic", value };
		expect(validateDefaultDecl(input)).toStrictEqual({
			ok: true,
			value: input,
			surfaced: [],
		});
	}
	expect(validateOperationDecl({ name: "probe", params: [] }).ok).toBe(true);
	expect(validateOperationDecl({ name: "probe" }).ok).toBe(false);
});

function defaultField(document: Record<string, unknown>) {
	const types = document.types as {
		displayName: string;
		fields: { name: string; defaultKind: string; defaultValue?: unknown }[];
	}[];
	const field = types
		.find((type) => type.displayName === "DefaultDecl")
		?.fields.find((member) => member.name === "value");
	if (!field) throw new Error("Missing DefaultDecl.value in the kernel IR");
	return field;
}

/** Trace: TC-1552, FR-139-AC-1. */
it("TC-1552 preserves every JSON default kind through IR validation and normalization", () => {
	for (const value of [3.5, "draft", true, null, [1, 2], { stage: "draft" }]) {
		const document = read("../packages/semantic-kernel/semantic-ir.json");
		const field = defaultField(document);
		field.defaultKind = "semantic";
		field.defaultValue = value;
		expect(validateIrDocument(document as never)).toEqual([]);
		expect([...readContractIr(document as never)]).toEqual([]);
		const normalized = JSON.parse(normalizeIr(document as never));
		expect(defaultField(normalized).defaultValue).toStrictEqual(value);
	}
});

/** Trace: TC-1554, FR-139-AC-3. */
it("TC-1554 retains the existing 2.0.0 zero-field record through normalization", () => {
	const document = read(
		"../fixtures/semantic/v1/positive/config-version-v2.json",
	);
	expect(validateIrDocument(document as never)).toEqual([]);
	expect([...readContractIr(document as never)]).toEqual([]);
	const normalized = JSON.parse(normalizeIr(document as never));
	expect(normalized.types).toContainEqual(
		expect.objectContaining({
			identity: "ix://agent-ix/config-service/JsonObject",
			kind: "record",
			fields: [],
			unknownPolicy: "preserve",
		}),
	);
});

/** Trace: TC-1555, FR-139-AC-4. */
it("TC-1555 refuses the retired 1.1.0 contract at contractVersion", () => {
	const retired = {
		...read("../packages/semantic-kernel/semantic-ir.json"),
		contractVersion: "1.1.0",
	};
	expect(validateIrDocument(retired as never)).toEqual([
		expect.objectContaining({
			code: DIAGNOSTIC_CODES.INVALID_IR.code,
			message: expect.stringContaining("/contractVersion"),
		}),
	]);
	expect([...readContractIr({ ...retired, types: [null] } as never)]).toEqual([
		expect.objectContaining({
			code: DIAGNOSTIC_CODES.UNKNOWN_CONTRACT_VERSION.code,
			blocking: true,
		}),
	]);
});

function projectArray(bounds: Record<string, number>) {
	return lowerBundle([
		[
			"Probe.json",
			{
				$id: "https://schemas.agent-ix.org/semantic-core/0.4.4/Probe.json",
				"x-agent-ix-semantic-id": "ix://agent-ix/semantic-core/Probe",
				type: "object",
				properties: {
					items: { type: "array", items: { type: "string" }, ...bounds },
				},
				unevaluatedProperties: { not: {} },
			},
		],
	]);
}

/** Trace: FR-082-AC-10, FR-106-AC-2. */
it("lowers an optional array with minItems without making it required", () => {
	const projected = projectArray({ minItems: 1 });
	expect(projected.document).toMatchObject({
		types: expect.arrayContaining([
			expect.objectContaining({
				displayName: "Probe",
				fields: [
					expect.objectContaining({
						name: "items",
						presence: "optional",
						multiplicity: { lower: 1, ordered: false, unique: false },
					}),
				],
			}),
		]),
	});
});

/** Trace: FR-084-AC-13. */
it("refuses maxItems at the unsupported schema keyword location", () => {
	const projected = projectArray({ maxItems: 3 });
	expect(projected.document).toBeUndefined();
	expect(projected.diagnostics).toEqual([
		expect.objectContaining({
			code: DIAGNOSTIC_CODES.UNSUPPORTED_SCHEMA_KEYWORD.code,
			locus: "Probe.json/properties/items/maxItems",
		}),
	]);
});
