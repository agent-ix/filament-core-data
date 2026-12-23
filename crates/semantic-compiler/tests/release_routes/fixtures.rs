use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub(super) fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(super) fn write_json(path: &Path, value: &Value) -> io::Result<()> {
    fs::write(path, serde_json::to_vec_pretty(value)?)
}

pub(super) fn fixture(root: &Path, id: u8, ir: &[u8]) -> io::Result<()> {
    fs::create_dir(root)?;
    let root = root.canonicalize()?;
    let mut subjects = serde_json::Map::new();
    let mut write = |name: &str, bytes: &[u8]| -> io::Result<Value> {
        fs::write(root.join(name), bytes)?;
        let subject = json!({"path":name,"sha256":digest(bytes)});
        subjects.insert(name.into(), subject.clone());
        Ok(subject)
    };
    fs::write(root.join("source-fixture"), [id])?;
    let archive = Command::new("tar")
        .current_dir(&root)
        .args(["-cf", "-", "source-fixture"])
        .output()?;
    if !archive.status.success() {
        return Err(io::Error::other(
            "could not build qualification fixture archive",
        ));
    }
    let compiler = write("compiler", &archive.stdout)?;
    let binary = write("executable", b"compiler executable fixture")?;
    write("ir", ir)?;
    let bundle = write("bundle-x86_64-linux", b"bundle fixture")?;
    fs::write(root.join("baseline"), b"retained baseline")?;
    let baseline = json!({"path":root.join("baseline"),"sha256":digest(b"retained baseline")});
    let mut canaries = Vec::new();
    let mut pairs = Vec::new();
    let mut inventories = Vec::new();
    for (target, language, label) in [
        ("rust", "rust", "Rust"),
        ("typescript", "npm", "TypeScript"),
        ("python-pydantic-v2", "python", "Python"),
    ] {
        let package = write(target, target.as_bytes())?;
        write(
            &format!("{target}-install"),
            format!("{label} admitted Note and refused an empty id\n").as_bytes(),
        )?;
        canaries.push(
            json!({"target":target,"language":language,"subject":package,
            "compilerArchiveSha256":compiler["sha256"],"compilerSha256":binary["sha256"],
            "installedDependencies":format!("{target}-dependencies")}),
        );
        inventories.push(json!({"language":language,"dependencies":[{"name":target}]}));
    }
    for (name, bytes) in [
        ("compiler", archive.stdout),
        ("rust", b"rust".to_vec()),
        ("typescript", b"typescript".to_vec()),
        ("python-pydantic-v2", b"python-pydantic-v2".to_vec()),
        ("bundle-x86_64-linux", b"bundle fixture".to_vec()),
    ] {
        let repeat = root.join(format!("repeat-{name}"));
        fs::write(&repeat, &bytes)?;
        pairs.push(json!({"equal":true,
            "first":{"path":root.join(name),"sha256":digest(&bytes)},
            "second":{"path":repeat,"sha256":digest(&bytes)}}));
    }
    let revision = format!("{id:040x}");
    let version = format!("0.1.{id}");
    let dependencies =
        json!({"packages":[{"name":"agent-ix-semantic-compiler","version":version}]});
    let adapters = ["compiler-frontend", "rust-backend", "typescript-backend"];
    let recovery = |passed: bool, restored: bool| {
        json!({
            "candidatePassed":passed,"baselineRestored":restored,"rollbackDigestRefused":!restored,
            "candidateWithdrawn":true,"originalArchivesRetrievable":true,"baselineCompilerSha256":binary["sha256"],
        })
    };
    for (name, value) in [
        ("provenance", json!({"candidate":{"revision":revision,"compilerVersion":version,
            "archive":compiler,"binary":binary,"bundle":{"archive":bundle}},"baseline":{"archive":baseline,"binary":binary},
            "canaries":canaries,"irContract":"2.0.0"})),
        ("dependencies", json!({"candidateCompilerBuild":dependencies,"baselineCompilerBuild":dependencies,
            "installedCanaryDependencies":inventories,
            "bundleComponents":[{"name":"serde","version":"1.0.230"}]})),
        ("corpus", json!({"exitCode":0,"cases":1,"adapters":adapters.map(|name|
            json!({"adapter":name,"matched":1,"failed":0,"unmet":0}))})),
        ("corpus-bindings", json!(adapters.map(|name|
            json!({"adapter":name,"compilerArchiveSha256":compiler["sha256"],"executableSha256":binary["sha256"]})))),
        ("schema-sites", json!({"bundles":1,"adapters":{"compiler-frontend":{"agree":1,"differ":0},
            "typescript-backend":{"agree":1,"differ":0}}})),
        ("python-route", json!(["python-pydantic-v2", "python-dataclass"].map(|target|
            json!({"document":"model.json","target":target,"status":0,"equal":true,"message":""})))),
        ("rollback",json!({"qualification":recovery(true,true),"failedCandidateControl":recovery(false,true),
            "substitutedBaselineControl":recovery(true,false)})),
        ("reproducibility",json!(pairs)),
    ] {
        write(name, &serde_json::to_vec(&value)?)?;
    }
    write(
        "parity",
        b"1/1 documents agree; 0 divergence rows, 0 unadjudicated\n\
test compatibility_gate_requires_full_package_agreement ... ok\n\
test the_generated_json_schema_decides_every_row ... ok\n\
test the_generated_typescript_validators_decide_every_row ... ok\n\
test the_generated_dataclass_models_decide_every_row ... ok\n\
test the_generated_pydantic_models_decide_every_row ... ok\n\
test the_generated_rust_crate_decides_every_row ... ok\n\
\xe2\x9c\x93 test/conformance-corpus.test.ts (fixture)\n\
Archived compatibility checks completed\n",
    )?;
    write_json(
        &root.join("qualification-inputs.json"),
        &json!({
            "sourceRevision":revision,"compilerVersion":version,"trackedInputs":["Cargo.lock"],
            "subjects":subjects,"technicalHolds":[],
            "authorWorkflows":{"x86_64-linux":{"bundleSha256":bundle["sha256"],"failure":null}}
        }),
    )
}
