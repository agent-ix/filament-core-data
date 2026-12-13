//! FR-094 "Relationships": frontmatter edges lowered under the fixture
//! business module and the fixture-edges registry, over committed
//! fixture bundles. Nothing here reads the environment.

use std::fs;
use std::path::{Path, PathBuf};

mod common;

use agent_ix_extraction_frontend::diagnostics::{Code, Diagnostic, Locus, Severity, WireCode};
use agent_ix_extraction_frontend::{
    extract, frontmatter_edges, is_blocked, lift as lift_document, lower_bundle, resolve, Bundle,
    Extractions, LiftOutcome, LiftRequest, Limits, Lowered, Resolutions, PART_OF,
};
use common::without;
use ix_trace_rs::trace;
use proptest::prelude::*;
use proptest::test_runner::{Config, TestRunner};
use serde_json::{json, Value};

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn fixture(name: &str) -> PathBuf {
    crate_dir().join("fixtures").join(name)
}

fn business_module() -> PathBuf {
    fixture("modules/fixture-domain")
}

fn edge_vocabulary() -> PathBuf {
    fixture("modules/fixture-edges")
}

fn limits() -> Limits {
    Limits::declared().expect("limits.json parses")
}

struct Lift {
    bundle: Bundle,
    extractions: Extractions,
    #[allow(dead_code)]
    resolutions: Resolutions,
    lowered: Lowered,
}

fn lift_at(root: &Path, modules: &[&Path]) -> Lift {
    let bundle =
        Bundle::load(root, modules).unwrap_or_else(|r| panic!("{} refused: {r}", root.display()));
    let extractions = extract(&bundle);
    let resolutions = resolve(&bundle, &extractions);
    let lowered = lower_bundle(&bundle, &extractions, &resolutions, &limits());
    Lift {
        bundle,
        extractions,
        resolutions,
        lowered,
    }
}

/// A lift under the business module and the fixture-edges registry.
fn lift(name: &str) -> Lift {
    lift_at(&fixture(name), &[&business_module(), &edge_vocabulary()])
}

fn types_json(lift: &Lift) -> Vec<Value> {
    lift.lowered
        .types
        .iter()
        .map(|t| serde_json::to_value(t).expect("serialises"))
        .collect()
}

fn type_named<'a>(types: &'a [Value], display_name: &str) -> &'a Value {
    types
        .iter()
        .find(|t| t["displayName"] == display_name)
        .unwrap_or_else(|| panic!("no definition named {display_name}"))
}

fn relationships(record: &Value) -> Vec<Value> {
    record["relationships"]
        .as_array()
        .unwrap_or_else(|| panic!("{} carries no relationships[]", record["displayName"]))
        .clone()
}

fn with_verb<'a>(relationships: &'a [Value], verb: &str) -> Vec<&'a Value> {
    relationships
        .iter()
        .filter(|r| r["sourceEnd"]["role"] == verb)
        .collect()
}

fn with_code(diagnostics: &[Diagnostic], code: Code) -> Vec<&Diagnostic> {
    diagnostics
        .iter()
        .filter(|d| d.code == WireCode::Registry(code))
        .collect()
}

fn head(lift: &Lift, path: &str) -> Locus {
    Locus::head(&lift.bundle.package().source_identity(), path)
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("mkdir");
    for entry in fs::read_dir(from).expect("read_dir") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("copy");
        }
    }
}

fn located_module(root: &Path) -> PathBuf {
    let module = root.join("fixture-domain");
    copy_tree(&business_module(), &module);
    let manifest = module.join("manifest.yaml");
    let text = fs::read_to_string(&manifest)
        .expect("manifest")
        .replace(", relationships]", ", relationships, located-relationships]")
        .replace("- name: domain\n", "- name: domain\n  roles: [composite-owner]\n")
        .replace("category: structural, inverse: part_of }\n  aggregates:", "category: structural, inverse: part_of, composite: true }\n  aggregates:")
        .replace("contains: [entity, aggregate_root,", "contains: [entity, nested_entity, aggregate_root,")
        .replace("persists: [aggregate_root, entity]", "persists: [aggregate_root, entity, nested_entity]")
        .replace("roles: [domain-object, aggregate-member, composite-owner]", "roles: [domain-object, persistable, aggregate-member, composite-owner]")
        .replace(
            "- name: entity\n",
            "        relationships:\n          from: table_row\n          under_section: Relationships\n          required: false\n          assert:\n            columns: [Name, Verb, Target, Multiplicity]\n- name: entity\n",
        )
        .replace("references: [aggregate_root, enumeration]", "references: [aggregate_root, enumeration, event]")
        .replace(
            "category: structural, inverse: part_of }\n  composes:",
            "category: structural, inverse: member_of, composite: true }\n  composes:",
        )
        .replace(
            "columns: [Name, Verb, Target, Multiplicity]",
            "columns: [Name, Verb, Target, Multiplicity, Source Multiplicity]\n            optional_columns: [Source Multiplicity]",
        )
        .replace(
            "        members:\n          from: table_row\n          under_section: Members\n          required: true\n          assert:\n            columns: [Member, Multiplicity]\n            min_rows: 1\n",
            "",
        );
    fs::write(manifest, text).expect("located manifest");
    for name in ["AggregateRoot", "Domain", "Entity"] {
        let schema_path = module.join("schemas").join(format!("{name}.json"));
        let mut schema: Value =
            serde_json::from_slice(&fs::read(&schema_path).expect("schema bytes"))
                .expect("schema JSON");
        let items =
            json!({ "$ref": "https://schemas.agent-ix.org/semantic-core/0.5.0/RelationDecl.json" });
        schema["properties"]["relations"]["type"] = json!("array");
        schema["properties"]["relations"]["items"] = items.clone();
        if name == "AggregateRoot" {
            schema["properties"]["members"]["items"] = items;
            schema["properties"]["members"]["readOnly"] = json!(true);
        }
        fs::write(
            schema_path,
            serde_json::to_vec(&schema).expect("schema bytes"),
        )
        .expect("located schema");
    }
    module
}

