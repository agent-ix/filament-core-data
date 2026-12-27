use agent_ix_semantic_compiler::{
    sysml,
    targets::{generate_target, generate_with_producer, State, Target},
};
use agent_ix_semantic_ir::json::{parse, to_document_string, Json};
use agent_ix_semantic_schema::{COMMON, OUTPUT_MANIFEST, TARGET_CONTRACT};
use ix_trace_rs::trace;
use jsonschema::{Draft, Registry};

const DOMAIN: &str =
    include_str!("../../../fixtures/semantic/v1/positive/sysml-config-domain-bundle.json");

const EXPECTED_MANIFEST: &str = concat!(
    "{\n",
    "\t\"contractVersion\": \"1.0.0\",\n",
    "\t\"backend\": \"ix://agent-ix/filament-core-data/sysml-target\",\n",
    "\t\"state\": \"success\",\n",
    "\t\"files\": [\n",
    "\t\t{\n",
    "\t\t\t\"path\": \"model.sysml\",\n",
    "\t\t\t\"mediaType\": \"text/x-sysml\",\n",
    "\t\t\t\"semanticIdentities\": [\n",
    "\t\t\t\t\"ix://agent-ix/config-service/ConfigRevision\"\n",
    "\t\t\t]\n",
    "\t\t}\n",
    "\t],\n",
    "\t\"diagnostics\": []\n",
    "}\n",
);

fn request() -> serde_json::Value {
    serde_json::json!({
        "contractVersion": "1.0.0",
        "ir": serde_json::from_str::<serde_json::Value>(DOMAIN).expect("domain"),
        "profile": {
            "contractVersion": "1.0.0",
            "identity": "ix://agent-ix/filament-core-data/profile/sysml-v2-textual-2.0",
            "version": "2.0.0",
            "authority": "semantic-source",
            "editDirection": "read-only",
            "roundTrip": "one-way",
            "unknownPolicy": "reject",
            "allowedOmissions": [],
            "enrichment": false,
            "materializationLifetime": "durable"
        },
        "mappings": [],
        "backend": {
            "identity": sysml::IDENTITY,
            "version": sysml::VERSION,
            "supportedIrVersions": ["2.0.0"],
            "supportedFeatures": ["record", "enum", "alias", "scalar"],
            "options": {}
        },
        "outputRoot": "generated/sysml-v2-textual",
        "limits": {
            "maxInputBytes": 16777216,
            "maxDepth": 128,
            "maxNodes": 100000,
            "maxCollectionItems": 10000,
            "maxDiagnostics": 1000
        }
    })
}

fn parse_request(request: &serde_json::Value) -> Json {
    parse(&request.to_string()).expect("compiler JSON")
}

const RATIONAL: &str =
    include_str!("../../../fixtures/semantic/v1/reader-contract/rational-value-type.json");

fn admission(ir: &serde_json::Value) -> serde_json::Value {
    let case = parse_request(&serde_json::json!({"input": {"ir": ir}}));
    let mut output = String::new();
    agent_ix_semantic_compiler::typescript::conformance_answer(
        "rational",
        &case,
        agent_ix_semantic_ir::rules::RuleLimits::default(),
        &mut output,
    )
    .unwrap();
    serde_json::from_str(&output).unwrap()
}

#[trace("TC-1935", "FR-142-AC-19")]
#[test]
fn bounded_rational_preserves_reader_parity_before_target_refusal() {
    let mut request = request();
    request["ir"] = serde_json::from_str(RATIONAL).unwrap();
    let shared =
        agent_ix_semantic_ir::decide(&parse_request(&serde_json::json!({"ir": request["ir"]})));
    assert!(shared.diagnostics.is_empty());
    let answer = admission(&request["ir"]);
    assert_eq!(answer["resultState"], "success", "{answer}");
    assert_eq!(answer["normalized"], shared.normalized);
    let bounds = request["ir"]["types"][0]["constraints"].clone();
    assert_eq!(bounds.as_array().unwrap().len(), 4);
    for constraint in bounds.as_array().unwrap().iter().map(Some).chain([None]) {
        request["ir"]["types"][0]["constraints"] = match constraint {
            Some(bound) => serde_json::json!([bound]),
            None => bounds.clone(),
        };
        let parsed = parse_request(&request);
        for target in implemented() {
            let result =
                generate_target(target, &parsed, |_, _| panic!("unexpected output")).unwrap();
            assert_eq!(
                result.state,
                State::Unsupported,
                "{target:?}: {:?}",
                result.diagnostics
            );
            assert!(result.files.is_empty());
            let [issue] = result.diagnostics.as_slice() else {
                panic!("{target:?}: {:?}", result.diagnostics)
            };
            assert!(issue.blocking);
            assert_eq!(issue.code, "agent-ix.compiler.UNSUPPORTED_CONSTRUCT_SHAPE");
            assert_eq!(issue.pointer, "/types/0");
            assert!(issue.message.contains(target.registration().0));
            assert!(issue.message.contains("ix://acme/numeric/Ratio"));
        }
    }
}

