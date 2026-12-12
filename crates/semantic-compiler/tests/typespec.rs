use agent_ix_semantic_compiler::frontend::typespec::{
    check, CheckedValue, CheckerError, CheckerLimits, CheckerRequest, Packet, Severity,
};
use ix_trace_rs::trace;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn assurance() -> CheckerRequest {
    CheckerRequest {
        root: Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test/fixtures/compiler/packages/assurance"),
        imports: Vec::new(),
        entrypoint: PathBuf::from("types/main.tsp"),
        limits: CheckerLimits::default(),
    }
}

#[trace("FR-046-AC-20")]
#[test]
fn official_checker_preserves_assurance_declarations_and_raw_decorators() {
    let packet = check(&assurance()).expect("official TypeSpec packet");
    assert!(packet.diagnostics.is_empty(), "{:?}", packet.diagnostics);
    let artifact = packet
        .roots
        .iter()
        .map(|id| &packet.nodes[*id])
        .find(|node| node.name.as_deref() == Some("Artifact"))
        .expect("Artifact model");
    assert_eq!(artifact.kind, "Model");
    let location = artifact.span.as_ref().expect("name span");
    assert_eq!(
        (
            location.root,
            location.path.as_str(),
            location.start_line,
            location.start_column
        ),
        (0, "types/main.tsp", 57, 7)
    );

    let roles: Vec<_> = artifact
        .decorators
        .iter()
        .filter(|decorator| decorator.name.as_deref() == Some("@role"))
        .map(|decorator| match &decorator.arguments[0].value {
            CheckedValue::StringValue { value } => value.as_str(),
            _ => panic!("role argument"),
        })
        .collect();
    assert_eq!(roles, ["agent-ix:report", "agent-ix:entity"]);
    assert!(artifact.decorators.iter().any(|decorator| {
        decorator.name.as_deref() == Some("@clause")
            && decorator.span.as_ref().is_some_and(|span| span.start_line == 55)
            && matches!(&decorator.arguments[1].value, CheckedValue::StringValue { value } if value == "not_archived")
    }));

    let revision = artifact
        .members
        .iter()
        .map(|id| &packet.nodes[*id])
        .find(|node| node.name.as_deref() == Some("revision"))
        .expect("revision field");
    let scalar = &packet.nodes[revision.type_ref.expect("checked reference")];
    assert_eq!(scalar.name.as_deref(), Some("int32"));
    assert!(scalar.standard);
    let count = packet
        .roots
        .iter()
        .map(|id| &packet.nodes[*id])
        .find(|node| node.name.as_deref() == Some("Seconds"))
        .expect("Seconds scalar");
    assert!(count.decorators.iter().any(|decorator| matches!(
        (&decorator.name, &decorator.arguments[0].value),
        (Some(name), CheckedValue::NumericValue { text }) if name == "@maxValue" && text == "86400"
    )));
}

#[trace("FR-046-AC-20", "FR-053-AC-10")]
#[test]
fn official_checker_keeps_empty_slug_candidate_and_its_locus() {
    let directory = tempfile::tempdir().expect("temporary package");
    fs::write(
        directory.path().join("main.tsp"),
        "namespace AgentIx.Semantic;\nmodel _ {}\n",
    )
    .expect("source");
    let packet = check(&CheckerRequest {
        root: directory.path().to_owned(),
        imports: Vec::new(),
        entrypoint: "main.tsp".into(),
        limits: CheckerLimits::default(),
    })
    .expect("checker");
    assert!(packet.diagnostics.is_empty(), "{:?}", packet.diagnostics);
    let model = packet
        .roots
        .iter()
        .map(|id| &packet.nodes[*id])
        .find(|node| node.kind == "Model")
        .expect("checked model");
    assert_eq!(model.name.as_deref(), Some("_"));
    let locus = model.span.as_ref().expect("raw name source span");
    assert_eq!(
        (
            locus.path.as_str(),
            locus.start_line,
            locus.start_column,
            locus.end_column
        ),
        ("main.tsp", 2, 7, 8)
    );
}

fn refused(result: Result<Packet, CheckerError>, code: &str) {
    match result {
        Ok(packet) => {
            assert!(
                packet.nodes.is_empty(),
                "a rejected request supplied checked declarations"
            );
            assert!(
                packet
                    .diagnostics
                    .iter()
                    .any(|finding| finding.severity == Severity::Error
                        && finding.refusal.as_deref() == Some(code)),
                "{:?}",
                packet.diagnostics
            );
        }
        Err(CheckerError::Refused(reason)) => assert_eq!(reason, code),
        Err(error) => panic!("{error}"),
    }
}