const LOCATED_AGGREGATE: &str = r#"---
id: OrderGroup
title: Order Group
name: OrderGroup
type: aggregate_root
object: aggregate_root
relationships:
  - target: GraphOnly
    type: aggregates
---
# Order Group

## Properties

| Field | Type | Multiplicity | Constraints |
|---|---|---|---|
| id | UUID | 1..1 | identity |

## Invariants

### has_identity

```ocl
self.id <> null
```

## Relationships

| Name | Verb | Target | Multiplicity | Source Multiplicity |
|---|---|---|---|---|
| partner | aggregates | Partner | 1..2 | 2..4 |
| buyer | aggregates | Partner | 0..1 | |
"#;

const LOCATED_ENTITY: &str = r#"---
id: Partner
title: Partner
type: entity
object: entity
---
# Partner

## Properties

| Field | Type | Multiplicity | Constraints |
|---|---|---|---|
| id | UUID | 1..1 | identity |
"#;

const LOCATED_NAMESPACE: &str = r#"---
id: Root
title: Root
type: domain
object: domain
---
# Root

## Bounded Context

A namespace for participants.

## Ubiquitous Language

| Term | Description |
|---|---|
| Partner | A participant. |
"#;

const LOCATED_REPOSITORY: &str = r#"---
id: Store
title: Store
type: repository
object: repository
---
# Store

## Operations

### find

Returns: Partner [0..1]
"#;

const RELATION_TABLE: &str = "\n## Relationships\n\n| Name | Verb | Target | Multiplicity | Source Multiplicity |\n|---|---|---|---|---|\n";

fn write_rows(bundle: &Path, file: &str, artifact: &str, rows: &str) -> String {
    let text = format!("{artifact}{RELATION_TABLE}{rows}");
    fs::write(bundle.join("spec").join(file), &text).expect("artifact with located rows");
    text
}

fn assert_at_row(lift: &Lift, path: &str, text: &str, row_name: &str, reason: &str) {
    let (offset, row) = text
        .lines()
        .enumerate()
        .find(|(_, line)| line.starts_with(&format!("| {row_name} |")))
        .expect("authored row");
    let line = offset + 1;
    assert!(
        lift.lowered.diagnostics.iter().any(|diagnostic| {
            diagnostic.blocking
                && diagnostic.message.contains(reason)
                && diagnostic.locus.as_ref().is_some_and(|locus| {
                    locus.path == path
                        && locus.start_line == line
                        && locus.start_column == 1
                        && locus.end_line == Some(line)
                        && locus.end_column == Some(row.len() + 1)
                })
        }),
        "{:#?}",
        lift.lowered.diagnostics
    );
}

fn write_located_bundle(root: &Path, partner: &str, aggregate: &str) {
    let spec = root.join("spec");
    fs::create_dir_all(&spec).expect("bundle spec");
    fs::copy(fixture("business/spec/spec.md"), spec.join("spec.md")).expect("package frontmatter");
    fs::write(spec.join("aggregate.md"), aggregate).expect("aggregate");
    fs::write(spec.join("partner.md"), partner).expect("partner");
    fs::write(
        spec.join("graph-only.md"),
        LOCATED_ENTITY.replace("Partner", "GraphOnly"),
    )
    .expect("graph-only entity");
}

fn write_nested_entity(bundle: &Path) {
    fs::copy(
        fixture("business/spec/functional/NE_001-shipment.md"),
        bundle.join("spec/nested.md"),
    )
    .expect("nested entity");
}

#[trace("TC-1920", "FR-094-AC-18", "FR-094-CON-1", "FR-143-AC-16")]
#[test]
fn tc_1920_located_rows_supply_named_relationships_and_composite_members() {
    let scratch = tempfile::tempdir().expect("scratch");
    let module = located_module(scratch.path());
    let bundle = scratch.path().join("bundle");
    write_located_bundle(&bundle, LOCATED_ENTITY, LOCATED_AGGREGATE);
    let outcome = lift_document(&LiftRequest {
        bundle_root: bundle,
        module_roots: vec![module],
        out: scratch.path().join("semantic-ir.json"),
        diagnostics: None,
    });
    let LiftOutcome::Written { document, .. } = outcome else {
        panic!("expected reader-admitted IR: {outcome:#?}");
    };
    let document: Value = serde_json::from_slice(&document).expect("IR JSON");
    let aggregate = document["types"]
        .as_array()
        .expect("types")
        .iter()
        .find(|value| value["identity"] == "ix://agent-ix/orders/OrderGroup")
        .expect("aggregate");
    let rels = relationships(aggregate);
    assert_eq!(rels.len(), 2);
    assert_eq!(
        aggregate["members"],
        json!(["ix://agent-ix/orders/Partner"])
    );
    for (name, source_lower, source_upper, target) in
        [("buyer", 0, None, (0, 1)), ("partner", 2, Some(4), (1, 2))]
    {
        let identity = format!("ix://agent-ix/orders/relationship/OrderGroup-{name}");
        let relation = rels
            .iter()
            .find(|rel| rel["identity"] == identity)
            .expect("row");
        assert_eq!(relation["composite"], true);
        assert_eq!(relation["category"], "structural");
        assert_eq!(relation["sourceEnd"]["role"], "aggregates");
        assert_eq!(
            relation["sourceEnd"]["type"],
            "ix://agent-ix/orders/OrderGroup"
        );
        assert_eq!(relation["sourceEnd"]["multiplicity"]["lower"], source_lower);
        assert_eq!(
            relation["sourceEnd"]["multiplicity"]["upper"].as_u64(),
            source_upper
        );
        assert_eq!(relation["targetEnd"]["multiplicity"]["lower"], target.0);
        assert_eq!(relation["targetEnd"]["multiplicity"]["upper"], target.1);
        assert_eq!(relation["targetEnd"]["role"], "member_of");
        assert_eq!(
            relation["targetEnd"]["type"],
            "ix://agent-ix/orders/Partner"
        );
        let (line, row) = LOCATED_AGGREGATE
            .lines()
            .enumerate()
            .find(|(_, row)| row.starts_with(&format!("| {name} |")))
            .expect("authored row");
        let span = &relation["origin"]["source"];
        assert_eq!(span["path"], "spec/aggregate.md");
        assert_eq!(span["sourceIdentity"], "ix://agent-ix/orders/spec");
        assert_eq!(span["startLine"], line + 1);
        assert_eq!(span["startColumn"], 1);
        assert_eq!(span["endLine"], line + 1);
        assert_eq!(span["endColumn"], row.len() + 1);
    }
}

