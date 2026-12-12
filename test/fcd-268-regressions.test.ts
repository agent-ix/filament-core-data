import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";
import ts from "typescript";
import { expect, it } from "vitest";
import { admitInstance } from "../conformance/oracle/oracle.mjs";
import { generateFiles } from "./native-compiler-cli";

const base = "ix://agent-ix/age-2229-regressions";
const typeIdentity = base + "/BoundDecimal";
const fieldIdentity = typeIdentity + "/value";
const sourceIdentity = base + "/source";
const boundCode = "agent-ix.age-2229-regressions.NATIVE_BOUND";
const origin = {
	source: { sourceIdentity, path: "model.tsp", startLine: 1, startColumn: 1 },
};

const ir = {
	contractVersion: "2.0.0",
	canonicalization: { algorithm: "rfc8785-v1" },
	source: { identity: sourceIdentity, version: "1.0.0", dialect: "typespec" },
	package: {
		identity: "agent-ix/age-2229-regressions",
		version: "1.0.0",
		mappingVersions: [],
		profileVersions: [],
	},
	types: [
		{
			identity: typeIdentity,
			displayName: "BoundDecimal",
			kind: "record",
			roles: [],
			origin,
			constraints: [],
			extensions: [],
			unknownPolicy: "reject",
			fields: [
				{
					identity: fieldIdentity,
					name: "value",
					typeRef: "ix://filament/native/Decimal",
					multiplicity: { lower: 1, upper: 1, ordered: false, unique: false },
					presence: "required",
					nullable: false,
					defaultKind: "none",
					decimal: { precision: 5, scale: 2 },
					origin,
					constraints: [
						{
							identity: base + "/constraint/BoundDecimal-value-max",
							keyword: "max",
							operands: { value: "10.5" },
							appliesTo: fieldIdentity,
							diagnosticCode: boundCode,
							origin,
						},
					],
				},
			],
		},
	],
	occurrences: [],
	extensions: [],
	constructs: [],
};

const VALIDATOR = "agent-ix.typescript-backend.SHAPE_MISMATCH";

/** Trace: FR-144-AC-14. */
it("agrees with the exact instance oracle when the native compiler emits Decimal bounds", async () => {
	const generated = generateFiles("typescript", ir);
	const directory = mkdtempSync(join(tmpdir(), "fcd-268-decimal-bound-"));
	try {
		writeFileSync(join(directory, "package.json"), '{"type":"module"}\n');
		for (const name of ["errors", "validators"]) {
			const source = generated.get(name + ".ts");
			if (!source) throw new Error("missing generated " + name);
			const emitted = ts.transpileModule(source, {
				compilerOptions: {
					target: ts.ScriptTarget.ES2022,
					module: ts.ModuleKind.ES2022,
				},
			});
			writeFileSync(join(directory, name + ".js"), emitted.outputText);
		}
		const validators = await import(
			/* @vite-ignore */ pathToFileURL(join(directory, "validators.js")).href
		);
		const validate = validators.validateBoundDecimal as (input: unknown) => {
			ok: boolean;
			errors: { code: string; pointer: string }[];
		};
		for (const [value, code] of [
			["10.50", null],
			["1.10", null],
			["10.51", boundCode],
			["1.001", VALIDATOR],
			["1000", VALIDATOR],
			["-0", VALIDATOR],
			["-0.00", VALIDATOR],
			["abc", VALIDATOR],
		] as const) {
			const input = { value };
			const result = validate(input);
			expect(result.ok, value).toBe(code === null);
			expect(admitInstance({ ir }, typeIdentity, input).ok, value).toBe(
				code === null,
			);
			if (code)
				expect(result.errors).toContainEqual(
					expect.objectContaining({ code, pointer: "/value" }),
				);
		}
	} finally {
		rmSync(directory, { recursive: true, force: true });
	}
});
