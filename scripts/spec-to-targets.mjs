/**
 * The end-to-end spec path, run as one gate (EPIC #100 criterion 2).
 *
 * The criterion is that a repository `spec/` tree reaches generated types in
 * Rust, TypeScript, Python and JSON Schema, demonstrated end to end on one real
 * bundle. Every piece of that chain already had a gate of its own — the Rust
 * lift has its goldens, each backend has its expected package — and none of
 * them asserts that the chain joins up. A backend whose input arrives from a
 * hand-written IR fixture is not evidence that the frontend's output is
 * admissible to it, which is exactly the join this repository has broken twice.
 *
 * So this runs the real thing: the lift writes an IR document from markdown,
 * and that document, not a fixture, is what every target generates from.
 *
 * `--compile` additionally proves each target's *output* is admissible to a
 * real toolchain, not only that the generator reported zero blocking
 * diagnostics: `cargo build`/`clippy` on the Rust crate (offline, in a scratch
 * copy outside the repo so nothing here dirties the tree or the workspace),
 * `tsc --strict --noEmit` on the TypeScript package, a real Python import of
 * each Python package (not a syntax-only `py_compile`, so a pydantic/dataclass
 * decorator error surfaces here), and an Ajv 2020-12 compile of every emitted
 * JSON Schema. Both fixture runs in `make spec-to-targets` select this mode.
 * It needs `cargo`, `poetry` and a Python 3.13 interpreter on PATH.
 */
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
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
import { basename, join, resolve } from "node:path";
import Ajv2020 from "ajv/dist/2020.js";
import addFormats from "ajv-formats";

const TARGETS = [
	"typescript",
	"rust",
	"json-schema",
	"python-pydantic-v2",
	"python-dataclass",
	"java",
	"csharp",
	"c99",
];

/** The capacities the C99 package takes where the bundle's model states none. */
const C99_BOUNDS = {
	stringBytes: 256,
	bytes: 256,
	items: 16,
	mapEntries: 16,
	depth: 32,
	nodes: 16,
	rawJsonBytes: 1024,
};

const REPO_ROOT = resolve(import.meta.dirname, "..");
const compiler = process.env.SEMANTIC_COMPILER_BIN;
const compilerArgs = compiler
	? []
	: [
			"run",
			"--quiet",
			"--offline",
			"--locked",
			"-j",
			"4",
			"-p",
			"agent-ix-semantic-compiler",
			"--bin",
			"semantic-compiler",
			"--",
		];

const [irPath, stagingRoot, compileFlag] = process.argv.slice(2);
if (!irPath || !stagingRoot) {
	console.error(
		"usage: node scripts/spec-to-targets.mjs <semantic-ir.json> <staging root> [--compile]",
	);
	process.exit(2);
}
if (compileFlag !== undefined && compileFlag !== "--compile") {
	console.error(`unknown third argument: ${compileFlag}`);
	process.exit(2);
}
const compile = compileFlag === "--compile";

/** A scratch directory outside the repo, so a compile step cannot dirty the tree. */
function scratchDir(prefix) {
	return mkdtempSync(join(tmpdir(), `spec-to-targets-${prefix}-`));
}

/**
 * `cargo build` then `cargo clippy -D warnings`, offline, over a scratch copy
 * of the generated crate — the same offline-scratch pattern
 * `scripts/check-semantic-kernel-crate.mjs` uses for the kernel crate.
 */
