// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent IX

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";
import { describe, expect, it } from "vitest";
import { readSemanticIr } from "./semantic-ir-v1-1-reader";

// FR-148 over the FSpec vectors
// `proposals/checked-package-v2/model-option-type-vectors.json` (OP-01 to
// OP-41), read in place from the sibling filament-specification checkout and
// never copied: FSPEC_REPO overrides the checkout location. The vectors live in
// another repository, so the suite runs only where that checkout is present
// (a developer machine); it is skipped where it is absent (this repository's CI).

type Json = Record<string, any>;

const FILE = "proposals/checked-package-v2/model-option-type-vectors.json";
// The sibling checkout of the main FCD clone, found through the git common
// directory so a linked worktree resolves the same repository.
const common = execFileSync("git", ["rev-parse", "--git-common-dir"], {
	encoding: "utf8",
}).trim();
const repo = resolve(
	process.env.FSPEC_REPO ??
		resolve(common, "..", "..", "filament-specification"),
);
const vectorsPath = resolve(repo, FILE);
const available = existsSync(vectorsPath);
const vectors = (
	available ? JSON.parse(readFileSync(vectorsPath, "utf8")) : {}
) as Json;

const SOURCE = "ix://acme/optionals/source";
const MODEL = "agent-ix/filament-model";
const origin = () => ({
	generated: {
		generatorIdentity: "ix://acme/optionals/vector-author",
		generatorVersion: "1.0.0",
		inputIdentities: [SOURCE],
	},
});
const leaf = (identity: string) => identity.split("/").pop() as string;
const once = { lower: 1, upper: 1, ordered: false, unique: true };

function patch(document: Json, operations: Json[]): void {
	for (const operation of operations) {
		const path = (operation.path as string)
			.split("/")
			.slice(1)
			.map((token) => token.replace(/~1/g, "/").replace(/~0/g, "~"));
		const last = path.pop() as string;
		let node = document;
		for (const token of path) node = node[token];
		if (Array.isArray(node)) {
			if (operation.op === "add")
				last === "-"
					? node.push(operation.value)
					: node.splice(Number(last), 0, operation.value);
			else node[Number(last)] = operation.value;
		} else if (operation.op === "remove") delete node[last];
		else node[last] = operation.value;
	}
}

const field = (owner: string, source: Json) => ({
	identity: `${owner}/${source.name}`,
	name: source.name,
	typeRef: source.typeRef,
	presence: source.presence,
	nullable: false,
	defaultKind: "none",
	multiplicity: {
		lower: Number(source.multiplicity.lower),
		upper: Number(source.multiplicity.upper),
		ordered: source.multiplicity.ordered,
		unique: source.multiplicity.unique,
	},
	origin: origin(),
});

const operation = (owner: string, source: Json) => ({
	identity: `${owner}/${source.name}`,
	name: source.name,
	params: (source.params ?? []).map((param: Json) => ({
		identity: `${owner}/${source.name}/${param.name}`,
		name: param.name,
		typeRef: param.typeRef,
		presence: "required",
		nullable: false,
		defaultKind: "none",
		multiplicity: once,
		origin: origin(),
	})),
	pre: [],
	post: [],
	origin: origin(),
	...(source.returns
		? {
				returns: {
					typeRef: source.returns.typeRef,
					multiplicity: once,
					nullable: false,
				},
			}
		: {}),
});

const constraint = (source: Json) => ({
	identity: source.identity,
	keyword: source.keyword,
	operands: source.operands,
	appliesTo: source.appliesTo,
	diagnosticCode: "agent-ix.semantic-ir.INVALID_OPERAND",
	origin: origin(),
});

const definition = (node: string, kind: unknown, extra: Json): Json => ({
	identity: node,
	displayName: leaf(node),
	kind,
	roles: [],
	origin: origin(),
	constraints: [],
	extensions: [],
	unknownPolicy: "reject",
	...extra,
});

