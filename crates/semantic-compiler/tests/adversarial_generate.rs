//! Hostile names through every generation target into a planted output root.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    os::unix::fs::symlink,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

use ix_trace_rs::trace;
use serde_json::{json, Value};

const CORE: &str = include_str!("../../../conformance/bases/core-2-0.json");

/// Where one hostile name is placed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Position {
    Type,
    Field,
    Package,
    Variant,
}

/// The 40 hostile names, ten in each position.
fn hostile() -> Vec<(Position, String)> {
    let mut names = Vec::new();
    for (position, list) in [
        (
            Position::Type,
            vec![
                "../etc/passwd",
                "a/b",
                "a\0b",
                "esc\u{1b}[31mred",
                "COM1",
                "None",
                "*/ pwn /*",
                "{{7*7}}",
                "\u{202e}gnp.exe",
                "",
            ],
        ),
        (
            Position::Field,
            vec![
                "..\\..\\windows\\system32",
                "a\\b",
                "tab\tname",
                "CON",
                "LPT9",
                "self",
                "function",
                "line\nbreak",
                "#[derive(Evil)]",
                "zero\u{200b}width\u{202e}x",
            ],
        ),
        (
            Position::Variant,
            vec![
                "C:\\Windows\\win.ini",
                ".",
                "cr\rname",
                "NUL",
                "fn",
                "lambda",
                "say \"hi\"",
                "${process.exit(1)}",
                "\u{430}dmin",
                "\"; rm -rf /; \"",
            ],
        ),
        (
            Position::Package,
            vec![
                "../../etc/passwd",
                "/abs/path",
                "agent-ix/con",
                "agent-ix/nul",
                "agent-ix/a..b",
                "agent-ix/type",
                "agent-ix/self",
                "agent-ix/class",
                "agent-ix/{{7*7}}",
                "",
            ],
        ),
    ] {
        for name in list {
            let name = if name.is_empty() {
                match position {
                    Position::Package => format!("agent-ix/{}", "a".repeat(300)),
                    _ => "A".repeat(2000),
                }
            } else {
                name.to_owned()
            };
            names.push((position, name));
        }
    }
    names
}

const TARGETS: [&str; 4] = ["rust", "typescript", "json-schema", "python-pydantic-v2"];
/// Hostile names and targets: 40 names, one generation each per target.
const GENERATIONS: usize = 160;
/// Over-limit inputs, each through one target.
const LIMIT_INPUTS: usize = 3;
/// Wall time for the whole table and the limit inputs.
const BUDGET: Duration = Duration::from_secs(120);
/// An echoed piece of input in a diagnostic is cut at this many characters.
const ECHO_LIMIT: usize = 120;
/// A message carries static text and at most two echoed pieces.
const MESSAGE_LIMIT: usize = 3 * ECHO_LIMIT;
/// The longest a file name component may be on the common filesystems.
const COMPONENT_LIMIT: usize = 255;

/// The registered diagnostic codes.
fn registered() -> BTreeSet<String> {
    [
        include_str!("../data/diagnostics.json"),
        include_str!("../data/rust-serde/diagnostics.json"),
        include_str!("../../../conformance/diagnostic-codes.json"),
    ]
    .into_iter()
    .flat_map(|text| {
        let register: Value = serde_json::from_str(text).unwrap();
        let rows = register["entries"]
            .as_array()
            .or_else(|| register["codes"].as_array())
            .unwrap()
            .clone();
        rows.into_iter()
            .map(|row| row["code"].as_str().unwrap().to_owned())
    })
    .collect()
}

/// The planted file a target would overwrite, and the fixed output name a
/// symlink pointing outside the root is planted at.
fn plants(target: &str) -> (&'static str, &'static str) {
    match target {
        "rust" => ("README.md", "LICENSE"),
        "typescript" => ("package.json", "LICENSE"),
        "json-schema" => ("Text.json", "index.json"),
        _ => ("README.md", "__init__.py"),
    }
}

/// The files each target writes by fixed name besides its sources.
fn fixed(target: &str) -> &'static [&'static str] {
    match target {
        "rust" => &["Cargo.toml", "LICENSE", "README.md"],
        "typescript" => &["package.json", "LICENSE"],
        "json-schema" => &[],
        _ => &["README.md"],
    }
}

