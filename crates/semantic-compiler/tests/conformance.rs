//! Checks the independent oracle and the native TypeScript conformance route.

use std::{path::Path, process::Command};

use ix_trace_rs::trace;
use serde_json::{json, Value};

fn node_json(program: &str, args: &[&str]) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = Command::new("node")
        .current_dir(root)
        .args(["--input-type=module", "--eval", program])
        .args(args)
        .output()
        .expect("run the Node conformance code");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("the conformance code returns JSON")
}

#[test]
#[trace("TC-290", "FR-036-AC-1")]
fn every_authored_result_passes_the_corpus_gate() {
    let gate_failures = node_json(
        r#"
        import { corpusGates } from "./conformance/corpus.mjs";
        console.log(JSON.stringify(corpusGates()));
        "#,
        &[],
    );
    assert_eq!(gate_failures, json!([]), "{gate_failures:#}");
}

#[test]
#[trace("TC-296", "FR-036-AC-7")]
fn oracle_classifies_field_additions_from_authored_presence() {
    let verdicts = node_json(
        r#"
        import { loadCase, oracleVerdict } from "./conformance/corpus.mjs";
        const verdicts = ["COMP-003", "COMP-004", "COMP-005", "COMP-006", "COMP-007", "COMP-008"]
            .map(id => oracleVerdict(loadCase(id)));
        console.log(JSON.stringify(verdicts));
        "#,
        &[],
    );
    let expected = [
        "breaking",
        "conditional",
        "conditional",
        "conditional",
        "conditional",
        "breaking",
    ];
    let verdicts = verdicts.as_array().unwrap();
    assert_eq!(verdicts.len(), expected.len());
    for (verdict, classification) in verdicts.iter().zip(expected) {
        assert_eq!(verdict["resultState"], "success", "{verdict}");
        assert_eq!(verdict["classification"], classification, "{verdict}");
    }
    let mixed = verdicts[0]["changes"].as_array().unwrap();
    for prefix in ["required field ", "optional field "] {
        assert!(mixed.iter().any(|change| change["message"]
            .as_str()
            .is_some_and(|message| message.starts_with(prefix))));
    }
}

#[test]
#[trace("FR-036-AC-31")]
fn oracle_classifies_variant_additions_using_the_after_policy() {
    let verdicts = node_json(
        r#"
        import { buildBefore, buildInput, loadCase } from "./conformance/corpus.mjs";
        import { classify } from "./conformance/oracle/oracle.mjs";

        const { consumerPolicy } = buildInput(loadCase("ENUM-007"));
        const verdicts = {};
        for (const id of ["ENUM-004", "UNION-004"]) {
            const entry = loadCase(id);
            const before = { ...buildBefore(entry), consumerPolicy };
            const after = buildInput(entry);
            verdicts[id] = { absent: classify(before, after).classification };
            for (const unknownExtensions of ["reject", "preserve", "surface"]) {
                const policy = { ...consumerPolicy, unknownExtensions };
                verdicts[id][unknownExtensions] =
                    classify(before, { ...after, consumerPolicy: policy }).classification;
            }
        }
        console.log(JSON.stringify(verdicts));
        "#,
        &[],
    );
    let expected = json!({
        "absent": "breaking",
        "reject": "breaking",
        "preserve": "additive",
        "surface": "additive",
    });
    assert_eq!(
        verdicts,
        json!({"ENUM-004": expected, "UNION-004": expected})
    );
}

#[test]
#[trace("FR-069-AC-12", "FR-069-AC-13")]
fn native_typescript_adapter_agrees_with_the_oracle() {
    let report = node_json(
        r#"
        import { readFileSync } from "node:fs";
        import { run } from "./conformance/runner/differential.mjs";

        const read = (path) => JSON.parse(readFileSync(path, "utf8"));
        const id = "typescript-backend";
        const registry = read("conformance/adapters/registry.json");
        const adapter = registry.adapters.find((entry) => entry.id === id);
        adapter.command = [process.argv[1], "conformance-typescript"];
        registry.adapters = [adapter];
        const thresholds = read("conformance/thresholds.json");
        thresholds.thresholds = thresholds.thresholds.filter((entry) => entry.adapter === id);
        const divergences = read("conformance/divergences.json");
        divergences.divergences = divergences.divergences.filter((entry) => entry.adapter === id);
        console.log(JSON.stringify(run({ registry, thresholds, divergences })));
        "#,
        &[env!("CARGO_BIN_EXE_semantic-compiler")],
    );
    assert_eq!(report["problems"], json!([]), "{}", report["problems"]);
    assert_eq!(
        report["divergences"],
        json!([]),
        "{}",
        report["divergences"]
    );
    assert_eq!(report["exitCode"], json!(0));
    let case_count = report["cases"].as_u64().expect("the corpus case count");
    assert!(case_count > 0, "the corpus must supply cases");
    assert_eq!(
        report["adapters"],
        json!([{
            "adapter": "typescript-backend",
            "status": "available",
            "matched": case_count,
            "unmet": 0,
            "failed": 0,
        }])
    );
}
