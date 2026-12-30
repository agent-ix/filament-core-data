use agent_ix_semantic_compiler::{
    frontend::typespec::lower::{compile, CompileError},
    package_resolve::{resolve_packages, select_profile},
    read_ir, ImportedExports, IrLimits,
};
use agent_ix_semantic_ir::json::ReadLimits;
use ix_trace_rs::trace;
use std::{fs, path::Path, process::Command};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

#[trace("TC-437", "FR-046-AC-6")]
#[test]
fn native_typespec_preserves_presence_independently_of_collection_bounds() {
    let fixture =
        Path::new(ROOT).join("../../test/fixtures/compiler/shared/typespec/collections-and-units");
    let scratch = tempfile::tempdir().unwrap();
    fs::create_dir(scratch.path().join("types")).unwrap();
    fs::copy(
        fixture.join("package-manifest.json"),
        scratch.path().join("package-manifest.json"),
    )
    .unwrap();
    let input = Path::new("types/main.tsp");
    fs::write(
        scratch.path().join(input),
        r#"using AgentIx.Semantic.Decorators;
namespace AgentIx.Semantic;

model Basket {
  @presence("required") @multiplicity(0) authoredRequired?: string[];
  @presence("optional") @multiplicity(1) authoredOptional: string[];
  @multiplicity(0) syntaxRequired: string[];
  @multiplicity(1) syntaxOptional?: string[];
  requiredCollection: string[];
  optionalCollection?: string[];
  requiredSingleton: string;
  optionalSingleton?: string;
}
"#,
    )
    .unwrap();
    let graph = resolve_packages(scratch.path(), &[], ReadLimits::default(), 1000).unwrap();
    let output = compile(&graph, None, input, IrLimits::default()).unwrap();
    assert!(
        output.diagnostics().is_empty(),
        "{:?}",
        output.diagnostics()
    );
    let ir: serde_json::Value = serde_json::from_str(&output.normalized().unwrap()).unwrap();
    let basket = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["displayName"] == "Basket")
        .expect("Basket declaration");
    let fields = basket["fields"].as_array().expect("Basket fields");
    for (name, presence, lower, upper) in [
        ("authoredRequired", "required", 0, None),
        ("authoredOptional", "optional", 1, None),
        ("syntaxRequired", "required", 0, None),
        ("syntaxOptional", "optional", 1, None),
        ("requiredCollection", "required", 1, None),
        ("optionalCollection", "optional", 0, None),
        ("requiredSingleton", "required", 1, Some(1)),
        ("optionalSingleton", "optional", 0, Some(1)),
    ] {
        let field = fields
            .iter()
            .find(|field| field["name"] == name)
            .expect(name);
        assert_eq!(field["presence"], presence, "{name}");
        let multiplicity = &field["multiplicity"];
        assert_eq!(multiplicity["lower"], lower, "{name}");
        assert_eq!(
            multiplicity.get("upper"),
            upper.map(serde_json::Value::from).as_ref(),
            "{name}"
        );
        assert_eq!(multiplicity["ordered"], false, "{name}");
        assert_eq!(multiplicity["unique"], false, "{name}");
    }
}

