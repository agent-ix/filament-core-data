/**
 * The closed representability register (FR-084). A construct outside it
 * refuses under UNSUPPORTED_LOSS.
 */
import { DIAGNOSTIC_CODES } from "../../diagnostics.mjs";

/** The current kernel bundle has no declared losses. */
export const KERNEL_LOSSES = Object.freeze([]);

/** The loss codes, derived from the register rather than restated beside it. */
export const KERNEL_LOSS_CODES = Object.freeze(
	KERNEL_LOSSES.map((row) => row.code),
);

/**
 * Asserts the register and the registered codes are in bijection.
 *
 * Returns the discrepancies rather than throwing, and reports both directions
 * separately, because "a code nothing describes" and "a description nothing
 * reports" are different defects with different fixes.
 */
export function checkLossBijection(registry = DIAGNOSTIC_CODES) {
	const registered = Object.values(registry)
		.map((entry) => entry.code)
		.filter(
			(code) =>
				code.includes("KERNEL_") && !code.endsWith("KERNEL_INVENTORY_MISMATCH"),
		);
	const declared = new Set(KERNEL_LOSS_CODES);
	return Object.freeze({
		codesWithoutRow: Object.freeze(
			registered.filter((code) => !declared.has(code)),
		),
		rowsWithoutCode: Object.freeze(
			KERNEL_LOSS_CODES.filter((code) => !registered.includes(code)),
		),
	});
}

/**
 * Decides a construct: a declared loss, or a refusal.
 *
 * There is no third answer. A construct is either one the register names, in
 * which case the loss is recorded and generation proceeds, or one it does not,
 * in which case generation refuses. "Proceed and mention it" is the outcome
 * this register exists to make unavailable.
 */
export function decide(construct) {
	const row = KERNEL_LOSSES.find((entry) => entry.construct === construct);
	if (row) {
		return Object.freeze({
			outcome: "declared-loss",
			row,
			diagnostic: Object.freeze({
				code: row.code,
				message: `${row.construct}: ${row.lost}`,
				locus: row.owner,
			}),
		});
	}
	return Object.freeze({
		outcome: "refused",
		diagnostic: Object.freeze({
			code: DIAGNOSTIC_CODES.UNSUPPORTED_LOSS.code,
			message: `${construct} is not representable and no KERNEL_LOSSES row names it; generation refuses rather than degrading it`,
			locus: construct,
		}),
	});
}