/** The FSpec `domain_package` projection as a `2.0.0` Semantic IR. */
function irOf(projection: Json): Json {
	const list = (name: string): Json[] => projection[name] ?? [];
	const types: Json[] = [];
	const constructs: Json[] = [];
	for (const e of list("record_types"))
		types.push(
			definition(e.node, "record", {
				fields: e.fields.map((f: Json) => field(e.node, f)),
			}),
		);
	for (const e of list("option_types")) {
		const extra: Json = {};
		for (const [name, value] of Object.entries(e)) {
			if (name === "node") continue;
			extra[name] =
				name === "fields"
					? (value as Json[]).map((f) => field(e.node, f))
					: name === "operations"
						? (value as Json[]).map((o) => operation(e.node, o))
						: name === "constraints"
							? (value as Json[]).map(constraint)
							: value;
		}
		types.push(definition(e.node, "option", extra));
	}
	for (const e of list("aliases"))
		types.push(definition(e.node, "alias", { target: e.target }));
	for (const e of list("sequence_types"))
		types.push(definition(e.node, "sequence", { items: e.items }));
	for (const e of list("map_types"))
		types.push(definition(e.node, "map", { values: e.values }));
	const tuple = { module: MODEL, name: "tuple_value_type" };
	for (const e of list("tuple_types"))
		types.push(
			definition(e.node, tuple, {
				positions: e.positions.map((p: Json) => ({
					identity: `${e.node}/p${p.ordinal}`,
					typeRef: p.typeRef,
					origin: origin(),
				})),
			}),
		);
	if (list("tuple_types").length)
		constructs.push({
			kind: tuple,
			moduleVersion: "1.0.0",
			construct: {
				identity: "none",
				shape: "tuple",
				members: {
					positions: "required",
					fields: "forbidden",
					operations: "forbidden",
				},
				references: {},
				rules: [],
				meaning: "filament.meaning.model.tuple-value-type/v1",
			},
		});
	for (const e of list("variant_types"))
		types.push(
			definition(e.node, "union", {
				variants: e.cases.map((c: Json) => ({
					identity: `${e.node}/${c.name}`,
					name: c.name,
					...(c.payloadType ? { payloadType: c.payloadType } : {}),
					origin: origin(),
				})),
			}),
		);
	for (const e of list("reference_types"))
		types.push(definition(e.node, "reference", { target: e.target }));
	const namespace = { module: MODEL, name: "namespace" };
	for (const e of list("namespaces"))
		types.push(definition(e.node, namespace, {}));
	if (list("namespaces").length)
		constructs.push({
			kind: namespace,
			moduleVersion: "1.0.0",
			construct: {
				identity: "none",
				shape: "namespace",
				members: { members: "optional" },
				references: {},
				rules: [],
				meaning: "filament.meaning.model.namespace/v1",
			},
		});
	for (const e of list("object_types"))
		types.push(
			definition(e.node, "record", {
				fields: e.fields.map((f: Json) => field(e.node, f)),
				operations: (e.operations ?? []).map((o: Json) => operation(e.node, o)),
			}),
		);
	const top = list("constraints").map(constraint);
	if (top.length) types[0].constraints = top;
	return {
		contractVersion: "2.0.0",
		canonicalization: { algorithm: "rfc8785-v1" },
		source: { identity: SOURCE, version: "1", dialect: "spec-bundle" },
		package: {
			identity: projection.identity,
			version: "1",
			mappingVersions: ["1.0.0"],
			profileVersions: [],
		},
		constructs,
		types,
		occurrences: [],
		extensions: [],
	};
}

const cases = (vectors.intake_cases ?? []) as Json[];
const patched = (entry: Json): Json => {
	const projection = structuredClone(vectors.domain_package);
	patch(projection, entry.patch);
	return projection;
};

/**
 * The vectors whose refusal is a shape defect the published schema decides:
 * the published schema refuses these. The rest (nesting, Clock, unresolved or
 * non-value `inner`, presence, reference, native-name and constraint rows)
 * are decided by the Rust reader (FR-148-AC-3 to AC-5), as FR-147 leaves its
 * tuple construct rules to the Rust reader.
 */