#[trace("FR-053-AC-19", "FR-053-AC-20")]
#[test]
fn native_typespec_preserves_operation_widths_and_explicit_parameter_bounds() {
    let fixture = tempfile::tempdir().unwrap();
    fs::create_dir(fixture.path().join("types")).unwrap();
    fs::write(
        fixture.path().join("package-manifest.json"),
        include_bytes!("../../../test/fixtures/compiler/shared/typespec/records-and-scalars/package-manifest.json"),
    ).unwrap();
    let input = Path::new("types/main.tsp");
    fs::write(
        fixture.path().join(input),
        concat!(
            "using AgentIx.Semantic.Decorators;\nnamespace AgentIx.Semantic;\n",
            "model Meter {}\n@operations(\"Meter\")\ninterface MeterOps {\n",
            "  sample(@minValue(1) sensor_id: uint8, marks: uint16[]): int64;\n",
            "  report(@maxValue(100) reading: integer): uint64[];\n}\n",
        ),
    )
    .unwrap();
    let graph = resolve_packages(fixture.path(), &[], ReadLimits::default(), 1000).unwrap();
    let output = compile(&graph, None, input, IrLimits::default()).unwrap();
    assert!(
        output.diagnostics().is_empty(),
        "{:?}",
        output.diagnostics()
    );
    let ir: serde_json::Value = serde_json::from_str(&output.normalized().unwrap()).unwrap();
    let mint = |tail: &str| format!("ix://agent-ix/records-and-scalars/{tail}");
    let types = ir["types"].as_array().unwrap();
    let declaration = |tail| {
        types
            .iter()
            .find(|ty| ty["identity"] == mint(tail))
            .unwrap()
    };
    let narrowed = declaration("Meter/sample/sensor-id/width");
    assert_eq!(narrowed["displayName"], "MeterSampleSensor_idParam");
    assert_eq!(narrowed["target"], mint("Integer"));
    assert_eq!(narrowed["origin"]["source"]["startColumn"], 23);
    let bounds = narrowed["constraints"].as_array().unwrap();
    assert_eq!(bounds.len(), 2);
    for (row, (tail, expected, code)) in bounds.iter().zip([
        ("max", "255", "METER_SAMPLE__SENSOR_ID_MAX"),
        ("narrowed/min", "1", "METER_SAMPLE__SENSOR_ID_MIN"),
    ]) {
        assert_eq!(
            row["identity"],
            mint(&format!("constraint/Meter/sample/sensor-id/{tail}"))
        );
        assert_eq!(row["operands"]["value"], expected);
        assert_eq!(
            row["diagnosticCode"],
            format!("agent-ix.records-and-scalars.{code}")
        );
        assert_eq!(row["appliesTo"], narrowed["identity"]);
    }
    let operations = &declaration("Meter")["operations"];
    let report = &operations[0];
    let sample = &operations[1];
    assert_eq!(sample["params"][1]["typeRef"], narrowed["identity"]);
    assert_eq!(
        sample["params"][1]["constraints"][0]["identity"],
        mint("constraint/Meter-sample-sensor-id-min")
    );
    assert_eq!(
        sample["params"][1]["constraints"][0]["appliesTo"],
        sample["params"][1]["identity"]
    );
    assert_eq!(
        sample["params"][0]["typeRef"],
        mint("Meter/sample/marks/width")
    );
    assert_eq!(
        sample["params"][0]["multiplicity"]["upper"],
        serde_json::Value::Null
    );
    assert_eq!(
        report["params"][0]["typeRef"],
        "ix://filament/native/Integer"
    );
    assert_eq!(
        report["params"][0]["constraints"][0]["operands"]["value"],
        "100"
    );
    for (operation, alias, min, max, upper) in [
        (
            sample,
            "MeterSampleReturn",
            "-9223372036854775808",
            "9223372036854775807",
            Some(1),
        ),
        (
            report,
            "MeterReportReturn",
            "0",
            "18446744073709551615",
            None,
        ),
    ] {
        let alias = declaration(alias);
        assert_eq!(operation["returns"]["typeRef"], alias["identity"]);
        assert_eq!(
            operation["returns"]["multiplicity"]["upper"].as_i64(),
            upper
        );
        assert_eq!(alias["origin"], operation["origin"]);
        assert_eq!(alias["constraints"][0]["keyword"], "min");
        assert_eq!(alias["constraints"][0]["operands"]["value"], min);
        assert_eq!(alias["constraints"][1]["operands"]["value"], max);
    }
}