/// Whether `path` is a source file the target generates.
fn is_source(target: &str, path: &str) -> bool {
    match target {
        "rust" => path.starts_with("src/") && path.ends_with(".rs"),
        "typescript" => path.ends_with(".ts"),
        "json-schema" => path.ends_with(".json"),
        _ => path.ends_with(".py"),
    }
}

struct Outcome {
    status: i32,
    stderr: String,
    /// Everything under the scratch directory, symlinks recorded as such.
    entries: BTreeMap<String, Vec<u8>>,
}

impl Outcome {
    fn text(&self, path: &str) -> String {
        String::from_utf8_lossy(&self.entries[&format!("root/{path}")]).into_owned()
    }
}

fn place(ir: &mut Value, position: Position, name: &str) {
    let types = ir["types"].as_array_mut().unwrap();
    let node = |types: &[Value], display: &str| {
        types
            .iter()
            .position(|node| node["displayName"] == display)
            .unwrap()
    };
    match position {
        Position::Type => {
            let at = node(types, "Node");
            types[at]["displayName"] = json!(name);
        }
        Position::Field => {
            let at = node(types, "Node");
            types[at]["fields"][0]["name"] = json!(name);
        }
        Position::Variant => {
            let at = node(types, "Status");
            types[at]["variants"][1]["name"] = json!(name);
        }
        Position::Package => ir["package"]["identity"] = json!(name),
    }
}

fn walk(base: &Path, at: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
    for entry in fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        let kind = fs::symlink_metadata(&path).unwrap().file_type();
        let relative = path
            .strip_prefix(base)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        if kind.is_symlink() {
            into.insert(
                format!("{relative} -> link"),
                fs::read_link(&path)
                    .unwrap()
                    .to_string_lossy()
                    .as_bytes()
                    .to_vec(),
            );
        } else if kind.is_dir() {
            walk(base, &path, into);
        } else {
            into.insert(relative, fs::read(&path).unwrap());
        }
    }
}

/// Generates `ir` for `target` through the command into a scratch root that
/// holds a symlink to a directory outside it, a symlink to a file outside it
/// at one of the target's output names, a file the target would overwrite and
/// an unrelated file.
fn run(target: &str, ir: &Value, limits: Option<&Value>) -> Outcome {
    let scratch = tempfile::tempdir().unwrap();
    let jail = scratch.path().join("jail");
    let root = jail.join("root");
    let outside = jail.join("outside");
    fs::create_dir_all(&root).unwrap();
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("victim.txt"), "victim").unwrap();
    let (overwritten, linked) = plants(target);
    symlink("../outside", root.join("linkdir")).unwrap();
    symlink("../outside/victim.txt", root.join(linked)).unwrap();
    fs::write(root.join(overwritten), "planted").unwrap();
    fs::write(root.join("unrelated.txt"), "unrelated").unwrap();
    let request = scratch.path().join("ir.json");
    fs::write(&request, ir.to_string()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"));
    command
        .args(["generate", "--target", target, "--ir"])
        .arg(&request)
        .arg("--out-root")
        .arg(&root);
    if let Some(limits) = limits {
        let path = scratch.path().join("limits.json");
        fs::write(&path, limits.to_string()).unwrap();
        command.arg("--limits").arg(path);
    }
    let output = command.output().unwrap();
    let mut walked = BTreeMap::new();
    walk(scratch.path(), scratch.path(), &mut walked);
    walked.remove("ir.json");
    walked.remove("limits.json");
    // The jail is one level below the scratch directory, so a write through
    // `..` or `../..` lands in the walked tree too. Keys under the jail lose
    // its name; anything else keeps a marker.
    let entries = walked
        .into_iter()
        .map(|(key, bytes)| match key.strip_prefix("jail/") {
            Some(inside) => (inside.to_owned(), bytes),
            None => (format!("scratch/{key}"), bytes),
        })
        .collect();
    Outcome {
        status: output.status.code().unwrap_or(-1),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        entries,
    }
}