#[trace("TC-1935", "FR-142-AC-19")]
#[test]
fn bounded_rational_reserves_bound_semantics_for_filament() {
    let mut ir: serde_json::Value = serde_json::from_str(RATIONAL).unwrap();
    ir["types"][0]["constraints"][0]["operands"] = "deferred".into();
    ir["types"][0]["constraints"][0]["appliesTo"] = "ix://acme/numeric/Other".into();
    assert_eq!(admission(&ir)["resultState"], "success");
    ir["types"][0]["constraints"][1]["identity"] =
        ir["types"][0]["constraints"][0]["identity"].clone();
    let answer = admission(&ir);
    assert_eq!(answer["resultState"], "invalid");
    assert_eq!(
        answer["diagnostics"][0]["diagnostic"]["code"],
        "agent-ix.semantic-ir.DUPLICATE_IDENTITY"
    );
    ir["types"][0]["constraints"] = serde_json::json!([]);
    assert_eq!(admission(&ir)["resultState"], "success");
}

#[trace("TC-1935", "FR-142-AC-19")]
#[test]
fn bounded_rational_keeps_unrelated_types_invalid() {
    let mut request = request();
    request["ir"] = serde_json::from_str(RATIONAL).unwrap();
    request["ir"]["types"][0]
        .as_object_mut()
        .unwrap()
        .remove("unit");
    let mut unrelated = request.clone();
    unrelated["ir"]["types"][0]["kind"] = "scalar".into();
    unrelated["ir"]["types"][0]["scalar"] = "integer".into();
    unrelated["ir"]["constructs"] = serde_json::json!([]);
    let bounds = unrelated["ir"]["types"][0]["constraints"].take();
    unrelated["ir"]["types"][0]["constraints"] = serde_json::json!([]);
    assert_eq!(admission(&unrelated["ir"])["resultState"], "success");
    unrelated["ir"]["types"][0]["constraints"] = bounds;
    let answer = admission(&unrelated["ir"]);
    assert_eq!(answer["resultState"], "invalid", "{answer}");
    let parsed = parse_request(&unrelated);
    for target in implemented() {
        let result = generate_target(target, &parsed, |_, _| panic!("unexpected output")).unwrap();
        assert_eq!(
            result.state,
            State::Invalid,
            "{target:?}: {:?}",
            result.diagnostics
        );
        assert!(result.files.is_empty());
    }
    request["ir"]["constructs"][0]["construct"]["meaning"] =
        "filament.meaning.model.record-value-type/v1".into();
    assert_eq!(admission(&request["ir"])["resultState"], "invalid");
}

#[trace("TC-1895", "FR-148-AC-8")]
#[test]
fn native_targets_refuse_admitted_option_shapes_before_projection() {
    use std::{fs, process::Command};

    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("ir.json");
    let output = scratch.path().join("output");
    let mut document: serde_json::Value = serde_json::from_str(DOMAIN).unwrap();
    let types = document["types"].as_array_mut().unwrap();
    let mut option = types[0].clone();
    option.as_object_mut().unwrap().remove("scalar");
    option["identity"] = "ix://agent-ix/config-service/OptionalCount".into();
    option["displayName"] = "OptionalCount".into();
    option["kind"] = "option".into();
    option["inner"] = "ix://filament/native/Integer".into();
    let mut clock_alias = option.clone();
    clock_alias.as_object_mut().unwrap().remove("inner");
    clock_alias["identity"] = "ix://agent-ix/config-service/ClockAlias".into();
    clock_alias["displayName"] = "ClockAlias".into();
    clock_alias["kind"] = "alias".into();
    clock_alias["target"] = "ix://filament/native/Clock".into();
    types.extend([option, clock_alias]);
    fs::write(&input, serde_json::to_vec(&document).unwrap()).unwrap();

    for target in implemented() {
        let generated = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .args(["generate", "--target", target.registration().0, "--ir"])
            .arg(&input)
            .arg("--out-root")
            .arg(&output)
            .output()
            .unwrap();
        assert_eq!(
            generated.status.code(),
            Some(1),
            "{target:?}: {generated:?}"
        );
        assert!(!output.exists(), "{target:?}");
        let manifest: serde_json::Value = serde_json::from_slice(&generated.stdout).unwrap();
        assert_eq!(manifest["state"], "unsupported", "{target:?}: {manifest}");
        assert_eq!(manifest["files"], serde_json::json!([]));
        let diagnostics = manifest["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{target:?}: {manifest}");
        assert_eq!(diagnostics[0]["blocking"], true);
        assert_eq!(
            diagnostics[0]["code"],
            "agent-ix.compiler.UNSUPPORTED_CONSTRUCT_SHAPE"
        );
    }
}

