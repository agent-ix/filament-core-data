import { execFileSync } from "node:child_process";
import {
	cpSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	rmSync,
	statSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { gunzipSync } from "node:zlib";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import { describe, expect, it } from "vitest";
import {
	admitIr,
	SCHEMA_FILES,
} from "../src/compiler/backends/typescript-v1/admit.mjs";
import {
	CanonicalError,
	canonicalize as canonicalizeForTarget,
	IDENTITY_SET_PATHS,
	normalizeIr as normalizeIrForFingerprint,
	normalizeIrForTarget,
} from "../src/compiler/backends/typescript-v1/canonical.mjs";
import {
	classifySurface,
	VARIANT_ADDITION_POLICIES,
	VARIANT_ADDITION_POLICY,
} from "../src/compiler/backends/typescript-v1/classify.mjs";
import { typescriptBackend } from "../src/compiler/backends/typescript-v1/index.mjs";
import { auditRenderedNodes } from "../src/compiler/backends/typescript-v1/metadata.mjs";
import { buildModel } from "../src/compiler/backends/typescript-v1/model.mjs";
import { reachableSymbols } from "../src/compiler/backends/typescript-v1/package-layout.mjs";
import { createHost } from "../src/compiler/host.mjs";

const normalizedSetBytes = (document: unknown) =>
	canonicalizeForTarget(normalizeIrForFingerprint(document), { sets: true });

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const fixture = resolve(root, "test/fixtures/backends/typescript");
const expected = resolve(fixture, "expected");
const tsc = resolve(root, "node_modules/.bin/tsc");
const generator = resolve(root, "src/compiler/legacy-cli.mjs");
const fixtureIr = resolve(fixture, "input/semantic-ir.json");
const instances = resolve(fixture, "instances");
const admissionSchemas = SCHEMA_FILES.map((path) =>
	JSON.parse(readFileSync(resolve(root, path), "utf8")),
);
const SLASH = "/";
// Built rather than written as a literal: a regex literal carrying a double
// quote defeats the trace binder's TypeScript brace scanner, and an unreadable
// file binds no row at all.
const RELATIVE_IMPORT = /from "([^"]+)"/g;
const IDENTITY_PREFIX = ["ix:", SLASH, SLASH].join("");
/** Tar bytes with the five intentionally nondeterministic header members zeroed. */
function normalizeTarMetadata(tarball: Buffer): Buffer {
	const tar = Buffer.from(gunzipSync(tarball));
	for (let offset = 0; offset + 512 <= tar.length; offset += 512) {
		if (tar.subarray(offset, offset + 512).every((byte) => byte === 0)) break;
		for (const [start, end] of [
			[108, 116],
			[116, 124],
			[136, 148],
			[265, 297],
			[297, 329],
		])
			tar.fill(0, offset + start, offset + end);
		const size =
			Number.parseInt(
				tar
					.subarray(offset + 124, offset + 136)
					.toString("ascii")
					.replace(/\0.*$/, "")
					.trim(),
				8,
			) || 0;
		offset += Math.ceil(size / 512) * 512;
	}
	return tar;
}

function runTsc(...args: string[]): string {
	try {
		return execFileSync(tsc, args, {
			cwd: root,
			encoding: "utf8",
			stdio: "pipe",
		});
	} catch (error) {
		const failed = error as { stdout?: Buffer; stderr?: Buffer };
		return `${failed.stdout?.toString() ?? ""}${failed.stderr?.toString() ?? ""}`;
	}
}

function fixtureFiles(directory: string): { path: string; text: string }[] {
	const files: { path: string; text: string }[] = [];
	for (const entry of readdirSync(directory)) {
		const path = resolve(directory, entry);
		if (statSync(path).isDirectory()) {
			files.push(...fixtureFiles(path));
			continue;
		}
		files.push({
			path: relative(directory, path),
			text: readFileSync(path, "utf8"),
		});
	}
	return files;
}

function generatedFiles(directory: string): { path: string; text: string }[] {
	const files: { path: string; text: string }[] = [];
	for (const entry of readdirSync(directory)) {
		const path = resolve(directory, entry);
		if (statSync(path).isDirectory()) {
			files.push(...generatedFiles(path));
			continue;
		}
		files.push({
			path: relative(directory, path),
			text: readFileSync(path, "utf8"),
		});
	}
	return files.sort((left, right) => left.path.localeCompare(right.path));
}

function generateSnapshot(cwd: string, output: string, locale: string) {
	execFileSync(
		process.execPath,
		[
			generator,
			"generate",
			"--ir",
			fixtureIr,
			"--target",
			"typescript",
			"--out-root",
			output,
			"--manifest",
			resolve(output, "output-manifest.json"),
		],
		{ cwd, env: { ...process.env, LC_ALL: locale }, stdio: "pipe" },
	);
	return generatedFiles(output);
}

type InstanceCase = {
	readonly id: string;
	readonly type: string;
	readonly payload?: unknown;
	readonly expect: "accept" | "reject";
	readonly pointer?: string;
	readonly code?: string;
	readonly construct?: string;
	readonly constructArgs?: Record<string, unknown>;
	readonly differential?: "exempt";
	readonly differentialReason?: string;
};

type InstanceCorpus = {
	readonly ir: string;
	readonly cases: readonly InstanceCase[];
};

function instancePayload(row: InstanceCase): unknown {
	const payload = structuredClone(row.payload === undefined ? {} : row.payload);
	if (row.construct === undefined) return payload;
	if (payload === null || Array.isArray(payload) || typeof payload !== "object")
		throw new Error(`${row.id}: constructed payload must be an object`);
	const value = payload as Record<string, unknown>;
	const args = row.constructArgs ?? {};
	const member = typeof args.member === "string" ? args.member : undefined;
	const requireMember = (): string => {
		if (member === undefined)
			throw new Error(`${row.id}: construct ${row.construct} needs a member`);
		return member;
	};
	if (row.construct === "unsafeInteger") {
		value[requireMember()] = Number.MAX_SAFE_INTEGER + 1;
	} else if (row.construct === "negativeZero") {
		value[requireMember()] = -0;
	} else if (row.construct === "notANumber") {
		value[requireMember()] = Number.NaN;
	} else if (row.construct === "infinite") {
		value[requireMember()] =
			args.sign === -1 ? Number.NEGATIVE_INFINITY : Number.POSITIVE_INFINITY;
	} else if (row.construct === "coercible") {
		const primitive = args.primitive;
		value[requireMember()] =
			args.via === "valueOf"
				? { valueOf: () => primitive }
				: { [Symbol.toPrimitive]: () => primitive };
	} else if (row.construct === "explicitUndefined") {
		value[requireMember()] = undefined;
	} else if (row.construct === "inherited") {
		return Object.assign(Object.create(args.inherited ?? null), args.own ?? {});
	} else if (row.construct === "throwingGetter") {
		Object.defineProperty(value, requireMember(), {
			enumerable: true,
			get: () => {
				throw new Error("hostile getter");
			},
		});
	} else if (row.construct === "nullPrototype") {
		return Object.assign(Object.create(null), args.base ?? {});
	} else if (row.construct === "ownProto") {
		Object.defineProperty(value, "__proto__", {
			enumerable: true,
			value: args.value,
		});
	} else if (row.construct === "prototypePolluter") {
		Object.assign(value, args.declared ?? {});
		Object.defineProperty(value, "__proto__", {
			enumerable: true,
			value: { polluted: true },
		});
	} else {
		throw new Error(`${row.id}: unknown construct ${row.construct}`);
	}
	return value;
}