#[cfg(unix)]
#[trace("FR-046-AC-17", "FR-046-AC-20")]
#[test]
fn official_checker_refuses_symlink_escape_and_authored_module_execution() {
    let outside = tempfile::tempdir().expect("external path");
    let inside = tempfile::tempdir().expect("package");
    let entry = inside.path().join("main.tsp");
    let external_source = outside.path().join("outside.tsp");
    fs::write(&external_source, "model Outside {}").expect("external source");
    std::os::unix::fs::symlink(&external_source, inside.path().join("linked.tsp"))
        .expect("symlink");
    let request = CheckerRequest {
        root: inside.path().to_owned(),
        imports: Vec::new(),
        entrypoint: "main.tsp".into(),
        limits: CheckerLimits::default(),
    };
    fs::write(&entry, r#"import "./linked.tsp";"#).expect("entry");
    refused(check(&request), "PATH_ESCAPE");

    fs::write(
        inside.path().join("author.mjs"),
        "throw new Error('AUTHORED_MODULE_EXECUTED');",
    )
    .expect("author module");
    fs::write(&entry, r#"import "./author.mjs";"#).expect("entry");
    refused(check(&request), "UNTRUSTED_MODULE");
}

#[trace("FR-046-AC-20")]
#[test]
fn official_checker_refuses_requests_beyond_input_or_output_budget() {
    let mut request = assurance();
    request.limits.max_input_bytes = 2;
    refused(check(&request), "LIMIT_MAX_INPUT_BYTES");
    request.limits = CheckerLimits {
        max_output_bytes: 64,
        ..CheckerLimits::default()
    };
    refused(check(&request), "LIMIT_MAX_OUTPUT_BYTES");
    request.limits.max_input_bytes = usize::MAX;
    assert!(matches!(check(&request), Err(CheckerError::Request(_))));
}

#[trace("FR-046-AC-20")]
#[test]
fn official_checker_refuses_an_authored_url_import() {
    let directory = tempfile::tempdir().expect("temporary package");
    fs::write(
        directory.path().join("main.tsp"),
        r#"import "https://example.invalid/checked.tsp";"#,
    )
    .expect("source");
    let packet = check(&CheckerRequest {
        root: directory.path().to_owned(),
        imports: Vec::new(),
        entrypoint: "main.tsp".into(),
        limits: CheckerLimits::default(),
    })
    .expect("the checker refuses an unsupported import");
    assert!(packet.nodes.is_empty());
    let [finding] = packet.diagnostics.as_slice() else {
        panic!("{:?}", packet.diagnostics);
    };
    assert_eq!(finding.code, "import-not-found");
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.span.as_ref().map(|span| span.start_line), Some(1));
}

fn checked_source(text: &str) -> Packet {
    let directory = tempfile::tempdir().expect("temporary package");
    fs::write(directory.path().join("main.tsp"), text).expect("source");
    let packet = check(&CheckerRequest {
        root: directory.path().to_owned(),
        imports: Vec::new(),
        entrypoint: "main.tsp".into(),
        limits: CheckerLimits::default(),
    })
    .expect("checker");
    assert!(packet.diagnostics.is_empty(), "{:?}", packet.diagnostics);
    packet
}

#[trace("FR-053-AC-10", "FR-053-AC-17")]
#[test]
fn native_identity_plan_refuses_empty_names_and_authored_slug_collisions() {
    use agent_ix_extraction_frontend::PackageIdentity;
    use agent_ix_semantic_compiler::frontend::typespec::identity::plan_identities;

    let package = PackageIdentity::new("agent-ix", "identity-probe");
    let packet = checked_source("namespace AgentIx.Semantic;\nmodel _ {}\n");
    let errors = plan_identities(&packet, &package).expect_err("empty slug");
    let [error] = errors.as_slice() else {
        panic!("{errors:?}");
    };
    assert_eq!(error.code, "agent-ix.compiler.UNSLUGGABLE_NAME");
    assert_eq!(
        (
            error.span.path.as_str(),
            error.span.start_line,
            error.span.start_column
        ),
        ("main.tsp", 2, 7)
    );

    let packet = checked_source("namespace AgentIx.Semantic;\nmodel A_B {}\nmodel `A-B` {}\n");
    let errors = plan_identities(&packet, &package).expect_err("slug collision");
    let [error] = errors.as_slice() else {
        panic!("{errors:?}");
    };
    assert_eq!(error.code, "agent-ix.compiler.UNSLUGGABLE_NAME");
    assert_eq!(error.span.start_line, 3);
    assert!(error.message.contains("A_B") && error.message.contains("A-B"));
}

#[trace("FR-053-AC-10", "FR-053-AC-17")]
#[test]
fn native_identity_plan_orders_authored_and_width_alias_collisions_by_source() {
    use agent_ix_extraction_frontend::PackageIdentity;
    use agent_ix_semantic_compiler::frontend::typespec::identity::plan_identities;

    let package = PackageIdentity::new("agent-ix", "identity-probe");
    let authored = "scalar NoteRevision extends int32;";
    let generated = "model Note { revision: int32; }";
    for (first, second, primary_column, related_column) in
        [(authored, generated, 14, 8), (generated, authored, 8, 14)]
    {
        let packet = checked_source(&format!("namespace AgentIx.Semantic;\n{first}\n{second}\n"));
        let errors = plan_identities(&packet, &package).expect_err("duplicate semantic identity");
        let [error] = errors.as_slice() else {
            panic!("{errors:?}");
        };
        assert_eq!(error.code, "agent-ix.semantic-ir.DUPLICATE_IDENTITY");
        assert!(error
            .message
            .contains("ix://agent-ix/identity-probe/NoteRevision"));
        assert_eq!(
            (error.span.start_line, error.span.start_column),
            (3, primary_column)
        );
        let related = error.related.as_ref().expect("earlier claimant");
        assert_eq!(
            (related.start_line, related.start_column),
            (2, related_column)
        );
    }
    let packet = checked_source(&format!("namespace AgentIx.Semantic;\n{generated}\n"));
    let plan = plan_identities(&packet, &package).expect("valid claims");
    assert_eq!(
        plan.types.values().next().map(String::as_str),
        Some("ix://agent-ix/identity-probe/Note")
    );
    assert_eq!(
        plan.width_aliases.values().next().map(String::as_str),
        Some("ix://agent-ix/identity-probe/NoteRevision")
    );
}

#[trace("FR-053-AC-10", "FR-053-AC-18")]
#[test]
fn native_identity_plan_refuses_union_and_indexer_width_aliases_before_emission() {
    use agent_ix_extraction_frontend::PackageIdentity;
    use agent_ix_semantic_compiler::frontend::typespec::identity::plan_identities;

    let package = PackageIdentity::new("agent-ix", "identity-probe");
    for (alias, generated, generated_column) in [
        ("ReadingSmall", "union Reading { small: int8 };", 17),
        ("SamplesItems", "model Samples is Array<int8>;", 7),
        ("WeightsValues", "model Weights is Record<uint16>;", 7),
    ] {
        let authored = format!("scalar {alias} extends int32;");
        for (first, second, primary_column, related_column) in [
            (authored.as_str(), generated, generated_column, 8),
            (generated, authored.as_str(), 8, generated_column),
        ] {
            let packet =
                checked_source(&format!("namespace AgentIx.Semantic;\n{first}\n{second}\n"));
            let errors =
                plan_identities(&packet, &package).expect_err("duplicate semantic identity");
            let [error] = errors.as_slice() else {
                panic!("{errors:?}")
            };
            assert_eq!(error.code, "agent-ix.semantic-ir.DUPLICATE_IDENTITY");
            assert!(error
                .message
                .contains(&format!("ix://agent-ix/identity-probe/{alias}")));
            assert_eq!(
                (
                    error.span.path.as_str(),
                    error.span.start_line,
                    error.span.start_column
                ),
                ("main.tsp", 3, primary_column),
            );
            let related = error.related.as_ref().expect("earlier claimant");
            assert_eq!(
                (
                    related.path.as_str(),
                    related.start_line,
                    related.start_column
                ),
                ("main.tsp", 2, related_column),
            );
        }
    }
}

#[trace("FR-053-AC-10", "FR-053-AC-20")]
#[test]
fn native_identity_plan_locates_operation_width_alias_collisions() {
    use agent_ix_extraction_frontend::PackageIdentity;
    use agent_ix_semantic_compiler::frontend::typespec::identity::plan_identities;

    let package = PackageIdentity::new("agent-ix", "identity-probe");
    let packet = checked_source(concat!(
        "using AgentIx.Semantic.Decorators;\nnamespace AgentIx.Semantic;\n",
        "model Meter {}\nscalar MeterSampleReturn extends int64;\n",
        "@operations(\"Meter\")\ninterface MeterOps {\n",
        "  sample(sensor_id: int8, sensor__id: int8): int8;\n}\n",
    ));
    let errors = plan_identities(&packet, &package).expect_err("duplicate width identities");
    let [returns, params] = errors.as_slice() else {
        panic!("{errors:?}")
    };
    for (error, identity, primary, earlier) in [
        (returns, "MeterSampleReturn", (7, 3), (4, 8)),
        (params, "Meter/sample/sensor-id/width", (7, 27), (7, 10)),
    ] {
        assert_eq!(error.code, "agent-ix.semantic-ir.DUPLICATE_IDENTITY");
        assert!(error.message.contains(identity));
        assert_eq!((error.span.start_line, error.span.start_column), primary);
        let related = error.related.as_ref().unwrap();
        assert_eq!((related.start_line, related.start_column), earlier);
    }
}
