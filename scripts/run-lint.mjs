import { spawnSync } from "node:child_process";

const checks = [
	["pnpm", "run", "format:check"],
	["pnpm", "run", "typecheck"],
	[process.execPath, "scripts/build-compatibility-cases.mjs", "--check"],
	[process.execPath, "scripts/build-compiler-docs.mjs", "--check"],
];

if (process.argv.includes("--rust-backend")) {
	checks.push(
		[process.execPath, "scripts/build-rust-backend-docs.mjs", "--check"],
		[
			process.execPath,
			"src/compiler/backends/rust-serde/cli.mjs",
			"register",
			"--check",
		],
		[
			process.execPath,
			"src/compiler/backends/rust-serde/cli.mjs",
			"mutations",
			"--check",
		],
	);
}

// Every lint check runs so the entry point reports all failing checks.
// @implements NFR-042-AC-1
for (const [command, ...args] of checks) {
	const label = [command, ...args].join(" ");
	console.log(`Lint: ${label}`);
	const { status, signal, error } = spawnSync(command, args, {
		stdio: "inherit",
	});
	if (status !== 0) {
		console.error(
			`Lint failed: ${label} (${error?.message ?? signal ?? `exit ${status}`})`,
		);
		process.exitCode = 1;
	}
}
