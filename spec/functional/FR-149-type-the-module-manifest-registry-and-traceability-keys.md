---
id: FR-149
title: "Type the module manifest's artifact data schema, registry and traceability keys"
type: FR
relationships:
  - target: "ix://agent-ix/filament-core-data/US-005"
    type: "implements"
  - target: "ix://agent-ix/filament-core-data/FR-142"
    type: "references"
  - target: "ix://agent-ix/quire-rs/FR-101"
    type: "depends_on"
  - target: "ix://agent-ix/quire-rs/FR-107"
    type: "depends_on"
  - target: "ix://agent-ix/quire-rs/FR-108"
    type: "depends_on"
  - target: "ix://agent-ix/quire-rs/FR-109"
    type: "depends_on"
  - target: "ix://agent-ix/quire-rs/FR-110"
    type: "depends_on"
  - target: "ix://agent-ix/quire-rs/FR-111"
    type: "depends_on"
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
(`src/vocab.rs`, `src/traceability.rs`, `src/evidence_kinds.rs`,
`src/grammar/mod.rs`, `src/loader/manifest.rs`); where quire-rs ignores an unknown member the schema
does too, and where it denies one the schema does. Relations between
declarations (a trace target named by a reference, a regular expression's
validity, one status value in one class) are checked by the consumer at module
load and are not restated here. Which members of one entry go together is
stated here, because a JSON Schema can express it.

The Quire revision these shapes follow is the one
`crates/module-manifest-reader/Cargo.toml` pins for this comparison. The crates that generate code pin their own revision. Moving the
comparison's pin is the moment a new Quire key reaches this schema.

The comparison covers the key lists that the reader declares. The reader checks
the members of a `where` selector, of a `when_any` condition, of an endpoint
test and of the place of a fact by hand and declares no list for them.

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
- `traceability` SHALL be the declarative traceability model: `exclude`, `source_exclude`, `trace_targets`, `table_assertions`, `document_references`, `status`, `trace_tags` (`markers`, `implements`, `formalizes`), `trace_id_qualifiers`, `vocabularies` (`test_type`, `test_type_column`, `no_source_symbol`, `retired`), `obligations`, `required_relations`, `acyclic_edges`, `design_relations`, `vocabulary_coverage`, `carried_fields`, `field_consistency`, `required_fields`, `vocabulary`, `field_limits`, `row_order`, `link_agreement`, `row_names`, `single_owner`, `flow_rules`, `path_policies`, `path_families` and `remediations`, each entry with the required and optional members the quire-rs reader declares, and SHALL refuse an undeclared member at any level of it.
- The keys the schema accepts in the manifest root, in `traceability`, in each traceability entry and in a locator `assert` SHALL equal the keys the pinned quire-rs reader accepts there. A test SHALL take the reader's keys from the reader itself and SHALL NOT hold a copy of them, so that a key added to quire-rs fails the test when the pin moves.
- A trace target SHALL declare `from` as `table_row` (the default), `list_item`, `heading` or `frontmatter_id`. A `table_row` target SHALL declare `section` and `id_column` and no `pattern`; a `list_item` or `heading` target SHALL declare `section` and `pattern` and no `id_column`; a `frontmatter_id` target SHALL declare none of the three. `id_column` SHALL be one column name or a non-empty list of non-blank names.
- A `table_row` trace target MAY declare `parent_target` and `parent_id_column`, both or neither. A target with a parent MAY declare `all_children_value_warning`, an object of exactly `column` and `value`. A target MAY declare `required_references`, a list of distinct non-blank names.
- A `table_assertions` entry SHALL be selected by `kind`: `unique_ids` with exactly `name` and `target`, or `all_pairs_unequal` with exactly `name`, `left_target`, `left_column`, `right_target` and `right_column`.
- A document reference MAY declare `kind_column` and `kind_targets`, both or neither; `kind_targets` SHALL be a non-empty map from kind to a non-empty list of target names.
- A `trace_tags` form SHALL pair `language` and `syntax` as this table states, where `typescript` includes its alias `ts`, and SHALL refuse any other pair. Only a `shell` form in `markers` MAY declare `entry_paths`.

  | List | `language` | `syntax` |
  |---|---|---|
  | `markers` | `rust`, `python`, `typescript` | absent |
  | `markers` | `shell` | `comment`, required |
  | `markers` | `c`, `cpp` | `comment` or `c_macro`, required |
  | `markers` | `ada` | absent or `comment` |
  | `markers` | `csharp` | `csharp_attribute`, required |
  | `markers` | `java` | `java_annotation`, required |
  | `markers` | `go` | `go_call`, required, with a `template` |
  | `implements` | `rust` | absent or `rust_attribute` |
  | `implements` | `python` | absent or `python_decorator` |
  | `implements` | `typescript` | absent, `typescript_decorator` or `typescript_wrapper` |
  | `implements` | `shell`, `ada` | absent or `comment` |
  | `implements` | `c`, `cpp` | `comment` or `c_macro`, required |
  | `implements` | `csharp` | `csharp_attribute`, required |
  | `implements` | `java` | `java_annotation`, required |
  | `implements` | `go` | `comment`, required |
  | `formalizes` | `qsl` | `comment`, required |

