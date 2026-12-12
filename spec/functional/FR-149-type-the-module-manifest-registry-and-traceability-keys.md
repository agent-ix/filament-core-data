---
id: FR-149
title: "Type the module manifest's artifact data schema, registry and traceability keys"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-142"
    type: "references"
---
# FR-149: Type the module manifest's artifact data schema, registry and traceability keys

## Description

This requirement answers Linear PLAT-206 and the schema half of PLAT-900.
`schema/semantic/v1/module-manifest.schema.json` closes its root with
`additionalProperties: false`, yet live modules declare eight root keys it did
not name, and an artifact type's `data_schema` was an untyped object. The
schema is the contract the module loader and the installer enforce, so a key it
cannot see or a form it cannot type is unenforced.

The schema shapes below mirror the typed readers in quire-rs
(`src/vocab.rs`, `src/traceability.rs`, `src/grammar/mod.rs`,
`src/loader/manifest.rs`); where quire-rs ignores an unknown member the schema
does too, and where it denies one the schema does. Relations between members of
one declaration (a trace target named by a reference, a regular expression's
validity, one status value in one class) are checked by the consumer at module
load and are not restated here.

## Inputs

- A module manifest document

## Outputs

- A validation verdict from the published `module-manifest.schema.json`

## Behavior

- An artifact type's `data_schema` SHALL take the same two forms as an object type's (quoin FR-073): an inline JSON Schema object, or `{schema: <module-relative path to a .json file>}`. An object carrying `schema` or `digest` together with any other key, a path that is absolute, climbs with `..` or does not end in `.json`, and a non-object SHALL be refused.
- `lexicon`, `observable_verbs` and `vacuous_predicates` SHALL each be a map from term to `{definition: string, category?: string}`.
- `ambiguity_terms` SHALL be a map from term to `{definition, category?}` and SHALL refuse any other member of an entry.
- `property_idioms` SHALL be a map from phrase to `{definition, shape, category?}`, where `shape` is one of `round-trip`, `idempotence`, `ordering`, `invariant`, `error-case`, `lifecycle`, `concurrency`, `universal`, `example`, `unclassified`.
- `grammar_severity` SHALL be a map from a `<grammar>:<check>` key (two non-empty halves, no whitespace, exactly one colon) to `off`, `warning` or `error`.
- `verification_catalog` SHALL be a map from method id to an entry with non-blank `name`, `class` and `definition` and optional `evidence_kind`, `cost`, `applicability` (rule name to a list of strings) and `tooling` (a list of strings), and SHALL refuse any other member.
- `traceability` SHALL be the declarative traceability model: `exclude`, `source_exclude`, `trace_targets`, `document_references`, `status`, `trace_tags` (`markers`, `implements`), `vocabularies` (`test_type`, `test_type_column`, `no_source_symbol`, `retired`), `obligations`, `required_relations`, `acyclic_edges` and `vocabulary_coverage`, each entry with the required and optional members the quire-rs reader declares, and SHALL refuse an undeclared member at any level of it.
- A trace target SHALL declare `from` as `table_row` (the default), `list_item` or `heading`. A `table_row` target SHALL declare `id_column` and no `pattern`; a `list_item` or `heading` target SHALL declare `pattern` and no `id_column`.
- A `trace_tags.implements` form SHALL accept `syntax: rust_attribute` only for `rust` and `syntax: python_decorator` only for `python`. A `markers` form SHALL refuse `syntax`.
- An obligation SHALL NOT name both `target` and `archetype`, and SHALL name one of them; an obligation naming `archetype` SHALL also name `section` and `id_format`. A combinatorial `strength` SHALL be at least 1.
- A required relation SHALL declare a non-empty `edges` and a `direction` of `outgoing`, `incoming` or `either`.
- A required relation MAY declare `where`: an object of exactly `field` (a non-blank string) and `values` (a non-empty list of non-blank strings). That no two `values` are equal after trimming and ASCII case folding cannot be expressed in JSON Schema; the schema does not state it and the module loader enforces it (quire-rs FR-058).
- An archetype in `artifact_types`, `object_types` or `archetypes` MAY declare `record_validation`: an object of exactly `schema` (a non-empty string path) and `locate_absence_at` (a non-empty string), both required (quire-rs FR-069). Whether the path resolves and whether `locate_absence_at` names a `yield_pattern.match` key are checked by the loader.