#[trace("FR-046-AC-3", "FR-053-AC-18")]
#[test]
fn native_typespec_retains_exact_union_and_indexer_width_aliases() {
    const PACKAGE: &str = "ix://agent-ix/records-and-scalars";
    let fixture = tempfile::tempdir().unwrap();
    fs::create_dir(fixture.path().join("types")).unwrap();
    fs::write(
        fixture.path().join("package-manifest.json"),
        include_bytes!("../../../test/fixtures/compiler/shared/typespec/records-and-scalars/package-manifest.json"),
    ).unwrap();
    let input = Path::new("types/main.tsp");
    fs::write(
        fixture.path().join(input),
        concat!(
            "namespace AgentIx.Semantic;\n",
            "model Alpha { width: int16; }\n",
            "union Reading { small: int8, wide: uint16, label: string }\n",
            "model Samples is Array<int64>;\n",
            "model Weights is Record<uint64>;\n",
        ),
    )
    .unwrap();
    let graph = resolve_packages(fixture.path(), &[], ReadLimits::default(), 1000).unwrap();
    let output = compile(&graph, None, input, IrLimits::default()).unwrap();
    assert!(
        output.diagnostics().is_empty(),
        "{:?}",
        output.diagnostics()
    );
    let ir: serde_json::Value = serde_json::from_str(&output.normalized().unwrap()).unwrap();
    let types = ir["types"].as_array().unwrap();
    let mint = |name: &str| format!("{PACKAGE}/{name}");
    let declaration = |name: &str| {
        types
            .iter()
            .find(|ty| ty["identity"] == mint(name))
            .unwrap()
    };
    let reading = declaration("Reading");
    for (site, alias, lower, upper, line) in [
        ("Reading-small", "ReadingSmall", "-128", "127", 3),
        ("Reading-wide", "ReadingWide", "0", "65535", 3),
        (
            "Samples-items",
            "SamplesItems",
            "-9223372036854775808",
            "9223372036854775807",
            4,
        ),
        (
            "Weights-values",
            "WeightsValues",
            "0",
            "18446744073709551615",
            5,
        ),
    ] {
        let width = declaration(alias);
        assert_eq!(width["displayName"], alias);
        assert_eq!(width["kind"], "alias");
        assert_eq!(width["target"], mint("Integer"));
        assert_eq!(width["origin"]["source"]["path"], "types/main.tsp");
        assert_eq!(width["origin"]["source"]["startLine"], line);
        let constraints = width["constraints"].as_array().unwrap();
        assert_eq!(constraints.len(), 2);
        for (bound, (keyword, operand)) in constraints.iter().zip([("min", lower), ("max", upper)])
        {
            assert_eq!(bound["keyword"], keyword);
            assert_eq!(
                bound["identity"],
                mint(&format!("constraint/{site}-{keyword}"))
            );
            assert_eq!(bound["appliesTo"], mint(alias));
            assert_eq!(bound["operands"]["value"], operand);
            assert_eq!(bound["origin"], width["origin"]);
        }
    }
    assert_eq!(declaration("Integer")["scalar"], "integer");
    assert_eq!(declaration("Integer")["constraints"], serde_json::json!([]));
    assert_eq!(declaration("Integer")["origin"], reading["origin"]);
    assert_eq!(
        declaration("Alpha")["fields"][0]["typeRef"],
        mint("AlphaWidth")
    );
    let variants = reading["variants"].as_array().unwrap();
    for (name, payload) in [
        ("small", mint("ReadingSmall")),
        ("wide", mint("ReadingWide")),
        ("label", "ix://filament/native/String".to_owned()),
    ] {
        let variant = variants
            .iter()
            .find(|variant| variant["name"] == name)
            .unwrap();
        assert_eq!(variant["payloadType"], payload);
    }
    assert_eq!(declaration("Samples")["items"], mint("SamplesItems"));
    assert_eq!(declaration("Weights")["values"], mint("WeightsValues"));
}

