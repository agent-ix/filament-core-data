//! Both public commands consume the same authority and exact retained subjects.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use ix_trace_rs::trace;
use serde_json::{json, Value};

#[path = "release_routes/fixtures.rs"]
mod fixtures;
use fixtures::{digest, fixture, write_json};

const VALID: &str = include_str!("../../../packages/semantic-kernel/semantic-ir.json");
const ADDITIVE: &str =
    include_str!("../../../test/fixtures/compiler/compatibility/cases/operation-added.json");
const BREAKING: &str =
    include_str!("../../../test/fixtures/compiler/compatibility/cases/required-field.json");
const EXCLUDED: &str = "aa03bc4cfb19773e037df979a43161fd8fa5491d";
const CATALOG: &str = "docs/semantic-data-system/support-catalog.json";

enum AuthorityCase<'a> {
    Commit(&'a str),
    Unavailable,
    InvalidCatalog,
}

fn ok(command: &mut Command) -> Output {
    let result = command.output().unwrap();
    assert!(result.status.success(), "{command:?}: {result:?}");
    result
}

fn read(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

struct Harness {
    scratch: tempfile::TempDir,
    canonical: PathBuf,
    checkout: PathBuf,
    real_git: PathBuf,
    path: std::ffi::OsString,
    run: usize,
}

impl Harness {
    fn new() -> Self {
        let scratch = tempfile::tempdir().unwrap();
        let path = env::var_os("PATH").unwrap();
        let real_git = env::split_paths(&path)
            .map(|path| path.join("git"))
            .find(|path| path.is_file())
            .unwrap();
        let shim = scratch.path().join("bin");
        fs::create_dir(&shim).unwrap();
        ok(Command::new("rustc")
            .args(["--edition", "2021"])
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/release_routes/git_fixture.rs"))
            .arg("-o")
            .arg(shim.join("git")));
        let path = env::join_paths(std::iter::once(shim).chain(env::split_paths(&path))).unwrap();
        let canonical = scratch.path().join("canonical");
        let checkout = scratch.path().join("checkout");
        for repo in [&canonical, &checkout] {
            ok(Command::new(&real_git)
                .args(["init", "-b", "main"])
                .arg(repo));
            fs::create_dir_all(repo.join(CATALOG).parent().unwrap()).unwrap();
        }
        fs::create_dir(checkout.join("conformance")).unwrap();
        fs::write(checkout.join("conformance/corpus.json"), b"preserve corpus").unwrap();
        Self {
            scratch,
            canonical,
            checkout,
            real_git,
            path,
            run: 0,
        }
    }

    fn commit(&self, catalog: &Value) -> String {
        write_json(&self.canonical.join(CATALOG), catalog).unwrap();
        let mut git = Command::new(&self.real_git);
        git.current_dir(&self.canonical).args(["add", CATALOG]);
        ok(&mut git);
        ok(Command::new(&self.real_git)
            .current_dir(&self.canonical)
            .args([
                "-c",
                "user.name=Release route fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "--allow-empty",
                "-m",
                "Review fixture catalog",
            ]));
        self.head()
    }

    fn head(&self) -> String {
        String::from_utf8(
            ok(Command::new(&self.real_git)
                .current_dir(&self.canonical)
                .args(["rev-parse", "main"]))
            .stdout,
        )
        .unwrap()
        .trim()
        .into()
    }

    fn assess(
        &mut self,
        candidate: &Path,
        old: Option<&Path>,
        program: Option<&Path>,
        authority: AuthorityCase<'_>,
    ) -> (Value, Option<Value>) {
        let (qualification, strict, assessment) =
            self.assess_with_publication(candidate, old, program, None, authority);
        assert_eq!(assessment["recommendation"], "hold");
        (qualification, strict)
    }

    fn assess_with_publication(
        &mut self,
        candidate: &Path,
        old: Option<&Path>,
        program: Option<&Path>,
        publication: Option<&Path>,
        authority: AuthorityCase<'_>,
    ) -> (Value, Option<Value>, Value) {
        self.run += 1;
        let mut observations = Vec::new();
        let mut assessment = None;
        let canonical_before = fs::read(self.canonical.join(CATALOG)).unwrap();
        let candidate_before = fs::read(candidate.join("qualification-inputs.json")).ok();
        for (index, program_name) in [
            env!("CARGO_BIN_EXE_semantic-compiler"),
            env!("CARGO_BIN_EXE_release-rehearsal"),
        ]
        .into_iter()
        .enumerate()
        {
            let output = self
                .scratch
                .path()
                .join(format!("result-{}-{index}", self.run));
            let mut command = Command::new(program_name);
            command
                .current_dir(&self.checkout)
                .env("PATH", &self.path)
                .env("FCD_TEST_REAL_GIT", &self.real_git)
                .env("FCD_TEST_CANONICAL", &self.canonical);
            if matches!(authority, AuthorityCase::Unavailable) {
                command.env("FCD_TEST_NO_AUTHORITY", "1");
            }
            if index == 0 {
                command
                    .args(["compatibility-gate", "--candidate-run"])
                    .arg(candidate)
                    .arg("--out-dir")
                    .arg(&output);
            } else {
                command.arg("--assess").arg(candidate).arg(&output);
            }
            if let Some(old) = old {
                command.arg("--predecessor-run").arg(old);
            }
            if let Some(program) = program {
                command.arg("--program-evidence").arg(program);
            }
            if let Some(publication) = publication {
                command.arg("--publication-review").arg(publication);
            }
            let result = command.output().unwrap();
            let qualification_path = output.join("qualification.json");
            assert!(qualification_path.is_file(), "{result:?}");
            let qualification = read(&qualification_path);
            assert_eq!(
                qualification["authorityCommit"].as_str(),
                match authority {
                    AuthorityCase::Commit(commit) => Some(commit),
                    AuthorityCase::Unavailable | AuthorityCase::InvalidCatalog => None,
                }
            );
            let technical_passed = qualification["technicalHolds"]
                .as_array()
                .unwrap()
                .is_empty();
            let program_passed = qualification["programHolds"].as_array().unwrap().is_empty();
            assert_eq!(
                result.status.code(),
                Some(i32::from(
                    !technical_passed || (index == 0 && !program_passed)
                )),
                "{result:?}"
            );
            if index == 1 {
                let report = read(&output.join("assessment.json"));
                assert_eq!(report["qualification"], qualification);
                assessment = Some(report);
            }
            let strict = output.join("strict-comparison.json");
            observations.push((qualification, strict.exists().then(|| read(&strict))));
            let retry = command.output().unwrap();
            assert!(!retry.status.success());
            assert_eq!(read(&qualification_path), observations.last().unwrap().0);
        }
        assert_eq!(observations[0], observations[1]);
        assert_eq!(
            fs::read(self.canonical.join(CATALOG)).unwrap(),
            canonical_before
        );
        assert_eq!(
            fs::read(candidate.join("qualification-inputs.json")).ok(),
            candidate_before
        );
        assert_eq!(
            fs::read(self.checkout.join("conformance/corpus.json")).unwrap(),
            b"preserve corpus"
        );
        if let AuthorityCase::Commit(commit) = authority {
            assert_eq!(self.head(), commit);
        }
        let (qualification, strict) = observations.pop().unwrap();
        (qualification, strict, assessment.unwrap())
    }
}

fn release(root: &Path, id: &str) -> Value {
    let receipt = fs::read(root.join("qualification-inputs.json")).unwrap();
    let material: Value = serde_json::from_slice(&receipt).unwrap();
    let gates = [
        "profile-authority","mapping-loss","vocabulary","generated-api","protobuf-reservation","deployed-consumers",
    ].map(|family| json!({"key":{"family":family,"target":"fixture"},"applicable":family=="deployed-consumers"}));
    let mut matrix = Vec::new();
    for direction in ["old-writer-new-reader", "new-writer-old-reader"] {
        matrix.push(json!({"key":{"row":"rust","direction":direction,"fixture":"invalid"},
            "sourceFormat":"TypeSpec","compiler":"fixture","frontend":"fixture","irContract":"2.0.0",
            "backend":"rust","profile":"fixture","runtime":"fixture","packager":"cargo","packageVersion":"1.0.0",
            "artifact":material["subjects"]["rust"],"locks":["Cargo.lock"],"outcome":"reject","diagnostic":"INVALID"}));
    }
    json!({"id":id,"sourceRevision":material["sourceRevision"],"compilerVersion":material["compilerVersion"],
        "archiveSha256":material["subjects"]["compiler"]["sha256"],"receiptSha256":digest(&receipt),
        "reviewRecord":"controlled Git catalog fixture","programSha256":null,"publicationSha256":null,
        "requiredGates":gates,"requiredMatrix":matrix})
}

fn program(target: &Value, predecessor: Option<&Value>) -> Value {
    let evidence = target["requiredMatrix"][0]["artifact"].clone();
    let gates = target["requiredGates"].as_array().unwrap().iter().map(|row| json!({
        "key":row["key"],"disposition":if row["applicable"] == true {"pass"} else {"not-applicable"},
        "reviewRecord":"reviewed fixture scope","evidence":evidence,"reason":"controlled fixture decision"
    })).collect::<Vec<_>>();
    json!({"generation":"fixture","candidateReceipt":target["receiptSha256"],
        "predecessorReceipt":predecessor.map(|old| &old["receiptSha256"]),"gates":gates,
        "matrix":target["requiredMatrix"],"diffInputs":{}})
}

#[test]
#[trace("FR-171-AC-5", "FR-158-AC-7", "TC-2490")]
fn named_pending_consumer_holds_program_and_publication() {
    let mut harness = Harness::new();
    let candidate = harness.scratch.path().join("candidate");
    fixture(&candidate, 1, VALID.as_bytes()).unwrap();
    let mut target = release(&candidate, "first");
    let consumer = target["requiredGates"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|gate| gate["key"]["family"] == "deployed-consumers")
        .unwrap();
    consumer["key"]["target"] = "quire-rs".into();

    let scope = json!({
        "issuer":"https://token.actions.githubusercontent.com",
        "sourceRepository":"agent-ix/filament-core-data",
        "sourceRef":"refs/tags/semantic-compiler-fixture",
        "workflow":".github/workflows/compiler-fixture.yml",
        "artifactRegistry":"compiler-fixture-registry",
        "artifact":"agent-ix-semantic-compiler"
    });
    let review = json!({
        "candidateRevision":target["sourceRevision"],
        "route":"fixture compiler publisher",
        "neededOperations":["publish"],
        "effectivePermissions":["publish"],
        "requiredTrustScope":scope,
        "effectiveTrustScope":scope,
        "approved":true,
        "reviewRecord":"controlled publication review fixture"
    });
    let publication = candidate.join("publication.json");
    write_json(&publication, &review).unwrap();
    target["publicationSha256"] = digest(&fs::read(&publication).unwrap()).into();

    let lock_path = "quire-Cargo.lock";
    let lock =
        b"version = 4\n\n[[package]]\nname = \"agent-ix-semantic-schema\"\nversion = \"0.3.1\"\n";
    fs::write(candidate.join(lock_path), lock).unwrap();
    let evidence = candidate.join("program.json");
    let mut observations = program(&target, None);
    let consumer = observations["gates"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|gate| gate["key"]["target"] == "quire-rs")
        .unwrap();
    consumer["evidence"] = json!({"path":lock_path,"sha256":digest(lock)});
    consumer["reason"] = "active consumer review".into();

    for (disposition, recommendation, holds) in [
        ("pass", "go", json!([])),
        (
            "pending",
            "hold",
            json!(["unresolved DeployedConsumers/quire-rs: active consumer review"]),
        ),
    ] {
        let consumer = observations["gates"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|gate| gate["key"]["target"] == "quire-rs")
            .unwrap();
        consumer["disposition"] = disposition.into();
        write_json(&evidence, &observations).unwrap();
        target["programSha256"] = digest(&fs::read(&evidence).unwrap()).into();
        let commit = harness.commit(&json!({
            "generation":"fixture","initialRelease":"first","qualified":[],"target":target
        }));
        let (qualification, strict, assessment) = harness.assess_with_publication(
            &candidate,
            None,
            Some(&evidence),
            Some(&publication),
            AuthorityCase::Commit(&commit),
        );
        assert_eq!(qualification["structural"], "initial");
        assert!(strict.is_none());
        assert_eq!(qualification["technicalHolds"], json!([]));
        assert_eq!(qualification["programHolds"], holds);
        assert_eq!(assessment["publicationReview"], review);
        assert_eq!(assessment["recommendation"], recommendation);
        assert_eq!(assessment["holds"], holds);
    }
}

#[test]
#[trace(
    "FR-170-AC-1",
    "FR-170-AC-2",
    "FR-170-AC-4",
    "FR-170-CON-1",
    "FR-170-CON-2",
    "FR-170-CON-3",
    "FR-170-CON-4",
    "FR-171-AC-2",
    "FR-171-AC-3",
    "FR-171-AC-7",
    "FR-171-CON-2",
    "TC-2480",
    "TC-2481",
    "TC-2483",
    "TC-2487",
    "TC-2492"
)]
fn canonical_git_and_adjacent_comparisons_run_through_both_commands() {
    let mut harness = Harness::new();
    let pairs = [
        (
            "patch",
            json!({"old":serde_json::from_str::<Value>(VALID).unwrap(),"new":serde_json::from_str::<Value>(VALID).unwrap()}),
        ),
        ("additive", serde_json::from_str(ADDITIVE).unwrap()),
        ("breaking", serde_json::from_str(BREAKING).unwrap()),
    ];
    for (index, (expected, pair)) in pairs.into_iter().enumerate() {
        let old = harness.scratch.path().join(format!("old-{index}"));
        let candidate = harness.scratch.path().join(format!("candidate-{index}"));
        fixture(&old, 1, &serde_json::to_vec(&pair["old"]).unwrap()).unwrap();
        fixture(&candidate, 2, &serde_json::to_vec(&pair["new"]).unwrap()).unwrap();
        let first = release(&old, "first");
        let target = release(&candidate, "current");
        let mut observations = program(&target, Some(&first));
        let evidence = candidate.join("program.json");
        let mut catalog = json!({"generation":"fixture","initialRelease":"first","qualified":[first],"target":target});
        let set_evidence = |catalog: &mut Value, observations: &Value| {
            write_json(&evidence, observations).unwrap();
            catalog["target"]["programSha256"] = digest(&fs::read(&evidence).unwrap()).into();
        };
        set_evidence(&mut catalog, &observations);
        let commit = harness.commit(&catalog);
        let (result, strict) = harness.assess(
            &candidate,
            Some(&old),
            Some(&evidence),
            AuthorityCase::Commit(&commit),
        );
        assert_eq!(result["predecessor"], "first");
        assert_eq!(
            result["programHolds"].as_array().unwrap().is_empty(),
            expected != "breaking",
            "{result}"
        );
        assert_eq!(strict.unwrap()["aggregateDisposition"], expected);
        if expected != "patch" {
            continue;
        }

        write_json(&harness.checkout.join(CATALOG), &catalog).unwrap();
        let (unavailable, strict) = harness.assess(
            &candidate,
            Some(&old),
            Some(&evidence),
            AuthorityCase::Unavailable,
        );
        assert!(unavailable["programHolds"][0]
            .as_str()
            .unwrap()
            .contains("authority"));
        assert!(strict.is_none());
        let (substituted, strict) = harness.assess(
            &candidate,
            Some(&candidate),
            Some(&evidence),
            AuthorityCase::Commit(&commit),
        );
        assert!(substituted["programHolds"][0]
            .as_str()
            .unwrap()
            .contains("immediate"));
        assert!(strict.is_none());
        let original = observations.clone();
        for case in 0..3 {
            observations = original.clone();
            match case {
                0 => {
                    observations["matrix"].as_array_mut().unwrap().remove(1);
                }
                1 => observations["matrix"][1]["diagnostic"] = "DIFFERENT".into(),
                _ => observations["matrix"][1]["artifact"]["sha256"] = "0".repeat(64).into(),
            }
            set_evidence(&mut catalog, &observations);
            let commit = harness.commit(&catalog);
            let (hold, strict) = harness.assess(
                &candidate,
                Some(&old),
                Some(&evidence),
                AuthorityCase::Commit(&commit),
            );
            assert_eq!(strict.unwrap()["aggregateDisposition"], "patch");
            assert!(hold["programHolds"][0]
                .as_str()
                .unwrap()
                .contains("new-writer-old-reader"));
        }
        let mut excluded = catalog.clone();
        excluded["qualified"][0]["sourceRevision"] = EXCLUDED.into();
        harness.commit(&excluded);
        let (hold, strict) = harness.assess(
            &candidate,
            Some(&old),
            Some(&evidence),
            AuthorityCase::InvalidCatalog,
        );
        assert!(hold["programHolds"][0]
            .as_str()
            .unwrap()
            .contains("invalid support catalog release first"));
        assert!(strict.is_none());
    }
}

