use super::*;
use ix_trace_rs::trace;

use jsonschema::{Draft, Registry};
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
const TARGETS: [(&str, &str); 4] = [
    ("rust", "rust"),
    ("typescript", "typescript"),
    ("python-pydantic-v2", "pydantic"),
    ("python-dataclass", "dataclass"),
];
const CONSUMER_LOCK: &str = include_str!("Cargo.lock.in");
/// Commit whose tree holds the semantic-core 0.4.4 schemas that Process refers to.
const CORE_044_REVISION: &str = "0c557b802b2eac3448c275d1c6f6fd903f6da75f";

fn core_044_schemas(workspace: &Path, destination: &Path) {
    let git = || {
        let mut command = Command::new("git");
        command
            .args(["--no-replace-objects", "--no-lazy-fetch", "-C"])
            .arg(workspace);
        command
    };
    let directory = format!("{CORE_044_REVISION}:packages/semantic-core/generated/json-schema");
    let listing =
        String::from_utf8(output(git().args(["ls-tree", "--name-only", &directory]))).unwrap();
    fs::create_dir_all(destination).unwrap();
    for name in listing.lines().filter(|name| name.ends_with(".json")) {
        let blob = output(git().arg("show").arg(format!("{directory}/{name}")));
        fs::write(destination.join(name), blob).unwrap();
    }
    assert_eq!(
        read(&destination.join("FieldDecl.json"))["$id"],
        "https://schemas.agent-ix.org/semantic-core/0.4.4/FieldDecl.json"
    );
}

fn output(command: &mut Command) -> Vec<u8> {
    let result = command.output().unwrap();
    assert!(
        result.status.success(),
        "{command:?}\n{}\n{}",
        String::from_utf8_lossy(&result.stderr),
        String::from_utf8_lossy(&result.stdout)
    );
    result.stdout
}
fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

#[derive(Clone, Copy)]
struct BusinessSamples<'a> {
    records: &'a Value,
    objects: usize,
}

#[derive(Clone, Copy)]
enum Samples<'a> {
    Business(BusinessSamples<'a>),
    Process { examples: &'a Path },
}

fn expected(
    module: &str,
    root: &Path,
    deps: &[PathBuf],
    samples: Samples<'_>,
) -> BTreeMap<(String, String), Value> {
    let manifest: Value =
        yaml_serde::from_str(&fs::read_to_string(root.join("manifest.yaml")).unwrap()).unwrap();
    let mut registry = Registry::new();
    for dir in deps.iter().chain([&root.join("schemas")]) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|x| x == "json") {
                let data = read(&path);
                if let Some(id) = data["$id"].as_str().map(str::to_owned) {
                    registry = registry
                        .add(id, Draft::Draft202012.create_resource(data))
                        .unwrap();
                }
            }
        }
    }
    let registry = registry.prepare().unwrap();
    let mut records = BTreeMap::new();
    for key in ["artifact_types", "object_types"] {
        let entries = manifest[key]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        assert_eq!(
            entries.len(),
            match (samples, key) {
                (Samples::Business(_), "artifact_types") => 0,
                (Samples::Business(business), _) => business.objects,
                (Samples::Process { .. }, "artifact_types") => 18,
                (Samples::Process { .. }, _) => 1,
            },
            "{module} {key} count"
        );
        for entry in entries {
            let name = entry["name"].as_str().unwrap();
            let record = match (samples, key) {
                (Samples::Business(business), _) => business.records[name].clone(),
                (Samples::Process { examples }, "artifact_types") => {
                    read(&examples.join(format!("{name}.record.json")))
                }
                (Samples::Process { .. }, _) => {
                    json!({"code":"ISO 9001","description":"Quality management systems"})
                }
            };
            let schema = if let Some(file) = entry["data_schema"]["schema"].as_str() {
                read(&root.join(file))
            } else {
                assert_eq!(name, "standard");
                assert_eq!(
                    entry.pointer("/body_extraction/yield_pattern/match/code/required"),
                    Some(&json!(true))
                );
                json!({"type":"object","required":["code"],"properties":{"code":{"type":"string"},"description":{"type":"string"}}})
            };
            let validator = jsonschema::draft202012::options()
                .with_registry(&registry)
                .build(&schema)
                .unwrap();
            validator
                .validate(&record)
                .unwrap_or_else(|e| panic!("{module} {key} {name}: {e}"));
            let mut case = json!({"module":module,"record":record});
            if let Some(required) = schema["required"][0].as_str() {
                let mut bad = record.clone();
                bad.as_object_mut().unwrap().remove(required).unwrap();
                assert!(!validator.is_valid(&bad));
                case["invalid"] = bad;
            }
            if name == "RoleSpec" {
                let mut bad = record.clone();
                bad["evaluations"][0]["comparator"] = json!("??");
                assert!(!validator.is_valid(&bad));
                case["symbol"] = bad;
            }
            assert!(records.insert((key.into(), name.into()), case).is_none());
        }
    }
    records
}

