//! Real packages of the fixture module, built once and then tampered with.
use super::{read, refused, stage, successful, tool, write, Value};
use agent_ix_semantic_compiler::module_package::{NativeRelease, Origin, Provenance};
use ix_trace_rs::trace;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::OnceLock,
};

/// A module repository, its npm archive, the codec wheel and one bundle.
pub struct Staged {
    root: PathBuf,
}

pub fn commit(repository: &Path) {
    let git = || {
        let mut command = Command::new("git");
        command.current_dir(repository).args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ]);
        command
    };
    successful(git().args(["init", "--quiet"]));
    successful(git().args(["add", "--all"]));
    successful(git().args(["commit", "--quiet", "--message=fixture"]));
}

/// The codec wheel, built once for every test in this program.
pub fn codec() -> &'static Path {
    static CODEC: OnceLock<PathBuf> = OnceLock::new();
    CODEC.get_or_init(|| {
        let out = Path::new(env!("CARGO_TARGET_TMPDIR")).join("module-codec");
        let _ = fs::remove_dir_all(&out);
        let report = successful(tool().args(["codec", "--out"]).arg(&out));
        PathBuf::from(String::from_utf8(report).unwrap().trim())
    })
}

pub fn only_file(directory: &Path) -> PathBuf {
    let files: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    files[0].clone()
}

impl Staged {
    fn get() -> &'static Self {
        static STAGED: OnceLock<Staged> = OnceLock::new();
        STAGED.get_or_init(|| {
            let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("module-package");
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("npm")).unwrap();
            let staged = Self { root };
            stage(&staged.path("module"));
            commit(&staged.path("module"));
            successful(
                Command::new("npm")
                    .args(["pack", "--ignore-scripts", "--pack-destination"])
                    .arg(staged.path("npm"))
                    .current_dir(staged.path("module")),
            );
            staged.build(&staged.path("bundle"));
            staged
        })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn command(&self, name: &str) -> Command {
        release_command(
            name,
            &self.path("module"),
            &only_file(&self.path("npm")),
            codec(),
        )
    }

    fn build(&self, out: &Path) {
        successful(self.command("build").arg("--out").arg(out));
    }

    fn verify(&self, bundle: &Path) -> Output {
        self.command("verify")
            .arg("--bundle")
            .arg(bundle)
            .output()
            .unwrap()
    }
}

pub fn release_command(name: &str, repository: &Path, archive: &Path, codec: &Path) -> Command {
    let mut command = tool();
    command
        .args([name, "--repository"])
        .arg(repository)
        .arg("--archive")
        .arg(archive)
        .arg("--codec")
        .arg(codec);
    command
}

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![root.to_owned()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let name = path.strip_prefix(root).unwrap().to_owned();
                found.insert(name, fs::read(path).unwrap());
            }
        }
    }
    found
}

/// A private copy of the staged bundle and one of its unpacked archives.
struct Tampered {
    root: tempfile::TempDir,
    language: &'static str,
}

impl Tampered {
    fn new(language: &'static str) -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("bundle")).unwrap();
        for (name, bytes) in files(&Staged::get().path("bundle")) {
            fs::write(root.path().join("bundle").join(name), bytes).unwrap();
        }
        let copy = Self { root, language };
        let contents = copy.contents();
        fs::create_dir(&contents).unwrap();
        if language == "python" {
            successful(
                Command::new("python3")
                    .args(["-I", "-m", "zipfile", "-e"])
                    .arg(copy.archive())
                    .arg(&contents),
            );
        } else {
            successful(
                Command::new("tar")
                    .arg("-xzf")
                    .arg(copy.archive())
                    .arg("-C")
                    .arg(&contents),
            );
        }
        copy
    }

    fn bundle(&self) -> PathBuf {
        self.root.path().join("bundle")
    }

    fn contents(&self) -> PathBuf {
        self.root.path().join("contents")
    }

    fn record(&self) -> Value {
        read(&self.bundle().join("native-release.json"))
    }

    fn archive(&self) -> PathBuf {
        let record = self.record();
        let path = &record["packages"][self.language]["archive"]["path"];
        self.bundle().join(path.as_str().unwrap())
    }

    /// The package's own files: the only entry of a tar archive, or the
    /// import package of a wheel.
    fn package(&self) -> PathBuf {
        if self.language == "python" {
            self.contents().join("agent_ix_widget_module")
        } else {
            only_file(&self.contents())
        }
    }

    /// Replace one text in one file of the package.
    fn edit(&self, file: &Path, from: &str, to: &str) {
        let text = fs::read_to_string(file).unwrap();
        assert!(text.contains(from), "{}: {from}", file.display());
        fs::write(file, text.replace(from, to)).unwrap();
    }

