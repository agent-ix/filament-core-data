//! Qualifies the installed bridge with real generated native consumers.

#[path = "checked_hosts/consumers.rs"]
mod consumers;

use agent_ix_semantic_compiler::targets::{generate_with_producer, State, Target};
use agent_ix_semantic_ir::json::{parse, to_document_string, Json};
use checked_contracts::{host, Phase};
use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::Instant,
};

const POPULATION: &str = "ix://agent-ix/checked-contract-demo/workflows";
const OWNER: &str = "ix://agent-ix/checked-contract-demo/Workflow";

fn command_output(command: &mut Command) -> Output {
    command
        .output()
        .unwrap_or_else(|error| panic!("{command:?}: {error}"))
}

fn successful(command: &mut Command) -> Output {
    let output = command_output(command);
    assert!(
        output.status.success(),
        "{command:?}\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn write(path: &Path, data: &Value) {
    fs::write(path, serde_json::to_vec(data).unwrap()).unwrap();
}

fn native_artifacts(root: &Path, fixture: &Path) {
    let compiler = env!("CARGO_BIN_EXE_semantic-compiler");
    successful(
        Command::new(compiler)
            .args(["compile", "--dialect", "typespec", "--package"])
            .arg(fixture.join("fixture"))
            .args(["--entrypoint", "types/main.tsp", "--out"])
            .arg(root.join("authored.json"))
            .arg("--diagnostics")
            .arg(root.join("diagnostics.json")),
    );
    let mut ir = read(&root.join("authored.json"));
    located_companion_collision(ir.clone());
    let presence = ir["types"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["displayName"] == "Presence")
        .unwrap();
    // The TypeSpec frontend has no frame decorator. The generate seam accepts the frame.
    presence["operations"][0]["frame"] = json!({"modifies":[], "creates":[], "deletes":[]});
    write(&root.join("ir.json"), &ir);

    for (target, label, model) in [
        ("rust", "rs", "src/lib.rs"),
        ("typescript", "ts", "index.ts"),
        ("python-pydantic-v2", "py", "Workflow.py"),
        ("python-dataclass", "dc", "Workflow.py"),
    ] {
        let generate = |destination: &str, checked: bool| {
            let mut command = Command::new(compiler);
            command
                .args(["generate", "--target", target, "--ir"])
                .arg(root.join("ir.json"))
                .arg("--out-root")
                .arg(root.join(destination))
                .arg("--manifest")
                .arg(root.join(format!("{destination}.json")));
            if checked {
                command.arg("--checked-contracts");
            }
            let output = successful(&mut command);
            assert!(String::from_utf8_lossy(&output.stderr).contains("CONSTRUCT_MEMBER_UNENFORCED"));
        };
        let plain = format!("{label}_plain");
        generate(&plain, false);
        generate(label, true);
        let manifest = |name: &str| {
            read(&root.join(format!("{name}.json")))["files"]
                .as_array()
                .unwrap()
                .iter()
                .map(|entry| entry["path"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let defaults = manifest(&plain);
        let checks = manifest(label);
        assert!(defaults.contains(&model.to_owned()));
        assert!(defaults
            .iter()
            .all(|name| !name.starts_with("contracts/") && name != "checked_contracts.py"));
        for file in &defaults {
            if target == "typescript" && file == "package.json" {
                let mut checked = read(&root.join(label).join(file));
                let added = checked["exports"]
                    .as_object_mut()
                    .unwrap()
                    .remove("./contracts")
                    .unwrap();
                assert_eq!(added["types"], "./contracts/checked.ts");
                assert_eq!(checked, read(&root.join(&plain).join(file)));
                continue;
            }
            assert_eq!(
                fs::read(root.join(&plain).join(file)).unwrap(),
                fs::read(root.join(label).join(file)).unwrap(),
                "{target} {file}"
            );
        }
        assert!(
            checks.len() > defaults.len(),
            "{target} omitted its checked companion"
        );
    }
    let path = |profile: &str| root.join(profile).join("contracts/descriptor.json");
    let descriptor = fs::read(path("ts")).unwrap();
    assert_eq!(fs::read(path("py")).unwrap(), descriptor);
    assert_eq!(fs::read(path("dc")).unwrap(), descriptor);
    assert_eq!(
        read(&fixture.join("host-approval.json"))["descriptor_sha256"],
        host::digest(&descriptor)
    );
}

fn located_companion_collision(mut ir: Value) {
    let types = ir["types"].as_array_mut().unwrap();
    let (at, workflow) = types
        .iter_mut()
        .enumerate()
        .find(|(_, node)| node["identity"] == OWNER)
        .unwrap();
    let operations = workflow["operations"].as_array_mut().unwrap();
    operations[0]["name"] = json!("same-name");
    operations[1]["name"] = json!("same_name");
    let owner = operations[1]["identity"].clone();
    let origin = operations[1]["origin"]["source"].clone();
    let request = parse(&json!({
        "contractVersion":"1.0.0", "ir": ir, "mappings": [],
        "profile":{
            "contractVersion":"1.0.0","identity":"ix://agent-ix/filament-core-data/profile/python",
            "version":"1.0.0","authority":"semantic-source","editDirection":"read-only",
            "roundTrip":"one-way","unknownPolicy":"reject","allowedOmissions":[],
            "enrichment":false,"materializationLifetime":"durable"
        },
        "backend":{
            "identity":"ix://agent-ix/filament-core-data/backend/python","version":"0.1.0",
            "supportedIrVersions":["2.0.0"],"supportedFeatures":["record"],
            "options":{"checkedContracts":true}
        },
        "outputRoot":"generated/python",
        "limits":{"maxInputBytes":16777216,"maxDepth":128,"maxNodes":100000,
            "maxCollectionItems":10000,"maxDiagnostics":1000}
    }).to_string()).unwrap();
    let mut produce = |input: &Json| {
        let mut child = Command::new(python())
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .args(["-m", "python_backend.runner.seam"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(to_document_string(input).as_bytes())
            .unwrap();
        let result = child.wait_with_output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        let files: Value = serde_json::from_slice(&result.stdout).unwrap();
        Ok(serde_json::from_value(files["files"].clone()).unwrap())
    };
    let generated = generate_with_producer(
        Target::PythonPydantic,
        &request,
        |text, _| text.to_owned(),
        Some(&mut produce),
    )
    .unwrap();
    assert_eq!(
        generated.state,
        State::Unsupported,
        "{:?}",
        generated.diagnostics
    );
    assert!(generated.files.is_empty());
    let diagnostic = generated
        .diagnostics
        .iter()
        .find(|finding| finding.blocking)
        .unwrap();
    assert!(
        diagnostic
            .message
            .contains("duplicate checked Python operation same_name"),
        "{diagnostic:?}"
    );
    assert_eq!(diagnostic.pointer, format!("/ir/types/{at}/operations/1"));
    assert_eq!(diagnostic.owner, owner.as_str().unwrap());
    assert_eq!(
        serde_json::from_str::<Value>(&to_document_string(diagnostic.locus.as_ref().unwrap()))
            .unwrap(),
        origin
    );
}

fn cargo(root: &Path, command: &str) -> Command {
    let mut cargo = Command::new(env!("CARGO"));
    cargo
        .current_dir(root)
        .args([command, "--offline", "-j", "4"]);
    cargo
}

fn target() -> PathBuf {
    PathBuf::from(
        env::var_os("CARGO_TARGET_DIR").expect("set the worktree's private CARGO_TARGET_DIR"),
    )
}

fn consumer_runtime(root: &Path, fixture: &Path) -> Value {
    for name in [
        "compile.json",
        "program.fsl",
        "model.fsl",
        "approval.json",
        "host-approval.json",
    ] {
        fs::copy(fixture.join(name), root.join(name)).unwrap();
    }
    let fsl = fs::canonicalize(env::var_os("FSL").expect("set FSL to the pinned driver")).unwrap();
    let version = successful(Command::new(&fsl).arg("--version"));
    assert_eq!(
        String::from_utf8(version.stdout)
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "0.3.1",
            "FSL revision: b6d0ca0266dc885088d79e7fe696602ca6391b8c"
        ]
    );
    successful(Command::new(&fsl).current_dir(root).args([
        "compile",
        "compile.json",
        "--format",
        "json",
    ]));
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    successful(cargo(&workspace, "build").args([
        "--locked",
        "-p",
        "agent-ix-checked-contracts",
        "--bin",
        "checked-host",
    ]));
    let bridge = target().join("debug/checked-host");
    let wrong = root.join("wrong-driver");
    fs::write(
        root.join("fixture_driver.rs"),
        include_str!("checked_hosts/fixture_driver.rs.in"),
    )
    .unwrap();
    successful(
        Command::new(Path::new(env!("CARGO")).with_file_name("rustc"))
            .current_dir(root)
            .arg("fixture_driver.rs")
            .arg("--edition=2021")
            .arg("-o")
            .arg(&wrong),
    );
    fs::copy(&wrong, root.join("wrong-kind-driver")).unwrap();
    fs::copy(&wrong, root.join("malformed-bridge")).unwrap();
    let descriptor_path = root.join("ts/contracts/descriptor.json");
    let descriptor_bytes = fs::read(&descriptor_path).unwrap();
    let descriptor: host::Descriptor = serde_json::from_slice(&descriptor_bytes).unwrap();
    let workflow = descriptor
        .owners
        .iter()
        .find(|o| o.identity == OWNER)
        .unwrap();
    let foreign = descriptor
        .owners
        .iter()
        .find(|o| o.identity.ends_with("/Foreign"))
        .unwrap();
    let digest = host::digest(&descriptor_bytes);
    let reordered_reply = |owner: &host::Owner, result: Value| {
        let checks = host::checks(
            &descriptor,
            owner,
            None,
            Phase::Invariant,
            &owner.invariants,
        );
        assert_eq!(checks.len(), 1);
        let reordered = serde_json::to_value(checks[0]).unwrap();
        assert_ne!(
            serde_json::to_string(&checks[0]).unwrap(),
            serde_json::to_string(&reordered).unwrap(),
            "the reply must exercise object field reordering"
        );
        json!({
            "format": host::FORMAT, "digest": digest, "owner": owner.identity, "operation": null,
            "outcome": {"kind": "decisions", "value": [{"check": reordered, "outcome": result}]},
        })
    };
    let fixture_reply = |name: &str, response: &Value| {
        let path = root.join(format!("{name}-reply"));
        fs::copy(&wrong, &path).unwrap();
        write(&path.with_extension("json"), response);
        path
    };
    let valid = reordered_reply(workflow, json!({"Ok": "holds"}));
    let valid_path = fixture_reply("reordered-holds", &valid);
    let unsupported = reordered_reply(
        foreign,
        json!({"Err": {"code": "unsupported", "cause": null}}),
    );
    let unsupported_path = fixture_reply("reordered-unsupported", &unsupported);
    let mut contradictory = unsupported.clone();
    contradictory["outcome"]["value"][0]["outcome"] = json!({"Ok": "holds"});
    let false_holds = fixture_reply("false-holds", &contradictory);
    contradictory["outcome"]["value"][0]["outcome"] = json!({"Ok": "violated"});
    let false_violated = fixture_reply("false-violated", &contradictory);
    let mut wrong_type = valid.clone();
    wrong_type["outcome"]["value"][0]["check"]["supported"] = json!(1);
    let mut wrong_data = valid.clone();
    wrong_data["outcome"]["value"][0]["check"]["span"]["path"] = json!("different.tsp");
    let mut extra_metadata = valid.clone();
    extra_metadata["outcome"]["value"][0]["check"]["span"]["extra"] = json!(true);
    let mut extra_decision = valid.clone();
    extra_decision["outcome"]["value"][0]["extra"] = json!(true);
    let mut extra_envelope = valid;
    extra_envelope["extra"] = json!(true);
    let invalid_replies = [
        fixture_reply("wrong-type", &wrong_type),
        fixture_reply("wrong-data", &wrong_data),
        fixture_reply("extra-metadata", &extra_metadata),
        fixture_reply("extra-decision", &extra_decision),
        fixture_reply("extra-envelope", &extra_envelope),
    ];
    let mut stale = read(&root.join("approval.json"));
    stale["native_content_id"] = json!("different native revision");
    write(&root.join("stale.json"), &stale);
    let samples = env::var("FCD_HOST_SAMPLES")
        .map_or(Ok(3), |number| number.parse::<usize>())
        .unwrap();
    assert!(samples >= 2);
    let config = json!({
        "bridge": bridge, "driver": fsl, "handoff": root.join("handoff"),
        "approval": root.join("approval.json"), "hostApproval": root.join("host-approval.json"),
        "descriptor": descriptor_path, "wrong": wrong, "samples": samples,
        "stale": root.join("stale.json"), "malformed": root.join("malformed-bridge"),
        "wrongKind": root.join("wrong-kind-driver"), "falseHolds": false_holds,
        "falseViolated": false_violated, "reorderedHolds": valid_path,
        "reorderedUnsupported": unsupported_path, "invalidReplies": invalid_replies,
    });
    write(&root.join("config.json"), &config);
    config
}

fn rust_consumer(root: &Path) -> Command {
    let compiler = Path::new(env!("CARGO_MANIFEST_DIR"));
    fs::write(
        root.join("Cargo.toml"),
        format!(
            r#"
[package]
name = "checked-host-qualification"
version = "0.0.0"
edition = "2021"
[[bin]]
name = "checked-host-qualification"
path = "consumer.rs"
[workspace]
exclude = ["rs", "rs_plain"]
[dependencies]
contract_model = {{ package = "agent-ix-checked-contract-demo", path = "rs" }}
checked_contracts = {{ package = "agent-ix-checked-contracts", path = {:?} }}
serde = {{ version = "=1.0.230", features = ["derive"] }}
serde_json = "=1.0.157"
"#,
            compiler.join("../checked-contracts")
        ),
    )
    .unwrap();
    fs::write(
        root.join("consumer.rs"),
        include_str!("checked_hosts/rust_consumer.rs.in"),
    )
    .unwrap();
    fs::copy(compiler.join("../../Cargo.lock"), root.join("Cargo.lock")).unwrap();
    successful(&mut cargo(root, "build"));
    Command::new(target().join("debug/checked-host-qualification"))
}

fn python() -> PathBuf {
    PathBuf::from(env::var_os("VIRTUAL_ENV").expect("activate the pinned Poetry environment"))
        .join("bin/python")
}

fn qualify(root: &Path, profile: &str, command: &mut Command, expected: Option<&Value>) -> Value {
    let startup = Instant::now();
    successful(command.current_dir(root).env("FCD_HOST_STARTUP", "1"));
    println!(
        "{profile} imported model and companion in {} us",
        startup.elapsed().as_micros()
    );
    command.env_remove("FCD_HOST_STARTUP");
    let start = Instant::now();
    let output = successful(command.current_dir(root));
    let elapsed = start.elapsed().as_micros();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    if let Some(expected) = expected {
        let cases = report["cases"].as_object().unwrap();
        assert_eq!(
            cases.len(),
            expected.as_object().unwrap().len(),
            "{profile}"
        );
        for (name, decisions) in cases {
            assert_eq!(decisions, &expected[name], "{profile} {name}");
        }
    }
    for phase in ["invariant", "prepare", "before", "after"] {
        let mut times: Vec<_> = report["times"][phase]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.as_u64().unwrap())
            .collect();
        let first = times.remove(0);
        times.sort_unstable();
        let p95 = (times.len() * 95).div_ceil(100) - 1;
        println!(
            "{profile} {phase}: first {first} ns, warm p50 {} ns, p95 {} ns ({} warm)",
            times[(times.len() - 1) / 2],
            times[p95],
            times.len()
        );
    }
    println!("{profile} process wall including workload: {elapsed} us");
    report["cases"].clone()
}

#[test]
#[trace(
    "TC-2540",
    "TC-2541",
    "TC-2546",
    "TC-2547",
    "TC-2552",
    "TC-2553",
    "TC-2560",
    "TC-2561",
    "TC-2570",
    "FR-185-AC-1",
    "FR-185-AC-2",
    "FR-186-AC-1",
    "FR-186-AC-2",
    "FR-187-AC-1",
    "FR-187-AC-2",
    "FR-188-AC-1",
    "FR-188-AC-2",
    "FR-189-AC-1"
)]
fn four_generated_consumers_share_checked_verdicts() {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/checked_hosts");
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    native_artifacts(root, &fixture);
    let config = consumer_runtime(root, &fixture);
    sizes(root, &config);

    let node_modules = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../node_modules");
    fs::write(root.join("package.json"), br#"{"type":"module"}"#).unwrap();
    fs::write(root.join("consumer.ts"), consumers::TYPESCRIPT).unwrap();
    fs::write(root.join("consumer.py"), consumers::PYTHON).unwrap();
    successful(
        Command::new(node_modules.join(".bin/tsc"))
            .current_dir(root)
            .args([
                "--ignoreConfig",
                "--strict",
                "--target",
                "es2022",
                "--module",
                "NodeNext",
                "--outDir",
                "js",
                "--typeRoots",
            ])
            .arg(node_modules.join("@types"))
            .args(["--types", "node", "consumer.ts", "ts_plain/index.ts"]),
    );

    let cases = qualify(root, "rust", &mut rust_consumer(root), None);
    qualify(
        root,
        "typescript",
        Command::new("node").arg("js/consumer.js"),
        Some(&cases),
    );
    for profile in ["py", "dc"] {
        qualify(
            root,
            profile,
            Command::new(python()).args(["consumer.py", profile]),
            Some(&cases),
        );
    }
    successful(Command::new("node").current_dir(root).args(["--input-type=module", "-e",
        "import {validateWorkflow} from './js/ts_plain/index.js'; if (!validateWorkflow({class:true,id:1}).ok) process.exit(1);"]));
    successful(Command::new(python()).current_dir(root).args(["-c",
        "from py_plain import Workflow; from dc_plain import Workflow as Dataclass; from pydantic import TypeAdapter; assert Workflow.model_validate({'class':True,'id':1}).class_; assert TypeAdapter(Dataclass).validate_python({'class':True,'id':1}).class_"]));
    assert!(!root.join("unexpected-driver-run").exists());
    assert_verdicts(&cases);
    bridge_negatives(root, &config);
    direct_probe(root, &config);
}

fn assert_verdicts(cases: &Value) {
    for (name, expected) in [
        ("invariant_holds", "holds"),
        ("invariant_violated", "violated"),
        ("before_holds", "holds"),
        ("before_violated", "violated"),
        ("after_holds", "holds"),
        ("after_violated", "violated"),
        ("after_void", "holds"),
    ] {
        let decisions = cases[name].as_array().unwrap();
        let check = decisions
            .iter()
            .find(|decision| decision["check"]["supported"] == true)
            .unwrap();
        assert_eq!(check["outcome"]["Ok"], expected, "{name}: {check}");
        assert_eq!(check["check"]["owner"], OWNER);
        assert_eq!(check["check"]["span"]["path"], "types/main.tsp");
        assert_eq!(check["check"]["phase"], name.split('_').next().unwrap());
    }
    for (name, expected) in [
        ("invariant_partial", "missing_input"),
        ("after_partial", "missing_input"),
        ("after_foreign_receiver", "invalid_input"),
        ("after_missing", "missing_input"),
        ("after_skipped", "skipped"),
        ("after_failed", "operation_failed"),
        ("missing_driver", "unavailable"),
        ("wrong_driver", "incompatible_runtime"),
        ("stale", "stale"),
        ("foreign_owner", "binding"),
        ("presence_absent", "unsupported"),
        ("presence_null", "unsupported"),
        ("presence_value", "unsupported"),
        ("unsupported_receiver", "unsupported"),
        ("unsupported_result", "unsupported"),
    ] {
        let check = cases[name]
            .as_array()
            .unwrap()
            .iter()
            .find(|decision| decision["check"]["supported"] == true)
            .unwrap();
        assert_eq!(check["outcome"]["Err"]["code"], expected, "{name}: {check}");
    }
    let foreign = cases["foreign_language"]
        .as_array()
        .unwrap()
        .iter()
        .find(|decision| decision["check"]["supported"] == false)
        .unwrap();
    assert_eq!(foreign["outcome"]["Err"]["code"], "unsupported");
    assert_eq!(
        cases["wrong_kind"][0]["outcome"]["Err"],
        json!({"code": "invalid_input", "cause": ["invalid_runtime_input", "wrong-value-kind"]})
    );
}

fn request(descriptor: &str, operation: Option<&str>, call: Value) -> Value {
    json!({
        "format": host::FORMAT, "digest": descriptor, "owner": OWNER,
        "operation": operation, "call": call,
    })
}

fn bridge(
    root: &Path,
    config: &Value,
    request: &Value,
    changed_descriptor: Option<&Path>,
    driver: Option<&Path>,
) -> Value {
    let text = |key| config[key].as_str().unwrap();
    let mut command = Command::new(text("bridge"));
    command
        .current_dir(root)
        .arg(driver.unwrap_or_else(|| Path::new(text("driver"))))
        .args([text("handoff"), text("approval")])
        .arg(changed_descriptor.unwrap_or_else(|| Path::new(text("descriptor"))))
        .arg(text("hostApproval"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped());
    let mut child = command.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(request).unwrap())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{command:?}");
    serde_json::from_slice::<Value>(&output.stdout).unwrap()["outcome"].clone()
}

fn bridge_negatives(root: &Path, config: &Value) {
    let descriptor = host::digest(&fs::read(config["descriptor"].as_str().unwrap()).unwrap());
    let probe = format!("{OWNER}/probe");
    let prepare = request(
        &descriptor,
        Some(&probe),
        json!({
            "phase": "prepare", "prior": {
                "population": POPULATION, "complete": true, "value": {"id":1,"class":true}
            }, "arguments": {"n":"9007199254740992"},
        }),
    );
    let captured = bridge(root, config, &prepare, None, None);
    assert_eq!(captured["kind"], "capture");
    let mut swapped = captured["value"].clone();
    swapped["operation"] = json!(format!("{OWNER}/set"));
    let archive_cases = [
        (swapped, "binding"),
        (
            {
                let mut stale = captured["value"].clone();
                stale["digest"] = json!("wrong-generation");
                stale
            },
            "binding",
        ),
    ];
    let poison = Path::new(config["wrong"].as_str().unwrap());
    let mut null_receiver = prepare.clone();
    null_receiver["call"]["prior"]["value"] = Value::Null;
    let malformed = bridge(root, config, &null_receiver, None, Some(poison));
    assert_eq!(malformed["value"]["code"], "invalid_input");
    for (archive, expected) in archive_cases {
        let outcome = bridge(
            root,
            config,
            &request(
                &descriptor,
                Some(&probe),
                json!({"phase":"before","capture":archive}),
            ),
            None,
            Some(poison),
        );
        assert_eq!(outcome["value"]["code"], expected, "{outcome}");
    }
    let mut changed = read(Path::new(config["descriptor"].as_str().unwrap()));
    let workflow = changed["owners"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|owner| owner["identity"] == OWNER)
        .unwrap();
    workflow["key"] = json!("class");
    let operation = workflow["operations"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|operation| operation["identity"] == probe)
        .unwrap();
    operation["arguments"][0][1] = json!("text");
    let path = root.join("stale-descriptor.json");
    write(&path, &changed);
    let stale = bridge(root, config, &prepare, Some(&path), Some(poison));
    assert_eq!(stale["value"]["code"], "stale", "{stale}");
    assert!(!root.join("unexpected-driver-run").exists());
}

fn direct_probe(root: &Path, config: &Value) {
    let driver = config["driver"].as_str().unwrap();
    let id = |boundary| json!({"authority":"core-data","identity":boundary});
    let receiver = json!({"population":POPULATION,"key":"1"});
    let model = json!({"identity":"agent-ix/checked-contract-demo"});
    let anchor = json!({"kind":"handler","name":"validate"});
    for boundary in ["current", "pre", "post"] {
        let state = json!({
            "format":"filament.state.snapshot/v1","identity":id(boundary),"observation":boundary,
            "anchor":anchor,"model":model,"populations":[{
                "population":POPULATION,"complete":true,"objects":[{
                    "key":"1","type":OWNER,"fields":{"id":{"integer":"1"},"class":{"boolean":true}}
                }]
            }]
        });
        write(&root.join(format!("{boundary}.json")), &state);
    }
    let invocation = json!({
        "format":"filament.state.invocation/v1","identity":id("invocation"),"model":model,
        "context":OWNER,"operation":"probe","self":receiver,"pre":{"identity":id("pre")},
        "parameters":{"n":{"integer":"9007199254740992"}},"created":[],"deleted":[],
    });
    write(&root.join("before.json"), &invocation);
    let mut invocation = invocation;
    invocation["post"] = json!({"identity":id("post")});
    invocation["result"] = json!({"integer":"9007199254740992"});
    write(&root.join("after.json"), &invocation);
    let mut inactive = read(&root.join("current.json"));
    inactive["populations"][0]["objects"][0]["fields"]["class"]["boolean"] = json!(false);
    write(&root.join("current-false.json"), &inactive);
    let mut negative = read(&root.join("before.json"));
    negative["parameters"]["n"]["integer"] = json!("-1");
    write(&root.join("before-false.json"), &negative);
    invocation["result"]["integer"] = json!("9007199254740993");
    write(&root.join("after-false.json"), &invocation);
    let approval = read(&root.join("approval.json"));
    let native = &approval["models"][0];
    let models = json!([{
        "format":native["format"],"source":{"file":"handoff/models/0.json","authority":native["authority"],
        "identity":native["identity"],"document":native["document"],"formal_revision":native["formal_revision"]}
    }]);
    for (phase, selection, observations, falsifying) in [
        (
            "invariant",
            json!({"name":"Ready","observation":"current","self":receiver,"anchor":anchor}),
            json!({"current":"current.json"}),
            json!({"current":"current-false.json"}),
        ),
        (
            "before",
            json!({"name":"Before","observation":"invocation"}),
            json!({"pre":"pre.json","invocation":"before.json"}),
            json!({"pre":"pre.json","invocation":"before-false.json"}),
        ),
        (
            "after",
            json!({"name":"After","observation":"invocation"}),
            json!({"pre":"pre.json","post":"post.json","invocation":"after.json"}),
            json!({"pre":"pre.json","post":"post.json","invocation":"after-false.json"}),
        ),
    ] {
        let path = root.join(format!("direct-{phase}.json"));
        let request = |observations| {
            json!({"format":"native-run/1","request":{"models":models,
            "package":{"directory":"handoff"},"clause":{"selection":{"clause":selection},"observations":observations}}})
        };
        write(&path, &request(observations));
        if phase == "invariant" {
            retain_portability_fixture(root, &path, &approval);
        }
        let mut times = Vec::new();
        for _ in 0..config["samples"].as_u64().unwrap() {
            let start = Instant::now();
            let checked = successful(
                Command::new(driver)
                    .current_dir(root)
                    .arg("run")
                    .arg(&path)
                    .args(["--format", "json"]),
            );
            times.push(start.elapsed().as_nanos());
            let verdict: Value = serde_json::from_slice(&checked.stdout).unwrap();
            assert_eq!(verdict["last_stage"], "S6a");
            assert_eq!(verdict["items"][0]["axes"]["truth"], "true");
            assert_eq!(verdict["items"][0]["clause"], selection["name"]);
        }
        let first = times.remove(0);
        times.sort_unstable();
        let p95 = (times.len() * 95).div_ceil(100) - 1;
        println!(
            "direct {phase}: first {first} ns, warm p50 {} ns, p95 {} ns ({} warm)",
            times[(times.len() - 1) / 2],
            times[p95],
            times.len()
        );
        write(&path, &request(falsifying));
        let rejected = command_output(
            Command::new(driver)
                .current_dir(root)
                .arg("run")
                .arg(&path)
                .args(["--format", "json"]),
        );
        assert_eq!(rejected.status.code(), Some(10));
        let verdict: Value = serde_json::from_slice(&rejected.stdout).unwrap();
        assert_eq!(verdict["last_stage"], "S6a");
        assert_eq!(verdict["items"][0]["axes"]["truth"], "false");
        assert_eq!(verdict["items"][0]["clause"], selection["name"]);
    }
}

fn retain_portability_fixture(root: &Path, request: &Path, approval: &Value) {
    let Some(destination) = env::var_os("FCD_HOST_PROBE_DIR").map(PathBuf::from) else {
        return;
    };
    fs::create_dir(&destination).expect("FCD_HOST_PROBE_DIR must name a new directory");
    fs::copy(request, destination.join("request.json")).unwrap();
    fs::copy(root.join("current.json"), destination.join("current.json")).unwrap();
    for file in approval["files"].as_array().unwrap() {
        let relative = Path::new("handoff").join(file["path"].as_str().unwrap());
        let target = destination.join(&relative);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(root.join(relative), target).unwrap();
    }
}

fn sizes(root: &Path, config: &Value) {
    fn bytes(root: &Path) -> u64 {
        fs::read_dir(root)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                let metadata = entry.metadata().unwrap();
                if metadata.is_dir() {
                    bytes(&entry.path())
                } else {
                    metadata.len()
                }
            })
            .sum()
    }
    let driver = config["driver"].as_str().unwrap();
    let bridge = config["bridge"].as_str().unwrap();
    let compressed = successful(Command::new("gzip").args(["-c", "-n", bridge]))
        .stdout
        .len();
    println!(
        "bytes: installed driver {}, bridge {}, bridge gzip {compressed}, handoff {}",
        fs::metadata(driver).unwrap().len(),
        fs::metadata(bridge).unwrap().len(),
        bytes(&root.join("handoff"))
    );
    for host in ["rs", "ts", "py", "dc"] {
        let plain = bytes(&root.join(format!("{host}_plain")));
        let checked = bytes(&root.join(host));
        println!(
            "bytes: {host} model {plain}, opt-in total {checked}, companion {}",
            checked - plain
        );
    }
}
