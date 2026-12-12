import { DIAGNOSTIC_CODES, LIMIT_CODES, diagnostic } from "../diagnostics.mjs";

/** Implements: FR-068-AC-27. */
export function admissionDiagnostics(admission) {
	const { resourceLimit, diagnosticsOmitted } = admission;
	if (resourceLimit !== undefined) {
		const { kind, limit } = resourceLimit;
		return [
			diagnostic(LIMIT_CODES[kind], {
				message: `IR admission stopped at the ${kind} limit of ${limit}`,
			}),
		];
	}

	const rows = admission.diagnostics.map((located) => ({
		...located.diagnostic,
		message: located.pointer
			? `${located.pointer}: ${located.diagnostic.message}`
			: located.diagnostic.message,
	}));
	if (diagnosticsOmitted !== undefined) {
		rows.push(
			diagnostic(DIAGNOSTIC_CODES.DIAGNOSTIC_LIMIT_REACHED, {
				message: `IR admission omitted ${diagnosticsOmitted} diagnostics from the report`,
			}),
		);
	}
	return rows;
}