#[trace("TC-1921", "FR-094-AC-19")]
#[test]
fn tc_1921_located_relationship_to_a_refused_target_uses_the_authored_row() {
    let scratch = tempfile::tempdir().expect("scratch");
    let module = located_module(scratch.path());
    let bundle = scratch.path().join("bundle");
    let partner = LOCATED_ENTITY.replace(" | identity |", " | |");
    let single = LOCATED_AGGREGATE.replace("| buyer | aggregates | Partner | 0..1 | |\n", "");
    let line = single
        .lines()
        .position(|row| row.starts_with("| partner |"))
        .expect("authored row")
        + 1;
    write_located_bundle(&bundle, &partner, &single);
    let lift = lift_at(&bundle, &[&module]);
    assert!(is_blocked(&lift.lowered.diagnostics));
    assert!(
        lift.lowered.diagnostics.iter().any(|diagnostic| {
            diagnostic.blocking
                && diagnostic.message.contains("which lowers to nothing")
                && diagnostic.locus.as_ref().is_some_and(|locus| {
                    locus.path == "spec/aggregate.md"
                        && locus.start_line == line
                        && locus.end_line == Some(line)
                })
        }),
        "{:#?}",
        lift.lowered.diagnostics
    );
    assert!(types_json(&lift)
        .iter()
        .all(|value| value["identity"] != "ix://agent-ix/orders/OrderGroup"));
}

#[trace("TC-1927", "FR-094-AC-21", "FR-143-AC-17")]
#[test]
fn tc_1927_located_identity_lists_keep_order_without_navigation() {
    let scratch = tempfile::tempdir().expect("scratch");
    let module = located_module(scratch.path());
    let bundle = scratch.path().join("bundle");
    let aggregate = LOCATED_AGGREGATE.replace(
        "| buyer | aggregates | Partner |",
        "| buyer | aggregates | NE_001 |",
    );
    write_located_bundle(&bundle, LOCATED_ENTITY, &aggregate);
    write_nested_entity(&bundle);
    write_rows(&bundle, "domain.md", LOCATED_NAMESPACE,
        "| partner | contains | Partner | 0..* | |\n| aggregate | contains | OrderGroup | 0..* | 0..* |\n| nested | contains | NE_001 | 0..* | |\n| repeat | contains | Partner | 0..* | |\n");
    write_rows(
        &bundle,
        "repository.md",
        LOCATED_REPOSITORY,
        "| store | persists | Partner | 0..* | |\n",
    );
    let output = lift_document(&LiftRequest {
        bundle_root: bundle.clone(),
        module_roots: vec![module.clone()],
        out: scratch.path().join("semantic-ir.json"),
        diagnostics: None,
    });
    let LiftOutcome::Written { document, .. } = output else {
        panic!("expected reader-admitted IR: {output:#?}");
    };
    let document: Value = serde_json::from_slice(&document).expect("IR JSON");
    let types = document["types"].as_array().expect("types");
    let namespace = type_named(types, "Root");
    assert_eq!(
        namespace["members"],
        json!([
            "ix://agent-ix/orders/Partner",
            "ix://agent-ix/orders/OrderGroup",
            "ix://agent-ix/orders/NE_001"
        ])
    );
    assert_eq!(namespace["vocabulary"][0]["term"], "Partner");
    assert!(namespace["relationships"].is_null() || relationships(namespace).is_empty());
    let repository = type_named(types, "Store");
    assert_eq!(
        repository["persists"],
        json!(["ix://agent-ix/orders/Partner"])
    );
    assert!(repository["relationships"].is_null() || relationships(repository).is_empty());
    assert_eq!(relationships(type_named(types, "OrderGroup")).len(), 2);
    assert_eq!(
        type_named(types, "Shipment")["owner"],
        "ix://agent-ix/orders/OrderGroup"
    );

    let declared = module.join("manifest.yaml");
    let manifest = fs::read_to_string(&declared).expect("manifest");
    let wrong_meaning_manifest = manifest
        .replace(
            "roles: [composite-owner]\n  construct:",
            "roles: [composite-owner, persistable]\n  construct:",
        )
        .replace(
            "contains: [entity, nested_entity,",
            "contains: [domain, entity, nested_entity,",
        )
        .replace(
            "persists: [aggregate_root, entity, nested_entity]",
            "persists: [domain, aggregate_root, entity, nested_entity]",
        );
    fs::write(&declared, wrong_meaning_manifest).expect("manifest admitting namespace links");
    let namespace = write_rows(
        &bundle,
        "domain.md",
        LOCATED_NAMESPACE,
        "| other | contains | Other | 0..* | |\n",
    );
    write_rows(
        &bundle,
        "other.md",
        &LOCATED_NAMESPACE.replace("Root", "Other"),
        "| independent | contains | GraphOnly | 0..* | |\n",
    );
    let repository = write_rows(
        &bundle,
        "repository.md",
        LOCATED_REPOSITORY,
        "| store | persists | Other | 0..* | |\n",
    );
    let lift = lift_at(&bundle, &[&module]);
    for (path, text, row) in [
        ("spec/domain.md", &namespace, "other"),
        ("spec/repository.md", &repository, "store"),
    ] {
        assert_at_row(
            &lift,
            path,
            text,
            row,
            "has no admitted identity projection for its owner and target meanings",
        );
    }
    assert_eq!(
        type_named(&types_json(&lift), "Other")["members"],
        json!(["ix://agent-ix/orders/GraphOnly"])
    );
    write_rows(
        &bundle,
        "domain.md",
        LOCATED_NAMESPACE,
        "| partner | contains | Partner | 0..* | |\n",
    );

    let wrong_role_manifest = manifest
        .replace("persists: [persistable]", "persists: [composite-owner]")
        .replace(
            "roles: [domain-object, persistable, aggregate-member, composite-owner]",
            "roles: [domain-object, persistable, aggregate-member]",
        );
    fs::write(declared, wrong_role_manifest).expect("manifest with ineligible target role");
    let store = write_rows(
        &bundle,
        "repository.md",
        LOCATED_REPOSITORY,
        "| store | persists | Partner | 0..* | |\n",
    );
    assert_at_row(
        &lift_at(&bundle, &[&module]),
        "spec/repository.md",
        &store,
        "store",
        "without a role admitted",
    );
}