fn cases(
    module: &str,
    target: &str,
    declarations: &Value,
    fixtures: &BTreeMap<(String, String), Value>,
) -> Result<Vec<Value>, String> {
    let mut seen = BTreeSet::new();
    let mut result = Vec::new();
    for (key, bindings) in declarations["bindings"].as_object().unwrap() {
        for (entry, binding) in bindings.as_object().unwrap() {
            let error = format!("{module} {key} {entry} {target}");
            let mut case = fixtures
                .get(&(key.clone(), entry.clone()))
                .ok_or_else(|| error.clone())?
                .clone();
            let export = if target == "rust" {
                &declarations["rust_names"][binding.as_str().ok_or_else(|| error.clone())?]
            } else {
                binding
            };
            let native_name = export
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| error.clone())?;
            let valid = declarations["ir"]["types"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|d| {
                    d["displayName"] == *binding
                        && d["kind"] == "record"
                        && d["fields"].as_array().is_some_and(|f| !f.is_empty())
                })
                .count()
                == 1;
            if !valid || !seen.insert(native_name) || !case["record"].is_object() {
                return Err(error);
            }
            case["name"] = binding.clone();
            if target == "rust" {
                case["rust"] = export.clone();
            }
            result.push(case);
        }
    }
    for (key, entry) in fixtures.keys() {
        if declarations["bindings"][key][entry].is_null() {
            return Err(format!("{module} {key} {entry} {target}"));
        }
    }
    Ok(result)
}

#[trace("TC-1964", "FR-155-AC-7")]
#[test]
fn incomplete_coverage_fails_at_affected_binding() {
    let fixtures = BTreeMap::from([(
        ("object_types".into(), "item".into()),
        json!({"record":{"x":1}}),
    )]);
    let good = json!({"bindings":{"object_types":{"item":"Item"}},"rust_names":{"Item":"Item"},"ir":{"types":[{"kind":"record","displayName":"Item","fields":[{"name":"x"}]}]}});
    for (target, _) in TARGETS {
        let check = |d: &Value, f: &BTreeMap<_, _>| cases("sample", target, d, f).unwrap_err();
        let label = format!("sample object_types item {target}");
        assert_eq!(cases("sample", target, &good, &fixtures).unwrap().len(), 1);
        assert_eq!(check(&good, &BTreeMap::new()), label);
        let mut changed = good.clone();
        changed["bindings"]["object_types"] = json!({});
        assert_eq!(check(&changed, &fixtures), label);
        changed = good.clone();
        changed["ir"]["types"][0]["kind"] = json!("any");
        assert_eq!(check(&changed, &fixtures), label);
        changed["ir"]["types"] = json!([]);
        assert_eq!(check(&changed, &fixtures), label);
        if target == "rust" {
            changed = good.clone();
            changed.as_object_mut().unwrap().remove("rust_names");
            assert_eq!(check(&changed, &fixtures), label);
            changed["rust_names"] = json!({"Item":""});
            assert_eq!(check(&changed, &fixtures), label);
        }
        let mut duplicate = fixtures.clone();
        duplicate.insert(
            ("object_types".into(), "alias".into()),
            json!({"record":{"x":1}}),
        );
        changed = good.clone();
        changed["bindings"]["object_types"]["alias"] = json!("Item");
        if target == "rust" {
            changed["bindings"]["object_types"]["alias"] = json!("Alternate");
            changed["rust_names"]["Alternate"] = json!("Item");
            changed["ir"]["types"]
                .as_array_mut()
                .unwrap()
                .push(json!({"kind":"record","displayName":"Alternate","fields":[{"name":"x"}]}));
        }
        assert_eq!(check(&changed, &duplicate), label);
    }
}

#[trace(
    "TC-1962",
    "TC-1963",
    "FR-155-AC-1",
    "FR-155-AC-2",
    "FR-155-AC-4",
    "FR-155-AC-5",
    "FR-155-AC-6",
    "FR-055-AC-2"
)]
#[test]
fn native_module_qualification() {
    let business = input_path("PLAT62_BUSINESS");
    let process = input_path("PLAT62_PROCESS");
    let sources = Sources {
        business_typespec: business.join("../typespec/main.tsp"),
        process_examples: process.join("examples"),
        business,
        process,
    };
    let records = serde_json::from_str(include_str!("business.json")).unwrap();
    qualify(
        &sources,
        BusinessSamples {
            records: &records,
            objects: 13,
        },
        32,
        CONSUMER_LOCK,
    );
}