#[trace("TC-2686", "FR-046-AC-3", "FR-046-AC-10")]
#[test]
fn native_typespec_lowers_a_plain_date_to_the_native_date() {
    let fixture = tempfile::tempdir().unwrap();
    fs::create_dir(fixture.path().join("types")).unwrap();
    fs::write(
        fixture.path().join("package-manifest.json"),
        include_bytes!("../../../test/fixtures/compiler/shared/typespec/records-and-scalars/package-manifest.json"),
    ).unwrap();
    let input = Path::new("types/main.tsp");
    fs::write(
        fixture.path().join(input),
        concat!(
            "namespace AgentIx.Semantic;\n",
            "scalar Birthday extends plainDate;\n",
            "model Invoice { issued: utcDateTime; due: plainDate; paid?: plainDate[]; born: Birthday; }\n",
        ),
    )
    .unwrap();
    let graph = resolve_packages(fixture.path(), &[], ReadLimits::default(), 1000).unwrap();
    let output = compile(&graph, None, input, IrLimits::default()).unwrap();
    assert!(
        output.diagnostics().is_empty(),
        "{:?}",
        output.diagnostics()
    );
    let ir: serde_json::Value = serde_json::from_str(&output.normalized().unwrap()).unwrap();
    let types = ir["types"].as_array().unwrap();
    let declaration = |name: &str| {
        types
            .iter()
            .find(|ty| ty["displayName"] == name)
            .unwrap_or_else(|| panic!("{name} in {types:?}"))
    };
    assert_eq!(declaration("Birthday")["scalar"], "date");
    let fields = declaration("Invoice")["fields"].as_array().unwrap();
    for (name, type_ref) in [
        ("issued", "ix://filament/native/Timestamp"),
        ("due", "ix://filament/native/Date"),
        ("paid", "ix://filament/native/Date"),
        ("born", "ix://agent-ix/records-and-scalars/Birthday"),
    ] {
        let field = fields.iter().find(|field| field["name"] == name).unwrap();
        assert_eq!(field["typeRef"], type_ref, "{name}");
    }
}

#[trace("FR-094-AC-20")]
#[test]
fn native_typespec_preserves_source_bounds_and_locates_inverted_ranges() {
    let fixture =
        Path::new(ROOT).join("../../test/fixtures/compiler/shared/typespec/records-and-scalars");
    let scratch = tempfile::tempdir().unwrap();
    fs::create_dir(scratch.path().join("types")).unwrap();
    fs::copy(
        fixture.join("package-manifest.json"),
        scratch.path().join("package-manifest.json"),
    )
    .unwrap();
    let graph = resolve_packages(scratch.path(), &[], ReadLimits::default(), 1000).unwrap();
    let write_source = |source_bounds: &str| {
        let source = format!(concat!(
            "using AgentIx.Semantic.Decorators;\n",
            "namespace AgentIx.Semantic;\n",
            "@relationship(\"contains\", \"structural\", \"ix://agent-ix/records-and-scalars/Other\", 0, 1{source_bounds})\n",
            "model Note {{ title: string; }}\n",
            "model Other {{ title: string; }}\n",
        ), source_bounds = source_bounds);
        fs::write(scratch.path().join("types/main.tsp"), source).unwrap();
    };
    let emit = || {
        compile(
            &graph,
            None,
            Path::new("types/main.tsp"),
            IrLimits::default(),
        )
    };
    for (arguments, lower, upper) in [("", 0, None), (", 2, 4", 2, Some(4))] {
        write_source(arguments);
        let output = emit().unwrap();
        let emitted: serde_json::Value =
            serde_json::from_str(&output.normalized().unwrap()).unwrap();
        let edge = &emitted["types"][0]["relationships"][0];
        assert_eq!(edge["sourceEnd"]["multiplicity"]["lower"], lower);
        assert_eq!(edge["sourceEnd"]["multiplicity"]["upper"].as_i64(), upper);
        assert_eq!(edge["targetEnd"]["multiplicity"]["upper"], 1);
        assert_eq!(edge["targetEnd"]["role"], "part_of");
        assert_eq!(edge["composite"], true);
    }
    write_source(", 4, 2");
    let Err(CompileError::Lowering(findings)) = emit() else {
        panic!("inverted source must refuse");
    };
    assert_eq!(
        findings[0].code,
        "agent-ix.semantic-ir.INVALID_MULTIPLICITY"
    );
    let locus = findings[0].span.as_ref().unwrap();
    assert_eq!(locus.path, "types/main.tsp");
    assert_eq!(locus.start_line, 3);
    assert!(locus.start_column > 80);
}

