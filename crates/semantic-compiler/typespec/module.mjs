// Run the locked JSON Schema emitter in memory. Module sources are data.
// Resolve both published imports against the compiler's own installation.

import { readFile, realpath } from "node:fs/promises";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import {
	compile,
	createSourceFile,
	MANIFEST,
	NodeHost,
} from "@typespec/compiler";
import { getBaseUri } from "@typespec/json-schema";

const [source, core, namespace] = process.argv.slice(2);
const here = dirname(fileURLToPath(import.meta.url));
const entry = join(here, "module-entry.tsp");
const kernel = join(here, "module-core.tsp");
const output = join(here, "module-emitted");
const virtual = new Map([
	[entry, await readFile(source, "utf8")],
	[kernel, await readFile(core, "utf8")],
]);
const compiler = await realpath(NodeHost.getExecutionRoot());
const emitter = await realpath(
	join(here, "../../../node_modules/@typespec/json-schema"),
);
const allowed = (file) =>
	[compiler, emitter].some((root) => file.startsWith(`${root}/`));
const documents = new Map();
const host = {
	...NodeHost,
	async readFile(path) {
		if (virtual.has(path)) return createSourceFile(virtual.get(path), path);
		const file = await realpath(path);
		if (!allowed(file) && file !== resolve(here, "../../../package.json"))
			throw Error(`unexpected TypeSpec input ${file}`);
		return NodeHost.readFile(file);
	},
	async getJsImport(path) {
		const file = await realpath(path);
		if (!allowed(file)) throw Error(`unexpected compiler plugin ${file}`);
		return NodeHost.getJsImport(file);
	},
	async readUrl() {
		throw Error("remote import refused");
	},
	async mkdirp() {},
	async writeFile(path, contents) {
		if (dirname(path) !== output || !path.endsWith(".json"))
			throw Error(`unexpected emitted path ${path}`);
		documents.set(basename(path), JSON.parse(contents));
	},
	async rm() {
		throw Error("delete refused");
	},
	async realpath(path) {
		return virtual.has(path) ? path : NodeHost.realpath(path);
	},
	async stat(path) {
		return virtual.has(path)
			? { isFile: () => true, isDirectory: () => false }
			: NodeHost.stat(path);
	},
};
if (MANIFEST.version !== "1.19.0") throw Error("wrong compiler version");
// Resolve package imports by their parsed syntax instead of matching comments
// or rewriting occurrences in literals and descriptions.
const { parse, SyntaxKind } = await import("@typespec/compiler/ast");
for (const [file, text] of virtual) {
	const imports = parse(text).statements.filter(
		(s) => s.kind === SyntaxKind.ImportStatement,
	);
	let input = text;
	for (const statement of imports.reverse()) {
		if (statement.path.value === "@typespec/json-schema") continue;
		if (file !== entry || statement.path.value !== "@agent-ix/semantic-core")
			throw Error(`unsupported TypeSpec import ${statement.path.value}`);
		input =
			input.slice(0, statement.path.pos) +
			'"./module-core.tsp"' +
			input.slice(statement.path.end);
	}
	virtual.set(file, input);
}
const program = await compile(host, entry, {
	outputDir: output,
	emit: ["@typespec/json-schema"],
	options: {
		"@typespec/json-schema": {
			"file-type": "json",
			"emitter-output-dir": output,
		},
	},
});
if (program.hasError())
	throw Error(program.diagnostics.map((d) => d.message).join("\n"));
let selected = program.getGlobalNamespaceType();
for (const part of namespace.split(".")) {
	selected = selected.namespaces.get(part);
	if (!selected) throw Error(`missing module namespace ${namespace}`);
}
const base = getBaseUri(program, selected);
if (!base) throw Error(`no JSON Schema base for ${namespace}`);
const owned = new Set(
	[selected.models, selected.enums, selected.unions, selected.scalars].flatMap(
		(items) => [...items.keys()].map((name) => `${name}.json`),
	),
);
const picked = [...documents].filter(
	([name, doc]) => owned.has(name) && doc.$id === new URL(name, base).href,
);
if (!picked.length) throw Error(`no emitted declarations for ${namespace}`);
// Local references inside an emitter extension such as allOf may be
// relative. Normalize against the selected namespace before offline lookup.
process.stdout.write(
	JSON.stringify(Object.fromEntries(picked), (key, value) =>
		key === "$ref" && typeof value === "string" && owned.has(value)
			? new URL(value, base).href
			: value,
	),
);
