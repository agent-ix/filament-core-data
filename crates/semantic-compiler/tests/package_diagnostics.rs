use ix_trace_rs::trace;
use serde_json::Value;
use std::{fs, process::Command};

const PACKAGE: &str = include_str!(
    "../../../test/fixtures/compiler/shared/typespec/records-and-scalars/package-manifest.json"
);
const PROFILE: &str = include_str!("../../../fixtures/semantic/v1/positive/profile.json");
const MAPPING: &str = include_str!("../../../fixtures/semantic/v1/positive/mapping.json");

#[test]
#[trace("FR-047-AC-6")]
fn native_compile_reports_each_schema_problem_at_its_authored_key() {
    let cases = [
        (
            "package-manifest.json",
            "manifest",
            "INVALID_MANIFEST",
            PACKAGE.replace("\"additive\"", "\"invalid\"").replace(
                "\n\t\"targets\": [\"json-schema\"]",
                "\n\t\"targets\": false",
            ),
            [(19, 4), (22, 2)],
        ),
        (
            "profiles/default.json",
            "profile",
            "INVALID_PROFILE",
            PROFILE
                .replace("\"authored-representation\"", "false")
                .replace("\"semantic-lossless\"", "false"),
            [(5, 2), (7, 2)],
        ),
        (
            "mappings/artifact-markdown.json",
            "mapping",
            "INVALID_MAPPING",
            MAPPING
                .replace(
                    "\"sourceType\": \"ix://agent-ix/assurance/Artifact\"",
                    "\"sourceType\": false",
                )
                .replace(
                    "\"representation\": \"markdown\"",
                    "\"representation\": false",
                ),
            [(5, 2), (7, 2)],
        ),
    ];
    for (path, kind, code, text, positions) in cases {
        let scratch = tempfile::tempdir().unwrap();
        let root = scratch.path().join("package");
        fs::create_dir_all(root.join("profiles")).unwrap();
        fs::create_dir_all(root.join("mappings")).unwrap();
        let manifest = if kind == "mapping" {
            PACKAGE.replace(
                "\"mappings\": []",
                "\"mappings\": [\"ix://agent-ix/assurance/mapping/artifact-markdown\"]",
            )
        } else {
            PACKAGE.to_owned()
        };
        fs::write(root.join("package-manifest.json"), manifest).unwrap();
        fs::write(root.join(path), text).unwrap();
        let output = scratch.path().join("ir.json");
        let diagnostics = scratch.path().join("diagnostics.json");
        let result = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"))
            .args(["compile", "--package"])
            .arg(root)
            .arg("--out")
            .arg(&output)
            .arg("--diagnostics")
            .arg(&diagnostics)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1), "{kind}: {result:?}");
        assert!(!output.exists(), "{kind}");
        let findings: Vec<Value> = serde_json::from_slice(&fs::read(diagnostics).unwrap()).unwrap();
        assert_eq!(findings.len(), 2, "{kind}: {findings:?}");
        for (finding, (line, column)) in findings.iter().zip(positions) {
            assert_eq!(finding["code"], format!("agent-ix.compiler.{code}"));
            assert_eq!(finding["locus"]["path"], path);
            assert_eq!(
                finding["locus"]["sourceIdentity"],
                format!("ix://agent-ix/records-and-scalars/source/{kind}"),
            );
            assert_eq!(finding["locus"]["startLine"], line, "{kind}: {findings:?}");
            assert_eq!(
                finding["locus"]["startColumn"], column,
                "{kind}: {findings:?}"
            );
        }
    }
}