    /// Pack the contents again and record the correct new checksum.
    fn repack(&self, record_members: bool) {
        let archive = self.archive();
        fs::remove_file(&archive).unwrap();
        if self.language == "python" {
            successful(
                Command::new("python3")
                    .args(["-I", "-m", "zipfile", "-c"])
                    .arg(&archive)
                    .arg(".")
                    .current_dir(self.contents()),
            );
        } else {
            let package = only_file(&self.contents());
            successful(
                Command::new("tar")
                    .arg("-czf")
                    .arg(&archive)
                    .arg(package.file_name().unwrap())
                    .current_dir(self.contents()),
            );
        }
        let mut record = self.record();
        let package = &mut record["packages"][self.language];
        let digest = Sha256::digest(fs::read(&archive).unwrap());
        package["archive"]["sha256"] = json!(format!("{digest:x}"));
        if record_members {
            package["members"] = files(&self.contents())
                .into_keys()
                .map(|name| name.to_string_lossy().into_owned())
                .collect();
        }
        write(&self.bundle().join("native-release.json"), &record);
    }

    fn refused(&self, check: &str) -> String {
        refused(Staged::get().verify(&self.bundle()), check)
    }
}

const LANGUAGES: [&str; 3] = ["rust", "typescript", "python"];

#[trace("TC-2613", "FR-191-AC-3", "FR-191-AC-7")]
#[test]
fn packages_carry_the_release_identity_and_its_provenance() {
    let staged = Staged::get();
    let record: NativeRelease =
        serde_json::from_value(read(&staged.path("bundle/native-release.json"))).unwrap();
    let provenance = &record.provenance;
    assert_eq!(provenance.module.package, "agent-ix/widget-module");
    assert_eq!(provenance.module.release_version, "0.0.0");
    assert_eq!(provenance.module.contract_version, "0.3.0");
    assert_eq!(provenance.archive.origin, Origin::Local);
    let head = |root: &Path| {
        let commit = successful(
            Command::new("git")
                .args(["rev-parse", "HEAD"])
                .current_dir(root),
        );
        String::from_utf8(commit).unwrap().trim().to_owned()
    };
    assert_eq!(provenance.module.commit, head(&staged.path("module")));
    assert_eq!(
        provenance.compiler.commit,
        head(Path::new(env!("CARGO_MANIFEST_DIR")))
    );
    let compiler = fs::read(env!("CARGO_BIN_EXE_semantic-compiler")).unwrap();
    assert_eq!(
        provenance.compiler.sha256,
        format!("{:x}", Sha256::digest(compiler))
    );
    for language in LANGUAGES {
        let copy = Tampered::new(language);
        let packed: Provenance =
            serde_json::from_value(read(&copy.package().join("native-provenance.json"))).unwrap();
        assert_eq!(packed, *provenance, "{language}");
        let package = copy.package();
        match language {
            "rust" => {
                assert_eq!(package.file_name().unwrap(), "agent-ix-widget-module-0.0.0");
                let manifest = fs::read_to_string(package.join("Cargo.toml")).unwrap();
                for line in [
                    "name = \"agent-ix-widget-module\"",
                    "version = \"0.0.0\"",
                    "license = \"AGPL-3.0-or-later\"",
                ] {
                    assert!(manifest.lines().any(|found| found == line), "{line}");
                }
            }
            "typescript" => {
                let manifest = read(&package.join("package.json"));
                assert_eq!(
                    manifest["name"],
                    "@agent-ix/semantic-agent-ix__widget-module"
                );
                assert_eq!(manifest["version"], "0.0.0");
                assert_eq!(manifest["license"], "AGPL-3.0-or-later");
                let exports = manifest["exports"].as_object().unwrap();
                assert!(exports.contains_key("."));
                for entry in exports.values() {
                    let types = entry["types"].as_str().unwrap();
                    let module = entry["default"].as_str().unwrap();
                    assert!(types.ends_with(".d.ts") && module.ends_with(".js"));
                    assert!(package.join(types).is_file() && package.join(module).is_file());
                }
                for name in files(&package).into_keys() {
                    let name = name.to_string_lossy();
                    assert!(!name.ends_with(".ts") || name.ends_with(".d.ts"), "{name}");
                }
            }
            _ => {
                let info = copy
                    .contents()
                    .join("agent_ix_widget_module-0.0.0.dist-info");
                let metadata = fs::read_to_string(info.join("METADATA")).unwrap();
                for line in [
                    "Name: agent-ix-widget-module",
                    "Version: 0.0.0",
                    "License-Expression: AGPL-3.0-or-later",
                    "Requires-Dist: pydantic>=2.12.5,<3",
                    "Provides-Extra: dataclass",
                    "Requires-Dist: agent-ix-module-dataclass~=0.1.0; extra == \"dataclass\"",
                ] {
                    assert!(metadata.lines().any(|found| found == line), "{line}");
                }
                for profile in ["pydantic", "dataclass"] {
                    assert!(package.join(profile).join("ObjectPart.py").is_file());
                }
            }
        }
    }
}