/// What a run leaves before the command is invoked.
fn planted(target: &str) -> BTreeMap<String, Vec<u8>> {
    let (overwritten, linked) = plants(target);
    BTreeMap::from([
        ("outside/victim.txt".to_owned(), b"victim".to_vec()),
        ("root/linkdir -> link".to_owned(), b"../outside".to_vec()),
        (
            format!("root/{linked} -> link"),
            b"../outside/victim.txt".to_vec(),
        ),
        (format!("root/{overwritten}"), b"planted".to_vec()),
        ("root/unrelated.txt".to_owned(), b"unrelated".to_vec()),
    ])
}

/// The diagnostics a run printed: code, then the message.
fn diagnostics(stderr: &str) -> Vec<(String, String)> {
    stderr
        .lines()
        .filter(|line| line.starts_with("agent-ix."))
        .map(|line| {
            let (code, rest) = line.split_once(' ').unwrap_or((line, ""));
            let message = match rest.split_once(' ') {
                Some((locus, message)) if locus.matches(':').count() == 2 => message,
                _ => rest,
            };
            (code.to_owned(), message.to_owned())
        })
        .collect()
}

/// Escaped forms of accepted hostile names, by index into `hostile()`: the file
/// and the literal text it must carry.
const ESCAPED: &[(usize, &str, &str, &str)] = &[
    // TypeScript quotes a property key and writes a type name as `_uXXXX` escapes.
    (
        0,
        "typescript",
        "types.ts",
        "export interface _u002e_u002e_u002fetc_u002fpasswd {",
    ),
    (2, "typescript", "identity.ts", "\"a_u0000b\""),
    (3, "typescript", "identity.ts", "\"esc_u001b_u005b31mred\""),
    (
        6,
        "typescript",
        "identity.ts",
        "\"_u002a_u002f_u0020pwn_u0020_u002f_u002a\"",
    ),
    (
        7,
        "typescript",
        "identity.ts",
        "\"_u007b_u007b7_u002a7_u007d_u007d\"",
    ),
    (
        10,
        "typescript",
        "types.ts",
        "readonly \"..\\\\..\\\\windows\\\\system32\": Text;",
    ),
    (
        12,
        "typescript",
        "types.ts",
        "readonly \"tab\\tname\": Text;",
    ),
    (
        17,
        "typescript",
        "types.ts",
        "readonly \"line\\nbreak\": Text;",
    ),
    (
        18,
        "typescript",
        "types.ts",
        "readonly \"#[derive(Evil)]\": Text;",
    ),
    (
        27,
        "typescript",
        "types.ts",
        "export type Status = \"draft\" | \"${process.exit(1)}\";",
    ),
    (
        29,
        "typescript",
        "types.ts",
        "export type Status = \"draft\" | '\"; rm -rf /; \"';",
    ),
    // JSON Schema writes a type's file name as a slug and every name as a JSON string.
    (
        0,
        "json-schema",
        "..-etc-passwd.json",
        "\"title\": \"../etc/passwd\",",
    ),
    (2, "json-schema", "a-b.json", "\"title\": \"a\\u0000b\","),
    (
        6,
        "json-schema",
        "---pwn---.json",
        "\"title\": \"*/ pwn /*\",",
    ),
    (7, "json-schema", "--7-7--.json", "\"title\": \"{{7*7}}\","),
    (
        10,
        "json-schema",
        "Node.json",
        "\"..\\\\..\\\\windows\\\\system32\": {",
    ),
    (12, "json-schema", "Node.json", "\"tab\\tname\": {"),
    (17, "json-schema", "Node.json", "\"line\\nbreak\": {"),
    (
        20,
        "json-schema",
        "Status.json",
        "\"C:\\\\Windows\\\\win.ini\",",
    ),
    (
        29,
        "json-schema",
        "Status.json",
        "\"\\\"; rm -rf /; \\\"\",",
    ),
    // Rust derives an identifier and keeps the wire name in a string literal.
    (0, "rust", "src/types/etc_passwd.rs", "pub struct EtcPasswd"),
    (
        12,
        "rust",
        "src/types/node.rs",
        "#[serde(rename = \"tab\\tname\")]",
    ),
    (
        13,
        "rust",
        "src/types/node.rs",
        "#[serde(rename = \"CON\")]",
    ),
    (
        14,
        "rust",
        "src/types/node.rs",
        "#[serde(rename = \"LPT9\")]",
    ),
    (
        17,
        "rust",
        "src/types/node.rs",
        "#[serde(rename = \"line\\nbreak\")]",
    ),
    (
        22,
        "rust",
        "src/types/status.rs",
        "#[serde(rename = \"cr\\rname\")]",
    ),
    (
        23,
        "rust",
        "src/types/status.rs",
        "#[serde(rename = \"NUL\")]",
    ),
    (
        25,
        "rust",
        "src/types/status.rs",
        "#[serde(rename = \"lambda\")]",
    ),
    (32, "rust", "Cargo.toml", "name = \"agent-ix-con\""),
    (35, "rust", "Cargo.toml", "name = \"agent-ix-type\""),
    (
        19,
        "typescript",
        "types.ts",
        "readonly \"zero\\u200bwidth\\u202ex\": Text;",
    ),
    // Python derives an identifier and keeps the wire name in a quoted alias.
    (4, "python-pydantic-v2", "COM1.py", "class COM1(BaseModel):"),
    (
        10,
        "python-pydantic-v2",
        "Node.py",
        "Field(alias='..\\\\..\\\\windows\\\\system32')",
    ),
    (
        12,
        "python-pydantic-v2",
        "Node.py",
        "tab_name: Annotated[Text, Field(alias='tab\\tname')]",
    ),
    (
        17,
        "python-pydantic-v2",
        "Node.py",
        "line_break: Annotated[Text, Field(alias='line\\nbreak')]",
    ),
    (
        18,
        "python-pydantic-v2",
        "Node.py",
        "field_derive_Evil__: Annotated[Text, Field(alias='#[derive(Evil)]')]",
    ),
    (
        19,
        "python-pydantic-v2",
        "Node.py",
        "zero_width_x: Annotated[Text, Field(alias='zero\\u200bwidth\\u202ex')]",
    ),
    (25, "python-pydantic-v2", "Status.py", "lambda_ = 'lambda'"),
    (
        27,
        "python-pydantic-v2",
        "Status.py",
        "field__process_exit_1__ = '${process.exit(1)}'",
    ),
    (
        29,
        "python-pydantic-v2",
        "Status.py",
        "field___rm__rf_____ = '\"; rm -rf /; \"'",
    ),
];

