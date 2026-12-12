/** Implements: FR-057-AC-7. */
export function isRelativeWirePath(value) {
	if (typeof value !== "string" || value.length === 0) return false;
	if (value.includes("\0") || /[\n\r\u2028\u2029]/.test(value)) return false;
	if (value.includes("\\") || value.startsWith("/")) return false;
	if (/^[A-Za-z]:/.test(value)) return false;
	return !value.split("/").includes("..");
}