const SCHEMA_ROWS = [
	"OP-23",
	"OP-25",
	"OP-26",
	"OP-27",
	"OP-28",
	"OP-29",
	"OP-30",
	"OP-31",
	"OP-32",
	"OP-34",
	"OP-35",
	"OP-36",
	"OP-37",
	"OP-38",
	"OP-39",
];

describe.skipIf(!available)("FR-148 option value types", () => {
	/** Trace: FR-148-AC-9, FR-148-AC-3, FR-148-AC-4, FR-148-AC-5. */
	it("TC-1896 cross-reader OP-01..OP-41 verdicts agree by reference", () => {
		// OP-01..08 describe eight types of the same admitted document. The
		// Rust accessor gate checks their meanings; verdict-only readers read
		// that document once rather than claim eight accessor executions.
		const rows = [
			{ name: "OP-01..OP-08", expected: { admitted: true }, patch: [] },
			...cases,
		];
		const ajv = new Ajv2020({
			allErrors: true,
			strict: true,
			strictRequired: false,
		});
		addFormats(ajv);
		const schemaRoot = resolve("schema/semantic/v1");
		for (const name of readdirSync(schemaRoot).filter((name) =>
			name.endsWith(".schema.json"),
		))
			ajv.addSchema(
				JSON.parse(readFileSync(resolve(schemaRoot, name), "utf8")),
			);
		const validate = ajv.getSchema(
			"https://schemas.agent-ix.org/filament-core-data/v1/semantic-ir.schema.json",
		);
		if (!validate) throw new Error("missing published IR schema");
		const distinct = (paths: string[]): string[] => [...new Set(paths)].sort();
		const nativePointer = (error: any): string =>
			["required", "additionalProperties"].includes(error.keyword)
				? `${error.instancePath}/${error.params.missingProperty ?? error.params.additionalProperty}`
				: error.instancePath;
		// A false property forbids its entire subtree. Descendant shape
		// errors describe that same foreign member, not additional violations.
		// Distinct siblings and false properties remain separate results.
		const forbiddenOwners = (paths: string[], forbidden: string[]): string[] =>
			distinct(
				paths.map(
					(path) =>
						forbidden
							.filter((owner) => path === owner || path.startsWith(`${owner}/`))
							.sort((a, b) => a.length - b.length)[0] ?? path,
				),
			);
		const ajvPaths = (errors: any[], document: Json): string[] =>
			forbiddenOwners(
				errors
					// Only AJV's conditional wrapper repeats its child violation. Other
					// ancestor defects are independent and must survive normalization.
					.filter(
						(error) =>
							!(
								error.keyword === "if" &&
								error.params.failingKeyword === "then" &&
								errors.some(
									(child) =>
										child !== error &&
										nativePointer(child).startsWith(`${error.instancePath}/`),
								)
							),
					)
					.map((error) => {
						let owner: any = document;
						for (const part of error.instancePath.slice(1).split("/"))
							owner = owner?.[part];
						return error.keyword === "required" &&
							error.params.missingProperty === "inner" &&
							owner?.kind === "option"
							? error.instancePath
							: nativePointer(error);
					}),
				errors
					.filter((error) => error.keyword === "false schema")
					.map(nativePointer),
			);
		const documents = rows.map((entry: Json) => irOf(patched(entry)));
		// A normalization control, not an additional FSpec row: two equally
		// valued forbidden properties must remain two distinct violations.
		const siblingControl = irOf(vectors.domain_package);
		const siblingOwner = siblingControl.types.findIndex(
			(type: Json) => type.kind === "option",
		);
		siblingControl.types[siblingOwner].fields = [];
		siblingControl.types[siblingOwner].operations = [];
		documents.push(siblingControl);
		const python = JSON.parse(
			execFileSync(
				process.env.PYTHON ?? ".venv/bin/python",
				["tests/option_vector_reader.py"],
				{
					input: JSON.stringify(documents),
					encoding: "utf8",
					maxBuffer: 16 * 1024 * 1024,
				},
			),
		) as Json[];
		const failures: string[] = [];
		rows.forEach((entry: Json, index: number) => {
			const document = documents[index];
			const tsSchema = validate(document) ? [] : [...(validate.errors ?? [])];
			const refused = entry.expected.refused;
			let pointer: string | undefined;
			if (refused) {
				const [collection, row, ...rest] = refused.at.slice(1).split("/");
				if (collection === "constraints")
					pointer = `/types/0/constraints/${row}`;
				else {
					const identity = patched(entry)[collection][Number(row)].node;
					pointer = `/types/${document.types.findIndex((type: Json) => type.identity === identity)}/${rest.join("/")}`;
				}
			}
			if (SCHEMA_ROWS.includes(entry.name)) {
				let value: any = document;
				for (const part of (pointer as string).slice(1).split("/"))
					value = value?.[part];
				const at =
					value === undefined
						? pointer?.slice(0, pointer.lastIndexOf("/"))
						: pointer;
				for (const [reader, paths] of [
					["TypeScript", ajvPaths(tsSchema, document)],
					[
						"Python",
						forbiddenOwners(
							python[index].schemaPaths,
							python[index].forbiddenPaths,
						),
					],
				] as const)
					if (JSON.stringify(paths) !== JSON.stringify([at]))
						failures.push(
							`${entry.name} ${reader}: schema locations ${JSON.stringify(paths)}, expected ${at}`,
						);
				// Each reader's published pipeline stops at a schema refusal;
				// applying semantic rules to an invalid shape invents diagnostics.
				return;
			}
			const code = !refused
				? undefined
				: entry.name === "OP-17"
					? "UNRESOLVED_OPTION_INNER"
					: ["OP-18", "OP-19", "OP-41"].includes(entry.name)
						? "INVALID_OPTION_PRESENCE"
						: ["OP-21", "OP-22", "OP-24"].includes(entry.name)
							? "UNRESOLVED_TYPE_REF"
							: entry.name === "OP-40"
								? "CONSTRAINT_NOT_APPLICABLE"
								: "INVALID_OPTION_INNER";
			const expected = code ? [`agent-ix.semantic-ir.${code}`] : [];
			const ts = readSemanticIr(document);
			for (const [reader, found] of [
				["TypeScript", ts],
				["Python", python[index].diagnostics],
			] as const) {
				if (
					JSON.stringify(found.map((d: Json) => d.code)) !==
					JSON.stringify(expected)
				)
					failures.push(`${entry.name} ${reader}: ${JSON.stringify(found)}`);
			}
			if (pointer) {
				const path = pointer.slice(1).replaceAll("/", ".");
				for (const [reader, found] of [
					["TypeScript", ts],
					["Python", python[index].diagnostics],
				] as const)
					if (
						JSON.stringify(found.map((d: Json) => d.path)) !==
						JSON.stringify([path])
					)
						failures.push(`${entry.name} ${reader}: expected path ${path}`);
			}
			if (tsSchema.length || python[index].schemaPaths.length)
				failures.push(`${entry.name}: unexpected schema refusal`);
		});
		validate(siblingControl);
		const siblingPaths = [
			`/types/${siblingOwner}/fields`,
			`/types/${siblingOwner}/operations`,
		];
		for (const [reader, paths] of [
			["TypeScript", ajvPaths([...(validate.errors ?? [])], siblingControl)],
			[
				"Python",
				forbiddenOwners(
					python[rows.length].schemaPaths,
					python[rows.length].forbiddenPaths,
				),
			],
		] as const)
			expect(
				paths,
				`${reader}: distinct equal-valued forbidden properties survive`,
			).toEqual(siblingPaths);

		expect(
			[...vectors.field_type_cases, ...cases]
				.map((entry: Json) => entry.name)
				.sort(),
		).toEqual(
			Array.from(
				{ length: 41 },
				(_, i) => `OP-${String(i + 1).padStart(2, "0")}`,
			).sort(),
		);
		expect(failures).toEqual([]);
	});
});