#[trace("FR-052-AC-20", "FR-052-AC-2", "FR-052-AC-3")]
#[test]
fn native_compile_command_admits_typespec_and_preserves_output_on_refusal() {
    let fixture =
        Path::new(ROOT).join("../../test/fixtures/compiler/shared/typespec/records-and-scalars");
    let scratch = tempfile::tempdir().unwrap();
    let output = scratch.path().join("ir.json");
    let diagnostics = scratch.path().join("diagnostics.json");
    let invoke = |root: &Path| {
        Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .current_dir(scratch.path())
            .args(["compile", "--package"])
            .arg(root)
            .args(["--entrypoint", "types/main.tsp", "--out"])
            .arg(&output)
            .arg("--diagnostics")
            .arg(&diagnostics)
            .output()
            .unwrap()
    };
    let first = invoke(&fixture);
    assert_eq!(first.status.code(), Some(0), "{first:?}");
    let bytes = fs::read(&output).unwrap();
    let expected = read_ir(
        include_bytes!("fixtures/typespec/records-and-scalars.json"),
        ImportedExports::Unknown,
    )
    .unwrap();
    assert_eq!(
        std::str::from_utf8(&bytes).unwrap().trim_end(),
        expected.normalized().unwrap()
    );
    assert_eq!(fs::read(&diagnostics).unwrap(), b"[]\n");
    let relocated = scratch.path().join("relocated package");
    fs::create_dir_all(relocated.join("types")).unwrap();
    for relative in ["package-manifest.json", "types/main.tsp"] {
        fs::copy(fixture.join(relative), relocated.join(relative)).unwrap();
    }
    let moved = invoke(Path::new("relocated package"));
    assert_eq!(moved.status.code(), Some(0), "{moved:?}");
    assert_eq!(fs::read(&output).unwrap(), bytes);
    assert_eq!(fs::read(&diagnostics).unwrap(), b"[]\n");

    let refused = scratch.path().join("refused");
    fs::create_dir_all(refused.join("types")).unwrap();
    fs::copy(
        fixture.join("package-manifest.json"),
        refused.join("package-manifest.json"),
    )
    .unwrap();
    fs::write(
        refused.join("types/main.tsp"),
        "namespace AgentIx.Semantic;\nmodel _ {}\n",
    )
    .unwrap();
    let failure = invoke(&refused);
    assert_eq!(failure.status.code(), Some(1), "{failure:?}");
    assert_eq!(fs::read(&output).unwrap(), bytes);
    let findings: serde_json::Value =
        serde_json::from_slice(&fs::read(&diagnostics).unwrap()).unwrap();
    assert_eq!(findings[0]["code"], "agent-ix.compiler.UNSLUGGABLE_NAME");
    assert_eq!(findings[0]["locus"]["path"], "types/main.tsp");
    assert_eq!(findings[0]["locus"]["startLine"], 2);
}

#[trace("FR-046-AC-21")]
#[test]
fn native_typespec_lowering_matches_existing_checked_fixtures() {
    for (name, expected) in [
        (
            "records-and-scalars",
            include_bytes!("fixtures/typespec/records-and-scalars.json").as_slice(),
        ),
        (
            "scalars-and-records",
            include_bytes!("fixtures/typespec/scalars-and-records.json").as_slice(),
        ),
        (
            "collections-and-units",
            include_bytes!("fixtures/typespec/collections-and-units.json").as_slice(),
        ),
        (
            "enums-and-unions",
            include_bytes!("fixtures/typespec/enums-and-unions.json").as_slice(),
        ),
    ] {
        let root = Path::new(ROOT)
            .join("../../test/fixtures/compiler/shared/typespec")
            .join(name);
        let packages =
            resolve_packages(&root, &[], ReadLimits::default(), 1000).expect("package graph");
        let profile =
            select_profile(&packages, None, ReadLimits::default()).expect("package profile");
        let native = compile(
            &packages,
            profile.as_ref(),
            Path::new("types/main.tsp"),
            IrLimits::default(),
        )
        .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let incumbent =
            read_ir(expected, ImportedExports::Unknown).expect("incumbent fixture bytes");
        assert!(
            native.diagnostics().is_empty(),
            "{:?}",
            native.diagnostics()
        );
        assert!(
            incumbent.diagnostics().is_empty(),
            "{:?}",
            incumbent.diagnostics()
        );
        assert_eq!(
            native.normalized().expect("native IR"),
            incumbent.normalized().expect("incumbent IR"),
            "{name}"
        );
    }
}

