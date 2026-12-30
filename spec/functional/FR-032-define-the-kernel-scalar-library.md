---
id: FR-032
title: "Define the kernel scalar library"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-007"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-031"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-020"
    type: "depends_on"
  - target: "ix://agent-ix/filament-core-data/FR-144"
    type: "depends_on"
  - target: "ix://agent-ix/filament-specification/FR-154"
    type: "references"
  - target: "ix://agent-ix/filament-specification/FR-322"
    type: "references"
  - target: "ix://agent-ix/filament-specification/FR-149"
    type: "references"
---
# [FR-032] Define the kernel scalar library

## Description

The semantic-core package SHALL document `KernelScalar` (declared by FR-031)
as the closed set of leaf scalar types a declaration may bottom out in, each
with a representation and bounds policy recorded in a machine-readable table.

## Inputs

- The `KernelScalar` enumeration from FR-031
- The IR scalar vocabulary (`boolean`, `integer`, `decimal`, `float32`, `float64`, `string`, `bytes`, `date`, `datetime`, `duration`, `uuid`, `any`)

## Outputs

- `packages/semantic-core/kernel-scalars.json`: one entry per member with `irScalar`, `bounds`, `serialization`, and `unitAllowed`

## Behavior

- `KernelScalar` SHALL enumerate exactly `UUID`, `Boolean`, `Integer`, `Decimal`, `Float32`, `Float64`, `String`, `Timestamp`, `Date`, `Duration`, `Bytes`, `JsonObject`.
- The table SHALL record `Integer` as IR `integer`, whose instance domain ([FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)) is the integers within its declared bounds, each an integer within `i128::MIN..=i128::MAX` written as a canonical integer string, and -(2^53 - 1) or 2^53 - 1 on a side that declares none.
- The table SHALL record `Decimal` as IR `decimal`, governed by the decimal policy (`precision`, `scale`) that `TypeRef.decimal` carries under the grammar rule in FR-031 and that the IR carries as the `decimal` member ([FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md)).
- The table SHALL record `Float32` as IR `float32` (IEEE 754 binary32) and `Float64` as IR `float64` (IEEE 754 binary64), each serialized as a finite JSON number.
- The table SHALL record `Timestamp` as IR `datetime`, UTC, at most nanosecond precision, RFC 3339 serialization.
- The table SHALL record `Date` as IR `date`, a calendar day from 0001-01-01 to 9999-12-31 in the proleptic Gregorian calendar with no time and no time zone, serialized as the Date wire form below.
- **Date wire form.** An instance of `Date` SHALL be a JSON string holding an RFC 3339 section 5.6 `full-date`: a four-digit year, a two-digit month and a two-digit day joined by hyphens (`YYYY-MM-DD`), naming a day that exists in that month of that year. A string with a time, an offset or a zone designator, with a year outside 0001 to 9999, with whitespace, or in another spelling is outside the instance domain, and a consumer refuses it rather than repairing it. Each day has exactly one string, so two `Date` values are equal exactly when their strings are, and they order by the day they name. Every generation target reads and writes this one string: Rust as the generated `Date` support type, TypeScript, Java, C# and C99 as text, and the Python models as `datetime.date`. The Rust type, the TypeScript validators, the C99 reader, the Python models and a JSON Schema validator that asserts `format` refuse a string outside the instance domain, and the C# types do in `EvaluateSchema()`. The generated Java checks no text: it holds the string as it was read, so `2026-02-30` passes without an error, and a consumer checks a value against the JSON Schema document. A JSON Schema document states the wire form as `format: date`, whose RFC 3339 grammar also admits the year 0000, so JSON Schema and the C# types read from it leave that year undecided; Rust, TypeScript, C99 and both Python targets refuse it.
- **Date bounds.** A `min`, `max`, `exclusiveMin` or `exclusiveMax` constraint over a `Date` subject compares days: `min` and `max` admit their own day, `exclusiveMin` and `exclusiveMax` refuse it, and a value holds every bound of its type's chain and of its member. The Rust, TypeScript, C99 and both Python targets SHALL enforce it. JSON Schema has no keyword that orders strings, so the JSON Schema target SHALL refuse a document that states such a bound with the blocking `agent-ix.compiler.UNDECLARED_LOSS` (FR-100-AC-28). The Java and C# exports SHALL report the same code without blocking and enforce no bound. The Rust, TypeScript, C99 and both Python targets SHALL refuse a bound whose operand names no day in the instance domain with `agent-ix.semantic-ir.INVALID_OPERAND`.
- **Listed dates.** The Rust, TypeScript, C99 and both Python targets SHALL refuse an `enumValues` constraint over a `Date` subject that lists a text outside the instance domain with `agent-ix.semantic-ir.INVALID_OPERAND`. The JSON Schema target and the Java and C# exports read from it write the list as it stands.
- **Dates in Python containers.** The Python models read a record, a map and a sequence from more values than a `dict` and a `list`. Both Python targets SHALL hold the wire form and the bounds of every `Date` in each mapping and each collection a model reads. They leave unchecked a record that a caller has pydantic read from the attributes of an object (`from_attributes`), an instance built or changed without validation (`model_construct`, assignment), and a union read through an alias whose generated class does not state its cases, which FR-156 lists.
- **Dates from an iterator.** Both Python targets SHALL refuse an iterable that is no collection, such as a generator, in the place of a sequence of `Date` values, because its items can be read only once.
- A map SHALL NOT be keyed by `Date`, directly or through an alias, because no generation target checks the text of a map key; the readers refuse it with `agent-ix.semantic-ir.INVALID_MAP_KEY`.
- The table SHALL record `Duration` as IR `duration`, an exact amount of elapsed time, serialized as an ISO 8601 duration string whose components are days, hours, minutes and seconds only (`[-]P[nD][T[nH][nM][n[.f]S]]`, at least one component, at most nine fractional-second digits, one day being 86400 seconds); a year, month or week component is outside the instance domain. A `Duration` value denotes the exact rational number of seconds its components give, and FSpec FR-322 "Model-owned members" reads `ix://filament/native/Duration` as the quantity type `Quantity<s>` over the unit `s` of the base dimension `Time`, so `PT1.5S` and `1500 ms` denote one duration.
- The table SHALL record `Bytes` as IR `bytes`, an octet sequence of any length including the empty sequence, serialized as the Bytes wire form below, whose length a `minLength` or `maxLength` constraint bounds in octets.
- **Bytes wire form.** An instance of `Bytes` SHALL be a JSON string holding the standard base64 encoding of its octets as RFC 4648 section 4 defines it, with padding: the alphabet `A-Z`, `a-z`, `0-9`, `+`, `/`; groups of four characters, a final group of two characters and `==` for one trailing octet or three characters and `=` for two; and the empty string for the empty sequence. The encoding is canonical: the bits a padded final group does not use are zero, so that each octet sequence has exactly one string and two `Bytes` strings are equal exactly when their octet sequences are. A string with a character outside the alphabet (the base64url `-` and `_` included), whitespace or a line break, a length that is not a multiple of four, missing or surplus padding, padding before the end, or non-zero unused bits is outside the instance domain, and a consumer refuses it rather than repairing it. The ECMA-262 pattern `^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/][AQgw]==|[A-Za-z0-9+/]{2}[AEIMQUYcgkosw048]=)?$` matches exactly the instance domain. The octet count of a string of `n` characters ending in `p` padding characters is `3n/4 - p`, and a `minLength` or `maxLength` constraint over a `Bytes` subject compares that count. Every generation target renders and checks this one form; none chooses its own encoding.
- `Bytes` values compare equal exactly when their octet sequences are identical, which FSpec FR-149 states, and `Bytes` admits the octet count and concatenation operations of FSpec FR-322 and no ordering.
- The table SHALL record `String` as IR `string` whose length `minLength`/`maxLength` bound in Unicode code points.
- The table SHALL record `UUID` as IR `uuid` and `Boolean` as IR `boolean`.
- The table SHALL record `JsonObject` as IR `any`, an unconstrained JSON value of any kind (object, array, string, number, boolean or `null`) that is never typed further (FR-139), despite its name. Two `JsonObject` values compare equal exactly when their RFC 8785 (JCS) serializations are identical, and FSpec FR-149 states that equality; the type admits equality only, with no member access and no ordering.
- FSpec domain-package intake (FSpec FR-154) SHALL admit the native reference `ix://filament/native/<Name>` of every `KernelScalar` member, `Bytes`, `Date`, `Duration` and `JsonObject` included, as the `typeRef` of a field, an operation parameter or result, an alias target, a sequence `items`, a map `values` and a variant case `payloadType`.
- The table SHALL mark `unitAllowed: true` only for `Integer`, `Decimal`, `Float32`, `Float64`, `Timestamp`, `Duration`.
- The bounds in the table are documentation for consumers; the semantic-core reader SHALL NOT evaluate values against them.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-032-CON-1 | The compatibility corpus SHALL classify an added `KernelScalar` member as additive and a removed or re-represented member (changed `irScalar`, bound, or serialization) as breaking, keyed on the member name. | Compatibility | Compatibility corpus |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-032-AC-1 | `kernel-scalars.json` has exactly one entry per `KernelScalar` member, and only `JsonObject` maps to `any`. | Analysis |
| FR-032-AC-2 | The semantic-core reader rejects a `TypeRef` targeting `Decimal` without `decimal`, and a `TypeRef` targeting `String` with `decimal`. | Test |
| FR-032-AC-3 | Every entry's `irScalar` is a member of the IR scalar enumeration, and `JsonObject`'s is `any`. | Analysis |
| FR-032-AC-4 | A further enum member `Any` added to the source fails FR-031's inventory test. | Test |
| FR-032-AC-6 | `kernel-scalars.json` records `Integer` → `integer`, `Decimal` → `decimal`, `Float32` → `float32` and `Float64` → `float64`, no entry maps to `number`, and `Integer`'s bounds name the default instance domain `-9007199254740991..=9007199254740991` and the i128 ceiling on a declared bound, rather than a 64-bit width. | Analysis |
| FR-032-AC-5 | Every `type.target` in the committed FR-006 `FieldDecl[]` fixture is one of `UUID`, `Integer`, `String`, `Timestamp`, `JsonObject`, or a `SemanticId`. | Test |
| FR-032-AC-7 | A field typed `ix://filament/native/Bytes`, a field typed `ix://filament/native/Duration` and a field typed `ix://filament/native/JsonObject` are each admitted by a FSpec domain-package intake (FSpec FR-154-AC-21) and none refuses `malformed-declaration`; `kernel-scalars.json` records `Bytes` → `bytes` serialized as padded base64 with `unitAllowed: false`, `Duration` → `duration` and `JsonObject` → `any`. | Test (TC-1853) |
| FR-032-AC-8 | The instance strings `PT0S`, `PT1.5S`, `-PT0.000000001S`, `P1DT2H3M4.5S` and `PT36H` are `Duration` values denoting `0`, `3/2`, `-1/1000000000`, `93784.5` and `129600` seconds; `P1Y`, `P1M`, `P1W`, `P`, `PT`, `PT1.0000000001S`, `1S` and `pt1s` are outside the `Duration` instance domain. The base64 strings `` (empty), `AP8=` and `AQID` are `Bytes` values of 0, 2 and 3 octets, and `AP8`, `AP8==` and `A P8=` are outside the `Bytes` instance domain. The values `{"a":1,"b":[true,null]}` and `{"b":[true,null],"a":1}` are equal `JsonObject` values and `[]`, `3`, `"x"` and `null` are `JsonObject` values. | Test (TC-1854) |
| FR-032-AC-9 | The `Bytes` strings `AA==` (octet `00`), `AP8=` (`00 ff`), `/+8=` (`ff ef`), `AQID` (`01 02 03`), `AQIDBA==` (`01 02 03 04`) and the empty string are in the instance domain with 1, 2, 2, 3, 4 and 0 octets, and each equals the base64 of its octets; `AB==` and `AP9=` (non-zero unused bits, the octets of `AA==` and `AP8=` under a second spelling), `AP8` and `AP8==` (padding), `AA=` (length), `AA`, `A===`, `AA==AA==`, `A P8=`, `AP8=\n`, `-_8=` (base64url), `AP8=` with a trailing space and `=AA=` are outside it; the pattern of this requirement accepts the first group and rejects the second. A `maxLength` of 3 accepts `AQID` and rejects `AQIDBA==`, and a `minLength` of 2 rejects `AA==` and accepts `AP8=`. | Test (TC-1863) |
| FR-032-AC-10 | `kernel-scalars.json` records `unitAllowed: true` for exactly `Integer`, `Decimal`, `Float32`, `Float64`, `Timestamp` and `Duration`, and the semantic-core reader accepts a `unit` on a field of each of those and rejects one on a field of every other member. | Test (TC-277) |
| FR-032-AC-11 | `kernel-scalars.json` records `Date` → `date` with `unitAllowed: false`. A member typed `ix://filament/native/Date`, required, optional, repeated or reached through an alias of an alias, and a `Date` that is the payload of a union case, a named alias read as a document or a value of a named map, accepts `2024-05-06`, `2024-02-29`, `2000-02-29`, `0001-01-01` and `9999-12-31` and writes the same string back, and refuses `2025-02-29`, `1900-02-29`, `2024-04-31`, month `00` and `13`, day `00`, `2024-05-06T00:00:00Z`, `2024-05-06T00:00:00`, `2024-05-06+02:00`, `2024-05-06Z`, `2024-5-6`, `20240506`, `2024/05/06`, a year of two or five digits, a trailing newline, the empty string, the text `86400` and a JSON number, in the Rust, TypeScript, C99, JSON Schema and both Python targets and in the C# `EvaluateSchema()`. The generated Java writes each accepted string back and decides none of the refused strings; its column of the verdict fixture says `not-decided` for them. Rust, TypeScript, C99 and both Python targets refuse `0000-12-31`. A declared default outside the instance domain is refused at generation. | Test (TC-2699) |
| FR-032-AC-12 | The Rust, TypeScript, C99 and both Python targets accept a `Date` equal to a `min` or `max` bound and refuse the day before the one and the day after the other, and refuse a `Date` equal to an `exclusiveMin` or `exclusiveMax` bound and accept the next day inside it, on a record member, a declared `date` scalar, an alias chain, a sequence item, a map value and the payload of a union case; a member's own bound holds beside its type's. The JSON Schema target refuses such a document with the blocking `agent-ix.compiler.UNDECLARED_LOSS`, and the generated Java accepts a day outside the bound. A bound that names no day, `2024-02-30`, `0000-01-01`, `2024-2-1` or a date-time, on a type or on a member, is refused by the Rust, TypeScript, C99 and both Python targets with `agent-ix.semantic-ir.INVALID_OPERAND`. | Test (TC-2160, TC-2688) |
| FR-032-AC-13 | A map whose `keys` is `ix://filament/native/Date` or an alias of it is refused with `agent-ix.semantic-ir.INVALID_MAP_KEY` at `keys` by the Rust reader and the independent oracle. | Test (TC-2700) |
| FR-032-AC-14 | An `enumValues` constraint over a native `Date`, an alias of it, a declared `date` scalar or a member of either that lists `2024-02-30`, `0000-01-01` or `2024-2-1` is refused once with `agent-ix.semantic-ir.INVALID_OPERAND` by the Rust, TypeScript, C99 and both Python targets, and one that lists `2024-02-29` generates. The JSON Schema target generates for each. | Test (TC-2698) |

## Dependencies

- **Upstream**: [FR-031](./FR-031-define-the-semantic-core-declaration-grammar.md), [FR-020](./FR-020-define-semantic-type-system-and-identity.md)
- **Downstream**: [FR-034](./FR-034-lower-semantic-core-declarations-to-ir.md), `agent-ix/filament-contract-ir#53`
