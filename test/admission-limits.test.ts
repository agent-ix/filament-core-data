import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it, vi } from "vitest";
import { answer } from "../conformance/adapters/typescript-backend/adapter.mjs";
import { loadBase, loadCase } from "../conformance/oracle/index.mjs";
import {
	validateConformance,
	validatePublished,
} from "../conformance/oracle/schema-layer.mjs";
import { jsonSchemaBackend } from "../src/compiler/backends/json-schema-v1/index.mjs";
import {
	type BackendGeneration,
	generateTarget,
	type GenerationBackend,
	type GenerationRequest,
} from "../src/compiler/backends/seam.mjs";
import {
	admitIr,
	SCHEMA_FILES,
} from "../src/compiler/backends/typescript-v1/admit.mjs";
import { typescriptBackend } from "../src/compiler/backends/typescript-v1/index.mjs";
import { DEFAULT_LIMITS } from "../src/compiler/diagnostics.mjs";
import { createHost } from "../src/compiler/host.mjs";

const root = resolve(import.meta.dirname, "..");
const schemas = SCHEMA_FILES.map((path) =>
	JSON.parse(readFileSync(resolve(root, path), "utf8")),
);
const host = createHost({ readRoots: [root] });
const minimal = () => loadBase("minimal-2-0");
const profile = JSON.parse(
	readFileSync(
		resolve(root, "fixtures/semantic/v1/positive/profile.json"),
		"utf8",
	),
);

function requestFor(
	backend: GenerationBackend,
	ir: GenerationRequest["ir"],
	limits: GenerationRequest["limits"],
): GenerationRequest {
	return {
		contractVersion: "1.0.0",
		ir,
		profile,
		mappings: [],
		backend: {
			identity: backend.identity,
			version: backend.version,
			supportedIrVersions: [...backend.supportedIrVersions],
			supportedFeatures: [...backend.supportedFeatures],
			options: {},
		},
		outputRoot: "generated",
		limits: { ...DEFAULT_LIMITS, ...limits },
	};
}

