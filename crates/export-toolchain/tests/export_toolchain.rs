//! The pinned toolchain refuses a missing or altered artifact.

use std::{collections::BTreeSet, fs, path::Path};

use agent_ix_export_toolchain::{fetch, verify, Artifact, Error, Kind, Lock, LOCK};
use ix_trace_rs::trace;

/// sha256 of the bytes `pinned\n`.
const PINNED: &str = "dbdbfc4eea60c31dfdb68830dcf4393aa7e1fb5b64af6377e444c6c42e909203";

fn artifact(source: &Path) -> Artifact {
    Artifact {
        name: "tool".to_owned(),
        version: "1".to_owned(),
        platform: "any".to_owned(),
        kind: Kind::File,
        url: format!("file://{}", source.display()),
        sha256: PINNED.to_owned(),
        role: None,
    }
}

#[trace("TC-2660", "FR-193-AC-2")]
#[test]
fn tc_2660_a_missing_or_altered_artifact_is_refused() {
    let dir = tempfile::tempdir().expect("scratch");
    let source = dir.path().join("tool.jar");
    let cache = dir.path().join("cache");
    fs::write(&source, "pinned\n").expect("source");
    let pinned = artifact(&source);

    assert!(matches!(verify(&pinned, &cache), Err(Error::Missing(_))));
    let found = fetch(&pinned, &cache).expect("the pinned file installs");
    verify(&pinned, &cache).expect("the installed file verifies");

    fs::write(&found.file, "altered\n").expect("alter");
    assert!(matches!(verify(&pinned, &cache), Err(Error::Digest { .. })));

    fs::write(&source, "altered\n").expect("alter the source");
    assert!(matches!(fetch(&pinned, &cache), Err(Error::Digest { .. })));
    let left: Vec<_> = fs::read_dir(&cache)
        .expect("cache")
        .map(|entry| entry.expect("entry").file_name())
        .filter(|name| name.to_string_lossy().starts_with(".staging"))
        .collect();
    assert!(left.is_empty(), "no partial entry is left: {left:?}");
}

#[trace("TC-2674", "FR-193-AC-1")]
#[test]
fn tc_2674_the_lock_pins_one_version_of_each_tool_for_each_platform() {
    let lock = Lock::parse(LOCK).expect("the committed lock");
    for platform in ["darwin-arm64", "linux-x64"] {
        let names: Vec<_> = lock
            .for_platform(platform)
            .map(|a| (a.name.as_str(), a.version.as_str()))
            .collect();
        let unique: BTreeSet<_> = names.iter().collect();
        assert_eq!(unique.len(), names.len(), "{platform} pins a file twice");
        for required in [
            ("jdk", "25.0.5.1+2"),
            ("dotnet-sdk", "10.0.405"),
            ("jsonschema2pojo-cli", "1.3.3"),
            ("jackson-databind", "2.23.1"),
            ("corvus.json.cli", "5.8.15"),
            ("corvus.text.json", "5.8.15"),
        ] {
            assert!(names.contains(&required), "{platform} lacks {required:?}");
        }
    }
    assert!(lock.artifacts.iter().all(|a| a.url.starts_with("https://")));
}
