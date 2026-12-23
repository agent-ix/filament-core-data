import { execFile, execFileSync } from "node:child_process";
import {
	cpSync,
	existsSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	rmSync,
	symlinkSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import type { Program } from "@typespec/compiler";
import { compile, NodeHost, navigateProgram } from "@typespec/compiler";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import { describe, expect, it } from "vitest";
import { readSemanticIr } from "./native-compiler-cli";
import { type Instance, lower } from "./semantic-core-lowerer";
import { readDeclarations } from "./semantic-core-reader";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const packageRoot = resolve(root, "packages/semantic-core");
/**
 * Read rather than hardcoded, so a republish (0.2.0 -> 0.3.0, PLAT-899) does
 * not silently desync this file's literals from the package it tests against
 * — that desync is exactly what made this suite fail the first time semantic-
 * core's version moved.
 */
const semanticCoreVersion = (
	JSON.parse(readFileSync(resolve(packageRoot, "package.json"), "utf8")) as {
		version: string;
	}
).version;
/** The "a model added at a new minor version" test's synthetic next step. */
const nextMinorVersion = (() => {
	const [major, minor] = semanticCoreVersion.split(".").map(Number);
	return `${major}.${minor + 1}.0`;
})();
/**
 * Issue #35 (semantic-core L3 declaration grammar) matrix trace inventory:
 * TC-248, TC-249, TC-250, TC-251, TC-252, TC-253, TC-254, TC-255, TC-256,
 * TC-257, TC-258, TC-259, TC-260, TC-261, TC-262, TC-263, TC-264,
 * TC-266, TC-267, TC-268, TC-269, TC-270, TC-271, TC-272, TC-273,
 * TC-276, TC-277, TC-278, TC-279.
 * TC-274 is a manual inspection of the two doc amendments.
 * Acceptance criteria: FR-031-AC-1..7, FR-032-AC-1..5, FR-033-AC-1..5,
 * FR-034-AC-1..5, NFR-014-AC-1, NFR-014-AC-4..5.
 * Constraints: FR-031-CON-1..2, FR-032-CON-1, FR-033-CON-1..2, FR-034-CON-1.
 */

type JsonObject = Record<string, unknown>;

function object(value: unknown, label: string): JsonObject {
	expect(
		value !== null && typeof value === "object" && !Array.isArray(value),
		label,
	).toBe(true);
	return value as JsonObject;
}

function array(value: unknown, label: string): unknown[] {
	expect(Array.isArray(value), label).toBe(true);
	return value as unknown[];
}

function readPackageJson(path: string): unknown {
	return JSON.parse(readFileSync(resolve(packageRoot, path), "utf8"));
}

describe("semantic-core package inventory (Task-042)", () => {
	/** Traces: TC-254; FR-031-CON-1. */
	it("lives under packages/semantic-core, compiled by the root toolchain", () => {
		expect(existsSync(resolve(packageRoot, "main.tsp"))).toBe(true);
		const manifest = object(readPackageJson("package.json"), "package.json");
		expect(manifest.name).toBe("@agent-ix/semantic-core");
		expect(manifest.tspMain).toBe("main.tsp");
		expect(String(manifest.version)).toMatch(/^\d+\.\d+\.\d+$/);
		// FR-031-CON-1 is about where the grammar lives, not about whether it
		// ships: issue #40 published @agent-ix/semantic-core to npm.ix so the
		// Wave-4 object modules can consume it, so `private` is deliberately
		// absent from the manifest and asserting it would un-publish them.
		expect(manifest.private).toBeUndefined();
		// "Lives under packages/semantic-core/": the entry point and every path
		// the package ships resolve inside the package directory and exist, so
		// moving the grammar (or an emitted artefact) out of it fails here.
		const exportsMap = object(manifest.exports, "exports");
		const rootExport = object(exportsMap["."], 'exports["."]');
		for (const entry of [
			String(manifest.tspMain),
			String(rootExport.typespec),
			...array(manifest.files, "files").map(String),
		]) {
			const target = resolve(packageRoot, entry);
			expect(
				target === packageRoot || target.startsWith(`${packageRoot}/`),
				entry,
			).toBe(true);
			expect(existsSync(target), entry).toBe(true);
		}
		// "Compiled with the root-installed TypeSpec toolchain": the package
		// declares the pinned compiler as a peer of the root devDependency
		// instead of vendoring a second copy of its own.
		const rootManifest = object(
			JSON.parse(readFileSync(resolve(root, "package.json"), "utf8")),
			"root package.json",
		);
		const rootDev = object(
			rootManifest.devDependencies,
			"root devDependencies",
		);
		const peers = object(manifest.peerDependencies, "peerDependencies");
		for (const name of ["@typespec/compiler", "@typespec/json-schema"])
			expect(peers[name], name).toBe(rootDev[name]);
		// The spike has its own packages/semantic-core; it must never import ours.
		let spikeSources = "";
		try {
			spikeSources = execFileSync(
				"git",
				[
					"grep",
					"-l",
					"-e",
					'@agent-ix/semantic-core"',
					"-e",
					"../../packages/semantic-core",
					"--",
					"spikes/",
				],
				{ cwd: root, encoding: "utf8" },
			).trim();
		} catch {
			spikeSources = "";
		}
		expect(spikeSources, "spike imports the production grammar").toBe("");
	});

	/** Traces: TC-276; NFR-014-AC-4. */
	it("configures only the official JSON Schema emitter", () => {
		const config = readFileSync(resolve(packageRoot, "tspconfig.yaml"), "utf8");
		const emitters = [...config.matchAll(/^\s*-\s*"?(@[^"\s]+)"?\s*$/gm)].map(
			(match) => match[1],
		);
		expect(emitters).toEqual(["@typespec/json-schema"]);
		expect(config).toContain("seal-object-schemas: true");
		const manifest = object(readPackageJson("package.json"), "package.json");
		expect(manifest.dependencies ?? {}).toEqual({});
	});
});