- A locator `assert` SHALL additionally declare, as the quire-rs `LocatorAssert` reader does, `optional_columns` (list of strings), `max_rows` (integer, at least 0), `matches` (non-empty string), `choices` (list of strings), `column_choices` (header to list of strings), `column_patterns` (header to non-empty string), `from_vocabulary` (non-empty string) and `column_vocabularies` (header to non-empty string), and SHALL refuse a value of another type.
- An `edge_types` entry SHALL additionally accept boolean `composite` and boolean `symmetric`.
- A `lint_rules` entry SHALL be the quire-rs `LintRule`: an object with `type` of `table_column_values`, `section_body_pattern` or `forbidden_section`, a non-empty `id` and `section`, and optional `archetypes`, `message` and `severity` (`warning` or `error`). A `table_column_values` rule SHALL declare `column` and `allowed`, and its optional `annotation_pattern` SHALL be a string. A `section_body_pattern` rule SHALL declare a string `pattern`. A `pattern` that is not a string SHALL be refused on every rule type.
- `plain_language_profiles` SHALL be a map from profile id to `{version, sentence_word_limit, max_heading_level_step}` with optional `document_types`, `known_acronyms` and `ignored_uppercase_terms`, refusing any other member; `clause_sets` SHALL be a list of non-empty strings.

The scalar-or-list `section` is one named definition (`SectionList` for the list form). The `oneOf` of a string and that list stays at each use, because the Python generation inspection classifies a root-level `oneOf` definition as degraded.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-149-AC-1 | An artifact type with an inline `data_schema` or a `{schema: "schemas/a.data.json"}` reference is accepted; a reference alongside another key or `digest`, a `digest` alone, an absolute, `..` or non-`.json` path, an empty path and a string `data_schema` are refused. | Test (TC-1898) |
| FR-149-AC-2 | `lexicon`, `observable_verbs`, `vacuous_predicates`, `ambiguity_terms` and `property_idioms` entries with the stated members are accepted; an entry missing `definition`, with a non-string member, a property idiom with a missing or unknown `shape`, and an ambiguity term with an extra member are refused, while a lexicon entry with an extra member is accepted. | Test (TC-1899) |
| FR-149-AC-3 | `grammar_severity` with `ac:vacuous-outcome: error` is accepted; a key with no colon, two colons, an empty half or whitespace, and a level outside `off`, `warning`, `error` are refused. | Test (TC-1900) |
| FR-149-AC-4 | A full `verification_catalog` entry is accepted; an entry missing `class`, with a blank `class`, an empty `name`, an undeclared member, a non-list `applicability` value or a string `tooling` is refused. | Test (TC-1901) |
| FR-149-AC-5 | A `traceability` block exercising every member, including `from: list_item` and `heading` targets, `retired` and `implements` forms with `rust_attribute` for Rust and `python_decorator` for Python, is accepted. An undeclared member, an empty `section` list, a trace target whose `id_column` and `pattern` disagree with its `from`, a `syntax` outside an `implements` form or with an unknown or mismatched language and syntax pair, a non-list `retired`, an obligation naming both or neither of `target` and `archetype` or `archetype` without `section` or `id_format`, a combinatorial `strength` of 0, a required relation with no `edges`, an unknown `direction` or a `check` containing a colon, a marker of an unknown `language`, a status without `column` and a document reference without `targets` are refused. | Test |
| FR-149-AC-6 | Each of `optional_columns`, `max_rows`, `matches`, `choices`, `column_choices`, `column_patterns`, `from_vocabulary` and `column_vocabularies` is accepted in a locator `assert` with a value of its stated type and refused with a value of another type or, for `from_vocabulary`, an empty string. | Test (TC-1903) |
| FR-149-AC-7 | An `edge_types` entry with boolean `composite` or `symmetric` is accepted; a non-boolean value is refused. | Test (TC-1904) |
| FR-149-AC-8 | A `lint_rules` entry of each of the three `type` values is accepted, with a string `pattern` on a `section_body_pattern` rule; an entry with no `type`, an unknown `type`, an object `pattern` on any rule type, a `table_column_values` rule without `column` or without `allowed`, or a `section_body_pattern` rule without `pattern` is refused. | Test (TC-1905) |
| FR-149-AC-9 | A `plain_language_profiles` map and a `clause_sets` list of paths are accepted; a profile with an undeclared member or a zero `sentence_word_limit`, and a non-list `clause_sets`, are refused. | Test (TC-1906) |
| FR-149-AC-10 | A required relation with `where: {field, values}` is accepted; a `where` with an extra member, a missing `field` or `values`, an empty `values`, a blank `field` or a blank `values` entry is refused. Duplicate `values` after trim and case folding are not a schema concern. | Test (TC-1907) |
| FR-149-AC-11 | An entry of `artifact_types`, `object_types` and `archetypes` with `record_validation: {schema, locate_absence_at}` is accepted; in each section a `record_validation` missing `schema` or `locate_absence_at`, with an empty `schema` or `locate_absence_at`, or with an unknown member is refused. | Test (TC-1908) |

## Dependencies

- **Referenced**: [FR-142](./FR-142-declare-construct-kinds-as-module-data.md) (object-type declarations in the same manifest), quoin FR-073 (the `data_schema` reference form), quire-rs FR-043, FR-047, FR-048, FR-050, FR-052, FR-054, FR-056, FR-058 (`where`) and FR-069 (`record_validation`) (the typed readers)
