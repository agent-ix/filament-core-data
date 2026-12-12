import { readFileSync } from "node:fs";
import { expect, it } from "vitest";
import {
	validateDefaultDecl,
	validateOperationDecl,
} from "../packages/semantic-kernel/typescript/validators.js";
const read = (path: string) =>
	JSON.parse(readFileSync(new URL(path, import.meta.url), "utf8")) as Record<
		string,
		unknown
	>;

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