- A `trace_id_qualifiers` entry SHALL be exactly `prefix`, without whitespace, and `repository`, of the form `<org>/<repo>`.
- An obligation MAY declare `criticality_field`, and a vocabulary coverage entry MAY declare `enabled_when_any`, a list of strings.
- An obligation SHALL NOT name both `target` and `archetype`, and SHALL name one of them; an obligation naming `archetype` SHALL also name `section` and `id_format`. A combinatorial `strength` SHALL be at least 1.
- A required relation SHALL declare a non-empty `edges` and a `direction` of `outgoing`, `incoming` or `either`.
- A required relation MAY declare `where`: an object of exactly `field` (a non-blank string) and `values` (a non-empty list of non-blank strings). That no two `values` are equal after trimming and ASCII case folding cannot be expressed in JSON Schema; the schema does not state it and the module loader enforces it (quire-rs FR-058).
- A required relation MAY declare `to_where` and `unless`, each of the same form as `where`; `when_any`, a non-empty list of `{verb, direction, other}` where `direction` is `outgoing` or `incoming` and `other` is a non-empty list; and `record_keys`, a non-empty list of distinct non-blank strings. It MAY declare `to_require`, a non-empty list of endpoint tests, and `every`, a boolean; one whose `every` is `true` SHALL declare `to_where` or `to_require`. That `unless` leaves a value of a `where` over the same field cannot be expressed in JSON Schema; the module loader checks it (quire-rs FR-058). `design_relations` SHALL be a list of distinct non-blank relation names.
- `carried_fields`, `field_consistency`, `required_fields` and `vocabulary` entries SHALL name the archetypes they read in `from` as one non-blank name or a non-empty list of them, and a `field_consistency` entry its `to` likewise.
  - A `carried_fields` entry SHALL be exactly `name` (a lower-case letter, then lower-case letters, digits and `_`), `from` and `key`.
  - A `field_consistency` entry SHALL declare `name`, `from`, `field`, `edges`, `direction` (`incoming` or `outgoing`), `to`, `to_field`, `order_from` (`archetype`, `field`), `rule: not_below` and `check`, and MAY declare `via` (`archetype`, `edges`, `direction`).
  - A `required_fields` entry SHALL declare `name`, `from`, `field` and `check`, and MAY declare `exclude` and `where`.
  - A `vocabulary` entry SHALL be exactly `name`, `from`, `field`, `carried` and `check`.
