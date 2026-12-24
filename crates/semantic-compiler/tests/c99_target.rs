//! The C99 export, compiled with the strict flags of the contract and run under
//! the address and undefined-behaviour sanitizers.

use ix_trace_rs::trace;
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

const VERDICTS: &str = include_str!("../../../fixtures/semantic/v1/target-verdicts.json");
const SHARED: &str = include_str!("../../../fixtures/semantic/v1/rust-typescript-verdicts.json");
const STRICT: [&str; 5] = ["-std=c99", "-pedantic", "-Wall", "-Wextra", "-Werror"];

fn bounds() -> Value {
    json!({ "stringBytes": 512, "bytes": 256, "items": 16, "mapEntries": 16,
        "depth": 32, "nodes": 16, "rawJsonBytes": 1024 })
}

fn run(ir: &Value, bounds: Option<&Value>, scratch: &Path) -> Output {
    fs::write(scratch.join("ir.json"), serde_json::to_vec(ir).unwrap()).unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"));
    command.args(["generate", "--target", "c99", "--ir"]);
    command.arg(scratch.join("ir.json"));
    command.arg("--out-root").arg(scratch.join("c99"));
    if let Some(bounds) = bounds {
        let path = scratch.join("bounds.json");
        fs::write(&path, serde_json::to_vec(bounds).unwrap()).unwrap();
        command.arg("--c99-bounds").arg(path);
    }
    command.output().expect("native compiler invocation")
}

fn generated(ir: &Value, bounds: &Value) -> TempDir {
    let scratch = tempfile::tempdir().unwrap();
    let output = run(ir, Some(bounds), scratch.path());
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    scratch
}

fn succeeded(output: &Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn package(scratch: &TempDir) -> String {
    fs::read_dir(scratch.path().join("c99"))
        .unwrap()
        .filter_map(|entry| entry.unwrap().file_name().into_string().ok())
        .find_map(|name| {
            name.strip_suffix(".h")
                .filter(|name| *name != "agx_runtime")
                .map(str::to_owned)
        })
        .expect("a package header")
}

/// Compiles a driver that decodes one JSON text a line, after the name of its type.
fn driver(scratch: &TempDir, types: &[&str]) -> PathBuf {
    let root = scratch.path().join("c99");
    let package = package(scratch);
    let header = fs::read_to_string(root.join(format!("{package}.h"))).unwrap();
    let pooled = header.contains(&format!("}} {package}_pools;"));
    let (state, pools) = if pooled {
        (format!("static {package}_pools pools;\n"), " &pools,")
    } else {
        (String::new(), "")
    };
    let mut rows = String::new();
    let mut values = String::new();
    for name in types {
        let own = format!("{package}_{name}");
        // The verdict of an envelope is that of its decision, with nothing admitted.
        let decided = if *name == "Extension" {
            format!(" && {own}_decide(&value_{name}, NULL, 0, &error)")
        } else {
            String::new()
        };
        let clear = if pooled {
            "memset(&pools, 0, sizeof pools); "
        } else {
            ""
        };
        let _ = writeln!(values, "static {own} value_{name};");
        let _ = writeln!(
            rows,
            "    if (strcmp(line, \"{name}\") == 0) {{ {clear}known = true; ok = {own}_decode(json, strlen(json), &value_{name},{pools} &error){decided} && {own}_encode(&value_{name},{pools} out, sizeof out, &size, &error); }}"
        );
    }
    let text = format!(
        "#include \"{package}.h\"\n#include <stdio.h>\n#include <string.h>\nstatic char line[1 << 20], out[1 << 20];\n{state}{values}int main(void) {{\n  agx_error error;\n  size_t size;\n  while (fgets(line, sizeof line, stdin) != NULL) {{\n    char *json = strchr(line, '\\t');\n    bool ok = false, known = false;\n    line[strcspn(line, \"\\n\")] = 0;\n    *json++ = 0;\n{rows}    if (!known) return 2;\n    if (ok) printf(\"accept\\t%s\\n\", out);\n    else printf(\"reject\\t%s\\t%d\\t%s\\t%s\\n\", error.code ? error.code : \"-\", (int)error.status, error.path, error.reason);\n  }}\n  return 0;\n}}\n"
    );
    fs::write(root.join("driver.c"), text).unwrap();
    let binary = scratch.path().join("driver");
    let output = Command::new("cc")
        .args(STRICT)
        .args([
            "-g",
            "-O1",
            "-fsanitize=address,undefined",
            "-fno-sanitize-recover=all",
        ])
        .current_dir(&root)
        .args(["driver.c", "agx_runtime.c", &format!("{package}.c"), "-o"])
        .arg(&binary)
        .output()
        .expect("a C compiler");
    succeeded(&output);
    binary
}

fn answers(binary: &Path, rows: &[(String, String)]) -> Vec<Vec<String>> {
    let mut input = String::new();
    for (name, json) in rows {
        let _ = writeln!(input, "{name}\t{json}");
    }
    let mut child = Command::new(binary)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    succeeded(&output);
    let lines: Vec<Vec<String>> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| line.split('\t').map(str::to_owned).collect())
        .collect();
    assert_eq!(lines.len(), rows.len());
    lines
}

fn decide(fixture: &str) {
    let fixture: Value = serde_json::from_str(fixture).unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    let scratch = generated(&fixture["ir"], &bounds());
    let mut types: Vec<_> = cases
        .iter()
        .map(|case| case["type"].as_str().unwrap())
        .collect();
    types.sort_unstable();
    types.dedup();
    let binary = driver(&scratch, &types);
    let rows: Vec<_> = cases
        .iter()
        .map(|case| {
            (
                case["type"].as_str().unwrap().to_owned(),
                case["value"].to_string(),
            )
        })
        .collect();
    let mut problems = Vec::new();
    for (case, answer) in cases.iter().zip(answers(&binary, &rows)) {
        let wanted = case["verdicts"]["rust"].as_str().unwrap();
        let code = case.get("diagnosticCode").and_then(Value::as_str);
        if answer[0] != wanted || (wanted == "reject" && code.is_some_and(|code| code != answer[1]))
        {
            problems.push(format!(
                "{}: {wanted} {code:?}, returned {answer:?}",
                case["id"]
            ));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[trace("FR-198-AC-1", "FR-197-AC-1", "FR-197-AC-2")]
#[test]
fn the_generated_c_decides_every_row_of_the_target_verdicts() {
    decide(VERDICTS);
}

#[trace("FR-198-AC-1")]
#[test]
fn the_generated_c_decides_the_rows_of_rust_and_typescript() {
    decide(SHARED);
}