#[test]
#[trace(
    "FR-007-AC-4",
    "FR-158-AC-7",
    "FR-170-AC-2",
    "FR-171-AC-2",
    "FR-190-AC-16",
    "TC-2487",
    "TC-2605"
)]
fn both_routes_retain_comparisons_for_technical_holds_on_exact_admitted_pairs() {
    let mut harness = Harness::new();
    for scenario in [
        "missing-subject",
        "missing-python-route",
        "corrupt-subject",
        "predecessor-technical-hold",
        "missing-receipt",
        "corrupt-archive",
        "corrupt-ir",
        "invalid-old",
        "invalid-new",
    ] {
        let old = harness.scratch.path().join(format!("{scenario}-old"));
        let candidate = harness.scratch.path().join(format!("{scenario}-new"));
        let mut invalid_ir: Value = serde_json::from_str(VALID).unwrap();
        invalid_ir["contractVersion"] = "1.1.0".into();
        let invalid = serde_json::to_vec(&invalid_ir).unwrap();
        fixture(
            &old,
            1,
            if scenario == "invalid-old" {
                &invalid
            } else {
                VALID.as_bytes()
            },
        )
        .unwrap();
        fixture(
            &candidate,
            2,
            if scenario == "invalid-new" {
                &invalid
            } else {
                VALID.as_bytes()
            },
        )
        .unwrap();
        let removed = match scenario {
            "missing-subject" => Some("rust-install"),
            "missing-python-route" => Some("python-route"),
            _ => None,
        };
        if let Some(removed) = removed {
            let receipt = candidate.join("qualification-inputs.json");
            let mut content = read(&receipt);
            content["subjects"]
                .as_object_mut()
                .unwrap()
                .remove(removed);
            write_json(&receipt, &content).unwrap();
        }
        if scenario == "predecessor-technical-hold" {
            let receipt = old.join("qualification-inputs.json");
            let mut content = read(&receipt);
            content["technicalHolds"] = json!(["archived predecessor check failed"]);
            write_json(&receipt, &content).unwrap();
        }
        let first = release(&old, "first");
        let mut target = release(&candidate, "second");
        let evidence = candidate.join("program.json");
        write_json(&evidence, &program(&target, Some(&first))).unwrap();
        target["programSha256"] = digest(&fs::read(&evidence).unwrap()).into();
        let catalog = json!({"generation":"fixture","initialRelease":"first","qualified":[first],"target":target});
        let commit = harness.commit(&catalog);
        match scenario {
            "corrupt-subject" => fs::write(candidate.join("corpus"), b"broken").unwrap(),
            "corrupt-archive" => fs::write(old.join("compiler"), b"broken").unwrap(),
            "corrupt-ir" => fs::write(candidate.join("ir"), &invalid).unwrap(),
            "missing-receipt" => {
                fs::remove_file(candidate.join("qualification-inputs.json")).unwrap()
            }
            _ => {}
        }
        let (hold, strict) = harness.assess(
            &candidate,
            Some(&old),
            Some(&evidence),
            AuthorityCase::Commit(&commit),
        );
        assert!(
            !hold["programHolds"].as_array().unwrap().is_empty(),
            "{scenario}"
        );
        let expected = match scenario {
            "missing-subject" => "missing run subject rust-install",
            "missing-python-route" => "missing run subject python-route",
            "corrupt-subject" => "retained subject corpus",
            "predecessor-technical-hold" => "predecessor: archived predecessor check failed",
            "missing-receipt" => "retained receipt",
            "corrupt-archive" => "predecessor: retained subject compiler",
            "corrupt-ir" => "candidate: retained subject ir",
            "invalid-old" => {
                "predecessor: agent-ix.semantic-ir.SCHEMA_VIOLATION /ir/contractVersion"
            }
            _ => "candidate: agent-ix.semantic-ir.SCHEMA_VIOLATION /ir/contractVersion",
        };
        if matches!(
            scenario,
            "missing-subject"
                | "missing-python-route"
                | "corrupt-subject"
                | "predecessor-technical-hold"
        ) {
            assert_eq!(strict.unwrap()["aggregateDisposition"], "patch");
            assert_eq!(hold["structural"], "pass");
            assert!(
                hold["technicalHolds"].to_string().contains(expected),
                "{hold}"
            );
            assert_eq!(
                hold["programHolds"],
                json!(["local technical qualification is incomplete"])
            );
        } else {
            assert!(strict.is_none(), "{scenario}");
            assert!(hold.to_string().contains(expected), "{hold}");
        }
    }
}