#[trace("FR-155-AC-15", "FR-155-AC-16")]
#[test]
fn supported_targets_enforce_required_record_presence_extensions() {
    let mut request = request();
    let record = request["ir"]["types"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|definition| definition["kind"] == "record")
        .expect("fixture record");
    for field in record["fields"].as_array_mut().unwrap() {
        field["presence"] = serde_json::json!("optional");
    }
    record["extensions"] = serde_json::json!([{
        "identity":"ix://agent-ix/semantic-core/extension/json-schema-record-validation",
        "version":"1.0.0",
        "required":true,
        "payload":{"schema":{"oneOf":[{"required":["key"]},{"required":["revision"]}]}},
    }]);
    let parsed = parse_request(&request);
    for target in implemented() {
        let generated = if target.python_profile().is_some() {
            let mut producer = |_: &Json| {
                Ok::<_, String>(std::collections::BTreeMap::from([
                    ("model/__init__.py".to_owned(), String::new()),
                    (
                        "ConfigRevision.py".to_owned(),
                        "from __future__ import annotations\n\nclass ConfigRevision:\n    key: object\n    revision: object\n".to_owned(),
                    ),
                ]))
            };
            generate_with_producer(
                target,
                &parsed,
                |text, _| text.to_owned(),
                Some(&mut producer),
            )
            .unwrap()
        } else {
            generate_target(target, &parsed, |text, _| text.to_owned()).unwrap()
        };
        if target == Target::JsonSchema
            || target == Target::Rust
            || target == Target::TypeScript
            || target.python_profile().is_some()
        {
            assert_ne!(generated.state, State::Unsupported, "{target:?}");
            assert!(
                !generated.files.is_empty(),
                "{target:?}: {:?}",
                generated.diagnostics
            );
            let source = generated
                .files
                .iter()
                .map(|file| file.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            match target {
                Target::Rust => assert!(source.contains("key.is_some()"), "{source}"),
                Target::TypeScript => {
                    assert!(source.contains("ownMember(candidate, \"key\")"), "{source}")
                }
                _ if target.python_profile().is_some() => {
                    assert!(source.contains("record_presence_violated"), "{source}")
                }
                _ => {}
            }
            continue;
        }
        assert_eq!(generated.state, State::Unsupported, "{target:?}");
        assert!(generated.files.is_empty(), "{target:?}");
        assert!(
            generated.diagnostics.iter().any(|issue| {
                issue
                    .message
                    .contains("cannot enforce required record-level JSON Schema presence clauses")
            }),
            "{target:?}: {:?}",
            generated.diagnostics
        );
    }
}

#[trace("FR-071-AC-2", "FR-071-AC-3", "FR-071-AC-4", "FR-138-AC-1")]
#[test]
fn native_cli_writes_sysml_and_manifest_only_after_admission() {
    use std::{fs, process::Command};
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("ir.json");
    fs::write(&input, DOMAIN).unwrap();
    let invoke = |root: &std::path::Path| {
        Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .env_clear()
            .current_dir(scratch.path())
            .args(["generate", "--target", "sysml-v2-textual", "--ir"])
            .arg(&input)
            .arg("--out-root")
            .arg(root)
            .output()
            .unwrap()
    };
    let first = scratch.path().join("first");
    let second = scratch.path().join("second");
    for path in [&first, &second] {
        let generated = invoke(path);
        assert_eq!(generated.status.code(), Some(0), "{generated:?}");
        assert_eq!(generated.stdout, EXPECTED_MANIFEST.as_bytes());
    }
    let generated = fs::read(first.join("model.sysml")).unwrap();
    assert_eq!(generated, fs::read(second.join("model.sysml")).unwrap());
    assert!(!first.join("model.sysml.tmp").exists());

    fs::write(&input, r#"{"contractVersion":"unsupported"}"#).unwrap();
    let absent = scratch.path().join("absent");
    for path in [&first, &absent] {
        let blocked = invoke(path);
        assert_eq!(blocked.status.code(), Some(1));
        let manifest: serde_json::Value = serde_json::from_slice(&blocked.stdout).unwrap();
        assert_eq!(manifest["state"], "invalid");
        assert_eq!(manifest["files"], serde_json::json!([]));
    }
    assert_eq!(generated, fs::read(first.join("model.sysml")).unwrap());
    assert!(!absent.exists());
}

#[trace("FR-071-AC-5")]
#[test]
fn native_generate_preserves_existing_outputs_when_staging_a_later_file_fails() {
    use std::{fs, process::Command};
    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("ir.json");
    let output = scratch.path().join("output");
    fs::create_dir(&output).unwrap();
    fs::write(
        &input,
        include_bytes!("../../../fixtures/semantic/v1/positive/config-version-v2.json"),
    )
    .unwrap();
    fs::write(output.join("ConfigVersion.json"), "existing").unwrap();
    fs::write(output.join("index.json.tmp"), "other writer").unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
        .args(["generate", "--target", "json-schema", "--ir"])
        .arg(input)
        .arg("--out-root")
        .arg(&output)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert_eq!(
        fs::read_to_string(output.join("ConfigVersion.json")).unwrap(),
        "existing"
    );
    assert_eq!(
        fs::read_to_string(output.join("index.json.tmp")).unwrap(),
        "other writer"
    );
    let mut files = fs::read_dir(output)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect::<Vec<_>>();
    files.sort();
    assert_eq!(files, ["ConfigVersion.json", "index.json.tmp"]);
}

fn published_validator(schema: &str) -> jsonschema::Validator {
    let common: serde_json::Value = serde_json::from_str(COMMON).expect("common schema");
    let identity = common["$id"].as_str().expect("common id").to_owned();
    let registry = Registry::new()
        .add(identity, Draft::Draft202012.create_resource(common))
        .expect("resource")
        .prepare()
        .expect("schema registry");
    jsonschema::draft202012::options()
        .with_registry(&registry)
        .build(&serde_json::from_str(schema).expect("published schema"))
        .expect("schema validator")
}

fn manifest_validator() -> jsonschema::Validator {
    published_validator(OUTPUT_MANIFEST)
}

fn target_contracts() -> Vec<serde_json::Value> {
    serde_json::from_str(include_str!(
        "../../../fixtures/semantic/v1/positive/target-contracts.json"
    ))
    .expect("published target contracts")
}

#[test]
#[trace("FR-024-AC-8", "FR-063-AC-11", "TC-2494")]
fn target_contracts_accept_only_the_approved_source_license() {
    let contracts = target_contracts();
    let validator = published_validator(TARGET_CONTRACT);
    for contract in &contracts {
        let target = &contract["target"];
        assert_eq!(
            contract["customSourceLicense"], "AGPL-3.0-or-later",
            "{target}"
        );
        validator.validate(contract).unwrap_or_else(|error| {
            panic!("{target}: {error}");
        });
        let mut old = contract.clone();
        old["customSourceLicense"] = "AGPL-3.0-only".into();
        let error = validator
            .validate(&old)
            .expect_err("the former expression must fail validation");
        assert_eq!(
            error.instance_path().as_str(),
            "/customSourceLicense",
            "{target}"
        );
    }
    for embedded in [
        include_str!("../data/targets/typescript.json"),
        include_str!("../data/targets/json-schema.json"),
    ] {
        let declaration: serde_json::Value = serde_json::from_str(embedded).unwrap();
        let target = &declaration["target"];
        let published = contracts
            .iter()
            .find(|contract| &contract["target"] == target)
            .expect("the declaration has a published target contract");
        assert_eq!(&declaration, published, "{target}");
    }
}

#[test]
#[trace("FR-024-AC-9", "TC-2493")]
fn generated_package_manifests_agree_with_the_target_contract() {
    use std::{fs, process::Command};

    let scratch = tempfile::tempdir().expect("generation scratch");
    let input = scratch.path().join("ir.json");
    let bundle: serde_json::Value =
        serde_json::from_str(include_str!("../../../conformance/bases/minimal-2-0.json"))
            .expect("valid conformance base");
    fs::write(&input, bundle["ir"].to_string()).expect("write valid IR");

    for (target, file) in [("rust", "Cargo.toml"), ("typescript", "package.json")] {
        let contract = target_contracts()
            .into_iter()
            .find(|contract| contract["target"] == target)
            .expect("published target contract");
        let declared_license = contract["customSourceLicense"]
            .as_str()
            .expect("declared source license");
        let out = scratch.path().join(target);
        let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .args(["generate", "--target", target, "--ir"])
            .arg(&input)
            .arg("--out-root")
            .arg(&out)
            .output()
            .expect("run native package generation");
        assert!(result.status.success(), "{target}: {result:?}");
        let manifest = fs::read_to_string(out.join(file)).expect("generated manifest");
        let license = if target == "rust" {
            manifest
                .lines()
                .find_map(|line| line.strip_prefix("license = \"")?.strip_suffix('"'))
                .expect("Cargo package license")
                .to_owned()
        } else {
            let data: serde_json::Value = serde_json::from_str(&manifest).unwrap();
            data["license"]
                .as_str()
                .expect("npm package license")
                .to_owned()
        };
        assert_eq!(license, declared_license, "{target}/{file}");
        assert_eq!(
            fs::read(out.join("LICENSE")).expect("emitted license text"),
            include_bytes!("../../../LICENSE")
        );
        if target == "rust" {
            assert!(fs::read_to_string(out.join("README.md"))
                .unwrap()
                .contains(declared_license));
        } else {
            for name in [
                "index.ts",
                "types.ts",
                "validators.ts",
                "errors.ts",
                "identity.ts",
            ] {
                let source = fs::read_to_string(out.join(name)).unwrap();
                assert!(
                    source.starts_with(&format!(
                        "/**\n * SPDX-License-Identifier: {declared_license}\n"
                    )),
                    "{name}"
                );
            }
        }
    }
}

#[test]
#[trace("NFR-029-AC-9", "FR-024-AC-9", "FR-088-AC-15", "TC-2493")]
fn generated_python_readmes_agree_with_the_target_contract() {
    use std::{fs, path::Path};

    let schema: serde_json::Value =
        serde_json::from_str(TARGET_CONTRACT).expect("published target-contract schema");
    let expected = schema["properties"]["customSourceLicense"]["const"]
        .as_str()
        .expect("the published source license");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let index: serde_json::Value = serde_json::from_str(include_str!(
        "../../../packages/semantic-kernel/json-schema/index.json"
    ))
    .unwrap();
    assert_eq!(index["license"], expected);
    assert_eq!(index["publication"]["published"], false);
    assert_eq!(index["publication"]["blockedBy"], "separate owner decision");
    assert_eq!(index["publication"]["historicalGate"], "agent-ix/quoin#290");
    for packages in [
        "python_backend/generated",
        "packages/semantic-kernel/python",
    ] {
        for profile in [
            "pydantic_v2_basemodel",
            "pydantic_v2_dataclass",
            "msgspec_struct",
        ] {
            let path = root.join(packages).join(profile).join("README.md");
            let readme = fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
            let declared = readme
                .lines()
                .find_map(|line| line.strip_prefix("The generated source is "))
                .and_then(|line| {
                    line.split_once(". ")
                        .map(|(license, _)| license)
                        .or_else(|| line.strip_suffix('.'))
                });
            assert_eq!(declared, Some(expected), "{}", path.display());
        }
    }
}

#[trace("FR-063-AC-1", "FR-063-AC-2", "FR-063-AC-19")]
#[test]
fn native_registry_matches_published_target_vocabulary() {
    let schema: serde_json::Value = serde_json::from_str(COMMON).expect("published common");
    let enum_values = schema["$defs"]["target"]["enum"]
        .as_array()
        .expect("target enum");
    let names: Vec<_> = Target::ALL
        .iter()
        .map(|target| target.registration().0)
        .collect();
    assert_eq!(
        enum_values
            .iter()
            .map(|value| value.as_str().expect("wire name"))
            .collect::<Vec<_>>(),
        names
    );
    for target in Target::ALL {
        let (name, owner) = target.registration();
        assert_eq!(name.parse(), Ok(target));
        assert!(owner.starts_with("agent-ix/filament-core-data#"));
        assert!(target.is_implemented());
    }
    assert!("spec-bundle".parse::<Target>().is_err());
}

#[trace(
    "FR-136-AC-2",
    "FR-136-AC-3",
    "FR-136-AC-4",
    "FR-136-AC-6",
    "FR-063-AC-23"
)]
#[test]
fn python_targets_receive_the_native_schema_bundle_through_one_effect() {
    let request = parse_request(&request());
    for (target, profile) in [
        (Target::PythonPydantic, "pydantic_v2_basemodel"),
        (Target::PythonDataclass, "pydantic_v2_dataclass"),
    ] {
        let mut calls = 0;
        let mut produce = |input: &Json| {
            calls += 1;
            assert_eq!(input.get("profileId").and_then(Json::as_str), Some(profile));
            assert!(input
                .get("documents")
                .unwrap()
                .get("ConfigRevision.json")
                .is_some());
            assert!(input.get("documents").unwrap().get("index.json").is_none());
            assert!(input.get("index").is_some());
            Ok(std::collections::BTreeMap::from([
                ("model/__init__.py".to_owned(), String::new()),
                (
                    "ConfigRevision.py".to_owned(),
                    "from __future__ import annotations\n\nclass ConfigRevision:\n    key: object\n    revision: object\n".to_owned(),
                ),
            ]))
        };
        let generation = generate_with_producer(
            target,
            &request,
            |text, _| text.to_owned(),
            Some(&mut produce),
        )
        .unwrap();
        assert_eq!(
            generation.state,
            State::Success,
            "{:?}",
            generation.diagnostics
        );
        assert_eq!(generation.files[0].media_type, "text/x-python");
        assert_eq!(
            generation.files[0].semantic_identities,
            ["ix://agent-ix/config-service"]
        );
        assert_eq!(calls, 1);
        let manifest = generation.manifest_json().unwrap();
        assert!(manifest_validator().is_valid(&serde_json::from_str(&manifest).unwrap()));
        let unavailable = generate_target(target, &request, |text, _| text.to_owned()).unwrap();
        assert_eq!(unavailable.state, State::Unavailable);
        assert!(unavailable.files.is_empty());
    }
}