#[trace("FR-046-AC-2", "FR-053-AC-12")]
#[test]
fn native_typespec_matches_assurance_with_a_resolved_reference() {
    let original = Path::new(ROOT).join("../../test/fixtures/compiler/packages/assurance");
    let root = tempfile::tempdir().expect("temporary assurance package");
    std::fs::create_dir(root.path().join("types")).expect("source root");
    std::fs::copy(
        original.join("package-manifest.json"),
        root.path().join("package-manifest.json"),
    )
    .expect("manifest");
    const EXTERNAL: &str = "ix://agent-ix/core/Actor";
    const LOCAL: &str = "ix://agent-ix/assurance/Project";
    let source = std::fs::read_to_string(original.join("types/main.tsp")).expect("source");
    std::fs::write(
        root.path().join("types/main.tsp"),
        source.replace(EXTERNAL, LOCAL),
    )
    .expect("localized source");
    let packages =
        resolve_packages(root.path(), &[], ReadLimits::default(), 1000).expect("package graph");
    let profile = select_profile(&packages, None, ReadLimits::default()).expect("profile");
    let actual = compile(
        &packages,
        profile.as_ref(),
        Path::new("types/main.tsp"),
        IrLimits::default(),
    )
    .expect("native assurance");
    let incumbent = include_str!("fixtures/typespec/assurance.json").replace(EXTERNAL, LOCAL);
    let expected =
        read_ir(incumbent.as_bytes(), ImportedExports::Unknown).expect("incumbent assurance");
    assert!(
        actual.diagnostics().is_empty(),
        "{:?}",
        actual.diagnostics()
    );
    let actual = actual.normalized().expect("admitted native assurance");
    let expected = expected.normalized().expect("admitted incumbent assurance");
    if actual != expected {
        let actual: serde_json::Value = serde_json::from_str(&actual).expect("native IR");
        let expected: serde_json::Value = serde_json::from_str(&expected).expect("baseline IR");
        assert_eq!(
            actual["types"].as_array().map(Vec::len),
            expected["types"].as_array().map(Vec::len)
        );
        for (actual, expected) in actual["types"]
            .as_array()
            .into_iter()
            .flatten()
            .zip(expected["types"].as_array().into_iter().flatten())
        {
            assert_eq!(actual, expected, "{}", expected["identity"]);
        }
        assert_eq!(actual, expected);
    }
}

#[trace("FR-046-AC-19", "FR-050-AC-17")]
#[test]
fn native_typespec_refuses_the_unresolved_reference_in_unchanged_assurance() {
    let root = Path::new(ROOT).join("../../test/fixtures/compiler/packages/assurance");
    let packages =
        resolve_packages(&root, &[], ReadLimits::default(), 1000).expect("package graph");
    let profile = select_profile(&packages, None, ReadLimits::default()).expect("profile");
    let error = compile(
        &packages,
        profile.as_ref(),
        Path::new("types/main.tsp"),
        IrLimits::default(),
    )
    .expect_err("unresolved ActorRef");
    let CompileError::Admission(diagnostics) = error else {
        panic!("{error:?}");
    };
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("{diagnostics:?}");
    };
    assert_eq!(diagnostic.code, "agent-ix.semantic-ir.UNRESOLVED_TYPE_REF");
    assert_eq!(diagnostic.pointer, "/ir/types/0/target");
    assert_eq!(diagnostic.owner, "ix://agent-ix/assurance/ActorRef");
    let locus = diagnostic
        .locus
        .as_ref()
        .expect("authored reference location");
    assert_eq!(
        locus.get("path").and_then(|path| path.as_str()),
        Some("types/main.tsp")
    );
    let locus = agent_ix_semantic_ir::json::to_document_string(locus);
    let locus: serde_json::Value = serde_json::from_str(&locus).expect("source locus");
    assert_eq!(locus["startLine"], 47);
    assert_eq!(locus["startColumn"], 7);
}

