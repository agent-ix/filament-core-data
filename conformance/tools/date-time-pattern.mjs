/**
 * Writes the regular expression that states the contract's `format: date-time`
 * assertion, and checks that the python-backend adapter holds it unchanged.
 *
 * The contract (docs/semantic-data-system/contracts-v1.md, Schema-violation
 * sites) fixes `date-time` as the RFC 3339 section 5.6 grammar: a valid
 * calendar date and time, a numeric offset or `Z`, and a leap second only at
 * 23:59:60 UTC. The python-backend adapter holds no checker of its own: it
 * replaces each `format: date-time` assertion with this one `pattern`, so the
 * pattern is generated here, from the contract text and not from the oracle.
 *
 * `node conformance/tools/date-time-pattern.mjs` prints the Python literal
 * that belongs in the adapter; `--check` exits 1 when the adapter's constant
 * differs from it.
 */

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const REPO = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
export const ADAPTER = join(
	REPO,
	"conformance",
	"adapters",
	"python-backend",
	"adapter.py",
);

const two = (n) => String(n).padStart(2, "0");
const hours = Array.from({ length: 24 }, (_, hour) => hour);
const minutes = Array.from({ length: 60 }, (_, minute) => minute);
const FRACTION = String.raw`(?:\.[0-9]+)?`;
const HOUR = "(?:[01][0-9]|2[0-3])";
const MINUTE = "[0-5][0-9]";
const SECOND = "[0-5][0-9]";
const ANY_MINUTE = `${HOUR}:${MINUTE}`;
// The year is a multiple of 4, and a century year only when it is a multiple
// of 400, so the century itself is then a multiple of 4.
const LEAP_YEAR =
	"(?:[0-9]{2}(?:0[48]|[2468][048]|[13579][26])|(?:0[048]|[2468][048]|[13579][26])00)";
const DATE = [
	"[0-9]{4}-(?:0[13578]|1[02])-(?:0[1-9]|[12][0-9]|3[01])",
	"[0-9]{4}-(?:0[469]|11)-(?:0[1-9]|[12][0-9]|30)",
	"[0-9]{4}-02-(?:0[1-9]|1[0-9]|2[0-8])",
	`${LEAP_YEAR}-02-29`,
].join("|");

/** `hh:mm:60` with its fraction, then an offset sign. */
const leap = (hour, minute, sign) => `${hour}:${minute}:60${FRACTION}${sign}`;

/**
 * The local times at which 23:59:60 UTC is read under an offset. The local
 * time is 23:59 plus the offset. With a minus sign no minute borrows, so the
 * local hour is 23 less the offset hour and the local minute is 59 less the
 * offset minute: two independent pairings, each held by one lookahead. With a
 * plus sign and a non-zero offset minute the local hour is the offset hour and
 * the local minute is one less than the offset minute; with a zero offset
 * minute the local minute is 59 and the local hour is one less than the offset
 * hour.
 */
function leapSecond() {
	const any = "[0-9]{2}";
	const body = (sign) => `${leap(HOUR, MINUTE, sign)}${HOUR}:${MINUTE}`;
	const minus = [
		`(?=(?:${hours.map((h) => `${two(h)}:${MINUTE}:60${FRACTION}-${two(23 - h)}:`).join("|")}))`,
		`(?=(?:${minutes.map((m) => `${any}:${two(m)}:60${FRACTION}-${any}:${two(59 - m)}`).join("|")}))`,
		body("-"),
	].join("");
	const plus = [
		`(?=(?:${hours.map((h) => `${two(h)}:${MINUTE}:60${FRACTION}\\+${two(h)}:`).join("|")}))`,
		`(?=(?:${minutes
			.slice(1)
			.map((m) => `${any}:${two(m - 1)}:60${FRACTION}\\+${any}:${two(m)}`)
			.join("|")}))`,
		body("\\+"),
	].join("");
	const plusWholeHour = hours
		.map((h) => `${two((h + 23) % 24)}:59:60${FRACTION}\\+${two(h)}:00`)
		.join("|");
	return `(?:23:59:60${FRACTION}[Zz]|${plusWholeHour}|${plus}|${minus})`;
}

/** The pattern, in Python `re` syntax, anchored at both ends of the input. */
export function dateTimePattern() {
	const offset = `(?:[Zz]|[+-]${HOUR}:${MINUTE})`;
	const ordinary = `${ANY_MINUTE}:${SECOND}${FRACTION}${offset}`;
	return String.raw`\A(?:${DATE})[Tt](?:${ordinary}|${leapSecond()})\Z`;
}

/** The pattern as the adapter writes it: raw string literals, one per line. */
export function pythonLiteral(pattern = dateTimePattern()) {
	const chunks = [];
	for (let at = 0; at < pattern.length; ) {
		let end = Math.min(at + 72, pattern.length);
		while (end < pattern.length && pattern[end - 1] === "\\") end += 1;
		chunks.push(pattern.slice(at, end));
		at = end;
	}
	return `DATE_TIME_PATTERN = (\n${chunks.map((chunk) => `    r"${chunk}"`).join("\n")}\n)\n`;
}

/** The constant the adapter holds, as the pattern it spells, or null. */
export function adapterPattern() {
	const source = readFileSync(ADAPTER, "utf8");
	const found = /^DATE_TIME_PATTERN = \(\n((?: {4}r"[^"]*"\n)+)\)\n/m.exec(
		source,
	);
	if (found === null) return null;
	return [...found[1].matchAll(/r"([^"]*)"/g)].map((one) => one[1]).join("");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
	if (process.argv.includes("--check")) {
		const held = adapterPattern();
		if (held !== dateTimePattern()) {
			console.error(
				"the python-backend adapter's DATE_TIME_PATTERN is not the generated one; run conformance/tools/date-time-pattern.mjs",
			);
			process.exit(1);
		}
	} else {
		process.stdout.write(pythonLiteral());
	}
}