#[test]
#[trace("FR-171-AC-1", "FR-171-AC-4", "TC-2486", "TC-2489")]
fn both_routes_record_initial_admission_and_applicable_findings() {
    let mut harness = Harness::new();
    for scenario in [
        "valid",
        "missing-finding",
        "wrong-mapping-disposition",
        "unknown-member",
        "1.0.0",
        "1.1.0",
    ] {
        let candidate = harness.scratch.path().join(scenario);
        let mut ir: Value = serde_json::from_str(VALID).unwrap();
        match scenario {
            "unknown-member" => ir["source"]["unexpected"] = true.into(),
            "1.0.0" | "1.1.0" => ir["contractVersion"] = scenario.into(),
            _ => {}
        }
        fixture(&candidate, 1, &serde_json::to_vec(&ir).unwrap()).unwrap();
        let mut target = release(&candidate, "first");
        let mut observations = program(&target, None);
        if scenario == "missing-finding" {
            observations["gates"]
                .as_array_mut()
                .unwrap()
                .retain(|gate| gate["key"]["family"] != "deployed-consumers");
        }
        if scenario == "wrong-mapping-disposition" {
            let mapping = observations["gates"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|gate| gate["key"]["family"] == "mapping-loss")
                .unwrap();
            mapping["disposition"] = "pass".into();
        }
        let evidence = candidate.join("program.json");
        write_json(&evidence, &observations).unwrap();
        target["programSha256"] = digest(&fs::read(&evidence).unwrap()).into();
        let commit = harness.commit(&json!({"generation":"fixture","initialRelease":"first","qualified":[],"target":target}));
        let (result, strict) = harness.assess(
            &candidate,
            None,
            Some(&evidence),
            AuthorityCase::Commit(&commit),
        );
        assert_eq!(result["candidate"], "first");
        assert_eq!(result["predecessor"], Value::Null);
        assert_eq!(result["technicalHolds"], json!([]));
        assert!(strict.is_none());
        match scenario {
            "valid" => {
                assert_eq!(result["structural"], "initial");
                assert_eq!(result["gates"], observations["gates"]);
                assert_eq!(result["programHolds"], json!([]));
            }
            "missing-finding" => {
                assert_eq!(result["structural"], "initial");
                assert!(
                    result["programHolds"][0]
                        .as_str()
                        .unwrap()
                        .contains("DeployedConsumers/fixture"),
                    "{result}"
                );
            }
            "wrong-mapping-disposition" => {
                assert_eq!(result["structural"], "initial");
                assert_eq!(
                    result["programHolds"],
                    json!(["unresolved MappingLoss/fixture: controlled fixture decision"])
                );
            }
            _ => {
                let site = if scenario == "unknown-member" {
                    "/ir/source"
                } else {
                    "/ir/contractVersion"
                };
                assert_eq!(result["structural"], "refused");
                assert!(
                    result["programHolds"][0]
                        .as_str()
                        .unwrap()
                        .contains(&format!(
                            "candidate: agent-ix.semantic-ir.SCHEMA_VIOLATION {site}"
                        )),
                    "{result}"
                );
            }
        }
    }
}