#[trace("TC-2614", "FR-191-AC-4", "FR-191-AC-5")]
#[test]
fn installed_types_return_every_record_unchanged() {
    let staged = Staged::get();
    let verified = staged.verify(&staged.path("bundle"));
    assert!(
        verified.status.success(),
        "{}",
        String::from_utf8_lossy(&verified.stderr)
    );
    // A package whose validator returns another record passes every check
    // that does not run it.
    let copy = Tampered::new("typescript");
    fs::write(
        copy.package().join("index.js"),
        "import { validateObjectPart as validate } from \"./validators.js\";\n\
         export * from \"./validators.js\";\n\
         export const validateObjectPart = (record) => {\n\
         const result = validate(record);\n\
         return result.ok ? { ...result, value: {} } : result;\n\
         };\n",
    )
    .unwrap();
    copy.repack(true);
    let detail = copy.refused("round-trip");
    assert!(
        detail.contains("typescript ObjectPart returned {}"),
        "{detail}"
    );
}

#[trace("TC-2615", "FR-191-AC-6", "FR-191-CON-2")]
#[test]
fn a_changed_bundle_is_refused_by_the_check_that_covers_it() {
    for language in LANGUAGES {
        let copy = Tampered::new(language);
        let archive = copy.archive();
        let mut bytes = fs::read(&archive).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 1;
        fs::write(&archive, bytes).unwrap();
        copy.refused("checksum");
        fs::remove_file(&archive).unwrap();
        copy.refused("missing-archive");

        let copy = Tampered::new(language);
        fs::write(copy.package().join("added.txt"), "added").unwrap();
        copy.repack(false);
        let detail = copy.refused("contents");
        assert!(detail.contains("added.txt is not recorded"), "{detail}");

        let copy = Tampered::new(language);
        copy.edit(
            &copy.package().join("native-provenance.json"),
            "\"releaseVersion\": \"0.0.0\"",
            "\"releaseVersion\": \"0.0.1\"",
        );
        copy.repack(true);
        copy.refused("provenance");

        let copy = Tampered::new(language);
        let manifest = match language {
            "rust" => copy.package().join("Cargo.toml"),
            "typescript" => copy.package().join("package.json"),
            _ => copy
                .contents()
                .join("agent_ix_widget_module-0.0.0.dist-info/METADATA"),
        };
        copy.edit(&manifest, "widget-module", "other-module");
        copy.repack(true);
        let detail = copy.refused("identity");
        assert!(detail.contains("other-module"), "{detail}");

        let copy = Tampered::new(language);
        let package = copy.package();
        match language {
            "rust" => copy.edit(
                &package.join("src/lib.rs"),
                "pub use crate::types::object_part::ObjectPart;\n",
                "",
            ),
            "typescript" => copy.edit(&package.join("index.d.ts"), "ObjectPart", "Removed"),
            _ => fs::remove_file(package.join("dataclass/ObjectPart.py")).unwrap(),
        }
        copy.repack(true);
        let detail = copy.refused("inventory");
        assert!(detail.contains("ObjectPart"), "{detail}");
    }
}

#[trace("TC-2616", "FR-191-AC-8")]
#[test]
fn two_builds_of_one_release_are_identical() {
    let staged = Staged::get();
    let other = tempfile::tempdir().unwrap();
    let bundle = other.path().join("elsewhere/bundle");
    staged.build(&bundle);
    let (first, second) = (files(&staged.path("bundle")), files(&bundle));
    assert_eq!(first.len(), 4);
    assert!(first.keys().eq(second.keys()));
    for (name, bytes) in &first {
        assert!(*bytes == second[name], "{} differs", name.display());
    }
}

#[trace("TC-2617", "FR-191-AC-9")]
#[test]
fn a_build_takes_the_pinned_codec_wheel_only() {
    let name = codec().file_name().unwrap().to_str().unwrap();
    let platform = if cfg!(target_os = "macos") {
        "macosx_"
    } else {
        "linux_"
    };
    let prefix = format!("agent_ix_module_dataclass-0.1.0-cp313-cp313-{platform}");
    assert!(
        name.starts_with(&prefix) && name.ends_with(".whl"),
        "{name}"
    );

    let staged = Staged::get();
    let root = tempfile::tempdir().unwrap();
    let repository = root.path().join("module");
    stage(&repository);
    let file = repository.join("native/declarations.json");
    let mut inputs = read(&file);
    inputs["codec"] = json!({"path":name,"sha256":"0".repeat(64)});
    write(&file, &inputs);
    commit(&repository);
    let out = root.path().join("bundle");
    let output = release_command(
        "build",
        &repository,
        &only_file(&staged.path("npm")),
        codec(),
    )
    .arg("--out")
    .arg(&out)
    .output()
    .unwrap();
    let detail = refused(output, "codec");
    assert!(detail.contains("not the wheel the module pins"), "{detail}");
    assert!(!out.exists());
}
