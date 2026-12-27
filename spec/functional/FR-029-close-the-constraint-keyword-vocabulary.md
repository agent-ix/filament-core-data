---
id: FR-029
title: "Close the constraint keyword vocabulary"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-006"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-020"
    type: "depends_on"
---
# [FR-029] Close the constraint keyword vocabulary

## Description

The semantic IR v1.1 `constraint` node SHALL restrict `keyword` to a closed
enumeration with `operands` typed per keyword, so that no constraint can carry
an unknown keyword or an operand of the wrong shape.

The generic keyword and operand rules below apply to ordinary constraints.
[FR-142](./FR-142-declare-one-construct-per-object-type.md) defines the four
additional keywords on a Rational value type's own constraints and which
checks are delegated to Filament.

## Inputs

- A constraint declaration with a keyword and operands

## Outputs

- A validated `constraint` node whose `operands` conform to the keyword's operand schema
- A validation diagnostic at the constraint's locus for an unknown keyword or malformed operands

## Behavior

- The `keyword` value SHALL be one of `min`, `max`, `exclusiveMin`, `exclusiveMax`, `pattern`, `minLength`, `maxLength`, `enumValues`, `notEnumValues`, `nonEmpty`, `unique`, `format`.
- If a constraint carries a keyword outside that enumeration, then IR validation SHALL fail at the constraint with its locus.
- The `min`, `max`, `exclusiveMin`, and `exclusiveMax` keywords SHALL take `operands { value }` where `value` is spelled for its subject by [FR-144](./FR-144-carry-exact-numeric-scalars-under-one-literal-encoding.md) (a canonical integer string for `integer`, a canonical decimal string for `decimal`, a JSON number for `float32`/`float64`) and is an ISO 8601 string for `date`/`datetime`/`duration` scalars.
- The `minLength` and `maxLength` keywords SHALL take `operands { value: integer >= 0 }` and apply only to `string` and `bytes` scalars.
- The `pattern` keyword SHALL take `operands { regex: string, dialect: "ecma-262" }` and apply only to `string` scalars.
- If a `pattern` regex does not compile under the named dialect, then IR validation SHALL fail at the constraint with its locus.
- The `enumValues` keyword SHALL take `operands { values: array (minItems 1, uniqueItems) }` whose items are typed by the applied scalar kind, and apply only to `scalar` kinds.
- The `enumValues` keyword SHALL NOT apply to the `any` scalar (`JsonObject`), which no item types (FR-032, FR-139), or to an enumeration, a union, an option or any other kind that is not a scalar.
- The `notEnumValues` keyword SHALL take `operands { values: array (minItems 1, uniqueItems) }` whose items are typed by the applied scalar kind, apply only to scalar kinds, and reject values equal to any listed operand.
- The `notEnumValues` keyword SHALL NOT apply to the `any` scalar (`JsonObject`), which has no scalar item type, or to an enumeration, a union, an option or any other kind that is not a scalar.
- If a `min`, `max`, `exclusiveMin` or `exclusiveMax` operand on a `date`, `datetime` or `duration` subject is not a JSON string, then every reader SHALL raise `INVALID_OPERAND` at `operands/value`.
- The `nonEmpty` keyword SHALL take `operands {}` and apply only to `string`, `bytes`, `sequence`, and `map` kinds.
- The `unique` keyword SHALL take `operands {}` and apply only to `sequence` kinds; it constrains element uniqueness of the sequence type itself, while FR-027 `multiplicity.unique` constrains a field's collection.
- The `format` keyword SHALL take `operands { name: string }` where `name` is a namespaced format identifier, and apply only to `string` scalars.
- If a constraint's keyword is applied to a type whose resolved structural kind or scalar is outside the keyword's applicability, then IR validation SHALL fail at the constraint with its locus.
- If a constraint's operands do not match the operand schema for its keyword, then IR validation SHALL fail at the constraint with its locus.
- If a constraint's keyword does not apply to its resolved subject, then every reader SHALL raise `CONSTRAINT_NOT_APPLICABLE` at the constraint and nothing else; its operands are not judged.
- The IR SHALL NOT provide an escape keyword or free-form operand carrier; vendor constraints use the namespaced `extensions[]` mechanism instead.

