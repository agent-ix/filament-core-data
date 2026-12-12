/** FR-138-AC-3: emit kernel and domain packages for the pinned pilot. */

import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const seed = JSON.parse(
	readFileSync(
		resolve(root, "fixtures/semantic/v1/positive/config-version-v2.json"),
		"utf8",
	),
);
const scalarTable = JSON.parse(
	readFileSync(
		resolve(root, "packages/semantic-core/kernel-scalars.json"),
		"utf8",
	),
).scalars;
const kinds = ["Integer", "Decimal", "Float32"];
const baseScalar = seed.types.find((type) => type.kind === "scalar");
const baseRecord = seed.types.find(
	(type) => type.kind === "record" && type.fields.length > 0,
);
const baseField = baseRecord.fields[0];
const kernelOrigin = {
	source: {
		sourceIdentity: "ix://agent-ix/semantic-core/kernel-scalars",
		path: "packages/semantic-core/kernel-scalars.json",
		startLine: 1,
		startColumn: 1,
	},
};
const kernelTypes = kinds.map((name) => ({
	...structuredClone(baseScalar),
	identity: `ix://agent-ix/semantic-core/type/${name}`,
	displayName: name,
	scalar: scalarTable[name].irScalar,
	origin: kernelOrigin,
	...(name === "Decimal" ? { decimal: { precision: 5, scale: 2 } } : {}),
}));
const kernelRecord = {
	...structuredClone(baseRecord),
	identity: "ix://agent-ix/semantic-core/type/ScalarProjection",
	displayName: "ScalarProjection",
	origin: kernelOrigin,
	fields: kernelTypes.map((type) => ({
		...structuredClone(baseField),
		identity: `ix://agent-ix/semantic-core/field/${type.displayName}`,
		name: type.displayName.toLowerCase(),
		typeRef: type.identity,
		origin: kernelOrigin,
	})),
};
delete kernelRecord.identityFields;
const kernel = {
	...seed,
	package: { ...seed.package, identity: "agent-ix/semantic-core" },
	source: {
		...seed.source,
		identity: "ix://agent-ix/semantic-core/kernel-scalars",
	},
	types: [...kernelTypes, kernelRecord],
};
const domainPath =
	"fixtures/semantic/v1/positive/sysml-config-domain-bundle.json";
const domain = JSON.parse(readFileSync(resolve(root, domainPath), "utf8"));
const compiler = process.env.SEMANTIC_COMPILER_BIN;
const cargo = [
	"run",
	"--quiet",
	"--locked",
	"-j",
	"4",
	"-p",
	"agent-ix-semantic-compiler",
	"--bin",
	"semantic-compiler",
	"--",
];
const scratch = mkdtempSync(join(tmpdir(), "sysml-pilot-check-"));
try {
	const projections = [];
	for (const [name, ir] of [
		["kernel", kernel],
		["config-domain", domain],
	]) {
		const input = join(scratch, `${name}.json`);
		const output = join(scratch, name);
		writeFileSync(input, JSON.stringify(ir));
		const manifest = JSON.parse(
			execFileSync(
				compiler ?? "cargo",
				[
					...(compiler ? [] : cargo),
					"generate",
					"--ir",
					input,
					"--out-root",
					output,
					"--target",
					"sysml-v2-textual",
				],
				{ cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] },
			),
		);
		if (manifest.state !== "success" || manifest.files.length === 0) {
			throw new Error(
				`${name} projection refused: ${JSON.stringify(manifest.diagnostics)}`,
			);
		}
		projections.push({
			name,
			paths: manifest.files.map((file) => join(output, file.path)),
		});
	}
	const paths = projections.flatMap((projection) => projection.paths);
	const python = process.env.SYSML_PILOT_PYTHON ?? "poetry";
	const args = process.env.SYSML_PILOT_PYTHON
		? [resolve(root, "scripts/check-sysml-pilot.py"), ...paths]
		: [
				"run",
				"python",
				resolve(root, "scripts/check-sysml-pilot.py"),
				...paths,
			];
	const check = spawnSync(python, args, {
		cwd: root,
		encoding: "utf8",
		stdio: ["ignore", "pipe", "inherit"],
		env: process.env,
	});
	if (check.error) throw check.error;
	process.stdout.write(check.stdout);
	if (check.status !== 0) {
		process.exitCode = check.status ?? 1;
	} else {
		// The pinned checker reports each input in argument order.
		const prefix = "FR-138-AC-3 pilot accepted ";
		const accepted = check.stdout
			.split(/\r?\n/)
			.filter((line) => line.startsWith(prefix));
		if (
			accepted.length !== paths.length ||
			paths.some(
				(path, index) => accepted[index] !== `${prefix}${basename(path)}`,
			)
		) {
			throw new Error(
				"the pilot did not report acceptance for every emitted package",
			);
		}
		for (const { name, paths } of projections) {
			console.log(
				`FR-138-AC-3 pilot accepted all ${paths.length} emitted package(s) from ${name}`,
			);
		}
	}
} finally {
	rmSync(scratch, { recursive: true, force: true });
}
