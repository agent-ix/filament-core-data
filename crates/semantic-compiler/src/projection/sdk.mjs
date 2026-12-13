// Thin bindings to official SDKs. Rust owns selection and output publication.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [action, root] = process.argv.slice(1);
const request = JSON.parse(readFileSync(0, "utf8"));
function requirePins(pins) {
	for (const [name, version] of Object.entries(pins)) {
		const path = join("node_modules", name, "package.json");
		let actual;
		try {
			actual = JSON.parse(readFileSync(path, "utf8")).version;
		} catch {}
		if (actual !== version) {
			console.error(
				`Expected ${name}@${version}, found ${actual ?? "no installation"}`,
			);
			process.exit(3);
		}
	}
}

async function arrowSchema() {
	requirePins({ "apache-arrow": "21.2.0" });
	const arrow = await import("apache-arrow");
	const fields = request.fields.map(
		(f) =>
			new arrow.Field(
				f.name,
				new arrow[f.type](),
				f.nullable,
				new Map([["identity", f.identity]]),
			),
	);
	const schema = new arrow.Schema(
		fields,
		new Map([["export", request.export]]),
	);
	const path = join(root, "schema.arrow");
	writeFileSync(path, arrow.tableToIPC(new arrow.Table(schema), "file"));
	const result = arrow.tableFromIPC(readFileSync(path)).schema;
	return {
		export: result.metadata.get("export"),
		fields: result.fields.map((f) => ({
			name: f.name,
			type: f.type.toString(),
			nullable: f.nullable,
			identity: f.metadata.get("identity"),
		})),
	};
}

if (action === "arrow") console.log(JSON.stringify(await arrowSchema()));

// The SDK reads a closed .tsp source set. No request-specified JavaScript or
// configuration is loaded, including through relative imports.
async function emit() {
	requirePins(request.pins);
	const { parse, SyntaxKind } = await import("@typespec/compiler/ast");
	const { compile, NodeHost } = await import("@typespec/compiler");
	const { resolve, dirname, relative } = await import("node:path");
	const { mkdirSync, symlinkSync, readdirSync } = await import("node:fs");
	const { source, format } = request;
	const directory = join(root, "source");
	mkdirSync(directory);
	symlinkSync(resolve("node_modules"), join(root, "node_modules"), "junction");
	for (const [name, body] of Object.entries(source.files)) {
		const file = join(directory, name);
		for (const statement of parse(body).statements) {
			if (statement.kind !== SyntaxKind.ImportStatement) continue;
			const dep = statement.path.value;
			if (
				[
					"@typespec/json-schema",
					"@typespec/versioning",
					"@typespec/protobuf",
				].includes(dep)
			)
				continue;
			const member = relative(directory, resolve(dirname(file), dep));
			if (!dep.startsWith(".") || !Object.hasOwn(source.files, member))
				throw Error(`unexpected TypeSpec import: ${dep}`);
		}
		mkdirSync(dirname(file), { recursive: true });
		writeFileSync(file, body, { flag: "wx" });
	}
	const emitter =
		format === "json" ? "@typespec/json-schema" : "@typespec/protobuf";
	const options =
		format === "json"
			? {
					"file-type": "json",
					emitAllRefs: true,
					"seal-object-schemas": true,
					"polymorphic-models-strategy": "oneOf",
					bundleId: "semantic",
				}
			: { "omit-unreachable-types": false };
	const program = await compile(NodeHost, join(directory, "main.tsp"), {
		emit: [emitter],
		outputDir: join(root, "output"),
		options: { [emitter]: options },
	});
	if (program.hasError())
		throw Error(program.diagnostics.map((d) => d.message).join("\n"));
	const emitted = readdirSync(join(root, "output", emitter), {
		recursive: true,
		withFileTypes: true,
	}).filter((entry) => entry.isFile());
	if (emitted.length !== 1)
		throw Error("Projection requires one complete official bundle");
	const [model] = program.resolveTypeReference(source.model);
	if (model?.kind !== "Model") throw Error("missing TypeSpec model");
	if (format === "json") {
		const { getId, findBaseUri } = await import("@typespec/json-schema");
		const id = getId(program, model) ?? `${model.name}.json`;
		const base = findBaseUri(program, model);
		if ((base ? new URL(id, base).href : id) !== request.schemaId)
			throw Error("Schema ID does not identify the selected TypeSpec model");
	}
	const names = [...model.properties.keys()].sort();
	if (format === "json") return { names };
	const { $package, $field } = await import("@typespec/protobuf");
	const ns = model.namespace;
	const owner = ns?.decorators.find((entry) => entry.decorator === $package);
	const packageName =
		owner?.args[0]?.jsValue?.properties?.get("name")?.type?.value;
	if (
		!packageName ||
		ns.models.get(model.name) !== model ||
		compilerType(model) !== source.model
	)
		throw Error("Selected model is not a declared Protobuf package member");
	const properties = [...model.properties.values()].map((property) => {
		const id = property.decorators.find((entry) => entry.decorator === $field)
			?.args[0]?.jsValue;
		if (!Number.isInteger(id))
			throw Error("Missing explicit Protobuf field number");
		let type = property.type;
		while (type.baseScalar) {
			if (
				type.namespace?.name === "TypeSpec" ||
				type.namespace?.name === "Protobuf"
			)
				break;
			type = type.baseScalar;
		}
		return [
			property.name,
			{ id, optional: property.optional, type: compilerType(type) },
		];
	});
	return {
		names,
		packageName,
		message: model.name,
		fields: Object.fromEntries(properties),
	};
}

function compilerType(type) {
	const parts = [type.name];
	for (let ns = type.namespace; ns?.name; ns = ns.namespace)
		parts.unshift(ns.name);
	return parts.join(".");
}

async function validateJson() {
	requirePins(request.pins);
	const { default: Ajv } = await import("ajv/dist/2020.js");
	const { default: addFormats } = await import("ajv-formats");
	const validator = new Ajv({ strict: false, allErrors: true });
	addFormats(validator);
	for (const schema of request.definitions) validator.addSchema(schema);
	for (const schema of request.definitions)
		if (!validator.getSchema(schema.$id))
			throw Error(`unresolved ${schema.$id}`);
	const validate = validator.getSchema(request.fixture.schemaId);
	return {
		positive: validate(request.fixture.valid),
		negative: validate(request.fixture.invalid),
	};
}
async function descriptor() {
	requirePins(request.pins);
	const { default: protobuf } = await import("protobufjs");
	const parsed = protobuf.parse(request.proto, { keepCase: true });
	parsed.root.resolveAll();
	return {
		package: parsed.package,
		definitions: parsed.root.lookup(parsed.package).toJSON().nested,
	};
}
if (action === "emit") console.log(JSON.stringify(await emit()));
if (action === "json") console.log(JSON.stringify(await validateJson()));
if (action === "protobuf") console.log(JSON.stringify(await descriptor()));