function compileRust(outRoot) {
	if (spawnSync("cargo", ["--version"], { encoding: "utf8" }).status !== 0) {
		return ["rust: cargo is not on PATH, so the compile check cannot run"];
	}
	const scratch = scratchDir("rust");
	try {
		const crate = join(scratch, "crate");
		cpSync(outRoot, crate, { recursive: true });
		const env = {
			...process.env,
			CARGO_TARGET_DIR: join(scratch, "target"),
			CARGO_NET_OFFLINE: "true",
		};
		const manifestPath = join(crate, "Cargo.toml");
		const lock = spawnSync(
			"cargo",
			["generate-lockfile", "--offline", "--manifest-path", manifestPath],
			{ encoding: "utf8", env },
		);
		if (lock.status !== 0) {
			return [
				`rust: offline lockfile resolve failed:\n${lock.stdout}${lock.stderr}`,
			];
		}
		const build = spawnSync(
			"cargo",
			["build", "--offline", "--locked", "--manifest-path", manifestPath],
			{ encoding: "utf8", env },
		);
		if (build.status !== 0) {
			return [`rust: cargo build failed:\n${build.stdout}${build.stderr}`];
		}
		const clippy = spawnSync(
			"cargo",
			[
				"clippy",
				"--offline",
				"--locked",
				"--manifest-path",
				manifestPath,
				"--all-targets",
				"--",
				"-D",
				"warnings",
			],
			{ encoding: "utf8", env },
		);
		if (clippy.status !== 0) {
			return [`rust: cargo clippy failed:\n${clippy.stdout}${clippy.stderr}`];
		}
		return [];
	} finally {
		rmSync(scratch, { recursive: true, force: true });
	}
}

/** `tsc --strict --noEmit` over the package entry point, resolving `.js`-suffixed ESM imports. */
function compileTypescript(outRoot) {
	const tsc = join(REPO_ROOT, "node_modules", ".bin", "tsc");
	const result = spawnSync(
		tsc,
		[
			"--ignoreConfig",
			"--noEmit",
			"--strict",
			"--module",
			"NodeNext",
			"--moduleResolution",
			"NodeNext",
			"--target",
			"ES2022",
			join(outRoot, "index.ts"),
		],
		{ encoding: "utf8" },
	);
	if (result.status !== 0) {
		return [
			`typescript: tsc --strict reported errors:\n${result.stdout}${result.stderr}`,
		];
	}
	return [];
}

/**
 * A real import of the generated package, not a syntax-only check: relative
 * imports between the emitted modules (`from .Sys import Sys`) need a package
 * whose `__path__` is the output directory, which `submodule_search_locations`
 * gives it regardless of the directory's own name (`python-pydantic-v2` is not
 * a valid Python identifier).
 */
function compilePython(target, outRoot) {
	if (spawnSync("poetry", ["--version"], { encoding: "utf8" }).status !== 0) {
		return [
			`${target}: poetry is not on PATH, so the compile check cannot run`,
		];
	}
	const script = [
		"import importlib.util, sys",
		`spec = importlib.util.spec_from_file_location("spec_to_targets_${target.replace(/-/g, "_")}", ${JSON.stringify(join(outRoot, "__init__.py"))}, submodule_search_locations=[${JSON.stringify(outRoot)}])`,
		"module = importlib.util.module_from_spec(spec)",
		"sys.modules[spec.name] = module",
		"spec.loader.exec_module(module)",
	].join("\n");
	const result = spawnSync("poetry", ["run", "python3", "-c", script], {
		encoding: "utf8",
		cwd: REPO_ROOT,
	});
	if (result.status !== 0) {
		return [`${target}: import failed:\n${result.stdout}${result.stderr}`];
	}
	return [];
}

/** Every emitted schema, compiled together by Ajv 2020-12, the same way `test/json-schema-backend.test.ts` proves the backend's own output compiles. */
function compileJsonSchema(outRoot) {
	const problems = [];
	const names = readdirSync(outRoot).filter(
		(name) => name.endsWith(".json") && name !== "index.json",
	);
	const ajv = new Ajv2020({ strict: false });
	addFormats(ajv);
	const schemas = [];
	for (const name of names) {
		try {
			schemas.push(JSON.parse(readFileSync(join(outRoot, name), "utf8")));
		} catch (error) {
			problems.push(`json-schema: ${name} did not parse: ${error.message}`);
		}
	}
	for (const schema of schemas) {
		try {
			ajv.addSchema(schema);
		} catch (error) {
			problems.push(
				`json-schema: ${schema.$id ?? "(no $id)"} did not compile: ${error.message}`,
			);
		}
	}
	for (const schema of schemas) {
		try {
			if (!ajv.getSchema(schema.$id)) {
				problems.push(`json-schema: ${schema.$id} did not compile`);
			}
		} catch (error) {
			problems.push(
				`json-schema: ${schema.$id} did not compile: ${error.message}`,
			);
		}
	}
	return problems;
}

