//! NFR-033: qualified toolchain and licensed dependencies.
//!
//! These tests read the crate manifest and the licence files, and assert the posture
//! NFR-033 fixes. They deliberately parse the manifest as text rather than
//! through `cargo metadata`, so a scratch copy of the manifest with a planted
//! caret specifier (pointed at through `EXTRACTION_FRONTEND_MANIFEST`) turns
//! the test red without touching the tree.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use ix_trace_rs::trace;

const PACKAGE: &str = "agent-ix-extraction-frontend";

fn crate_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn workspace_dir() -> PathBuf {
    crate_dir()
        .parent()
        .and_then(Path::parent)
        .expect("crate sits two levels below the workspace root")
        .to_path_buf()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The manifest under test: the committed one, or a scratch copy named by
/// `EXTRACTION_FRONTEND_MANIFEST` (the falsification hook of Task-127).
fn manifest_text() -> String {
    let path = std::env::var_os("EXTRACTION_FRONTEND_MANIFEST")
        .map(PathBuf::from)
        .unwrap_or_else(|| crate_dir().join("Cargo.toml"));
    read(&path)
}

/// The lines of one `[section]` of a TOML document, comments and blanks
/// dropped, up to the next section header.
fn section(text: &str, header: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut inside = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.starts_with('[') && !line.starts_with("[[") || line.starts_with("[[") {
            inside = line == header;
            continue;
        }
        if inside && !line.is_empty() && !line.starts_with('#') {
            lines.push(line.to_string());
        }
    }
    lines
}

/// `key = "value"` lookup inside a list of section lines.
fn key(lines: &[String], name: &str) -> Option<String> {
    lines.iter().find_map(|line| {
        let (k, v) = line.split_once('=')?;
        (k.trim() == name).then(|| v.trim().to_string())
    })
}

fn quoted(value: &str) -> Option<String> {
    let v = value.trim();
    v.strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .map(str::to_string)
}

fn cargo() -> Command {
    let mut cmd = Command::new("cargo");
    cmd.current_dir(workspace_dir());
    cmd
}

type LockKey = (String, String, String);
type ResolverRewriteRules = (
    BTreeMap<String, String>,
    BTreeMap<String, BTreeSet<LockKey>>,
);

fn git(args: &[&str]) -> String {
    let output = Command::new("git")
        .current_dir(workspace_dir())
        .args(args)
        .output()
        .expect("spawn git");
    assert!(
        output.status.success(),
        "git {args:?} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("git output is UTF-8")
}

fn lock_base() -> String {
    std::env::var("EXTRACTION_LOCK_BASE").unwrap_or_else(|_| {
        git(&["merge-base", "HEAD", "origin/main"])
            .trim()
            .to_string()
    })
}

fn git_file(revision: &str, path: &str) -> String {
    git(&["show", &format!("{revision}:{path}")])
}

fn workspace_members(manifest: &str) -> Vec<String> {
    key(&section(manifest, "[workspace]"), "members")
        .expect("workspace members")
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect()
}

fn dependency_revision(manifest: &str, dependency: &str) -> Option<String> {
    manifest.lines().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        if name.trim() != dependency {
            return None;
        }
        value
            .split("rev = \"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .map(str::to_string)
    })
}

/// The revision the members move `dependency` to, or `None` when the change
/// leaves its declared revisions as they are.
fn shared_pin_move(
    base_manifests: &BTreeMap<String, String>,
    current_manifests: &BTreeMap<String, String>,
    dependency: &str,
) -> Result<Option<String>, String> {
    let revisions = |manifests: &BTreeMap<String, String>| {
        manifests
            .values()
            .filter_map(|manifest| dependency_revision(manifest, dependency))
            .collect::<BTreeSet<_>>()
    };
    let current = revisions(current_manifests);
    if current == revisions(base_manifests) {
        return Ok(None);
    }
    if current.len() != 1 {
        return Err(format!(
            "{dependency} pins did not move together to one revision: {current:?}"
        ));
    }
    Ok(current.into_iter().next())
}

/// NFR-033-AC-1 for one change: with no move of `dependency` there is nothing
/// to compare; with one, the lock resolves the declared revision and holds no
/// other change than the move forces.
fn check_pin_move(
    base_manifests: &BTreeMap<String, String>,
    current_manifests: &BTreeMap<String, String>,
    base_lock: &str,
    current_lock: &str,
    dependency: &str,
) -> Result<(), String> {
    let Some(revision) = shared_pin_move(base_manifests, current_manifests, dependency)? else {
        return Ok(());
    };
    let resolved = lock_entries(current_lock)
        .into_keys()
        .filter(|(name, _, _)| name == dependency)
        .map(|(_, _, source)| source)
        .collect::<Vec<_>>();
    if !matches!(resolved.as_slice(), [source] if source.ends_with(&format!("#{revision}"))) {
        return Err(format!(
            "Cargo.lock does not resolve {dependency} to {revision} alone: {resolved:?}"
        ));
    }
    lock_delta_matches_pin_move(
        base_lock,
        &without_declared_additions(base_manifests, current_manifests, base_lock, current_lock),
        &BTreeSet::from([dependency.to_string()]),
    )
}

