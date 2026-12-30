# Changes to the published schema documents

Each version lists the changes to the schema bundles since the
version before it. A change is `breaking` when a document that the version
before accepts can be refused, `additive` when further documents are accepted,
and `patch` when the same documents are accepted.
Source entries 0.7.0 through 0.9.0 were prepared without publication. The
published predecessor of 0.10.0 is 0.6.0.

## 0.11.0

- additive: `module-manifest`: `crosswalk_sets`, and in `traceability` `field_limits`,
  `row_order`, `link_agreement`, `row_names` and `single_owner`, and `unless` and `every` on a
  required relation, in `semantic/v2/`.
- breaking: `module-manifest`: embedded `semantic.imports` and `semantic.import_types` now validate every property name as a package identity, rejecting malformed keys that v2 previously accepted.
- additive: `common` and `module-manifest`: package identities accept one or more name-path segments after the owner; the existing two-component form remains valid.

## 0.10.0

- additive: Publish the current contracts in `semantic/v2/` under their own schema IDs, and retain the previously published 0.6.0 bundle in `semantic/v1/` at its original IDs. The 0.7.0 through 0.9.0 entries below describe the changes carried forward in v2.

## 0.9.0

- additive: `module-manifest`: `evidence_kinds`, and `provides` on a type.
- additive: `module-manifest`: `to_require` on a required relation, and `require` on a step of a flow rule.
- additive: `module-manifest`: the Ada, C#, Java and Go trace tag forms, and `c_macro` on a C or C++ form.

## 0.8.0

- additive: `common` and `module-manifest`: the targets `java`, `csharp` and `c99`.

## 0.7.0

- breaking: `common`, `compiler-request` and `output-manifest`: a relative path that holds a backslash or a line terminator is refused.
- breaking: `semantic-ir`: the native clock and unit identities are `ix://filament/...`, and the clause language `quire` is `filament`. The `ix://quire/...` identities and `quire` are refused.
- breaking: `semantic-ir`: a type of meaning `filament.meaning.model.value-type/v1` is held to the value-type form.
- additive: `semantic-ir`: the `rational` scalar with its bound constraints and `unit`, the `stateField` of a construct and the typed `fails` of an operation.
- additive: `module-manifest`: `core_record`, and `python_decorator` on a `trace_tags.implements` form.
- additive: `module-manifest`: the `traceability` keys `table_assertions`, `trace_id_qualifiers`, `design_relations`, `carried_fields`, `field_consistency`, `required_fields`, `vocabulary`, `flow_rules`, `path_policies`, `path_families` and `remediations`.
- additive: `module-manifest`: `to_where`, `when_any` and `record_keys` on a required relation.
- additive: `module-manifest`: `frontmatter_id`, parent and child rows, `required_references` and a list `id_column` on a trace target; `kind_column` and `kind_targets` on a document reference; `criticality_field` on an obligation; `enabled_when_any` on a vocabulary coverage entry.
- additive: `module-manifest`: the C, C++, shell, TypeScript and QSL trace tag forms, with `entry_paths` on a shell marker.
- additive: `module-manifest`: `key_product` in a locator `assert`, and `allowed_links` of an artifact type as a map.
- patch: `module-manifest`: descriptions name Filament where they named Quire.

## 0.6.0

The first version this record covers.