type Declared = {
	models: string[];
	unions: string[];
	wireUnions: string[];
	enums: string[];
	scalars: string[];
};

const NAMESPACE = "AgentIx.Semantic.Core";

function fullName(type: unknown): string {
	const parts: string[] = [];
	let cursor = (type as { namespace?: unknown }).namespace as
		| { name?: unknown; namespace?: unknown }
		| undefined;
	while (cursor && typeof cursor.name === "string" && cursor.name.length > 0) {
		parts.unshift(cursor.name);
		cursor = cursor.namespace as typeof cursor;
	}
	return parts.join(".");
}

function declarations(program: Program): Declared {
	const out: Declared = {
		models: [],
		unions: [],
		wireUnions: [],
		enums: [],
		scalars: [],
	};
	const wireUnions = new Set(inventory().wireUnions);
	navigateProgram(program, {
		model(model) {
			if (fullName(model as never) === NAMESPACE && model.name)
				out.models.push(model.name);
		},
		union(union) {
			if (fullName(union as never) === NAMESPACE && union.name)
				(wireUnions.has(union.name) ? out.wireUnions : out.unions).push(
					union.name,
				);
		},
		enum(enumeration) {
			if (fullName(enumeration as never) === NAMESPACE)
				out.enums.push(enumeration.name);
		},
		scalar(scalar) {
			if (fullName(scalar as never) === NAMESPACE)
				out.scalars.push(scalar.name);
		},
	});
	for (const key of Object.keys(out) as (keyof Declared)[])
		out[key] = [...new Set(out[key])].sort();
	return out;
}

async function compileGrammar(
	main = resolve(packageRoot, "main.tsp"),
): Promise<Program> {
	const program = await compile(NodeHost, main, { noEmit: true });
	return program;
}

function inventory(): Declared {
	const raw = object(readPackageJson("inventory.json"), "inventory");
	return {
		models: array(raw.models, "models").map(String).sort(),
		unions: array(raw.unions, "unions").map(String).sort(),
		wireUnions: array(raw.wireUnions, "wireUnions").map(String).sort(),
		enums: array(raw.enums, "enums").map(String).sort(),
		scalars: array(raw.scalars, "scalars").map(String).sort(),
	};
}

async function compileSource(source: string): Promise<Program> {
	const { mkdtempSync, writeFileSync, rmSync } = await import("node:fs");
	const { tmpdir } = await import("node:os");
	const dir = mkdtempSync(resolve(tmpdir(), "semantic-core-mutation-"));
	try {
		writeFileSync(resolve(dir, "main.tsp"), source);
		return await compile(NodeHost, resolve(dir, "main.tsp"), { noEmit: true });
	} finally {
		rmSync(dir, { recursive: true, force: true });
	}
}

function grammarSource(): string {
	return readFileSync(resolve(packageRoot, "main.tsp"), "utf8");
}

describe("FR-031 grammar package (Task-042)", () => {
	/** Traces: TC-248; FR-031-AC-1. */
	it("compiles under the pinned TypeSpec compiler with zero diagnostics", async () => {
		const output = execFileSync(
			"pnpm",
			["exec", "tsp", "compile", "packages/semantic-core", "--no-emit"],
			{ cwd: root, encoding: "utf8" },
		);
		expect(output).toContain("Compilation completed successfully");
		const program = await compileGrammar();
		expect(program.diagnostics.map((d) => d.message)).toEqual([]);
		expect(program.hasError()).toBe(false);
	});

	/** Traces: TC-249, TC-273; FR-031-AC-2, NFR-014-AC-1. */
	it("declares exactly the inventory and rejects Entity or Any", async () => {
		const program = await compileGrammar();
		expect(declarations(program)).toEqual(inventory());
		const withEntity = await compileSource(`${grammarSource()}
model Entity { id: SemanticId; }
`);
		const extra = declarations(withEntity).models.filter(
			(name) => !inventory().models.includes(name),
		);
		expect(
			extra,
			"kernel scope test must name the smuggled declaration",
		).toEqual(["Entity"]);
		const withAny = await compileSource(
			grammarSource().replace("  JsonObject,\n}", "  JsonObject,\n  Any,\n}"),
		);
		let anyMember = false;
		navigateProgram(withAny, {
			enum(enumeration) {
				if (enumeration.name === "KernelScalar")
					anyMember = enumeration.members.has("Any");
			},
		});
		expect(anyMember, "mutation applied").toBe(true);
		expect(declarations(withAny)).toEqual(inventory());
		expect(anyMember && !allowedKernelScalars(withAny)).toBe(true);
	});

	/** Traces: TC-251; FR-031-AC-4. */
	it("keeps EdgeCategory, ConstraintKeyword, and ClauseLanguage equal to the IR schema", async () => {
		const program = await compileGrammar();
		const ir = JSON.parse(
			readFileSync(
				resolve(root, "schema/semantic/v1/semantic-ir.schema.json"),
				"utf8",
			),
		) as JsonObject;
		const defs = object(ir.$defs, "$defs");
		const relationship = object(
			object(object(defs.relationship, "relationship").properties, "props")
				.category,
			"category",
		);
		const keywords = array(object(defs.constraint, "constraint").oneOf, "oneOf")
			.flatMap((variant) =>
				array(
					object(object(object(variant, "v").properties, "p").keyword, "k")
						.enum,
					"enum",
				),
			)
			.map(String)
			.sort();
		const clause = object(
			object(object(defs.clause, "clause").properties, "props").language,
			"language",
		);
		const enums = new Map<string, string[]>();
		let clauseLanguagePattern = "";
		navigateProgram(program, {
			enum(enumeration) {
				if (fullName(enumeration as never) === NAMESPACE)
					enums.set(enumeration.name, [...enumeration.members.keys()].sort());
			},
			scalar(scalar) {
				if (scalar.name === "ClauseLanguage") {
					const pattern = scalar.decorators.find(
						(d) => d.decorator.name === "$pattern",
					);
					clauseLanguagePattern = String(pattern?.args[0]?.jsValue ?? "");
				}
			},
		});
		expect(enums.get("EdgeCategory")).toEqual(
			array(relationship.enum, "categories").map(String).sort(),
		);
		expect(enums.get("ConstraintKeyword")).toEqual(keywords);
		expect(clauseLanguagePattern).toBe(String(clause.pattern));
	});

	/** Traces: TC-252; FR-031-AC-5, FR-031-CON-2. */
	it("types every property except DefaultDecl.value", async () => {
		const program = await compileGrammar();
		const untyped: string[] = [];
		navigateProgram(program, {
			model(model) {
				if (fullName(model as never) !== NAMESPACE) return;
				for (const [name, property] of model.properties) {
					const kind = property.type.kind;
					if (
						kind === "Intrinsic" &&
						(property.type as { name?: string }).name === "unknown"
					)
						untyped.push(`${model.name}.${name}`);
				}
			},
		});
		expect(untyped).toEqual(["DefaultDecl.value"]);
		expect(grammarSource()).not.toMatch(/Record<unknown>/);
	});
});