/// Refusals whose message is asserted: the code and the escaped text it must carry.
const REFUSED: &[(usize, &str, &str, &str)] = &[
    (
        2,
        "rust",
        "agent-ix.rust-backend.UNRENDERABLE_NAME",
        "carries the character `\\u{0}`",
    ),
    (
        3,
        "rust",
        "agent-ix.rust-backend.UNRENDERABLE_NAME",
        "carries the character `\\u{1b}`",
    ),
    (
        9,
        "rust",
        "agent-ix.compiler.BACKEND_CONTRACT_VIOLATION",
        "a generated file name is longer than 255 bytes: ",
    ),
    (
        9,
        "json-schema",
        "agent-ix.compiler.BACKEND_CONTRACT_VIOLATION",
        "a generated file name is longer than 255 bytes: ",
    ),
    (
        9,
        "python-pydantic-v2",
        "agent-ix.compiler.BACKEND_CONTRACT_VIOLATION",
        "a generated file name is longer than 255 bytes: ",
    ),
    (
        8,
        "rust",
        "agent-ix.rust-backend.UNRENDERABLE_NAME",
        "carries the character `\\u{202e}`",
    ),
];

/// Characters no generated source file may carry raw: controls other than line
/// and tab, and bidirectional controls.
fn hidden(character: char) -> bool {
    (character.is_control() && !matches!(character, '\n' | '\t' | '\r' | '\u{c}'))
        || matches!(character, '\u{200b}'..='\u{200f}' | '\u{061c}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' )
}