async function generatedValidators(ir: string, directory: string) {
	const generated = resolve(directory, "generated");
	const compiled = resolve(directory, "compiled");
	execFileSync(
		process.execPath,
		[
			generator,
			"generate",
			"--ir",
			ir,
			"--target",
			"typescript",
			"--out-root",
			generated,
		],
		{ cwd: root, stdio: "pipe" },
	);
	execFileSync(
		tsc,
		[
			"--target",
			"ES2022",
			"--module",
			"NodeNext",
			"--moduleResolution",
			"NodeNext",
			"--outDir",
			compiled,
			...fixtureFiles(generated)
				.filter(({ path }) => path.endsWith(".ts"))
				.map(({ path }) => resolve(generated, path)),
		],
		{ cwd: root, stdio: "pipe" },
	);
	return import(
		`${pathToFileURL(resolve(compiled, "index.js")).href}?${Date.now()}`
	) as Promise<Record<string, unknown>>;
}

/** Trace: FR-106-AC-1, FR-106-AC-2, FR-106-AC-3. */
it("generated validators use independent collection presence and minimum item counts", async () => {
	const { lowerBundle } = await import(
		"../src/compiler/frontend/json-schema/lower.mjs"
	);
	const projected = lowerBundle([
		[
			"PresenceProbe.json",
			{
				$id: "https://schemas.agent-ix.org/semantic-core/0.4.4/PresenceProbe.json",
				"x-agent-ix-semantic-id": "ix://agent-ix/semantic-core/PresenceProbe",
				type: "object",
				properties: {
					items: { type: "array", items: { type: "string" } },
					tags: { type: "array", items: { type: "string" }, minItems: 1 },
				},
				required: ["items"],
				unevaluatedProperties: { not: {} },
			},
		],
	]);
	if (!projected.document)
		throw new Error(JSON.stringify(projected.diagnostics));
	const scratch = mkdtempSync(resolve(tmpdir(), "fcd-ts-presence-"));
	try {
		const ir = resolve(scratch, "semantic-ir.json");
		writeFileSync(ir, JSON.stringify(projected.document));
		const validators = await generatedValidators(ir, scratch);
		const validate = validators.validatePresenceProbe as (input: unknown) => {
			ok: boolean;
		};
		expect(validate({ items: [] }).ok).toBe(true);
		expect(validate({ items: [], tags: ["red"] }).ok).toBe(true);
		expect(validate({}).ok).toBe(false);
		expect(validate({ items: [], tags: [] }).ok).toBe(false);
	} finally {
		rmSync(scratch, { recursive: true, force: true });
	}
});

describe("TC-1355 extension identity admission (FR-068)", () => {
	/** Traces: TC-1355; FR-068-AC-25. */
	it("admits repeated kernel-scalar extensions across nodes and rejects a duplicate on one field", () => {
		const ir = JSON.parse(readFileSync(fixtureIr, "utf8"));
		const kernelScalar = {
			identity: "ix://agent-ix/semantic-core/ext/kernel-scalar",
			version: "1.0.0",
			required: false,
			capability: "semantic-core-kernel-scalar",
			payload: { name: "UUID" },
		};
		for (const type of ir.types) type.extensions = [kernelScalar];
		const admitted = admitIr({ ir }, { schemas: admissionSchemas });
		expect(admitted.diagnostics).toEqual([]);

		const field = ir.types
			.flatMap((type: { fields?: unknown[] }) => type.fields ?? [])
			.at(0) as { extensions?: unknown[] } | undefined;
		expect(field).toBeDefined();
		if (!field) throw new Error("fixture has no field to extend");
		field.extensions = [
			{ ...kernelScalar, identity: "ix://agent-ix/semantic-core/ext/doc" },
			{ ...kernelScalar, identity: "ix://agent-ix/semantic-core/ext/doc" },
		];
		const refused = admitIr({ ir }, { schemas: admissionSchemas });
		expect(refused.diagnostics).toHaveLength(1);
		expect(refused.diagnostics[0]).toMatchObject({
			pointer: expect.stringMatching(/\/fields\/0\/extensions\/1\/identity$/),
			diagnostic: { code: "agent-ix.semantic-ir.DUPLICATE_IDENTITY" },
		});
	});
});

describe("TypeScript Decimal applicability (FR-144)", () => {
	/** Traces: FR-144-AC-13, FR-144-AC-15, FR-144-AC-17. */
	it("admits Decimal bounds and enum operands through alias-free IR", () => {
		const ir = JSON.parse(readFileSync(fixtureIr, "utf8"));
		const decimal = ir.types.find(
			(type: { displayName: string }) => type.displayName === "Count",
		);
		decimal.scalar = "decimal";
		decimal.decimal = { precision: 5, scale: 2 };
		decimal.constraints[0].operands.value = "1.1";
		decimal.constraints.push({
			...decimal.constraints[0],
			identity: "ix://agent-ix/conformance/constraint/count-enum",
			keyword: "enumValues",
			operands: { values: ["1.1"] },
			diagnosticCode: "agent-ix.conformance.COUNT_ENUM",
		});
		const result = admitIr({ ir }, { schemas: admissionSchemas });
		expect(result.diagnostics).toEqual([]);
	});

	it("admits the exact float32 and float64 scalar kinds", () => {
		for (const scalar of ["float32", "float64"] as const) {
			const ir = JSON.parse(readFileSync(fixtureIr, "utf8"));
			const count = ir.types.find(
				(type: { displayName: string }) => type.displayName === "Count",
			);
			count.scalar = scalar;
			count.constraints[0].operands.value = 1.5;
			const result = admitIr({ ir }, { schemas: admissionSchemas });
			expect(result.diagnostics, scalar).toEqual([]);
		}
	});

	it("admits a Decimal bound on a native Decimal field reference", () => {
		const ir = JSON.parse(readFileSync(fixtureIr, "utf8"));
		const origin = ir.types[0].origin;
		const fieldIdentity = "ix://agent-ix/conformance/type/Invoice/total";
		ir.types.push({
			identity: "ix://agent-ix/conformance/type/Invoice",
			displayName: "Invoice",
			kind: "record",
			roles: [],
			origin,
			constraints: [],
			extensions: [],
			unknownPolicy: "reject",
			fields: [
				{
					identity: fieldIdentity,
					name: "total",
					typeRef: "ix://filament/native/Decimal",
					decimal: { precision: 10, scale: 2 },
					presence: "required",
					nullable: false,
					defaultKind: "none",
					multiplicity: {
						lower: 1,
						upper: 1,
						ordered: false,
						unique: false,
					},
					origin,
					constraints: [
						{
							identity:
								"ix://agent-ix/conformance/constraint/invoice-total-min",
							keyword: "min",
							operands: { value: "0" },
							appliesTo: fieldIdentity,
							diagnosticCode: "agent-ix.conformance.INVOICE_TOTAL_MIN",
							origin,
						},
					],
				},
			],
		});
		const result = admitIr({ ir }, { schemas: admissionSchemas });
		expect(result.diagnostics).toEqual([]);
	});
});