#[trace(
    "FR-063-AC-5",
    "FR-063-AC-7",
    "FR-063-AC-20",
    "FR-063-AC-23",
    "FR-138-AC-1"
)]
#[test]
fn native_sysml_target_preserves_manifest_bytes_and_calls_formatter() {
    let request = parse_request(&request());
    let direct = sysml::project(request.get("ir").expect("IR"))
        .file
        .expect("domain projection");
    let mut formats = 0;
    let generated = generate_target(Target::SysmlTextual, &request, |text, path| {
        formats += 1;
        assert_eq!(path, "model.sysml");
        assert_eq!(text, direct.text);
        text.to_uppercase()
    })
    .expect("generation");
    assert_eq!(formats, 1);
    assert_eq!(generated.state, State::Success);
    assert_eq!(generated.files.len(), 1);
    assert_eq!(generated.files[0].text, direct.text.to_uppercase());
    let encoded = generated.manifest_json().expect("manifest JSON");
    assert_eq!(encoded, EXPECTED_MANIFEST);
    assert!(manifest_validator().is_valid(&serde_json::from_str(&encoded).expect("manifest")));
}

#[trace(
    "FR-063-AC-3",
    "FR-063-AC-4",
    "FR-063-AC-5",
    "FR-063-AC-10",
    "FR-063-AC-23",
    "FR-068-AC-27"
)]
#[test]
fn native_target_refusals_pass_the_manifest_schema_and_emit_nothing() {
    let validator = manifest_validator();
    let valid = request();

    let mut invalid = valid.clone();
    invalid
        .as_object_mut()
        .expect("request object")
        .remove("profile");
    let mut missing_ir = valid.clone();
    missing_ir.as_object_mut().unwrap().remove("ir");
    let mut invalid_mappings = valid.clone();
    invalid_mappings["mappings"] = serde_json::json!([null]);
    let mut old_version = valid.clone();
    old_version["ir"]["contractVersion"] = "1.0.0".into();
    let mut unsupported = valid.clone();
    unsupported["ir"]["types"][2]["abstract"] = true.into();
    let mut exhausted = valid.clone();
    exhausted["limits"]["maxNodes"] = 1.into();

    for (request, target, state, pointer, code) in [
        (
            &invalid,
            Target::Rust,
            State::Invalid,
            "/profile",
            "agent-ix.compiler.INVALID_REQUEST",
        ),
        (
            &missing_ir,
            Target::Rust,
            State::Invalid,
            "/ir",
            "agent-ix.compiler.INVALID_REQUEST",
        ),
        (
            &invalid_mappings,
            Target::TypeScript,
            State::Invalid,
            "/mappings/0",
            "agent-ix.compiler.INVALID_REQUEST",
        ),
        (
            &old_version,
            Target::SysmlTextual,
            State::Invalid,
            "/ir/contractVersion",
            "agent-ix.compiler.UNKNOWN_CONTRACT_VERSION",
        ),
        (
            &exhausted,
            Target::TypeScript,
            State::Invalid,
            "/ir",
            "agent-ix.compiler.LIMIT_MAX_NODES",
        ),
        (
            &unsupported,
            Target::SysmlTextual,
            State::Unsupported,
            "/types/2",
            "agent-ix.sysml-target.UNSUPPORTED_CONSTRUCT",
        ),
    ] {
        let generated = generate_target(target, &parse_request(request), |_, _| {
            panic!("a refused file cannot format")
        })
        .expect("generation");
        assert_eq!(generated.state, state, "{:?}", generated.diagnostics);
        assert!(generated.files.is_empty());
        let finding = generated
            .diagnostics
            .iter()
            .find(|entry| entry.pointer == pointer)
            .expect("located finding");
        assert_eq!(finding.code, code);
        assert!(finding.blocking);
        let encoded = generated.manifest_json().expect("manifest JSON");
        assert!(
            validator
                .is_valid(&serde_json::from_str::<serde_json::Value>(&encoded).expect("manifest")),
            "{encoded}"
        );
    }
}