/// The dependency names a member manifest declares, over every dependency table.
fn declared_dependencies(manifest: &str) -> BTreeSet<String> {
    let mut table = false;
    let mut names = BTreeSet::new();
    for line in manifest.lines().map(str::trim) {
        if let Some(header) = line.strip_prefix('[') {
            table = header.trim_end_matches(']').ends_with("dependencies");
        } else if table && !line.starts_with('#') {
            if let Some((name, _)) = line.split_once('=') {
                names.insert(name.trim().trim_end_matches(".workspace").to_string());
            }
        }
    }
    names
}

/// `current_lock` without the entry of a workspace member the change adds, and
/// without the dependency lines a member gained because the change declares them
/// in its manifest, on an added member or a package the base lock already holds.
fn without_declared_additions(
    base_manifests: &BTreeMap<String, String>,
    current_manifests: &BTreeMap<String, String>,
    base_lock: &str,
    current_lock: &str,
) -> String {
    let added: BTreeSet<String> = current_manifests
        .iter()
        .filter(|(path, _)| !base_manifests.contains_key(*path))
        .filter_map(|(_, manifest)| key(&section(manifest, "[package]"), "name"))
        .map(|name| name.trim_matches('"').to_string())
        .collect();
    let locked: BTreeSet<String> = lock_entries(base_lock)
        .into_keys()
        .map(|(name, _, _)| name)
        .chain(added.iter().cloned())
        .collect();
    let mut result = current_lock.to_string();
    // A member has no source.
    for ((name, _, source), entry) in lock_entries(current_lock) {
        if source.is_empty() && added.contains(&name) {
            result = result.replace(&entry, "");
        }
    }
    for (path, manifest) in current_manifests {
        let Some(before) = base_manifests.get(path) else {
            continue;
        };
        let Some(member) = key(&section(manifest, "[package]"), "name") else {
            continue;
        };
        let old = declared_dependencies(before);
        let Some(entry) = lock_entries(current_lock)
            .into_iter()
            .find(|((name, _, _), _)| member.trim_matches('"') == name)
            .map(|(_, entry)| entry)
        else {
            continue;
        };
        let mut kept = entry.clone();
        for name in declared_dependencies(manifest)
            .difference(&old)
            .filter(|name| locked.contains(*name))
        {
            kept = kept.replace(&format!("\n \"{name}\","), "");
        }
        result = result.replace(&entry, &kept);
    }
    result
}

#[trace("TC-1320", "NFR-033-AC-1")]
#[test]
fn tc_1320_an_added_member_brings_its_entry_and_declared_edges() {
    let manifest = |name: &str, dependencies: String| {
        (
            format!("{name}/Cargo.toml"),
            format!("[package]\nname = \"{name}\"\n\n[dependencies]\n{dependencies}"),
        )
    };
    let pin = |revision: &str| {
        format!("pin = {{ git = \"https://example.invalid/pin\", rev = \"{revision}\" }}\n")
    };
    let base = BTreeMap::from([manifest("member", pin("old"))]);
    let added = manifest("added", "shared = \"=1.0.0\"\n".to_string());
    let declaring = format!("{}added = {{ path = \"../added\" }}\n", pin("new"));
    let current = BTreeMap::from([manifest("member", declaring), added.clone()]);
    let undeclaring = BTreeMap::from([manifest("member", pin("new")), added]);
    let edges = "dependencies = [\n \"pin\",";
    let lock = format!(
        "{}\n[[package]]\nname = \"added\"\nversion = \"0.1.0\"\ndependencies = [\n \"shared\",\n]\n",
        MOVED_LOCK.replacen(edges, "dependencies = [\n \"added\",\n \"pin\",", 1)
    );
    let check = |current: &BTreeMap<String, String>, lock: &str| {
        check_pin_move(&base, current, BASE_LOCK, lock, "pin")
    };
    check(&current, &lock).expect("the added member and the edge to it");

    let unrelated = format!("{lock}\n[[package]]\nname = \"unreached\"\nversion = \"1.0.0\"\n");
    for (current, lock, reason) in [
        (&current, &unrelated, "unreached"),
        (&undeclaring, &lock, "member"),
    ] {
        let error = check(current, lock).expect_err(reason);
        assert_eq!(error, format!("unrelated Cargo.lock entry moved: {reason}"));
    }
}