- `field_limits` (quire-rs FR-107), `row_order` (FR-108), `link_agreement` (FR-109), `row_names` (FR-110) and `single_owner` (FR-111) entries SHALL declare `name`, `from` and `check`, with `from` as above. A record link SHALL be exactly a non-empty `edges`, a `direction` (`incoming` or `outgoing`) and `to`, one non-blank name or a non-empty list of them.
  - A `field_limits` entry SHALL declare `field` and `at_most`, and MAY declare `where` and a record link `link`. A field SHALL be `key` or `key.member` with no blank part. `at_most` SHALL be exactly `amount`, exactly `time`, or exactly `time`, `plus` and `unit` (`minutes`, `hours` or `days`). An entry with a `link` SHALL NOT have a `time` alone.
  - A `row_order` entry SHALL be exactly `name`, `from`, `section`, `order_column`, `item_column`, the record link `after` and `check`.
  - A `link_agreement` entry SHALL declare the record link `subject`, `link`, a record link or a list of one or two, and exactly one of `reaches`, a record link, and `lists`, exactly a `section` and an `item_column`. It MAY declare `where` and `rule`, `same` or `different`.
  - A `row_names` entry SHALL be exactly `name`, `from`, `rows`, of the form of `lists`, a non-empty list `named_in` of places and `check`. A place SHALL declare `section` and MAY declare `item_column`.
  - A `single_owner` entry SHALL be exactly `name`, `from`, the record link `link`, `lists` and `check`.
  - A `section` SHALL be one non-blank heading or a non-empty list of them, as `from` is for names.
  - JSON Schema cannot express that `order_column` and `item_column` differ, that `reaches` and `subject` share an archetype, that a `named_in` place is not the `rows` table itself or its section without a column, or which verbs and archetypes the module declares. The module loader checks these.
- A `flow_rules` entry SHALL declare `name`, a non-empty `subject`, a non-empty `match`, `check` and `rationale`, and MAY declare `unless_any` and `remediations`. A condition in `match` or `unless_any` SHALL declare `field`, exactly one of `path` (at most two steps) and `any_path` (a non-empty list of such paths), and exactly one of `any_of` (a non-empty list), `absent: true` and `present: true`. A step SHALL declare `edge`, `direction` and a non-empty `to`, and MAY declare `require`, a non-empty list of endpoint tests.
- An endpoint test SHALL be a non-blank `field` and exactly one of `none_of` (a non-empty list of non-blank strings) and `in_effect: true` (quire-rs FR-105). That no two `none_of` values are equal after trimming and ASCII case folding is checked by the module loader.
- A `remediations` entry SHALL declare `name`, `description` and exactly one of `adds` (`edge`, `direction`, `from`, `field`, `value`), `sets` (`field`, `value`) and `removes` (`edge`, `direction`).
- A `path_policies` entry SHALL be exactly `id`, `version` and `families`, a map from family name to `{directions, minimum_confidence}`, where a direction is `forward` or `reverse` and the confidence is `declared` or `verified`. `path_families` SHALL be a map from `<package>:<family>` to `{verb, from_types, to_types, declarations, edge_fields}` with an optional `metadata_field`; a declaration is `frontmatter` or `relationship_row`, and an edge field is `string`, `boolean` or `integer`. The form of a family name and the types it uses are checked by the consumer.
- `evidence_kinds` SHALL be a map from an evidence kind to exactly `description` (a non-blank string) and `facts`, a non-empty map from a fact name to a non-blank string (quire-rs FR-106).
- An archetype in `artifact_types`, `object_types` or `archetypes` MAY declare `provides`: a map from an evidence kind to a non-empty map from a fact to its place. A place SHALL be the name of a field, exactly `field` and a non-empty list `is` of values, or exactly `link`; each name and value SHALL be a non-empty string without white space at either end. Whether the type has that field or link, and whether the kind and the fact are declared, are checked by the loader.
- An archetype in `artifact_types`, `object_types` or `archetypes` MAY declare `record_validation`: an object of exactly `schema` (a non-empty string path) and `locate_absence_at` (a non-empty string), both required (quire-rs FR-069). Whether the path resolves and whether `locate_absence_at` names a `yield_pattern.match` key are checked by the loader.

- A locator `assert` SHALL additionally declare, as the quire-rs `LocatorAssert` reader does, `optional_columns` (list of strings), `max_rows` (integer, at least 0), `matches` (non-empty string), `choices` (list of strings), `column_choices` (header to list of strings), `column_patterns` (header to non-empty string), `from_vocabulary` (non-empty string) and `column_vocabularies` (header to non-empty string), and SHALL refuse a value of another type. It MAY declare `key_product`: a non-empty `keys` map, and optional `references` map, from a column header to `{section, column}`.
- An artifact type's `allowed_links` SHALL be a list of verbs or, as on an object type, a map from verb to a list of target tokens.
- An `edge_types` entry SHALL additionally accept boolean `composite` and boolean `symmetric`.
- A `lint_rules` entry SHALL be the quire-rs `LintRule`: an object with `type` of `table_column_values`, `section_body_pattern` or `forbidden_section`, a non-empty `id` and `section`, and optional `archetypes`, `message` and `severity` (`warning` or `error`). A `table_column_values` rule SHALL declare `column` and `allowed`, and its optional `annotation_pattern` SHALL be a string. A `section_body_pattern` rule SHALL declare a string `pattern`. A `pattern` that is not a string SHALL be refused on every rule type.
- `plain_language_profiles` SHALL be a map from profile id to `{version, sentence_word_limit, max_heading_level_step}` with optional `document_types`, `known_acronyms` and `ignored_uppercase_terms`, refusing any other member; `clause_sets` and `crosswalk_sets` (quire-rs FR-101) SHALL each be a list of non-empty strings.

