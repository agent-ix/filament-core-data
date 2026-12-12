#!/usr/bin/env node
/** Packages the native Rust artifact and checks its offline consumers (FR-061). */

import { spawnSync } from "node:child_process";
import {
	cpSync,
	mkdirSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = fileURLToPath(new URL("../", import.meta.url));
const COMPILER = process.argv[2];

// ---------------------------------------------------------------------------
// `install-from-artifact` (FR-061)
// ---------------------------------------------------------------------------
//
// The two consumers are built from the *packaged* crate, never from the
// generator's output directory, so that "it generates" and "it is usable" stay
// two separate pieces of evidence. The packaging step is `cargo package
// --offline --no-verify` and nothing else: no `cargo publish`, no
// `--registry`, no `--index`, and no publish `--dry-run`, because a dry-run
// publish still contacts an index and this issue's safety gate forbids crate
// publication outright. Every command this verb runs is recorded and the
// recorded list is checked against those four forbidden forms before the verb
// returns, so the claim is made against the list rather than by reading the
// target by eye (FR-061-AC-11).

/** The scratch root every step of this verb works inside. */
function scratchRoot() {
	const target =
		process.env.CARGO_TARGET_DIR ??
		join(ROOT, "node_modules", ".cache", "rust-target");
	return join(target, "artifact");
}

/**
 * The consumer contract the consumers are built against.
 *
 * It is `conformance/bases/core-2-0.json` plus three constructs the three
 * corpus bases do not carry and FR-061 requires evidence for: a record whose
 * unknown policy is `preserve`, a collection member with a `multiplicity.lower`
 * above zero, and a `required` package extension. Without them three of the
 * eight named invalid classes and the `preserve` round trip would have no value
 * to run against, and the honest report of that is a fixture rather than a
 * softened criterion.
 */
function consumerContract() {
	const path = join(
		ROOT,
		"test",
		"fixtures",
		"rust-serde",
		"consumer-contract.json",
	);
	return JSON.parse(readFileSync(path, "utf8")).ir;
}

/** Emits one crate into `parent/<outputRoot>` and returns its manifest. */
function emitInto(commands, parent, ir) {
	mkdirSync(parent, { recursive: true });
	const input = join(parent, "consumer-input.json");
	const manifest = join(parent, "output-manifest.json");
	writeFileSync(input, JSON.stringify(ir));
	const generated = run(commands, COMPILER, [
		"generate",
		"--target",
		"rust",
		"--ir",
		input,
		"--out-root",
		join(parent, CRATE_DIR_NAME),
		"--manifest",
		manifest,
	]);
	if (!generated.ok)
		throw new Error(`consumer crate generation failed:\n${generated.out}`);
	return JSON.parse(readFileSync(manifest, "utf8"));
}

/**
 * Runs one command, recording it. `expect` is `"success"` or `"failure"`: a
 * rehearsal expects a build to fail, and a rehearsal that quietly succeeded
 * would be evidence of nothing.
 */
function run(record, command, args, options = {}) {
	record.push([command, ...args].join(" "));
	const result = spawnSync(command, args, {
		cwd: options.cwd ?? ROOT,
		encoding: "utf8",
		// The offline claim is enforced twice: every cargo invocation carries
		// `--offline`, and the environment denies the network besides, so a
		// command that forgot the flag still cannot reach a registry.
		env: {
			...process.env,
			CARGO_NET_OFFLINE: "true",
			...(options.env ?? {}),
		},
	});
	if (result.error) {
		return { ok: false, code: null, out: String(result.error.message) };
	}
	return {
		ok: result.status === 0,
		code: result.status,
		out: `${result.stdout ?? ""}${result.stderr ?? ""}`,
	};
}

/** The four command forms this requirement forbids outright. */
const FORBIDDEN_COMMAND_FORMS = Object.freeze([
	{ name: "cargo publish", test: (line) => /\bcargo\s+publish\b/.test(line) },
	{ name: "--registry", test: (line) => line.includes("--registry") },
	{ name: "--index", test: (line) => line.includes("--index") },
	{ name: "a publish --dry-run", test: (line) => line.includes("--dry-run") },
]);

/** Fails where a manifest the change adds does not carry `publish = false`. */
function manifestPublishFalse(problems, path) {
	let text;
	try {
		text = readFileSync(path, "utf8");
	} catch {
		problems.push(`the manifest ${path} was not found`);
		return;
	}
	if (!/^publish\s*=\s*false$/m.test(text)) {
		problems.push(`the manifest ${path} does not carry \`publish = false\``);
	}
}

function installFromArtifact() {
	const problems = [];
	const commands = [];
	const scratch = scratchRoot();
	rmSync(scratch, { recursive: true, force: true });
	mkdirSync(scratch, { recursive: true });

	// 1. Emit the crate the consumers are built against.
	const source = join(scratch, "generated");
	const manifest = emitInto(commands, source, consumerContract());
	if (manifest.state !== "success") {
		process.stderr.write(
			`install-from-artifact: the consumer contract did not generate: ${manifest.state}\n`,
		);
		return 1;
	}
	const crateDir = join(source, CRATE_DIR_NAME);
	process.stdout.write(
		`generated ${manifest.files.length} files for the consumer contract\n`,
	);

	// 2. Package it. This is the only packaging command in the requirement.
	const packageTarget = join(scratch, "package-target");
	const packaged = run(
		commands,
		"cargo",
		["package", "--offline", "--no-verify"],
		{
			cwd: crateDir,
			env: { CARGO_TARGET_DIR: packageTarget },
		},
	);
	if (!packaged.ok) {
		process.stderr.write(`cargo package failed:\n${packaged.out}\n`);
		return 1;
	}

	// 3. Unpack the artifact into the scratch directory the consumers build in.
	const build = join(scratch, "build");
	mkdirSync(build, { recursive: true });
	const tarball = join(packageTarget, "package", `${CRATE_DIR_NAME}.crate`);
	const unpacked = run(commands, "tar", ["-xzf", tarball, "-C", build]);
	if (!unpacked.ok) {
		process.stderr.write(`unpacking the artifact failed:\n${unpacked.out}\n`);
		return 1;
	}

	// 4. Copy the consumers in beside it. Their `path` dependency names a
	//    sibling of themselves inside this directory and reaches nothing in the
	//    generator's tree (FR-061-AC-9).
	for (const consumer of CONSUMERS) {
		cpSync(join(ROOT, "crates", consumer), join(build, consumer), {
			recursive: true,
		});
	}

	// 5. Build and run each consumer. `-D warnings` is passed to the local
	//    crate through `cargo rustc`; a global RUSTFLAGS would also deny
	//    warnings inside `serde` and fail for reasons unrelated to this
	//    backend.
	for (const consumer of CONSUMERS) {
		const cwd = join(build, consumer);
		manifestPublishFalse(problems, join(cwd, "Cargo.toml"));
		const built = run(
			commands,
			"cargo",
			["rustc", "--offline", "-j", "4", "--", "-D", "warnings"],
			{
				cwd,
			},
		);
		if (!built.ok) {
			problems.push(`${consumer} did not build with -D warnings`);
			process.stderr.write(built.out);
			continue;
		}
		const tested = run(
			commands,
			"cargo",
			["test", "--offline", "-j", "4", "--", "--test-threads=4"],
			{ cwd },
		);
		process.stdout.write(tested.out);
		if (!tested.ok)
			problems.push(`${consumer} did not pass its own assertions`);
	}
	manifestPublishFalse(problems, join(build, CRATE_DIR_NAME, "Cargo.toml"));

	// 5b. The offline supply is a supply, not a fallback. The dependency set is
	//     vendored out of the existing cache — no step reaches a registry — the
	//     consumer is rebuilt against the vendored copy alone, and then one
	//     crate is removed from it. The rebuild has to *fail*: a build that
	//     fetched the missing crate instead would mean the offline claim was
	//     resting on a warm cache rather than on the flag (FR-061-AC-13).
	const supplyDir = join(scratch, "vendor");
	const supplyConsumer = join(build, "consumer-runtime");
	const vendored = run(commands, "cargo", ["vendor", "--offline", supplyDir], {
		cwd: supplyConsumer,
	});
	if (!vendored.ok) {
		problems.push("the dependency set could not be vendored offline");
		process.stderr.write(vendored.out);
	} else {
		mkdirSync(join(supplyConsumer, ".cargo"), { recursive: true });
		writeFileSync(
			join(supplyConsumer, ".cargo", "config.toml"),
			`[source.crates-io]\nreplace-with = "vendored-sources"\n\n[source.vendored-sources]\ndirectory = ${JSON.stringify(supplyDir)}\n`,
			"utf8",
		);
		const fromSupply = run(
			commands,
			"cargo",
			["build", "--offline", "-j", "4", "--tests"],
			{
				cwd: supplyConsumer,
			},
		);
		if (!fromSupply.ok) {
			problems.push(
				"the consumer did not build against the vendored supply alone",
			);
			process.stderr.write(fromSupply.out);
		}
		rmSync(join(supplyDir, "serde_json"), { recursive: true, force: true });
		const withoutIt = run(
			commands,
			"cargo",
			["build", "--offline", "-j", "4", "--tests"],
			{
				cwd: supplyConsumer,
			},
		);
		if (withoutIt.ok) {
			problems.push(
				"the build succeeded after `serde_json` was removed from the supply, so it did not come from the supply",
			);
		} else if (
			!withoutIt.out.includes("no matching package named `serde_json`")
		) {
			problems.push(
				"the build failed after `serde_json` was removed, but not because the supply no longer holds it",
			);
			process.stderr.write(withoutIt.out);
		} else {
			process.stdout.write(
				"offline supply: removing `serde_json` from the vendored set fails the build rather than fetching it\n",
			);
		}
		rmSync(join(supplyConsumer, ".cargo"), { recursive: true, force: true });
	}

	// 6. Rehearse the two compile failures against a document carrying one
	//    extra type. Each rehearsal isolates one failure: the first leaves the
	//    declared count correct so only the `match` can fail, the second
	//    restores the missing arm so only the `const` assertion can fail.
	const widened = consumerContract();
	widened.types = [...widened.types, EXTRA_TYPE];
	const rehearsalRoot = join(scratch, "rehearsal");
	const rehearsalManifest = emitInto(commands, rehearsalRoot, widened);
	if (rehearsalManifest.state !== "success") {
		throw new Error(
			`rehearsal contract did not generate: ${rehearsalManifest.state}`,
		);
	}

	const consumerSource = readFileSync(
		join(ROOT, "crates", "consumer-compile-time", "src", "lib.rs"),
		"utf8",
	);
	for (const rehearsal of REHEARSALS) {
		const cwd = join(rehearsalRoot, rehearsal.name);
		cpSync(join(ROOT, "crates", "consumer-compile-time"), cwd, {
			recursive: true,
		});
		writeFileSync(
			join(cwd, "src", "lib.rs"),
			rehearsal.patch(consumerSource),
			"utf8",
		);
		const attempt = run(commands, "cargo", ["build", "--offline", "-j", "4"], {
			cwd,
		});
		if (attempt.ok) {
			problems.push(
				`${rehearsal.name}: the build succeeded where ${rehearsal.expects} was expected`,
			);
			continue;
		}
		if (!rehearsal.matches(attempt.out)) {
			problems.push(
				`${rehearsal.name}: the build failed, but not with ${rehearsal.expects}`,
			);
			process.stderr.write(attempt.out);
			continue;
		}
		process.stdout.write(
			`${rehearsal.name}: ${rehearsal.expects}, as expected\n`,
		);
	}

	// 7. Check the recorded command list rather than the target by eye.
	process.stdout.write("commands invoked:\n");
	for (const line of commands) process.stdout.write(`  ${line}\n`);
	for (const form of FORBIDDEN_COMMAND_FORMS) {
		for (const line of commands) {
			if (form.test(line))
				problems.push(
					`the recorded command list contains ${form.name}: ${line}`,
				);
		}
	}
	if (
		!commands.some((line) => line === "cargo package --offline --no-verify")
	) {
		problems.push(
			"the recorded command list does not contain `cargo package --offline --no-verify`",
		);
	}

	for (const problem of problems)
		process.stderr.write(`install-from-artifact failed: ${problem}\n`);
	if (problems.length > 0) return 1;
	process.stdout.write(
		`install-from-artifact passed: ${commands.length} commands, ${CONSUMERS.length} consumers, ${REHEARSALS.length} rehearsals\n`,
	);
	return 0;
}

/** The unpacked artifact's directory name, which is `<name>-<version>`. */
const CRATE_DIR_NAME = "agent-ix-conformance-1.0.0";

/** The two consumer crates, in code-point order. */
const CONSUMERS = Object.freeze(["consumer-compile-time", "consumer-runtime"]);

/** The type the rehearsals add to the contract. */
const EXTRA_TYPE = Object.freeze({
	identity: "ix://agent-ix/conformance/Extra",
	displayName: "Extra",
	kind: "scalar",
	roles: [],
	origin: {
		source: {
			sourceIdentity: "ix://agent-ix/filament-core-data/source/typespec",
			path: "model/extra.tsp",
			startLine: 1,
			startColumn: 1,
		},
	},
	constraints: [],
	extensions: [],
	unknownPolicy: "reject",
	scalar: "string",
});

/** The two isolated compile-failure rehearsals. */
const REHEARSALS = Object.freeze([
	{
		name: "match-rehearsal",
		expects: "a non-exhaustive `match` (E0004)",
		// The declared count is moved with the contract, so the `const`
		// assertion holds and the only thing left to fail is the `match`.
		patch: (text) =>
			text.replace(
				"pub const DECLARED_TYPE_COUNT: usize = 12;",
				"pub const DECLARED_TYPE_COUNT: usize = 13;",
			),
		matches: (out) =>
			out.includes("E0004") || out.includes("non-exhaustive patterns"),
	},
	{
		name: "count-rehearsal",
		expects: "a failed `const` assertion over TYPES.len()",
		// The missing arm is restored, so the `match` is exhaustive and the
		// only thing left to fail is the `const` assertion.
		patch: (text) =>
			text.replace(
				'        SemanticType::Bundle => "record",',
				'        SemanticType::Bundle => "record",\n        SemanticType::Extra => "string",',
			),
		matches: (out) =>
			out.includes("evaluation of `_` failed") ||
			out.includes(
				"the generated crate exports a different number of types than this consumer declares",
			),
	},
]);

if (!COMPILER)
	throw new Error("usage: check-rust-artifact.mjs <semantic-compiler>");
process.exitCode = installFromArtifact();