/** The verified toolchain files of this host, by their lock role. */
function verifiedArtifacts() {
	const lock = JSON.parse(
		readFileSync(
			join(REPO_ROOT, "crates/export-toolchain/export-toolchain.lock"),
			"utf8",
		),
	).artifacts;
	const listed = execFileSync(
		"cargo",
		[
			"run",
			"--quiet",
			"--offline",
			"--locked",
			"-p",
			"agent-ix-export-toolchain",
			"--",
			"verify",
		],
		{ cwd: REPO_ROOT, encoding: "utf8" },
	)
		.trim()
		.split("\n")
		.map((line) => line.split(" "));
	return (role) =>
		listed
			.filter(([name, version]) =>
				lock.some(
					(entry) =>
						entry.role === role &&
						entry.name === name &&
						entry.version === version,
				),
			)
			.map(([, version, ...path]) => ({ version, path: path.join(" ") }));
}

/** Compiles the Java package against the pinned JDK and Jackson jars. */
function compileJava(outRoot) {
	const found = verifiedArtifacts();
	const [jdk] = found("jdk");
	const home = join(jdk.path, "..", "unpacked", `jdk-${jdk.version}`);
	const javac = join(
		home,
		process.platform === "darwin" ? "Contents/Home/bin/javac" : "bin/javac",
	);
	const sources = readdirSync(outRoot, { recursive: true })
		.filter((name) => String(name).endsWith(".java"))
		.map((name) => join(outRoot, String(name)));
	const classes = mkdtempSync(join(tmpdir(), "spec-to-targets-java-"));
	try {
		execFileSync(
			javac,
			[
				"-encoding",
				"utf8",
				"--release",
				"17",
				"-nowarn",
				"-d",
				classes,
				"-cp",
				found("java-runtime")
					.map((entry) => entry.path)
					.join(":"),
				...sources,
			],
			{ stdio: "pipe" },
		);
		return [];
	} catch (error) {
		return [`java: ${error.stderr ?? error.message}`];
	} finally {
		rmSync(classes, { recursive: true, force: true });
	}
}

/**
 * Restores the C# package in locked mode from a folder of the locked packages
 * and builds it with the pinned SDK.
 */
function compileCsharp(outRoot) {
	const found = verifiedArtifacts();
	const [sdk] = found("dotnet-sdk");
	const dotnet = join(sdk.path, "..", "unpacked", "dotnet");
	const scratch = scratchDir("csharp");
	try {
		const project = join(scratch, "package");
		const feed = join(scratch, "feed");
		cpSync(outRoot, project, { recursive: true });
		mkdirSync(feed);
		for (const { path } of found("csharp-runtime")) {
			cpSync(path, join(feed, basename(path)));
		}
		writeFileSync(
			join(scratch, "nuget.config"),
			'<configuration><packageSources><clear/><add key="locked" value="feed"/></packageSources></configuration>',
		);
		const env = {
			HOME: scratch,
			DOTNET_CLI_HOME: scratch,
			NUGET_PACKAGES: join(scratch, "packages"),
			DOTNET_CLI_TELEMETRY_OPTOUT: "1",
			DOTNET_SYSTEM_GLOBALIZATION_INVARIANT: "1",
			HTTP_PROXY: "http://127.0.0.1:9",
			HTTPS_PROXY: "http://127.0.0.1:9",
		};
		for (const args of [
			["restore", "--locked-mode"],
			[
				"build",
				"--no-restore",
				"-nodeReuse:false",
				"-p:UseSharedCompilation=false",
			],
		]) {
			execFileSync(dotnet, args, { cwd: project, env, stdio: "pipe" });
		}
		return [];
	} catch (error) {
		return [`csharp: ${error.stdout ?? ""}${error.stderr ?? error.message}`];
	} finally {
		rmSync(scratch, { recursive: true, force: true });
	}
}