The scalar-or-list `section` has a named definition for its list form: `NameList` in `row_order`, `lists`, `rows` and `named_in`, which refuses a blank heading, and `SectionList` in the older entries, which does not. The `oneOf` of a string and that list stays at each use, because the Python generation inspection classifies a root-level `oneOf` definition as degraded.

## Acceptance Criteria

| ID | Criteria | Verification |
|---|---|---|
| FR-149-AC-1 | An artifact type with an inline `data_schema` or a `{schema: "schemas/a.data.json"}` reference is accepted; a reference alongside another key or `digest`, a `digest` alone, an absolute, `..` or non-`.json` path, an empty path and a string `data_schema` are refused. | Test (TC-1898) |
| FR-149-AC-2 | `lexicon`, `observable_verbs`, `vacuous_predicates`, `ambiguity_terms` and `property_idioms` entries with the stated members are accepted; an entry missing `definition`, with a non-string member, a property idiom with a missing or unknown `shape`, and an ambiguity term with an extra member are refused, while a lexicon entry with an extra member is accepted. | Test (TC-1899) |
| FR-149-AC-3 | `grammar_severity` with `ac:vacuous-outcome: error` is accepted; a key with no colon, two colons, an empty half or whitespace, and a level outside `off`, `warning`, `error` are refused. | Test (TC-1900) |
| FR-149-AC-4 | A full `verification_catalog` entry is accepted; an entry missing `class`, with a blank `class`, an empty `name`, an undeclared member, a non-list `applicability` value or a string `tooling` is refused. | Test (TC-1901) |
| FR-149-AC-5 | A `traceability` block exercising every member, including `from: list_item` and `heading` targets, `retired` and `implements` forms with `rust_attribute` for Rust and `python_decorator` for Python, is accepted. An undeclared member, an empty `section` list, a trace target whose `id_column` and `pattern` disagree with its `from`, an unknown `syntax` or a mismatched language and syntax pair, a non-list `retired`, an obligation naming both or neither of `target` and `archetype` or `archetype` without `section` or `id_format`, a combinatorial `strength` of 0, a required relation with no `edges`, an unknown `direction` or a `check` containing a colon, a marker of an unknown `language`, a status without `column` and a document reference without `targets` are refused. | Test |
| FR-149-AC-6 | Each of `optional_columns`, `max_rows`, `matches`, `choices`, `column_choices`, `column_patterns`, `from_vocabulary` and `column_vocabularies` is accepted in a locator `assert` with a value of its stated type and refused with a value of another type or, for `from_vocabulary`, an empty string. | Test (TC-1903) |
| FR-149-AC-7 | An `edge_types` entry with boolean `composite` or `symmetric` is accepted; a non-boolean value is refused. | Test (TC-1904) |
| FR-149-AC-8 | A `lint_rules` entry of each of the three `type` values is accepted, with a string `pattern` on a `section_body_pattern` rule; an entry with no `type`, an unknown `type`, an object `pattern` on any rule type, a `table_column_values` rule without `column` or without `allowed`, or a `section_body_pattern` rule without `pattern` is refused. | Test (TC-1905) |
| FR-149-AC-9 | A `plain_language_profiles` map and a `clause_sets` and a `crosswalk_sets` list of paths are accepted; a profile with an undeclared member or a zero `sentence_word_limit`, and a `clause_sets` or `crosswalk_sets` that is no list of non-empty strings, are refused. | Test (TC-1906) |
| FR-149-AC-10 | A required relation with `where: {field, values}` is accepted; a `where` with an extra member, a missing `field` or `values`, an empty `values`, a blank `field` or a blank `values` entry is refused. Duplicate `values` after trim and case folding are not a schema concern. | Test (TC-1907) |
| FR-149-AC-11 | An entry of `artifact_types`, `object_types` and `archetypes` with `record_validation: {schema, locate_absence_at}` is accepted; in each section a `record_validation` missing `schema` or `locate_absence_at`, with an empty `schema` or `locate_absence_at`, or with an unknown member is refused. | Test (TC-1908) |
| FR-149-AC-12 | A manifest that declares every `traceability` key and every member this requirement names for them is accepted by the schema, and the pinned quire-rs reader loads it and drops no declaration. | Test (TC-2650) |
| FR-149-AC-13 | Each single change to that manifest which breaks one rule of the Behavior section is refused by the schema at the changed entry, and the pinned quire-rs reader refuses or drops that declaration too. | Test (TC-2651) |
| FR-149-AC-14 | The keys of the manifest root, `traceability`, each traceability entry and the locator `assert` equal the keys the pinned quire-rs reader declares, read from the reader at test time. | Test (TC-2652) |
| FR-149-AC-15 | A `path_policies` or `path_families` entry with an unknown direction, confidence, declaration or edge-field type, a missing member, or an empty `id`, `version`, `verb`, `from_types`, `to_types` or `declarations` is refused. | Test (TC-2653) |
| FR-149-AC-16 | A locator `assert` with `key_product` and an artifact type with `allowed_links` as a list or as a map are accepted; a `key_product` with no `keys`, a source missing `section` or `column` and an `allowed_links` that is a string are refused. | Test (TC-2654) |
| FR-149-AC-17 | A manifest with `evidence_kinds` and a type with `provides` that names a field, a field with values and a link is accepted. A kind without `description` or `facts`, with an empty `facts`, a blank text or an extra member, a provided kind without facts, and a place that is a list, has a `field` without `is`, an empty `is`, or both `field` and `link` are refused. | Test (TC-2650, TC-2651) |
| FR-149-AC-18 | `to_require` on a required relation and `require` on a flow step are accepted; an empty list, a test without `field`, with neither or both of `none_of` and `in_effect`, an empty `none_of` and `in_effect: false` are refused. | Test (TC-2650, TC-2651) |
| FR-149-AC-19 | `field_limits` entries with an amount, a time and a time with an added amount, a `row_order` entry and `link_agreement` entries with `reaches` and with `lists` are accepted. A field with a blank or a third part, a `link` or `where` that is null, a record link without `edges` or `to` or with another direction, an `at_most` of another form, a `link` beside a `time` alone, a missing or blank section, a missing column, `after`, `subject`, `link` or `check`, a member that the entry does not declare, and neither or both of `reaches` and `lists` are refused. | Test (TC-2650, TC-2651) |
| FR-149-AC-20 | `unless` on a required relation, a `link_agreement` entry with a `link` of two steps and `rule: different`, a `row_names` entry with a place that has a column and one that has none, and a `single_owner` entry are accepted. An `unless` that is null, lacks `values` or has none, a `link` of no step or of three, an unknown or null `rule`, a `row_names` entry without a place, a place without a section or with a null or blank column, a `single_owner` whose `link` is a list, a missing `from`, `rows`, `link`, `lists` or `check`, and a member that an entry, a place or a step does not declare are refused. | Test (TC-2650, TC-2651) |
| FR-149-AC-21 | A required relation with `every: true` and `to_where` is accepted. An `every` that is null or not a boolean, and `every: true` without `to_where` and `to_require`, are refused. | Test (TC-2650, TC-2651) |

## Dependencies

- **Referenced**: [FR-142](./FR-142-declare-construct-kinds-as-module-data.md) (object-type declarations in the same manifest), quoin FR-073 (the `data_schema` reference form), quire-rs FR-043, FR-047, FR-048, FR-050, FR-052, FR-054, FR-056, FR-058 (`where`), FR-069 (`record_validation`), FR-090 and FR-091 (field rules), FR-096 (flow rules), FR-103 (path queries), FR-105 (endpoint tests) and FR-106 (evidence kinds) (the typed readers)