## Constraints

| ID | Constraint | Type | Validation |
|---|---|---|---|
| FR-029-CON-1 | Every constraint in every v1 positive fixture SHALL use a keyword in the closed enumeration (the v1 positive fixtures carry zero constraints today, so this holds vacuously; FR-029-AC-1 requires one v1.1 fixture per keyword). | Compatibility | Existing-fixture suite |
| FR-029-CON-2 | The compatibility classifier SHALL classify a keyword added to the enumeration as additive and a keyword removed or retyped as breaking. | Compatibility | Compatibility corpus |

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-029-AC-1 | Every keyword in the enumeration has one positive fixture whose operands validate. | Test |
| FR-029-AC-2 | A constraint with keyword `mnimum` fails validation with the constraint's locus. | Test |
| FR-029-AC-3 | A `min` constraint with `operands { value: "1" }` (string) fails validation. | Test |
| FR-029-AC-4 | A `pattern` constraint without `dialect` fails validation. | Test |
| FR-029-AC-5 | The schema declares no `keyword: string` path. Generic constraints have no untyped `operands` path, including `enumValues.values` items. The four scoped Rational keywords delegate operands under FR-142. | Analysis |
| FR-029-AC-6 | The config-service FR-006 `versionNumber` bound (`min: 1`) is expressed as a typed constraint in `fixtures/semantic/v1/positive/config-version-v2.json`. | Analysis |
| FR-029-AC-7 | A `minLength` constraint applied to an `integer` scalar fails validation with the constraint's locus. | Test |
| FR-029-AC-8 | A `pattern` constraint whose `regex` does not compile under `ecma-262` fails validation. | Test |
| FR-029-AC-9 | A `min` bound on a `string` field and a `min` bound on a `uuid` field raise `CONSTRAINT_NOT_APPLICABLE` at the constraint and no `INVALID_OPERAND`, in the Rust IR reader and the independent oracle. | Test (TC-2190) |
| FR-029-AC-10 | An `enumValues` constraint on a field typed `ix://filament/native/JsonObject` raises `CONSTRAINT_NOT_APPLICABLE` at the constraint and nothing else, in the Rust IR reader and the independent oracle. | Test (TC-2220) |
| FR-029-AC-11 | An `enumValues` constraint on a field typed by an enumeration raises `CONSTRAINT_NOT_APPLICABLE` at the constraint and nothing else, in the Rust IR reader and the independent oracle. | Test (TC-2221) |
| FR-029-AC-12 | A `min` bound whose operand is a JSON number on a `datetime`, `date` or `duration` field raises `INVALID_OPERAND` at `operands/value`, in the Rust IR reader and the independent oracle. | Test (TC-2222) |
| FR-029-AC-13 | `enumValues` applies only to scalar kinds; `any` (`JsonObject`) is not a scalar kind for it. | Test (TC-2220) |
| FR-029-AC-14 | A `unique` constraint whose subject resolves to a map, in a type definition's list, in a list that names the map, over an alias of the map or in a member's own list, raises `CONSTRAINT_NOT_APPLICABLE` at the constraint and nothing else, in the Rust IR reader and the independent oracle, and no generation target reaches its own refusal. | Test (TC-2260, TC-2161) |
| FR-029-AC-15 | A `notEnumValues` constraint rejects each listed scalar value and admits an unlisted value; invalid operand shapes and application to `any` are refused at the constraint. | Test |

## Dependencies

- **Upstream**: [FR-020](./FR-020-define-semantic-type-system-and-identity.md), [FR-025](./FR-025-classify-semantic-and-target-compatibility.md) (classifier corpus for CON-2), [US-006](../usecase/US-006-declare-typed-domain-structure.md)
- **Downstream**: semantic-core `ConstraintDecl` (issue #35)
