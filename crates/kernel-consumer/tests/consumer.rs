//! Runtime evidence that an ordinary Rust crate can consume the packaged kernel.

use agent_ix_semantic_kernel::{
    ClauseLanguage, ClauseRef, ConstraintDecl, EnumValueName, FieldDecl, FormatConstraintName,
    Identifier, KernelScalar, Multiplicity, MultiplicityLower, MultiplicityOrdered,
    MultiplicityUnique, MultiplicityUpper, OperationDecl, PatternConstraintRegex, RelationDecl,
    SemanticCoreSourceLocusPath, SemanticId, TypeRef, TypeRefTarget, UnitSymbol,
};

const MULTIPLICITY_GOLDEN: &str = include_str!("../fixtures/PAR-0001.json");
const CONSTRAINT_GOLDEN: &str = include_str!("../fixtures/PAR-0027.json");

/// Trace: FR-057-AC-1, FR-028-AC-6
#[test]
fn checked_clause_language_enforces_the_pattern_in_construction_and_deserialization() {
    for language in ["filament", "ocl", "sysml", "fretish", "acme:tla"] {
        let constructed = ClauseLanguage::try_new(language.to_owned()).expect("admitted language");
        assert_eq!(constructed.get(), language);
        let decoded: ClauseLanguage =
            serde_json::from_value(serde_json::json!(language)).expect("admitted language on wire");
        assert_eq!(decoded, constructed);
    }
    for language in ["quire", "fsl", "Filament", "QUIRE", "", "tla"] {
        let error = ClauseLanguage::try_new(language.to_owned()).expect_err("invalid language");
        assert_eq!(error.keyword(), "pattern", "{language:?}");
        assert_eq!(error.path(), "", "{language:?}");
        assert_eq!(
            error.constraint(),
            "ix://agent-ix/semantic-core/ClauseLanguage/constraint/pattern",
            "{language:?}"
        );
        let error = serde_json::from_value::<ClauseLanguage>(serde_json::json!(language))
            .expect_err("invalid language on wire");
        assert!(
            error.to_string().contains("keyword pattern"),
            "{language:?}: {error}"
        );
    }
}

/// Trace: FR-057-AC-1
#[test]
fn lowered_string_facets_reach_the_related_public_kernel_types() {
    assert!(Identifier::try_new("9bad".to_owned()).is_err());
    assert!(Identifier::try_new("Good".to_owned()).is_ok());
    assert!(EnumValueName::try_new("9bad".to_owned()).is_err());
    assert!(EnumValueName::try_new("Good".to_owned()).is_ok());
    assert!(SemanticId::try_new("not-an-id".to_owned()).is_err());
    assert!(SemanticId::try_new("ix://acme/pkg/Type".to_owned()).is_ok());
    assert!(UnitSymbol::try_new("".to_owned()).is_err());
    assert!(UnitSymbol::try_new("m/s".to_owned()).is_ok());
    assert!(FormatConstraintName::try_new("bare".to_owned()).is_err());
    assert!(FormatConstraintName::try_new("iso:date".to_owned()).is_ok());
    assert!(PatternConstraintRegex::try_new("".to_owned()).is_err());
    assert!(PatternConstraintRegex::try_new("a".to_owned()).is_ok());
    assert!(SemanticCoreSourceLocusPath::try_new("".to_owned()).is_err());
    assert!(SemanticCoreSourceLocusPath::try_new("file.md".to_owned()).is_ok());
}

fn constructed_field() -> FieldDecl {
    let multiplicity = Multiplicity::try_new(
        MultiplicityLower::try_new(1).expect("lower is valid"),
        Some(MultiplicityUpper::try_new(1).expect("upper is valid")),
        MultiplicityOrdered::try_new(false).expect("ordered is valid"),
        MultiplicityUnique::try_new(false).expect("unique is valid"),
    )
    .expect("multiplicity constructs");
    let target = TypeRef::try_new(
        TypeRefTarget::KernelScalar(KernelScalar::String),
        Some(multiplicity),
        None,
        None,
    )
    .expect("type reference constructs");
    let constraint: ConstraintDecl = serde_json::from_str(
        r#"{"kind":"MinConstraint","value":{"keyword":"min","value":{"kind":"number","value":0}}}"#,
    )
    .expect("the adjacent union constraint constructs");
    FieldDecl::try_new(
        Identifier::try_new("unitSymbol".to_owned()).expect("identifier constructs"),
        target,
        None,
        None,
        None,
        None,
        Some(vec![constraint]),
    )
    .expect("field declaration constructs")
}

macro_rules! rejects {
    ($type:ty, $json:expr $(,)?) => {
        serde_json::from_str::<$type>($json)
            .expect_err("the forbidden document must be rejected")
            .to_string()
    };
}

/// TC-1544: constructs through the generated crate's public root and pins the
/// imports FR-089 requires a consumer to use.
#[test]
fn tc_1544_constructs_a_field_and_imports_the_kernel_surface() {
    let field = constructed_field();
    assert_eq!(field.name.get(), "unitSymbol");
    assert!(field.r#type.multiplicity.is_some());
    let _: Option<(RelationDecl, OperationDecl, ClauseRef, ConstraintDecl)> = None;
}

/// TC-1545: the consumer deserializes a positive FR-090 corpus document.
#[test]
fn tc_1545_deserializes_the_shared_positive_golden() {
    let golden: serde_json::Value =
        serde_json::from_str(MULTIPLICITY_GOLDEN).expect("PAR-0001 is JSON");
    let value: Multiplicity = serde_json::from_value(
        golden
            .get("instance")
            .expect("PAR-0001 carries an instance")
            .clone(),
    )
    .expect("PAR-0001 deserializes through the packaged crate");
    assert_eq!(*value.lower.get(), 0);
    assert_eq!(*value.upper.expect("golden carries upper").get(), 1);

    let golden: serde_json::Value =
        serde_json::from_str(CONSTRAINT_GOLDEN).expect("PAR-0027 is JSON");
    let value: ConstraintDecl = serde_json::from_value(serde_json::json!({
        "kind": "MinConstraint",
        "value": golden.get("instance").expect("PAR-0027 carries an instance")
    }))
    .expect("PAR-0027 preserves the numeric constraint operand");
    assert_eq!(
        serde_json::to_value(value).expect("constraint serializes")["value"]["value"]["value"]
            .as_f64(),
        Some(0.0),
    );
}

/// TC-1546: every closed grammar class named by FR-089 is refused with its
/// generated error, rather than merely producing a generic failure.
#[test]
fn tc_1546_rejects_each_closed_grammar_class() {
    let unknown = rejects!(
        FieldDecl,
        r#"{"name":"unitSymbol","type":{"target":{"kind":"KernelScalar","value":"String"}},"undeclared":1}"#,
    );
    assert!(unknown.contains("unknown field `undeclared`"), "{unknown}");

    let missing = rejects!(FieldDecl, r#"{"name":"unitSymbol"}"#);
    assert!(missing.contains("missing field `type`"), "{missing}");

    let scalar = rejects!(KernelScalar, r#""NotAKernelScalar""#);
    assert!(
        scalar.contains("unknown variant `NotAKernelScalar`"),
        "{scalar}"
    );

    let constraint = rejects!(ConstraintDecl, r#"{"kind":"notAKeyword","value":{}}"#);
    assert!(constraint.contains("unknown variant"), "{constraint}");

    let minimum = rejects!(
        Multiplicity,
        r#"{"lower":-1,"ordered":false,"unique":false}"#,
    );
    assert!(minimum.contains("keyword min"), "{minimum}");
}