#[trace("TC-1928", "FR-094-AC-19", "FR-143-AC-17")]
#[test]
fn tc_1928_late_refusal_reaches_both_projection_rows() {
    let scratch = tempfile::tempdir().expect("scratch");
    let module = located_module(scratch.path());
    let bundle = scratch.path().join("bundle");
    write_located_bundle(&bundle, LOCATED_ENTITY, LOCATED_AGGREGATE);
    write_nested_entity(&bundle);
    let namespace = write_rows(
        &bundle,
        "domain.md",
        LOCATED_NAMESPACE,
        "| shipment | contains | NE_001 | 0..* | |\n",
    );
    let repository = write_rows(
        &bundle,
        "repository.md",
        LOCATED_REPOSITORY,
        "| store | persists | NE_001 | 0..* | |\n",
    );
    let lift = lift_at(&bundle, &[&module]);
    assert!(matches!(
        lift.resolutions.outcomes.get("NE_001"),
        Some(agent_ix_extraction_frontend::Outcome::Definition)
    ));
    for (path, text, row) in [
        ("spec/domain.md", &namespace, "shipment"),
        ("spec/repository.md", &repository, "store"),
    ] {
        assert_at_row(&lift, path, text, row, "which lowers to nothing");
    }
    assert!(lift.lowered.diagnostics.iter().any(|diagnostic| {
        diagnostic.blocking
            && diagnostic.message.contains("NE_001")
            && diagnostic.message.contains("0 types contain it")
    }));
}

#[trace("TC-1929", "FR-094-AC-21")]
#[test]
fn tc_1929_identity_projection_refuses_every_non_neutral_end_at_the_row() {
    let scratch = tempfile::tempdir().expect("scratch");
    let module = located_module(scratch.path());
    let bundle = scratch.path().join("bundle");
    write_located_bundle(&bundle, LOCATED_ENTITY, LOCATED_AGGREGATE);
    for bound in ["1..*", "0..2", "0..* ordered", "0..* unique"] {
        for (target, source) in [(bound, "0..*"), ("0..*", bound)] {
            let namespace = write_rows(
                &bundle,
                "domain.md",
                LOCATED_NAMESPACE,
                &format!("| partner | contains | Partner | {target} | {source} |\n"),
            );
            let repository = write_rows(
                &bundle,
                "repository.md",
                LOCATED_REPOSITORY,
                &format!("| store | persists | Partner | {target} | {source} |\n"),
            );
            let lift = lift_at(&bundle, &[&module]);
            for (path, text, row) in [
                ("spec/domain.md", &namespace, "partner"),
                ("spec/repository.md", &repository, "store"),
            ] {
                assert_at_row(
                    &lift,
                    path,
                    text,
                    row,
                    "requires 0..* and neither collection flag",
                );
            }
        }
    }
}

#[trace("TC-1930", "FR-094-AC-22")]
#[test]
fn tc_1930_typed_event_row_is_retained_by_quire_and_other_verb_is_refused() {
    let scratch = tempfile::tempdir().expect("scratch");
    let module = located_module(scratch.path());
    let bundle = scratch.path().join("bundle");
    let placed = format!("{LOCATED_AGGREGATE}| placed | emits | EV_001 | 0..1 | |\n");
    write_located_bundle(&bundle, LOCATED_ENTITY, &placed);
    fs::copy(
        fixture("business/spec/functional/EV_001-order-placed.md"),
        bundle.join("spec/event.md"),
    )
    .expect("event");
    let lift = lift_at(&bundle, &[&module]);
    assert!(
        !is_blocked(&lift.lowered.diagnostics),
        "{:#?}",
        lift.lowered.diagnostics
    );
    let extracted = &lift.extractions.artifacts["OrderGroup"].extraction;
    let located = extracted
        .relations
        .as_ref()
        .expect("rows")
        .iter()
        .find(|relation| relation.verb == "emits")
        .expect("typed event row");
    assert_eq!(located.target, "ix://agent-ix/orders/EV_001");
    assert_eq!(located.multiplicity.lower, 0);
    assert_eq!(located.multiplicity.upper, Some(1));
    assert_eq!(located.located.as_ref().expect("location").name, "placed");
    assert_eq!(
        extracted.record.as_ref().expect("typed record")["emits"],
        json!(["ix://agent-ix/orders/EV_001"])
    );
    let types = types_json(&lift);
    assert_eq!(relationships(type_named(&types, "OrderGroup")).len(), 2);

    let both = format!("{placed}| other | references | EV_001 | 0..1 | |\n");
    fs::write(bundle.join("spec/aggregate.md"), &both).expect("unprojected row");
    assert_at_row(
        &lift_at(&bundle, &[&module]),
        "spec/aggregate.md",
        &both,
        "other",
        "requires object type or process meanings",
    );
}

