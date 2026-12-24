//! The native compiler conformance adapter reads materialized inputs only.

use std::io::Write;
use std::path::Path;

use agent_ix_semantic_compiler::{compatibility, package_files::PackageFiles, MAX_IR_BYTES};
use agent_ix_semantic_ir::json::{parse, to_document_string, write_string, Json};
use agent_ix_semantic_ir::rules::RuleLimits;
use agent_ix_semantic_ir::{decide_with, ResultState};
use ix_trace_rs::implements;
use serde_json::{json, Value};

fn input_file(files: &PackageFiles, path: &str) -> Result<Json, String> {
    let text = files
        .read_text(Path::new(path))
        .map_err(|error| format!("{error:?}"))?;
    parse(&text).map_err(|error| error.to_string())
}

/// The alias-depth bound a corpus manifest or materialized index declares.
///
/// An absent or malformed bound is refused: running unbounded would answer
/// every depth case differently from the corpus's expectation without saying so.
#[implements("FR-140-AC-9")]
fn corpus_limits(declaring: &Json) -> Result<RuleLimits, String> {
    declaring
        .get("depthLimit")
        .and_then(Json::as_i64)
        .and_then(|limit| usize::try_from(limit).ok())
        .map(|limit| RuleLimits {
            alias_depth: Some(limit),
        })
        .ok_or_else(|| "the corpus declares no depthLimit".to_owned())
}

/// Answers the materialized corpus under the alias-depth bound its index declares.
pub(crate) fn run(directory: &Path, output: &mut impl Write) -> Result<u8, (u8, String)> {
    let files =
        PackageFiles::new(directory, MAX_IR_BYTES).map_err(|error| (1, format!("{error:?}")))?;
    let index = input_file(&files, "index.json").map_err(|error| (1, error))?;
    let limits = corpus_limits(&index).map_err(|error| (1, error))?;
    run_with(directory, output, |id, case, out| {
        answer(id, case, limits, out)
    })
}

pub(crate) fn run_typescript(
    directory: &Path,
    output: &mut impl Write,
) -> Result<u8, (u8, String)> {
    let files =
        PackageFiles::new(directory, MAX_IR_BYTES).map_err(|error| (1, format!("{error:?}")))?;
    let index = input_file(&files, "index.json").map_err(|error| (1, error))?;
    let limits = corpus_limits(&index).map_err(|error| (1, error))?;
    run_with(directory, output, |id, case, out| {
        agent_ix_semantic_compiler::typescript::conformance_answer(id, case, limits, out)
    })
}

fn run_with(
    directory: &Path,
    output: &mut impl Write,
    answer: impl Fn(&str, &Json, &mut String) -> Result<(), String>,
) -> Result<u8, (u8, String)> {
    let files =
        PackageFiles::new(directory, MAX_IR_BYTES).map_err(|error| (1, format!("{error:?}")))?;
    let index = input_file(&files, "index.json").map_err(|error| (1, error))?;
    let cases = index
        .get("cases")
        .and_then(Json::as_array)
        .ok_or((1, "missing materialized cases".to_owned()))?;
    let mut payload = String::from("[");
    for (position, row) in cases.iter().enumerate() {
        let id = row
            .get("caseId")
            .and_then(Json::as_str)
            .ok_or((1, "case lacks an ID".to_owned()))?;
        let path = row
            .get("path")
            .and_then(Json::as_str)
            .ok_or((1, format!("{id}: case lacks a path")))?;
        let case = input_file(&files, path).map_err(|error| (1, format!("{id}: {error}")))?;
        if case.get("caseId").and_then(Json::as_str) != Some(id) {
            return Err((
                1,
                format!("{path}: materialized case ID differs from the index"),
            ));
        }
        if position > 0 {
            payload.push(',');
        }
        answer(id, &case, &mut payload).map_err(|error| (1, format!("{id}: {error}")))?;
    }
    payload.push_str("]\n");
    output
        .write_all(payload.as_bytes())
        .map_err(|error| (1, error.to_string()))?;
    Ok(0)
}