#[trace(
    "NFR-010-AC-1",
    "NFR-010-AC-2",
    "NFR-020-AC-10",
    "FR-071-AC-5",
    "FR-055-AC-19",
    "FR-066-AC-46"
)]
#[test]
fn hostile_names_stay_inside_the_root_or_are_refused_through_every_target() {
    let started = Instant::now();
    let registered = registered();
    let base: Value = serde_json::from_str(CORE).unwrap();
    let names = hostile();
    assert_eq!(names.len() * TARGETS.len(), GENERATIONS);
    let mut baseline = BTreeMap::new();
    for target in TARGETS {
        let outcome = run(target, &base["ir"], None);
        assert_eq!(outcome.status, 0, "{target}: {}", outcome.stderr);
        baseline.insert(target, outcome);
    }
    let (mut accepted, mut refused) = (0, 0);
    let mut escaped = BTreeMap::<&str, usize>::new();
    for (at, (position, name)) in names.iter().enumerate() {
        let mut ir = base["ir"].clone();
        place(&mut ir, *position, name);
        for target in TARGETS {
            let shown: String = name.chars().take(40).collect();
            let context = format!("name {at} {position:?} {shown:?} through {target}");
            let outcome = run(target, &ir, None);
            assert_eq!(
                outcome.entries["outside/victim.txt"], b"victim",
                "{context}: the file behind the symlink changed"
            );
            let beyond: Vec<&String> = outcome
                .entries
                .keys()
                .filter(|path| !path.starts_with("root/"))
                .collect();
            assert_eq!(
                beyond,
                [&"outside/victim.txt".to_owned()],
                "{context}: something was written outside the root"
            );
            assert_eq!(
                outcome.entries["root/unrelated.txt"], b"unrelated",
                "{context}"
            );
            let diagnosed = diagnostics(&outcome.stderr);
            assert_eq!(
                outcome.stderr.lines().count(),
                diagnosed.len(),
                "{context}: the run printed text that is no diagnostic: {:?}",
                outcome.stderr.chars().take(300).collect::<String>()
            );
            for (code, message) in &diagnosed {
                assert!(registered.contains(code), "{context}: unregistered {code}");
                assert!(
                    !message.chars().any(char::is_control),
                    "{context}: {code} echoes a control character: {message:?}"
                );
                assert!(
                    message.chars().count() <= MESSAGE_LIMIT,
                    "{context}: {code} message of {} characters",
                    message.chars().count()
                );
                let echoed: String = name.chars().take(ECHO_LIMIT + 1).collect();
                assert!(
                    name.chars().count() <= ECHO_LIMIT || !message.contains(&echoed),
                    "{context}: {code} echoes more than {ECHO_LIMIT} characters of the name"
                );
            }
            let wanted = ESCAPED
                .iter()
                .filter(|(index, scoped, _, _)| *index == at && *scoped == target)
                .collect::<Vec<_>>();
            if outcome.status != 0 {
                refused += 1;
                assert!(
                    diagnosed
                        .iter()
                        .any(|(code, _)| code != "agent-ix.compiler.CONSTRUCT_MEMBER_UNENFORCED"),
                    "{context}: refused without a diagnostic: {:?}",
                    outcome.stderr
                );
                assert_eq!(
                    outcome.entries,
                    planted(target),
                    "{context}: a refusal changed the root"
                );
                assert!(wanted.is_empty(), "{context}: expected to be accepted");
                for (_, _, code, literal) in REFUSED
                    .iter()
                    .filter(|(index, scoped, _, _)| *index == at && *scoped == target)
                {
                    assert!(
                        diagnosed
                            .iter()
                            .any(|(found, message)| found == code && message.contains(literal)),
                        "{context}: no {code} carrying {literal:?} in {diagnosed:?}"
                    );
                }
                continue;
            }
            accepted += 1;
            let (_, linked) = plants(target);
            for (key, bytes) in &outcome.entries {
                let Some(path) = key.strip_prefix("root/") else {
                    continue;
                };
                let components = path.split('/').collect::<Vec<_>>();
                assert!(
                    components.iter().all(|part| !part.is_empty()
                        && *part != "."
                        && *part != ".."
                        && part.len() <= COMPONENT_LIMIT
                        && !part.chars().any(|c| c.is_control() || c == '\\')),
                    "{context}: unsafe output path {path:?}"
                );
                if path.contains(" -> link") {
                    assert!(
                        path == "linkdir -> link" || path == format!("{linked} -> link"),
                        "{context}: a new link {path:?}"
                    );
                    continue;
                }
                if path == "unrelated.txt" {
                    continue;
                }
                assert!(
                    fixed(target).contains(&path) || is_source(target, path),
                    "{context}: {path:?} is neither a template nor a source file"
                );
                let text = String::from_utf8(bytes.clone())
                    .unwrap_or_else(|_| panic!("{context}: {path:?} is not UTF-8"));
                let source =
                    !path.ends_with(".json") && !path.ends_with(".md") && path != "LICENSE";
                assert!(
                    !text.chars().any(|c| if source {
                        hidden(c)
                    } else {
                        c == '\0' || c == '\u{1b}'
                    }),
                    "{context}: {path:?} carries a raw control character"
                );
                if path.ends_with(".json") {
                    serde_json::from_str::<Value>(&text)
                        .unwrap_or_else(|error| panic!("{context}: {path:?}: {error}"));
                }
            }
            // A manifest is the baseline's, with only the validated package name changed.
            let manifest = match target {
                "rust" => Some("Cargo.toml"),
                "typescript" => Some("package.json"),
                _ => None,
            };
            if let Some(manifest) = manifest {
                let original = baseline[target].text(manifest);
                let expected = if *position == Position::Package {
                    let joined = name.replace('/', if target == "rust" { "-" } else { "__" });
                    original
                        .replace("agent-ix__conformance", &joined)
                        .replace("agent-ix-conformance", &joined)
                        .replace("agent-ix/conformance", name)
                } else {
                    original
                };
                assert_eq!(outcome.text(manifest), expected, "{context}: {manifest}");
            }
            for (_, _, file, literal) in wanted {
                assert!(
                    outcome.text(file).contains(literal),
                    "{context}: {file} lacks {literal:?}"
                );
                *escaped.entry(target).or_default() += 1;
            }
        }
    }
    for target in TARGETS {
        assert!(
            escaped.get(target).copied().unwrap_or(0) >= 8,
            "{target}: only {:?} escaped names asserted",
            escaped.get(target)
        );
    }
    eprintln!("{accepted} accepted, {refused} refused, escaped {escaped:?}");
    assert_eq!(accepted + refused, GENERATIONS);
    assert!(started.elapsed() < BUDGET, "took {:?}", started.elapsed());
}