#[trace("FR-050-AC-17", "FR-071-AC-4")]
#[test]
fn native_generate_keeps_the_readers_located_ir_schema_refusal() {
    use std::{fs, process::Command};

    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("ir.json");
    let existing = scratch.path().join("existing");
    let absent = scratch.path().join("absent");
    fs::create_dir(&existing).unwrap();
    fs::write(existing.join("KEEP"), b"existing artifact").unwrap();

    let mut bundle: serde_json::Value =
        serde_json::from_str(include_str!("../../../conformance/bases/minimal-2-0.json")).unwrap();
    let field = &mut bundle["ir"]["types"][1]["fields"][0];
    let locus = field["origin"]["source"].clone();
    assert!(field.as_object_mut().unwrap().remove("nullable").is_some());
    fs::write(&input, serde_json::to_vec(&bundle["ir"]).unwrap()).unwrap();
    let mut request = request();
    request["ir"] = bundle["ir"].take();
    let request = parse_request(&request);
    let validator = manifest_validator();
    const CODE: &str = "agent-ix.semantic-ir.SCHEMA_VIOLATION";

    for (target, key) in [(Target::Rust, "rust"), (Target::TypeScript, "typescript")] {
        let generation = generate_target(target, &request, |_, _| {
            panic!("a refused file cannot format")
        })
        .unwrap();
        assert_eq!(generation.state, State::Invalid);
        assert!(generation.files.is_empty());
        let [issue] = generation.diagnostics.as_slice() else {
            panic!("{target:?}: {:?}", generation.diagnostics);
        };
        assert_eq!(issue.code, CODE);
        assert_eq!(issue.pointer, "/ir/types/1/fields/0");

        for output in [&existing, &absent] {
            let refused = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
                .env_clear()
                .current_dir(scratch.path())
                .args(["generate", "--target", key, "--ir"])
                .arg(&input)
                .arg("--out-root")
                .arg(output)
                .output()
                .unwrap();
            assert_eq!(refused.status.code(), Some(1), "{refused:?}");
            let manifest: serde_json::Value = serde_json::from_slice(&refused.stdout).unwrap();
            assert!(validator.is_valid(&manifest), "{manifest}");
            assert_eq!(manifest["state"], "invalid");
            assert_eq!(manifest["files"], serde_json::json!([]));
            let [issue] = manifest["diagnostics"].as_array().unwrap().as_slice() else {
                panic!("{manifest}");
            };
            assert_eq!(issue["code"], CODE);
            assert_eq!(issue["locus"], locus);
            assert_eq!(issue["blocking"], true);
            assert!(String::from_utf8_lossy(&refused.stderr)
                .contains(&format!("{CODE} model/leaf.tsp:2:1")));
        }
    }
    assert!(!absent.exists());
    assert_eq!(fs::read_dir(&existing).unwrap().count(), 1);
    assert_eq!(
        fs::read(existing.join("KEEP")).unwrap(),
        b"existing artifact"
    );
}

