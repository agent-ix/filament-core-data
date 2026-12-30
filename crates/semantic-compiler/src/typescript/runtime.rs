use crate::json_schema::BYTES_PATTERN;
use ix_trace_rs::implements;
use std::sync::LazyLock;

// The source emitted as errors.ts, with the one Bytes pattern the JSON Schema
// target renders. It imports no consumer or host code.
static SOURCE: LazyLock<String> = LazyLock::new(|| {
    RUNTIME
        .replace("@BYTES_PATTERN@", BYTES_PATTERN)
        .replace("@DURATION_PATTERN@", crate::enforcement::DURATION)
});

#[cfg(test)]
pub(super) fn source() -> &'static str {
    &SOURCE
}

/// The fixed source with the `agent-ix.instance.` codes the generated checks
/// report added to the structural code register.
#[implements("FR-066-AC-32", "FR-066-AC-20", "FR-156-AC-23")]
pub(super) fn source_with(instance: &[(&str, &str)]) -> String {
    let mut added = String::new();
    for (name, code) in instance {
        added.push_str(&format!("\t{name}: \"{code}\",\n"));
    }
    SOURCE.replace(
        "\tSHAPE_MISMATCH: \"agent-ix.typescript-backend.SHAPE_MISMATCH\",\n",
        &format!("\tSHAPE_MISMATCH: \"agent-ix.typescript-backend.SHAPE_MISMATCH\",\n{added}"),
    )
}

const RUNTIME: &str = r###"/**
 * The validation vocabulary of this generated package: the closed structural
 * code register, the error and result shapes, the declared recursion bound, and
 * the small runtime the generated checks share.
 *
 * A constraint failure never draws from this register. It reports the
 * constraint's own `diagnosticCode`, which the semantic document carries, so a
 * consumer switching on a code is switching on the contract's vocabulary rather
 * than on this generator's.
 */

/** Every structural failure this package can report, as declared data. */
export const VALIDATION_CODES = {
	NOT_AN_OBJECT: "agent-ix.typescript-backend.NOT_AN_OBJECT",
	NOT_AN_ARRAY: "agent-ix.typescript-backend.NOT_AN_ARRAY",
	NOT_A_STRING: "agent-ix.typescript-backend.NOT_A_STRING",
	NOT_A_NUMBER: "agent-ix.typescript-backend.NOT_A_NUMBER",
	NOT_A_BOOLEAN: "agent-ix.typescript-backend.NOT_A_BOOLEAN",
	MISSING_REQUIRED: "agent-ix.typescript-backend.MISSING_REQUIRED",
	EXPLICIT_UNDEFINED: "agent-ix.typescript-backend.EXPLICIT_UNDEFINED",
	NULL_NOT_PERMITTED: "agent-ix.typescript-backend.NULL_NOT_PERMITTED",
	ACCESSOR_MEMBER: "agent-ix.typescript-backend.ACCESSOR_MEMBER",
	UNKNOWN_MEMBER: "agent-ix.typescript-backend.UNKNOWN_MEMBER",
	UNKNOWN_MEMBER_SURFACED:
		"agent-ix.typescript-backend.UNKNOWN_MEMBER_SURFACED",
	NOT_AN_INTEGER: "agent-ix.typescript-backend.NOT_AN_INTEGER",
	NOT_A_NUMBER_VALUE: "agent-ix.typescript-backend.NOT_A_NUMBER_VALUE",
	NOT_FINITE: "agent-ix.typescript-backend.NOT_FINITE",
	INTEGER_OUT_OF_SAFE_RANGE:
		"agent-ix.typescript-backend.INTEGER_OUT_OF_SAFE_RANGE",
	NOT_BASE64: "agent-ix.typescript-backend.NOT_BASE64",
	NOT_A_DECLARED_VARIANT: "agent-ix.typescript-backend.NOT_A_DECLARED_VARIANT",
	MISSING_DISCRIMINANT: "agent-ix.typescript-backend.MISSING_DISCRIMINANT",
	COLLECTION_TOO_SHORT: "agent-ix.typescript-backend.COLLECTION_TOO_SHORT",
	COLLECTION_TOO_LONG: "agent-ix.typescript-backend.COLLECTION_TOO_LONG",
	COLLECTION_NOT_UNIQUE: "agent-ix.typescript-backend.COLLECTION_NOT_UNIQUE",
	DEPTH_LIMIT_EXCEEDED: "agent-ix.typescript-backend.DEPTH_LIMIT_EXCEEDED",
	SHAPE_MISMATCH: "agent-ix.typescript-backend.SHAPE_MISMATCH",
} as const;