#[trace("TC-1320", "NFR-033-AC-1")]
#[test]
fn tc_1320_a_declared_dependency_on_a_locked_package_is_not_a_pin_move_change() {
    let manifest = |dependencies: &str| {
        BTreeMap::from([(
            "member/Cargo.toml".to_string(),
            format!("[package]\nname = \"member\"\n\n[dependencies]\n{dependencies}"),
        )])
    };
    let member = "\"pin\",\n \"shared\",\n \"trace\",\n";
    assert!(MOVED_LOCK.contains(member));
    let current = MOVED_LOCK.replacen(member, &format!("{member} \"shared-two\",\n"), 1);
    let base = format!("{BASE_LOCK}\n[[package]]\nname = \"shared-two\"\nversion = \"1.0.0\"\n");
    let strip = |declared: &str| {
        without_declared_additions(&manifest(""), &manifest(declared), &base, &current)
    };
    assert_eq!(strip("shared-two = \"=1.0.0\"\n"), MOVED_LOCK);
    assert_eq!(strip(""), current);
}

fn lock_entries(lock: &str) -> BTreeMap<LockKey, String> {
    lock.split("[[package]]")
        .skip(1)
        .filter_map(|section| {
            let field = |name: &str| {
                section.lines().find_map(|line| {
                    let (key, value) = line.split_once('=')?;
                    (key.trim() == name).then(|| quoted(value)).flatten()
                })
            };
            Some((
                (
                    field("name")?,
                    field("version")?,
                    field("source").unwrap_or_default(),
                ),
                format!("[[package]]{}", section.trim_end()),
            ))
        })
        .collect()
}

fn dependency_values(entry: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut result = BTreeMap::new();
    let mut in_dependencies = false;
    for line in entry.lines() {
        let trimmed = line.trim();
        if trimmed == "dependencies = [" {
            in_dependencies = true;
        } else if in_dependencies && trimmed == "]" {
            in_dependencies = false;
        } else if in_dependencies {
            if let Some(value) = quoted(trimmed.trim_end_matches(',')) {
                if let Some(name) = value.split_whitespace().next() {
                    result
                        .entry(name.to_string())
                        .or_insert_with(BTreeSet::new)
                        .insert(value);
                }
            }
        }
    }
    result
}

fn resolver_rewrite_rules(
    old: &BTreeMap<LockKey, String>,
    new: &BTreeMap<LockKey, String>,
    moved_pins: &BTreeSet<String>,
) -> Result<ResolverRewriteRules, String> {
    let mut deversions = BTreeMap::new();
    let mut removals = BTreeMap::new();
    for package in moved_pins {
        let old_packages = old
            .iter()
            .filter(|((name, _, _), _)| name == package)
            .map(|(_, entry)| dependency_values(entry))
            .collect::<Vec<_>>();
        let new_packages = new
            .iter()
            .filter(|((name, _, _), _)| name == package)
            .map(|(_, entry)| dependency_values(entry))
            .collect::<Vec<_>>();
        if old_packages.len() != 1 || new_packages.len() != 1 {
            return Err(format!("expected one old and new lock entry for {package}"));
        }
        let old_values = &old_packages[0];
        let new_values = &new_packages[0];
        for name in old_values
            .keys()
            .chain(new_values.keys())
            .collect::<BTreeSet<_>>()
        {
            let before = old_values.get(name);
            let after = new_values.get(name);
            if before == after {
                continue;
            }

            let Some(before_values) = before else {
                // A dependency the moved pin gained. `added_by_moved_pins`
                // says which new lock entries that admits.
                continue;
            };
            if after != Some(&BTreeSet::from([name.clone()])) {
                return Err(format!(
                    "unexpected resolver rewrite for {name}: {before:?} -> {after:?}"
                ));
            }

            let old_keys = old
                .keys()
                .filter(|(entry_name, _, _)| entry_name == name)
                .cloned()
                .collect::<BTreeSet<_>>();
            let new_keys = new
                .keys()
                .filter(|(entry_name, _, _)| entry_name == name)
                .cloned()
                .collect::<BTreeSet<_>>();
            let removed = old_keys
                .difference(&new_keys)
                .cloned()
                .collect::<BTreeSet<_>>();
            let added = new_keys
                .difference(&old_keys)
                .cloned()
                .collect::<BTreeSet<_>>();
            if removed.len() != 1 || !added.is_empty() || old_keys.len() != 2 || new_keys.len() != 1
            {
                return Err(format!("{name} did not lose exactly one duplicate source"));
            }

            let referenced_old_keys = before_values
                .iter()
                .filter_map(|value| value.split_whitespace().nth(1))
                .flat_map(|version| {
                    old_keys
                        .iter()
                        .filter(move |(_, entry_version, _)| entry_version == version)
                        .cloned()
                })
                .collect::<BTreeSet<_>>();
            if referenced_old_keys != removed {
                return Err(format!(
                    "removed {name} source is not the exact source named by the moved pin"
                ));
            }
            let surviving_version = new_keys
                .iter()
                .next()
                .expect("one surviving source")
                .1
                .clone();
            deversions.insert(name.clone(), surviving_version);
            removals.insert(name.clone(), removed);
        }
    }
    Ok((deversions, removals))
}