#[trace("FR-063-AC-7")]
#[test]
fn native_target_uses_package_identity_when_no_types_are_rendered() {
    let mut request = request();
    request["ir"]["types"]
        .as_array_mut()
        .expect("IR types")
        .truncate(2);
    let native = parse_request(&request);
    let generation = generate_target(Target::SysmlTextual, &native, |text, _| text.to_owned())
        .expect("generation");
    assert_eq!(
        generation.state,
        State::Success,
        "{:?}",
        generation.diagnostics
    );
    assert_eq!(
        generation.files[0].semantic_identities,
        ["ix://agent-ix/config-service"]
    );
    let manifest = parse(&generation.manifest_json().expect("manifest JSON")).expect("manifest");
    let as_json = serde_json::from_str(&to_document_string(&manifest)).expect("manifest value");
    assert!(manifest_validator().is_valid(&as_json));
}

#[trace(
    "FR-056-AC-6",
    "FR-056-AC-14",
    "FR-063-AC-23",
    "FR-071-AC-5",
    "FR-057-AC-10"
)]
#[test]
fn native_rust_cli_writes_manifest_and_preserves_output_on_backend_refusal() {
    use std::{collections::BTreeMap, fs, path::Path, process::Command};

    fn contents(root: &Path, at: &Path, output: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                contents(root, &path, output);
            } else {
                output.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .to_owned(),
                    fs::read(path).unwrap(),
                );
            }
        }
    }

    let scratch = tempfile::tempdir().unwrap();
    let input = scratch.path().join("ir.json");
    let output = scratch.path().join("crate");
    let manifest = scratch.path().join("manifest.json");
    let mut bundle: serde_json::Value =
        serde_json::from_str(include_str!("../../../conformance/bases/minimal-2-0.json")).unwrap();
    let invoke = |path: &Path| {
        Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .env_clear()
            .current_dir(scratch.path())
            .args(["generate", "--target", "rust", "--ir"])
            .arg(&input)
            .arg("--out-root")
            .arg(path)
            .arg("--manifest")
            .arg(&manifest)
            .output()
            .unwrap()
    };
    let write_input = |bundle: &serde_json::Value| {
        fs::write(&input, serde_json::to_vec(&bundle["ir"]).unwrap()).unwrap();
    };
    write_input(&bundle);
    let generated = invoke(&output);
    assert_eq!(generated.status.code(), Some(0), "{generated:?}");
    let encoded = fs::read(&manifest).unwrap();
    let manifest_value: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(manifest_value["state"], "success");
    assert_eq!(
        manifest_value["backend"],
        "ix://agent-ix/filament-core-data/rust-backend"
    );
    assert!(manifest_validator().is_valid(&manifest_value));

    let mut emitted = BTreeMap::new();
    contents(&output, &output, &mut emitted);
    let files = manifest_value["files"].as_array().unwrap();
    let paths: Vec<_> = files
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert!(emitted.keys().map(String::as_str).eq(paths));
    let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/fixtures/rust-serde/goldens/minimal-2-0");
    for entry in files {
        let path = entry["path"].as_str().unwrap();
        assert_eq!(
            emitted[path],
            fs::read(golden.join(path)).unwrap(),
            "{path}"
        );
        match path {
            "Cargo.toml" => assert_eq!(entry["mediaType"], "application/toml"),
            "README.md" => assert_eq!(entry["mediaType"], "text/markdown"),
            "LICENSE" => assert_eq!(entry["mediaType"], "text/plain"),
            _ => assert_eq!(entry["mediaType"], "text/x-rust"),
        }
        let identity = match path {
            "src/types/leaf.rs" => "ix://agent-ix/conformance/Leaf",
            "src/types/text.rs" => "ix://agent-ix/conformance/Text",
            _ => "ix://agent-ix/conformance",
        };
        assert_eq!(entry["semanticIdentities"], serde_json::json!([identity]));
    }

    let types = bundle["ir"]["types"].as_array_mut().unwrap();
    let text = types
        .iter_mut()
        .find(|node| node["displayName"] == "Text")
        .unwrap();
    let origin = text["origin"].clone();
    text["constraints"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "identity": "ix://agent-ix/conformance/constraint/unsupported-format",
            "keyword": "format",
            "appliesTo": "ix://agent-ix/conformance/Text",
            "operands": {"name": "agent-ix:plain-text"},
            "diagnosticCode": "agent-ix.conformance.UNKNOWN_FORMAT",
            "origin": origin,
        }));
    write_input(&bundle);
    let absent = scratch.path().join("absent");
    for path in [&output, &absent] {
        let refused = invoke(path);
        assert_eq!(refused.status.code(), Some(1), "{refused:?}");
        let refused_manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(&manifest).unwrap()).unwrap();
        assert!(manifest_validator().is_valid(&refused_manifest));
        assert_eq!(refused_manifest["state"], "unsupported");
        assert_eq!(
            refused_manifest["diagnostics"][0]["code"],
            "agent-ix.rust-backend.UNKNOWN_FORMAT"
        );
        assert_eq!(refused_manifest["files"], serde_json::json!([]));
    }
    assert!(!absent.exists());
    let mut unchanged = BTreeMap::new();
    contents(&output, &output, &mut unchanged);
    assert_eq!(emitted, unchanged);
}