const FR_006: &str = "spec/functional/FR-006-snapshot-entity.md";

#[trace("TC-1231", "FR-094-AC-1")]
#[test]
fn tc_1231_fr_006_references_fr_005_lowers_to_one_traceability_relationship_at_the_frontmatter() {
    let lift = lift("snapshot-table");
    assert!(
        !is_blocked(&lift.lowered.diagnostics),
        "{:?}",
        lift.lowered.diagnostics
    );
    let types = types_json(&lift);
    let record = type_named(&types, "Snapshot");
    let rels = relationships(record);
    assert_eq!(rels.len(), 1, "{rels:?}");
    let rel = &rels[0];
    assert_eq!(rel["sourceEnd"]["role"], "references");
    assert_eq!(rel["category"], "traceability");
    assert_eq!(rel["composite"], false);
    assert_eq!(rel["direction"], "source-to-target");
    assert_eq!(
        rel["sourceEnd"]["type"],
        "ix://agent-ix/docs-service/FR-006"
    );
    assert_eq!(
        rel["sourceEnd"]["multiplicity"],
        serde_json::json!({ "lower": 0, "ordered": false, "unique": false })
    );
    // `references` declares no `inverse` in the registry, so the target end
    // carries no role at all (gap 3 of FCD #199/#200).
    assert_eq!(rel["targetEnd"].get("role"), None, "{rel}");
    assert_eq!(
        rel["targetEnd"]["type"],
        "ix://agent-ix/docs-service/FR-005"
    );
    assert_eq!(
        rel["targetEnd"]["multiplicity"],
        serde_json::json!({ "lower": 1, "upper": 1, "ordered": false, "unique": false })
    );
    assert_eq!(
        rel["origin"],
        serde_json::json!({ "source": serde_json::to_value(head(&lift, FR_006)).expect("locus") })
    );
    assert_eq!(
        rel["identity"],
        "ix://agent-ix/docs-service/relationship/FR-006-references-FR-005"
    );
    // The pair reached the frontend as the engine's `harvest_edges` returns
    // it: the target reduced to its last segment.
    let document = lift
        .bundle
        .documents()
        .iter()
        .find(|d| d.path() == FR_006)
        .expect("FR-006");
    assert_eq!(
        frontmatter_edges(document),
        [("FR-005".to_string(), "references".to_string())]
    );
    // The business module declares `references` under its own `edge_types`,
    // so the same lift under it alone lowers the same relationship.
    let alone = lift_at(&fixture("snapshot-table"), &[&business_module()]);
    assert!(
        !is_blocked(&alone.lowered.diagnostics),
        "{:?}",
        alone.lowered.diagnostics
    );
    assert_eq!(
        relationships(type_named(&types_json(&alone), "Snapshot")),
        rels
    );
}

#[trace("TC-1232", "FR-094-AC-2")]
#[test]
fn tc_1232_contains_and_aggregates_are_composite_structural_and_composes_is_not() {
    let lift = lift("business");
    assert!(
        !is_blocked(&lift.lowered.diagnostics),
        "{:?}",
        lift.lowered.diagnostics
    );
    let types = types_json(&lift);
    let domain = relationships(type_named(&types, "Ordering"));
    let contains = with_verb(&domain, "contains");
    assert_eq!(contains.len(), 3, "{domain:?}");
    for rel in &contains {
        assert_eq!(rel["category"], "structural", "{rel}");
        assert_eq!(rel["composite"], true, "{rel}");
    }
    let aggregate = relationships(type_named(&types, "OrderAggregate"));
    let aggregates = with_verb(&aggregate, "aggregates");
    assert_eq!(aggregates.len(), 1, "{aggregate:?}");
    assert_eq!(aggregates[0]["category"], "structural");
    assert_eq!(aggregates[0]["composite"], true);
    assert_eq!(
        aggregates[0]["targetEnd"]["type"],
        "ix://agent-ix/orders/FR-001"
    );
    let value_object = relationships(type_named(&types, "OrderLine"));
    let composes = with_verb(&value_object, "composes");
    assert_eq!(composes.len(), 1, "{value_object:?}");
    assert_eq!(composes[0]["category"], "structural");
    assert_eq!(composes[0]["composite"], false);
    // The registry says so: `composes` has `inverse: composed_by`.
    let registry = lift.bundle.registry();
    assert_eq!(
        registry.edge_types()["composes"].inverse.as_deref(),
        Some("composed_by")
    );
    assert_eq!(
        registry.edge_types()["contains"].inverse.as_deref(),
        Some(PART_OF)
    );
    assert_eq!(
        registry.edge_types()["aggregates"].inverse.as_deref(),
        Some(PART_OF)
    );
}