/// The lock entry a dependency value (`name`, `name version` or
/// `name version (source)`) names.
fn is_named_by(key: &LockKey, value: &str) -> bool {
    let (name, version, source) = key;
    let mut parts = value.split_whitespace();
    parts.next() == Some(name.as_str())
        && parts.next().is_none_or(|part| part == version)
        && parts.next().is_none_or(|part| {
            source
                .strip_prefix(part.trim_matches(['(', ')']))
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('#'))
        })
}

/// The entries new in the lock that a moved pin reaches through new entries
/// only. An entry the base lock holds is not followed: it may not change.
fn added_by_moved_pins(
    old: &BTreeMap<LockKey, String>,
    new: &BTreeMap<LockKey, String>,
    moved_pins: &BTreeSet<String>,
) -> BTreeSet<LockKey> {
    let mut added = BTreeSet::new();
    let mut open = new
        .iter()
        .filter(|((name, _, _), _)| moved_pins.contains(name))
        .map(|(_, entry)| entry)
        .collect::<Vec<_>>();
    while let Some(entry) = open.pop() {
        for value in dependency_values(entry).into_values().flatten() {
            for (key, reached) in new {
                if !old.contains_key(key)
                    && is_named_by(key, &value)
                    && !moved_pins.contains(&key.0)
                    && added.insert(key.clone())
                {
                    open.push(reached);
                }
            }
        }
    }
    added
}

fn normalize_resolver_references(entry: &str, deversions: &BTreeMap<String, String>) -> String {
    let mut normalized = Vec::new();
    let mut in_dependencies = false;
    for line in entry.lines() {
        let trimmed = line.trim();
        if trimmed == "dependencies = [" {
            in_dependencies = true;
            normalized.push(line.to_string());
        } else if in_dependencies && trimmed == "]" {
            in_dependencies = false;
            normalized.push(line.to_string());
        } else if in_dependencies {
            if let Some(value) = quoted(trimmed.trim_end_matches(',')) {
                let name = value.split_whitespace().next().unwrap_or_default();
                if deversions
                    .get(name)
                    .is_some_and(|version| value == format!("{name} {version}"))
                {
                    let indent = line.len() - line.trim_start().len();
                    normalized.push(format!("{}\"{name}\",", &line[..indent]));
                } else {
                    normalized.push(line.to_string());
                }
            } else {
                normalized.push(line.to_string());
            }
        } else {
            normalized.push(line.to_string());
        }
    }
    normalized.join("\n")
}

fn lock_delta_matches_pin_move(
    base_lock: &str,
    current_lock: &str,
    moved_pins: &BTreeSet<String>,
) -> Result<(), String> {
    let old = lock_entries(base_lock);
    let new = lock_entries(current_lock);
    let (deversions, removals) = resolver_rewrite_rules(&old, &new, moved_pins)?;
    let additions = added_by_moved_pins(&old, &new, moved_pins);
    let resolver_names: BTreeSet<_> = removals.keys().cloned().collect();
    let names: BTreeSet<_> = old
        .keys()
        .chain(new.keys())
        .map(|(name, _, _)| name.clone())
        .collect();

    for name in names {
        if moved_pins.contains(&name) {
            continue;
        }
        if resolver_names.contains(&name) {
            let old_keys = old
                .keys()
                .filter(|(entry_name, _, _)| entry_name == &name)
                .cloned()
                .collect::<BTreeSet<_>>();
            let new_keys = new
                .keys()
                .filter(|(entry_name, _, _)| entry_name == &name)
                .cloned()
                .collect::<BTreeSet<_>>();
            let actual_removed = old_keys
                .difference(&new_keys)
                .cloned()
                .collect::<BTreeSet<_>>();
            if removals.get(&name) != Some(&actual_removed) {
                return Err(format!("unexpected removed {name} lock source"));
            }
            if new_keys.difference(&old_keys).next().is_some() {
                return Err(format!("unexpected added {name} lock source"));
            }
            for key in &new_keys {
                let before = old
                    .get(key)
                    .ok_or_else(|| format!("surviving {name} source was added"))?;
                let after = new.get(key).expect("current source exists");
                if normalize_resolver_references(before, &deversions)
                    != normalize_resolver_references(after, &deversions)
                {
                    return Err(format!("surviving {name} lock entry changed"));
                }
            }
            continue;
        }

        let keys: BTreeSet<_> = old
            .keys()
            .chain(new.keys())
            .filter(|(entry_name, _, _)| entry_name == &name)
            .cloned()
            .collect();
        for key in keys {
            let before = old.get(&key);
            let after = new.get(&key);
            let unchanged = match (before, after) {
                (Some(before), Some(after)) => {
                    normalize_resolver_references(before, &deversions)
                        == normalize_resolver_references(after, &deversions)
                }
                (None, Some(_)) => additions.contains(&key),
                (None, None) => true,
                _ => false,
            };
            if !unchanged {
                return Err(format!("unrelated Cargo.lock entry moved: {name}"));
            }
        }
    }
    Ok(())
}