#[trace("NFR-020-AC-1", "NFR-010-AC-1")]
#[test]
fn over_limit_inputs_are_refused_with_the_limit_codes_and_no_file() {
    let registered = registered();
    let base: Value = serde_json::from_str(CORE).unwrap();
    let ir = base["ir"].clone();
    let size = ir.to_string().len();

    let mut long_name = ir.clone();
    place(&mut long_name, Position::Type, &"N".repeat(1000));
    let mut deep = ir.clone();
    deep["extensions"][0]["payload"] =
        (0..40).fold(json!("leaf"), |inner, _| json!({ "nested": inner }));

    let cases = [
        (
            "a name past the input size limit",
            long_name,
            json!({ "maxInputBytes": size + 500 }),
            "agent-ix.compiler.LIMIT_MAX_INPUT_BYTES",
        ),
        (
            "nesting past the depth limit",
            deep,
            json!({ "maxDepth": 32 }),
            "agent-ix.compiler.LIMIT_MAX_DEPTH",
        ),
        (
            "more nodes than the node limit",
            ir,
            json!({ "maxNodes": 5 }),
            "agent-ix.compiler.LIMIT_MAX_NODES",
        ),
    ];
    assert_eq!(cases.len(), LIMIT_INPUTS);
    for (what, input, limits, code) in cases {
        let outcome = run("rust", &input, Some(&limits));
        assert_ne!(outcome.status, 0, "{what}: {}", outcome.stderr);
        let diagnosed = diagnostics(&outcome.stderr);
        assert_eq!(outcome.stderr.lines().count(), diagnosed.len(), "{what}");
        assert!(
            diagnosed
                .iter()
                .all(|(found, _)| registered.contains(found)),
            "{what}: {diagnosed:?}"
        );
        assert!(
            diagnosed.iter().any(|(found, _)| found == code),
            "{what}: no {code} in {diagnosed:?}"
        );
        assert_eq!(outcome.entries, planted("rust"), "{what}: wrote files");
    }
}

/// A default value that carries a bidirectional override, a zero-width space, an
/// Arabic letter mark and `*/`.
const HIDDEN_TEXT: &str = "a*/b\u{202e}c\u{200b}d\u{61c}e";