/** One structural code. A constraint code is any string the document declares. */
export type StructuralCode =
	(typeof VALIDATION_CODES)[keyof typeof VALIDATION_CODES];

/** The declared recursion bound. A value nested past it is refused, not chased. */
export const MAX_VALIDATION_DEPTH = 256;

/** The member a record admitting unknowns carries them in. */
export const PRESERVED_MEMBER = "__unknown";

/** Compare canonical decimal strings by mathematical value. */
export function compareDecimal(left: string, right: string): number {
	const parse = (value: string) => {
		const negative = value.startsWith("-");
		const unsigned = negative ? value.slice(1) : value;
		const [whole, fraction = ""] = unsigned.split(".");
		const coefficient = BigInt(whole + fraction);
		return { negative, coefficient, scale: fraction.length };
	};
	const a = parse(left);
	const b = parse(right);
	const scale = Math.max(a.scale, b.scale);
	const av = (a.negative ? -a.coefficient : a.coefficient) * 10n ** BigInt(scale - a.scale);
	const bv = (b.negative ? -b.coefficient : b.coefficient) * 10n ** BigInt(scale - b.scale);
	return av < bv ? -1 : av > bv ? 1 : 0;
}

/** Whether a string uses the accepted decimal instance spelling. */
export function isCanonicalDecimal(value: string): boolean {
	if (!/^-?(0|[1-9][0-9]*)(\.[0-9]+)?$/.test(value)) return false;
	return !/^-0(?:\.0+)?$/.test(value);
}

/** Whether a string is an RFC 3339 section 5.6 date-time, with a leap second only at 23:59:60 UTC. */
export function isRfc3339DateTime(value: string): boolean {
	const match =
		/^(\d{4})-(\d{2})-(\d{2})[Tt](\d{2}):(\d{2}):(\d{2})(?:\.\d+)?(?:[Zz]|([+-])(\d{2}):(\d{2}))$/.exec(value);
	if (match === null) return false;
	const [year, month, day, hour, minute, second, , offsetHour, offsetMinute] = match
		.slice(1)
		.map((part) => (part === undefined ? 0 : Number(part)));
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	const lengths = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
	if (month < 1 || month > 12 || day < 1 || day > lengths[month - 1]) return false;
	if (hour > 23 || minute > 59 || second > 60) return false;
	if (offsetHour > 23 || offsetMinute > 59) return false;
	if (second < 60) return true;
	const sign = match[7] === "-" ? -1 : 1;
	const utcMinutes = hour * 60 + minute - sign * (offsetHour * 60 + offsetMinute);
	return (((utcMinutes % 1440) + 1440) % 1440) === 23 * 60 + 59;
}

/** The order key of a valid full-date or date-time: whole seconds counted as 86401 per UTC day so that a leap second sorts between 23:59:59 and the next midnight, and the fraction digits as text without trailing zeros. */
function instantKey(value: string): [number, string] {
	const match =
		/^(\d{4})-(\d{2})-(\d{2})(?:[Tt](\d{2}):(\d{2}):(\d{2})(?:\.(\d+))?(?:[Zz]|([+-])(\d{2}):(\d{2})))?$/.exec(value);
	if (match === null) return [Number.NaN, ""];
	const [year, month, day, hour = 0, minute = 0, second = 0] = match.slice(1, 7).map((part) => (part === undefined ? 0 : Number(part)));
	const shifted = month <= 2 ? year - 1 : year;
	const era = Math.floor(shifted / 400);
	const yearOfEra = shifted - era * 400;
	const dayOfYear = Math.floor((153 * ((month + 9) % 12) + 2) / 5) + day - 1;
	const days = era * 146097 + yearOfEra * 365 + Math.floor(yearOfEra / 4) - Math.floor(yearOfEra / 100) + dayOfYear - 719468;
	const sign = match[8] === "-" ? -1 : 1;
	const offset = match[8] === undefined ? 0 : sign * (Number(match[9]) * 3600 + Number(match[10]) * 60);
	const total = days * 86400 + hour * 3600 + minute * 60 + second - offset;
	const fraction = (match[7] ?? "").replace(/0+$/, "");
	if (second === 60) return [(total / 86400 - 1) * 86401 + 86400, fraction];
	const utcDay = Math.floor(total / 86400);
	return [utcDay * 86401 + (total - utcDay * 86400), fraction];
}