#[trace("TC-1320", "NFR-033-AC-1")]
#[test]
fn tc_1320_manifest_pins_toolchain() {
    let manifest = manifest_text();
    let package = section(&manifest, "[package]");
    assert_eq!(
        key(&package, "name").as_deref(),
        Some(&*format!("\"{PACKAGE}\""))
    );
    // CR-036-1: the supported minimum is the workspace's (cargo enforces every
    // member's `rust-version` under `--workspace`); the compiler is whatever
    // `rust-toolchain.toml` selects.
    assert_eq!(
        key(&package, "rust-version.workspace").as_deref(),
        Some("true"),
        "the crate inherits the workspace rust-version"
    );
    assert!(
        key(&package, "rust-version").is_none(),
        "no member-level rust-version override"
    );
    assert_eq!(
        key(&package, "license").as_deref(),
        Some("\"AGPL-3.0-or-later\"")
    );
    assert_eq!(key(&package, "publish").as_deref(), Some("false"));
    assert_eq!(key(&package, "edition").as_deref(), Some("\"2021\""));
}

#[trace("TC-1320", "NFR-033-AC-1")]
#[test]
fn tc_1320_shared_lock_move_is_scoped() {
    let base = lock_base();
    let manifests = |root: String, read_file: &dyn Fn(&str) -> String| {
        workspace_members(&root)
            .into_iter()
            .map(|member| format!("{member}/Cargo.toml"))
            .map(|path| (path.clone(), read_file(&path)))
            .collect::<BTreeMap<_, _>>()
    };
    let at_base = |path: &str| git_file(&base, path);
    let in_tree = |path: &str| read(&workspace_dir().join(path));
    check_pin_move(
        &manifests(at_base("Cargo.toml"), &at_base),
        &manifests(in_tree("Cargo.toml"), &in_tree),
        &at_base("Cargo.lock"),
        &in_tree("Cargo.lock"),
        "quire-rs",
    )
    .expect("a quire-rs move changes only the lock entries it forces");
}

/// A lock whose `pin` and `member` resolve two versions of `trace`.
const BASE_LOCK: &str = r#"version = 4

[[package]]
name = "member"
version = "0.1.0"
dependencies = [
 "pin",
 "shared",
 "trace 0.2.0",
]

[[package]]
name = "pin"
version = "1.0.0"
source = "git+https://example.invalid/pin?rev=old#old"
dependencies = [
 "shared",
 "trace 0.1.0",
]

[[package]]
name = "shared"
version = "1.0.0"
source = "registry+https://example.invalid/index"

[[package]]
name = "trace"
version = "0.1.0"
source = "git+https://example.invalid/trace#first"

[[package]]
name = "trace"
version = "0.2.0"
source = "git+https://example.invalid/trace#second"
"#;

/// [`BASE_LOCK`] after `pin` moves: it gains `gained`, which needs `nested`,
/// and joins `member` on one `trace`.
const MOVED_LOCK: &str = r#"version = 4

[[package]]
name = "gained"
version = "1.0.0"
source = "registry+https://example.invalid/index"
dependencies = [
 "nested",
]

[[package]]
name = "member"
version = "0.1.0"
dependencies = [
 "pin",
 "shared",
 "trace",
]

[[package]]
name = "nested"
version = "1.0.0"
source = "registry+https://example.invalid/index"

