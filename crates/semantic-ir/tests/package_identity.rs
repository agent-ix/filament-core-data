use agent_ix_semantic_ir::{decide, json::parse};
use ix_trace_rs::trace;

const BASE: &str = include_str!("../../../conformance/bases/package-2-0.json");
const SCHEMA: &str = "agent-ix.semantic-ir.SCHEMA_VIOLATION";

#[test]
#[trace("TC-2691", "FR-021-AC-8")]
fn package_manifest_import_and_graph_identities_accept_hierarchical_names() {
    let source = BASE
        .replace("agent-ix/conformance", "example/qsl-5114/hanoi")
        .replace("agent-ix/kernel", "example/qsl-5114/kernel");
    let bundle = parse(&source).expect("package bundle");
    assert!(decide(&bundle).diagnostics.is_empty());
}

#[test]
#[trace("TC-2692", "FR-021-AC-8")]
fn package_manifest_import_and_graph_identities_refuse_empty_segments() {
    let source = BASE
        .replace("\"identity\": \"agent-ix/conformance\"", "\"identity\": \"example//hanoi\"")
        .replace("\"rootPackage\": \"agent-ix/conformance\"", "\"rootPackage\": \"example//hanoi\"")
        .replace("\"packageIdentity\": \"agent-ix/kernel\"", "\"packageIdentity\": \"example//kernel\"")
        .replace("\"imports\": [\"agent-ix/kernel\"]", "\"imports\": [\"example//kernel\"]");
    let bundle = parse(&source).expect("package bundle");
    let diagnostics = decide(&bundle).diagnostics;
    for pointer in [
        "/ir/package/identity",
        "/manifest/package/identity",
        "/manifest/imports/0/packageIdentity",
        "/packageGraph/rootPackage",
        "/packageGraph/packages/0/identity",
        "/packageGraph/packages/0/imports/0",
    ] {
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == SCHEMA && diagnostic.pointer == pointer
        }), "missing schema diagnostic at {pointer}: {diagnostics:?}");
    }
}