/** Orders two valid full-dates or two valid date-times by the instants they name: negative, zero or positive. */
export function compareInstant(left: string, right: string): number {
	const [leftSeconds, leftFraction] = instantKey(left);
	const [rightSeconds, rightFraction] = instantKey(right);
	if (leftSeconds !== rightSeconds) return leftSeconds < rightSeconds ? -1 : 1;
	return leftFraction === rightFraction ? 0 : leftFraction < rightFraction ? -1 : 1;
}

/** Whether a string is an ISO 8601 duration in the one grammar every target enforces. */
export function isIsoDuration(value: string): boolean {
	return /@DURATION_PATTERN@/.test(value);
}

/** Whether a string is an RFC 3339 section 5.6 full-date naming a day that exists in the years 0001 to 9999. */
export function isRfc3339Date(value: string): boolean {
	const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
	if (match === null) return false;
	const [year, month, day] = match.slice(1).map(Number);
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	const lengths = [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
	return year >= 1 && month >= 1 && month <= 12 && day >= 1 && day <= lengths[month - 1];
}

/** Whether a string is an 8-4-4-4-12 UUID in hexadecimal digits of either case. */
export function isCanonicalUuid(value: string): boolean {
	return /^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$/.test(value);
}

/** Whether a decimal instance fits its precision and scale policy. */
export function decimalWithinPolicy(value: string, precision: number, scale: number): boolean {
	if (!isCanonicalDecimal(value)) return false;
	const unsigned = value.startsWith("-") ? value.slice(1) : value;
	const [whole, fraction = ""] = unsigned.split(".");
	const integerDigits = whole === "0" ? 0 : whole.length;
	return integerDigits <= precision - scale && fraction.length <= scale;
}

/** One failure: where, which rule, and what it says. */
export interface ValidationError {
	readonly pointer: string;
	readonly code: string;
	readonly message: string;
}

/**
 * The verdict.
 *
 * `surfaced` carries the findings a record declaring `unknownPolicy: "surface"`
 * reports without rejecting the value, which is why they sit on the accepting
 * arm: they are distinguishable from a rejection by their code and by leaving
 * `ok` true.
 */
export type ValidationResult<T> =
	| {
			readonly ok: true;
			readonly value: T;
			readonly surfaced: readonly ValidationError[];
	  }
	| { readonly ok: false; readonly errors: readonly ValidationError[] };

/** How a member of an untrusted object presented itself. */
export type MemberState = "value" | "absent" | "accessor";

/** A member read without invoking anything. */
export interface Member {
	readonly state: MemberState;
	readonly value: unknown;
}

/**
 * Read one member as an own property, without invoking an accessor.
 *
 * A getter that throws cannot make a validator throw, and a getter returning a
 * different value on each read cannot make the check disagree with the value
 * returned, because neither is ever called. An inherited member is absent: a
 * prototype-chain member does not satisfy a declared field.
 */
export function ownMember(value: object, key: string): Member {
	const descriptor = Object.getOwnPropertyDescriptor(value, key);
	if (descriptor === undefined) return { state: "absent", value: undefined };
	if (!("value" in descriptor)) return { state: "accessor", value: undefined };
	return { state: "value", value: descriptor.value };
}

/**
 * Copy one member's *descriptor* onto an accumulator without reading it.
 *
 * An accessor member is carried through the prepare pass this way rather than
 * dropped, so the check that follows can report it instead of mistaking it for
 * an absent property — and so a getter that throws is still never invoked.
 */
export function copyAccessor(
	out: Record<string, unknown>,
	source: object,
	key: string,
): void {
	const descriptor = Object.getOwnPropertyDescriptor(source, key);
	if (descriptor !== undefined) Object.defineProperty(out, key, descriptor);
}

/** The own enumerable string keys of a value, in insertion order. */
export function ownKeys(value: object): readonly string[] {
	return Object.keys(value);
}

/** True for an object that is not an array and not null, whatever its prototype. */
export function isPlainObject(value: unknown): value is object {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** An RFC 6901 pointer, extended by one already-escaped reference token. */
export function join(pointer: string, token: string): string {
	return `${pointer}/${token.replaceAll("~", "~0").replaceAll("/", "~1")}`;
}

/** Record one failure. */
export function fail(
	into: ValidationError[],
	pointer: string,
	code: string,
	message: string,
): void {
	into.push({ pointer, code, message });
}

/** Unicode code points, so an astral character counts once. */
export function codePointLength(value: string): number {
	let count = 0;
	for (const _character of value) count += 1;
	return count;
}

/**
 * Canonical padded standard base64, RFC 4648 §4: groups of four, a final group
 * of two characters and `==` or of three characters and `=`, and zero in the
 * bits the padded final group does not use, so each octet sequence has one
 * string.
 */
export function isBase64(value: string): boolean {
	return /@BYTES_PATTERN@/.test(value);
}

/** The octets a well-formed base64 string decodes to. */
export function base64OctetLength(value: string): number {
	if (!isBase64(value)) return -1;
	const padding = value.endsWith("==") ? 2 : value.endsWith("=") ? 1 : 0;
	return (value.length / 4) * 3 - padding;
}

/**
 * The canonical byte form of a value, used to decide collection uniqueness.
 *
 * Object keys are ordered by code unit, `undefined` members are dropped, and
 * negative zero renders as `0`, so two members that differ only in key order or
 * in the sign of a zero are one member.
 */
function canonicalJson(value: unknown): string {
	if (value === null) return "null";
	if (typeof value === "boolean") return value ? "true" : "false";
	if (typeof value === "number") {
		if (!Number.isFinite(value)) return "null";
		return JSON.stringify(Object.is(value, -0) ? 0 : value);
	}
	if (typeof value === "string") return JSON.stringify(value);
	if (Array.isArray(value)) {
		return `[${value.map((member) => canonicalJson(member)).join(",")}]`;
	}
	if (typeof value === "object") {
		const members: string[] = [];
		for (const key of Object.keys(value).sort()) {
			const member = ownMember(value, key);
			if (member.state !== "value" || member.value === undefined) continue;
			members.push(`${JSON.stringify(key)}:${canonicalJson(member.value)}`);
		}
		return `{${members.join(",")}}`;
	}
	return "null";
}

/** True when no two members of a collection share a canonical form. */
export function isUniqueCollection(value: unknown): boolean {
	if (!Array.isArray(value)) return true;
	const seen = new Set<string>();
	for (const member of value) {
		const form = canonicalJson(member);
		if (seen.has(form)) return false;
		seen.add(form);
	}
	return true;
}

/** A member rewritten so that two members equal by value share one canonical form: decimals by their numeric text, float32 numbers rounded to binary32. */
type ByValue = "d" | "f" | { u?: ByValue[]; s?: ByValue; m?: ByValue; r?: Record<string, ByValue> };

function byValue(value: unknown, spec: ByValue): unknown {
	if (spec === "d") {
		if (typeof value !== "string") return value;
		const negative = value.startsWith("-");
		const [whole, fraction = ""] = (negative ? value.slice(1) : value).split(".");
		return `${negative ? "-" : ""}${whole}.${fraction.replace(/0+$/, "") || "0"}`;
	}
	if (spec === "f") return typeof value === "number" ? Math.fround(value) : value;
	if (typeof spec === "string") return value;
	const each = spec.u;
	if (each !== undefined) return each.reduce((current: unknown, one: ByValue) => byValue(current, one), value);
	const items = spec.s;
	if (items !== undefined) return Array.isArray(value) ? value.map((member) => byValue(member, items)) : value;
	if (typeof value !== "object" || value === null || Array.isArray(value)) return value;
	const copy: Record<string, unknown> = {};
	for (const key of Object.keys(value)) {
		const member = ownMember(value, key);
		if (member.state !== "value") continue;
		const next = spec.m !== undefined ? spec.m : spec.r?.[key];
		Object.defineProperty(copy, key, {
			value: next === undefined ? member.value : byValue(member.value, next),
			enumerable: true,
			configurable: true,
			writable: true,
		});
	}
	return copy;
}

/** A uniqueness check that compares members by value, as the decimals and float32 numbers inside them name. */
export function uniqueBy(spec: unknown): (value: unknown) => boolean {
	const shape = spec as ByValue;
	return (value) => Array.isArray(value) ? isUniqueCollection(value.map((member) => byValue(member, shape))) : true;
}

/** Float32 uniqueness compares the rounded binary32 values. */
export function isUniqueFloat32Collection(value: unknown): boolean {
	if (!Array.isArray(value)) return true;
	const seen = new Set<number>();
	for (const member of value) {
		if (typeof member !== "number") continue;
		const rounded = Math.fround(member);
		if (seen.has(rounded)) return false;
		seen.add(rounded);
	}
	return true;
}

/** Order by pointer then code, by code unit, so the list is host-stable. */
export function sortErrors(
	errors: readonly ValidationError[],
): readonly ValidationError[] {
	return [...errors].sort((left, right) => {
		if (left.pointer !== right.pointer) {
			return left.pointer < right.pointer ? -1 : 1;
		}
		if (left.code !== right.code) return left.code < right.code ? -1 : 1;
		return 0;
	});
}
"###;