#[trace("TC-1233", "FR-094-AC-3")]
#[test]
fn tc_1233_references_is_traceability_and_owns_is_dependency_neither_composite() {
    let lift = lift("business");
    let types = types_json(&lift);
    let order = relationships(type_named(&types, "Order"));
    let references = with_verb(&order, "references");
    assert_eq!(references.len(), 1, "{order:?}");
    assert_eq!(references[0]["category"], "traceability");
    assert_eq!(references[0]["composite"], false);
    assert_eq!(
        references[0]["targetEnd"]["type"],
        "ix://agent-ix/orders/EN_001"
    );
    let owns = with_verb(&order, "owns");
    assert_eq!(owns.len(), 1, "{order:?}");
    assert_eq!(owns[0]["category"], "dependency");
    assert_eq!(owns[0]["composite"], false);
    assert_eq!(owns[0]["targetEnd"]["type"], "ix://agent-ix/orders/SM_001");
    assert_eq!(
        owns[0]["identity"],
        "ix://agent-ix/orders/relationship/FR-001-owns-SM_001"
    );
}

#[trace("TC-1234", "FR-094-AC-4")]
#[test]
fn tc_1234_frobnicates_allowed_but_undeclared_raises_unknown_edge_verb_at_the_frontmatter() {
    let lift = lift_at(
        &fixture("negatives/UNKNOWN_EDGE_VERB"),
        &[&fixture("modules/frobnicates")],
    );
    let registry = lift.bundle.registry();
    assert!(registry.edge_types().is_empty(), "no edge_types loaded");
    let entity = lift.bundle.object_type("entity").expect("entity");
    assert!(entity.archetype.allowed_links().contains_key("frobnicates"));
    let unknown = with_code(&lift.lowered.diagnostics, Code::UnknownEdgeVerb);
    assert_eq!(unknown.len(), 1, "{:?}", lift.lowered.diagnostics);
    let diagnostic = unknown[0];
    assert_eq!(diagnostic.locus, Some(head(&lift, FR_006)));
    assert!(diagnostic.blocking);
    assert_eq!(diagnostic.severity, Severity::Error);
    assert!(diagnostic.message.contains("frobnicates"), "{diagnostic}");
    assert!(is_blocked(&lift.lowered.diagnostics));
    // The blocked record reaches no document.
    let types = types_json(&lift);
    assert!(
        types.iter().all(|t| t["displayName"] != "Snapshot"),
        "{types:?}"
    );
}

#[trace("TC-1235", "FR-094-AC-5")]
#[test]
fn tc_1235_nonesuch_and_a_legacy_form_target_raise_unresolved_relationship_target_naming_each() {
    let lift = lift("negatives/UNRESOLVED_RELATIONSHIP_TARGET");
    let unresolved = with_code(
        &lift.lowered.diagnostics,
        Code::UnresolvedRelationshipTarget,
    );
    assert_eq!(unresolved.len(), 2, "{:?}", lift.lowered.diagnostics);
    for diagnostic in &unresolved {
        assert_eq!(diagnostic.locus, Some(head(&lift, FR_006)));
        assert!(diagnostic.blocking);
        assert_eq!(diagnostic.severity, Severity::Error);
    }
    assert!(
        unresolved.iter().any(|d| d.message.contains("`Nonesuch`")),
        "{unresolved:?}"
    );
    assert!(
        unresolved.iter().any(|d| d.message.contains("`FR-005`")),
        "{unresolved:?}"
    );
    // FR-005 is legacy-form: not lowered, and only a warning about it.
    let not_lowered = with_code(&lift.lowered.diagnostics, Code::ArtifactNotLowered);
    assert_eq!(not_lowered.len(), 1);
    assert!(!not_lowered[0].blocking);
    assert!(is_blocked(&lift.lowered.diagnostics));
    assert!(types_json(&lift)
        .iter()
        .all(|t| t["displayName"] != "Snapshot"));
}

#[trace("TC-1236", "FR-094-AC-6")]
#[trace("TC-1236", "FR-094-CON-1")]
#[test]
fn tc_1236_artifact_axis_verbs_lower_to_nothing_silently_and_one_references_edge_to_one() {
    let lift = lift("edges/artifact-axis");
    assert!(
        lift.lowered.diagnostics.is_empty() && lift.extractions.diagnostics.is_empty(),
        "{:?} {:?}",
        lift.lowered.diagnostics,
        lift.extractions.diagnostics
    );
    let types = types_json(&lift);
    let record = type_named(&types, "Snapshot");
    assert_eq!(relationships(record), Vec::<Value>::new());
    let document = lift
        .bundle
        .documents()
        .iter()
        .find(|d| d.path() == FR_006)
        .expect("FR-006");
    assert_eq!(
        frontmatter_edges(document),
        [
            ("FR-005".to_string(), "depends_on".to_string()),
            ("StR-001".to_string(), "implements".to_string()),
            ("US-002".to_string(), "traces_to".to_string()),
        ]
    );

    // The same document with one `references` edge added.
    let scratch = tempfile::tempdir().expect("tempdir");
    copy_tree(&fixture("edges/artifact-axis"), scratch.path());
    let path = scratch.path().join(FR_006);
    let text = fs::read_to_string(&path).expect("FR-006");
    let added = text.replacen(
        "    type: depends_on\n",
        "    type: depends_on\n  - target: FR-005\n    type: references\n",
        1,
    );
    assert_ne!(added, text);
    fs::write(&path, added).expect("write");
    let lift = lift_at(scratch.path(), &[&business_module(), &edge_vocabulary()]);
    assert!(
        lift.lowered.diagnostics.is_empty(),
        "{:?}",
        lift.lowered.diagnostics
    );
    let types = types_json(&lift);
    let rels = relationships(type_named(&types, "Snapshot"));
    assert_eq!(rels.len(), 1, "{rels:?}");
    assert_eq!(rels[0]["sourceEnd"]["role"], "references");
    assert_eq!(
        rels[0]["targetEnd"]["type"],
        "ix://agent-ix/docs-service/FR-005"
    );
}

