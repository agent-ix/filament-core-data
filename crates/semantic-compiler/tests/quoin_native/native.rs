use super::{configured, invoke, read_json, successful, write};
use ix_trace_rs::implements;
use serde_json::{json, Value};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Fr,
    Master,
    Exact,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Fr => "fr",
            Self::Master => "master",
            Self::Exact => "exact",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Profile {
    Rust,
    TypeScript,
    Pydantic,
    Dataclass,
}

impl Profile {
    pub const ALL: [Self; 4] = [
        Self::Rust,
        Self::TypeScript,
        Self::Pydantic,
        Self::Dataclass,
    ];

    fn target(self) -> (&'static str, &'static str) {
        match self {
            Self::Rust => ("rust", "rust"),
            Self::TypeScript => ("typescript", "typescript"),
            Self::Pydantic => ("python-pydantic-v2", "pydantic"),
            Self::Dataclass => ("python-dataclass", "dataclass"),
        }
    }
}

pub struct Binding {
    pub display: String,
    pub rust: String,
    pub identity: String,
}

pub struct Consumers {
    root: PathBuf,
    native: PathBuf,
    python_site: PathBuf,
}

#[implements("FR-183-AC-1", "FR-183-AC-2")]
impl Consumers {
    pub fn build(
        workspace: &Path,
        root: &Path,
        ir: &Value,
        fr: &Binding,
        master: &Binding,
        literals: [(&str, Kind, &Value); 6],
    ) -> Self {
        let exact = exact_ir(workspace);
        for (name, ir) in [("iso", ir), ("exact", &exact)] {
            let ir_path = root.join(format!("{name}.ir.json"));
            write(&ir_path, ir.to_string());
            for profile in Profile::ALL {
                let (target, directory) = profile.target();
                successful(
                    Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
                        .current_dir(workspace)
                        .args(["generate", "--ir"])
                        .arg(&ir_path)
                        .arg("--out-root")
                        .arg(root.join(name).join(directory))
                        .args(["--target", target]),
                );
            }
            let manifest = cargo_metadata(&root.join(name).join("rust"));
            let dependencies = manifest["packages"][0]["dependencies"].as_array().unwrap();
            assert_eq!(dependencies.len(), 1, "{name}: extra model dependencies");
            assert_eq!(dependencies[0]["name"], "serde");
        }
        let mut typescript = String::from(
            "import { readFileSync } from 'node:fs';\nimport * as iso from './iso/typescript/index.js';\nimport * as exact from './exact/typescript/index.js';\n",
        );
        typescript.push_str(&format!(
            "const validators = {{fr: iso.validate{}, master: iso.validate{}, exact: exact.validateExactValues}};\n",
            fr.display, master.display,
        ));
        typescript.push_str("const authored = {\n");
        for (label, kind, value) in literals {
            let annotation = match kind {
                Kind::Fr => format!("iso.{}", fr.display),
                Kind::Master => format!("iso.{}", master.display),
                Kind::Exact => "exact.ExactValues".into(),
            };
            typescript.push_str(&format!("{label}: ({value} satisfies {annotation}),\n"));
        }
        typescript.push_str("};\n");
        typescript.push_str(TYPESCRIPT_CONSUMER);
        write(&root.join("check.ts"), typescript);
        write(&root.join("package.json"), r#"{"type":"module"}"#);
        let modules = env::var_os("PLAT2354_NODE_MODULES")
            .map_or_else(|| workspace.join("node_modules"), PathBuf::from);
        successful(
            Command::new(modules.join(".bin/tsc"))
                .args([
                    "--strict",
                    "--target",
                    "es2022",
                    "--module",
                    "NodeNext",
                    "--outDir",
                    "out",
                    "--typeRoots",
                ])
                .arg(modules.join("@types"))
                .args(["--types", "node", "check.ts"])
                .current_dir(root),
        );

        fs::create_dir(root.join("src")).unwrap();
        let rust = include_str!("consumer.rs.in")
            .replace("RUST_FR_TYPE", &fr.rust)
            .replace("RUST_MASTER_TYPE", &master.rust)
            .replace("PYTHON_FR_TYPE", &fr.display)
            .replace("PYTHON_MASTER_TYPE", &master.display);
        write(&root.join("src/main.rs"), rust);
        write(&root.join("Cargo.toml"), include_str!("Cargo.toml.in"));
        let lock = include_str!("../module_records/Cargo.lock.in")
            .replace(
                "agent-ix-spec-artifacts-process",
                "agent-ix-spec-artifacts-iso",
            )
            .replace("agent-ix-spec-objects-business", "agent-ix-verdicts")
            .replace("version = \"0.10.0\"", "version = \"1.0.0\"")
            .replace("module-consumer", "quoin-native-consumer");
        write(&root.join("Cargo.lock"), lock);

        let extension = cargo_artifact(
            &workspace.join("crates/module-dataclass"),
            "module_dataclass",
            env::consts::DLL_SUFFIX,
        );
        fs::copy(
            extension,
            root.join(if cfg!(windows) {
                "module_dataclass.pyd"
            } else {
                "module_dataclass.so"
            }),
        )
        .unwrap();
        let native = cargo_artifact(root, "quoin-native-consumer", env::consts::EXE_SUFFIX);
        let python_site = configured("VIRTUAL_ENV").join("lib/python3.13/site-packages");
        Self {
            root: root.to_owned(),
            native,
            python_site,
        }
    }

    pub fn call(
        &self,
        profile: Profile,
        route: &str,
        kind: Kind,
        case: &str,
        bytes: &[u8],
    ) -> Output {
        let input = self.root.join("payload.json");
        write(&input, bytes);
        let mut command = match profile {
            Profile::TypeScript => {
                let mut node = Command::new("node");
                node.arg("out/check.js");
                node
            }
            _ => {
                let mut native = Command::new(&self.native);
                native
                    .arg(profile.target().1)
                    .env("PYTHONPATH", &self.python_site);
                native
            }
        };
        invoke(
            command
                .current_dir(&self.root)
                .args([route, kind.name(), case])
                .arg(&input),
        )
    }
}

const TYPESCRIPT_CONSUMER: &str = r#"
const [, , route, kind, label, path] = process.argv;
const input: unknown = route === "construct"
    ? authored[label as keyof typeof authored]
    : JSON.parse(readFileSync(path, "utf8"));
const result = validators[kind as keyof typeof validators](input);
if (result.ok) {
    console.log(JSON.stringify(result.value));
} else {
    console.error("REFUSED " + JSON.stringify(result.errors));
    process.exitCode = 2;
}
"#;

fn cargo_metadata(root: &Path) -> Value {
    read_json(&successful(
        Command::new(env!("CARGO"))
            .args([
                "metadata",
                "--no-deps",
                "--offline",
                "--format-version",
                "1",
            ])
            .current_dir(root),
    ))
}

fn cargo_artifact(root: &Path, target: &str, suffix: &str) -> PathBuf {
    let output = successful(
        Command::new(env!("CARGO"))
            .args([
                "build",
                "--offline",
                "--locked",
                "-j",
                "4",
                "--message-format=json",
            ])
            .current_dir(root),
    );
    let events = String::from_utf8(output).unwrap();
    let artifact = events
        .lines()
        .map(|line| read_json(line.as_bytes()))
        .find(|event| event["target"]["name"] == target && event["reason"] == "compiler-artifact")
        .unwrap_or_else(|| panic!("missing Cargo artifact {target}"));
    if let Some(executable) = artifact["executable"].as_str() {
        return executable.into();
    }
    artifact["filenames"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .find(|name| name.ends_with(suffix))
        .unwrap_or_else(|| panic!("missing library for {target}"))
        .into()
}

fn exact_ir(workspace: &Path) -> Value {
    let fixtures =
        read_json(&fs::read(workspace.join("fixtures/semantic/v1/target-verdicts.json")).unwrap());
    let mut ir = fixtures["ir"].clone();
    let original = ir["types"].as_array().unwrap();
    let node = |name: &str| {
        original
            .iter()
            .find(|node| node["displayName"] == name)
            .unwrap()
            .clone()
    };
    let wide = node("Wide");
    let mut decimal = node("Text");
    let mut record = node("Envelope");
    const PREFIX: &str = "ix://agent-ix/verdicts/";
    decimal["identity"] = json!(format!("{PREFIX}ExactDecimal"));
    decimal["displayName"] = json!("ExactDecimal");
    decimal["scalar"] = json!("decimal");
    decimal["decimal"] = json!({"precision":30,"scale":27});
    decimal["constraints"] = json!([]);
    record["identity"] = json!(format!("{PREFIX}ExactValues"));
    record["displayName"] = json!("ExactValues");
    let field = |name: &str, target: &str| {
        let mut field = record["fields"][0].clone();
        field["identity"] = json!(format!("{PREFIX}ExactValues/{name}"));
        field["name"] = json!(name);
        field["typeRef"] = json!(format!("{PREFIX}{target}"));
        field
    };
    record["fields"] = json!([field("amount", "ExactDecimal"), field("wide", "Wide")]);
    ir["types"] = json!([decimal, record, wide]);
    ir
}