function allowedKernelScalars(program: Program): boolean {
	const allowed = [
		"UUID",
		"Boolean",
		"Integer",
		"Decimal",
		"String",
		"Timestamp",
		"Duration",
		"Bytes",
		"JsonObject",
	];
	let ok = true;
	navigateProgram(program, {
		enum(enumeration) {
			if (enumeration.name === "KernelScalar")
				ok = [...enumeration.members.keys()].every((member) =>
					allowed.includes(member),
				);
		},
	});
	return ok;
}

const schemaDir = resolve(packageRoot, "generated/json-schema");
const fixtureDir = resolve(root, "fixtures/semantic-core");

function readFixture(path: string): unknown {
	return JSON.parse(readFileSync(resolve(fixtureDir, path), "utf8"));
}

function emittedSchemas(): Map<string, JsonObject> {
	return new Map(
		readdirSync(schemaDir)
			.filter((name) => name.endsWith(".json"))
			.sort()
			.map((name) => [
				name.replace(/\.json$/, ""),
				JSON.parse(
					readFileSync(resolve(schemaDir, name), "utf8"),
				) as JsonObject,
			]),
	);
}

/**
 * The annotation keywords the emitted schemas carry themselves.
 *
 * `x-agent-ix-semantic-id` was added to every emitted document by FR-137, which
 * made kernel identity observable in the schema. It annotates; it constrains
 * nothing, so it is declared with no schema of its own. Ajv's `strict: true`
 * rejects a keyword it has never been told about, and these instances were
 * never told, so every validation through them has failed since (#226).
 *
 * Declared rather than switching strict mode off: an undeclared keyword
 * elsewhere is still a typo worth failing on.
 */
function declareAnnotations(ajv: Ajv2020): void {
	ajv.addKeyword({
		keyword: "x-agent-ix-semantic-id",
		metaSchema: { type: "string" },
	});
}

function grammarAjv(): Ajv2020 {
	const ajv = new Ajv2020({
		allErrors: true,
		strict: true,
		strictRequired: false,
	});
	addFormats(ajv);
	declareAnnotations(ajv);
	for (const schema of emittedSchemas().values()) ajv.addSchema(schema);
	return ajv;
}

function validatesModel(ajv: Ajv2020, model: string, value: unknown): boolean {
	const validate = ajv.getSchema(
		`https://schemas.agent-ix.org/semantic-core/${semanticCoreVersion}/${model}.json`,
	);
	if (!validate) throw new Error(`no emitted schema for ${model}`);
	return validate(value) as boolean;
}

function fieldDecls(): JsonObject {
	return object(
		readFixture("positive/config-version-field-decls.json"),
		"FR-006 declarations",
	);
}

