import { spawnSync } from "node:child_process";
import {
	mkdtempSync,
	readdirSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const repository = resolve(import.meta.dirname, "..");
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

function run(args: string[]) {
	const result = spawnSync(compiler ?? "cargo", [...compilerArgs, ...args], {
		cwd: repository,
		encoding: "utf8",
	});
	if (result.error) throw result.error;
	if (result.status === null)
		throw new Error(`semantic-compiler stopped with ${result.signal}`);
	return {
		status: result.status,
		stdout: result.stdout,
		stderr: result.stderr,
	};
}

function withIr<T>(
	document: unknown,
	use: (ir: string, scratch: string) => T,
): T {
	const scratch = mkdtempSync(join(tmpdir(), "fcd-native-compiler-test-"));
	try {
		const ir = join(scratch, "input.json");
		writeFileSync(ir, JSON.stringify(document));
		return use(ir, scratch);
	} finally {
		rmSync(scratch, { recursive: true, force: true });
	}
}

export function inspectIr(document: unknown) {
	return withIr(document, (ir) => {
		const result = run(["inspect", "--ir", ir, "--json"]);
		if (result.status > 1 || !result.stdout)
			throw new Error(`inspect failed (${result.status}): ${result.stderr}`);
		return JSON.parse(result.stdout) as {
			diagnostics: { code: string; pointer: string; message: string }[];
		};
	});
}

/**
 * The Rust IR reader's diagnostics for one document, run as a process:
 * `path` is the dotted spelling of the diagnostic pointer below `/ir`.
 */
export function readSemanticIr(document: unknown) {
	return inspectIr(document).diagnostics.map(({ code, pointer, message }) => ({
		code,
		path: pointer.replace(/^\/ir\/?/, "").replaceAll("/", "."),
		message,
	}));
}

export function generateFiles(target: string, document: unknown) {
	return withIr(document, (ir, scratch) => {
		const output = join(scratch, "output");
		const result = run([
			"generate",
			"--target",
			target,
			"--ir",
			ir,
			"--out-root",
			output,
		]);
		if (result.status !== 0)
			throw new Error(
				`generate ${target} failed (${result.status}): ${result.stderr}`,
			);
		return new Map(
			readdirSync(output, { recursive: true, withFileTypes: true })
				.filter((entry) => entry.isFile())
				.map((entry) => {
					const path = join(entry.parentPath, entry.name);
					return [path.slice(output.length + 1), readFileSync(path, "utf8")];
				}),
		);
	});
}