describe("TypeScript backend fixture (FR-071)", () => {
	it("TC-834 generates byte-identically across directories and C/Turkish locales", () => {
		const scratch = mkdtempSync(
			resolve(tmpdir(), "fcd-typescript-determinism-"),
		);
		try {
			const rootRun = generateSnapshot(root, resolve(scratch, "root"), "C");
			const cwdRun = generateSnapshot(scratch, resolve(scratch, "cwd"), "C");
			const turkishRun = generateSnapshot(
				scratch,
				resolve(scratch, "turkish"),
				"tr_TR.UTF-8",
			);
			expect(cwdRun).toEqual(rootRun);
			expect(turkishRun).toEqual(rootRun);
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	});

	// TC-770
	it("TC-836 keeps generated source self-contained, licensed, and dependency-free", () => {
		const files = fixtureFiles(expected);
		const manifest = JSON.parse(
			readFileSync(resolve(expected, "package.json"), "utf8"),
		) as Record<string, unknown>;
		for (const key of [
			"dependencies",
			"peerDependencies",
			"optionalDependencies",
		]) {
			expect(manifest[key], key).toBeUndefined();
		}
		for (const { path, text } of files.filter(({ path }) =>
			path.endsWith(".ts"),
		)) {
			expect(text, path).toContain(
				"SPDX-License-Identifier: AGPL-3.0-or-later",
			);
			for (const match of text.matchAll(RELATIVE_IMPORT)) {
				expect(match[1], `${path} imports ${match[1]}`).toMatch(/^\./);
			}
			expect(text, path).not.toContain("@ts-expect-error");
		}
	});

	it("keeps the TypeScript backend's repository reads behind an injected host", () => {
		const backend = readFileSync(
			resolve(root, "src/compiler/backends/typescript-v1/index.mjs"),
			"utf8",
		);
		expect(backend).not.toContain('from "node:fs"');
		expect(backend).toContain("requires options.host.readText");
	});
	it("typechecks the generated package and the positive type-level program", () => {
		expect(
			runTsc("--project", resolve(fixture, "tsconfig.json"), "--noEmit"),
		).toBe("");
	});

	it("rejects each negative type fixture for its declared reason", () => {
		const expectedCodes: Record<string, string> = {
			"invalid-enum.ts": "TS2322",
			"missing-required.ts": "TS2741",
			"removed-export.ts": "TS2305",
			"undefined-optional.ts": "TS2375",
		};
		for (const [name, code] of Object.entries(expectedCodes)) {
			const output = runTsc(
				"--noEmit",
				"--target",
				"ES2022",
				"--module",
				"ESNext",
				"--moduleResolution",
				"bundler",
				"--strict",
				"--exactOptionalPropertyTypes",
				resolve(fixture, "negative", name),
			);
			expect(output, name).toContain(code);
		}
	});

	it("keeps the generated package's reachable entry surface bounded", () => {
		const reachable = reachableSymbols(fixtureFiles(expected), "Node");
		expect(reachable).toEqual([
			"types.ts:Count",
			"types.ts:Millis",
			"types.ts:Node",
			"types.ts:NodeRef",
			"types.ts:NodeRefOf",
			"types.ts:Payload",
			"types.ts:Status",
			"types.ts:Text",
			"types.ts:TextList",
			"types.ts:TextMap",
		]);
	});

	/**
	 * A document's extensions and occurrences are contract data declared beside
	 * the semantic identity they qualify, in `identity.ts`.
	 */
	it("TC-787 preserves the fixture's identity surface without retaining validators", () => {
		const identity = readFileSync(resolve(expected, "identity.ts"), "utf8");
		const ir = JSON.parse(readFileSync(fixtureIr, "utf8")) as {
			types: {
				identity: string;
				fields?: { identity: string; name: string }[];
			}[];
			extensions: { identity: string }[];
			occurrences: { identity: string }[];
		};
		for (const type of ir.types) {
			expect(identity).toContain(JSON.stringify(type.identity));
			for (const field of type.fields ?? [])
				expect(identity).toContain(JSON.stringify(field.identity));
		}
		for (const extension of ir.extensions)
			expect(identity).toContain(JSON.stringify(extension.identity));
		for (const occurrence of ir.occurrences)
			expect(identity).toContain(JSON.stringify(occurrence.identity));
		expect(identity).not.toMatch(/from "\.\/validators\.js"/);
	});

	it("TC-787 audits every identity-bearing model node and rejects a seeded dropped node", () => {
		const scratch = mkdtempSync(resolve(tmpdir(), "fcd-typescript-audit-"));
		const model = buildModel(JSON.parse(readFileSync(fixtureIr, "utf8")), {
			backendIdentity: "test",
			backendVersion: "test",
		});
		try {
			const rendered = generateSnapshot(
				root,
				resolve(scratch, "generated"),
				"C",
			);
			expect(auditRenderedNodes(model, rendered)).toEqual([]);
			const absent = `${IDENTITY_PREFIX}agent-ix/instances/type/seeded-unrendered`;
			const template = model.types[0];
			if (!template) {
				throw new Error("fixture model must contain a type");
			}
			expect(
				auditRenderedNodes(
					{
						...model,
						types: [...model.types, { ...template, identity: absent }],
					},
					rendered,
				),
			).toEqual([absent]);
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	});

	it("TC-777 executes every authored runtime-validator case without blessing output", async () => {
		const scratch = mkdtempSync(resolve(tmpdir(), "fcd-typescript-instances-"));
		try {
			const corpora = readdirSync(instances)
				.filter((name) => name.endsWith(".cases.json"))
				.sort()
				.map(
					(name) =>
						JSON.parse(
							readFileSync(resolve(instances, name), "utf8"),
						) as InstanceCorpus,
				);
			let exercised = 0;
			let differentialCandidates = 0;
			for (const corpus of corpora) {
				const schemaName = corpus.ir
					.replace(new RegExp(`^ir${SLASH}`), "")
					.replace(/\.ir\.json$/, ".schema.json");
				const schema = JSON.parse(
					readFileSync(resolve(instances, schemaName), "utf8"),
				) as { $id: string };
				expect(schema.$id, `${schemaName}: schema identity`).toMatch(/^https:/);
				const ajv = new Ajv2020({ allErrors: true, strict: true });
				addFormats(ajv);
				ajv.addSchema(schema);
				const schemas = new Map<string, (value: unknown) => boolean>();
				const module = await generatedValidators(
					resolve(instances, corpus.ir),
					resolve(scratch, corpus.ir.replace(/[^a-z0-9]+/gi, "-")),
				);
				for (const row of corpus.cases) {
					if (row.differential === "exempt") {
						expect(
							row.differentialReason,
							`${row.id}: exemption reason`,
						).toMatch(/\S/);
					} else {
						differentialCandidates += 1;
						let validate = schemas.get(row.type);
						if (!validate) {
							const typeName = row.type.split("/").at(-1);
							validate = ajv.getSchema(`${schema.$id}#/$defs/${typeName}`);
							expect(
								validate,
								`${row.id}: authored schema definition`,
							).toBeDefined();
							if (!validate) {
								throw new Error(
									`${row.id}: missing authored schema definition`,
								);
							}
							schemas.set(row.type, validate);
						}
						expect(
							validate(instancePayload(row)),
							`${row.id}: Ajv verdict`,
						).toBe(row.expect === "accept");
					}
					const name = row.type.split("/").at(-1);
					const validate = module[`validate${name}`];
					expect(typeof validate, `${row.id}: validator export`).toBe(
						"function",
					);
					const result = (
						validate as (input: unknown) => {
							ok: boolean;
							errors?: readonly { pointer: string; code: string }[];
						}
					)(instancePayload(row));
					expect(result.ok, row.id).toBe(row.expect === "accept");
					if (row.expect === "reject") {
						expect(result.errors?.[0], row.id).toMatchObject({
							pointer: row.pointer,
							code: row.code,
						});
					}
					exercised += 1;
				}
			}
			expect(exercised).toBe(94);
			expect(differentialCandidates).toBeGreaterThan(0);
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	}, 30_000);
});

type IrDocument = Record<string, unknown>;

/** A `2.0.0` document carrying one enum, one record, and one relationship. */
function classifierBase(): IrDocument {
	return {
		contractVersion: "2.0.0",
		package: {
			identity: "ix://agent-ix/tc811/package/p",
			version: "1.0.0",
		},
		types: [
			{
				identity: "ix://agent-ix/tc811/type/Status",
				kind: "enum",
				variants: [
					{ identity: "ix://agent-ix/tc811/variant/open", name: "open" },
				],
			},
			{
				identity: "ix://agent-ix/tc811/type/Record",
				kind: "record",
				fields: [
					{
						identity: "ix://agent-ix/tc811/field/name",
						name: "name",
						presence: "required",
						nullable: false,
						scalar: "string",
					},
				],
				relationships: [
					{
						identity: "ix://agent-ix/tc811/rel/status",
						name: "status",
						target: "ix://agent-ix/tc811/type/Status",
					},
				],
			},
		],
	};
}

/** The policy shape `consumer-policy.schema.json` gives an open consumer. */
const OPEN_CONSUMER = { unknownExtensions: "preserve" } as const;

/**
 * `classify.mjs` and its one import, copied outside the tree with
 * `VARIANT_ADDITION_POLICY` set to `setting`.
 *
 * The copy is made outside the working tree deliberately: writing a variant of a
 * compiler module *into* `src/compiler/` is the defect issue #49 records, where
 * three unrelated changed-path gates failed against a file another suite was
 * part way through writing.
 */
async function classifierUnder(setting: string): Promise<{
	classifySurface: typeof classifySurface;
	dispose: () => void;
}> {
	const scratch = mkdtempSync(resolve(tmpdir(), "fcd-tc811-"));
	const backend = resolve(root, "src/compiler/backends/typescript-v1");
	cpSync(resolve(backend, "canonical.mjs"), resolve(scratch, "canonical.mjs"));
	const source = readFileSync(resolve(backend, "classify.mjs"), "utf8");
	const patched = source.replace(
		'export const VARIANT_ADDITION_POLICY = "corpus";',
		`export const VARIANT_ADDITION_POLICY = ${JSON.stringify(setting)};`,
	);
	expect(patched, "the constant is declared in one literal place").not.toBe(
		source === patched && setting === "corpus" ? "" : source,
	);
	writeFileSync(resolve(scratch, "classify.mjs"), patched);
	const module = await import(
		pathToFileURL(resolve(scratch, "classify.mjs")).href
	);
	return {
		classifySurface: module.classifySurface,
		dispose: () => rmSync(scratch, { recursive: true, force: true }),
	};
}

/**
 * A `2.0.0` ConfigVersion document whose `ConfigVersion` and `ConfigOverlay`
 * are identified record constructs identified by their `id` field.
 */
function entityDocument(): string {
	const document = JSON.parse(
		readFileSync(
			resolve(root, "fixtures/semantic/v1/positive/config-version-v2.json"),
			"utf8",
		),
	) as {
		constructs: unknown[];
		types: {
			kind: unknown;
			displayName: string;
			identityFields?: string[];
			fields?: { name: string; identity: string }[];
		}[];
	};
	const declared = identifiedRecordConstruct();
	document.constructs = [declared];
	for (const type of document.types) {
		if (
			type.displayName !== "ConfigVersion" &&
			type.displayName !== "ConfigOverlay"
		)
			continue;
		const id = type.fields?.find((field) => field.name === "id");
		if (!id) throw new Error(`${type.displayName} declares no id field`);
		type.kind = declared.kind;
		type.identityFields = [id.identity];
	}
	return JSON.stringify(document);
}

/**
 * The constructs fixture's declaration of an identified record carrying no
 * member beyond its fields and identity fields, read from the fixture rather
 * than restated.
 */
function identifiedRecordConstruct(): {
	kind: { module: string; name: string };
	construct: { members: Record<string, string> };
} {
	const fixture = JSON.parse(
		readFileSync(
			resolve(
				root,
				"fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json",
			),
			"utf8",
		),
	) as {
		constructs: {
			kind: { module: string; name: string };
			construct: {
				identity: string;
				shape: string;
				members: Record<string, string>;
			};
		}[];
	};
	const entry = fixture.constructs.find(
		(one) =>
			one.construct.identity === "identified" &&
			one.construct.shape === "record" &&
			Object.entries(one.construct.members)
				.filter(([, presence]) => presence !== "forbidden")
				.map(([member]) => member)
				.sort()
				.join() === "fields,identityFields",
	);
	if (!entry)
		throw new Error("the constructs fixture declares no identified record");
	return entry;
}

describe("TC-1763 an entity construct rendered by the TypeScript backend (FR-064, FR-067)", () => {
	/** Traces: TC-1763; FR-064-AC-23, FR-067-AC-19. */
	it("renders an entity as a compiling interface and validator and names its identity fields", async () => {
		const scratch = mkdtempSync(resolve(tmpdir(), "fcd-typescript-entity-"));
		try {
			const ir = resolve(scratch, "entity.json");
			writeFileSync(ir, entityDocument());
			const module = await generatedValidators(ir, resolve(scratch, "entity"));
			expect(module.TYPE_IDENTITY_FIELDS).toStrictEqual({
				ConfigOverlay: ["id"],
				ConfigVersion: ["id"],
			});
			const kinds = module.TYPE_KIND as Record<string, string>;
			expect(kinds.ConfigVersion).toBe(identifiedRecordConstruct().kind.name);
			expect(kinds.JsonObject).toBe("record");
			const validate = module.validateConfigOverlay as (input: unknown) => {
				ok: boolean;
			};
			expect(typeof validate).toBe("function");
			expect(validate({}).ok).toBe(false);

			const records = await generatedValidators(
				resolve(root, "fixtures/semantic/v1/positive/config-version-v2.json"),
				resolve(scratch, "records"),
			);
			expect(records.TYPE_IDENTITY_FIELDS).toStrictEqual({});
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	}, 120000);
});

describe("TC-1773 every construct kind and model member rendered by the TypeScript backend (FR-064, FR-067)", () => {
	/** Traces: TC-1773; FR-064-AC-25, FR-067-AC-20. */
	it("renders each construct by its own rendering and carries every model member", async () => {
		const scratch = mkdtempSync(
			resolve(tmpdir(), "fcd-typescript-constructs-"),
		);
		try {
			const module = await generatedValidators(
				resolve(
					root,
					"fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json",
				),
				resolve(scratch, "constructs"),
			);
			const types = readFileSync(
				resolve(scratch, "constructs/generated/types.ts"),
				"utf8",
			);
			for (const name of [
				"OrderPlaced",
				"Shipment",
				"OrderAggregate",
				"Fulfilment",
				"OrderLifecycle",
				"OrderLine",
				"OrderStatus",
			])
				expect(typeof module[`validate${name}`], name).toBe("function");
			expect(types).toContain(
				'export type OrderLifecycleState = "placed" | "shipped";',
			);
			expect(types).toContain(
				'export type OrderStatus = "cancelled" | "draft" | "placed" | "shipped";',
			);
			expect(types).toContain(
				"export interface OrderRepository {\n\tfindById(id: UUID): Order | undefined;\n\tsave(order: Order): Order;\n}",
			);
			expect(types).not.toMatch(/\bOrdering\b/);
			expect(module.validateOrdering).toBeUndefined();
			expect(module.validateOrderRepository).toBeUndefined();
			const order = /export interface Order \{([^}]*)\}/.exec(types)?.[1] ?? "";
			for (const field of ["id", "labels", "badges", "lines", "status"])
				expect(
					order.split(`readonly ${field}`).length - 1,
					`Order.${field}`,
				).toBe(1);

			const equals = module.OrderLineEquals as (
				left: unknown,
				right: unknown,
			) => boolean;
			const line = { sku: "A-1", quantity: 1, kind: "goods" };
			expect(equals(line, { ...line })).toBe(true);
			expect(equals(line, { ...line, quantity: 2 })).toBe(false);

			// An identified construct is one instance when its identity fields
			// are equal, whatever its other fields hold; an abstract type has no
			// instance of its own, so no validator and no Equals.
			const orderEquals = module.OrderEquals as (
				left: unknown,
				right: unknown,
			) => boolean;
			const placed = {
				id: "7c1e0f8a-0000-4000-8000-000000000001",
				status: "draft",
			};
			expect(orderEquals(placed, { ...placed, status: "placed" })).toBe(true);
			expect(
				orderEquals(placed, {
					...placed,
					id: "7c1e0f8a-0000-4000-8000-000000000002",
				}),
			).toBe(false);
			expect(module.validateParty).toBeUndefined();
			expect(module.PartyEquals).toBeUndefined();
			expect(types).toContain("export interface Party {");

			expect(module.TYPE_IDENTITY_FIELDS).toMatchObject({
				Order: ["id"],
				Shipment: ["id"],
				OrderAggregate: ["id"],
				Fulfilment: ["id"],
			});
			expect(module.TYPE_SUPERTYPES).toStrictEqual({
				Order: ["ix://agent-ix/orders/FR-000"],
			});
			expect(module.TYPE_ABSTRACT).toStrictEqual({ Party: true });
			expect(module.TYPE_OWNER).toStrictEqual({
				Shipment: "ix://agent-ix/orders/FR-001",
			});
			expect(module.TYPE_EQUALITY).toStrictEqual({ OrderLine: "value" });
			expect(module.TYPE_IMMUTABLE).toStrictEqual({ OrderPlaced: true });
			expect(module.TYPE_STATES).toStrictEqual({
				OrderLifecycle: ["placed", "shipped"],
			});
			expect(module.TYPE_PERSISTS).toStrictEqual({
				OrderRepository: ["ix://agent-ix/orders/FR-001"],
			});
			expect(
				(
					module.TYPE_STEPS as Record<string, { name: string }[]>
				).Fulfilment.map((step) => step.name),
			).toStrictEqual(["fulfil"]);
			expect(
				(
					module.TYPE_VOCABULARY as Record<string, { term: string }[]>
				).Ordering.map((term) => term.term),
			).toStrictEqual(["Order"]);
			expect(
				(module.TYPE_TRANSITIONS as Record<string, { trigger: string }[]>)
					.OrderLifecycle[0].trigger,
			).toBe("advance");
			expect(module.FIELD_SUBSETS).toStrictEqual({
				"Order.badges": ["labels"],
			});
			expect(
				(module.OPERATION_CONTRACTS as Record<string, unknown>)[
					"OrderLifecycle.advance"
				],
			).toStrictEqual({
				frame: {
					creates: [],
					deletes: [],
					modifies: ["ix://agent-ix/orders/SM-001/current"],
				},
				post: [{ language: "filament", text: "current = to" }],
				pre: [{ language: "filament", text: "to <> current" }],
			});
			// Traces: TC-1796; FR-141-AC-9. The operation descriptor keeps the
			// clause ids of the same mixed list.
			expect(
				(module.TYPE_OPERATIONS as Record<string, { pre: string[] }[]>)
					.OrderLifecycle[0].pre,
			).toStrictEqual(["can_ship"]);
			expect(
				(module.POPULATIONS as { displayName: string }[]).map(
					(one) => one.displayName,
				),
			).toStrictEqual(["OpenOrders"]);

			const golden = await generatedValidators(
				resolve(
					root,
					"crates/extraction-frontend/fixtures/snapshot-table/expected/semantic-ir.json",
				),
				resolve(scratch, "golden"),
			);
			for (const name of [
				"TYPE_SUPERTYPES",
				"OPERATION_CONTRACTS",
				"POPULATIONS",
			])
				expect(golden[name], name).toBeUndefined();
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	}, 120000);
});

function constructsDocument() {
	return JSON.parse(
		readFileSync(
			resolve(
				root,
				"fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json",
			),
			"utf8",
		),
	) as {
		types: {
			displayName: string;
			identity: string;
			fields?: { name: string; typeRef?: string; redefines?: string }[];
		}[];
	};
}

function generateDocument(ir: unknown) {
	return typescriptBackend.generate(
		{ ir } as never,
		{
			host: createHost({ readRoots: [root] }),
		} as never,
	) as {
		state: string;
		files: readonly unknown[];
		diagnostics: readonly {
			code: string;
			message: string;
			blocking: boolean;
		}[];
	};
}

describe("TC-1781 identifiers and abstract types the TypeScript backend refuses (FR-064)", () => {
	/** Traces: TC-1781; FR-064-AC-26. */
	it("refuses a type named for another's State or Equals, a field holding an abstract type, and an inherited field collision", () => {
		const blockingCodes = (ir: unknown) => {
			const manifest = generateDocument(ir);
			expect(manifest.files).toStrictEqual([]);
			return manifest.diagnostics
				.filter((one) => one.blocking)
				.map((one) => one.code.split(".").pop());
		};
		const typeNamed = (
			ir: ReturnType<typeof constructsDocument>,
			name: string,
		) => {
			const found = ir.types.find((type) => type.displayName === name);
			if (!found) throw new Error(`no type ${name}`);
			return found;
		};

		expect(generateDocument(constructsDocument()).state).toBe("success");

		for (const [renamed, clash] of [
			["OrderStatus", "OrderLifecycleState"],
			["OrderStatus", "OrderEquals"],
			["OrderStatus", "OrderLineEquals"],
		]) {
			const ir = constructsDocument();
			typeNamed(ir, renamed).displayName = clash;
			expect(blockingCodes(ir), clash).toContain("IDENTIFIER_COLLISION");
		}

		const held = constructsDocument();
		const party = typeNamed(held, "Party");
		const order = typeNamed(held, "Order");
		const status = order.fields?.find((field) => field.name === "status");
		if (!status) throw new Error("Order declares no status field");
		status.typeRef = party.identity;
		expect(blockingCodes(held)).toStrictEqual(["ABSTRACT_TYPE_HELD"]);

		// A reference holds Party's identity, not a value of it.
		const referring = constructsDocument();
		const declared = typeNamed(referring, "Party") as unknown as Record<
			string,
			unknown
		>;
		const reference: Record<string, unknown> = JSON.parse(
			JSON.stringify(declared),
		);
		for (const member of [
			"fields",
			"clauses",
			"abstract",
			"identityFields",
			"operations",
			"relationships",
		])
			delete reference[member];
		Object.assign(reference, {
			identity: "ix://agent-ix/orders/PartyRef",
			displayName: "PartyRef",
			kind: "reference",
			target: declared.identity,
		});
		referring.types.push(reference as never);
		expect(generateDocument(referring).state).toBe("success");

		const collided = constructsDocument();
		const id = typeNamed(collided, "Order").fields?.find(
			(field) => field.name === "id",
		);
		if (!id) throw new Error("Order declares no id field");
		delete id.redefines;
		expect(blockingCodes(collided)).toStrictEqual(["IDENTIFIER_COLLISION"]);

		// A subtype's construct members are read from the authored document:
		// an inherited field's `subsets` stays keyed by the type declaring it.
		const inherited = constructsDocument();
		const declaring = typeNamed(inherited, "Party");
		const labels = declaring.fields?.[1] as Record<string, unknown>;
		declaring.fields?.push({
			...(labels as { name: string }),
			name: "remark",
			identity: "ix://agent-ix/orders/FR-000/remark",
			subsets: [labels.identity as string],
		} as never);
		const manifest = generateDocument(inherited) as unknown as {
			state: string;
			files: { path: string; text: string }[];
		};
		expect(manifest.state).toBe("success");
		const identity = manifest.files.find((file) =>
			file.path.endsWith("identity.ts"),
		);
		if (!identity) throw new Error("identity.ts was not emitted");
		const subsets =
			/FIELD_SUBSETS[^=]*= \{([^}]*)\}/.exec(identity.text)?.[1] ?? "";
		expect(subsets).toContain('"Party.remark": ["labels"]');
		expect(subsets).toContain('"Order.badges"');
		expect(subsets).not.toContain("Order.remark");
	});
});

describe("TC-1767 generated TypeScript names come from display names (FR-064)", () => {
	/** Traces: TC-1767; FR-064-AC-24. */
	it("names each exported type by its display name while TYPE_IDENTITY keeps the artifact id", async () => {
		const scratch = mkdtempSync(resolve(tmpdir(), "fcd-typescript-names-"));
		try {
			const module = await generatedValidators(
				resolve(
					root,
					"crates/extraction-frontend/fixtures/snapshot-table/expected/semantic-ir.json",
				),
				resolve(scratch, "names"),
			);
			const identities = module.TYPE_IDENTITY as Record<string, string>;
			expect(identities.Snapshot).toBe("ix://agent-ix/docs-service/FR-006");
			expect(
				Object.keys(identities).some((name) => /^Fr?-?00/i.test(name)),
			).toBe(false);
			expect(typeof module.validateSnapshot).toBe("function");
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	}, 120000);
});

describe("TC-811 IR-surface classification rules (FR-069)", () => {
	/** Traces: TC-811; FR-069-AC-17. */
	it("TC-811 classifies every removal and required addition breaking", () => {
		const removedField = classifierBase();
		(removedField.types as Record<string, unknown>[])[1].fields = [];
		expect(classifySurface(classifierBase(), removedField).classification).toBe(
			"breaking",
		);

		const addedRequired = classifierBase();
		(
			(addedRequired.types as Record<string, unknown>[])[1].fields as Record<
				string,
				unknown
			>[]
		).push({
			identity: "ix://agent-ix/tc811/field/added",
			name: "added",
			presence: "required",
			nullable: false,
			scalar: "string",
		});
		expect(
			classifySurface(classifierBase(), addedRequired).classification,
		).toBe("breaking");

		const removedVariant = classifierBase();
		(removedVariant.types as Record<string, unknown>[])[0].variants = [];
		expect(
			classifySurface(classifierBase(), removedVariant).classification,
		).toBe("breaking");

		const removedRelationship = classifierBase();
		(removedRelationship.types as Record<string, unknown>[])[1].relationships =
			[];
		expect(
			classifySurface(classifierBase(), removedRelationship).classification,
		).toBe("breaking");
	});

	/** Traces: TC-811; FR-069-AC-17, FR-069-AC-12. */
	it("classifies an added optional field conditional with no consumer policy", () => {
		const after = classifierBase();
		(
			(after.types as Record<string, unknown>[])[1].fields as Record<
				string,
				unknown
			>[]
		).push({
			identity: "ix://agent-ix/tc811/field/optional",
			name: "optional",
			presence: "optional",
			nullable: false,
			scalar: "string",
		});
		expect(classifySurface(classifierBase(), after).classification).toBe(
			"conditional",
		);
		expect(
			classifySurface(classifierBase(), after, {
				consumerPolicy: { ...OPEN_CONSUMER },
			}).classification,
		).toBe("additive");
	});

	/** Traces: TC-811; FR-069-AC-17, FR-069-AC-25. */
	it("classifies an added variant by the one named policy constant", async () => {
		const before = classifierBase();
		const after = classifierBase();
		(
			(after.types as Record<string, unknown>[])[0].variants as Record<
				string,
				unknown
			>[]
		).push({ identity: "ix://agent-ix/tc811/variant/void", name: "void" });

		// `compatibility.md` makes the addition additive for an open consumer
		// under either setting, because that is the one answer it states.
		expect(VARIANT_ADDITION_POLICIES).toEqual(["corpus", "contract"]);
		for (const setting of VARIANT_ADDITION_POLICIES) {
			const { classifySurface: classify, dispose } =
				await classifierUnder(setting);
			try {
				expect(
					classify(before, after, { consumerPolicy: { ...OPEN_CONSUMER } })
						.classification,
					`${setting} with an open consumer`,
				).toBe("additive");
				expect(
					classify(before, after).classification,
					`${setting} with no consumer policy`,
				).toBe(setting === "contract" ? "breaking" : "conditional");
			} finally {
				dispose();
			}
		}

		// And the committed default is the corpus's reading, which is what the
		// conformance agreement of FR-070 is measured against.
		expect(VARIANT_ADDITION_POLICY).toBe("corpus");
		expect(classifySurface(before, after).classification).toBe("conditional");
	}, 30_000);

	/** Traces: TC-811; FR-069-AC-25. */
	it("decides the variant addition in exactly one place", () => {
		const backend = resolve(root, "src/compiler/backends/typescript-v1");
		const readers: string[] = [];
		for (const name of readdirSync(backend)) {
			if (!name.endsWith(".mjs")) continue;
			const uses = readFileSync(resolve(backend, name), "utf8")
				.split("\n")
				.filter((line) => {
					const text = line.trimStart();
					return !text.startsWith("*") && !text.startsWith("//");
				})
				.filter((line) => line.includes("VARIANT_ADDITION_POLICY")).length;
			if (uses > 0) readers.push(`${name}:${uses}`);
		}
		// Outside its own documentation the constant appears twice: the
		// declaration, and the single read that decides the classification.
		expect(readers).toEqual(["classify.mjs:2"]);
	});
});

describe("FR-069 canonicalization: nullable materialization (fcd#187)", () => {
	/**
	 * Traces: TC-808; FR-069-AC-4.
	 *
	 * `normalizeIrForTarget` SHALL force `nullable` to a literal boolean only
	 * for the JSON literal `true` (`=== true`), never by truthiness coercion.
	 * `fixtures/semantic/v1/nullable-truthiness-cases.json` is the shared
	 * cross-language fixture the Rust (`normalize::tests`), the compiler
	 * frontend (`test/compiler-core.test.ts`), and Python
	 * (`tests/test_semantic_ir_reader.py`) tests consume identically, so a
	 * divergence in any one language's coercion rule fails only that
	 * language's own test.
	 */
	it("TC-808: materializes nullable === true only, for every case the shared fixture names", () => {
		const cases = (
			JSON.parse(
				readFileSync(
					resolve(root, "fixtures/semantic/v1/nullable-truthiness-cases.json"),
					"utf8",
				),
			) as { cases: { id: string; raw?: unknown; normalized: boolean }[] }
		).cases;
		expect(cases.length).toBeGreaterThan(0);
		for (const testCase of cases) {
			const field: Record<string, unknown> = {
				name: "a",
				presence: "required",
				multiplicity: { lower: 1, upper: 1 },
			};
			if ("raw" in testCase) field.nullable = testCase.raw;
			const document = {
				contractVersion: "2.0.0",
				types: [
					{
						identity: "ix://a/b/type/T",
						kind: "record",
						fields: [field],
					},
				],
			};
			const normalized = JSON.parse(normalizeIrForTarget(document)) as {
				types: Record<string, unknown>[];
			};
			const normalizedField = (
				normalized.types[0].fields as Record<string, unknown>[]
			)[0];
			expect(normalizedField.nullable, testCase.id).toBe(testCase.normalized);
		}
	});
});

describe("FR-069 TypeScript identity-sorted-set fingerprint", () => {
	/** Traces: TC-1871; FR-069-AC-26. */
	it("TC-1871 matches every committed canonical byte vector", () => {
		const fixture = JSON.parse(
			readFileSync(
				resolve(
					root,
					"test/fixtures/compiler/rfc8785/typescript-identity-set-canonical.json",
				),
				"utf8",
			),
		) as {
			vectors: {
				id: string;
				input: unknown;
				expectedBytes: string;
			}[];
		};
		expect(fixture.vectors.map(({ id }) => id)).toEqual([
			"base-out-of-order-sets",
			"genuine-sets-permuted",
			"fields-reversed",
			"supertypes-reversed",
			"params-reversed",
		]);
		for (const row of fixture.vectors) {
			expect(
				canonicalizeForTarget(normalizeIrForFingerprint(row.input), {
					sets: true,
				}),
				row.id,
			).toBe(row.expectedBytes);
		}
		const [base, permuted, ...reversed] = fixture.vectors;
		expect(permuted.expectedBytes).toBe(base.expectedBytes);
		expect(
			new Set(reversed.map(({ expectedBytes }) => expectedBytes)).size,
		).toBe(3);
		for (const row of reversed) {
			expect(row.expectedBytes).not.toBe(base.expectedBytes);
			expect(normalizeIrForTarget(row.input)).not.toBe(
				normalizeIrForTarget(base.input),
			);
		}
		expect(normalizeIrForTarget(permuted.input)).not.toBe(
			normalizeIrForTarget(base.input),
		);
	});

	/** Traces: TC-806; FR-069-AC-1, FR-069-AC-2. */
	it("TC-806 ignores permutations at every declared set path and no ordered path", () => {
		const expectedPaths = [
			"/types",
			"/types/*/variants",
			"/types/*/constraints",
			"/types/*/relationships",
			"/types/*/operations",
			"/types/*/clauses",
			"/types/*/extensions",
			"/types/*/fields/*/extensions",
			"/types/*/operations/*/params/*/extensions",
			"/occurrences",
			"/extensions",
		];
		expect(IDENTITY_SET_PATHS).toEqual(expectedPaths);
		const pair = () => [{ identity: "z" }, { identity: "a" }];
		const base = {
			types: [
				{
					identity: "z",
					fields: [{ identity: "f", extensions: pair() }],
					variants: pair(),
					constraints: pair(),
					relationships: pair(),
					operations: [
						{
							identity: "z",
							params: [{ identity: "p", extensions: pair() }],
						},
						{ identity: "a" },
					],
					clauses: pair(),
					extensions: pair(),
				},
				{ identity: "a" },
			],
			occurrences: pair(),
			extensions: pair(),
		};
		const expectedBytes = canonicalizeForTarget(base);
		const expectedDigest = normalizedSetBytes(base);
		for (const path of expectedPaths) {
			const changed = structuredClone(base);
			let value: unknown = changed;
			for (const segment of path.slice(1).split("/")) {
				value =
					segment === "*"
						? (value as unknown[])[0]
						: (value as Record<string, unknown>)[segment];
			}
			if (!Array.isArray(value)) throw new Error(`missing set at ${path}`);
			value.reverse();
			expect(canonicalizeForTarget(changed), path).toBe(expectedBytes);
			expect(normalizedSetBytes(changed), path).toBe(expectedDigest);
			expect(normalizeIrForTarget(changed), path).not.toBe(
				normalizeIrForTarget(base),
			);
		}
	});

	/** Traces: TC-792; FR-067-AC-6, FR-069-AC-2. */
	it("TC-792 compares admitted documents by canonical bytes by set identity and authored sequence order", () => {
		const cliSource = readFileSync(generator, "utf8");
		expect(cliSource).not.toContain("lockFingerprint");
		type Type = {
			identity: string;
			fields?: unknown[];
			supertypes?: string[];
			operations?: { params?: unknown[] }[];
			constraints?: {
				identity: string;
				diagnosticCode: string;
			}[];
			extensions?: { identity: string }[];
		};
		type Document = { types: Type[] };
		const base = JSON.parse(
			readFileSync(
				resolve(
					root,
					"fixtures/semantic/v1/positive/semantic-ir-v2-constructs.json",
				),
				"utf8",
			),
		) as Document;
		const parent = structuredClone(
			base.types.find(
				(type) => type.identity === "ix://agent-ix/orders/FR-000",
			),
		) as Type & { displayName: string; identityFields?: string[] };
		parent.identity = "ix://agent-ix/orders/FR-002";
		parent.displayName = "Empty Parent";
		parent.fields = [];
		delete parent.identityFields;
		base.types.push(parent);
		const find = (document: Document, identity: string) => {
			const type = document.types.find((entry) => entry.identity === identity);
			if (!type) throw new Error(`missing type ${identity}`);
			return type;
		};
		find(base, "ix://agent-ix/orders/FR-001").supertypes?.push(parent.identity);
		const constrained = find(base, "ix://agent-ix/orders/FR-001Note");
		const constraint = structuredClone(constrained.constraints?.[0]);
		if (!constraint) throw new Error("missing base constraint");
		constraint.identity =
			"ix://agent-ix/orders/constraint/FR-001-note-maxLength-alt";
		constraint.diagnosticCode = "agent-ix.orders.ORDER_NOTE_MAXLENGTH_ALT";
		constrained.constraints?.push(constraint);
		const extended = find(base, "ix://agent-ix/orders/Decimal");
		const extension = structuredClone(extended.extensions?.[0]);
		if (!extension) throw new Error("missing base extension");
		extension.identity = "ix://agent-ix/semantic-core/ext/kernel-scalar-alt";
		extended.extensions?.push(extension);
		const admitted = (document: Document) => {
			const verdict = admitIr({ ir: document }, { schemas: admissionSchemas });
			expect(verdict.resultState).toBe("success");
		};
		admitted(base);
		const digest = normalizedSetBytes(base);
		for (const [name, reverse] of [
			["types", (document: Document) => document.types.reverse()],
			[
				"constraints",
				(document: Document) =>
					find(
						document,
						"ix://agent-ix/orders/FR-001Note",
					).constraints?.reverse(),
			],
			[
				"extensions",
				(document: Document) =>
					find(document, "ix://agent-ix/orders/Decimal").extensions?.reverse(),
			],
		] as const) {
			const changed = structuredClone(base);
			reverse(changed);
			admitted(changed);
			expect(normalizedSetBytes(changed), name).toBe(digest);
		}
		for (const [name, reverse] of [
			[
				"fields",
				(document: Document) =>
					find(document, "ix://agent-ix/orders/FR-001").fields?.reverse(),
			],
			[
				"supertypes",
				(document: Document) =>
					find(document, "ix://agent-ix/orders/FR-001").supertypes?.reverse(),
			],
			[
				"params",
				(document: Document) =>
					find(
						document,
						"ix://agent-ix/orders/OP-001",
					).operations?.[0]?.params?.reverse(),
			],
		] as const) {
			const changed = structuredClone(base);
			reverse(changed);
			admitted(changed);
			expect(normalizedSetBytes(changed), name).not.toBe(digest);
		}
	});
});

describe("FR-145 RFC 8785 normalized bytes", () => {
	/** Trace: FR-145-AC-4. TC-1832. */
	it("TC-1832 preserves array order while ignoring object member order", () => {
		const first = {
			types: [{ identity: "b", displayName: "Bee" }, { identity: "a" }],
			source: { z: 1, a: 2 },
		};
		const reorderedMembers = {
			source: { a: 2, z: 1 },
			types: [{ displayName: "Bee", identity: "b" }, { identity: "a" }],
		};
		const reversedArray = {
			source: { z: 1, a: 2 },
			types: [{ identity: "a" }, { identity: "b", displayName: "Bee" }],
		};
		expect(normalizeIrForTarget(first)).toBe(
			normalizeIrForTarget(reorderedMembers),
		);
		expect(normalizeIrForTarget(first)).not.toBe(
			normalizeIrForTarget(reversedArray),
		);
		expect(normalizeIrForTarget(first)).not.toBe(
			normalizeIrForTarget({
				types: [{ identity: "changed" }, { identity: "a" }],
			}),
		);
		expect(canonicalizeForTarget({ b: 1, a: 2 }, { sets: false })).toBe(
			canonicalizeForTarget({ a: 2, b: 1 }, { sets: false }),
		);
	});

	/** Traces: TC-1829; FR-145-CON-3. */
	it("TC-1829 uses the shared binary64 number spellings", () => {
		const vectors = JSON.parse(
			readFileSync(
				resolve(root, "test/fixtures/compiler/rfc8785/number-spelling.json"),
				"utf8",
			),
		) as { numbers: { input: number; expected: string }[] };
		for (const row of vectors.numbers) {
			expect(canonicalizeForTarget(row.input)).toBe(row.expected);
			expect(
				normalizeIrForTarget({
					types: [{ displayName: "Number", value: row.input }],
				}),
			).toContain(`"value":${row.expected}`);
		}
	});

	/** Traces: TC-1830; FR-145-CON-3. */
	it("TC-1830 refuses unpaired surrogates in values and member names", () => {
		for (const malformed of ["\ud800", "\udc00", "a\ud800b"]) {
			let failure: unknown;
			try {
				normalizeIrForTarget({ types: [{ displayName: malformed }] });
			} catch (error) {
				failure = error;
			}
			expect(failure).toBeInstanceOf(CanonicalError);
			expect((failure as InstanceType<typeof CanonicalError>).pointer).toBe(
				"/types/0/displayName",
			);
			expect(() => canonicalizeForTarget({ [malformed]: "name" })).toThrow(
				/unpaired UTF-16 surrogate/,
			);
		}
		expect(canonicalizeForTarget({ "\ud83d\ude00": "\ud83d\ude00" })).toBe(
			'{"😀":"😀"}',
		);
	});
});

describe("TC-834..844 TypeScript backend non-disruption", () => {
	/** TC-835: NFR-024-AC-4. Bound by the leading id of the test name. */
	it("TC-835 produces identical packed artifacts after normalizing tar ownership and time", () => {
		const scratch = mkdtempSync(resolve(tmpdir(), "fcd-typescript-pack-"));
		try {
			const pack = (directory: string): Buffer => {
				mkdirSync(directory);
				const output = JSON.parse(
					execFileSync(
						"npm",
						["pack", "--pack-destination", directory, "--json"],
						{
							cwd: root,
							encoding: "utf8",
						},
					),
				) as { filename: string }[];
				expect(output).toHaveLength(1);
				return readFileSync(resolve(directory, output[0].filename));
			};
			const first = pack(resolve(scratch, "first"));
			const second = pack(resolve(scratch, "second"));
			expect(normalizeTarMetadata(first)).toEqual(normalizeTarMetadata(second));
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	});

	/** TC-837: NFR-024-AC-7..NFR-024-AC-9, and the formatter no-op of NFR-024-AC-12. */
	it("TC-837 keeps generated source hermetic, licensed, and formatter-stable", () => {
		for (const { path, text } of fixtureFiles(expected).filter((file) =>
			file.path.endsWith(".ts"),
		)) {
			expect(text, path).toContain(
				"SPDX-License-Identifier: AGPL-3.0-or-later",
			);
			expect(text, path).not.toMatch(
				/@ts-expect-error|:\s*any\b|<any>|\bas\s+any\b/,
			);
			for (const match of text.matchAll(
				/(?:import|export)\s[^"']*from\s["']([^"']+)["']/g,
			))
				expect(match[1], `${path}: non-relative import`).toMatch(/^\./);
		}
		for (const name of readdirSync(
			resolve(root, "src/compiler/backends/typescript-v1"),
		)) {
			if (!name.endsWith(".mjs")) continue;
			const text = readFileSync(
				resolve(root, "src/compiler/backends/typescript-v1", name),
				"utf8",
			);
			const code = text.replace(
				new RegExp(
					`${SLASH}\\*[\\s\\S]*?\\*${SLASH}|${SLASH}${SLASH}.*$`,
					"gm",
				),
				"",
			);
			expect(code, name).not.toMatch(
				/\.localeCompare\s*\(|process\.cwd\s*\(|process\.env\b|from\s+["']node:(?:fs|net|http)["']|\bDate\s*\(/,
			);
		}
		const scratch = mkdtempSync(resolve(tmpdir(), "fcd-typescript-format-"));
		try {
			const copied = resolve(scratch, "expected");
			cpSync(expected, copied, { recursive: true });
			const sourcePaths = fixtureFiles(copied)
				.filter((file) => file.path.endsWith(".ts"))
				.map((file) => resolve(copied, file.path));
			execFileSync(
				resolve(root, "node_modules/.bin/biome"),
				["format", "--write", ...sourcePaths],
				{ cwd: root, stdio: "pipe" },
			);
			expect(
				generatedFiles(copied).filter((file) => file.path.endsWith(".ts")),
			).toEqual(
				generatedFiles(expected).filter((file) => file.path.endsWith(".ts")),
			);
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	});

	// The TC-843 half "ships compiler source but neither fixtures nor a
	// generated package" is deleted with its subject. It packed the root package
	// and asserted `exports` named no `src/compiler` path. `737824e` retired the
	// Avro publish path: the manifest is `private: true` with no `exports` and no
	// `files` allowlist, so `npm pack` sweeps the whole tree — `test/fixtures/`
	// and `generated/` included — and the case could only fail (#226).

	/** Trace: TC-842, NFR-025-AC-5. */
	it("keeps the exact thirteen-symbol compiler surface", async () => {
		const expected = [
			"CONTRACT_IR_VERSION",
			"SEMANTIC_IR_SCHEMA_VERSION",
			"buildSemanticIr",
			"compilePackage",
			"compileSemanticIr",
			"diffSemanticContract",
			"emitRust",
			"emitTypeScript",
			"inspectIr",
			"normalizeIr",
			"normalizeJsonSchemaForPython",
			"readContractIr",
			"runFrontend",
		];
		const names = Object.keys(await import("../src/compiler/index.mjs")).sort();
		expect(names).toEqual(expected);
		const scratch = mkdtempSync(resolve(tmpdir(), "fcd-compiler-exports-"));
		try {
			const module = resolve(scratch, "added.mjs");
			writeFileSync(
				module,
				`export * from ${JSON.stringify(pathToFileURL(resolve(root, "src/compiler/index.mjs")).href)};\nexport const injected = 1;\n`,
			);
			const added = Object.keys(
				await import(/* @vite-ignore */ pathToFileURL(module).href),
			).sort();
			expect(added).toContain("injected");
			expect(added).not.toEqual(expected);
		} finally {
			rmSync(scratch, { recursive: true, force: true });
		}
	});
});