/// Admits the case's whole input bundle through the strict bundle reader and
/// classifies it against `before` with the compiler's own FR-051 diff.
#[implements("FR-140-AC-8")]
fn answer(id: &str, case: &Json, limits: RuleLimits, out: &mut String) -> Result<(), String> {
    let input = case
        .get("input")
        .ok_or("materialized input bundle is missing")?;
    let verdict = decide_with(input, limits);
    out.push_str("{\"adapter\":\"compiler-frontend\",\"adapterVersion\":\"1.0.0\",\"caseId\":");
    write_string(out, id);
    out.push_str(",\"support\":\"supported\",\"resultState\":");
    write_string(out, verdict.result_state.as_str());
    out.push_str(",\"diagnostics\":[");
    for (index, finding) in verdict.diagnostics.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        finding.write_json(out);
    }
    out.push_str("],\"normalized\":");
    // FR-059 expects comparison bytes even when the bundle was refused.
    write_string(out, &verdict.normalized);
    if let Some(before) = case.get("before") {
        out.push_str(",\"classification\":");
        let before_verdict = decide_with(before, limits);
        if verdict.result_state == ResultState::Invalid
            || before_verdict.result_state == ResultState::Invalid
        {
            write_string(out, "invalid");
        } else {
            let policy = input.get("consumerPolicy").map(serde_value).transpose()?;
            let evidence = json!({"consumerPolicies":policy.into_iter().collect::<Vec<_>>()});
            let before_ir = before.get("ir").ok_or("the before bundle carries no ir")?;
            let after_ir = input.get("ir").ok_or("the input bundle carries no ir")?;
            let report =
                compatibility::diff(&serde_value(before_ir)?, &serde_value(after_ir)?, &evidence)
                    .map_err(|error| error.to_string())?;
            let classification = serde_json::to_value(report.aggregate_disposition)
                .map_err(|error| error.to_string())?;
            write_string(
                out,
                classification
                    .as_str()
                    .ok_or("invalid disposition serialization")?,
            );
        }
    }
    out.push('}');
    Ok(())
}