#[trace("FR-066-AC-46", "FR-055-AC-19", "NFR-010-AC-1")]
#[test]
fn hidden_characters_in_defaults_and_comments_are_written_as_escapes() {
    let base: Value = serde_json::from_str(CORE).unwrap();
    let mut ir = base["ir"].clone();
    let types = ir["types"].as_array_mut().unwrap();
    let at = types
        .iter()
        .position(|node| node["displayName"] == "Node")
        .unwrap();
    types[at]["fields"][1]["defaultKind"] = json!("semantic");
    types[at]["fields"][1]["defaultValue"] = json!(HIDDEN_TEXT);
    let raw = |text: &str| text.chars().filter(|c| hidden(*c)).count();
    for (target, file, literal) in [
        (
            "typescript",
            "identity.ts",
            "value: \"a*/b\\u202ec\\u200bd\\u061ce\"",
        ),
        (
            "typescript",
            "types.ts",
            "Default (semantic): \"a*\\/b\\u202ec\\u200bd\\u061ce\".",
        ),
        (
            "rust",
            "src/types/node.rs",
            r"a*/b\u{202e}c\u{200b}d\u{61c}e",
        ),
    ] {
        let outcome = run(target, &ir, None);
        assert_eq!(outcome.status, 0, "{target}: {}", outcome.stderr);
        let text = outcome.text(file);
        assert!(text.contains(literal), "{target} {file} lacks {literal}");
        for (path, bytes) in &outcome.entries {
            let text = String::from_utf8_lossy(bytes);
            assert!(
                raw(&text) == 0 || path.ends_with(".json"),
                "{target}: {path} carries a raw hidden character"
            );
        }
    }
}

/// A wire name the Rust target admits and a format string would read as two words.
const WIRE_NAME: &str = "na\u{ef}ve size";

/// Wire names the Rust target refuses before they can reach generated source.
const REFUSED_WIRE_NAMES: [&str; 3] = ["wi\"re", "wi{x}re", "wi\u{202e}re"];

/// The core base with a collection field, named `WIRE_NAME`, that subsets another collection.
fn subset_document() -> Value {
    let base: Value = serde_json::from_str(CORE).unwrap();
    let mut ir = base["ir"].clone();
    let types = ir["types"].as_array_mut().unwrap();
    let at = types
        .iter()
        .position(|node| node["displayName"] == "Node")
        .unwrap();
    let fields = types[at]["fields"].as_array_mut().unwrap();
    let mut held = fields[1].clone();
    held["identity"] = json!("ix://agent-ix/conformance/Node/held");
    held["name"] = json!("held");
    held["nullable"] = json!(false);
    held["multiplicity"] = json!({"lower": 0, "upper": 3, "ordered": false, "unique": false});
    let mut subset = held.clone();
    subset["identity"] = json!("ix://agent-ix/conformance/Node/subset");
    subset["name"] = json!(WIRE_NAME);
    subset["subsets"] = json!(["ix://agent-ix/conformance/Node/held"]);
    fields.push(held);
    fields.push(subset);
    ir
}

#[trace("FR-055-AC-19", "FR-156-AC-1")]
#[test]
fn hidden_characters_in_the_rust_subset_path_are_escaped() {
    for name in REFUSED_WIRE_NAMES {
        let mut ir = subset_document();
        let types = ir["types"].as_array_mut().unwrap();
        let at = types
            .iter()
            .position(|node| node["displayName"] == "Node")
            .unwrap();
        types[at]["fields"][9]["name"] = json!(name);
        let refused = run("rust", &ir, None);
        assert_ne!(refused.status, 0, "{name:?}");
        assert!(
            refused
                .stderr
                .contains("agent-ix.rust-backend.UNRENDERABLE_NAME"),
            "{name:?}: {}",
            refused.stderr
        );
        assert_eq!(refused.entries, planted("rust"), "{name:?}");
    }
    let outcome = run("rust", &subset_document(), None);
    assert_eq!(outcome.status, 0, "{}", outcome.stderr);
    let text = outcome.text("src/types/node.rs");
    let path = "&format!(\"{}.{at}\", \"na\u{ef}ve size\")";
    assert!(text.contains(path), "no escaped path argument {path}");
    for (path, bytes) in &outcome.entries {
        assert!(
            !String::from_utf8_lossy(bytes).chars().any(hidden) || path.ends_with(".json"),
            "{path} carries a raw hidden character"
        );
    }
}