#[test]
#[trace("FR-158-AC-7", "FR-190-AC-11", "TC-2441", "TC-2600")]
fn author_workflow_must_pass_on_the_staged_bundle() {
    let mut harness = Harness::new();
    let receipt = "qualification-inputs.json";
    let host = "x86_64-linux";
    let assess = |harness: &mut Harness, name: &str, edit: &dyn Fn(&mut Value)| {
        let run = harness.scratch.path().join(name);
        fixture(&run, 1, VALID.as_bytes()).unwrap();
        let mut document = read(&run.join(receipt));
        edit(&mut document);
        write_json(&run.join(receipt), &document).unwrap();
        let commit = harness.commit(&json!({
            "generation":"fixture","initialRelease":"first","qualified":[],
            "target":release(&run, "first")
        }));
        let (_, _, assessment) =
            harness.assess_with_publication(&run, None, None, None, AuthorityCase::Commit(&commit));
        assert_eq!(assessment["recommendation"], "hold", "{name}");
        assessment
    };

    let passing = assess(&mut harness, "passing", &|_| {});
    assert_eq!(passing["qualification"]["technicalHolds"], json!([]));
    assert_eq!(
        passing["qualification"]["programHolds"],
        json!(["PLAT-293 program evidence is pending"])
    );
    assert!(passing["holds"].as_array().unwrap().iter().any(|hold| {
        hold == "The compiler publication route and its least-privilege review are pending"
    }));
    assert_eq!(
        passing["publicDownload"],
        "pending the publication decision"
    );

    let cases: [(&str, &dyn Fn(&mut Value), &str); 3] = [
        (
            "failed",
            &|receipt| {
                receipt["authorWorkflows"][host]["failure"] = "compile: exit status 1".into();
            },
            "compile: exit status 1",
        ),
        (
            "absent",
            &|receipt| {
                receipt.as_object_mut().unwrap().remove("authorWorkflows");
            },
            "no outcome was recorded",
        ),
        (
            "mismatched",
            &|receipt| {
                receipt["authorWorkflows"][host]["bundleSha256"] = "0".repeat(64).into();
            },
            "the recorded outcome is for a different bundle",
        ),
    ];
    for (name, edit, reason) in cases {
        let assessment = assess(&mut harness, name, edit);
        assert_eq!(
            assessment["qualification"]["technicalHolds"],
            json!([format!("author workflow on {host}: {reason}")]),
            "{name}"
        );
    }
}
