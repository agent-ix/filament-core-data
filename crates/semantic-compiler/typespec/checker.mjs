import {
	compile,
	createSourceFile,
	getDoc,
	getNamespaceFullName,
	getSourceLocation,
	isStdNamespace,
	MANIFEST,
	navigateProgram,
	NodeHost,
} from "@typespec/compiler";
import { parse, SyntaxKind } from "@typespec/compiler/ast";
import { createReadStream } from "node:fs";
import { readFile } from "node:fs/promises";
import { dirname, isAbsolute, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

const VERSION = 1;
const MAX_REQUEST = 64 * 1024;
const decoratorSource = fileURLToPath(
	new URL("./lib/main.tsp", import.meta.url),
);
const decoratorModule = resolve(
	dirname(decoratorSource),
	"checker-binding.mjs",
);

// TypeSpec checks the declaration signatures and Rust reads the checked applications.
function transportDecorators(text) {
	const declaration = parse(text);
	const names = declaration.statements
		.filter(
			(statement) =>
				statement.kind === SyntaxKind.DecoratorDeclarationStatement,
		)
		.map((statement) => statement.id.sv);
	return {
		$decorators: {
			"AgentIx.Semantic.Decorators": Object.fromEntries(
				names.map((name) => [name, () => {}]),
			),
		},
	};
}

function boundedInteger(value, maximum) {
	return Number.isSafeInteger(value) && value > 0 && value <= maximum;
}

function validateRequest(request) {
	if (
		request?.version !== VERSION ||
		MANIFEST.version !== "1.15.0" ||
		!Array.isArray(request.roots) ||
		request.roots.length === 0 ||
		request.roots.some(
			(root) => typeof root !== "string" || !isAbsolute(root),
		) ||
		typeof request.entrypoint !== "string" ||
		!isAbsolute(request.entrypoint) ||
		!boundedInteger(request.maxInputBytes, 128 * 1024 * 1024) ||
		!boundedInteger(request.maxOutputBytes, 128 * 1024 * 1024) ||
		!boundedInteger(request.maxNodes, 1_000_000)
	) {
		throw new Error("INVALID_CHECKER_REQUEST");
	}
}

async function readBounded(stream, claim) {
	const chunks = [];
	let length = 0;
	for await (const chunk of stream) {
		claim(chunk.length);
		length += chunk.length;
		chunks.push(chunk);
	}
	return Buffer.concat(chunks, length);
}

function byteBudget(limit) {
	let remaining = limit;
	return (size) => {
		remaining -= size;
		if (remaining < 0) deny("LIMIT_MAX_INPUT_BYTES");
	};
}

function within(root, path) {
	const fromRoot = relative(root, path);
	return (
		fromRoot !== ".." &&
		!fromRoot.startsWith(`..${sep}`) &&
		!isAbsolute(fromRoot)
	);
}

function sourceSpan(target, roots, locateId = false) {
	const location = getSourceLocation(target, { locateId });
	if (!location?.file || location.pos < 0 || location.end < location.pos)
		return undefined;
	const root = roots.findIndex((root) => within(root, location.file.path));
	if (root < 0) return undefined;
	const file = relative(roots[root], location.file.path).split(sep).join("/");
	if (file === "") return undefined;
	const start = location.file.getLineAndCharacterOfPosition(location.pos);
	const end = location.file.getLineAndCharacterOfPosition(location.end);
	return {
		root,
		path: file,
		startLine: start.line + 1,
		startColumn: start.character + 1,
		endLine: end.line + 1,
		endColumn: end.character + 1,
	};
}

function deny(code) {
	throw new Error(code);
}

function checkingHost(
	request,
	roots,
	tool,
	decoratorFile,
	binding,
	implementations,
) {
	const readRoots = [...roots, tool, dirname(decoratorFile)];
	const claimBytes = byteBudget(request.maxInputBytes);
	function allowed(path, candidates) {
		return candidates.some((root) => within(root, path));
	}
	async function canonical(path) {
		const absolute = resolve(path);
		if (!allowed(absolute, readRoots)) deny("PATH_ESCAPE");
		const real = await NodeHost.realpath(absolute);
		if (!allowed(real, readRoots)) deny("PATH_ESCAPE");
		return real;
	}

	return {
		...NodeHost,
		async readFile(path) {
			const real = await canonical(path);
			const bytes = await readBounded(createReadStream(real), claimBytes);
			const text = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
			return createSourceFile(text, real);
		},
		async readDir(path) {
			return (await NodeHost.readDir(await canonical(path))).sort();
		},
		async stat(path) {
			// TypeSpec also probes ancestor package directories during import
			// resolution; do not open them or expose their metadata.
			if (!allowed(resolve(path), readRoots)) {
				throw Object.assign(new Error("declared root has no such path"), {
					code: "ENOENT",
				});
			}
			return NodeHost.stat(await canonical(path));
		},
		realpath: canonical,
		async getJsImport(path) {
			const requested = resolve(path);
			if (requested !== binding && !within(tool, requested))
				deny("UNTRUSTED_MODULE");
			const real = await canonical(requested);
			if (real === binding) return implementations;
			if (!within(tool, real)) deny("UNTRUSTED_MODULE");
			return NodeHost.getJsImport(real);
		},
		async readUrl() {
			deny("PATH_ESCAPE");
		},
		async writeFile() {
			deny("CHECKER_WRITE_REFUSED");
		},
		async mkdirp() {
			deny("CHECKER_WRITE_REFUSED");
		},
		async rm() {
			deny("CHECKER_WRITE_REFUSED");
		},
	};
}

function compare(left, right) {
	if (left < right) return -1;
	return left === right ? 0 : 1;
}

function spanOrder(left, right) {
	return (
		left.root - right.root ||
		compare(left.path, right.path) ||
		left.startLine - right.startLine ||
		left.startColumn - right.startColumn
	);
}

function graph(program, roots, limits) {
	const declarations = [];
	const add = (node) => {
		const span = sourceSpan(node, roots, true);
		if (span !== undefined) declarations.push({ node, span });
	};
	navigateProgram(program, {
		model: add,
		scalar: add,
		enum: add,
		union: add,
		interface: add,
		operation: add,
	});
	declarations.sort(
		(left, right) =>
			spanOrder(left.span, right.span) ||
			compare(left.node.kind, right.node.kind),
	);
	const ids = new Map();
	const pending = [];
	function id(type) {
		if (type === undefined) return undefined;
		if (!ids.has(type)) {
			if (pending.length === limits.maxNodes) deny("LIMIT_MAX_NODES");
			ids.set(type, pending.length);
			pending.push(type);
		}
		return ids.get(type);
	}
	function members(collection) {
		return Array.from(collection?.values() ?? [], id);
	}
	function value(entity) {
		if (entity === undefined) return undefined;
		if (entity.entityKind === "Type") return { kind: "Type", type: id(entity) };
		switch (entity.valueKind) {
			case "StringValue":
			case "BooleanValue":
			case "NullValue":
				return { kind: entity.valueKind, value: entity.value };
			case "NumericValue":
				return { kind: entity.valueKind, text: entity.value.toString() };
			case "EnumValue":
				return { kind: entity.valueKind, type: id(entity.value) };
			case "ArrayValue":
				return { kind: entity.valueKind, items: entity.values.map(value) };
			case "ObjectValue":
				return {
					kind: entity.valueKind,
					fields: Array.from(entity.properties, ([name, member]) => [
						name,
						value(member.value),
					]),
				};
			case "ScalarValue":
				return {
					kind: entity.valueKind,
					type: id(entity.scalar),
					items: entity.value.args.map(value),
				};
			default:
				return {
					kind: "Unsupported",
					checkerKind: entity.valueKind ?? entity.entityKind ?? "unknown",
				};
		}
	}
	function decorators(type) {
		return (type.decorators ?? []).map((application) => ({
			name: application.definition?.name,
			namespace:
				application.definition?.namespace &&
				getNamespaceFullName(application.definition.namespace),
			span: sourceSpan(application.node, roots),
			arguments: application.args.map((argument) => ({
				value: value(argument.value),
				span: sourceSpan(argument.node, roots),
			})),
		}));
	}
	function facts(type) {
		switch (type.kind) {
			case "Model":
				return {
					members: members(type.properties),
					base: id(type.baseModel),
					source: id(type.sourceModel),
					indexer: type.indexer && {
						key: id(type.indexer.key),
						value: id(type.indexer.value),
					},
				};
			case "ModelProperty":
				return {
					type: id(type.type),
					source: id(type.sourceProperty),
					optional: type.optional,
					default: value(type.defaultValue),
				};
			case "Scalar":
				return { base: id(type.baseScalar) };
			case "Enum":
				return { members: members(type.members) };
			case "EnumMember":
				return { value: type.value };
			case "Union":
				return { members: members(type.variants) };
			case "UnionVariant":
				return { type: id(type.type) };
			case "Interface":
				return { members: members(type.operations) };
			case "Operation":
				return {
					members: members(type.parameters.properties),
					type: id(type.returnType),
					source: id(type.sourceOperation),
				};
			case "Tuple":
				return { members: type.values.map(id) };
			default:
				return {};
		}
	}
	const rootsOfGraph = declarations.map(({ node }) => id(node));
	const nodes = [];
	let size = 0;
	for (const type of pending) {
		const row = {
			id: ids.get(type),
			kind: type.kind,
			name: typeof type.name === "string" ? type.name : undefined,
			namespace: type.namespace && getNamespaceFullName(type.namespace),
			standard: type.namespace !== undefined && isStdNamespace(type.namespace),
			span: sourceSpan(type, roots, true),
			documentation: getDoc(program, type),
			decorators: decorators(type),
			...facts(type),
		};
		size += Buffer.byteLength(JSON.stringify(row));
		if (size > limits.maxOutputBytes) deny("LIMIT_MAX_OUTPUT_BYTES");
		nodes.push(row);
	}
	return { roots: [...new Set(rootsOfGraph)], nodes };
}

function checkerDiagnostic(entry, roots) {
	const causes = ["UNTRUSTED_MODULE", "PATH_ESCAPE", "LIMIT_MAX_INPUT_BYTES"];
	return {
		code: entry.code,
		severity: entry.severity,
		message: entry.message,
		refusal: causes.find((code) => entry.message.includes(code)),
		span: sourceSpan(entry.target, roots),
	};
}

async function check(request) {
	validateRequest(request);
	const roots = await Promise.all(
		request.roots.map((path) => NodeHost.realpath(path)),
	);
	const tool = await NodeHost.realpath(NodeHost.getExecutionRoot());
	const decoratorFile = await NodeHost.realpath(decoratorSource);
	const binding = await NodeHost.realpath(decoratorModule);
	const implementations = transportDecorators(
		await readFile(decoratorFile, "utf8"),
	);
	if (!within(roots[0], request.entrypoint)) deny("PATH_ESCAPE");
	const host = checkingHost(
		request,
		roots,
		tool,
		decoratorFile,
		binding,
		implementations,
	);
	const program = await compile(host, request.entrypoint, {
		noEmit: true,
		additionalImports: [decoratorFile],
	});
	const diagnostics = program.diagnostics.map((entry) =>
		checkerDiagnostic(entry, roots),
	);
	if (diagnostics.some((entry) => entry.severity === "error")) {
		return { version: VERSION, diagnostics, roots: [], nodes: [] };
	}
	return { version: VERSION, diagnostics, ...graph(program, roots, request) };
}

try {
	const request = JSON.parse(
		(await readBounded(process.stdin, byteBudget(MAX_REQUEST))).toString(
			"utf8",
		),
	);
	const output = JSON.stringify(await check(request));
	if (Buffer.byteLength(output) > request.maxOutputBytes)
		deny("LIMIT_MAX_OUTPUT_BYTES");
	process.stdout.write(output);
} catch (error) {
	process.stderr.write(`${String(error?.message ?? error).slice(0, 4096)}\n`);
	process.exitCode = 1;
}
