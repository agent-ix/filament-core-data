#!/usr/bin/env node
/**
 * The semantic kernel build (FR-081, FR-082, FR-084, FR-088).
 *
 * The Rust compiler reads and lowers the enumerated projection. This script
 * stages the kernel artifacts and compares their bytes in check mode.
 *
 * `--check` writes nothing and exits non-zero if any artifact would change.
 * That is the staleness gate: a generated tree that outlives the source it was
 * generated from is wrong in the direction nothing reports, because it still
 * imports, still type-checks, and still validates.
 *
 * Generation only. Publication passes `agent-ix/quoin#290`, a human sign-off
 * that has not moved, and no step here invokes `cargo publish`, `npm publish`
 * or a PyPI upload.
 */

import { execFileSync } from "node:child_process";
import {
	existsSync,
	mkdirSync,
	mkdtempSync,
	readdirSync,
	readFileSync,
	rmSync,
	statSync,
	writeFileSync,
} from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import {
	checkLossBijection,
	KERNEL_LOSSES,
} from "../src/compiler/frontend/json-schema/representability.mjs";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const KERNEL = join(ROOT, "packages/semantic-kernel");
const SCHEMA_DIR = join(ROOT, "packages/semantic-core/generated/json-schema");

const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
const serialize = (value) => `${JSON.stringify(value, null, "\t")}\n`;

function runCompiler(args) {
	const compiler = process.env.SEMANTIC_COMPILER_BIN;
	const cargo = [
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
	return execFileSync(
		compiler ?? "cargo",
		[...(compiler ? [] : cargo), ...args],
		{
			cwd: ROOT,
			encoding: "utf8",
			stdio: ["ignore", "pipe", "inherit"],
			maxBuffer: 16 * 1024 * 1024,
		},
	);
}

function main(argv) {
	const check = argv.includes("--check");
	const declaration = readJson(join(KERNEL, "bundle.json"));

	// The declaration is checked before anything is generated from it. A build
	// that generated first and validated afterwards would leave a tree on disk
	// that its own declaration rejects.
	const bijection = checkLossBijection();
	const problems = [
		...bijection.codesWithoutRow.map((code) => ({
			code,
			message: `loss code ${code} has no KERNEL_LOSSES row`,
		})),
		...bijection.rowsWithoutCode.map((code) => ({
			code,
			message: `KERNEL_LOSSES row ${code} has no registered code`,
		})),
	];
	if (problems.length > 0) {
		for (const problem of problems) {
			process.stderr.write(`${problem.code}: ${problem.message}\n`);
		}
		process.exitCode = 1;
		return;
	}

	const invocation = [
		"kernel-ir",
		"--bundle",
		join(KERNEL, "bundle.json"),
		"--inventory",
		join(ROOT, "packages/semantic-core/inventory.json"),
		"--schema-root",
		SCHEMA_DIR,
	];
	let irText;
	try {
		irText = runCompiler(invocation);
	} catch (error) {
		console.error(error.message);
		process.exitCode = error.status || 1;
		return;
	}
	const ir = JSON.parse(irText);
	const documents = [...declaration.documents]
		.sort()
		.map((name) => [name, readJson(join(SCHEMA_DIR, name))]);

	/** @type {[string, string][]} */
	const artifacts = [
		["semantic-ir.json", irText],
		["losses.json", serialize({ losses: KERNEL_LOSSES })],
		[
			// The json-schema target is an index over the documents the grammar
			// already publishes, not a copy of them. One copy means no second copy
			// to drift.
			"json-schema/index.json",
			serialize({
				$comment:
					"Issue #11, FR-088. An index over packages/semantic-core/generated/json-schema/, never a copy of it.",
				// The base is the one the emitted documents already carry.
				base: documents[0][1].$id.slice(
					0,
					documents[0][1].$id.lastIndexOf("/") + 1,
				),
				documents: documents.map(([name]) => ({
					name,
					path: `../../semantic-core/generated/json-schema/${name}`,
				})),
			}),
		],
	];

	// Stage both targets from the same lowered kernel IR before comparing.
	const emitted = new Set();
	const scratch = mkdtempSync(join(tmpdir(), "fcd-kernel-"));
	const targets = [
		[
			"typescript",
			["--profile", join(ROOT, "fixtures/semantic/v1/positive/profile.json")],
		],
		["rust", []],
	];
	try {
		const source = join(scratch, "semantic-ir.json");
		writeFileSync(source, irText);
		for (const [target, profile] of targets) {
			const output = join(scratch, target);
			const manifest = JSON.parse(
				runCompiler([
					"generate",
					"--ir",
					source,
					"--target",
					target,
					"--out-root",
					output,
					...profile,
				]),
			);
			for (const file of manifest.files) {
				const path = `${target}/${file.path}`;
				emitted.add(path);
				artifacts.push([path, readFileSync(join(output, file.path), "utf8")]);
			}
		}
	} catch (error) {
		console.error(error.message);
		process.exitCode = error.status || 1;
		return;
	} finally {
		rmSync(scratch, { recursive: true, force: true });
	}
	// A file the emitter no longer emits is as stale as one whose bytes moved,
	// and the artifact loop below only ever compares what was emitted. Without
	// this a hand-added file under the generated tree, or one left behind by an
	// earlier IR, would survive every check silently.
	const strays = [];
	const rustRoot = join(KERNEL, "rust");
	if (existsSync(rustRoot)) {
		const walk = (directory) => {
			for (const name of readdirSync(directory).sort()) {
				const path = join(directory, name);
				if (statSync(path).isDirectory()) {
					walk(path);
					continue;
				}
				const key = relative(rustRoot, path).split("\\").join("/");
				if (!emitted.has(`rust/${key}`)) strays.push(key);
			}
		};
		walk(rustRoot);
	}
	for (const stray of strays) {
		process.stderr.write(
			`rust/${stray} is committed and the emitter does not emit it\n`,
		);
	}

	let stale = strays.length;
	for (const [relative, contents] of artifacts) {
		const path = join(KERNEL, relative);
		let current = null;
		try {
			current = readFileSync(path, "utf8");
		} catch {
			current = null;
		}
		if (current === contents) continue;
		stale += 1;
		if (check) {
			process.stderr.write(`${relative} differs from a fresh generation\n`);
			continue;
		}
		mkdirSync(dirname(path), { recursive: true });
		writeFileSync(path, contents);
	}

	if (check && stale > 0) {
		process.exitCode = 1;
		return;
	}
	process.stdout.write(
		check
			? `semantic kernel: ${artifacts.length} artifact(s) current\n`
			: `semantic kernel: ${artifacts.length} artifact(s) written, ${ir.types.length} type definitions\n`,
	);
}

main(process.argv.slice(2));