fn serde_value(value: &Json) -> Result<Value, String> {
    agent_ix_extraction_frontend::json_input::from_str(&to_document_string(value))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use agent_ix_semantic_ir::json::{to_canonical_string, Json};
    use agent_ix_semantic_ir::patch::apply;
    use ix_trace_rs::trace;

    use super::{answer, corpus_limits, parse, run};

    fn read(path: &str) -> Json {
        let full = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path);
        let text = fs::read_to_string(&full)
            .unwrap_or_else(|error| panic!("{} is readable: {error}", full.display()));
        parse(&text).unwrap_or_else(|error| panic!("{path} is JSON: {error}"))
    }

    fn built(bases: &[(String, Json)], case: &Json, base: &str, ops: &str) -> Json {
        let id = case.get(base).and_then(Json::as_str).unwrap_or_default();
        let (_, document) = bases
            .iter()
            .find(|(known, _)| known == id)
            .unwrap_or_else(|| panic!("the corpus indexes the base {id}"));
        let operations = case.get(ops).and_then(Json::as_array).unwrap_or(&[]);
        apply(document, operations)
            .unwrap_or_else(|error| panic!("the patch applies: {}", error.message))
    }

    /// Every case the corpus declares, answered through the compiler-frontend
    /// path under the corpus depth bound, equals its authored expectation. A
    /// regression in admission or classification fails here by case id.
    #[trace(
        "TC-2090",
        "TC-2091",
        "TC-2093",
        "TC-2094",
        "FR-140-AC-8",
        "FR-140-AC-9",
        "FR-050-AC-23",
        "FR-050-AC-24",
        "FR-022-AC-7",
        "TC-2140",
        "TC-2141",
        "TC-2142",
        "TC-2143",
        "TC-2144",
        "TC-2145",
        "TC-2146",
        "TC-2147",
        "FR-144-AC-27",
        "FR-144-AC-29",
        "FR-144-AC-30",
        "FR-068-AC-52",
        "FR-068-AC-53",
        "FR-068-AC-54",
        "FR-142-AC-21",
        "FR-142-AC-22",
        "FR-142-AC-23",
        "TC-2180",
        "FR-050-AC-26",
        "FR-050-AC-27",
        "TC-2183",
        "FR-144-AC-36",
        "TC-2184",
        "TC-2185",
        "TC-2186",
        "TC-2187",
        "TC-2188",
        "TC-2189",
        "TC-2190",
        "TC-2191",
        "FR-144-AC-37",
        "FR-144-AC-38",
        "FR-144-AC-39",
        "FR-144-AC-40",
        "FR-029-AC-9",
        "TC-2220",
        "TC-2221",
        "TC-2222",
        "FR-029-AC-10",
        "FR-029-AC-11",
        "FR-029-AC-12",
        "TC-2225",
        "FR-144-AC-41",
        "TC-2226",
        "TC-2227",
        "FR-144-AC-42",
        "FR-144-AC-43",
        "TC-2228",
        "TC-2229",
        "FR-148-AC-10",
        "FR-050-AC-28",
        "TC-2230",
        "TC-2231",
        "TC-2232",
        "TC-2233",
        "TC-2234",
        "TC-2235",
        "TC-2236",
        "TC-2237",
        "TC-2238",
        "FR-144-AC-44",
        "FR-144-AC-45",
        "FR-144-AC-46",
        "FR-050-AC-29",
        "FR-050-AC-30",
        "FR-050-AC-31",
        "FR-050-AC-32",
        "FR-050-AC-33",
        "FR-144-AC-47",
        "FR-146-AC-2",
        "FR-146-AC-29",
        "FR-146-AC-30",
        "FR-146-AC-31",
        "FR-146-AC-32",
        "FR-146-AC-33",
        "TC-2181",
        "TC-2182",
        "FR-144-AC-31",
        "FR-144-AC-32",
        "FR-144-AC-33",
        "FR-144-AC-34",
        "FR-144-AC-35"
    )]
    #[test]
    fn every_case_matches_through_the_compiler_frontend() {
        let manifest = read("conformance/corpus.json");
        let limits = corpus_limits(&manifest).expect("the manifest declares a depth limit");
        let bases: Vec<(String, Json)> = manifest
            .get("bases")
            .and_then(Json::as_array)
            .expect("the manifest indexes its bases")
            .iter()
            .map(|base| {
                let id = base.get("id").and_then(Json::as_str).unwrap_or_default();
                let path = base.get("path").and_then(Json::as_str).unwrap_or_default();
                (id.to_owned(), read(path))
            })
            .collect();
        let cases = manifest
            .get("cases")
            .and_then(Json::as_array)
            .expect("the manifest indexes its cases");
        assert!(
            cases.len() > 100,
            "the corpus indexes {} cases",
            cases.len()
        );
        let mut failures = Vec::new();
        for row in cases {
            let id = row.get("id").and_then(Json::as_str).unwrap_or_default();
            let path = row.get("path").and_then(Json::as_str).unwrap_or_default();
            let case = read(path);
            let mut members = vec![("input".to_owned(), built(&bases, &case, "base", "ops"))];
            if case.has("beforeBase") {
                members.push((
                    "before".to_owned(),
                    built(&bases, &case, "beforeBase", "beforeOps"),
                ));
            }
            let mut out = String::new();
            if let Err(error) = answer(id, &Json::Object(members), limits, &mut out) {
                failures.push(format!("{id}: {error}"));
                continue;
            }
            let answered = parse(&out).expect("the answer is JSON");
            let expected = case.get("expected").expect("an authored expectation");
            let render = |value: Option<&Json>| value.map(to_canonical_string);
            for member in ["resultState", "classification"] {
                if render(answered.get(member)) != render(expected.get(member)) {
                    failures.push(format!("{id}: {member} differs from the expectation"));
                }
            }
            let list = |value: &Json| -> Vec<Json> {
                value
                    .get("diagnostics")
                    .and_then(Json::as_array)
                    .unwrap_or(&[])
                    .to_vec()
            };
            let (got, want) = (list(&answered), list(expected));
            let same_diagnostics = got.len() == want.len()
                && got.iter().zip(&want).all(|(got, want)| {
                    let inner = |value: &Json, name: &str| {
                        render(value.get("diagnostic").and_then(|inner| inner.get(name)))
                    };
                    got.get("pointer") == want.get("pointer")
                        && ["code", "severity", "owner", "blocking", "locus"]
                            .iter()
                            .all(|name| inner(got, name) == inner(want, name))
                });
            if !same_diagnostics {
                failures.push(format!("{id}: diagnostics differ from the expectation"));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// The adapter reads the bound from the materialized index it is handed, and
    /// refuses an index that declares none.
    #[trace("FR-140-AC-9")]
    #[test]
    fn the_adapter_reads_its_depth_bound_from_the_index() {
        let directory = tempfile::tempdir().expect("a scratch directory");
        let write = |index: &str| {
            fs::write(directory.path().join("index.json"), index).expect("index written");
        };
        let mut output = Vec::new();

        write(r#"{"corpusVersion":"x","cases":[]}"#);
        let refused = run(directory.path(), &mut output).expect_err("an index without a bound");
        assert_eq!(refused.0, 1);
        assert!(refused.1.contains("depthLimit"), "{}", refused.1);

        write(r#"{"corpusVersion":"x","depthLimit":256,"cases":[]}"#);
        assert_eq!(run(directory.path(), &mut output), Ok(0));
        assert_eq!(output, b"[]\n");

        let limits = corpus_limits(&parse(r#"{"depthLimit":3}"#).expect("JSON")).expect("a bound");
        assert_eq!(limits.alias_depth, Some(3));
    }
}