[[package]]
name = "pin"
version = "1.1.0"
source = "git+https://example.invalid/pin?rev=new#new"
dependencies = [
 "gained",
 "shared",
 "trace",
]

[[package]]
name = "shared"
version = "1.0.0"
source = "registry+https://example.invalid/index"

[[package]]
name = "trace"
version = "0.2.0"
source = "git+https://example.invalid/trace#second"
"#;

#[trace("TC-1320", "NFR-033-AC-1")]
#[test]
fn tc_1320_lock_move_controls() {
    let manifests = |revisions: &[&str]| {
        revisions
            .iter()
            .enumerate()
            .map(|(index, revision)| {
                (
                    format!("crates/member-{index}/Cargo.toml"),
                    format!(
                        "pin = {{ git = \"https://example.invalid/pin\", rev = \"{revision}\" }}\n"
                    ),
                )
            })
            .collect::<BTreeMap<_, _>>()
    };
    let base = manifests(&["old", "old"]);
    let moved = manifests(&["new", "new"]);
    let check = |current: &BTreeMap<String, String>, lock: &str| {
        check_pin_move(&base, current, BASE_LOCK, lock, "pin")
    };
    let edited = |lock: &str, from: &str, to: &str| {
        assert_eq!(lock.matches(from).count(), 1, "{from}");
        lock.replacen(from, to, 1)
    };
    let shared_moved = |lock: &str| {
        edited(
            lock,
            "name = \"shared\"\nversion = \"1.0.0\"",
            "name = \"shared\"\nversion = \"1.0.1\"",
        )
    };

    // No move: nothing is compared, whatever else the lock changes and
    // whether or not another member adopts the same revision.
    check(&base, BASE_LOCK).expect("no change");
    check(&base, &shared_moved(BASE_LOCK)).expect("a lock change without a pin move");
    check(&manifests(&["old", "old", "old"]), BASE_LOCK).expect("a new user of the pin");

    check(&moved, MOVED_LOCK).expect("a move with its resolver consequences");

    for (current, lock, reason) in [
        (
            manifests(&["old", "new"]),
            MOVED_LOCK.to_string(),
            "did not move together",
        ),
        (
            moved.clone(),
            BASE_LOCK.to_string(),
            "does not resolve pin to new",
        ),
        (
            moved.clone(),
            shared_moved(MOVED_LOCK),
            "unrelated Cargo.lock entry moved: shared",
        ),
        (
            moved.clone(),
            edited(MOVED_LOCK, "trace#second", "trace#third"),
            "trace did not lose exactly one duplicate source",
        ),
        (
            moved.clone(),
            format!("{MOVED_LOCK}\n[[package]]\nname = \"unreached\"\nversion = \"1.0.0\"\n"),
            "unrelated Cargo.lock entry moved: unreached",
        ),
        (
            moved.clone(),
            edited(MOVED_LOCK, " \"gained\",\n", ""),
            "unrelated Cargo.lock entry moved: gained",
        ),
    ] {
        let error = check(&current, &lock).expect_err(reason);
        assert!(error.contains(reason), "expected {reason:?}, got {error:?}");
    }
}

#[trace("TC-1325", "NFR-033-AC-6")]
#[test]
fn tc_1325_the_crate_ships_a_license_file_carrying_agpl() {
    let license = read(&crate_dir().join("LICENSE"));
    assert!(license.contains("GNU AFFERO GENERAL PUBLIC LICENSE"));
    assert!(license.contains("Version 3, 19 November 2007"));
}

