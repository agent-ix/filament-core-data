//! Comparison of the bundled Python packages with the complete locked environment.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use agent_ix_semantic_compiler::release_support::{check_python_route, PYTHON_TARGETS};
use agent_ix_semantic_compiler::support::{SETUP, SITE_PACKAGES};
use ix_trace_rs::implements;
use serde_json::{json, Value};

use crate::artifacts::{invalid, json_file, logged, read_files, Result, Runner};
use crate::bundle::{copy, Bundle};
use crate::compiler::Compiler;

const DOCUMENTS: &str = "fixtures/semantic/v1";

/// What one `generate` command gave.
struct Outcome {
    status: Option<i32>,
    files: BTreeMap<PathBuf, Vec<u8>>,
    message: String,
}

/// Generate every document with both sets of packages, and record the results.
#[implements("FR-190-AC-16")]
pub(super) fn compare(runner: &Runner, compiler: &Compiler, bundle: &Bundle) -> Result<()> {
    let work = compiler.root.join("python-route");
    fs::create_dir(&work)?;
    let complete = complete_environment(runner, compiler, bundle, &work)?;
    let mut rows = Vec::new();
    let documents = documents(&compiler.source.join(DOCUMENTS))?;
    for (index, (document, ir)) in documents.iter().enumerate() {
        let input = work.join(format!("{index}.ir.json"));
        json_file(&input, ir)?;
        for target in PYTHON_TARGETS {
            let generate = |root: &Path, packages: &str| {
                let output = work.join(format!("{index}-{target}-{packages}"));
                outcome(runner, root, &input, target, &output)
            };
            rows.push(row(
                document,
                target,
                &generate(&bundle.root, "bundled")?,
                &generate(&complete, "complete")?,
            ));
        }
    }
    json_file(&compiler.root.join("python-route.json"), &rows)?;
    check_python_route(&Value::Array(rows))?;
    Ok(())
}

/// The bundle's executable and backend, with every package of the locked
/// environment in place of the bundle's packages.
fn complete_environment(
    runner: &Runner,
    compiler: &Compiler,
    bundle: &Bundle,
    work: &Path,
) -> Result<PathBuf> {
    let root = work.join("complete");
    copy(&bundle.root.join("bin"), &root.join("bin"), &|_| true)?;
    let python = root.join("python");
    logged(
        runner
            .command(&root, SETUP[0], &[])?
            .args(&SETUP[1..])
            .arg(&python),
        &work.join("setup.log"),
    )?;
    let site = python.join(SITE_PACKAGES);
    copy(
        &compiler.source.join(".venv").join(SITE_PACKAGES),
        &site,
        &|_| true,
    )?;
    let backend = Path::new(SITE_PACKAGES).join("python_backend");
    copy(
        &bundle.root.join("python").join(backend),
        &site.join("python_backend"),
        &|_| true,
    )?;
    // Without the packages that the bundle leaves out, the comparison shows nothing.
    if !site.join("black").is_dir() {
        return Err(invalid("the locked Python environment has no black").into());
    }
    Ok(root)
}

fn outcome(
    runner: &Runner,
    root: &Path,
    input: &Path,
    target: &str,
    output: &Path,
) -> Result<Outcome> {
    let result = runner
        .command(root, root.join("bin/semantic-compiler"), &[])?
        .args(["generate", "--target", target, "--ir"])
        .arg(input)
        .arg("--out-root")
        .arg(output)
        .output()?;
    let mut files = BTreeMap::new();
    if output.exists() {
        read_files(output, Path::new(""), &mut files)?;
    }
    Ok(Outcome {
        status: result.status.code(),
        files,
        message: String::from_utf8_lossy(&result.stderr).trim().to_owned(),
    })
}

fn row(document: &str, target: &str, bundled: &Outcome, complete: &Outcome) -> Value {
    json!({
        "document": document,
        "target": target,
        "status": bundled.status,
        "equal": bundled.status == complete.status && bundled.files == complete.files,
        "message": bundled.message,
    })
}

/// Every IR 2.0.0 document below a directory: a JSON file, or its `ir` member.
#[implements("FR-190-AC-16")]
fn documents(directory: &Path) -> Result<Vec<(String, Value)>> {
    let mut files = BTreeMap::new();
    read_files(directory, Path::new(""), &mut files)?;
    let mut found = Vec::new();
    for (path, bytes) in files {
        if path.extension().is_none_or(|suffix| suffix != "json") {
            continue;
        }
        let content: Value = serde_json::from_slice(&bytes)
            .map_err(|error| invalid(format!("{}: {error}", path.display())))?;
        for candidate in [&content, &content["ir"]] {
            if candidate["contractVersion"] == "2.0.0" && candidate["types"].is_array() {
                found.push((path.display().to_string(), candidate.clone()));
            }
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use ix_trace_rs::trace;

    use super::*;

    fn outcome(status: i32, text: &str, message: &str) -> Outcome {
        Outcome {
            status: Some(status),
            files: BTreeMap::from([(PathBuf::from("Reading.py"), text.into())]),
            message: message.into(),
        }
    }

    #[test]
    #[trace("FR-190-AC-16", "TC-2605")]
    fn a_case_that_needs_an_absent_package_is_found() {
        let good = || outcome(0, "class Reading: ...", "");
        let rows = |bundled: &Outcome| {
            PYTHON_TARGETS
                .iter()
                .map(|target| row("model.json", target, bundled, &good()))
                .collect::<Value>()
        };
        check_python_route(&rows(&good())).unwrap();
        let absent = outcome(1, "", "ModuleNotFoundError: No module named 'black'");
        let hold = check_python_route(&rows(&absent)).unwrap_err().to_string();
        for named in ["model.json", PYTHON_TARGETS[0], "'black'"] {
            assert!(hold.contains(named), "{hold}");
        }
        assert!(check_python_route(&rows(&outcome(0, "class Other: ...", ""))).is_err());
    }

    #[test]
    #[trace("FR-190-AC-16", "TC-2605")]
    fn each_fixture_document_is_compared() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(DOCUMENTS);
        let names = documents(&fixtures)
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>();
        for name in [
            "positive/semantic-ir-v2-constructs.json",
            "target-verdicts.json",
        ] {
            assert!(names.iter().any(|found| found == name), "{names:?}");
        }
        assert!(!names.iter().any(|name| name == "transformation-kinds.json"));
    }
}
