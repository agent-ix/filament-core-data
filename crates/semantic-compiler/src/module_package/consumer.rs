//! A new consumer that installs the packed archives and uses every type. It
//! holds the archives and the cases, and no generated source.

use std::env;
use std::path::Path;
use std::process::Command;

use ix_trace_rs::implements;
use serde_json::{json, Value};

use super::case::Case;
use super::compiler::{cargo, Installation, Python};
use super::pack::Names;
use super::{create, record, refuse, run, write, Check, Refusal, Result};

pub(super) struct Installed<'a> {
    pub(super) compiler: &'a Installation,
    pub(super) python: &'a Python,
    pub(super) names: &'a Names,
    pub(super) version: &'a str,
    /// The unpacked crate.
    pub(super) crate_root: &'a Path,
    pub(super) npm: &'a Path,
    pub(super) wheel: &'a Path,
    pub(super) codec: &'a Path,
}

#[implements("FR-191-AC-4", "FR-191-AC-5")]
pub(super) fn round_trip(installed: &Installed<'_>, work: &Path, cases: &[Case]) -> Result<()> {
    installed.typescript(&work.join("npm-consumer"), cases)?;
    installed.rust_and_python(&work.join("consumer"), cases)
}

/// A JSON string is also a TypeScript string literal.
fn literal(text: &str) -> String {
    Value::from(text).to_string()
}

impl Installed<'_> {
    #[implements("FR-155-AC-5", "FR-191-AC-4")]
    fn typescript(&self, consumer: &Path, cases: &[Case]) -> Result<()> {
        create(consumer)?;
        record::store(
            &consumer.join("package.json"),
            &json!({"private":true,"type":"module"}),
        )?;
        run(
            Command::new("npm")
                .args(["install", "--offline", "--ignore-scripts"])
                .args(["--no-audit", "--no-fund"])
                .arg(self.npm)
                .current_dir(consumer),
            Check::RoundTrip,
            "install the npm package",
        )?;
        let mut program = include_str!("consumer/check.ts.in")
            .replace("NPM_PACKAGE", &literal(&self.names.typescript));
        for case in cases {
            let text = serde_json::to_string(case).map_err(refuse(Check::Input, &case.name))?;
            program.push_str(&format!(
                "check<native.{name}>(native.validate{name}, JSON.parse({}));\n",
                literal(&text),
                name = case.name
            ));
        }
        write(&consumer.join("check.ts"), program)?;
        run(
            self.compiler
                .tsc()
                .args(["--strict", "--target", "ES2022"])
                .args(["--module", "NodeNext", "--moduleResolution", "NodeNext"])
                .args(["--outDir", "out", "check.ts"])
                .current_dir(consumer),
            Check::RoundTrip,
            "compile the TypeScript consumer",
        )?;
        let output = run(
            Command::new("node")
                .arg("out/check.js")
                .current_dir(consumer),
            Check::RoundTrip,
            "run the TypeScript consumer",
        )?;
        let mut returned = output.lines();
        for case in cases {
            for record in &case.accepted {
                let line = returned.next().unwrap_or_default();
                let value: Value = serde_json::from_str(line).map_err(refuse(
                    Check::RoundTrip,
                    format!("typescript {}", case.name),
                ))?;
                if value != *record {
                    return Err(Refusal::new(
                        Check::RoundTrip,
                        format!("typescript {} returned {value} for {record}", case.name),
                    ));
                }
            }
        }
        Ok(())
    }

    /// One program tests the crate and both Python profiles. It embeds the
    /// interpreter, so the profiles need no Python test code.
    #[implements("FR-155-AC-4", "FR-155-AC-6", "FR-191-AC-4", "FR-191-AC-5")]
    fn rust_and_python(&self, consumer: &Path, cases: &[Case]) -> Result<()> {
        let source = consumer.join("src");
        create(&source)?;
        let site = consumer.join("site");
        run(
            Command::new(&self.python.interpreter)
                .args(["-I", "-m", "pip", "install", "--no-index", "--no-deps"])
                .args(["--no-compile", "--disable-pip-version-check", "--target"])
                .arg(&site)
                .args([self.wheel, self.codec]),
            Check::RoundTrip,
            "install the wheels",
        )?;
        let dispatch: String = cases
            .iter()
            .map(|case| format!("{:?} => check::<native::{}>(case),\n", case.name, case.rust))
            .collect();
        write(
            &source.join("main.rs"),
            include_str!("consumer/main.rs.in")
                .replace("PYTHON_PACKAGE", &self.names.import)
                .replace("// GENERATED_DISPATCH", &dispatch),
        )?;
        write(&source.join("case.rs"), include_str!("case.rs"))?;
        record::store(&consumer.join("cases.json"), &cases)?;
        let crate_root = literal(&self.crate_root.to_string_lossy());
        write(
            &consumer.join("Cargo.toml"),
            include_str!("consumer/Cargo.toml.in")
                .replace("CRATE_NAME", &self.names.rust)
                .replace("CRATE_ROOT", &crate_root),
        )?;
        write(
            &consumer.join("Cargo.lock"),
            include_str!("consumer/Cargo.lock.in")
                .replace("CRATE_NAME", &self.names.rust)
                .replace("CRATE_VERSION", self.version),
        )?;
        let path = env::join_paths([site.as_path(), self.python.packages.as_path()])
            .map_err(refuse(Check::Input, "Python path"))?;
        run(
            cargo()
                .args(["run", "--locked", "--quiet", "-j", "4", "--target-dir"])
                .arg(consumer.join("target"))
                .env("PYO3_PYTHON", &self.python.interpreter)
                .env("PYTHONPATH", path)
                .env("PYTHONDONTWRITEBYTECODE", "1")
                .current_dir(consumer),
            Check::RoundTrip,
            "run the Rust and Python consumer",
        )
        .map(drop)
    }
}