describe("IR admission resource limits", () => {
	/** Traces: FR-068-AC-14, FR-068-AC-18. */
	it("admits at both caps and reports each exceeded cap without a semantic verdict", () => {
		const bundle = minimal();
		// The fixed minimal fixture has 67 IR values and a widest array of two.
		const limits = { maxNodes: 67, maxCollectionItems: 2 };
		const accepted = admitIr(bundle, { schemas, limits });
		expect(accepted.resultState).toBe("success");
		expect(accepted.suppressions).toContainEqual({
			rule: "unresolved-import",
			identity: "manifest",
		});
		expect(
			admitIr(bundle, { schemas, limits: { ...limits, maxNodes: 66 } }),
		).toEqual({
			resultState: "unavailable",
			resourceLimit: { kind: "maxNodes", limit: 66 },
			diagnostics: [],
			suppressions: [],
		});
		expect(
			admitIr(bundle, {
				schemas,
				limits: { ...limits, maxCollectionItems: 1 },
			}),
		).toEqual({
			resultState: "unavailable",
			resourceLimit: { kind: "maxCollectionItems", limit: 1 },
			diagnostics: [],
			suppressions: [],
		});
		// Schema compilation would fail without the bundle schema. A resource
		// refusal is decided before that work starts.
		expect(
			admitIr(bundle, { schemas: [], limits: { maxNodes: 66 } }).resultState,
		).toBe("unavailable");
	});

	/** Traces: FR-068-AC-14, FR-068-AC-22. */
	it("honors a supplied depth cap and retains the completed refusal at a zero diagnostic cap", () => {
		const bundle = minimal();
		const [text] = bundle.ir.types;
		const alias = {
			kind: "alias",
			roles: [],
			origin: text.origin,
			constraints: [],
			extensions: [],
			unknownPolicy: "reject",
		};
		const first = {
			...alias,
			identity: "ix://agent-ix/conformance/First",
			displayName: "First",
			target: "ix://agent-ix/conformance/Second",
		};
		const second = {
			...alias,
			identity: first.target,
			displayName: "Second",
			target: text.identity,
		};
		bundle.ir.types.push(first, second);
		expect(admitIr(bundle, { schemas }).resultState).toBe("success");
		const result = admitIr(bundle, {
			schemas,
			limits: { maxDepth: 1 },
		});
		expect(result.resultState).toBe("invalid");
		expect(result.diagnostics.map(({ diagnostic }) => diagnostic.code)).toEqual(
			["agent-ix.semantic-ir.DEPTH_LIMIT_EXCEEDED"],
		);
		expect(
			admitIr(bundle, { schemas, limits: { maxDepth: 1, maxDiagnostics: 0 } }),
		).toMatchObject({
			resultState: "invalid",
			diagnostics: [],
			diagnosticsOmitted: 1,
		});
	});

	/** Traces: FR-068-AC-27. */
	it.each([
		["typescript", typescriptBackend],
		["json-schema", jsonSchemaBackend],
	] as const)("leaves the %s generation sink untouched on a resource stop", (target, backend) => {
		const format = vi.fn((text: string) => text);
		const manifest = generateTarget(
			requestFor(backend, minimal().ir, { maxCollectionItems: 1 }),
			{ target, host, format },
		);
		expect(manifest.state).toBe("unavailable");
		expect(manifest.files).toEqual([]);
		expect(manifest.diagnostics.map(({ code }) => code)).toEqual([
			"agent-ix.compiler.LIMIT_MAX_COLLECTION_ITEMS",
		]);
		expect(validatePublished("output-manifest.schema.json", manifest)).toEqual(
			[],
		);
		expect(format).not.toHaveBeenCalled();
	});

	/** Traces: FR-068-AC-27. */
	it.each([
		[{ maxNodes: 66 }, "agent-ix.compiler.LIMIT_MAX_NODES"],
		[{ maxCollectionItems: 1 }, "agent-ix.compiler.LIMIT_MAX_COLLECTION_ITEMS"],
	])("checks JSON Schema generation limits without a host", (limits, code) => {
		const ir = minimal().ir;
		const admitted = jsonSchemaBackend.generate(
			requestFor(jsonSchemaBackend, ir, {
				maxNodes: 67,
				maxCollectionItems: 2,
			}),
		) as BackendGeneration;
		expect(admitted.state).toBe("success");
		expect(admitted.files.length).toBeGreaterThan(0);
		const refused = jsonSchemaBackend.generate(
			requestFor(jsonSchemaBackend, ir, limits),
		) as BackendGeneration;
		expect(refused.state).toBe("unavailable");
		expect(refused.files).toEqual([]);
		expect(refused.diagnostics.map((diagnostic) => diagnostic.code)).toEqual([
			code,
		]);
	});

	/** Traces: FR-068-AC-14, FR-068-AC-27. */
	it.each([
		typescriptBackend,
		jsonSchemaBackend,
	])("reports a zero-cap invalid result without files for $identity", (backend) => {
		const ir = minimal().ir;
		ir.types.push(structuredClone(ir.types[0]));
		const result = backend.generate(
			requestFor(backend, ir, { maxDiagnostics: 0 }),
			{ host, format: (text) => text },
		) as BackendGeneration;
		expect(result.state).toBe("invalid");
		expect(result.files).toEqual([]);
		expect(result.diagnostics.map(({ code }) => code)).toEqual([
			"agent-ix.compiler.DIAGNOSTIC_LIMIT_REACHED",
		]);
		expect(
			validatePublished("output-manifest.schema.json", {
				contractVersion: "1.0.0",
				backend: backend.identity,
				...result,
			}),
		).toEqual([]);
	});

	/** Traces: FR-068-AC-27. */
	it("withholds comparison data when any admission stops or drops diagnostics", () => {
		const comparison = loadCase("COMP-001");
		const standalone = loadCase("ALIAS-002");
		const cases = [
			answer(standalone, schemas, { maxNodes: 1 }),
			answer({ ...comparison, base: "minimal-2-0" }, schemas, { maxNodes: 67 }),
			answer({ ...comparison, beforeBase: "minimal-2-0" }, schemas, {
				maxNodes: 67,
			}),
			answer(standalone, schemas, { maxDiagnostics: 0 }),
		];
		for (const result of cases) {
			expect(result).toEqual({
				adapter: "typescript-backend",
				adapterVersion: "1.0.0",
				caseId: result.caseId,
				support: "unavailable",
			});
			expect(validateConformance("adapter-result.schema.json", result)).toEqual(
				[],
			);
		}
		expect(answer(comparison, schemas)).toMatchObject({
			support: "supported",
			resultState: "success",
			classification: "patch",
		});
	});
});