describe("FR-033 JSON Schema projection and fixtures (Task-043)", () => {
	/** Traces: TC-261; FR-033-AC-1. */
	it("emits one absolute-$id schema per inventory declaration", () => {
		const schemas = emittedSchemas();
		const expected = [
			...inventory().models,
			...inventory().unions,
			...inventory().wireUnions,
			...inventory().enums,
			...inventory().scalars,
		].sort();
		expect([...schemas.keys()].sort()).toEqual(expected);
		for (const [name, schema] of schemas) {
			expect(schema.$id, name).toBe(
				`https://schemas.agent-ix.org/semantic-core/${semanticCoreVersion}/${name}.json`,
			);
			expect(schema["x-agent-ix-semantic-id"], name).toBe(
				`ix://agent-ix/semantic-core/${name}`,
			);
			if (schema.type === "object") {
				const sealed =
					JSON.stringify(schema.unevaluatedProperties) === '{"not":{}}' ||
					schema.additionalProperties === false;
				expect(sealed, `${name} sealed`).toBe(true);
			}
		}
	});

	/** Traces: TC-262; FR-033-AC-2, US-007-EX-1. */
	it("validates every FR-006 FieldDecl against FieldDecl.json under Ajv strict mode", () => {
		const ajv = grammarAjv();
		const fields = array(fieldDecls().fields, "fields");
		expect(fields.length).toBe(6);
		for (const field of fields)
			expect(
				validatesModel(ajv, "FieldDecl", field),
				JSON.stringify(ajv.errors),
			).toBe(true);
		for (const relation of array(fieldDecls().relations, "relations"))
			expect(
				validatesModel(ajv, "RelationDecl", relation),
				JSON.stringify(ajv.errors),
			).toBe(true);
		for (const clause of array(fieldDecls().clauses, "clauses"))
			expect(
				validatesModel(ajv, "ClauseRef", clause),
				JSON.stringify(ajv.errors),
			).toBe(true);
	});

	/** Traces: TC-1812; FR-031-AC-9. */
	it("accepts kebab enum values and rejects malformed enum names", () => {
		const ajv = grammarAjv();
		for (const value of ["invalid-syntax", "unknown_required-feature", "a1"]) {
			expect(
				validatesModel(ajv, "EnumValue", { value }),
				`${value}: ${JSON.stringify(ajv.errors)}`,
			).toBe(true);
		}
		for (const value of ["1invalid", "-invalid", "invalid-", "invalid--syntax"])
			expect(validatesModel(ajv, "EnumValue", { value }), value).toBe(false);
	});

	/** Traces: TC-2634; FR-031-AC-13. */
	it("bounds every component of Rfc3339Instant", () => {
		const ajv = grammarAjv();
		for (const value of [
			"2026-11-01T00:00:00Z",
			"2026-12-31T23:59:59+23:59",
			"2026-11-01T09:30:00-07:00",
			"2026-11-01T00:00:00.1Z",
			"2026-11-01T00:00:00.1234567890123Z",
			"2016-12-31T23:59:60Z",
			// Components are bounded one by one, so the calendar is not checked.
			"2026-02-30T00:00:00Z",
		])
			expect(validatesModel(ajv, "Rfc3339Instant", value), value).toBe(true);
		for (const value of [
			"2026-00-01T00:00:00Z",
			"2026-13-01T00:00:00Z",
			"2026-11-00T00:00:00Z",
			"2026-11-32T00:00:00Z",
			"2026-11-01T24:00:00Z",
			"2026-11-01T00:60:00Z",
			"2026-11-01T00:00:61Z",
			"2026-11-01T00:00:00+24:00",
			"2026-11-01T00:00:00+00:60",
			"2026-11-01T00:00:00",
			"2026-11-01T00:00Z",
			"2026-11-01T00:00:00.Z",
			"2026-11-01 00:00:00Z",
			"2026-11-01t00:00:00Z",
			"2026-11-01T00:00:00z",
			"2026-11-01",
			" 2026-11-01T00:00:00Z",
			"2026-11-01T00:00:00Z.",
			"",
			1793491200,
			null,
		])
			expect(
				validatesModel(ajv, "Rfc3339Instant", value),
				JSON.stringify(value),
			).toBe(false);
	});

	/** Traces: TC-2634; FR-031-AC-13. */
	it("lets an importing module type a property as Rfc3339Instant", () => {
		const cache = resolve(root, "node_modules/.cache");
		mkdirSync(cache, { recursive: true });
		const dir = mkdtempSync(resolve(cache, "semantic-core-import-"));
		try {
			writeFileSync(
				resolve(dir, "main.tsp"),
				`import "@typespec/json-schema";
import "${resolve(packageRoot, "main.tsp")}";

using AgentIx.Semantic.Core;

@TypeSpec.JsonSchema.jsonSchema("https://example.org/module/")
namespace Example;

model Grant {
  revokedAt: Rfc3339Instant;
}
`,
			);
			const out = resolve(dir, "out");
			execFileSync(
				"pnpm",
				[
					"exec",
					"tsp",
					"compile",
					dir,
					"--emit",
					"@typespec/json-schema",
					"--option",
					"@typespec/json-schema.file-type=json",
					"--option",
					`@typespec/json-schema.emitter-output-dir=${out}`,
				],
				{ cwd: root, stdio: "pipe" },
			);
			const grant = object(
				JSON.parse(readFileSync(resolve(out, "Grant.json"), "utf8")),
				"Grant",
			);
			const id = `https://schemas.agent-ix.org/semantic-core/${semanticCoreVersion}/Rfc3339Instant.json`;
			expect(object(grant.properties, "properties").revokedAt).toEqual({
				$ref: id,
			});
			const ajv = grammarAjv();
			const validate = ajv.compile(grant);
			expect(validate({ revokedAt: "2026-11-01T00:00:00Z" })).toBe(true);
			expect(validate({ revokedAt: "2026-13-01T00:00:00Z" })).toBe(false);
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});

	/** Traces: TC-263, TC-250; FR-033-AC-3, FR-031-AC-3. */
	it("rejects every negative shape fixture at its model schema, at least one per grammar model", () => {
		const ajv = grammarAjv();
		const covered = new Set<string>();
		for (const name of readdirSync(resolve(fixtureDir, "negative"))
			.filter((n) => n.endsWith(".json"))
			.sort()) {
			const entry = object(readFixture(`negative/${name}`), name);
			const model = String(entry.model);
			expect(
				validatesModel(ajv, model, entry.value),
				`${name}: ${String(entry.reason)}`,
			).toBe(false);
			covered.add(model);
		}
		for (const model of [
			...inventory().models,
			...inventory().unions,
			...inventory().wireUnions,
			...inventory().enums,
			...inventory().scalars,
		])
			expect(covered, `negative fixture for ${model}`).toContain(model);
		expect(
			validatesModel(ajv, "ConstraintDecl", { keyword: "mnimum", value: 1 }),
			"twelfth keyword",
		).toBe(false);
		expect(
			validatesModel(ajv, "ConstraintDecl", {
				kind: "MinConstraint",
				value: {
					keyword: "min",
					value: { kind: "number", value: 1 },
				},
			}),
		).toBe(true);
	});

	/** Trace: FR-033-AC-4, FR-033-CON-1. TC-264. */
	it("regenerates byte-identically while a parallel check detects a changed scratch byte", async () => {
		const scratch = mkdtempSync(resolve(tmpdir(), "semantic-core-check-"));
		try {
			// The generator resolves its output relative to its own script.
			const copy = resolve(scratch, "packages/semantic-core");
			cpSync(packageRoot, copy, { recursive: true });
			for (const name of ["package.json", "biome.json", ".gitignore"])
				cpSync(resolve(root, name), resolve(scratch, name));
			symlinkSync(
				resolve(root, "node_modules"),
				resolve(scratch, "node_modules"),
				"junction",
			);

			const source = resolve(schemaDir, "EnumValue.json");
			const original = readFileSync(source, "utf8");
			writeFileSync(
				resolve(copy, "generated/json-schema/EnumValue.json"),
				`${original} `,
			);
			const check = promisify(execFile);
			const args = ["packages/semantic-core/scripts/generate.mjs", "--check"];
			const [clean, changed] = await Promise.allSettled([
				check(process.execPath, args, { cwd: root }),
				check(process.execPath, args, { cwd: scratch }),
			]);
			expect(clean).toMatchObject({
				status: "fulfilled",
				value: { stdout: expect.stringContaining("up to date") },
			});
			expect(changed).toMatchObject({
				status: "rejected",
				reason: {
					code: 1,
					stderr: `semantic-core projection differs from the committed output:\n  ${relative(root, source)}\n`,
				},
			});
			expect(readFileSync(source, "utf8")).toBe(original);
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	}, 30_000);

	/** Traces: TC-266; FR-033-CON-2. */
	it("isolates the #31 normalization to one function and one call", () => {
		const script = readFileSync(
			resolve(packageRoot, "scripts/generate.mjs"),
			"utf8",
		);
		expect(script.match(/function normalize\(/g)?.length).toBe(1);
		expect(
			script.match(/(?<!function )normalize\(files, base\)/g)?.length,
		).toBe(1);
	});

	/** Traces: TC-259; FR-032-AC-5. */
	it("uses only kernel scalars and semantic references in the FR-006 declaration set", () => {
		const allowed = new Set([
			"UUID",
			"Integer",
			"String",
			"Timestamp",
			"JsonObject",
		]);
		for (const field of array(fieldDecls().fields, "fields").map((value) =>
			object(value, "field"),
		)) {
			const target = String(
				object(object(field.type, "type").target, "target").value,
			);
			expect(allowed.has(target) || target.startsWith("ix://"), target).toBe(
				true,
			);
		}
	});

	/** Traces: TC-253; FR-031-AC-6. */
	it("keeps prior emitted files byte-identical when a model is added at a new minor version", () => {
		const cache = resolve(root, "node_modules/.cache");
		mkdirSync(cache, { recursive: true });
		const dir = mkdtempSync(resolve(cache, "semantic-core-additive-"));
		try {
			cpSync(packageRoot, dir, {
				recursive: true,
				filter: (source) => !source.includes("/generated"),
			});
			const manifest = object(
				JSON.parse(readFileSync(resolve(dir, "package.json"), "utf8")),
				"manifest",
			);
			manifest.version = nextMinorVersion;
			writeFileSync(
				resolve(dir, "package.json"),
				`${JSON.stringify(manifest, null, "\t")}\n`,
			);
			const source = readFileSync(resolve(dir, "main.tsp"), "utf8")
				.replace(
					`semantic-core/${semanticCoreVersion}/`,
					`semantic-core/${nextMinorVersion}/`,
				)
				.concat(
					"\n/** Added at 0.3.0. */\nmodel AddedDecl {\n  name: Identifier;\n}\n",
				);
			writeFileSync(resolve(dir, "main.tsp"), source);
			const scratch = resolve(dir, "out");
			execFileSync(
				"pnpm",
				[
					"exec",
					"tsp",
					"compile",
					dir,
					"--option",
					`@typespec/json-schema.emitter-output-dir=${scratch}`,
				],
				{ cwd: root, stdio: "pipe" },
			);
			const before = emittedSchemas();
			const afterNames = readdirSync(scratch)
				.filter((n) => n.endsWith(".json"))
				.map((n) => n.replace(/\.json$/, ""))
				.sort();
			expect(afterNames).toEqual([...before.keys(), "AddedDecl"].sort());
			for (const [name, schema] of before) {
				const after = JSON.parse(
					readFileSync(resolve(scratch, `${name}.json`), "utf8").replaceAll(
						`semantic-core/${nextMinorVersion}/`,
						`semantic-core/${semanticCoreVersion}/`,
					),
				);
				// `x-agent-ix-semantic-id` is not the emitter's. FR-137 has
				// `scripts/generate.mjs` add it after `tsp compile` returns,
				// deterministically from the file's own name. This case drives the
				// emitter directly, so the committed side carries the annotation and
				// the scratch side never can — which made every comparison here fail,
				// at whichever name sorted first (#226).
				//
				// Asserted rather than ignored: the annotation still has to be exactly
				// the identity the generator mints, and the emitter's own output is
				// then compared on equal terms.
				const { "x-agent-ix-semantic-id": semanticId, ...emitted } = schema;
				expect(semanticId, name).toBe(`ix://agent-ix/semantic-core/${name}`);
				expect(after, name).toEqual(emitted);
			}
		} finally {
			rmSync(dir, { recursive: true, force: true });
		}
	});
});

describe("FR-032 kernel scalar table and FR-031 grammar reader (Task-044)", () => {
	function scalarTable(): JsonObject {
		return object(
			object(readPackageJson("kernel-scalars.json"), "table").scalars,
			"scalars",
		);
	}

	/** Traces: TC-255, TC-257; FR-032-AC-1, FR-032-AC-3. */
	it("records one representation per KernelScalar member mapped into the IR scalar set, with JsonObject as any", () => {
		const table = scalarTable();
		expect(Object.keys(table).sort()).toEqual([
			"Boolean",
			"Bytes",
			"Decimal",
			"Duration",
			"Float32",
			"Float64",
			"Integer",
			"JsonObject",
			"String",
			"Timestamp",
			"UUID",
		]);
		const irScalars = new Set([
			"boolean",
			"integer",
			"decimal",
			"float32",
			"float64",
			"number",
			"string",
			"bytes",
			"date",
			"datetime",
			"duration",
			"uuid",
		]);
		for (const [name, raw] of Object.entries(table)) {
			const entry = object(raw, name);
			if (name === "JsonObject") expect(entry.irScalar).toBe("any");
			else expect(irScalars.has(String(entry.irScalar)), name).toBe(true);
			expect(typeof entry.unitAllowed).toBe("boolean");
		}
		expect(
			Object.entries(table)
				.filter(([, e]) => object(e, "e").unitAllowed === true)
				.map(([n]) => n)
				.sort(),
		).toEqual(["Decimal", "Duration", "Integer", "Timestamp"]);
	});

	/** Traces: TC-256; FR-032-AC-2. */
	it("rejects Decimal without a policy and a policy on a non-Decimal target", () => {
		for (const id of ["decimal-without-policy", "decimal-on-string"])
			expectRuleFailure(id);
	});

	/** Traces: TC-258; FR-032-AC-4, US-007-EX-3. */
	it("fails the inventory test when Any is added to KernelScalar", async () => {
		const mutated = await compileSource(
			grammarSource().replace("  JsonObject,\n}", "  JsonObject,\n  Any,\n}"),
		);
		expect(allowedKernelScalars(mutated)).toBe(false);
	});

	/** Traces: TC-260; FR-032-CON-1. */
	it("classifies kernel-scalar member changes in the compatibility corpus", () => {
		const cases = array(
			JSON.parse(
				readFileSync(
					resolve(root, "fixtures/semantic/v1/compatibility/cases.json"),
					"utf8",
				),
			),
			"cases",
		).map((v) => object(v, "case"));
		const byId = new Map(cases.map((entry) => [String(entry.id), entry]));
		expect(byId.get("kernel-scalar-member-added")?.expected).toBe("additive");
		expect(byId.get("kernel-scalar-member-removed")?.expected).toBe("breaking");
		expect(byId.get("kernel-scalar-re-represented")?.expected).toBe("breaking");
		for (const id of [
			"kernel-scalar-member-added",
			"kernel-scalar-member-removed",
			"kernel-scalar-re-represented",
		])
			expect(byId.get(id)?.key).toBe("member");
	});

	/** Traces: TC-277; FR-031-AC-7, US-007-EX-4. */
	it("rejects every reader-rule negative at its locus and reads the FR-006 set clean", () => {
		expect(readDeclarations(fieldDecls())).toEqual([]);
		const cases = array(
			readFixture("negative/rules/cases.json"),
			"rule cases",
		).map((v) => object(v, "case"));
		// 13, not 14: "flags-on-single" was deleted along with
		// FLAGS_ON_NON_COLLECTION (owner ruling 2026-09-19T15:39:32Z on
		// FCD #199, superseding R2 of the #199/#200 review round).
		expect(cases.length).toBeGreaterThanOrEqual(13);
		for (const entry of cases) expectRuleFailure(String(entry.id));
	});
});

function expectRuleFailure(id: string): void {
	const entry = array(readFixture("negative/rules/cases.json"), "rule cases")
		.map((v) => object(v, "case"))
		.find((v) => v.id === id);
	if (!entry) throw new Error(`rule case is not recorded: ${id}`);
	const diagnostics = readDeclarations(entry.declarations);
	const hit = diagnostics.find((d) => d.code === entry.code);
	expect(hit, `${id}: ${JSON.stringify(diagnostics)}`).toBeDefined();
	expect(hit?.path, `${id} locus`).toBe(entry.path);
}

describe("FR-034 lowering table, reference lowerer, and lowered fixture (Task-045)", () => {
	const loweredPath = resolve(
		fixtureDir,
		"positive/config-version-lowered.json",
	);
	const irAjv = (() => {
		const ajv = new Ajv2020({
			allErrors: true,
			strict: true,
			strictRequired: false,
		});
		addFormats(ajv);
		declareAnnotations(ajv);
		const dir = resolve(root, "schema/semantic/v1");
		for (const name of readdirSync(dir).filter((n) =>
			n.endsWith(".schema.json"),
		))
			ajv.addSchema(JSON.parse(readFileSync(resolve(dir, name), "utf8")));
		return ajv;
	})();

	function loweredFromFixture(): JsonObject {
		const bytes = readFileSync(
			resolve(fixtureDir, "positive/config-version-field-decls.json"),
			"utf8",
		);
		return lower(JSON.parse(bytes) as Instance);
	}

	function committedLowered(): JsonObject {
		if (process.env.SEMANTIC_CORE_WRITE_LOWERED === "1") {
			const unformatted = `${JSON.stringify(loweredFromFixture(), null, "\t")}\n`;
			writeFileSync(
				loweredPath,
				execFileSync(
					resolve(root, "node_modules/.bin/biome"),
					["format", "--stdin-file-path", loweredPath],
					{ cwd: root, encoding: "utf8", input: unformatted },
				),
			);
		}
		return object(
			JSON.parse(readFileSync(loweredPath, "utf8")),
			"lowered fixture",
		);
	}

	function lowerRows(): JsonObject[] {
		return array(
			object(readPackageJson("lowering.json"), "lowering").rows,
			"rows",
		).map((v) => object(v, "row"));
	}

	/** Traces: TC-267, TC-272; FR-034-AC-1, FR-034-CON-1. */
	it("covers every grammar-model property with a loss-free row and fails the gate on a loss row", async () => {
		const rows = lowerRows();
		for (const row of rows)
			expect(row.loss, `${String(row.model)}.${String(row.property)}`).toBe(
				"none",
			);
		const program = await compileGrammar();
		const covered = new Set(
			rows.map((row) => `${String(row.model)}.${String(row.property)}`),
		);
		const missing: string[] = [];
		navigateProgram(program, {
			model(model) {
				if (fullName(model as never) !== NAMESPACE || !model.name) return;
				for (const name of model.properties.keys())
					if (!covered.has(`${model.name}.${name}`))
						missing.push(`${model.name}.${name}`);
			},
		});
		expect(missing).toEqual([]);
		const wireRows = [
			"TypeRef.target",
			"FieldDecl.constraints",
			"MinConstraint.value",
			"MaxConstraint.value",
			"ExclusiveMinConstraint.value",
			"ExclusiveMaxConstraint.value",
			"EnumValuesConstraint.values",
		];
		for (const key of wireRows) {
			const row = rows.find(
				(entry) => `${String(entry.model)}.${String(entry.property)}` === key,
			);
			for (const word of ["kind", "value", "unwrap"])
				expect(String(row?.note), `${key} ${word}`).toContain(word);
		}
		for (const row of rows)
			expect(inventory().wireUnions, String(row.model)).not.toContain(
				String(row.model),
			);
		const gate = (table: JsonObject[]) =>
			table.every((row) => row.loss === "none");
		expect(
			gate([...rows, { model: "TypeRef", property: "unit", loss: "dropped" }]),
			"loss row fails the gate",
		).toBe(false);
	});

	/** Traces: TC-268; FR-034-AC-2. */
	it("mints identities, origins, kernel definitions, and the alias-per-constrained-field on the FR-006 set", () => {
		const document = loweredFromFixture();
		expect(document).toEqual(committedLowered());
		const types = array(document.types, "types").map((v) => object(v, "type"));
		const byName = new Map(
			types.map((type) => [String(type.displayName), type]),
		);
		expect([...byName.keys()].sort()).toEqual([
			"ConfigVersion",
			"ConfigVersionVersionNumber",
			"Integer",
			"JsonObject",
			"String",
			"Timestamp",
			"UUID",
		]);
		expect(byName.get("ConfigVersion")?.identity).toBe(
			"ix://agent-ix/config-service/ConfigVersion",
		);
		const alias = object(byName.get("ConfigVersionVersionNumber"), "alias");
		expect(alias.kind).toBe("alias");
		expect(alias.target).toBe("ix://agent-ix/config-service/Integer");
		const constraint = object(
			array(alias.constraints, "constraints")[0],
			"constraint",
		);
		expect(constraint).toMatchObject({
			keyword: "min",
			operands: { value: "1" },
			appliesTo: alias.identity,
			diagnosticCode: "agent-ix.config-service.CONFIGVERSION_VERSIONNUMBER_MIN",
		});
		const kernel = object(byName.get("UUID"), "UUID");
		expect(array(kernel.extensions, "ext")[0]).toMatchObject({
			identity: "ix://agent-ix/semantic-core/ext/kernel-scalar",
			payload: { name: "UUID" },
		});
		expect(object(byName.get("JsonObject"), "JsonObject")).toMatchObject({
			kind: "record",
			fields: [],
			unknownPolicy: "preserve",
		});
		const entity = object(byName.get("ConfigVersion"), "entity");
		const id = object(array(entity.fields, "fields")[0], "id");
		expect(id.identity).toBe("ix://agent-ix/config-service/ConfigVersion/id");
		expect(
			array(id.extensions, "ext").map((e) => object(e, "e").identity),
		).toContain("ix://agent-ix/semantic-core/ext/identity");
		expect(object(id.origin, "origin")).toHaveProperty("source");
		const clause = object(array(entity.clauses, "clauses")[0], "clause");
		expect(String(clause.text)).toContain("@pre");
	});

	/** Traces: TC-268; FR-034-AC-2 (enum kind: EnumValue.doc lands on the enum definition). */
	it("lowers an enum-kind instance with documented values onto the enum definition", () => {
		const instance: Instance = {
			name: "Status",
			kind: "enum",
			package: "agent-ix/config-service",
			sourceLocus: {
				sourceIdentity: "ix://agent-ix/config-service/spec",
				path: "spec/functional/FR-009-status.md",
				startLine: 1,
				startColumn: 1,
			},
			enumValues: [
				{ value: "draft", doc: "Not yet published." },
				{ value: "final" },
			],
		};
		expect(readDeclarations(instance)).toEqual([]);
		const document = lower(instance);
		const validate = irAjv.getSchema(
			"https://schemas.agent-ix.org/filament-core-data/v1/semantic-ir.schema.json",
		);
		expect(validate?.(document), JSON.stringify(validate?.errors)).toBe(true);
		expect(readSemanticIr(document)).toEqual([]);
		const status = object(
			array(document.types, "types")
				.map((v) => object(v, "type"))
				.find((t) => t.displayName === "Status"),
			"Status",
		);
		expect(status.kind).toBe("enum");
		expect(
			array(status.variants, "variants").map((v) => object(v, "v").name),
		).toEqual(["draft", "final"]);
		expect(array(status.extensions, "ext")).toEqual([
			expect.objectContaining({
				identity: "ix://agent-ix/semantic-core/ext/doc",
				payload: { value: "draft", text: "Not yet published." },
			}),
		]);
		for (const variant of array(status.variants, "variants"))
			expect(object(variant, "v")).not.toHaveProperty("extensions");
	});

	/** Traces: TC-279; FR-034-AC-2. */
	it("validates the lowered document as 2.0.0 and reads it clean with the Rust IR reader", () => {
		const document = committedLowered();
		const validate = irAjv.getSchema(
			"https://schemas.agent-ix.org/filament-core-data/v1/semantic-ir.schema.json",
		);
		expect(validate?.(document), JSON.stringify(validate?.errors)).toBe(true);
		// The relationship target ConfigOverlay lives in another package, whose
		// exports this single-document read is not given.
		expect(readSemanticIr(document)).toEqual([
			{
				code: "agent-ix.semantic-ir.UNRESOLVED_RELATIONSHIP_TARGET",
				path: "types.6.relationships.0.targetEnd.type",
				message: expect.any(String),
			},
		]);
	});

	/** Traces: TC-269; FR-034-AC-3. */
	it("matches the issue #34 ConfigVersion fixture structurally, ignoring minted identities and semantic-core extensions", () => {
		const reference = object(
			JSON.parse(
				readFileSync(
					resolve(root, "fixtures/semantic/v1/positive/config-version-v2.json"),
					"utf8",
				),
			),
			"reference",
		);
		const shape = (document: JsonObject) => {
			const types = array(document.types, "types").map((v) =>
				object(v, "type"),
			);
			const entity = object(
				types.find((t) => t.displayName === "ConfigVersion"),
				"ConfigVersion",
			);
			const nameOf = (identity: unknown) => String(identity).split("/").pop();
			return {
				fields: array(entity.fields, "fields").map((f) => {
					const field = object(f, "field");
					return {
						name: field.name,
						multiplicity: field.multiplicity,
						unit: field.unit ?? null,
						nullable: field.nullable,
					};
				}),
				relationships: array(entity.relationships, "rels").map((r) => {
					const rel = object(r, "rel");
					const sourceEnd = object(rel.sourceEnd, "sourceEnd");
					const targetEnd = object(rel.targetEnd, "targetEnd");
					return {
						verb: sourceEnd.role,
						category: rel.category,
						target: nameOf(targetEnd.type),
						multiplicity: targetEnd.multiplicity,
					};
				}),
				constraints: types
					.flatMap((t) =>
						array(t.constraints, "c").map((c) => {
							const constraint = object(c, "c");
							return {
								keyword: constraint.keyword,
								operands: constraint.operands,
							};
						}),
					)
					.sort((a, b) => String(a.keyword).localeCompare(String(b.keyword))),
				clauses: array(entity.clauses, "clauses").map((c) => {
					const clause = object(c, "clause");
					return {
						language: clause.language,
						clauseId: clause.clauseId,
						text: clause.text,
					};
				}),
			};
		};
		expect(shape(committedLowered())).toEqual(shape(reference));
	});

	/** Traces: TC-270; FR-034-AC-4. */
	it("accepts UCUM-charset unit symbols and rejects whitespace, empty, and non-ASCII", () => {
		const ajv = grammarAjv();
		for (const unit of ["kg", "m/s", "ms", "10*3.m"])
			expect(validatesModel(ajv, "UnitSymbol", unit), unit).toBe(true);
		for (const unit of ["", "k g", "kg²"])
			expect(
				validatesModel(ajv, "UnitSymbol", unit),
				JSON.stringify(unit),
			).toBe(false);
	});

	/** Traces: TC-271; FR-034-AC-5, US-007-EX-2. */
	it("lowers a Decimal field with the decimal member and no loss", () => {
		const instance = JSON.parse(
			readFileSync(
				resolve(fixtureDir, "positive/config-version-field-decls.json"),
				"utf8",
			),
		) as Instance;
		(instance.fields as JsonObject[]).push({
			name: "price",
			type: {
				target: { kind: "KernelScalar", value: "Decimal" },
				multiplicity: { lower: 1, upper: 1, ordered: false, unique: false },
				decimal: { precision: 10, scale: 2 },
				unit: "USD",
			},
		});
		expect(readDeclarations(instance)).toEqual([]);
		const document = lower(instance);
		const entity = object(
			array(document.types, "types")
				.map((v) => object(v, "type"))
				.find((t) => t.displayName === "ConfigVersion"),
			"entity",
		);
		const price = object(
			array(entity.fields, "fields").find(
				(f) => object(f, "f").name === "price",
			),
			"price",
		);
		expect(price.typeRef).toBe("ix://agent-ix/config-service/Decimal");
		expect(price.unit).toBe("USD");
		expect(price.decimal).toEqual({ precision: 10, scale: 2 });
		expect(
			array(price.extensions, "ext").map((e) => object(e, "e").identity),
		).not.toContain("ix://agent-ix/semantic-core/ext/decimal");
		expect(
			lowerRows().find((r) => r.model === "TypeRef" && r.property === "decimal")
				?.loss,
		).toBe("none");
	});

	/** Traces: TC-271; FR-034-AC-5. */
	it("reads the lowered Decimal field clean with the Rust IR reader", () => {
		const instance = JSON.parse(
			readFileSync(
				resolve(fixtureDir, "positive/config-version-field-decls.json"),
				"utf8",
			),
		) as Instance;
		(instance.fields as JsonObject[]).push({
			name: "price",
			type: {
				target: { kind: "KernelScalar", value: "Decimal" },
				multiplicity: { lower: 1, upper: 1, ordered: false, unique: false },
				decimal: { precision: 10, scale: 2 },
				unit: "USD",
			},
		});
		expect(readDeclarations(instance)).toEqual([]);
		const document = lower(instance);
		expect(
			readSemanticIr(document).filter(
				(d) => d.code !== "agent-ix.semantic-ir.UNRESOLVED_RELATIONSHIP_TARGET",
			),
		).toEqual([]);
	});
});