#[trace(
    "TC-1962",
    "TC-1963",
    "FR-155-AC-2",
    "FR-155-AC-4",
    "FR-155-AC-5",
    "FR-155-AC-6"
)]
#[test]
fn published_native_module_qualification() {
    let sources = Sources {
        business: input_path("PLAT2235_BUSINESS"),
        business_typespec: input_path("PLAT2235_BUSINESS_TYPESPEC"),
        process: input_path("PLAT2235_PROCESS"),
        process_examples: input_path("PLAT2235_PROCESS_EXAMPLES"),
    };
    for (root, name, version) in [
        (
            &sources.business,
            "@agent-ix/spec-objects-business",
            "0.15.0",
        ),
        (
            &sources.process,
            "@agent-ix/spec-artifacts-process",
            "0.42.0",
        ),
    ] {
        let package = read(&root.join("package.json"));
        assert_eq!(package["name"], name);
        assert_eq!(package["version"], version, "{name}");
    }
    let mut records: Value = serde_json::from_str(include_str!("business.json")).unwrap();
    records["schedule"] = business_schedule();
    let historical_business = r#"[[package]]
name = "agent-ix-spec-objects-business"
version = "0.10.0"
dependencies = [
 "serde",
]"#;
    assert_eq!(CONSUMER_LOCK.matches(historical_business).count(), 1);
    let published_business = historical_business.replace("0.10.0", "0.12.0");
    let lock = CONSUMER_LOCK.replace(historical_business, &published_business);
    qualify(
        &sources,
        BusinessSamples {
            records: &records,
            objects: 14,
        },
        33,
        &lock,
    );
}

fn business_schedule() -> Value {
    let extraction = read(&input_path("PLAT2235_BUSINESS_SCHEDULE"));
    assert_eq!(extraction["engine"]["cli"], "0.57.0");
    assert_eq!(extraction["engine"]["engine"], "0.69.0");
    let records = extraction["extraction"]["records"]
        .as_array()
        .expect("Business Schedule extraction records");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0]["id"], "schedule_001");
    assert_eq!(records[0]["type"], "schedule");
    let semantic = &extraction["semantic"];
    assert_eq!(semantic["package"], "agent-ix/spec-objects-business");
    assert_eq!(semantic["diagnostics"], json!([]));
    assert!(semantic["recordSources"]
        .as_array()
        .expect("Business Schedule record sources")
        .iter()
        .any(|source| source["key"] == "time_basis"
            && source["sourceSpan"]["path"] == "spec/schedule.md"
            && source["sourceSpan"]["sourceIdentity"]
                == "ix://agent-ix/spec-objects-business/spec"));
    let record = &semantic["record"];
    assert_eq!(record["time_basis"], "local-recurrence");
    record.clone()
}

struct Sources {
    business: PathBuf,
    business_typespec: PathBuf,
    process: PathBuf,
    process_examples: PathBuf,
}

fn input_path(name: &str) -> PathBuf {
    PathBuf::from(env::var_os(name).unwrap_or_else(|| panic!("missing {name}")))
}

fn qualify(
    sources: &Sources,
    business: BusinessSamples<'_>,
    expected_inventory: usize,
    consumer_lock: &str,
) {
    let root = tempfile::tempdir().unwrap();
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let packaged = workspace.join("packages/semantic-core");
    let core_044 = root.path().join("core-0.4.4");
    core_044_schemas(&workspace, &core_044);
    let core = input_path("PLAT62_CORE");
    assert_eq!(read(&core.join("package.json"))["version"], "0.4.5");
    let mut inventory = Vec::new();
    for (module, input, samples) in [
        ("business", &sources.business, Samples::Business(business)),
        (
            "process",
            &sources.process,
            Samples::Process {
                examples: &sources.process_examples,
            },
        ),
    ] {
        let mut deps = vec![core_044.clone()];
        if module == "business" {
            deps.extend([
                packaged.join("relation-carrier/generated/json-schema"),
                core.join("generated/json-schema"),
            ]);
        }
        let fixtures = expected(module, input, &deps, samples);
        let lower = || Command::new(env!("CARGO_BIN_EXE_module-declarations"));
        let package = output(lower().arg(input).args(&deps));
        if module == "business" {
            let typespec = |name: &str| {
                let mut cmd = lower();
                cmd.current_dir(root.path())
                    .env("FCD_MODULE_RUNTIME", &workspace)
                    .arg(input)
                    .arg("--typespec")
                    .arg(&sources.business_typespec)
                    .arg(core.join("main.tsp"))
                    .arg(name)
                    .args(&deps);
                cmd
            };
            assert!(
                output(&mut typespec("AgentIx.SpecObjects.Business")) == package,
                "Business frontends produced different declarations"
            );
            let missing = typespec("AgentIx.SpecObjects.Business")
                .env_remove("FCD_MODULE_RUNTIME")
                .output()
                .unwrap();
            assert!(
                !missing.status.success()
                    && missing.stdout.is_empty()
                    && String::from_utf8_lossy(&missing.stderr).contains("FCD_MODULE_RUNTIME")
            );
            let refusal = typespec("AgentIx.Other").output().unwrap();
            assert!(
                !refusal.status.success()
                    && refusal.stdout.is_empty()
                    && String::from_utf8_lossy(&refusal.stderr)
                        .contains("missing module namespace")
            );
        }
        let declarations: Value = serde_json::from_slice(&package).unwrap();
        if module == "business" {
            assert_eq!(
                declarations["providers"]["Core0V4V5FieldDecl"],
                "https://schemas.agent-ix.org/semantic-core/0.4.5/FieldDecl.json"
            );
        } else {
            assert_eq!(
                declarations["bindings"]["artifact_types"]["Standard"],
                "ArtifactStandard"
            );
            assert_eq!(
                declarations["bindings"]["object_types"]["standard"],
                "ObjectStandard"
            );
            assert_eq!(declarations["rust_names"]["ArtifactADR"], "ArtifactAdr");
        }
        let file = root.path().join(format!("{module}.json"));
        fs::write(&file, declarations["ir"].to_string()).unwrap();
        for (target, dir) in TARGETS {
            let validated = cases(module, target, &declarations, &fixtures).unwrap();
            if target == "rust" {
                inventory.extend(validated);
            }
            output(
                Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
                    .args(["generate", "--ir"])
                    .arg(&file)
                    .arg("--out-root")
                    .arg(root.path().join(module).join(dir))
                    .args(["--target", target]),
            );
        }
    }
    assert_eq!(inventory.len(), expected_inventory);
    consumers(root.path(), &workspace, &inventory, consumer_lock);
}

