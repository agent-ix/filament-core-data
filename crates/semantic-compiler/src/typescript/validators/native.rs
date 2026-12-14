pub(super) const HELPER: &str = r#"function checkNative(
	candidate: unknown,
	pointer: string,
	errors: ValidationError[],
	scalar: string,
	precision?: number,
	scale?: number,
): boolean {
	let accepted: boolean;
	switch (scalar) {
		case "any":
			return true;
		case "boolean":
			accepted = typeof candidate === "boolean";
			break;
		case "integer":
			accepted = typeof candidate === "number" && Number.isSafeInteger(candidate);
			break;
		case "float32":
			accepted = typeof candidate === "number" && Number.isFinite(Math.fround(candidate));
			break;
		case "float64":
			accepted = typeof candidate === "number" && Number.isFinite(candidate);
			break;
		case "decimal":
			accepted = typeof candidate === "string" && precision !== undefined && scale !== undefined
				&& isCanonicalDecimal(candidate) && decimalWithinPolicy(candidate, precision, scale);
			break;
		case "bytes":
			accepted = typeof candidate === "string" && isBase64(candidate);
			break;
		case "datetime":
			accepted = typeof candidate === "string" && isRfc3339DateTime(candidate);
			break;
		case "date":
			accepted = typeof candidate === "string" && isRfc3339Date(candidate);
			break;
		case "duration":
			accepted = typeof candidate === "string" && isIsoDuration(candidate);
			break;
		case "uuid":
			accepted = typeof candidate === "string" && isCanonicalUuid(candidate);
			break;
		default:
			accepted = typeof candidate === "string";
	}
	if (!accepted) fail(errors, pointer, CODES.SHAPE_MISMATCH, "the native scalar wire value has the wrong type");
	return accepted;
}

"#;

pub(super) const DECIMAL_UNIQUENESS: &str = r#"/** Decimal collection uniqueness compares mathematical values, including scale padding. */
function isUniqueDecimalCollection(value: unknown): boolean {
	if (!Array.isArray(value)) return true;
	const seen = new Set<string>();
	for (const member of value) {
		if (typeof member !== "string") continue;
		const negative = member.startsWith("-");
		const unsigned = negative ? member.slice(1) : member;
		const [whole, fraction = ""] = unsigned.split(".");
		const normalizedFraction = fraction.replace(/0+$/, "") || "0";
		const normalized = (negative ? "-" : "") + whole + "." + normalizedFraction;
		if (seen.has(normalized)) return false;
		seen.add(normalized);
	}
	return true;
}

"#;