#[trace("TC-1237", "FR-094-AC-7")]
#[test]
fn tc_1237_same_verb_and_target_dedupe_and_two_verbs_on_one_target_mint_two_identities() {
    let lift = lift("edges/dedupe");
    assert!(
        !is_blocked(&lift.lowered.diagnostics),
        "{:?}",
        lift.lowered.diagnostics
    );
    let types = types_json(&lift);
    let rels = relationships(type_named(&types, "Snapshot"));
    assert_eq!(rels.len(), 3, "{rels:?}");
    let to_colour: Vec<&Value> = rels
        .iter()
        .filter(|r| r["targetEnd"]["type"] == "ix://agent-ix/docs-service/EN_001")
        .collect();
    assert_eq!(to_colour.len(), 1, "two entries, one relationship");
    assert_eq!(to_colour[0]["sourceEnd"]["role"], "references");
    let to_overlay: Vec<&Value> = rels
        .iter()
        .filter(|r| r["targetEnd"]["type"] == "ix://agent-ix/docs-service/FR-005")
        .collect();
    assert_eq!(to_overlay.len(), 2, "two verbs, two relationships");
    let mut verbs: Vec<&str> = to_overlay
        .iter()
        .map(|r| r["sourceEnd"]["role"].as_str().expect("role"))
        .collect();
    verbs.sort_unstable();
    assert_eq!(verbs, ["contains", "references"]);
    assert_ne!(to_overlay[0]["identity"], to_overlay[1]["identity"]);
    let identities: std::collections::BTreeSet<&str> = rels
        .iter()
        .map(|r| r["identity"].as_str().expect("identity"))
        .collect();
    assert_eq!(identities.len(), 3);
}

#[trace("TC-1238", "FR-094-AC-8")]
#[test]
fn tc_1238_parent_is_a_field_not_a_relationship() {
    let lift = lift("snapshot-table");
    let types = types_json(&lift);
    let record = type_named(&types, "Snapshot");
    let parent = record["fields"]
        .as_array()
        .expect("fields")
        .iter()
        .find(|f| f["name"] == "parent")
        .expect("parent is a field");
    assert_eq!(parent["typeRef"], "ix://agent-ix/docs-service/FR-006");
    assert_eq!(
        parent["multiplicity"],
        serde_json::json!({ "lower": 0, "upper": 1, "ordered": false, "unique": false })
    );
    let ours = relationships(record);
    assert!(
        ours.iter().all(
            |r| r["targetEnd"]["type"] != "ix://agent-ix/docs-service/FR-006"
                && !r["identity"].as_str().expect("identity").contains("parent")
        ),
        "no relationship from the parent row: {ours:?}"
    );

    // What remains is one edge to SnapshotGroup, named by its artifact id
    // (FR-143), not the `belongs_to` verb the removed `## Relationships`
    // bullet grammar once produced.
    assert_eq!(ours.len(), 1);
    assert_eq!(
        ours[0]["targetEnd"]["type"],
        "ix://agent-ix/docs-service/FR-005"
    );
    assert_eq!(
        ours[0]["targetEnd"]["multiplicity"],
        serde_json::json!({ "lower": 1, "upper": 1, "ordered": false, "unique": false })
    );
    assert_eq!(ours[0]["composite"], false);
}

