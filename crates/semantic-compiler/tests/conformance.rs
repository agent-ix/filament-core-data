//! Checks the independent oracle and the native TypeScript conformance route.

use std::{fs, path::Path, process::Command};

use ix_trace_rs::trace;
use jsonschema::{Draft, Registry};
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

fn projected_payload_admitted(ir: &Value, type_name: &str, payload: &Value) -> bool {
    let projection = agent_ix_semantic_compiler::json_schema::project(
        &agent_ix_semantic_ir::json::parse(&ir.to_string()).unwrap(),
    );
    assert!(
        projection
            .diagnostics
            .iter()
            .all(|finding| !finding.blocking),
        "{:?}",
        projection.diagnostics
    );
    let mut registry = Registry::new();
    let mut target = None;
    for output in projection.files {
        let schema: Value = serde_json::from_str(&output.text).unwrap();
        if let Some(identity) = schema["$id"].as_str() {
            registry = registry
                .add(identity, Draft::Draft202012.create_resource(schema.clone()))
                .unwrap();
        }
        if output.path == format!("{type_name}.json") {
            target = Some(schema);
        }
    }
    let registry = registry.prepare().unwrap();
    jsonschema::draft202012::options()
        .with_registry(&registry)
        .build(&target.expect("the selected type has a generated schema"))
        .unwrap()
        .is_valid(payload)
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
#[trace("FR-036-AC-32", "FR-051-AC-44")]
fn bounded_compatibility_uses_observed_payload_acceptance() {
    let cases = node_json(
        r#"
        import { buildBefore, buildInput, loadCase, oracleVerdict } from "./conformance/corpus.mjs";
        import { admitInstance } from "./conformance/oracle/oracle.mjs";
        const witnesses = [
            ["CONS-004", "Text", "Text", "😀", "agent-ix.conformance.TEXT_MIN_LENGTH"],
            ["CONS-067", "Count", "Count", 0, "agent-ix.conformance.COUNT_MIN"],
            ["CONS-068", "Text", "Text", "abcde", "OK"],
            ["COMP-009", "Text", "PlainText", "x", "OK"],
            ["COMP-010", "Text", "StrictText", "x", "agent-ix.conformance.TEXT_MIN_LENGTH"],
        ];
        const probe = (bundle, type, value) => {
            const copy = structuredClone(bundle);
            const node = copy.ir.types.find(node => node.displayName === "Node");
            const field = node.fields.find(field => field.name === "label");
            field.name = "value";
            field.typeRef = "ix://agent-ix/conformance/" + type;
            return admitInstance(copy, node.identity, { value });
        };
        console.log(JSON.stringify(witnesses.map(([id, oldType, newType, value, expectedCode]) => {
            const entry = loadCase(id);
            const before = buildBefore(entry);
            const after = buildInput(entry);
            return { id, before: before.ir, after: after.ir, oldType, newType, value, expectedCode,
                oldVerdict: probe(before, oldType, value),
                newVerdict: probe(after, newType, value), classification: oracleVerdict(entry).classification };
        })));
        "#,
        &[],
    );
    for case in cases.as_array().unwrap() {
        let code = case["expectedCode"].as_str().unwrap();
        let survives = code == "OK";
        assert_eq!(case["oldVerdict"], json!({"ok": true, "code": "OK"}));
        assert_eq!(case["newVerdict"], json!({"ok": survives, "code": code}));
        assert_eq!(
            case["classification"],
            if survives { "patch" } else { "breaking" },
            "{}",
            case["id"]
        );
        for (side, pass, type_name) in [
            ("before", true, case["oldType"].as_str().unwrap()),
            ("after", survives, case["newType"].as_str().unwrap()),
        ] {
            let mut ir = case[side].clone();
            ir["types"].as_array_mut().unwrap().retain(|node| {
                matches!(
                    node["displayName"].as_str(),
                    Some("Text" | "Count" | "PlainText" | "StrictText")
                )
            });
            assert_eq!(
                projected_payload_admitted(&ir, type_name, &case["value"]),
                pass,
                "{} {side}",
                case["id"]
            );
        }
    }
}

#[test]
#[trace("FR-036-AC-32", "FR-051-AC-44")]
fn field_local_bound_rejects_a_previously_admitted_record() {
    let case = node_json(
        r#"
        import { buildBefore, buildInput, loadCase } from "./conformance/corpus.mjs";
        import { admitInstance, resolve } from "./conformance/oracle/oracle.mjs";
        const entry = loadCase("CONS-069");
        const before = buildBefore(entry);
        const after = buildInput(entry);
        const payload = { id: "id", label: "x", elapsed: 0, status: "draft" };
        const probe = (bundle, payload) => {
            const types = new Map(bundle.ir.types.map(type => [type.identity, type]));
            const node = types.get("ix://agent-ix/conformance/Node");
            const fields = new Map(node.fields.map(field => [field.name, field]));
            if (Object.keys(payload).some(name => !fields.has(name)) ||
                node.fields.some(field => field.presence === "required" && !Object.hasOwn(payload, field.name)))
                throw new Error("the full record must supply its declared required fields");
            const results = {};
            for (const [name, value] of Object.entries(payload)) {
                const field = fields.get(name);
                const resolved = resolve(types, field.typeRef);
                if (resolved.kind === "enum") {
                    results[name] = resolved.definition.variants.some(member => member.name === value) ? "OK" : "UNKNOWN_ENUM_MEMBER";
                    continue;
                }
                const copy = structuredClone(bundle);
                copy.ir.types.find(type => type.identity === node.identity)
                    .fields.find(member => member.name === name).name = "value";
                results[name] = admitInstance(copy, node.identity, { value }).code;
            }
            return results;
        };
        console.log(JSON.stringify({before: before.ir, after: after.ir, payload,
            oldVerdicts: probe(before, payload), newVerdicts: probe(after, payload)}));
        "#,
        &[],
    );
    assert_eq!(
        case["oldVerdicts"],
        json!({"id":"OK", "label":"OK", "elapsed":"OK", "status":"OK"})
    );
    assert_eq!(
        case["newVerdicts"],
        json!({"id":"OK", "label":"agent-ix.conformance.TEXT_MIN_LENGTH", "elapsed":"OK", "status":"OK"})
    );
    assert!(projected_payload_admitted(
        &case["before"],
        "Node",
        &case["payload"]
    ));
    assert!(!projected_payload_admitted(
        &case["after"],
        "Node",
        &case["payload"]
    ));
}

#[test]
#[trace("FR-036-AC-32", "FR-051-AC-32", "FR-051-AC-40", "FR-051-AC-44")]
fn bounded_compatibility_review_controls_use_the_same_inputs_across_routes() {
    let cases = node_json(
        r#"
        import { loadBase } from "./conformance/corpus.mjs";
        import { admitInstance, classify } from "./conformance/oracle/oracle.mjs";
        const base = () => loadBase("core-2-0");
        const type = (bundle, name) => bundle.ir.types.find(node => node.displayName === name);
        const label = bundle => type(bundle, "Node").fields.find(field => field.name === "label");
        const annotated = (bundle, keyword, operands) => ({
            ...structuredClone(type(bundle, "Text").constraints[0]), keyword, operands,
        });
        const alias = (bundle, name, bounds = []) => {
            const node = { ...structuredClone(type(bundle, "Millis")), displayName: name,
                identity: "ix://agent-ix/conformance/" + name,
                target: type(bundle, "Text").identity, constraints: bounds };
            bundle.ir.types.push(node);
            return node.identity;
        };
        const probe = (bundle, ref, input) => {
            const copy = structuredClone(bundle);
            const field = label(copy);
            field.name = "value";
            field.typeRef = ref;
            return admitInstance(copy, type(copy, "Node").identity, {value: input}).ok;
        };
        const controls = [];
        const add = (name, before, after, expected, admitted = true, witness) => {
            controls.push({name, before, after, expected, admitted,
                oracle: classify(before, after).classification,
                witness: witness ? [probe(before, witness[0], witness[1]), probe(after, witness[0], witness[1])] : null,
                expectedWitness: witness?.slice(2) ?? null});
        };
        const native = "ix://filament/native/String";
        let before = base();
        label(before).typeRef = native;
        let after = structuredClone(before);
        label(after).constraints = [{ ...annotated(after, "minLength", {value: 5}),
            identity: "ix://agent-ix/conformance/constraint/review-label-min",
            appliesTo: label(after).identity }];
        add("native-string", before, after, "breaking", true, [native, "x", true, false]);

        const [min, max] = ["-170141183460469231731687303715884105728", "170141183460469231731687303715884105727"];
        for (const [exclusive, other, limit] of [
            ["exclusiveMin", "max", max], ["exclusiveMax", "min", min],
        ]) {
            before = base();
            const count = type(before, "Count");
            const original = count.constraints[0];
            count.constraints = [
                {...original, keyword: exclusive, operands: {value: exclusive === "exclusiveMin" ? "-1" : "1"}},
                {...original, identity: "ix://agent-ix/conformance/constraint/review-other-bound",
                    keyword: other, operands: {value: limit}}
            ];
            after = structuredClone(before);
            type(after, "Count").constraints[0].operands.value = limit;
            add(exclusive, before, after, "breaking", true, [count.identity, "0", true, false]);
        }

        before = base();
        after = structuredClone(before);
        type(after, "Text").constraints[0] = annotated(after, "nonEmpty", {});
        add("keyword-precedence", before, after, "breaking");

        after = structuredClone(before);
        type(after, "Text").constraints[0].operands.flags = true;
        add("unsupported-operands", before, after, "conditional", false);

        before = base();
        const plain = alias(before, "PlainReviewText");
        after = structuredClone(before);
        type(after, "TextList").items = plain;
        type(after, "TextMap").values = plain;
        const payloadVariant = type(after, "Payload").variants.find(
            variant => variant.payloadType === type(after, "Text").identity,
        );
        payloadVariant.payloadType = plain;
        add("non-field-aliases", before, after, "patch");

        before = base();
        const plainNode = alias(before, "PlainReviewNode");
        type(before, "PlainReviewNode").target = type(before, "Node").identity;
        after = structuredClone(before);
        type(after, "NodeRef").target = plainNode;
        add("reference-target", before, after, "breaking");

        before = base();
        type(before, "Text").constraints[0].operands.value = 6;
        const redundant = alias(before, "RedundantReviewText", [
            { ...annotated(before, "minLength", {value: 5}),
                identity: "ix://agent-ix/conformance/constraint/review-redundant-length",
                appliesTo: "ix://agent-ix/conformance/RedundantReviewText" },
        ]);
        after = structuredClone(before);
        label(after).typeRef = redundant;
        add("equal-interval-different-predicates", before, after, "conditional");

        before = base();
        const text = type(before, "Text");
        text.scalar = "decimal";
        text.decimal = {precision: 4, scale: 2};
        text.constraints[0] = annotated(before, "min", {value: "0.01"});
        after = structuredClone(before);
        type(after, "Text").constraints[0].operands.value = "0.02";
        add("decimal", before, after, "breaking", true, [text.identity, "0.01", true, false]);

        before = base();
        type(before, "Text").constraints.push({
            ...annotated(before, "enumValues", {values: ["abcde"]}),
            identity: "ix://agent-ix/conformance/constraint/review-text-values",
        });
        after = structuredClone(before);
        type(after, "Text").constraints[0].operands.value = 5;
        add("opaque-predicate", before, after, "conditional", true,
            [type(before, "Text").identity, "x", false, false]);
        console.log(JSON.stringify(controls));
        "#,
        &[],
    );
    let directory = tempfile::tempdir().unwrap();
    for case in cases.as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let before = &case["before"];
        let after = &case["after"];
        let expected = case["expected"].as_str().unwrap();
        let admitted = case["admitted"].as_bool().unwrap();
        assert_eq!(case["oracle"], expected, "{name}");
        assert_eq!(case["witness"], case["expectedWitness"], "{name}");
        let parse =
            |bundle: &Value| agent_ix_semantic_ir::json::parse(&bundle.to_string()).unwrap();
        let (before_bundle, after_bundle) = (parse(before), parse(after));
        let admitted_by_reader =
            |bundle| agent_ix_semantic_ir::decide(bundle).result_state.as_str() == "success";
        assert!(admitted_by_reader(&before_bundle), "{name} baseline");
        assert_eq!(
            admitted_by_reader(&after_bundle),
            admitted,
            "{name} candidate"
        );
        let reader =
            agent_ix_semantic_ir::compat::classify(&before_bundle, &after_bundle, true, admitted);
        assert_eq!(
            reader.as_str(),
            if admitted { expected } else { "invalid" },
            "{name}"
        );
        let mut output = String::new();
        agent_ix_semantic_compiler::typescript::conformance_answer(
            name,
            &parse(&json!({"before": before, "input": after})),
            agent_ix_semantic_ir::rules::RuleLimits::default(),
            &mut output,
        )
        .unwrap();
        let typescript: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(
            typescript["classification"],
            if admitted { expected } else { "invalid" },
            "{name}"
        );

        let old_file = directory.path().join(format!("{name}-old.json"));
        let new_file = directory.path().join(format!("{name}-new.json"));
        let report_file = directory.path().join(format!("{name}-report.json"));
        fs::write(&old_file, before["ir"].to_string()).unwrap();
        fs::write(&new_file, after["ir"].to_string()).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_semantic-compiler"));
        command
            .args(["diff", "--old"])
            .arg(old_file)
            .arg("--new")
            .arg(new_file)
            .arg("--out")
            .arg(&report_file);
        if admitted {
            command.arg("--require-compatible");
        }
        let outcome = command.output().unwrap();
        assert_eq!(
            outcome.status.code(),
            Some(i32::from(
                expected == "breaking" || (admitted && expected == "conditional")
            )),
            "{name}: {outcome:?}"
        );
        let report: Value = serde_json::from_slice(&fs::read(report_file).unwrap()).unwrap();
        assert_eq!(report["aggregateDisposition"], expected, "{name}");
    }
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