#[trace("TC-1350", "NFR-033-AC-11")]
#[test]
fn tc_1350_crate_compiles_on_the_workspace_channel() {
    // Plain `cargo`: `rust-toolchain.toml` decides the channel.
    let out = cargo()
        .args(["check", "--locked", "--offline", "-p", PACKAGE])
        .output()
        .expect("spawn cargo check");
    assert!(
        out.status.success(),
        "cargo check --locked --offline -p {PACKAGE} failed (CR-036-1):\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[trace("TC-1329", "NFR-033-AC-10")]
#[test]
fn tc_1329_locked_offline_build_succeeds_from_a_warm_cache() {
    let out = cargo()
        .args(["build", "--locked", "--offline", "-p", PACKAGE])
        .output()
        .expect("spawn cargo build");
    assert!(
        out.status.success(),
        "cargo build --locked --offline failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// ---------------------------------------------------------------------------
// Task-138: the whole-crate gates (NFR-033-AC-4, AC-5, AC-7, AC-8)
// ---------------------------------------------------------------------------

/// `make -C <workspace> <target> <VAR=value>...`.
fn make(target: &str, assignments: &[&str]) -> std::process::Output {
    Command::new("make")
        .arg("-C")
        .arg(workspace_dir())
        .arg(target)
        .args(assignments)
        .output()
        .expect("spawn make")
}

fn output_text(output: &std::process::Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

#[trace("TC-1323", "NFR-033-AC-4")]
#[test]
#[ignore = "Static evidence: drives make and the network-backed cargo deny; run with --ignored"]
fn tc_1323_make_extraction_frontend_deny_passes_with_zero_errors_and_the_allowlist_is_the_permitted_set(
) {
    let output = make("extraction-frontend-deny", &[]);
    let text = output_text(&output);
    assert!(output.status.success(), "{text}");
    assert!(
        !text.lines().any(|l| l.starts_with("error")),
        "cargo deny reported an error:\n{text}"
    );
    for check in ["advisories ok", "bans ok", "licenses ok", "sources ok"] {
        assert!(
            text.contains(check),
            "cargo deny did not report `{check}`:\n{text}"
        );
    }

    let deny = read(&crate_dir().join("deny.toml"));
    let allow: Vec<String> = deny
        .lines()
        .skip_while(|l| l.trim() != "allow = [")
        .skip(1)
        .take_while(|l| l.trim() != "]")
        .filter_map(|l| quoted(l.trim().trim_end_matches(',')))
        .collect();
    assert_eq!(
        allow,
        [
            "MIT",
            "Apache-2.0",
            "BSD-2-Clause",
            "BSD-3-Clause",
            "CDLA-Permissive-2.0",
            "ISC",
            "Unicode-3.0",
            "Zlib",
        ],
        "the licence allowlist is exactly the permitted set"
    );
    assert!(
        deny.contains("{ allow = [\"AGPL-3.0-or-later\"], crate = \"quire-rs\" }"),
        "quire-rs's AGPL-3.0-or-later is admitted by an explicit entry"
    );
    assert!(!allow.iter().any(|l| l.starts_with("AGPL")));
}

#[trace("TC-1324", "NFR-033-AC-5")]
#[test]
#[ignore = "Static evidence: drives make and the network-backed cargo audit; run with --ignored"]
fn tc_1324_make_extraction_frontend_audit_reports_zero_advisories_against_the_locked_graph() {
    let output = make("extraction-frontend-audit", &[]);
    let text = output_text(&output);
    assert!(output.status.success(), "{text}");
    assert!(
        text.contains("Scanning Cargo.lock for vulnerabilities"),
        "{text}"
    );
    assert!(
        !text.contains("vulnerabilities found") && !text.lines().any(|l| l.starts_with("error")),
        "cargo audit reported advisories:\n{text}"
    );
}

#[trace("TC-1326", "NFR-033-AC-7")]
#[test]
fn tc_1326_clippy_no_deps_all_targets_with_deny_warnings_and_fmt_check_both_pass() {
    let clippy = cargo()
        .args([
            "clippy",
            "--no-deps",
            "--all-targets",
            "--locked",
            "--offline",
            "-p",
            PACKAGE,
            "--",
            "-D",
            "warnings",
        ])
        .output()
        .expect("spawn cargo clippy");
    assert!(
        clippy.status.success(),
        "cargo clippy failed:\n{}",
        String::from_utf8_lossy(&clippy.stderr)
    );
    let fmt = cargo()
        .args(["fmt", "-p", PACKAGE, "--", "--check"])
        .output()
        .expect("spawn cargo fmt");
    assert!(
        fmt.status.success(),
        "cargo fmt --check failed:\n{}{}",
        String::from_utf8_lossy(&fmt.stdout),
        String::from_utf8_lossy(&fmt.stderr)
    );
}

/// One `#[test]` item of the crate and all ids from its trace attributes.
struct TestItem {
    file: String,
    name: String,
    traces: Vec<String>,
}

/// Every `#[test]` function under `tests/` and `src/`, with the attribute
/// block immediately above it.
fn test_items() -> Vec<TestItem> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<PathBuf> = fs::read_dir(dir)
            .expect("read_dir")
            .map(|e| e.expect("entry").path())
            .collect();
        entries.sort();
        for entry in entries {
            if entry.is_dir() {
                walk(&entry, out);
            } else if entry.extension().is_some_and(|x| x == "rs") {
                out.push(entry);
            }
        }
    }
    let mut files = Vec::new();
    walk(&crate_dir().join("tests"), &mut files);
    walk(&crate_dir().join("src"), &mut files);
    let mut items = Vec::new();
    for file in files {
        let text = read(&file);
        let lines: Vec<&str> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let t = line.trim_start();
            let Some(rest) = t.strip_prefix("pub fn ").or_else(|| t.strip_prefix("fn ")) else {
                continue;
            };
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            // The contiguous attribute and doc-comment block above the item.
            let mut j = i;
            let mut attrs = Vec::new();
            while j > 0 {
                let above = lines[j - 1].trim();
                if above.starts_with("#[") {
                    attrs.push(above.to_owned());
                    j -= 1;
                } else if above.starts_with("//") {
                    j -= 1;
                } else if above.ends_with(")]") {
                    let Some(start) = lines[..j]
                        .iter()
                        .rposition(|line| line.trim_start().starts_with("#["))
                    else {
                        break;
                    };
                    attrs.push(lines[start..j].join("\n"));
                    j = start;
                } else {
                    break;
                }
            }
            if !attrs.iter().any(|attr| attr == "#[test]") {
                continue;
            }
            let traces = attrs
                .iter()
                .filter_map(|attr| attr.trim().strip_prefix("#[trace(")?.strip_suffix(")]"))
                .flat_map(|args| {
                    args.trim_end()
                        .trim_end_matches(',')
                        .split(',')
                        .map(|arg| quoted(arg).unwrap_or_else(|| arg.trim().to_owned()))
                })
                .collect();
            items.push(TestItem {
                file: file
                    .strip_prefix(crate_dir())
                    .expect("under the crate")
                    .to_string_lossy()
                    .into_owned(),
                name,
                traces,
            });
        }
    }
    items
}

fn decimal_id(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|digit| digit.is_ascii_digit())
}

fn criterion_id(id: &str) -> bool {
    let parts: Vec<_> = id.split('-').collect();
    matches!(parts.as_slice(), ["FR" | "NFR" | "US", requirement, "AC" | "CON", criterion]
        if decimal_id(requirement) && decimal_id(criterion))
}

/// The tests that are not requirement tests, by name. Any other untraced
/// test fails the gate.
const NOT_REQUIREMENT_TESTS: [&str; 2] = [
    // The generator's self-check; FR-096-AC-13's row is `tests/docs.rs`'s
    // tc_1271 over the published page.
    "registry_doc_renders_every_code_with_severity_blocking_and_owner",
    // The child half of tc_1280 (`tests/write.rs`): an `#[ignore]`d body the
    // traced parent re-executes in a scrubbed environment.
    "tc_1280_child",
];

#[trace("TC-1327", "NFR-033-AC-8")]
#[test]
fn tc_1327_every_requirement_test_carries_trace_and_tc_name_and_every_id_is_in_the_matrix() {
    let items = test_items();
    assert!(items.len() > 100, "{} tests found", items.len());
    let matrix = read(&workspace_dir().join("spec/tests.md"));
    let in_matrix = |id: &str| matrix.contains(&format!("| {id} |"));

    let mut problems = Vec::new();
    for item in &items {
        if NOT_REQUIREMENT_TESTS.contains(&item.name.as_str()) {
            assert!(
                item.traces.is_empty(),
                "{}::{} is listed as a non-requirement test but is traced",
                item.file,
                item.name
            );
            continue;
        }
        let named = item
            .name
            .strip_prefix("tc_")
            .and_then(|rest| rest.split_once('_'))
            .is_some_and(|(number, _)| number.len() == 4 && decimal_id(number));
        if !named {
            problems.push(format!(
                "{}::{} is not named tc_NNNN_",
                item.file, item.name
            ));
            continue;
        }
        let name_parts: Vec<_> = item.name.split('_').collect();
        let named_ids: Vec<_> = name_parts
            .windows(2)
            .filter_map(|parts| match parts {
                ["tc", number] if number.len() == 4 && decimal_id(number) => {
                    Some(format!("TC-{number}"))
                }
                _ => None,
            })
            .collect();
        for id in &named_ids {
            if !in_matrix(id) {
                problems.push(format!(
                    "{}::{} names {id}, absent from spec/tests.md",
                    item.file, item.name
                ));
            }
            if !item.traces.contains(id) {
                problems.push(format!(
                    "{}::{} names {id} without tracing it",
                    item.file, item.name
                ));
            }
        }
        if !item.traces.iter().any(|id| criterion_id(id)) {
            problems.push(format!(
                "{}::{} carries no local acceptance criterion or constraint trace",
                item.file, item.name
            ));
        }
        for id in &item.traces {
            let supplemental = id.strip_prefix("FSpec-").is_some_and(|external| {
                external.strip_prefix("TC-").is_some_and(decimal_id) || criterion_id(external)
            });
            if !(named_ids.contains(id) || criterion_id(id) || supplemental) {
                problems.push(format!(
                    "{}::{} traces `{id}` without a matching test name or criterion form",
                    item.file, item.name
                ));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