fn consumers(root: &Path, workspace: &Path, inventory: &[Value], lock: &str) {
    let mut ts = String::from(include_str!("consumer.ts.in"));
    let mut dispatch = String::new();
    for case in inventory {
        let module = case["module"].as_str().unwrap();
        let name = case["name"].as_str().unwrap();
        let rust = case["rust"].as_str().unwrap();
        dispatch.push_str(&format!(
            "({module:?},{name:?})=>check::<{module}::{rust}>(module,name,record,invalid),\n"
        ));
        ts.push_str(&format!(
            "check<{module}.{name}>({module}.validate{name},JSON.parse({:?}));\n",
            case.to_string()
        ));
    }
    fs::write(root.join("check.ts"), ts).unwrap();
    fs::write(root.join("package.json"), r#"{"type":"module"}"#).unwrap();
    output(
        Command::new(workspace.join("node_modules/.bin/tsc"))
            .args([
                "--strict", "--target", "es2022", "--module", "NodeNext", "--outDir", "out",
                "check.ts",
            ])
            .current_dir(root),
    );
    let lines = String::from_utf8(output(
        Command::new("node").arg("out/check.js").current_dir(root),
    ))
    .unwrap();
    assert_eq!(lines.lines().count(), inventory.len());
    for (line, case) in lines.lines().zip(inventory) {
        assert_eq!(
            serde_json::from_str::<Value>(line).unwrap(),
            case["record"],
            "typescript {}",
            case["name"]
        );
    }
    fs::create_dir(root.join("src")).unwrap();
    fs::write(
        root.join("src/main.rs"),
        include_str!("consumer.rs.in").replace("// GENERATED_DISPATCH", &dispatch),
    )
    .unwrap();
    fs::write(root.join("Cargo.toml"), include_str!("Cargo.toml.in")).unwrap();
    fs::write(root.join("Cargo.lock"), lock).unwrap();
    fs::write(
        root.join("cases.json"),
        serde_json::to_vec(inventory).unwrap(),
    )
    .unwrap();
    let build = output(
        Command::new(env!("CARGO"))
            .args([
                "build",
                "--offline",
                "--locked",
                "-j",
                "4",
                "--message-format=json",
                "--manifest-path",
            ])
            .arg(workspace.join("crates/module-dataclass/Cargo.toml")),
    );
    let library = String::from_utf8(build)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|event| {
            event["target"]["name"] == "module_dataclass" && event["reason"] == "compiler-artifact"
        })
        .unwrap();
    let path = library["filenames"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .find(|name| name.ends_with(env::consts::DLL_SUFFIX))
        .unwrap();
    fs::copy(
        path,
        root.join(if cfg!(windows) {
            "module_dataclass.pyd"
        } else {
            "module_dataclass.so"
        }),
    )
    .unwrap();
    let site =
        PathBuf::from(env::var_os("VIRTUAL_ENV").unwrap()).join("lib/python3.13/site-packages");
    output(
        Command::new(env!("CARGO"))
            .args(["run", "--offline", "--locked", "-j", "4", "--quiet"])
            .current_dir(root)
            .env("PYTHONPATH", site),
    );
}