#[trace("FR-050-AC-19", "FR-046-AC-21")]
#[test]
fn native_typespec_admits_a_reference_to_a_selected_package_export() {
    let original = Path::new(ROOT).join("../../test/fixtures/compiler/packages/assurance");
    let scratch = tempfile::tempdir().expect("isolated package registry");
    let root = scratch.path().join("assurance");
    let registry = scratch.path().join("registry");
    let core = registry.join("core");
    fs::create_dir_all(root.join("types")).expect("assurance source root");
    fs::create_dir_all(core.join("types")).expect("dependency source root");
    fs::copy(original.join("types/main.tsp"), root.join("types/main.tsp"))
        .expect("unchanged assurance source");
    let mut manifest: serde_json::Value = serde_json::from_slice(
        &fs::read(original.join("package-manifest.json")).expect("assurance manifest"),
    )
    .expect("assurance manifest JSON");
    manifest["imports"] = serde_json::json!([{
        "packageIdentity": "agent-ix/core",
        "versionConstraint": "1.0.0",
        "exports": ["Actor"],
        "capabilities": []
    }]);
    fs::write(
        root.join("package-manifest.json"),
        serde_json::to_vec(&manifest).unwrap(),
    )
    .expect("assurance manifest with Actor import");
    let mut candidate: serde_json::Value = serde_json::from_str(include_str!(
        "../../../test/fixtures/compiler/cases/order-independent/registry-a/core/package-manifest.json"
    )).expect("core manifest JSON");
    candidate["exports"][0]["typeIdentity"] = serde_json::json!("ix://agent-ix/core/Actor");
    fs::write(
        core.join("package-manifest.json"),
        serde_json::to_vec(&candidate).unwrap(),
    )
    .expect("core manifest with matching Actor export");

    let packages = resolve_packages(&root, &[registry], ReadLimits::default(), 1000)
        .expect("selected core package");
    let profile = select_profile(&packages, None, ReadLimits::default()).expect("profile");
    let actual = compile(
        &packages,
        profile.as_ref(),
        Path::new("types/main.tsp"),
        IrLimits::default(),
    )
    .expect("admitted assurance with a selected Actor export");
    let expected = read_ir(
        include_bytes!("fixtures/typespec/assurance.json"),
        ImportedExports::Selected(&packages.imported_exports()),
    )
    .expect("selected incumbent assurance");
    assert_eq!(
        actual.normalized().expect("native IR"),
        expected.normalized().expect("expected IR")
    );
}

#[trace("FR-046-AC-21")]
#[test]
fn native_typespec_refuses_unhandled_decorators_at_their_locations() {
    let root = tempfile::tempdir().expect("package");
    std::fs::create_dir(root.path().join("types")).expect("source root");
    std::fs::write(
        root.path().join("package-manifest.json"),
        include_bytes!("../../../test/fixtures/compiler/shared/typespec/records-and-scalars/package-manifest.json"),
    ).expect("manifest");
    std::fs::write(
        root.path().join("types/main.tsp"),
        "using AgentIx.Semantic.Decorators;\nnamespace AgentIx.Semantic;\n@semanticExtension(\"ix://agent-ix/custom/data\", \"1.0.0\", false, \"{}\")\nmodel Note {}\n",
    ).expect("source");
    let packages =
        resolve_packages(root.path(), &[], ReadLimits::default(), 1000).expect("package graph");
    let profile = select_profile(&packages, None, ReadLimits::default()).expect("profile");
    let error = compile(
        &packages,
        profile.as_ref(),
        Path::new("types/main.tsp"),
        IrLimits::default(),
    )
    .expect_err("unhandled decorator must block output");
    let CompileError::Lowering(findings) = error else {
        panic!("{error:?}");
    };
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("@semanticExtension")
            && finding
                .span
                .as_ref()
                .is_some_and(|span| span.path == "types/main.tsp" && span.start_line == 3)));
    assert!(matches!(
        compile(
            &packages,
            profile.as_ref(),
            Path::new("package-manifest.json"),
            IrLimits::default()
        ),
        Err(CompileError::Request(_))
    ));
}

const FAILS_SOURCE_HEAD: &str = concat!(
    "using AgentIx.Semantic.Decorators;\nnamespace AgentIx.Semantic;\n",
    "model SaveRejected { reason: string; }\n",
    "model Order {}\n",
);