/** Compiles the C99 package with the strict flags of its contract. */
function compileC99(outRoot) {
	const scratch = scratchDir("c99");
	try {
		for (const name of readdirSync(outRoot)) {
			if (name.endsWith(".c")) {
				execFileSync(
					"cc",
					[
						"-std=c99",
						"-pedantic",
						"-Wall",
						"-Wextra",
						"-Werror",
						"-c",
						join(outRoot, name),
						"-o",
						join(scratch, `${name}.o`),
					],
					{ stdio: "pipe" },
				);
			}
		}
		return [];
	} catch (error) {
		return [`c99: ${error.stderr ?? error.message}`];
	} finally {
		rmSync(scratch, { recursive: true, force: true });
	}
}

/** The arguments a target needs beyond the document and the output. */
function targetArgs(target) {
	if (target !== "c99") return [];
	const path = join(scratchDir("c99-bounds"), "bounds.json");
	writeFileSync(path, JSON.stringify(C99_BOUNDS));
	return ["--c99-bounds", path];
}

const COMPILERS = {
	rust: compileRust,
	typescript: compileTypescript,
	"json-schema": compileJsonSchema,
	"python-pydantic-v2": (outRoot) =>
		compilePython("python-pydantic-v2", outRoot),
	"python-dataclass": (outRoot) => compilePython("python-dataclass", outRoot),
	java: compileJava,
	csharp: compileCsharp,
	c99: compileC99,
};

const countFiles = (dir) => {
	let total = 0;
	for (const entry of readdirSync(dir)) {
		const path = join(dir, entry);
		total += statSync(path).isDirectory() ? countFiles(path) : 1;
	}
	return total;
};

const irBytes = readFileSync(irPath);
const ir = JSON.parse(irBytes.toString("utf8"));
const inputSha256 = createHash("sha256").update(irBytes).digest("hex");
const failures = [];
const rows = [];

/** Implements: FR-131-AC-9. */
function assertLiftBytes() {
	assert.deepEqual(
		readFileSync(irPath),
		irBytes,
		`lifted IR changed at ${irPath}`,
	);
}

for (const target of TARGETS) {
	const outRoot = resolve(stagingRoot, target);
	let manifest;
	try {
		assertLiftBytes();
		manifest = JSON.parse(
			execFileSync(
				compiler ?? "cargo",
				[
					...compilerArgs,
					"generate",
					"--ir",
					resolve(irPath),
					"--target",
					target,
					"--out-root",
					outRoot,
					...targetArgs(target),
				],
				{ cwd: REPO_ROOT, encoding: "utf8" },
			),
		);
		assertLiftBytes();
	} catch (error) {
		failures.push(
			`${target}: generate failed: ${error.stderr || error.message}`,
		);
		continue;
	}

	const blocking = (manifest.diagnostics ?? []).filter(
		(entry) => entry.severity !== "info" && entry.severity !== "warning",
	);
	if (blocking.length > 0) {
		failures.push(
			`${target}: ${blocking.length} blocking diagnostic(s): ${blocking
				.map((entry) => entry.code)
				.join(", ")}`,
		);
	}

	let files = 0;
	try {
		files = countFiles(outRoot);
	} catch {
		files = 0;
	}
	if (files === 0) {
		failures.push(`${target}: generated no files`);
	}

	if (compile && files > 0) {
		failures.push(...COMPILERS[target](outRoot));
	}

	rows.push({ target, files });
}

console.log(
	`lifted ${ir.types.length} type(s) from ${ir.package.identity} at contract ${ir.contractVersion}`,
);
console.log(`  shared lift SHA-256: ${inputSha256}`);
for (const row of rows) {
	console.log(
		`  ${row.target.padEnd(20)} ${String(row.files).padStart(3)} file(s)`,
	);
}

if (ir.types.length === 0) {
	failures.push(
		"the bundle lifted zero types, so every target below generated over an empty population",
	);
}

if (failures.length > 0) {
	console.error("\nspec-to-targets failed:");
	for (const failure of failures) console.error(`  - ${failure}`);
	process.exit(1);
}
console.log("\nspec-to-targets: the spec path reaches every target.");
