/**
 * Schema validation of an IR document (FR-050).
 *
 * The compiler validates against the schema the repository *publishes*, not
 * against its own idea of the shape, so a document it accepts is one any
 * consumer with a JSON Schema 2020-12 implementation would also accept. That is
 * the portability claim the contract makes, and validating against a private
 * copy would quietly stop testing it.
 */
import { DIAGNOSTIC_CODES, diagnostic, fragment } from "../diagnostics.mjs";
import { repositoryHost } from "../host.mjs";
import { REPO_ROOT } from "../packages/graph.mjs";
import { isRelativeWirePath } from "../relative-wire-path.mjs";
import {
	errorMessage,
	errorPointer,
	schemaValidators,
} from "../schema-validate.mjs";

/**
 * Returns one `INVALID_IR` diagnostic per schema error, each naming the failing
 * instance pointer. The locus, where the offending node carries an `origin`, is
 * that node's own source position (FR-049).
 */
export function validateIrDocument(document, options = {}) {
	const host = options.host ?? repositoryHost(REPO_ROOT);
	const errors = schemaValidators(host).errors(
		"semantic-ir.schema.json",
		document,
	);
	return errors.map((error) =>
		diagnostic(DIAGNOSTIC_CODES.INVALID_IR, {
			message: `${fragment(errorMessage(error))}`,
			...(() => {
				const locus = originLocusFor(document, errorPointer(error));
				return locus ? { locus } : {};
			})(),
		}),
	);
}

/**
 * Walks an instance pointer up to the nearest `origin.source` with a valid path.
 * Implements: FR-049-AC-13, FR-057-AC-7.
 */
export function originLocusFor(document, pointer) {
	const segments = pointer.split("/").filter(Boolean);
	let node = document;
	const trail = [node];
	for (const segment of segments) {
		const key = segment.replace(/~1/g, "/").replace(/~0/g, "~");
		node = Array.isArray(node) ? node[Number(key)] : node?.[key];
		if (node === undefined) break;
		trail.push(node);
	}
	for (let index = trail.length - 1; index >= 0; index -= 1) {
		const candidate = trail[index];
		if (
			candidate &&
			typeof candidate === "object" &&
			isRelativeWirePath(candidate.origin?.source?.path)
		) {
			return candidate.origin.source;
		}
	}
	return undefined;
}