fn lower_operations(operations: &str) -> Result<serde_json::Value, Vec<(String, String)>> {
    let fixture = tempfile::tempdir().unwrap();
    fs::create_dir(fixture.path().join("types")).unwrap();
    fs::write(
        fixture.path().join("package-manifest.json"),
        include_bytes!("../../../test/fixtures/compiler/shared/typespec/records-and-scalars/package-manifest.json"),
    )
    .unwrap();
    let input = Path::new("types/main.tsp");
    fs::write(
        fixture.path().join(input),
        format!(
            "{FAILS_SOURCE_HEAD}@operations(\"Order\")\ninterface OrderOps {{\n{operations}\n}}\n"
        ),
    )
    .unwrap();
    let graph = resolve_packages(fixture.path(), &[], ReadLimits::default(), 1000).unwrap();
    match compile(&graph, None, input, IrLimits::default()) {
        Ok(output) => {
            assert!(
                output.diagnostics().is_empty(),
                "{:?}",
                output.diagnostics()
            );
            Ok(serde_json::from_str(&output.normalized().unwrap()).unwrap())
        }
        Err(CompileError::Lowering(findings)) => Err(findings
            .iter()
            .map(|finding| (finding.code.to_owned(), finding.message.clone()))
            .collect()),
        Err(error) => panic!("{error:?}"),
    }
}

fn operation_of<'a>(ir: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["displayName"] == "Order")
        .expect("Order declaration")["operations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|operation| operation["name"] == name)
        .expect("operation")
}

#[trace("TC-1975", "FR-157-AC-5")]
#[test]
fn native_typespec_lowers_fails_to_the_failure_type_identity() {
    let ir = lower_operations(
        "  @fails(SaveRejected) save(order: Order): Order;\n  load(order: Order): Order;",
    )
    .unwrap();
    let rejected = ir["types"]
        .as_array()
        .unwrap()
        .iter()
        .find(|ty| ty["displayName"] == "SaveRejected")
        .expect("SaveRejected declaration")["identity"]
        .clone();
    assert_eq!(
        operation_of(&ir, "save")["fails"],
        serde_json::json!({"typeRef": rejected})
    );
    assert!(operation_of(&ir, "load").get("fails").is_none());
}

#[trace("TC-1975", "FR-157-AC-5")]
#[test]
fn native_typespec_lowers_fails_of_a_native_scalar() {
    let ir = lower_operations("  @fails(string) save(order: Order): void;").unwrap();
    assert_eq!(
        operation_of(&ir, "save")["fails"]["typeRef"],
        "ix://filament/native/String"
    );
}

#[trace("TC-1975", "FR-157-AC-6")]
#[test]
fn native_typespec_refuses_a_second_fails() {
    let findings =
        lower_operations("  @fails(SaveRejected) @fails(Order) save(order: Order): Order;")
            .unwrap_err();
    assert!(
        findings
            .iter()
            .any(|(code, _)| code == "agent-ix.compiler.DUPLICATE_DECORATOR"),
        "{findings:?}"
    );
}

#[trace("TC-1975", "FR-157-AC-7")]
#[test]
fn native_typespec_refuses_a_fails_literal() {
    let findings =
        lower_operations("  @fails(\"SaveRejected\") save(order: Order): Order;").unwrap_err();
    assert!(
        findings
            .iter()
            .any(|(code, _)| code == "agent-ix.compiler.INVALID_DECORATOR_ARGUMENT"),
        "{findings:?}"
    );
}

#[trace("TC-1975", "FR-157-AC-8")]
#[test]
fn native_typespec_refuses_a_fails_interface() {
    let findings = lower_operations("  @fails(OrderOps) save(order: Order): Order;").unwrap_err();
    assert!(
        findings
            .iter()
            .any(|(code, _)| code == "agent-ix.compiler.UNSUPPORTED_DECLARATION"),
        "{findings:?}"
    );
}

#[trace("TC-1975", "FR-157-AC-8")]
#[test]
fn native_typespec_refuses_a_fails_namespace() {
    let findings =
        lower_operations("  @fails(AgentIx.Semantic) save(order: Order): Order;").unwrap_err();
    assert!(
        findings
            .iter()
            .any(|(code, _)| code == "agent-ix.compiler.UNSUPPORTED_DECLARATION"),
        "{findings:?}"
    );
}