#[trace("TC-1244", "FR-094-AC-14")]
#[trace("TC-1244", "FR-094-CON-2")]
#[test]
fn tc_1244_renaming_the_target_moves_only_target_and_identity_and_a_registry_inverse_flip_flips_composite(
) {
    let base = lift("business");
    assert!(
        !is_blocked(&base.lowered.diagnostics),
        "{:?}",
        base.lowered.diagnostics
    );
    let base_types = types_json(&base);
    let base_order = relationships(type_named(&base_types, "Order"));
    let base_owns = with_verb(&base_order, "owns")[0].clone();
    assert_eq!(
        base_owns["targetEnd"]["type"],
        "ix://agent-ix/orders/SM_001"
    );

    // Part one: rename the `owns` target (SM_001, referenced by no Type
    // cell) and lift again. The target's identity is its artifact id, so
    // the declared name moves no relationship node (FR-143).
    let sm_001 = "spec/functional/SM_001-order-lifecycle.md";
    let original = fs::read_to_string(fixture("business").join(sm_001)).expect("SM_001");
    let mut runner = TestRunner::new(Config::with_cases(12));
    runner
        .run(&"Lifecycle[A-Za-z0-9]{1,8}", |name| {
            let scratch = tempfile::tempdir().expect("tempdir");
            copy_tree(&fixture("business"), scratch.path());
            fs::write(
                scratch.path().join(sm_001),
                original.replacen("name: OrderLifecycle\n", &format!("name: {name}\n"), 1),
            )
            .expect("write");
            let renamed = lift_at(scratch.path(), &[&business_module(), &edge_vocabulary()]);
            prop_assert!(
                !is_blocked(&renamed.lowered.diagnostics),
                "{:?}",
                renamed.lowered.diagnostics
            );
            let types = types_json(&renamed);
            let order = relationships(type_named(&types, "Order"));
            prop_assert_eq!(order.len(), base_order.len());
            let owns = with_verb(&order, "owns");
            prop_assert_eq!(owns.len(), 1);
            let owns = owns[0];
            prop_assert_eq!(owns, &base_owns);
            let renamed_target = types
                .iter()
                .find(|t| t["identity"] == "ix://agent-ix/orders/SM_001")
                .expect("SM_001 keeps its identity");
            prop_assert_eq!(&renamed_target["displayName"], &Value::String(name));
            // Every other relationship of the record is byte-identical.
            for (b, g) in base_order
                .iter()
                .filter(|r| r["sourceEnd"]["role"] != "owns")
                .zip(order.iter().filter(|r| r["sourceEnd"]["role"] != "owns"))
            {
                prop_assert_eq!(b, g);
            }
            Ok(())
        })
        .expect("12 renamings move no relationship node");

    // Part two: flip the registry `inverse` and lift again, with no code
    // change: `contains` and `aggregates` lose `part_of`, `composes` gains
    // it. Both modules declare the three verbs byte-identically, so both
    // are flipped.
    let manifest = fs::read_to_string(edge_vocabulary().join("manifest.yaml")).expect("manifest");
    assert_eq!(manifest.matches("inverse: part_of").count(), 2);
    let business_manifest =
        fs::read_to_string(business_module().join("manifest.yaml")).expect("manifest");
    assert_eq!(business_manifest.matches("inverse: part_of").count(), 2);
    let flip = |text: &str, label: &str| {
        text.replace("inverse: part_of", &format!("inverse: {label}"))
            .replacen("inverse: composed_by", &format!("inverse: {PART_OF}"), 1)
    };
    let mut runner = TestRunner::new(Config::with_cases(8));
    runner
        .run(&"x_[a-z]{2,8}", |label| {
            let scratch = tempfile::tempdir().expect("tempdir");
            let module = scratch.path().join("fixture-edges");
            copy_tree(&edge_vocabulary(), &module);
            fs::write(module.join("manifest.yaml"), flip(&manifest, &label)).expect("write");
            let business = scratch.path().join("fixture-domain");
            copy_tree(&business_module(), &business);
            fs::write(
                business.join("manifest.yaml"),
                flip(&business_manifest, &label),
            )
            .expect("write");
            let lift = lift_at(&fixture("business"), &[&business, &module]);
            // A non-composite `contains` leaves the nested entity Shipment
            // with no owner, which its construct refuses (FR-143). Every other
            // blocking diagnostic is a refusal the fixed point derives from
            // it: an artifact whose relationship names a refused one.
            let blocking: Vec<_> = lift
                .lowered
                .diagnostics
                .iter()
                .filter(|d| d.blocking)
                .collect();
            prop_assert!(!blocking.is_empty());
            let mut refused: Vec<String> = Vec::new();
            for diagnostic in &blocking {
                let derived = diagnostic.message.contains("relationship targets");
                prop_assert!(
                    derived
                        || (diagnostic.message.contains("NE_001")
                            && diagnostic.message.contains("owner")),
                    "{}",
                    diagnostic.message
                );
                let id = diagnostic
                    .message
                    .strip_prefix("artifact ")
                    .and_then(|rest| rest.split(' ').next())
                    .expect("a refusal names its artifact");
                // The identity segment is the id verbatim (FR-095).
                refused.push(format!("ix://agent-ix/orders/{id}"));
            }
            prop_assert!(refused.iter().any(|r| r.ends_with("/NE_001")));
            prop_assert!(
                refused.iter().any(|r| r.ends_with("/FR-001")),
                "{:?}",
                refused
            );
            let types = types_json(&lift);
            let base_kept: Vec<&Value> = base_types
                .iter()
                .filter(|t| {
                    let identity = t["identity"].as_str().unwrap_or_default();
                    !refused.iter().any(|r| identity.starts_with(r.as_str()))
                })
                .collect();
            prop_assert!(
                base_kept
                    .iter()
                    .any(|t| t["relationships"].as_array().is_some_and(|r| !r.is_empty())),
                "no surviving type carries a relationship to flip"
            );
            prop_assert_eq!(base_kept.len(), types.len());
            for (base_type, flipped_type) in base_kept.into_iter().zip(&types) {
                prop_assert_eq!(&base_type["displayName"], &flipped_type["displayName"]);
                let Some(base_rels) = base_type["relationships"].as_array() else {
                    prop_assert_eq!(base_type, flipped_type);
                    continue;
                };
                let rels = flipped_type["relationships"].as_array().expect("rels");
                prop_assert_eq!(base_rels.len(), rels.len());
                for (b, g) in base_rels.iter().zip(rels) {
                    // `composite` is derived from the registry `inverse`,
                    // and the target end's `role` *is* that `inverse` label
                    // (gap 3 of FCD #199/#200), so both move under the
                    // flip; everything else — including the target end's
                    // `type` and `multiplicity` — stays byte-identical.
                    let strip_flipped = |value: &Value| {
                        let mut v = without(value, &["composite"]);
                        if let Some(target_end) =
                            v.get_mut("targetEnd").and_then(Value::as_object_mut)
                        {
                            target_end.remove("role");
                        }
                        v
                    };
                    prop_assert_eq!(strip_flipped(b), strip_flipped(g));
                    let expected = match b["sourceEnd"]["role"].as_str().expect("role") {
                        "contains" | "aggregates" => false,
                        "composes" => true,
                        _ => b["composite"].as_bool().expect("composite"),
                    };
                    prop_assert_eq!(g["composite"].as_bool(), Some(expected), "{}", b);
                }
                // An aggregate root's members are its composite targets.
                if flipped_type["kind"] == "aggregate_root" {
                    let composite: Vec<&Value> = rels
                        .iter()
                        .filter(|r| r["composite"] == true)
                        .map(|r| &r["targetEnd"]["type"])
                        .collect();
                    let members: Vec<&Value> = flipped_type["members"]
                        .as_array()
                        .expect("members")
                        .iter()
                        .collect();
                    prop_assert_eq!(members, composite);
                }
                prop_assert_eq!(
                    without(base_type, &["relationships", "members"]),
                    without(flipped_type, &["relationships", "members"])
                );
            }
            Ok(())
        })
        .expect("8 inverse flips move only composite");
}