#[trace("TC-683", "FR-057-AC-7")]
#[test]
fn python_benchmarks_preserve_single_line_path_patterns() {
    use agent_ix_semantic_schema::COMPILER_REQUEST;
    let generated =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python_backend/generated");
    for (schema, pointer, module, field) in [
        (
            COMMON,
            "/$defs/sourceLocus/properties/path",
            "common",
            "path",
        ),
        (
            COMPILER_REQUEST,
            "/properties/outputRoot",
            "compiler_request",
            "outputRoot",
        ),
        (
            OUTPUT_MANIFEST,
            "/properties/files/items/properties/path",
            "output_manifest",
            "path",
        ),
    ] {
        let document: serde_json::Value = serde_json::from_str(schema).unwrap();
        let property = document.pointer(pointer).expect("published path property");
        let pattern = property["pattern"].as_str().expect("published pattern");
        let literal = format!("pattern='{}'", pattern.replace('\\', "\\\\"));
        for profile in [
            "msgspec_struct",
            "pydantic_v2_basemodel",
            "pydantic_v2_dataclass",
        ] {
            let file = generated.join(profile).join(format!("{module}_schema.py"));
            let source = std::fs::read_to_string(&file).unwrap();
            let annotation = source
                .split_once(&format!("    {field}: Annotated["))
                .and_then(|(_, tail)| tail.split_once("\n    ]"))
                .unwrap_or_else(|| panic!("missing {field} in {}", file.display()))
                .0;
            assert!(annotation.contains(&literal), "{} {field}", file.display());
        }
        let validator = jsonschema::draft202012::options().build(property).unwrap();
        for separator in ['\n', '\r', '\u{2028}', '\u{2029}'] {
            let path = format!("dir{separator}/file");
            assert!(
                !validator.is_valid(&serde_json::json!(path)),
                "{module}: {path:?}"
            );
        }
        for path in ["東京/café", "dir\t/file"] {
            assert!(
                validator.is_valid(&serde_json::json!(path)),
                "{module}: {path:?}"
            );
        }
    }
}

/// The targets this compiler renders.
fn implemented() -> impl Iterator<Item = Target> {
    Target::ALL
        .into_iter()
        .filter(|target| target.is_implemented())
}

#[trace("FR-196-AC-3")]
#[test]
fn an_unknown_key_of_the_c99_bounds_writes_no_file() {
    let mut request = request();
    request["backend"]["options"]["c99Bounds"] = serde_json::json!({ "characters": 8 });
    let result = generate_target(Target::C99, &parse_request(&request), |_, _| {
        panic!("unexpected output")
    })
    .unwrap();
    assert_eq!(result.state, State::Invalid);
    assert!(result.files.is_empty());
    assert_eq!(result.diagnostics[0].code, "agent-ix.c99.INVALID_BOUNDS");
}
