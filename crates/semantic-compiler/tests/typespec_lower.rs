use agent_ix_semantic_compiler::{
    frontend::typespec::lower::{compile, CompileError},
    package_resolve::{resolve_packages, select_profile},
    read_ir, ImportedExports, IrLimits,
};
use agent_ix_semantic_ir::json::ReadLimits;
use ix_trace_rs::trace;
use std::path::Path;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

#[trace("FR-046-AC-21")]
#[test]
fn native_typespec_lowering_matches_existing_checked_fixtures() {
    for (name, expected) in [
        (
            "records-and-scalars",
            include_bytes!("fixtures/typespec/records-and-scalars.json").as_slice(),
        ),
        (
            "scalars-and-records",
            include_bytes!("fixtures/typespec/scalars-and-records.json").as_slice(),
        ),
        (
            "collections-and-units",
            include_bytes!("fixtures/typespec/collections-and-units.json").as_slice(),
        ),
        (
            "enums-and-unions",
            include_bytes!("fixtures/typespec/enums-and-unions.json").as_slice(),
        ),
    ] {
        let root = Path::new(ROOT)
            .join("../../test/fixtures/compiler/shared/typespec")
            .join(name);
        let packages =
            resolve_packages(&root, &[], ReadLimits::default(), 1000).expect("package graph");
        let profile =
            select_profile(&packages, None, ReadLimits::default()).expect("package profile");
        let native = compile(
            &packages,
            profile.as_ref(),
            Path::new("types/main.tsp"),
            IrLimits::default(),
        )
        .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let incumbent =
            read_ir(expected, ImportedExports::Unknown).expect("incumbent fixture bytes");
        assert!(
            native.diagnostics().is_empty(),
            "{:?}",
            native.diagnostics()
        );
        assert!(
            incumbent.diagnostics().is_empty(),
            "{:?}",
            incumbent.diagnostics()
        );
        assert_eq!(
            native.normalized().expect("native IR"),
            incumbent.normalized().expect("incumbent IR"),
            "{name}"
        );
    }
}

#[trace("FR-046-AC-21")]
#[test]
fn native_typespec_refuses_unhandled_assurance_declarations_with_their_locations() {
    let root = Path::new(ROOT).join("../../test/fixtures/compiler/packages/assurance");
    let packages =
        resolve_packages(&root, &[], ReadLimits::default(), 1000).expect("package graph");
    let profile = select_profile(&packages, None, ReadLimits::default()).expect("package profile");
    let error = compile(
        &packages,
        profile.as_ref(),
        Path::new("types/main.tsp"),
        IrLimits::default(),
    )
    .expect_err("unhandled declarations must block output");
    let CompileError::Lowering(findings) = error else {
        panic!("{error:?}");
    };
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("@relationship")
            && finding
                .span
                .as_ref()
                .is_some_and(|span| span.path == "types/main.tsp" && span.start_line == 53)));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("interface") && finding.span.is_some()));
    assert!(matches!(
        compile(
            &packages,
            profile.as_ref(),
            Path::new("package-manifest.json"),
            IrLimits::default()
        ),
        Err(CompileError::Request(_))
    ));
}
